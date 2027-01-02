mod amll;
mod fetch;
mod lrclib;
mod netease;
mod qq;
mod soda;

use super::{Lyric, LyricLine};
use crate::error::{Error, Result};
use crate::osu_source::OsuSongInfo;
pub use amll::AmllLyricSource;
use async_trait::async_trait;
use futures_util::future::join_all;
pub use lrclib::LrclibLyricSource;
pub use netease::NeteaseLyricSource;
pub use qq::QQLyricSource;
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
pub use soda::SodaLyricSource;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use tracing::debug;

const NO_LENGTH: u32 = 0;
/// 候选与音频时长的最大允许差(毫秒), 超过视为不同歌曲
const MAX_LENGTH_DIFF: u32 = 15000;
/// 时长非常接近(毫秒), 得满分
const GOOD_LENGTH_DIFF: u32 = 8000;
const SHORT_TITLE_CHARS: usize = 6;
const MIN_TITLE_SCORE: i32 = 45;
const TITLE_STRONG_SCORE: i32 = 85;
const VERSION_CONFLICT: i32 = -10;
const MAX_QUALITY_BONUS: i32 = 5;
const FETCH_LIMIT_PER_SOURCE: usize = 3;

const QQ_SEARCH_URL_PREFIX: &str =
    "https://c.y.qq.com/soso/fcgi-bin/client_search_cp?p=1&n=5&format=json&w=";

const NETEASE_SEARCH_URL_PREFIX: &str = "https://music.163.com/api/search/get?s=";

const NETEASE_SEARCH_URL_SUFFIX: &str = "&type=1&limit=5";

// 上游 URL 长度限制按 percent-encoding 后的整条 URL 计算。
const QQ_SEARCH_URL_MAX: usize = 8000;

const NETEASE_SEARCH_URL_MAX: usize = 7000;

fn search_url_limit(source: &str) -> Option<(&'static str, &'static str, usize)> {
    match source {
        "LRCLIB" => Some((lrclib::SEARCH_PREFIX, "", 7000)),
        "Soda" => Some((soda::SEARCH_PREFIX, soda::SEARCH_SUFFIX, 7000)),
        "QQ" => Some((QQ_SEARCH_URL_PREFIX, "", QQ_SEARCH_URL_MAX)),
        "Netease" => Some((
            NETEASE_SEARCH_URL_PREFIX,
            NETEASE_SEARCH_URL_SUFFIX,
            NETEASE_SEARCH_URL_MAX,
        )),
        _ => None,
    }
}

fn search_url(prefix: &str, query: &str, suffix: &str) -> String {
    let term = percent_encoding::utf8_percent_encode(query, percent_encoding::NON_ALPHANUMERIC);
    format!("{prefix}{term}{suffix}")
}

fn encoded_search_url_len(prefix: &str, query: &str, suffix: &str) -> Option<usize> {
    reqwest::Url::parse(&search_url(prefix, query, suffix))
        .ok()
        .map(|u| u.as_str().len())
}

macro_rules! static_source {
    ($($name:ident : $t:ident),* $(,)?) => {
        $(
            pub static $name: LazyLock<$t> = LazyLock::new(<$t>::default);
        )*

        pub enum LyricSourceEnum {
            $($t(&'static $t)),*
        }

        #[async_trait]
        impl LyricSource for LyricSourceEnum {
            fn name(&self) -> &'static str {
                match self {
                    $(Self::$t(source) => source.name()),*
                }
            }

            async fn search_music(&self, title: &str) -> Result<Vec<SongInfo>> {
                match self {
                    $(Self::$t(source) => source.search_music(title).await),*
                }
            }

            async fn fetch_lyrics(&self, song_id: &str) -> Result<LyricResult> {
                Ok(self.fetch(song_id).await?.raw.clone())
            }
        }

        impl LyricSourceEnum {
            pub(crate) fn sources() -> impl Iterator<Item = &'static dyn LyricSource> {
                [$(&*$name as &'static dyn LyricSource),*].into_iter()
            }

            async fn fetch_uncached(&self, song_id: &str) -> Result<LyricResult> {
                match self {
                    $(Self::$t(source) => source.fetch_lyrics(song_id).await),*
                }
            }

            pub fn get_by_name(name: &str) -> Option<Self> {
                let result = match name {
                    $(name if name == $name.name() => Self::$t(&*$name),)*
                    _ => return None,
                };
                Some(result)
            }
        }
    };
}

static_source! {
    QQ_LYRIC_SOURCE: QQLyricSource,
    NETEASE_LYRIC_SOURCE: NeteaseLyricSource,
    AMLL_LYRIC_SOURCE: AmllLyricSource,
    LRCLIB_LYRIC_SOURCE: LrclibLyricSource,
    SODA_LYRIC_SOURCE: SodaLyricSource,
}

static VERSION_TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)\b(?:
            (?:tv|short|game|full)[\s.-]?(?:size|ver(?:sion)?|edit|cut|mix|length) |
            remaster(?:ed)?|remix|live|instrumental|inst|off[\s-]?vocal|karaoke|
            acoustic|cover|edit|original|sped[\s-]?up|speed[\s-]?up|slowed|nightcore|ver(?:sion)?
        )\b|电视版|TV版|TVサイズ|ゲームサイズ|游戏版|完整版|短版|现场版|翻唱版?|伴奏版?|纯音乐|加速版|降速版|慢速版|混音版|カラオケ|インスト版?",
    )
    .unwrap()
});

fn normalize_title(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn core_title(s: &str) -> String {
    normalize_title(&VERSION_TAG_RE.replace_all(s, " "))
}

fn strip_bracket_content(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0usize;
    for ch in s.chars() {
        match ch {
            '(' | '（' | '[' | '【' | '{' | '｛' => depth += 1,
            ')' | '）' | ']' | '】' | '}' | '｝' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn version_tags(s: &str) -> HashSet<String> {
    VERSION_TAG_RE
        .find_iter(s)
        .filter_map(|m| {
            let tag = normalize_title(m.as_str());
            let alias = match tag.as_str() {
                "ver" | "version" => return None,
                t if t.starts_with("tv") || t == "电视版" => "tv",
                t if t.starts_with("game") || matches!(t, "游戏版" | "ゲームサイズ") => {
                    "game"
                }
                t if t.starts_with("short") || t == "短版" => "short",
                t if t.starts_with("full") || t == "完整版" => "full",
                "inst" | "offvocal" | "karaoke" | "伴奏" | "伴奏版" | "纯音乐" | "カラオケ"
                | "インスト" | "インスト版" => "instrumental",
                "spedup" | "加速版" => "speedup",
                "降速版" | "慢速版" => "slowed",
                "翻唱" | "翻唱版" => "cover",
                "现场版" => "live",
                "混音版" => "remix",
                "remastered" => "remaster",
                _ => return Some(tag),
            };
            Some(alias.to_owned())
        })
        .collect()
}

fn bigram_similarity(a: &str, b: &str) -> f32 {
    if a.len() < 2 || b.len() < 2 {
        return 0.0;
    }
    let grams = |s: &str| -> HashSet<(char, char)> {
        let chars: Vec<char> = s.chars().collect();
        chars.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let ga = grams(a);
    let gb = grams(b);
    if ga.is_empty() || gb.is_empty() {
        return 0.0;
    }
    let inter = ga.intersection(&gb).count();
    (2.0 * inter as f32) / (ga.len() + gb.len()) as f32
}

pub(crate) fn title_score(query: &str, candidate: &str) -> i32 {
    let q = normalize_title(query);
    let c = normalize_title(candidate);
    if q.is_empty() || c.is_empty() {
        return 0;
    }
    if q == c {
        return 100;
    }
    let (qb, cb) = (
        normalize_title(&strip_bracket_content(query)),
        normalize_title(&strip_bracket_content(candidate)),
    );
    if !qb.is_empty() && qb == cb {
        return if q == qb { 90 } else { 85 };
    }
    let (qc, cc) = (core_title(query), core_title(candidate));
    if !qc.is_empty() && qc == cc {
        return if q == qc { 90 } else { 85 };
    }
    let q = if qb.is_empty() { &q } else { &qb };
    let c = if cb.is_empty() { &c } else { &cb };
    if c.contains(q) || q.contains(c) {
        if is_short_title(q) || is_short_title(c) {
            return 35;
        }
        return 60;
    }
    20 + (bigram_similarity(q, c) * 50.0) as i32
}

const ARTIST_SEPARATORS: [char; 18] = [
    '&', ',', '/', '、', ';', '；', '(', ')', '（', '）', '[', ']', '【', '】', '×', '・', '·', '|',
];

// x 需两侧空格以免拆散名字；feat. 允许直接接中日文署名。
const ARTIST_JOINERS: [&str; 10] = [
    " feat.",
    " feat ",
    " ft.",
    " ft ",
    " featuring ",
    " vs.",
    " vs ",
    " x ",
    " with ",
    " meets ",
];

fn artist_parts(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(|ch: char| ARTIST_SEPARATORS.contains(&ch))
        .flat_map(split_artist_joiners)
        .map(|s| {
            normalize_title(
                s.trim()
                    .trim_start_matches("cv:")
                    .trim_start_matches("cv\u{ff1a}"),
            )
        })
        .filter(|t| t.chars().count() >= 2)
        .collect()
}

fn split_artist_joiners(part: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = part.trim().to_lowercase();
    loop {
        let hit = ARTIST_JOINERS
            .iter()
            .filter_map(|joiner| rest.find(joiner).map(|idx| (idx, joiner.len())))
            .min_by_key(|(idx, _)| *idx);
        let Some((idx, len)) = hit else { break };
        let head = rest[..idx].trim().to_string();
        if !head.is_empty() {
            out.push(head);
        }
        rest = rest[idx + len..].trim().to_string();
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

fn artist_score(query: &str, candidate: &str) -> i32 {
    let q = normalize_title(query);
    if !q.is_empty() && q == normalize_title(candidate) {
        return 20;
    }
    let parts = artist_parts(query);
    if parts.is_empty() {
        return 0;
    }
    let other = artist_parts(candidate);
    let hit = parts.iter().filter(|t| other.contains(t)).count();
    (hit * 20 / parts.len()) as i32
}

fn length_score(candidate: u32, audio: u32) -> i32 {
    if audio == NO_LENGTH || candidate == NO_LENGTH {
        return 0;
    }
    let diff = candidate.abs_diff(audio);
    if diff <= GOOD_LENGTH_DIFF {
        20
    } else if diff <= MAX_LENGTH_DIFF {
        10
    } else {
        0
    }
}

fn version_adjust(query: &str, candidate: &str, title_s: i32) -> i32 {
    if title_s < MIN_TITLE_SCORE {
        return 0;
    }
    let qt = version_tags(query);
    let ct = version_tags(candidate);
    if qt.is_empty() {
        if ct.contains("instrumental") {
            return VERSION_CONFLICT;
        }
        if ct
            .iter()
            .any(|t| !matches!(t.as_str(), "remaster" | "full" | "original"))
        {
            return -25;
        }
        return 0;
    }
    if qt == ct { 10 } else { VERSION_CONFLICT }
}

#[cfg(test)]
fn is_same_song(anchor: &SongInfo, candidate: &SongInfo) -> bool {
    if anchor.key == candidate.key {
        return true;
    }
    if title_score(&anchor.title, &candidate.title) < 90 {
        return false;
    }
    if artist_score(&anchor.artist, &candidate.artist) > 0 {
        return true;
    }
    normalize_title(&anchor.title) == normalize_title(&candidate.title)
        && (anchor.length == NO_LENGTH
            || candidate.length == NO_LENGTH
            || anchor.length.abs_diff(candidate.length) <= GOOD_LENGTH_DIFF)
}

fn is_generic_artist(artist: &str) -> bool {
    let a = artist.trim().to_lowercase();
    a.is_empty()
        || a.contains("various artist")
        || a.contains("unknown artist")
        || matches!(a.as_str(), "various" | "unknown" | "未知歌手" | "群星")
}

static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap()
});

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongInfo {
    pub title: String,
    pub artist: String,
    #[serde(skip)]
    pub album: String,
    pub length: u32,
    pub key: String,
}

#[derive(Clone, Default)]
pub(crate) struct MatchQuery {
    titles: Vec<String>,
    artists: Vec<String>,
    source: String,
    pub length: u32,
}

pub(crate) struct RankedSong<'a> {
    pub source: &'static str,
    pub song: &'a SongInfo,
    pub title_score: i32,
    pub score: i32,
    pub eligible: bool,
}

impl MatchQuery {
    pub fn new(title: &str, artist: &str, length: u32) -> Self {
        let mut query = Self {
            length,
            ..Self::default()
        };
        query.add_names(title, artist);
        query
    }

    pub fn for_song(song: &OsuSongInfo) -> Self {
        let mut query = Self::new(
            &song.title_unicode,
            &song.artist_unicode,
            song.length.max(0) as u32,
        );
        query.add_names(&song.title, &song.artist);
        query.source = normalize_title(&song.source);
        query
    }

    fn add_names(&mut self, title: &str, artist: &str) {
        let title = title.trim();
        let artist = artist.trim();
        if !title.is_empty() && !self.titles.iter().any(|t| t.eq_ignore_ascii_case(title)) {
            self.titles.push(title.into());
        }
        if !is_generic_artist(artist)
            && !self.artists.iter().any(|a| a.eq_ignore_ascii_case(artist))
        {
            self.artists.push(artist.into());
        }
    }

    pub async fn search(&self, source: &(impl LyricSource + ?Sized)) -> Result<Vec<SongInfo>> {
        let mut terms = self.titles.clone();
        if let Some((prefix, suffix, max)) = search_url_limit(source.name()) {
            for i in 0..self.titles.len().max(self.artists.len()) {
                let Some(title) = self.titles.get(i).or(self.titles.first()) else {
                    break;
                };
                let Some(artist) = self.artists.get(i).or(self.artists.first()) else {
                    break;
                };
                let term = format!("{title} {artist}");
                if encoded_search_url_len(prefix, &term, suffix).is_some_and(|len| len <= max) {
                    terms.push(term);
                }
            }
        }
        if matches!(source.name(), "LRCLIB" | "Soda") && terms.len() > 2 {
            terms.drain(..terms.len() - 2);
        }
        let results = join_all(terms.iter().map(|term| source.search_music(term))).await;
        let mut songs = Vec::new();
        let mut seen = HashSet::new();
        let mut failure = None;
        for result in results {
            match result {
                Ok(list) => songs.extend(list.into_iter().filter(|s| seen.insert(s.key.clone()))),
                Err(err) => failure = Some(err),
            }
        }
        if songs.is_empty()
            && let Some(err) = failure
        {
            return Err(err);
        }
        Ok(songs)
    }

    fn context_score(&self, song: &SongInfo) -> i32 {
        let album = normalize_title(&song.album);
        let source_hit = self.source.chars().count() >= 2
            && (album.contains(&self.source)
                || normalize_title(&song.title).contains(&self.source));
        let album_hit =
            !album.is_empty() && self.titles.iter().any(|t| normalize_title(t) == album);
        15 * i32::from(source_hit) + 5 * i32::from(album_hit)
    }

    pub fn rank<'a>(
        &self,
        songs: impl IntoIterator<Item = (&'static str, &'a SongInfo)>,
    ) -> Vec<RankedSong<'a>> {
        let version_title = self
            .titles
            .iter()
            .max_by_key(|t| version_tags(t).len())
            .map_or("", String::as_str);
        let short = self.titles.iter().any(|t| {
            let core = core_title(&strip_bracket_content(t));
            is_short_title(if core.is_empty() { t } else { &core })
        });
        let mut ranked: Vec<_> = songs
            .into_iter()
            .map(|(source, song)| {
                let title = self
                    .titles
                    .iter()
                    .map(|t| title_score(t, &song.title))
                    .max()
                    .unwrap_or(0);
                let artist = self
                    .artists
                    .iter()
                    .map(|a| artist_score(a, &song.artist))
                    .max()
                    .unwrap_or(0);
                let conflict =
                    artist == 0 && !self.artists.is_empty() && !is_generic_artist(&song.artist);
                let version = version_adjust(version_title, &song.title, title);
                let length_ok = if song.length == NO_LENGTH {
                    title == 100 && artist > 0
                } else {
                    self.length == NO_LENGTH || song.length.abs_diff(self.length) <= MAX_LENGTH_DIFF
                };
                let eligible = length_ok
                    && title >= MIN_TITLE_SCORE
                    && version != VERSION_CONFLICT
                    && (title >= TITLE_STRONG_SCORE || artist > 0)
                    && !(short && conflict);
                let artist = if conflict { -25 } else { artist + artist / 2 };
                let score = title
                    + artist
                    + version
                    + length_score(song.length, self.length)
                    + self.context_score(song);
                RankedSong {
                    source,
                    song,
                    title_score: title,
                    score,
                    eligible,
                }
            })
            .collect();
        let delta = |song: &SongInfo| match (self.length, song.length) {
            (NO_LENGTH, _) => 0,
            (_, NO_LENGTH) => u32::MAX,
            (audio, candidate) => audio.abs_diff(candidate),
        };
        ranked.sort_by(|a, b| {
            b.eligible
                .cmp(&a.eligible)
                .then_with(|| b.score.cmp(&a.score))
                .then_with(|| b.title_score.cmp(&a.title_score))
                .then_with(|| delta(a.song).cmp(&delta(b.song)))
                .then_with(|| a.source.cmp(b.source))
                .then_with(|| a.song.key.cmp(&b.song.key))
        });
        ranked
    }

    pub async fn best_lyric(
        &self,
        ranked: &[RankedSong<'_>],
    ) -> Result<Option<(&'static str, String, Lyric)>> {
        let mut counts = HashMap::new();
        let candidates: Vec<_> = ranked
            .iter()
            .filter(|item| item.eligible)
            .filter(|item| {
                let count = counts.entry(item.source).or_insert(0);
                *count += 1;
                *count <= FETCH_LIMIT_PER_SOURCE
            })
            .collect();
        let mut best = None;
        let mut failure = None;
        let mut best_score = i32::MIN;
        for batch in candidates.chunks(2) {
            if batch[0].score + MAX_QUALITY_BONUS <= best_score {
                break;
            }
            let fetched = join_all(batch.iter().map(|item| async move {
                let source = LyricSourceEnum::get_by_name(item.source)
                    .ok_or_else(|| Error::InvalidParam("未知歌词来源".into()))?;
                source.fetch(&item.song.key).await
            }))
            .await;
            for (item, result) in batch.iter().zip(fetched) {
                let fetched = match result {
                    Ok(fetched) => fetched,
                    Err(Error::NoLyrics) => continue,
                    Err(err) => {
                        failure.get_or_insert(err);
                        continue;
                    }
                };
                if item.song.length == NO_LENGTH
                    && self.length != NO_LENGTH
                    && fetched.lyric.get_lyrics().last().is_some_and(|line| {
                        line.time * 1000.0 > self.length.saturating_add(MAX_LENGTH_DIFF) as f32
                    })
                {
                    continue;
                }
                let Some(quality) = lyric_quality(&fetched.lyric, self.length) else {
                    continue;
                };
                debug!(
                    "候选 {}:{} 匹配={} 正文={quality}",
                    item.source, item.song.key, item.score
                );
                let score = item.score + quality;
                if score > best_score {
                    best = Some((item.source, item.song.key.clone(), fetched));
                    best_score = score;
                }
            }
        }
        match (best, failure) {
            (Some((source, key, fetched)), _) => Ok(Some((source, key, fetched.lyric.clone()))),
            (None, Some(err)) => Err(err),
            (None, None) => Ok(None),
        }
    }
}

static NON_LYRIC_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?ix)^(?:
        (?:(?:作\s*)?[词詞曲](?:\s*[/&]\s*(?:作\s*)?曲)?|[编編]\s*曲|制作人?|演唱|歌手|原唱|翻唱|混音|母带|录音|和声|吉他|贝斯|监制|出品|发行|版权|企划|统筹|策划|制作公司|发行公司|
            lyrics?(?:\s+by)?|lyricist|words|music(?:\s+by)?|composer|arrang(?:er|ed\s+by)|vocals?|producer|written\s+by)\s*[:\x{ff1a}] |
        (?:纯音乐|[暂暫][无無]歌[词詞]|此歌曲为没有填词|本歌曲为纯音乐|请欣赏|暂无翻译|未经(?:许可|授权)|www\.|https?://) |
        (?:instrumental|no\s+lyrics|music)\s*$
    )").unwrap()
});

fn lyric_quality(lyric: &Lyric, length: u32) -> Option<i32> {
    let mut unique = HashSet::new();
    let mut count = 0;
    let mut late = 0;
    let mut first = None;
    let mut last = 0.0;
    for line in lyric.get_lyrics() {
        let text = line.origin.as_deref().unwrap_or_default().trim();
        if !text.chars().any(char::is_alphanumeric) || NON_LYRIC_RE.is_match(text) {
            continue;
        }
        if length != NO_LENGTH && line.time * 1000.0 > length.saturating_add(MAX_LENGTH_DIFF) as f32
        {
            late += 1;
            continue;
        }
        first.get_or_insert(line.time);
        last = line.time;
        unique.insert(text);
        count += 1;
    }
    let span = last - first?;
    if count < 5 || unique.len() < 2 || span < 3.0 || late >= count {
        return None;
    }
    if late > 0
        || unique.len() * 5 < count
        || (length != NO_LENGTH && span * 1000.0 < length as f32 * 0.15)
    {
        return Some(-15);
    }
    Some(if unique.len() >= 8 {
        MAX_QUALITY_BONUS
    } else {
        0
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricResult {
    pub lyric: Option<String>,
    pub trans: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lines: Vec<LyricLine>,
}

impl LyricResult {
    fn new(lyric: Option<String>, trans: Option<String>) -> Result<Self> {
        Self::timed(Vec::new(), lyric, trans)
    }

    fn timed(lines: Vec<LyricLine>, lyric: Option<String>, trans: Option<String>) -> Result<Self> {
        let lyric = lyric.filter(|text| !text.trim().is_empty());
        let trans = trans.filter(|text| !text.trim().is_empty());
        if lines.is_empty() && lyric.is_none() && trans.is_none() {
            return Err(Error::NoLyrics);
        }
        Ok(Self {
            lyric,
            trans,
            lines,
        })
    }

    fn parse(&self) -> Result<Lyric> {
        if !self.lines.is_empty() {
            return Lyric::from_lines(self.lines.clone(), self.trans.as_deref());
        }
        match (self.lyric.as_deref(), self.trans.as_deref()) {
            (Some(lyric), trans) => Lyric::parse(lyric, trans, None),
            (None, Some(trans)) => Lyric::parse(trans, None, None),
            (None, None) => Err(Error::NoLyrics),
        }
    }
}

impl TryFrom<LyricResult> for Lyric {
    type Error = Error;

    fn try_from(raw: LyricResult) -> Result<Self> {
        raw.parse()
    }
}

#[async_trait]
pub trait LyricSource: Send + Sync {
    fn name(&self) -> &str;
    async fn search_music(&self, title: &str) -> Result<Vec<SongInfo>>;
    async fn fetch_lyrics(&self, song_id: &str) -> Result<LyricResult>;
}

fn is_short_title(title: &str) -> bool {
    let count = title.chars().filter(|c| c.is_alphanumeric()).count();
    count <= SHORT_TITLE_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    const TITLE: &str = "Clair de lune";
    const ARTIST: &str = "Debussy";

    #[test]
    fn encoded_len_counts_percent_encoding_not_bytes() {
        let (prefix, suffix, _) = search_url_limit("QQ").unwrap();
        let base = prefix.len() + suffix.len();

        let ja = encoded_search_url_len(prefix, &"あ".repeat(10), suffix).unwrap();
        assert_eq!(ja - base, 90, "日文 10 字符应膨胀为 90 个 URL 字符");

        let ascii = encoded_search_url_len(prefix, &"a".repeat(10), suffix).unwrap();
        assert_eq!(ascii - base, 10);

        let real = encoded_search_url_len(
            prefix,
            "病み垢ステロイド かいりきベア feat. 初音ミク",
            suffix,
        )
        .unwrap();
        assert!(
            real < QQ_SEARCH_URL_MAX,
            "真实日文 query 不应被误判超长: {real}"
        );
    }

    #[test]
    fn limit_is_below_measured_failure_boundary() {
        let (qq_prefix, qq_suffix, qq_max) = search_url_limit("QQ").unwrap();
        let qq_fail = encoded_search_url_len(qq_prefix, &"a".repeat(9800), qq_suffix).unwrap();
        assert_eq!(qq_fail, 9872, "前缀长度变化会破坏与实测边界的对应关系");
        assert!(qq_fail > qq_max, "实测失败的长度必须被拒绝");

        let (ne_prefix, ne_suffix, ne_max) = search_url_limit("Netease").unwrap();
        let ne_fail = encoded_search_url_len(ne_prefix, &"a".repeat(8150), ne_suffix).unwrap();
        assert_eq!(ne_fail, 8204, "NetEase 的固定后缀必须计入长度");
        assert!(ne_fail > ne_max, "实测失败的长度必须被拒绝");

        assert_ne!(qq_max, ne_max);
    }

    #[test]
    fn unknown_source_is_treated_as_unsafe() {
        assert!(search_url_limit("QQ").is_some());
        assert!(search_url_limit("Netease").is_some());
        assert!(search_url_limit("SomeFutureSource").is_none());
    }

    #[test]
    fn special_characters_do_not_break_url_measurement() {
        for q in [
            "Chocolate Adventure feat. ななひら&すずしろ (Live Ver.) Neko Hacker",
            "中國話 S.H.E",
            "CANNIBALISM 北沢強兵 feat. flower",
            "A/B + C#D (E) & F",
            "하츠투하츠 FOCUS",
            "病み垢ステロイド かいりきベア feat. 初音ミク",
            "ロス ぐしゃぐしゃ",
            "佐々木 詩織 Prime Time Golden Hour Show",
        ] {
            let (qp, qs, qmax) = search_url_limit("QQ").unwrap();
            let (np, ns, nmax) = search_url_limit("Netease").unwrap();
            let qq = encoded_search_url_len(qp, q, qs);
            let ne = encoded_search_url_len(np, q, ns);
            assert!(qq.is_some(), "QQ URL 解析失败: {q}");
            assert!(ne.is_some(), "NetEase URL 解析失败: {q}");
            assert!(qq.unwrap() < qmax, "真实标题不应超限: {q}");
            assert!(ne.unwrap() < nmax, "真实标题不应超限: {q}");
        }
    }

    #[test]
    fn oversized_query_is_rejected_for_both_sources() {
        for q in ["a".repeat(20000), "あ".repeat(3000)] {
            let (qp, qs, qmax) = search_url_limit("QQ").unwrap();
            let (np, ns, nmax) = search_url_limit("Netease").unwrap();
            assert!(encoded_search_url_len(qp, &q, qs).unwrap() > qmax);
            assert!(encoded_search_url_len(np, &q, ns).unwrap() > nmax);
        }
    }

    #[test]
    fn title_exact_match_is_full_score() {
        assert_eq!(title_score("メクルメ", "メクルメ"), 100);
        assert_eq!(title_score("Yumemi Sunrise", "yumemi sunrise"), 100);
    }

    #[test]
    fn title_candidate_with_suffix_is_strong() {
        assert_eq!(title_score("メクルメ", "メクルメ (Game Ver.)"), 90);
        assert_eq!(title_score("Song", "Song (Remastered)"), 90);
    }

    #[test]
    fn title_differing_only_by_appendix_is_85() {
        assert_eq!(
            title_score("os-宇宙人(Asterisk Makina Remix)", "os-宇宙人"),
            85
        );
        assert_eq!(
            title_score(
                "World's End, Girl's Rondo (Asterisk DnB Remix)",
                "World's End, Girl's Rondo"
            ),
            85
        );
        assert_eq!(title_score("Song - Remastered", "Song"), 85);
    }

    #[test]
    fn version_tags_cover_reported_forms() {
        assert!(!version_tags("os-宇宙人(Asterisk Makina Remix)").is_empty());
        assert!(!version_tags("Song (Remastered)").is_empty());
        assert!(!version_tags("Song (TV Size)").is_empty());
        assert!(!version_tags("Song (Short Ver.)").is_empty());
        assert!(!version_tags("Song (Game Version)").is_empty());
        assert!(version_tags("メクルメ").is_empty());
        assert!(version_tags("Veronica").is_empty());
        assert!(version_tags("Instinct").is_empty());
    }

    #[test]
    fn title_trunk_helpers() {
        assert_eq!(
            strip_bracket_content("os-宇宙人(Asterisk Makina Remix)"),
            "os-宇宙人"
        );
        assert_eq!(strip_bracket_content("Song（TV Size）"), "Song");
        assert_eq!(core_title("Song - Remastered"), core_title("Song"));
    }

    #[test]
    fn unrelated_title_stays_low() {
        assert!(title_score("メクルメ", "夜に駆ける") < MIN_TITLE_SCORE);
        assert!(title_score("Yumemi Sunrise", "Wah Wah World") < MIN_TITLE_SCORE);
    }

    #[test]
    fn artist_cv_annotation_is_split() {
        let score = artist_score("篠澤広（CV: 川村玲奈）", "篠澤広");
        assert!(score > 0, "CV 标注应拆成独立片段, 实际得分 {score}");
    }

    #[test]
    fn artist_cooperation_forms_hit_partially() {
        assert!(artist_score("Xceon feat.森永真由美", "Xceon") > 0);
        assert!(artist_score("Xceon feat.森永真由美", "森永真由美") > 0);
        assert!(artist_score("Giga x Mitchie M", "Giga") > 0);
        assert!(artist_score("Giga x Mitchie M", "Mitchie M") > 0);
    }

    #[test]
    fn artist_joiners_keep_embedded_letters() {
        assert_eq!(artist_parts("Xceon"), vec!["xceon".to_string()]);
        assert_eq!(artist_score("Xceon", "Xceon"), 20);
    }

    #[test]
    fn artist_score_bounds() {
        assert_eq!(artist_score("歌組雪月花", "歌組雪月花"), 20);
        assert_eq!(artist_score("分島花音", "Someone Else"), 0);
        assert_eq!(artist_score("", "Anyone"), 0);
    }

    #[test]
    fn version_adjust_is_asymmetric() {
        assert_eq!(version_adjust("Song", "Song (Remastered)", 90), 0);
        assert_eq!(version_adjust("Song (Remix)", "Song", 85), -10);
        assert_eq!(version_adjust("Song (Remix)", "Song (Remix)", 100), 10);
        assert_eq!(version_adjust("Song (Remix)", "Song (Live)", 85), -10);
        assert_eq!(version_adjust("Song (Remix)", "Other (Live)", 30), 0);
    }

    #[test]
    fn same_song_tolerates_artist_wording() {
        let anchor = SongInfo {
            title: "メクルメ".into(),
            artist: "篠澤広（CV: 川村玲奈）".into(),
            album: String::new(),
            length: 100_000,
            key: "a".into(),
        };
        let candidate = SongInfo {
            title: "メクルメ".into(),
            artist: "篠澤広".into(),
            album: String::new(),
            length: 100_500,
            key: "b".into(),
        };
        assert!(is_same_song(&anchor, &candidate));

        let other = SongInfo {
            title: "別の曲".into(),
            artist: "篠澤広".into(),
            album: String::new(),
            length: 100_000,
            key: "c".into(),
        };
        assert!(!is_same_song(&anchor, &other));
    }

    #[tokio::test]
    #[ignore = "requires live QQ Music access"]
    async fn test_qq_lyric_source() -> Result<()> {
        let song_info = MatchQuery::new(TITLE, ARTIST, NO_LENGTH)
            .search(&*QQ_LYRIC_SOURCE)
            .await?;
        let song = song_info.first().ok_or("not found song")?;
        let key = &song.key;
        let lyric = QQ_LYRIC_SOURCE.fetch_lyrics(key).await?;
        println!("{song:?}\n{lyric:?}");
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires live Netease access"]
    async fn test_netease_lyric_source() -> Result<()> {
        let song_info = MatchQuery::new(TITLE, ARTIST, NO_LENGTH)
            .search(&*NETEASE_LYRIC_SOURCE)
            .await?;
        let song = song_info.first().ok_or("not found song")?;
        let key = &song.key;
        let lyric = NETEASE_LYRIC_SOURCE.fetch_lyrics(key).await?;
        println!("{song:?}\n{lyric:?}");
        Ok(())
    }
}

use super::{CLIENT, LyricLine, LyricResult, LyricSource, SongInfo, fetch::request_json};
use crate::error::{Error, Result};
use crate::lyric::WordSpan;
use async_trait::async_trait;
use serde::{Deserialize, de::DeserializeOwned};
use tokio::sync::Mutex;
use tokio::time::{Duration, Instant, sleep_until};
use yaml_rust2::{
    Yaml, YamlLoader,
    parser::{Event, Parser},
};

pub(super) const SEARCH_PREFIX: &str = "https://lrclib.net/api/v2/search?q=";
const USER_AGENT: &str = concat!(
    "tosu-lyrics v",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/HollisMeynell/tosu-lyrics)"
);
static NEXT_REQUEST: Mutex<Option<Instant>> = Mutex::const_new(None);

#[derive(Default)]
pub struct LrclibLyricSource;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Track {
    id: u64,
    track_name: String,
    artist_name: String,
    album_name: Option<String>,
    duration: f64,
    instrumental: bool,
    has_word_sync: bool,
    has_synced_lyrics: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lyrics {
    instrumental: bool,
    synced_lyrics: Option<String>,
    lyricsfile: Option<String>,
}

async fn get<T: DeserializeOwned>(url: String) -> Result<T> {
    let mut next = NEXT_REQUEST.lock().await;
    if let Some(deadline) = *next {
        sleep_until(deadline).await;
    }
    let request = CLIENT
        .get(url)
        .header(reqwest::header::USER_AGENT, USER_AGENT);
    let result = request_json("LRCLIB", request).await;
    *next = Some(Instant::now() + Duration::from_millis(250));
    result
}

fn timestamp(value: &Yaml) -> Option<u32> {
    value.as_i64()?.try_into().ok()
}

fn parse_word(word: &Yaml) -> Option<WordSpan> {
    Some(WordSpan {
        text: word["text"].as_str()?.to_owned(),
        start_ms: timestamp(&word["start_ms"])?,
        end_ms: timestamp(&word["end_ms"]),
    })
}

fn parse_lyricsfile(text: &str) -> Option<Vec<LyricLine>> {
    if text.len() > 1024 * 1024 {
        return None;
    }
    // 远端 YAML 在构建文档树前限制嵌套, 不展开别名.
    let mut parser = Parser::new_from_str(text);
    let mut depth = 0;
    loop {
        match parser.next_token().ok()?.0 {
            Event::StreamEnd => break,
            Event::Alias(_) => return None,
            Event::SequenceStart(..) | Event::MappingStart(..) => {
                depth += 1;
                if depth > 16 {
                    return None;
                }
            }
            Event::SequenceEnd | Event::MappingEnd => depth -= 1,
            _ => (),
        }
    }
    let docs = YamlLoader::load_from_str(text).ok()?;
    let [doc] = docs.as_slice() else { return None };
    if doc["version"].as_str()? != "1.0" {
        return None;
    }
    let mut lines = Vec::new();
    for line in doc["lines"].as_vec()? {
        let text = line["text"].as_str()?;
        if text.trim().is_empty() {
            continue;
        }
        let spans = line["words"]
            .as_vec()
            .and_then(|words| words.iter().map(parse_word).collect::<Option<Vec<_>>>())
            .unwrap_or_default();
        lines.push(LyricLine::timed(
            timestamp(&line["start_ms"])?,
            timestamp(&line["end_ms"]),
            text.to_owned(),
            spans,
        ));
    }
    Some(lines)
}

#[async_trait]
impl LyricSource for LrclibLyricSource {
    fn name(&self) -> &'static str {
        "LRCLIB"
    }

    async fn search_music(&self, title: &str) -> Result<Vec<SongInfo>> {
        let tracks: Vec<Track> = get(super::search_url(SEARCH_PREFIX, title, "")).await?;
        Ok(tracks
            .into_iter()
            .filter(|t| !t.instrumental && (t.has_word_sync || t.has_synced_lyrics))
            .take(5)
            .map(|t| SongInfo {
                title: t.track_name,
                artist: t.artist_name,
                album: t.album_name.unwrap_or_default(),
                length: (t.duration * 1000.0).round() as u32,
                key: t.id.to_string(),
            })
            .collect())
    }

    async fn fetch_lyrics(&self, song_id: &str) -> Result<LyricResult> {
        let id = song_id
            .parse::<u64>()
            .map_err(|_| Error::InvalidParam("LRCLIB ID 无效".into()))?;
        let lyrics: Lyrics = get(format!("https://lrclib.net/api/get/{id}")).await?;
        if lyrics.instrumental {
            return Err(Error::NoLyrics);
        }
        let lines = lyrics
            .lyricsfile
            .as_deref()
            .and_then(parse_lyricsfile)
            .unwrap_or_default();
        LyricResult::timed(lines, lyrics.synced_lyrics, None)
    }
}

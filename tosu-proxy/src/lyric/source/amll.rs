use super::{CLIENT, LyricLine, LyricResult, LyricSource, SongInfo, fetch::request_json};
use crate::error::{Error, Result};
use crate::lyric::WordSpan;
use async_trait::async_trait;
use serde::Deserialize;

const API: &str = "https://api.amllhub.bikonoo.com/api/v1";

#[derive(Default)]
pub struct AmllLyricSource;

#[derive(Deserialize)]
struct Response<T> {
    code: u16,
    data: Option<T>,
}

impl<T> Response<T> {
    fn data(self) -> Result<T> {
        self.data
            .filter(|_| self.code == 200)
            .ok_or_else(|| Error::SourceUnavailable(format!("AMLL 响应无效: {}", self.code)))
    }
}

#[derive(Deserialize)]
struct Search {
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hit {
    music_names: Vec<String>,
    artists: Vec<String>,
    albums: Option<Vec<String>>,
    raw_lyric_file: String,
}

#[derive(Deserialize)]
struct View {
    lines: Vec<Line>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    start_time: f64,
    end_time: f64,
    text: String,
    translated_lyric: Option<String>,
    is_bg: bool,
    #[serde(default)]
    words: Vec<Word>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Word {
    word: String,
    start_time: f64,
    end_time: f64,
}

fn valid_file(key: &str) -> bool {
    key.len() <= 256
        && key.strip_suffix(".ttml").is_some_and(|stem| {
            !stem.is_empty()
                && stem
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        })
}

#[async_trait]
impl LyricSource for AmllLyricSource {
    fn name(&self) -> &'static str {
        "AMLL"
    }

    async fn search_music(&self, title: &str) -> Result<Vec<SongInfo>> {
        let url = super::search_url(&format!("{API}/search?field=song&limit=5&q="), title, "");
        let result: Response<Search> = request_json(self.name(), CLIENT.get(url)).await?;
        Ok(result
            .data()?
            .hits
            .into_iter()
            .filter_map(|hit| {
                if !valid_file(&hit.raw_lyric_file) {
                    return None;
                }
                let title = hit
                    .music_names
                    .into_iter()
                    .filter(|s| !s.trim().is_empty())
                    .max_by_key(|name| super::title_score(title, name))?;
                Some(SongInfo {
                    title,
                    artist: hit.artists.join(", "),
                    album: hit.albums.unwrap_or_default().join(", "),
                    length: super::NO_LENGTH,
                    key: hit.raw_lyric_file,
                })
            })
            .collect())
    }

    async fn fetch_lyrics(&self, song_id: &str) -> Result<LyricResult> {
        if !valid_file(song_id) {
            return Err(Error::InvalidParam("AMLL 歌词文件名无效".into()));
        }
        let url = format!("{API}/lyrics/view/{song_id}");
        let result: Response<View> = request_json(self.name(), CLIENT.get(url)).await?;
        let lines = result
            .data()?
            .lines
            .into_iter()
            .filter(|line| !line.is_bg && line.start_time >= 0.0 && !line.text.trim().is_empty())
            .map(|line| {
                let spans = line
                    .words
                    .into_iter()
                    .map(|word| WordSpan {
                        text: word.word,
                        start_ms: word.start_time.round() as u32,
                        end_ms: Some(word.end_time.round() as u32),
                    })
                    .collect();
                let mut row = LyricLine::timed(
                    line.start_time.round() as u32,
                    Some(line.end_time.round() as u32),
                    line.text,
                    spans,
                );
                row.translation = line.translated_lyric.filter(|s| !s.trim().is_empty());
                row
            })
            .collect();
        LyricResult::timed(lines, None, None)
    }
}

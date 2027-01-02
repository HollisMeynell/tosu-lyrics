use super::{CLIENT, LyricLine, LyricResult, LyricSource, SongInfo, fetch::request_json};
use crate::error::{Error, Result};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::Value;

pub(super) const SEARCH_PREFIX: &str = "https://api-vehicle.volcengine.com/v2/search/type?keyword=";
pub(super) const SEARCH_SUFFIX: &str = "&search_source=qishui&search_type=music&limit=5";

#[derive(Default)]
pub struct SodaLyricSource;

#[derive(Deserialize)]
struct Search {
    errno: i32,
    data: Option<SearchData>,
}

#[derive(Deserialize)]
struct SearchData {
    list: Vec<Value>,
}

fn as_number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

fn song(item: &Value) -> Option<SongInfo> {
    let title = item["title"].as_str()?.trim();
    let id = as_number(&item["item_id"])?;
    if title.is_empty() || id == 0 {
        return None;
    }
    let seconds = as_number(&item["duration"]).and_then(|v| u32::try_from(v).ok());
    Some(SongInfo {
        title: title.into(),
        artist: item["author_info"]["name"]
            .as_str()
            .unwrap_or_default()
            .into(),
        album: item["collection_name"].as_str().unwrap_or_default().into(),
        length: seconds.unwrap_or_default().saturating_mul(1000),
        key: id.to_string(),
    })
}

#[derive(Deserialize)]
struct Detail {
    status_code: i32,
    lyric: Option<Lyrics>,
    seo_track: Option<SeoTrack>,
}

#[derive(Deserialize)]
struct SeoTrack {
    lyric: Option<Lyrics>,
}

#[derive(Deserialize)]
struct Lyrics {
    content: Option<String>,
    translations: Option<Value>,
}

#[async_trait]
impl LyricSource for SodaLyricSource {
    fn name(&self) -> &'static str {
        "Soda"
    }

    async fn search_music(&self, title: &str) -> Result<Vec<SongInfo>> {
        let url = super::search_url(SEARCH_PREFIX, title, SEARCH_SUFFIX);
        let result: Search = request_json(self.name(), CLIENT.get(url)).await?;
        let data = result.data.filter(|_| result.errno == 0).ok_or_else(|| {
            Error::SourceUnavailable(format!("汽水音乐搜索失败: {}", result.errno))
        })?;
        Ok(data.list.iter().filter_map(song).take(5).collect())
    }

    async fn fetch_lyrics(&self, song_id: &str) -> Result<LyricResult> {
        let id = song_id
            .parse::<u64>()
            .map_err(|_| Error::InvalidParam("汽水音乐 ID 无效".into()))?;
        let url = format!(
            "https://beta-luna.douyin.com/luna/h5/seo_track?track_id={id}&device_platform=web"
        );
        let result: Detail = request_json(self.name(), CLIENT.get(url)).await?;
        if result.status_code != 0 {
            return Err(Error::SourceUnavailable(format!(
                "汽水音乐取词失败: {}",
                result.status_code
            )));
        }
        let (text, translations) = result
            .lyric
            .into_iter()
            .chain(result.seo_track.and_then(|t| t.lyric))
            .find_map(|l| Some((l.content.filter(|s| !s.trim().is_empty())?, l.translations)))
            .ok_or(Error::NoLyrics)?;
        let trans = translations
            .as_ref()
            .and_then(|v| v["cn"].as_str())
            .map(str::to_owned);
        let lines = LyricLine::parse_timed(&text).unwrap_or_default();
        LyricResult::timed(lines, Some(text), trans)
    }
}

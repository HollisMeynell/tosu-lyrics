use super::{CLIENT, LyricResult, LyricSource, SongInfo};
use crate::error::{Error, Result};
use async_trait::async_trait;
use serde::Deserialize;
use tracing::warn;

const NETEASE_API_BASE: &str = "https://music.163.com/api";

pub struct NeteaseLyricSource;

#[derive(Deserialize)]
struct NeteaseResponse {
    code: i32,
    result: NeteaseSearchResult,
}

#[derive(Deserialize)]
struct NeteaseSearchResult {
    #[serde(default)]
    songs: Option<Vec<NeteaseSong>>,
}

#[derive(Deserialize)]
struct NeteaseSong {
    id: i64,
    name: String,
    artists: Vec<NeteaseArtist>,
    album: Option<NeteaseAlbum>,
    duration: u32,
}

#[derive(Deserialize)]
struct NeteaseAlbum {
    name: Option<String>,
}

#[derive(Deserialize)]
struct NeteaseArtist {
    name: String,
}

#[derive(Deserialize)]
struct NeteaseLyricResponse {
    #[serde(default)]
    #[serde(rename = "pureMusic")]
    pure_music: bool,
    code: i32,
    #[serde(default)]
    lrc: Option<LyricItem>,
    #[serde(default)]
    tlyric: Option<LyricItem>,
}

#[derive(Deserialize)]
struct LyricItem {
    lyric: String,
}

impl Default for NeteaseLyricSource {
    fn default() -> Self {
        Self
    }
}

impl NeteaseLyricSource {
    fn search_url(title: &str) -> String {
        super::search_url(
            super::NETEASE_SEARCH_URL_PREFIX,
            title,
            super::NETEASE_SEARCH_URL_SUFFIX,
        )
    }

    fn lyric_url(song_id: &str) -> String {
        format!(
            "{}/song/lyric?id={}&lv=1&kv=1&tv=-1",
            NETEASE_API_BASE, song_id
        )
    }
}

#[async_trait]
impl LyricSource for NeteaseLyricSource {
    fn name(&self) -> &'static str {
        "Netease"
    }

    async fn search_music(&self, title: &str) -> Result<Vec<SongInfo>> {
        let url = Self::search_url(title);
        let response = CLIENT.get(&url).send().await?;

        if !response.status().is_success() {
            return Ok(vec![]);
        }

        let result: NeteaseResponse = response.json().await?;

        if result.code != 200 {
            return Ok(vec![]);
        }

        let song_list = result
            .result
            .songs
            .unwrap_or_default()
            .into_iter()
            .map(|song| SongInfo {
                title: song.name,
                artist: song
                    .artists
                    .into_iter()
                    .map(|a| a.name)
                    .collect::<Vec<_>>()
                    .join(", "),
                album: song.album.and_then(|a| a.name).unwrap_or_default(),
                length: song.duration,
                key: song.id.to_string(),
            })
            .collect();
        Ok(song_list)
    }

    async fn fetch_lyrics(&self, song_id: &str) -> Result<LyricResult> {
        let url = Self::lyric_url(song_id);
        let response = match CLIENT.get(&url).send().await {
            Ok(response) => response,
            Err(e) => {
                warn!("Netease 歌词获取失败: {}", e);
                return Ok(LyricResult::new());
            }
        };

        let status = response.status();
        if !status.is_success() {
            let e = response.text().await.unwrap_or_else(|e| format!("{e:?}"));
            warn!("Netease 歌词请求失败: {status}, {e}");
            return Ok(LyricResult::new());
        }

        let result: NeteaseLyricResponse = match response.json().await {
            Ok(result) => result,
            Err(e) => {
                warn!("Netease 歌词响应解析失败: {}", e);
                return Ok(LyricResult::new());
            }
        };

        if result.code != 200 {
            warn!("Netease API 错误: {}", result.code);
            return Ok(LyricResult::new());
        }

        if result.pure_music {
            return Ok(LyricResult::new());
        }

        let lyric = result.lrc.map(|item| item.lyric).filter(|s| !s.is_empty());

        let trans = result
            .tlyric
            .map(|item| item.lyric)
            .filter(|s| !s.is_empty());
        Ok(LyricResult { lyric, trans })
    }
}

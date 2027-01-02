use super::{CLIENT, LyricResult, LyricSource, SongInfo, fetch::request_json};
use crate::error::{Error, Result};
use async_trait::async_trait;
use serde::Deserialize;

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
    #[serde(default, rename = "nolyric")]
    no_lyric: bool,
    #[serde(default)]
    uncollected: bool,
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
            NETEASE_API_BASE,
            percent_encoding::utf8_percent_encode(song_id, percent_encoding::NON_ALPHANUMERIC)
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
        let result: NeteaseResponse = request_json(self.name(), CLIENT.get(&url)).await?;

        if result.code != 200 {
            return Err(Error::SourceUnavailable(format!(
                "Netease 搜索失败: {}",
                result.code
            )));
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
        let result: NeteaseLyricResponse = request_json(self.name(), CLIENT.get(&url)).await?;

        if result.code != 200 {
            return Err(Error::SourceUnavailable(format!(
                "Netease 取词失败: {}",
                result.code
            )));
        }

        if result.pure_music || result.no_lyric || result.uncollected {
            return Err(Error::NoLyrics);
        }
        if result.lrc.is_none() && result.tlyric.is_none() {
            return Err(Error::SourceUnavailable("Netease 响应缺少歌词字段".into()));
        }
        LyricResult::new(
            result.lrc.map(|item| item.lyric),
            result.tlyric.map(|item| item.lyric),
        )
    }
}

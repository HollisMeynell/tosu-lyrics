use super::{CLIENT, LyricResult, LyricSource, SongInfo};
use crate::error::Result;
use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use tracing::warn;

pub struct QQLyricSource;

#[derive(Deserialize)]
struct QQResponse {
    code: i32,
    data: QQData,
}

#[derive(Deserialize)]
struct QQData {
    song: SongList,
}

#[derive(Deserialize)]
struct SongList {
    list: Vec<QQSong>,
}

#[derive(Deserialize)]
struct QQSong {
    songname: String,
    albumname: Option<String>,
    singer: Vec<Singer>,
    interval: u32,
    songmid: String,
}

#[derive(Deserialize)]
struct Singer {
    name: String,
}

#[derive(Deserialize)]
struct QQLyricResponse {
    code: i32,
    lyric: String,
    trans: String,
}

impl Default for QQLyricSource {
    fn default() -> Self {
        Self
    }
}

impl QQLyricSource {
    fn search_url(title: &str) -> String {
        super::search_url(super::QQ_SEARCH_URL_PREFIX, title, "")
    }

    fn lyric_url(song_id: &str) -> String {
        format!(
            "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid={}&format=json&nobase64=1",
            song_id
        )
    }
}

#[async_trait]
impl LyricSource for QQLyricSource {
    fn name(&self) -> &'static str {
        "QQ"
    }

    async fn search_music(&self, title: &str) -> Result<Vec<SongInfo>> {
        let url = Self::search_url(title);
        let result = CLIENT
            .get(&url)
            .header("Referer", "https://y.qq.com/portal/player.html")
            .send()
            .await?
            .json::<QQResponse>()
            .await?;

        if result.code != 0 {
            return Ok(vec![]);
        }

        let song_list = result
            .data
            .song
            .list
            .into_iter()
            .map(|song| SongInfo {
                title: song.songname,
                artist: song
                    .singer
                    .into_iter()
                    .map(|s| s.name)
                    .collect::<Vec<_>>()
                    .join(", "),
                album: song.albumname.unwrap_or_default(),
                // 这里腾讯给的是秒数, 转换一下
                length: song.interval * 1000,
                key: song.songmid,
            })
            .collect();
        Ok(song_list)
    }

    async fn fetch_lyrics(&self, song_id: &str) -> Result<LyricResult> {
        let url = Self::lyric_url(song_id);
        let response = match CLIENT
            .get(&url)
            .header("Referer", "https://y.qq.com/portal/player.html")
            .send()
            .await
        {
            Ok(response) => response,
            Err(err) => {
                warn!("qq 歌词获取失败: {}", err);
                return Ok(LyricResult::new());
            }
        };
        let status = response.status();
        if !status.is_success() {
            let e = response.text().await.unwrap_or_else(|e| format!("{e:?}"));
            warn!("qq 歌词请求失败: {status}, {e}");
            return Ok(LyricResult::new());
        }
        let result: serde_json::Value = match response.json().await {
            Ok(result) => result,
            Err(err) => {
                warn!("qq 歌词响应解析失败, 非 json 响应: {}", err);
                return Ok(LyricResult::new());
            }
        };
        if let Some(code) = result.get("code").and_then(serde_json::Value::as_i64)
            && code != 0
        {
            warn!("qq 歌词请求失败: code={code}");
            return Ok(LyricResult::new());
        }
        let result: QQLyricResponse = match serde_json::from_value(result) {
            Ok(result) => result,
            Err(err) => {
                warn!("qq 歌词响应解析失败: {}", err);
                return Ok(LyricResult::new());
            }
        };
        // 腾讯你是不是有点大病
        let lyric = if result.lyric.is_empty() || result.lyric.contains("此歌曲为没有填词的纯音乐")
        {
            None
        } else {
            Some(result.lyric)
        };
        let trans = if result.trans.is_empty() {
            None
        } else {
            Some(result.trans)
        };

        Ok(LyricResult { lyric, trans })
    }
}

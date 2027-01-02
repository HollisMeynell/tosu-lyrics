use super::{CLIENT, LyricResult, LyricSource, SongInfo, fetch::request_json};
use crate::error::{Error, Result};
use async_trait::async_trait;
use serde::Deserialize;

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
    trans: Option<String>,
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
            percent_encoding::utf8_percent_encode(song_id, percent_encoding::NON_ALPHANUMERIC)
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
        let request = CLIENT
            .get(&url)
            .header("Referer", "https://y.qq.com/portal/player.html");
        let result: QQResponse = request_json(self.name(), request).await?;

        if result.code != 0 {
            return Err(Error::SourceUnavailable(format!(
                "QQ 搜索失败: {}",
                result.code
            )));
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
                length: song.interval.saturating_mul(1000),
                key: song.songmid,
            })
            .collect();
        Ok(song_list)
    }

    async fn fetch_lyrics(&self, song_id: &str) -> Result<LyricResult> {
        let url = Self::lyric_url(song_id);
        let request = CLIENT
            .get(&url)
            .header("Referer", "https://y.qq.com/portal/player.html");
        let result: QQLyricResponse = request_json(self.name(), request).await?;
        if result.code != 0 {
            return Err(Error::SourceUnavailable(format!(
                "QQ 取词失败: {}",
                result.code
            )));
        }
        if result.lyric.contains("此歌曲为没有填词的纯音乐") {
            return Err(Error::NoLyrics);
        }
        LyricResult::new(Some(result.lyric), result.trans)
    }
}

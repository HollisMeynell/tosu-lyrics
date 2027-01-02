use serde::Serialize;
use serde_json::Value;

use crate::lyric::LyricLine;
use crate::model::shared::LyricTiming;
use crate::osu_source::OsuSongInfo;
use crate::service::lyric_content_service::Candidate;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongDto {
    pub bid: i64,
    pub sid: i64,
    pub title: String,
    pub artist: String,
    pub length: i32,
}

impl From<&OsuSongInfo> for SongDto {
    fn from(s: &OsuSongInfo) -> Self {
        Self {
            bid: s.bid,
            sid: s.sid,
            title: s.title_unicode.clone(),
            artist: s.artist_unicode.clone(),
            length: s.length,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLineDto {
    pub time: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
}

impl From<&LyricLine> for LyricLineDto {
    fn from(line: &LyricLine) -> Self {
        Self {
            time: (line.time * 1000.0).round() as i64,
            origin: line.origin.clone(),
            translation: line.translation.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceBinding {
    pub sid: i32,
    pub source: String,
    pub key: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentLyricResponse {
    pub song: SongDto,
    #[serde(flatten)]
    pub timing: LyricTiming,
    pub current: i32,
    pub next_time: i32,
    pub lyric: Vec<LyricLineDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceBinding>,
    pub generation: u64,
    pub has_upload: bool,
    pub upload_active: bool,
    pub lyric_state: crate::service::LyricState,
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultsResponse {
    pub generation: u64,
    pub total: usize,
    pub items: Vec<Candidate>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResponse {
    pub source: String,
    pub key: String,
    pub line_count: usize,
    pub lines: Vec<Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PutSourceResponse {
    pub ok: bool,
    pub source: Candidate,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSourceResponse {
    pub ok: bool,
    pub removed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimingResponse {
    pub ok: bool,
    #[serde(flatten)]
    pub timing: LyricTiming,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationCheckItem {
    pub source: String,
    pub key: String,
    pub has_lyric: bool,
    pub has_translation: bool,
    pub unavailable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationCheckResponse {
    pub items: Vec<TranslationCheckItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadLyricResponse {
    pub ok: bool,
    pub lines: usize,
    pub song: UploadSongInfo,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadSongInfo {
    pub bid: i32,
    pub sid: i32,
    pub title: String,
}

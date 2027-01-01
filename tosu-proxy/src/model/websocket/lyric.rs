pub use crate::model::shared::LyricLineData as LyricLinePayload;

use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SequenceType {
    Up,
    Down,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LyricPayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lyric: Option<Arc<[LyricLinePayload]>>,
    pub current: i32,
    pub next_time: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i32>,
    #[serde(default)]
    pub elapsed_time: i32,
    #[serde(default)]
    pub paused: bool,
    pub sequence: SequenceType,
}

impl Default for LyricPayload {
    fn default() -> Self {
        Self {
            lyric: None,
            current: 0,
            next_time: -1,
            duration_ms: None,
            elapsed_time: 0,
            paused: false,
            sequence: SequenceType::Up,
        }
    }
}

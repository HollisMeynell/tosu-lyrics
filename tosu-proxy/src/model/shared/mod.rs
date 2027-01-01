pub mod setting;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LyricTiming {
    pub offset: i32,
    pub speed: f64,
}

impl Default for LyricTiming {
    fn default() -> Self {
        Self {
            offset: 0,
            speed: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLineData {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
}

impl From<&crate::lyric::LyricLine> for LyricLineData {
    fn from(line: &crate::lyric::LyricLine) -> Self {
        Self {
            origin: line.origin.clone(),
            translation: line.translation.clone(),
        }
    }
}

pub mod setting;

use crate::lyric::{LyricLine, LyricWord};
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<LyricWord>,
}

impl LyricLineData {
    pub fn at_speed(line: &LyricLine, speed: f64) -> Self {
        let scale = |ms: u32| (f64::from(ms) / speed).round() as u32;
        Self {
            origin: line.origin.clone(),
            translation: line.translation.clone(),
            duration_ms: line.duration_ms.map(|ms| scale(ms).max(1)),
            words: line
                .words
                .iter()
                .map(|word| {
                    let start_ms = scale(word.start_ms);
                    LyricWord {
                        text: word.text.clone(),
                        start_ms,
                        duration_ms: word.duration_ms.map(|duration| {
                            (scale(word.start_ms.saturating_add(duration)) - start_ms).max(1)
                        }),
                    }
                })
                .collect(),
        }
    }
}

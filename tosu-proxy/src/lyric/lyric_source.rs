use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};

mod parse {
    use regex::Regex;
    use std::sync::LazyLock;

    static REG_LYRIC_LINE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\[([0-9]+):([0-9]+(?:[.:][0-9]+)?)](.+)").unwrap());

    pub(super) struct LyricRawLine {
        /// 秒
        pub(super) time: f32,
        pub(super) line: String,
    }

    impl From<LyricRawLine> for String {
        fn from(lyric: LyricRawLine) -> String {
            lyric.line
        }
    }

    fn parse_lyric_line(captures: &regex::Captures) -> LyricRawLine {
        let minutes: f32 = captures[1].parse().unwrap_or(0.0);
        // 网易云部分歌词使用冒号分隔小数秒，如 00:27:76 表示 27.76 秒。
        let seconds: f32 = captures[2].replace(':', ".").parse().unwrap_or(0.0);
        let line = captures[3].trim().to_string();
        let time = minutes * 60.0 + seconds;
        LyricRawLine { time, line }
    }
    pub fn parse_lyric_text_raw(lyric_text: &str) -> Vec<LyricRawLine> {
        let mut line_buffer = String::new();
        let mut result = vec![];
        fn parse_line(text: &str, data: &mut Vec<LyricRawLine>) {
            if let Some(caps) = REG_LYRIC_LINE.captures(text) {
                data.push(parse_lyric_line(&caps));
            }
        }
        for char in lyric_text.chars() {
            if char == '\n' {
                continue;
            }
            if char == '[' && !line_buffer.is_empty() {
                parse_line(&line_buffer, &mut result);
                line_buffer.clear();
            }
            line_buffer.push(char);
        }
        if !line_buffer.is_empty() {
            parse_line(&line_buffer, &mut result);
        }
        result
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    /// 秒
    pub time: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Lyric {
    lyrics: Vec<LyricLine>,
    /// 秒
    end_time: f32,
    cursor: usize,
}

impl Default for Lyric {
    fn default() -> Self {
        Self {
            lyrics: Vec::new(),
            end_time: -1.0,
            cursor: 0,
        }
    }
}

impl Lyric {
    pub fn from_json_cache(json: &[u8]) -> Result<Self> {
        let lyrics: Vec<LyricLine> = serde_json::from_slice(json)?;
        if lyrics.is_empty() {
            return Err(Error::from("缓存无效"));
        }
        let end_time = lyrics.last().map(|it| it.time).unwrap_or(-1.0);

        let result = Self {
            lyrics,
            end_time,
            cursor: 0,
        };
        Ok(result)
    }

    pub fn to_json_cache(&self) -> Result<Vec<u8>> {
        if self.lyrics.is_empty() {
            return Err(Error::LyricParse("can not serialize empty lyric"));
        }
        let cache = serde_json::to_string(self.get_lyrics())?;
        Ok(cache.into_bytes())
    }

    pub(crate) async fn parse_upload(text: String) -> Result<(String, Self)> {
        tokio::task::spawn_blocking(move || {
            let lyric = Self::parse(&text, None, None)?;
            if !lyric
                .lyrics
                .iter()
                .any(|line| line.origin.as_deref().is_some_and(|s| !s.is_empty()))
            {
                return Err(Error::LyricParse("没有有效的歌词正文"));
            }
            Ok((text, lyric))
        })
        .await
        .map_err(|_| Error::LyricParse("解析任务失败"))?
    }

    pub fn parse(lyric: &str, trans: Option<&str>, title: Option<&str>) -> Result<Self> {
        use parse::*;
        if lyric.trim().is_empty() {
            return Err(Error::LyricParse("empty lyric"));
        }
        let mut lyric_lines = parse_lyric_text_raw(lyric);
        if lyric_lines.is_empty() {
            return Err(Error::LyricParse("lyric is empty"));
        }
        if let Some(title) = title {
            lyric_lines.insert(
                0,
                LyricRawLine {
                    time: 0f32,
                    line: title.to_string(),
                },
            )
        }

        // 倒序上传时避免逐行插入移动整段歌词, 保持同时间戳的原有覆盖顺序.
        lyric_lines.sort_by(|a, b| a.time.total_cmp(&b.time));
        let mut lyric = Self::default();
        for LyricRawLine { time, line } in lyric_lines {
            if !time.is_finite() {
                return Err(Error::LyricParse("invalid time"));
            }
            if eq_f32(time, lyric.end_time)
                && let Some(last) = lyric.lyrics.last_mut()
            {
                last.origin = Some(line);
            } else {
                lyric.lyrics.push(LyricLine {
                    time,
                    origin: Some(line),
                    translation: None,
                });
                lyric.end_time = time;
            }
        }

        let Some(trans) = trans else {
            return Ok(lyric);
        };
        for tr in parse_lyric_text_raw(trans) {
            let index = lyric
                .lyrics
                .partition_point(|line| line.time < tr.time && !eq_f32(line.time, tr.time));
            if let Some(line) = lyric.lyrics.get_mut(index)
                && eq_f32(line.time, tr.time)
            {
                line.translation = Some(tr.into());
            }
        }
        Ok(lyric)
    }

    /// `time` 时间, 秒
    pub fn find_line(&self, time: f32) -> Option<(usize, &LyricLine)> {
        let cursor_time = self.lyrics.get(self.cursor)?.time;
        if eq_f32(cursor_time, time) {
            let ly = self.lyrics.get(self.cursor)?;
            return Some((self.cursor, ly));
        }

        if cursor_time > time {
            let (index, line) = self.lyrics[0..self.cursor]
                .iter()
                .enumerate()
                .rfind(|(_, v)| v.time <= time)?;
            Some((index, line))
        } else {
            let (index, line) = self.lyrics[self.cursor..]
                .iter()
                .enumerate()
                .find(|(_, v)| v.time > time)
                .map(|(i, _)| (i - 1, &self.lyrics[self.cursor + i - 1]))
                .unwrap_or((self.lyrics.len() - 1, self.lyrics.last()?));
            Some((index, line))
        }
    }

    pub fn get_line_by_index(&self, index: usize) -> Option<&LyricLine> {
        if index >= self.lyrics.len() {
            return None;
        }

        self.lyrics.get(index)
    }

    pub fn get_lyrics(&self) -> &[LyricLine] {
        &self.lyrics
    }

    pub fn get_cursor(&self) -> usize {
        self.cursor
    }
}

#[inline]
fn eq_f32(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mixed_netease_timestamps_and_translations() {
        let origin = "[00:00.00]作词信息\n[00:01.00]作曲信息\n[00:02.00]编曲信息\n[00:27:76]歌词一\n[01:01:54]歌词二\n[03:54:05]歌词三\n";
        let translation = "[by:字幕组]\n[00:27:76]翻译一\n[01:01.54]翻译二\n[03:54:05]翻译三\n";
        let lyric = Lyric::parse(origin, Some(translation), Some("歌曲标题")).unwrap();
        let lines = lyric.get_lyrics();
        assert_eq!(lines.len(), 6);
        for (line, time, origin, translation) in [
            (&lines[3], 27.76, "歌词一", "翻译一"),
            (&lines[4], 61.54, "歌词二", "翻译二"),
            (&lines[5], 234.05, "歌词三", "翻译三"),
        ] {
            assert!(eq_f32(line.time, time));
            assert_eq!(line.origin.as_deref(), Some(origin));
            assert_eq!(line.translation.as_deref(), Some(translation));
        }
        assert!(eq_f32(lyric.end_time, 234.05));
    }

    #[test]
    fn parses_fractional_seconds_with_different_precision() {
        let lyric = Lyric::parse("[00:01.5]一\n[00:02:05]二\n[00:03:005]三", None, None).unwrap();
        let times: Vec<_> = lyric.get_lyrics().iter().map(|line| line.time).collect();
        assert_eq!(times, vec![1.5, 2.05, 3.005]);
    }
}

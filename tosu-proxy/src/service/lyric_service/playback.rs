use super::*;

pub(super) const BEFORE_FIRST_LINE: i32 = i32::MIN;

pub enum TimingChange {
    Offset(i32),
    Speed(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameTime {
    pub current: i32,
    pub next_time: i32,
    pub(super) window_start: i32,
    pub(super) window_end: i32,
    pub(super) in_line: bool,
}

impl LyricTiming {
    pub(super) fn frame_at(self, lyric: &Lyric, now: i32) -> FrameTime {
        // 在音频时间轴上定位, 让偏移和动画时长始终以实际播放毫秒计.
        let start = |line: &LyricLine| {
            let ms = f64::from((line.time * 1000.0).round());
            ((ms / self.speed).round() as i32).saturating_sub(self.offset)
        };
        let lines = lyric.get_lyrics();
        let next = lines.partition_point(|line| start(line) <= now);
        let next_start = lines.get(next).map(start);
        FrameTime {
            current: next.saturating_sub(1) as i32,
            next_time: next_start.map_or(-1, |time| time.saturating_sub(now)),
            window_start: if next == 0 {
                BEFORE_FIRST_LINE
            } else {
                start(&lines[next - 1])
            },
            window_end: next_start.unwrap_or(i32::MAX),
            in_line: next > 0,
        }
    }
}

impl LyricService {
    pub(super) fn clear_state(&mut self) {
        self.now_lyric = None;
        self.now_index = usize::MAX;
        self.current_lyric_start_time = -1;
        self.current_lyric_end_time = -1;
        self.is_song_changed = true;
    }

    pub fn current_frame(&self) -> Option<FrameTime> {
        let lyric = self.now_lyric.as_ref()?;
        if lyric.get_lyrics().is_empty() {
            return None;
        }
        Some(self.timing.frame_at(lyric, self.now_time))
    }

    pub(super) fn apply_frame(&mut self, frame: &FrameTime) {
        self.now_index = if frame.in_line {
            frame.current as usize
        } else {
            usize::MAX
        };
        self.current_lyric_start_time = frame.window_start;
        self.current_lyric_end_time = frame.window_end;
        self.is_song_changed = false;
        self.clock_anchor = (self.now_time, Instant::now());
    }

    pub(super) fn display_payload(&self, frame: FrameTime, full: bool) -> LyricPayload {
        let lyric = if full {
            self.now_lyric
                .as_deref()
                .map(Lyric::get_lyrics)
                .map(|lines| {
                    lines
                        .iter()
                        .map(|line| LyricLinePayload::at_speed(line, self.timing.speed))
                        .collect()
                })
        } else {
            None
        };
        let duration_ms = if !frame.in_line {
            None
        } else if frame.next_time >= 0 {
            Some(frame.window_end.saturating_sub(frame.window_start))
        } else {
            self.song
                .as_ref()
                .filter(|song| song.length > 0)
                .map(|song| song.length.saturating_sub(frame.window_start))
                .filter(|&duration| duration > 0)
        };
        LyricPayload {
            lyric,
            current: frame.current,
            next_time: frame.next_time,
            duration_ms,
            elapsed_time: if frame.in_line {
                self.now_time.saturating_sub(frame.window_start).max(0)
            } else {
                -1
            },
            paused: self.paused,
            sequence: SequenceType::Up,
        }
    }

    pub(super) async fn push_now(&mut self) {
        let Some(frame) = self.current_frame() else {
            return;
        };
        self.apply_frame(&frame);
        let message: WebSocketMessage = self.display_payload(frame, true).into();
        ALL_SESSIONS.send_to_all_client(message.into()).await;
    }

    pub async fn time_next(&mut self, t: i32) -> Result<()> {
        let previous_time = self.now_time;
        self.now_time = t.max(0);

        // tosu 只提供播放位置. 同行内仅在暂停, 恢复或累计偏差明显时校时.
        let (position, instant) = self.clock_anchor;
        let drift = i64::from(self.now_time - position) - instant.elapsed().as_millis() as i64;
        let paused = self.now_time == previous_time && (self.paused || drift <= -200);
        let resync = paused != self.paused || (!paused && drift.abs() >= 200);
        self.paused = paused;
        let Some(lyric) = self.now_lyric.as_ref() else {
            if resync {
                self.clock_anchor = (self.now_time, Instant::now());
            }
            return Ok(());
        };

        if !resync
            && self.now_time >= self.current_lyric_start_time
            && self.now_time < self.current_lyric_end_time
        {
            return Ok(());
        }

        let frame = self.timing.frame_at(lyric, self.now_time);
        let prev_index = self.now_index;
        let target_index = if frame.in_line {
            frame.current as usize
        } else {
            usize::MAX
        };
        let full = self.is_song_changed;
        self.apply_frame(&frame);

        if !resync && !full && prev_index == target_index {
            return Ok(());
        }

        let mut ws_lyric = self.display_payload(frame, full);
        ws_lyric.sequence = if prev_index < target_index {
            SequenceType::Down
        } else {
            SequenceType::Up
        };

        let message: WebSocketMessage = ws_lyric.into();
        if full {
            ALL_SESSIONS.send_to_all_client(message.into()).await;
        } else {
            ALL_SESSIONS.send_progress(message.into()).await;
        }
        Ok(())
    }

    pub async fn set_timing(
        &mut self,
        bid: Option<i32>,
        change: TimingChange,
    ) -> Result<LyricTiming> {
        let Some(song) = &self.ident() else {
            return Err(Error::NoSong);
        };
        if bid.is_some_and(|bid| bid != song.bid) {
            return Err(Error::SongChanged);
        }
        if song.bid <= 0 {
            return Err(Error::InvalidParam("无法保存未提交谱面的校准".into()));
        }
        let mut timing = self.timing;
        match change {
            TimingChange::Offset(offset) => timing.offset = offset,
            TimingChange::Speed(speed) => {
                if !(0.25..=4.0).contains(&speed) {
                    return Err(Error::InvalidParam("歌词倍速应在 0.25 到 4 之间".into()));
                }
                timing.speed = speed;
            }
        }

        LyricConfigEntity::save_timing(song.bid, song.sid, &song.title, timing).await?;
        self.timing = timing;
        self.push_now().await;
        self.publish_state().await;
        Ok(timing)
    }
}

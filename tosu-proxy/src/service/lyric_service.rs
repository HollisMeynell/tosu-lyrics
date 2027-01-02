mod matching;
mod persistence;
mod playback;
#[cfg(test)]
mod test;

use crate::database::{
    LyricBindingEntity, LyricBlockEntity, LyricCacheEntity, LyricConfigEntity, LyricUploadEntity,
    database,
};
use crate::error::{Error, Result};
use crate::lyric::{Lyric, LyricLine, MatchQuery, SongInfo};
#[cfg(test)]
use crate::lyric::{LyricSource, NETEASE_LYRIC_SOURCE, QQ_LYRIC_SOURCE};
use crate::model::shared::LyricTiming;
use crate::model::websocket::WebSocketMessage;
use crate::model::websocket::lyric::{LyricLinePayload, LyricPayload, SequenceType};
use crate::model::websocket::setting::SettingPayload;
use crate::osu_source::OsuSongInfo;
use crate::server::ALL_SESSIONS;
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tracing::{debug, error};

pub(crate) use matching::CandidateList;
use matching::Candidates;
pub(crate) use persistence::SourceRequest;
pub use playback::{FrameTime, TimingChange};

type ServiceJob = Box<dyn for<'a> FnOnce(&'a mut LyricService) -> BoxFuture<'a, ()> + Send>;

pub struct LyricServiceHandle {
    sender: mpsc::Sender<ServiceJob>,
}

impl LyricServiceHandle {
    fn start() -> Self {
        let (sender, mut receiver) = mpsc::channel::<ServiceJob>(64);
        tokio::spawn(async move {
            let mut service = LyricService::new();
            while let Some(job) = receiver.recv().await {
                job(&mut service).await;
            }
        });
        Self { sender }
    }

    pub(crate) async fn call<R, F>(&self, operation: F) -> Result<R>
    where
        R: Send + 'static,
        F: for<'a> FnOnce(&'a mut LyricService) -> BoxFuture<'a, Result<R>> + Send + 'static,
    {
        let (reply, response) = oneshot::channel();
        self.sender
            .send(Box::new(move |service| {
                Box::pin(async move {
                    if !reply.is_closed() {
                        let result = operation(service).await;
                        let _ = reply.send(result);
                    }
                })
            }))
            .await
            .map_err(|_| Error::ServiceStopped)?;
        response.await.map_err(|_| Error::ServiceStopped)?
    }
}

pub static LYRIC_SERVICE: LazyLock<LyricServiceHandle> = LazyLock::new(LyricServiceHandle::start);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LyricState {
    Idle,
    Loading,
    Ok,
    None,
    Blocked,
    Cleared,
    Failed,
}

pub struct LyricSnapshot {
    pub song: Option<OsuSongInfo>,
    pub lyric: Option<Arc<Lyric>>,
    pub timing: LyricTiming,
    pub frame: Option<FrameTime>,
    pub generation: u64,
    pub state: LyricState,
    pub binding: Option<(String, String)>,
    pub upload: Option<bool>,
}

pub async fn lyric_service() -> Result<LyricSnapshot> {
    LYRIC_SERVICE
        .call(|svc| {
            Box::pin(async move {
                Ok(LyricSnapshot {
                    song: svc.song.clone(),
                    lyric: svc.now_lyric.clone(),
                    timing: svc.timing,
                    frame: svc.current_frame(),
                    generation: svc.generation,
                    state: svc.state,
                    binding: svc.binding.clone(),
                    upload: svc.upload,
                })
            })
        })
        .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SongTicket {
    pub bid: i32,
    pub sid: i32,
    pub generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SongIdent {
    bid: i32,
    sid: i32,
    title: String,
}

impl SongIdent {
    fn from_song(song: &OsuSongInfo) -> Self {
        Self {
            bid: i32::try_from(song.bid).unwrap_or(-1),
            sid: i32::try_from(song.sid).unwrap_or(-1),
            title: song.title_unicode.clone(),
        }
    }
}

pub struct LyricService {
    song: Option<OsuSongInfo>,
    state: LyricState,
    binding: Option<(String, String)>,
    upload: Option<bool>,
    cleared: bool,
    generation: u64,
    source_request: u64,
    search_request: u64,
    auto_candidates: Option<Arc<Candidates>>,
    manual_candidates: Option<Arc<Candidates>>,
    pending_song: Option<tokio::task::AbortHandle>,
    awaiting_length: bool,
    observed_at: Instant,
    now_lyric: Option<Arc<Lyric>>,
    timing: LyricTiming,
    now_time: i32,
    clock_anchor: (i32, Instant),
    paused: bool,
    now_index: usize,
    current_lyric_start_time: i32,
    current_lyric_end_time: i32,
    is_song_changed: bool,
}

impl LyricService {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            song: None,
            state: LyricState::Idle,
            binding: None,
            upload: None,
            cleared: false,
            generation: 0,
            source_request: 0,
            search_request: 0,
            auto_candidates: None,
            manual_candidates: None,
            pending_song: None,
            awaiting_length: false,
            observed_at: now,
            now_lyric: None,
            timing: LyricTiming::default(),
            now_time: 0,
            clock_anchor: (0, now),
            paused: false,
            now_index: usize::MAX,
            current_lyric_start_time: -1,
            current_lyric_end_time: -1,
            is_song_changed: true,
        }
    }

    fn ident(&self) -> Option<SongIdent> {
        self.song.as_ref().map(SongIdent::from_song)
    }

    pub(super) fn current_length(&self) -> i32 {
        self.song.as_ref().map_or(0, |song| song.length.max(0))
    }

    fn ticket(&self) -> Option<SongTicket> {
        let song = self.song.as_ref()?;
        Some(SongTicket {
            bid: song.bid.try_into().ok()?,
            sid: song.sid.try_into().ok()?,
            generation: self.generation,
        })
    }

    fn validate(&self, expected: SongTicket) -> Result<()> {
        if self.ticket() != Some(expected) {
            return Err(Error::SongChanged);
        }
        Ok(())
    }

    fn invalidate(&mut self) {
        if let Some(task) = self.pending_song.take() {
            task.abort();
        }
        self.generation = self.generation.wrapping_add(1);
    }

    fn replace_song(&mut self, song: Option<OsuSongInfo>) {
        self.invalidate();
        let generation = self.generation;
        *self = Self::new();
        self.generation = generation;
        if let Some(song) = song {
            self.now_time = song.now.max(0);
            self.clock_anchor.0 = self.now_time;
            self.awaiting_length = song.length < 0;
            self.song = Some(song);
            self.state = LyricState::Loading;
        }
    }

    pub(crate) async fn observe_song(&mut self, song: OsuSongInfo) {
        if (song.sid < 0 && song.artist == "nekodex")
            || i32::try_from(song.sid).is_err()
            || i32::try_from(song.bid).is_err()
        {
            self.song_clean().await;
            return;
        }
        debug!(bid = song.bid, sid = song.sid, "收到换歌事件");
        self.replace_song(Some(song));
        Self::broadcast_clear().await;
        if let Err(err) = self.restore_preferences().await {
            error!(%err, "读取当前歌曲配置失败");
            self.state = LyricState::Failed;
        }
        self.publish_state().await;
        self.schedule_load();
    }

    pub(crate) async fn audio_length(&mut self, bid: i64, sid: i64, length: i32) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        if !self.awaiting_length || (song.bid, song.sid) != (bid, sid) {
            return;
        }
        self.awaiting_length = false;
        song.length = length;
        if self.state == LyricState::Ok {
            self.push_now().await;
        }
        self.publish_state().await;
        self.schedule_load();
    }

    pub(crate) async fn song_clean(&mut self) {
        self.replace_song(None);
        Self::broadcast_clear().await;
        self.publish_state().await;
    }

    pub(crate) async fn clear_display(
        &mut self,
        expected: Option<SongTicket>,
        clear_cache: bool,
    ) -> Result<u64> {
        if let Some(target) = expected {
            self.validate(target)?;
        }
        let removed = if clear_cache {
            let target =
                expected.ok_or_else(|| Error::InvalidParam("清理缓存需要提供歌曲身份".into()))?;
            super::cache_service::delete_for_song(target.bid, target.sid).await?
        } else {
            0
        };
        self.invalidate();
        self.clear_state();
        self.cleared = true;
        if self.song.is_some() && self.state != LyricState::Blocked {
            self.state = LyricState::Cleared;
        }
        Self::broadcast_clear().await;
        self.publish_state().await;
        Ok(removed)
    }

    async fn show(&mut self, lyric: Lyric) {
        if self.state != LyricState::Blocked {
            self.state = LyricState::Ok;
            self.now_lyric = Some(Arc::new(lyric));
            self.push_now().await;
        }
        self.publish_state().await;
    }

    fn setting(key: &str, value: Option<Value>) -> WebSocketMessage {
        let mut payload = SettingPayload::new(key.to_owned());
        payload.value = value;
        payload.into()
    }

    fn state_messages(&self) -> [WebSocketMessage; 2] {
        let song = self.song.as_ref();
        [
            Self::setting(
                "setLyricLoading",
                Some(json!(self.state == LyricState::Loading)),
            ),
            Self::setting(
                "setLyricState",
                Some(json!({
                    "bid": song.map(|s| s.bid), "sid": song.map(|s| s.sid),
                    "generation": self.generation, "state": self.state,
                })),
            ),
        ]
    }

    async fn broadcast_clear() {
        ALL_SESSIONS
            .send_to_all_client(Self::setting("setClear", None).into())
            .await;
    }

    async fn publish_state(&self) {
        for message in self.state_messages() {
            ALL_SESSIONS.send_to_all_client(message.into()).await;
        }
    }

    fn candidates_ready(&self) -> WebSocketMessage {
        Self::setting("setCandidatesReady", Some(json!(self.ticket())))
    }

    pub(crate) async fn send_snapshot(&self, key: &str) {
        let frame = match self.current_frame() {
            Some(frame) => self.display_payload(frame, true).into(),
            None => Self::setting("setClear", None),
        };
        ALL_SESSIONS.send_message(key, frame.into()).await;
        for message in self.state_messages() {
            ALL_SESSIONS.send_message(key, message.into()).await;
        }
        if self.auto_candidates.is_some() && self.song.is_some() {
            ALL_SESSIONS
                .send_message(key, self.candidates_ready().into())
                .await;
        }
    }
}

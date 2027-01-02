use super::{OsuSongInfo, OsuSource, OsuState};
use crate::model::tosu_types::TosuApi;
use futures_util::{FutureExt, SinkExt, StreamExt};
use std::future::pending;
use std::path::PathBuf;
use tokio::sync::watch;
use tokio::time::{Duration, sleep, timeout};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, error, info, warn};

pub struct TosuWebsocketClient {
    url: String,
    reconnect_delay_ms: u64,
    connection_timeout_ms: u64,
    heartbeat_timeout_ms: u64,
}

impl OsuSource for TosuWebsocketClient {
    async fn start(self) {
        tokio::spawn(async move {
            loop {
                self.connect_and_process().await;
                sleep(Duration::from_millis(self.reconnect_delay_ms)).await;
            }
        });
    }
}

impl TosuWebsocketClient {
    pub fn new(url: &str) -> Self {
        Self::with_config(url, 1000, 5000, 3000)
    }

    pub(super) fn with_config(
        url: &str,
        reconnect_delay_ms: u64,
        connection_timeout_ms: u64,
        heartbeat_timeout_ms: u64,
    ) -> Self {
        Self {
            url: url.to_string(),
            reconnect_delay_ms,
            connection_timeout_ms,
            heartbeat_timeout_ms,
        }
    }

    async fn connect_and_process(&self) {
        debug!("正在连接到 Tosu WebSocket: {}", self.url);
        let connection = timeout(
            Duration::from_millis(self.connection_timeout_ms),
            connect_async(&self.url),
        )
        .await;
        let (ws, _) = match connection {
            Ok(Ok(ws)) => ws,
            Ok(Err(err)) => {
                error!("连接到 Tosu 失败: {err}");
                return;
            }
            Err(_) => {
                error!("连接到 Tosu 超时 ({}ms)", self.connection_timeout_ms);
                return;
            }
        };
        info!("已成功连接到 Tosu");
        let (mut sender, mut receiver) = ws.split();
        let (pong, mut heartbeat) = watch::channel(());
        let (frames, latest) = watch::channel(None);
        let read = async {
            let mut identity = (0, 0);
            let mut generation = 0_u64;
            while let Some(message) = receiver.next().await {
                match message {
                    Ok(Message::Text(text)) => match TosuApi::try_from(text.as_str()) {
                        Ok(data) => {
                            let next = if data.beatmap.id == 0 {
                                (0, 0)
                            } else {
                                (data.beatmap.id, data.beatmap.set)
                            };
                            if next != identity {
                                identity = next;
                                generation = generation.wrapping_add(1);
                            }
                            frames.send_replace(Some((generation, data)));
                        }
                        Err(err) => error!("无法解析 Tosu 消息: {err}"),
                    },
                    Ok(Message::Pong(_)) => {
                        pong.send_replace(());
                    }
                    Ok(Message::Close(_)) => break,
                    Err(err) => {
                        warn!("Tosu 连接中断: {err}");
                        break;
                    }
                    _ => {}
                }
            }
        };
        let ping = async {
            let limit = Duration::from_millis(self.heartbeat_timeout_ms);
            loop {
                sleep(Duration::from_secs(1)).await;
                heartbeat.borrow_and_update();
                if !matches!(
                    timeout(limit, sender.send(Message::Ping(Default::default()))).await,
                    Ok(Ok(()))
                ) || !matches!(timeout(limit, heartbeat.changed()).await, Ok(Ok(())))
                {
                    warn!("Tosu 心跳失败");
                    break;
                }
            }
        };
        tokio::select! {
            _ = read => {},
            _ = ping => {},
            _ = self.dispatch(latest) => {},
        }
        self.on_osu_state_change(OsuState::Clean).await;
    }

    async fn dispatch(&self, mut frames: watch::Receiver<Option<(u64, TosuApi)>>) {
        let mut active = 0;
        let mut scan = pending().boxed();
        loop {
            tokio::select! {
                change = frames.changed() => {
                    if change.is_err() { return; }
                    let event = {
                        let current = frames.borrow_and_update();
                        let Some((generation, data)) = current.as_ref() else { continue };
                        let map = &data.beatmap;
                        if active != *generation {
                            active = *generation;
                            if map.id == 0 {
                                scan = pending().boxed();
                                OsuState::Clean
                            } else {
                                scan = scan_audio(data.audio_path(), map.id, map.set).boxed();
                                OsuState::Song(song_info(data))
                            }
                        } else if map.id != 0 {
                            OsuState::Time(map.time.live)
                        } else {
                            continue;
                        }
                    };
                    self.on_osu_state_change(event).await;
                }
                event = &mut scan => {
                    scan = pending().boxed();
                    // 即使中间的 B 帧被合并, A -> B -> A 也不能复用第一次 A 的结果.
                    if frames.borrow().as_ref().is_some_and(|(generation, _)| *generation == active) {
                        self.on_osu_state_change(event).await;
                    }
                }
            }
        }
    }
}

fn song_info(data: &TosuApi) -> OsuSongInfo {
    let map = &data.beatmap;
    let display = |unicode: &Option<String>, fallback: &Option<String>| {
        unicode
            .as_ref()
            .filter(|s| !s.trim().is_empty())
            .or(fallback.as_ref())
            .cloned()
            .unwrap_or_default()
    };
    OsuSongInfo {
        bid: map.id,
        sid: map.set,
        length: -1,
        now: map.time.live,
        artist: map.artist.clone().unwrap_or_default(),
        artist_unicode: display(&map.artist_unicode, &map.artist),
        title: map.title.clone().unwrap_or_default(),
        title_unicode: display(&map.title_unicode, &map.title),
        source: map.source.clone().unwrap_or_default(),
    }
}

async fn scan_audio(path: PathBuf, bid: i64, sid: i64) -> OsuState {
    let length = match timeout(Duration::from_secs(3), crate::util::read_audio_length(path)).await {
        Ok(Ok(length)) => length,
        Ok(Err(err)) => {
            warn!(bid, "无法获取音频长度: {err}");
            -1
        }
        Err(_) => {
            warn!(bid, "获取音频长度超时");
            -1
        }
    };
    OsuState::AudioLength { bid, sid, length }
}

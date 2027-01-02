use crate::config::CONFIG_ENDPOINT_WEBSOCKET;
use crate::error::Result;
use crate::util::generate_random_string;
use futures_util::{SinkExt, StreamExt};
use salvo::websocket::{Message, WebSocket, WebSocketUpgrade};
use salvo::{Request, Response, Router, handler};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use tokio::sync::Notify;
use tokio::time::{Duration, timeout};
use tracing::warn;

pub static ALL_SESSIONS: LazyLock<WebsocketSession> = LazyLock::new(WebsocketSession::default);
const QUEUE_LIMIT: usize = 64;
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientSnapshot {
    pub key: String,
    pub identity: Option<String>,
    pub connected_at: i64,
    pub user_agent: Option<String>,
}

#[derive(Debug)]
struct SessionEntry {
    client: ClientSnapshot,
    queue: VecDeque<(Message, bool)>,
    ready: Arc<Notify>,
}

impl SessionEntry {
    fn enqueue(&mut self, message: Message, progress: bool) -> bool {
        // 只合并连续进度帧, 不跨过整帧, 清屏或其他事件.
        if progress && let Some((last, true)) = self.queue.back_mut() {
            *last = message;
            return true;
        }
        self.ready.notify_one();
        if self.queue.len() >= QUEUE_LIMIT {
            warn!(key = %self.client.key, "展示端队列已满, 断开连接");
            return false;
        }
        self.queue.push_back((message, progress));
        true
    }
}

struct Connection {
    key: String,
    ready: Arc<Notify>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        ALL_SESSIONS.lock().remove(&self.key);
    }
}

impl Connection {
    async fn next(&self) -> Option<Message> {
        loop {
            let item = ALL_SESSIONS.lock().get_mut(&self.key)?.queue.pop_front();
            if let Some((message, _)) = item {
                return Some(message);
            }
            self.ready.notified().await;
        }
    }
}

#[derive(Debug, Default)]
pub struct WebsocketSession(Mutex<HashMap<String, SessionEntry>>);

impl WebsocketSession {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, SessionEntry>> {
        self.0.lock().unwrap_or_else(|err| err.into_inner())
    }

    fn add_client(&self, identity: Option<String>, user_agent: Option<String>) -> Connection {
        let mut sessions = self.lock();
        let mut key = generate_random_string();
        while sessions.contains_key(&key) {
            key = generate_random_string();
        }
        let ready = Arc::new(Notify::new());
        let client = ClientSnapshot {
            key: key.clone(),
            identity,
            connected_at: sea_orm::sqlx::types::chrono::Utc::now().timestamp_millis(),
            user_agent,
        };
        sessions.insert(
            key.clone(),
            SessionEntry {
                client,
                queue: VecDeque::new(),
                ready: ready.clone(),
            },
        );
        Connection { key, ready }
    }

    pub async fn display_clients(&self) -> Vec<(String, ClientSnapshot)> {
        self.lock()
            .iter()
            .map(|(key, entry)| (key.clone(), entry.client.clone()))
            .collect()
    }

    pub async fn resolve_display_targets(&self, target: &str) -> Vec<String> {
        self.lock()
            .iter()
            .filter(|(key, entry)| {
                key.as_str() == target || entry.client.identity.as_deref() == Some(target)
            })
            .map(|(key, _)| key.clone())
            .collect()
    }

    pub async fn send_to_all_client(&self, message: Message) {
        self.lock()
            .retain(|_, entry| entry.enqueue(message.clone(), false));
    }

    pub async fn send_progress(&self, message: Message) {
        self.lock()
            .retain(|_, entry| entry.enqueue(message.clone(), true));
    }

    pub async fn send_to_one_client(&self, key: &str, message: Message) {
        self.send_message(key, message).await;
    }

    pub async fn send_message(&self, key: &str, message: Message) {
        let mut sessions = self.lock();
        if let Some(entry) = sessions.get_mut(key)
            && !entry.enqueue(message, false)
        {
            sessions.remove(key);
        }
    }

    pub async fn send_pong(&self, key: &str, message: Message) {
        self.send_message(key, Message::pong(message.as_bytes().to_vec()))
            .await;
    }
}

async fn handle_ws(ws: WebSocket, connection: Connection) {
    let (mut sender, mut receiver) = ws.split();
    let write = async {
        while let Some(message) = connection.next().await {
            if !matches!(
                timeout(WRITE_TIMEOUT, sender.send(message)).await,
                Ok(Ok(()))
            ) {
                warn!(key = %connection.key, "展示端发送失败或超时");
                break;
            }
        }
    };
    let read = async {
        while let Some(Ok(message)) = receiver.next().await {
            if message.is_close() {
                break;
            }
            if message.is_ping() {
                ALL_SESSIONS.send_pong(&connection.key, message).await;
            }
        }
    };
    tokio::select! {
        _ = write => {},
        _ = read => {},
    }
}

#[handler]
async fn connect(req: &mut Request, res: &mut Response) -> Result<()> {
    let identity = req
        .query::<String>("id")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 64);
    let user_agent = req
        .headers()
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(160).collect::<String>());
    WebSocketUpgrade::new()
        .upgrade(req, res, async move |ws| {
            let connection = crate::service::LYRIC_SERVICE
                .call(move |svc| {
                    Box::pin(async move {
                        let connection = ALL_SESSIONS.add_client(identity, user_agent);
                        crate::service::send_settings_snapshot(&connection.key).await;
                        svc.send_snapshot(&connection.key).await;
                        Ok(connection)
                    })
                })
                .await;
            match connection {
                Ok(connection) => handle_ws(ws, connection).await,
                Err(err) => warn!("无法初始化展示端快照: {err}"),
            }
        })
        .await?;
    Ok(())
}

pub fn get_ws_route() -> Router {
    Router::with_path(CONFIG_ENDPOINT_WEBSOCKET).goal(connect)
}

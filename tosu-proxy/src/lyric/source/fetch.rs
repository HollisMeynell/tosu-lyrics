use super::{Lyric, LyricResult, LyricSource, LyricSourceEnum};
use crate::error::{Error, Result};
use reqwest::RequestBuilder;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, OnceCell, Semaphore};

const CAPACITY: usize = 128;
const TTL: Duration = Duration::from_secs(60);
static REQUESTS: Semaphore = Semaphore::const_new(8);
static RETRY_AFTER: LazyLock<Mutex<HashMap<String, Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) async fn request_json<T: DeserializeOwned>(
    source: &str,
    request: RequestBuilder,
) -> Result<T> {
    let _permit = REQUESTS.acquire().await.map_err(|_| Error::Impossible)?;
    if RETRY_AFTER
        .lock()
        .await
        .get(source)
        .is_some_and(|&until| until > Instant::now())
    {
        return Err(Error::SourceUnavailable(format!(
            "{source} 请求受限, 请稍后重试"
        )));
    }
    let response = request.send().await.map_err(|err| {
        Error::SourceUnavailable(format!("{source} 请求失败: {}", err.without_url()))
    })?;
    if matches!(response.status().as_u16(), 429 | 503) {
        let seconds = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok()?.parse::<u32>().ok())
            .unwrap_or(1);
        let delay = Duration::from_secs(u64::from(seconds))
            + Duration::from_millis(rand::random_range(50..=250));
        RETRY_AFTER
            .lock()
            .await
            .insert(source.to_owned(), Instant::now() + delay);
    }
    if !response.status().is_success() {
        return Err(Error::SourceUnavailable(format!(
            "{source} HTTP {}",
            response.status()
        )));
    }
    response.json().await.map_err(|err| {
        Error::SourceUnavailable(format!("{source} 响应无效: {}", err.without_url()))
    })
}

pub(super) struct Fetched {
    pub(super) raw: LyricResult,
    pub(super) lyric: Lyric,
    at: Instant,
}

type Slot = Arc<OnceCell<Result<Arc<Fetched>>>>;
type Cache = HashMap<(String, String), Slot>;
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

async fn slot(source: &str, id: &str) -> Result<Slot> {
    let mut cache = CACHE.lock().await;
    cache.retain(|_, slot| match slot.get() {
        Some(Ok(value)) => value.at.elapsed() < TTL,
        Some(Err(_)) => false,
        // 初始化取消后, 仍在等待同一首歌的请求可以接手.
        None => Arc::strong_count(slot) > 1,
    });
    let key = (source.to_owned(), id.to_owned());
    if let Some(slot) = cache.get(&key) {
        return Ok(slot.clone());
    }
    if cache.len() >= CAPACITY {
        let oldest = cache
            .iter()
            .filter_map(|(key, slot)| Some((key, slot.get()?.as_ref().ok()?.at)))
            .min_by_key(|(_, at)| *at)
            .map(|(key, _)| key.clone())
            .ok_or_else(|| Error::SourceUnavailable("歌词请求繁忙, 请稍后重试".into()))?;
        cache.remove(&oldest);
    }
    Ok(cache.entry(key).or_default().clone())
}

impl LyricSourceEnum {
    pub(super) async fn fetch(&self, id: &str) -> Result<Arc<Fetched>> {
        if id.trim().is_empty() || id.len() > 256 {
            return Err(Error::InvalidParam("歌曲 ID 无效".into()));
        }
        let slot = slot(self.name(), id).await?;
        let result = slot
            .get_or_init(|| async {
                let raw = self.fetch_uncached(id).await?;
                let lyric = raw.parse()?;
                Ok(Arc::new(Fetched {
                    raw,
                    lyric,
                    at: Instant::now(),
                }))
            })
            .await;
        match result {
            Ok(value) => Ok(value.clone()),
            Err(Error::NoLyrics) => Err(Error::NoLyrics),
            Err(Error::LyricParse(message)) => Err(Error::LyricParse(message)),
            Err(Error::InvalidParam(message)) => Err(Error::InvalidParam(message.clone())),
            Err(Error::SourceUnavailable(message)) => {
                Err(Error::SourceUnavailable(message.clone()))
            }
            Err(err) => Err(Error::SourceUnavailable(err.to_string())),
        }
    }

    pub async fn lyric(&self, id: &str) -> Result<Lyric> {
        Ok(self.fetch(id).await?.lyric.clone())
    }
}

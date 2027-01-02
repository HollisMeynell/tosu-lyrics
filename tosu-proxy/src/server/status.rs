use crate::config::{
    CONFIG_ENDPOINT_DISPLAY, CONFIG_ENDPOINT_DISPLAY_CLEAR, CONFIG_ENDPOINT_STATUS,
};
use crate::error::{Error, Result};
use crate::model::http::status::{StatusLyric, StatusResponse, StatusSong};
use crate::service::{LYRIC_SERVICE, LyricState, SongTicket, lyric_service};
use salvo::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

#[handler]
async fn get_status() -> Result<Json<StatusResponse>> {
    let snapshot = lyric_service().await?;
    let lyric = match (snapshot.frame, snapshot.lyric) {
        (Some(frame), Some(lyric)) => {
            StatusLyric::loaded(lyric.get_lyrics().len(), frame.current, frame.next_time)
        }
        _ => StatusLyric::empty(snapshot.state == LyricState::Cleared),
    };
    Ok(Json(StatusResponse {
        song: snapshot.song.map(|s| StatusSong {
            bid: s.bid,
            sid: s.sid,
            title: s.title_unicode,
            artist: s.artist_unicode,
            length: s.length,
        }),
        lyric,
        timing: snapshot.timing,
        blocked: snapshot.state == LyricState::Blocked,
        generation: snapshot.generation,
        lyric_state: snapshot.state,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClearBody {
    #[serde(flatten)]
    target: SongTicket,
    #[serde(default)]
    clear_cache: bool,
}

#[handler]
async fn clear_display(req: &mut Request) -> Result<Json<Value>> {
    let payload = req
        .payload()
        .await
        .map_err(|_| Error::InvalidParam("无法读取清屏请求".into()))?;
    let (target, clear_cache) = if payload.is_empty() {
        (None, false)
    } else {
        let body: ClearBody = serde_json::from_slice(payload)
            .map_err(|_| Error::InvalidParam("请提供 bid, sid 和 generation".into()))?;
        (Some(body.target), body.clear_cache)
    };
    let removed = LYRIC_SERVICE
        .call(move |svc| Box::pin(svc.clear_display(target, clear_cache)))
        .await?;
    Ok(Json(json!({ "ok": true, "removed": removed })))
}

pub fn get_status_route() -> Router {
    Router::with_path(CONFIG_ENDPOINT_STATUS).get(get_status)
}

pub fn get_display_route() -> Router {
    Router::with_path(CONFIG_ENDPOINT_DISPLAY)
        .push(Router::with_path(CONFIG_ENDPOINT_DISPLAY_CLEAR).post(clear_display))
}

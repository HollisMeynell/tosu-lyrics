use super::lyric::{delete_upload, enable_upload, song_query, upload_lyric};
use super::response::{CODE_NO_SONG, render_error};
use crate::config::{
    CONFIG_ENDPOINT_LYRICS, CONFIG_ENDPOINT_LYRICS_CURRENT, CONFIG_ENDPOINT_LYRICS_OFFSET,
    CONFIG_ENDPOINT_LYRICS_PREVIEW, CONFIG_ENDPOINT_LYRICS_SEARCH,
    CONFIG_ENDPOINT_LYRICS_SEARCH_RESULTS, CONFIG_ENDPOINT_LYRICS_SOURCE,
    CONFIG_ENDPOINT_LYRICS_SPEED, CONFIG_ENDPOINT_LYRICS_TRANSLATION_CHECK,
    CONFIG_ENDPOINT_LYRICS_UPLOAD,
};
use crate::error::{Error, Result};
use crate::model::http::lyrics::{
    CurrentLyricResponse, DeleteSourceResponse, LyricLineDto, PreviewResponse, PutSourceResponse,
    SearchResultsResponse, SongDto, SourceBinding, TimingResponse, TranslationCheckResponse,
};
use crate::service::{
    LyricState, SongTicket, TimingChange, lyric_content_service as content, lyric_service,
};
use salvo::http::StatusCode;
use salvo::prelude::*;
use serde::Deserialize;

#[handler]
async fn get_current(res: &mut Response) -> Result<()> {
    let snapshot = lyric_service().await?;
    let Some(song) = snapshot.song.as_ref() else {
        render_error(
            res,
            StatusCode::NOT_FOUND,
            CODE_NO_SONG,
            "当前没有播放中的歌曲",
        );
        return Ok(());
    };
    res.render(Json(CurrentLyricResponse {
        song: SongDto::from(song),
        generation: snapshot.generation,
        timing: snapshot.timing,
        current: snapshot.frame.map_or(-1, |f| f.current),
        next_time: snapshot.frame.map_or(-1, |f| f.next_time),
        lyric: snapshot
            .lyric
            .as_ref()
            .map(|l| l.get_lyrics().iter().map(LyricLineDto::from).collect())
            .unwrap_or_default(),
        source: snapshot.binding.map(|(source, key)| SourceBinding {
            sid: song.sid as i32,
            source,
            key,
        }),
        has_upload: snapshot.upload.is_some(),
        upload_active: snapshot.upload == Some(true),
        lyric_state: snapshot.state,
        blocked: snapshot.state == LyricState::Blocked,
    }));
    Ok(())
}

#[handler]
async fn get_search_results(req: &mut Request) -> Result<Json<SearchResultsResponse>> {
    let (generation, items) = content::candidates(req.query("auto").unwrap_or(false)).await?;
    Ok(Json(SearchResultsResponse {
        generation,
        total: items.len(),
        items,
    }))
}

#[derive(Deserialize)]
struct SearchBody {
    title: Option<String>,
    artist: Option<String>,
}

#[handler]
async fn post_search(req: &mut Request) -> Result<Json<SearchResultsResponse>> {
    let raw = req
        .payload()
        .await
        .map_err(|_| Error::InvalidParam("无法读取搜索参数".into()))?;
    let body = if raw.is_empty() {
        SearchBody {
            title: None,
            artist: None,
        }
    } else {
        serde_json::from_slice(raw).map_err(|_| Error::InvalidParam("搜索参数无效".into()))?
    };
    let (generation, items) = content::search(body.title, body.artist).await?;
    Ok(Json(SearchResultsResponse {
        generation,
        total: items.len(),
        items,
    }))
}

#[derive(Deserialize)]
struct PreviewQuery {
    source: String,
    key: String,
}

#[handler]
async fn get_preview(req: &mut Request) -> Result<Json<PreviewResponse>> {
    let query = req
        .parse_queries::<PreviewQuery>()
        .map_err(|_| Error::InvalidParam("必须同时提供 source 与 key".into()))?;
    let preview = content::preview(&query.source, &query.key).await?;
    Ok(Json(PreviewResponse {
        source: preview.source,
        key: preview.key,
        line_count: preview.line_count,
        lines: preview.lines,
    }))
}

#[derive(Deserialize)]
struct SourceBody {
    #[serde(flatten)]
    target: SongTicket,
    source: String,
    key: String,
}

async fn parse_body<T: serde::de::DeserializeOwned>(req: &mut Request) -> Result<T> {
    req.parse_json()
        .await
        .map_err(|_| Error::InvalidParam("请求体格式或参数无效".into()))
}

#[handler]
async fn put_source(req: &mut Request) -> Result<Json<PutSourceResponse>> {
    let body = parse_body::<SourceBody>(req).await?;
    if body.source.trim().is_empty() || body.key.trim().is_empty() {
        return Err(Error::InvalidParam("source 与 key 都不能为空".into()));
    }
    let source = content::apply_source(body.target, body.source, body.key).await?;
    Ok(Json(PutSourceResponse { ok: true, source }))
}

#[handler]
async fn delete_source(req: &mut Request) -> Result<Json<DeleteSourceResponse>> {
    let removed = content::clear_source(song_query(req)?).await?;
    Ok(Json(DeleteSourceResponse { ok: true, removed }))
}

#[derive(Deserialize)]
struct OffsetBody {
    bid: Option<i32>,
    offset: i32,
}

#[derive(Deserialize)]
struct SpeedBody {
    bid: Option<i32>,
    speed: f64,
}

async fn apply_timing(bid: Option<i32>, change: TimingChange) -> Result<Json<TimingResponse>> {
    let timing = content::set_timing(bid, change).await?;
    Ok(Json(TimingResponse { ok: true, timing }))
}

#[handler]
async fn put_offset(req: &mut Request) -> Result<Json<TimingResponse>> {
    let body = parse_body::<OffsetBody>(req).await?;
    apply_timing(body.bid, TimingChange::Offset(body.offset)).await
}

#[handler]
async fn put_speed(req: &mut Request) -> Result<Json<TimingResponse>> {
    let body = parse_body::<SpeedBody>(req).await?;
    apply_timing(body.bid, TimingChange::Speed(body.speed)).await
}

#[handler]
async fn post_translation_check(req: &mut Request) -> Result<Json<TranslationCheckResponse>> {
    #[derive(Deserialize)]
    struct Body {
        items: Vec<PreviewQuery>,
    }
    let body = parse_body::<Body>(req).await?;
    if body.items.len() > 60 {
        return Err(Error::InvalidParam("一次最多检查 60 个候选".into()));
    }
    let input = body.items.into_iter().map(|i| (i.source, i.key)).collect();
    let items = content::check_translations(input).await;
    Ok(Json(TranslationCheckResponse { items }))
}

pub fn get_lyrics_route() -> Router {
    Router::with_path(CONFIG_ENDPOINT_LYRICS)
        .push(Router::with_path(CONFIG_ENDPOINT_LYRICS_CURRENT).get(get_current))
        .push(Router::with_path(CONFIG_ENDPOINT_LYRICS_SEARCH_RESULTS).get(get_search_results))
        .push(Router::with_path(CONFIG_ENDPOINT_LYRICS_SEARCH).post(post_search))
        .push(Router::with_path(CONFIG_ENDPOINT_LYRICS_PREVIEW).get(get_preview))
        .push(
            Router::with_path(CONFIG_ENDPOINT_LYRICS_SOURCE)
                .put(put_source)
                .delete(delete_source),
        )
        .push(Router::with_path(CONFIG_ENDPOINT_LYRICS_OFFSET).put(put_offset))
        .push(Router::with_path(CONFIG_ENDPOINT_LYRICS_SPEED).put(put_speed))
        .push(
            Router::with_path(CONFIG_ENDPOINT_LYRICS_UPLOAD)
                .post(upload_lyric)
                .put(enable_upload)
                .delete(delete_upload),
        )
        .push(
            Router::with_path(CONFIG_ENDPOINT_LYRICS_TRANSLATION_CHECK)
                .post(post_translation_check),
        )
}

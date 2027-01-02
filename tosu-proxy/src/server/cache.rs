use crate::config::{
    CONFIG_ENDPOINT_CACHE, CONFIG_ENDPOINT_CACHE_CLEANUP, CONFIG_ENDPOINT_CACHE_COUNT,
    CONFIG_ENDPOINT_CACHE_CURRENT, CONFIG_ENDPOINT_CACHE_TTL,
};
use crate::model::http::cache::{CleanupResponse, CountResponse, RemovedResponse, TtlResponse};
use crate::server::response::{CODE_INVALID_PARAM, render_error, render_service_error};
use crate::service::cache_service;
use salvo::http::StatusCode;
use salvo::prelude::*;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct PageQuery {
    page: Option<u64>,
    size: Option<u64>,
    q: Option<String>,
}

#[handler]
async fn list_cache(req: &mut Request, res: &mut Response) {
    let Ok(query) = req.parse_queries::<PageQuery>() else {
        render_error(
            res,
            StatusCode::BAD_REQUEST,
            CODE_INVALID_PARAM,
            "缓存分页参数无效",
        );
        return;
    };
    match cache_service::page(
        query.q.as_deref(),
        query.page.unwrap_or(1),
        query.size.unwrap_or(20),
    )
    .await
    {
        Ok(page) => res.render(Json(page)),
        Err(err) => render_service_error(res, err),
    }
}

#[handler]
async fn count_cache(res: &mut Response) {
    match cache_service::count().await {
        Ok(total) => res.render(Json(CountResponse { total })),
        Err(err) => render_service_error(res, err),
    }
}

#[handler]
async fn delete_cache(req: &mut Request, res: &mut Response) {
    let Some(bid) = req.param::<i32>("bid") else {
        render_error(
            res,
            StatusCode::BAD_REQUEST,
            CODE_INVALID_PARAM,
            "路径参数 bid 必须是整数",
        );
        return;
    };
    match cache_service::delete(bid).await {
        Ok(removed) => res.render(Json(RemovedResponse {
            removed: if removed { 1 } else { 0 },
        })),
        Err(err) => render_service_error(res, err),
    }
}

#[handler]
async fn delete_title(req: &mut Request, res: &mut Response) {
    let titles = req.queries().get_vec("title");
    let Some([title]) = titles.map(Vec::as_slice) else {
        render_error(
            res,
            StatusCode::BAD_REQUEST,
            CODE_INVALID_PARAM,
            "请提供一个标题",
        );
        return;
    };
    match cache_service::delete_by_title(title).await {
        Ok(removed) => res.render(Json(RemovedResponse { removed })),
        Err(err) => render_service_error(res, err),
    }
}

#[handler]
async fn clear_cache(res: &mut Response) {
    match cache_service::clear().await {
        Ok(removed) => res.render(Json(RemovedResponse { removed })),
        Err(err) => render_service_error(res, err),
    }
}

#[handler]
async fn cleanup_cache(res: &mut Response) {
    match cache_service::purge_expired().await {
        Ok(removed) => res.render(Json(CleanupResponse {
            removed,
            ttl_ms: cache_service::ttl_ms(),
        })),
        Err(err) => render_service_error(res, err),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TtlPatch {
    ttl_hours: i64,
}

/// 设置缓存过期时间（小时）；0 表示永不过期
#[handler]
async fn set_cache_ttl(req: &mut Request, res: &mut Response) {
    let Ok(body) = req.parse_json::<TtlPatch>().await else {
        render_error(
            res,
            StatusCode::BAD_REQUEST,
            CODE_INVALID_PARAM,
            "请求体必须是包含 ttlHours 的 JSON",
        );
        return;
    };
    if !(0..=cache_service::MAX_TTL_HOURS).contains(&body.ttl_hours) {
        render_error(
            res,
            StatusCode::BAD_REQUEST,
            CODE_INVALID_PARAM,
            format!(
                "ttlHours 必须在 0~{} 之间（0 表示永不过期）",
                cache_service::MAX_TTL_HOURS
            ),
        );
        return;
    }
    match cache_service::set_ttl_hours(body.ttl_hours).await {
        Ok(ttl_ms) => res.render(Json(TtlResponse { ttl_ms })),
        Err(err) => render_service_error(res, err),
    }
}

/// 删除**当前播放歌曲**的歌词缓存；身份由服务端解析，调用方不传 bid/sid。
#[handler]
async fn delete_current_cache(res: &mut Response) {
    match crate::service::LYRIC_SERVICE
        .call(|svc| Box::pin(svc.delete_current_cache()))
        .await
    {
        Ok(removed) => res.render(Json(RemovedResponse { removed })),
        Err(err) => render_service_error(res, err),
    }
}

pub fn get_cache_route() -> Router {
    Router::with_path(CONFIG_ENDPOINT_CACHE)
        .get(list_cache)
        .delete(delete_title)
        .push(Router::with_path("all").delete(clear_cache))
        .push(Router::with_path(CONFIG_ENDPOINT_CACHE_COUNT).get(count_cache))
        .push(Router::with_path(CONFIG_ENDPOINT_CACHE_CLEANUP).post(cleanup_cache))
        .push(Router::with_path(CONFIG_ENDPOINT_CACHE_TTL).patch(set_cache_ttl))
        .push(Router::with_path(CONFIG_ENDPOINT_CACHE_CURRENT).delete(delete_current_cache))
        .push(Router::with_path("{bid}").delete(delete_cache))
}

use crate::config::{CONFIG_ENDPOINT_LYRIC, CONFIG_ENDPOINT_LYRIC_UPLOAD};
use crate::error::{Error, Result};
use crate::lyric::Lyric;
use crate::model::http::lyrics::{DeleteSourceResponse, UploadLyricResponse, UploadSongInfo};
use crate::service::{SongTicket, lyric_content_service as content};
use salvo::prelude::*;
use serde_json::{Value, json};

const MAX_UPLOAD_BYTES: usize = 1024 * 1024;

pub(super) fn song_query(req: &mut Request) -> Result<SongTicket> {
    req.parse_queries()
        .map_err(|_| Error::InvalidParam("请提供 bid, sid 和 generation".into()))
}

async fn read_payload(req: &mut Request) -> Result<String> {
    let multipart = req
        .content_type()
        .is_some_and(|mime| mime.type_() == "multipart");
    let limit = MAX_UPLOAD_BYTES + if multipart { 64 * 1024 } else { 0 };
    req.set_secure_max_size(limit);
    if req
        .header::<usize>("content-length")
        .is_some_and(|len| len > limit)
    {
        return Err(Error::UploadTooLarge);
    }
    let mut bytes = if multipart {
        let file = req
            .try_first_file()
            .await
            .map_err(|_| Error::InvalidParam("无法读取上传内容, 请检查文件和大小".into()))?
            .ok_or_else(|| Error::InvalidParam("请上传 LRC 文件".into()))?;
        tokio::fs::read(file.path()).await?
    } else {
        req.payload()
            .await
            .map_err(|_| Error::InvalidParam("读取上传内容失败".into()))?
            .to_vec()
    };
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err(Error::UploadTooLarge);
    }
    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        bytes.drain(..3);
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::InvalidParam("歌词文件必须是 UTF-8 编码".into()))?;
    if text.trim().is_empty() {
        return Err(Error::InvalidParam("上传内容为空".into()));
    }
    Ok(text)
}

#[handler]
pub(super) async fn upload_lyric(req: &mut Request) -> Result<Json<UploadLyricResponse>> {
    let target = song_query(req)?;
    let request = content::begin_source(target).await?;
    let text = read_payload(req).await?;
    let (text, lyric) = Lyric::parse_upload(text).await?;
    let lines = lyric.get_lyrics().len();
    let title = content::upload(request, Some(text), lyric).await?;
    Ok(Json(UploadLyricResponse {
        ok: true,
        lines,
        song: UploadSongInfo {
            bid: target.bid,
            sid: target.sid,
            title,
        },
    }))
}

#[handler]
pub(super) async fn enable_upload(req: &mut Request) -> Result<Json<Value>> {
    content::enable_upload(song_query(req)?).await?;
    Ok(Json(json!({ "ok": true })))
}

#[handler]
pub(super) async fn delete_upload(req: &mut Request) -> Result<Json<DeleteSourceResponse>> {
    let removed = content::delete_upload(song_query(req)?).await?;
    Ok(Json(DeleteSourceResponse { ok: true, removed }))
}

pub fn get_lyric_route() -> Router {
    Router::with_path(CONFIG_ENDPOINT_LYRIC)
        .push(Router::with_path(CONFIG_ENDPOINT_LYRIC_UPLOAD).post(upload_lyric))
}

use crate::error::Error;
use salvo::http::StatusCode;
use salvo::prelude::*;
use serde_json::{Value, json};

pub const CODE_INVALID_PARAM: &str = "invalid_param";
pub const CODE_NO_SONG: &str = "no_song";
pub const CODE_NO_LYRIC: &str = "no_lyric";
pub const CODE_NOT_FOUND: &str = "not_found";
pub const CODE_WRITE_FAILED: &str = "write_failed";
pub const CODE_SONG_CHANGED: &str = "song_changed";
pub const CODE_SOURCE_FAILED: &str = "source_failed";
pub const CODE_INTERNAL: &str = "internal";

pub fn error_body(code: &str, message: impl Into<String>) -> Value {
    json!({ "error": { "code": code, "message": message.into() } })
}

pub fn render_error(
    res: &mut Response,
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
) {
    res.status_code(status);
    res.render(Json(error_body(code, message)));
}

pub fn render_service_error(res: &mut Response, err: Error) {
    let (status, code) = match &err {
        Error::NoSong => (StatusCode::CONFLICT, CODE_NO_SONG),
        Error::SongChanged => (StatusCode::CONFLICT, CODE_SONG_CHANGED),
        Error::NoUpload => (StatusCode::NOT_FOUND, CODE_NOT_FOUND),
        Error::UploadTooLarge => (StatusCode::PAYLOAD_TOO_LARGE, CODE_INVALID_PARAM),
        Error::NoLyrics => (StatusCode::UNPROCESSABLE_ENTITY, CODE_NO_LYRIC),
        Error::LyricParse(_) => (StatusCode::UNPROCESSABLE_ENTITY, "lyric_parse"),
        Error::SourceUnavailable(_) | Error::Request(_) => {
            (StatusCode::BAD_GATEWAY, CODE_SOURCE_FAILED)
        }
        Error::Database(_) | Error::Io(_) => (StatusCode::INTERNAL_SERVER_ERROR, CODE_WRITE_FAILED),
        Error::InvalidParam(_) => (StatusCode::BAD_REQUEST, CODE_INVALID_PARAM),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, CODE_INTERNAL),
    };
    if status.is_server_error() {
        tracing::error!(%err, code, "请求处理失败");
        let message = match code {
            CODE_SOURCE_FAILED => "歌词来源暂时不可用, 请稍后重试",
            CODE_WRITE_FAILED => "存储操作失败, 请检查日志",
            _ => "服务器内部错误, 请检查日志",
        };
        render_error(res, status, code, message);
    } else {
        render_error(res, status, code, err.to_string());
    }
}

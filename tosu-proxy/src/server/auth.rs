use super::response::render_error;
use rand::distr::{Alphanumeric, SampleString};
use salvo::http::header::{AUTHORIZATION, CACHE_CONTROL, HOST, ORIGIN, WWW_AUTHENTICATE};
use salvo::http::headers::{Authorization, HeaderMapExt, authorization::Basic};
use salvo::http::uri::Authority;
use salvo::http::{HeaderValue, StatusCode};
use salvo::prelude::*;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::net::IpAddr;
use std::sync::Arc;

const PASSWORD_FILE: &str = "admin-password.txt";

#[derive(Clone)]
pub(super) struct AdminAuth(Arc<str>);

impl AdminAuth {
    pub(super) fn load() -> io::Result<Self> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let password = match options.open(PASSWORD_FILE) {
            Ok(mut file) => {
                let password = Alphanumeric.sample_string(&mut rand::rng(), 32);
                writeln!(file, "{password}")?;
                file.sync_all()?;
                password
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                fs::read_to_string(PASSWORD_FILE)?
            }
            Err(err) => return Err(err),
        };
        let password = password.strip_suffix('\n').unwrap_or(&password);
        let password = password.strip_suffix('\r').unwrap_or(password);
        if !(12..=128).contains(&password.len()) || !password.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "密码必须为 12-128 位非空格可见 ASCII 字符",
            ));
        }
        Ok(Self(password.into()))
    }

    fn authenticated(&self, req: &Request) -> bool {
        let headers = req.headers();
        headers.get_all(AUTHORIZATION).iter().count() == 1
            && headers
                .typed_get::<Authorization<Basic>>()
                .is_some_and(|auth| {
                    auth.username() == "admin" && auth.password() == self.0.as_ref()
                })
    }
}

fn loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.to_canonical().is_loopback())
}

// 本机免登录只认 TCP 对端和 Host, 不使用代理转发头.
fn local_request(req: &Request) -> Option<bool> {
    let headers = req.headers();
    let host = match headers.get(HOST) {
        Some(value) => value.to_str().ok()?,
        None => req.uri().authority()?.as_str(),
    };
    let authority = host.parse::<Authority>().ok()?;
    if host.contains('@')
        || headers.get_all(HOST).iter().count() > 1
        || req.uri().authority().is_some_and(|a| a != &authority)
    {
        return None;
    }
    let name = authority.host();
    let local_host = loopback(name);
    if !local_host
        && name.trim_matches(['[', ']']).parse::<IpAddr>().is_err()
        && !name.eq_ignore_ascii_case(&crate::config::GLOBAL_CONFIG.server)
    {
        return None;
    }
    let local = local_host && req.remote_addr().ip()?.to_canonical().is_loopback();
    if let Some(origin) = headers.get(ORIGIN) {
        let origin = origin
            .to_str()
            .ok()?
            .strip_prefix("http://")?
            .parse::<Authority>()
            .ok()?;
        // Vite 会改写 Host, 但保留本机浏览器的 Origin.
        let vite = local
            && loopback(origin.host())
            && headers
                .get("sec-fetch-site")
                .is_some_and(|v| v == "same-origin");
        if headers.get_all(ORIGIN).iter().count() != 1
            || origin.as_str().contains('@')
            || (origin != authority && !vite)
        {
            return None;
        }
    } else if headers
        .get("sec-fetch-site")
        .is_some_and(|v| v == "cross-site" || v == "same-site")
        && !headers
            .get("sec-fetch-mode")
            .is_some_and(|v| v == "navigate")
    {
        return None;
    }
    Some(local)
}

pub(super) fn is_controller(req: &Request, _: &Depot) -> bool {
    let path = percent_encoding::percent_decode_str(req.uri().path()).decode_utf8_lossy();
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    segments
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case("lyrics"))
        && segments
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("controller"))
}

pub(super) fn is_local(req: &Request) -> bool {
    local_request(req) == Some(true)
}

#[async_trait]
impl Handler for AdminAuth {
    async fn handle(
        &self,
        req: &mut Request,
        depot: &mut Depot,
        res: &mut Response,
        ctrl: &mut FlowCtrl,
    ) {
        res.headers_mut()
            .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        match local_request(req) {
            Some(true) => (),
            Some(false) if self.authenticated(req) => (),
            Some(false) => {
                res.headers_mut().insert(
                    WWW_AUTHENTICATE,
                    HeaderValue::from_static("Basic realm=\"tosu-lyrics\""),
                );
                render_error(
                    res,
                    StatusCode::UNAUTHORIZED,
                    "unauthorized",
                    "需要管理员身份验证",
                );
                ctrl.skip_rest();
                return;
            }
            None => {
                render_error(
                    res,
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "不允许的管理请求来源",
                );
                ctrl.skip_rest();
                return;
            }
        }
        ctrl.call_next(req, depot, res).await;
    }
}

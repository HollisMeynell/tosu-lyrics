use tosu_proxy::*;
use tracing::info;

fn main() -> error::Result<()> {
    let dir = server::ensure_runtime_dir()?;
    let temp = dir.join("temp");
    std::fs::create_dir_all(&temp).map_err(|err| {
        error::Error::Runtime(format!("无法创建临时目录 {}: {err}", temp.display()))
    })?;
    // SAFETY: 此时仍为单线程, 尚未启动 Tokio 和日志写入线程.
    unsafe {
        std::env::set_var("TMP", &temp);
        std::env::set_var("TEMP", &temp);
        std::env::set_var("TMPDIR", &temp);
    }
    run(dir)
}

#[tokio::main]
async fn run(dir: std::path::PathBuf) -> error::Result<()> {
    let _log_guard = config::GLOBAL_CONFIG.init_logger();
    info!("运行目录: {}", dir.display());
    database::init_database().await?;
    setting::init_setting().await?;
    service::init_service().await?;
    let result = server::start_server().await;
    database::close().await;
    if let Err(err) = &result {
        tracing::error!("Web 服务失败: {err}");
    }
    result
}

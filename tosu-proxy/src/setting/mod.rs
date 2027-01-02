use super::model::shared::setting::LyricSettings;
use std::sync::OnceLock;
use tokio::sync::RwLock;
use tracing::info;

pub static GLOBAL_SETTINGS: OnceLock<RwLock<LyricSettings>> = OnceLock::new();

pub async fn global_setting() -> &'static RwLock<LyricSettings> {
    GLOBAL_SETTINGS.get().expect("cannot get global config")
}

pub async fn init_setting() -> crate::error::Result<()> {
    let mut lyric_setting = LyricSettings::load().await?;
    if let Err(err) = lyric_setting.validate() {
        tracing::error!("数据库中的设置非法({err}), 使用默认设置");
        lyric_setting = LyricSettings::default();
    }
    GLOBAL_SETTINGS
        .set(RwLock::new(lyric_setting))
        .map_err(|_| crate::error::Error::Static("歌词设置已初始化"))?;
    info!("初始化配置完成");
    Ok(())
}

pub mod lyric_binding;
pub mod lyric_block;
pub mod lyric_cache;
mod lyric_config;
mod lyric_upload;
mod setting;

pub(crate) use crate::database::database;

pub use lyric_binding::Entity as LyricBindingEntity;
pub use lyric_block::{Entity as LyricBlockEntity, SCOPE_BID, SCOPE_SID, SCOPE_TITLE};
pub use lyric_cache::Entity as LyricCacheEntity;
pub use lyric_config::Entity as LyricConfigEntity;
pub use lyric_upload::Entity as LyricUploadEntity;
pub use setting::Entity as SettingEntity;

pub(super) async fn migrate_legacy_data() -> crate::error::Result<()> {
    let legacy = LyricConfigEntity::legacy_disabled().await?;
    if legacy.is_empty() {
        return Ok(());
    }
    for (bid, sid, title) in &legacy {
        let value = bid.to_string();
        if LyricBlockEntity::get_rule(SCOPE_BID, &value)
            .await?
            .is_none()
        {
            LyricBlockEntity::upsert(SCOPE_BID, &value, title, *sid, "").await?;
        }
        LyricConfigEntity::clear_legacy_disable(*bid).await?;
    }
    let pruned = LyricConfigEntity::prune_empty().await?;
    tracing::info!(
        "黑名单迁移完成: {} 条旧屏蔽规则 -> lyric_block, 清理 {} 条空配置行",
        legacy.len(),
        pruned
    );
    Ok(())
}

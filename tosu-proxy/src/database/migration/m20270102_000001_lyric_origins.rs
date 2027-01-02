use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            "CREATE TABLE IF NOT EXISTS lyric_upload (
                sid INTEGER PRIMARY KEY NOT NULL,
                lrc TEXT NOT NULL,
                active BOOLEAN NOT NULL DEFAULT 1,
                updated_at INTEGER NOT NULL
            )",
        )
        .await?;
        for (column, definition) in [
            ("source_type", "TEXT NOT NULL DEFAULT ''"),
            ("source_key", "TEXT NOT NULL DEFAULT ''"),
            ("manual", "BOOLEAN NOT NULL DEFAULT 0"),
        ] {
            if !manager.has_column("lyric_cache", column).await? {
                db.execute_unprepared(&format!(
                    "ALTER TABLE lyric_cache ADD COLUMN {column} {definition}"
                ))
                .await?;
            }
        }
        // 旧缓存没有来源标记, 已绑定歌曲的旧内容不能当成自动匹配结果复用.
        db.execute_unprepared(
            "UPDATE lyric_cache SET manual = 1 WHERE source_type = '' AND source_key = ''
             AND sid IN (SELECT sid FROM lyric_binding)",
        )
        .await?;
        db.execute_unprepared(
            "CREATE INDEX IF NOT EXISTS idx_lyric_cache_sid_updated ON lyric_cache(sid, updated_at DESC)",
        ).await?;
        db.execute_unprepared(
            "CREATE INDEX IF NOT EXISTS idx_lyric_cache_page ON lyric_cache(updated_at DESC, bid DESC)",
        ).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 回退也不得删除用户上传内容或已有缓存.
        let db = manager.get_connection();
        db.execute_unprepared("DROP INDEX IF EXISTS idx_lyric_cache_sid_updated")
            .await?;
        db.execute_unprepared("DROP INDEX IF EXISTS idx_lyric_cache_page")
            .await?;
        Ok(())
    }
}

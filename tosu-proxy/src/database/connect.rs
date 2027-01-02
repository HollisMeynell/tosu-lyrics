use sea_orm::{ConnectOptions, Database, DatabaseConnection};
use sea_orm_migration::MigratorTrait;
use std::sync::OnceLock;
use tracing::info;

use super::migration::Migrator;

static DATABASE_CONNECT: OnceLock<DatabaseConnection> = OnceLock::new();

pub async fn init_database() -> crate::error::Result<()> {
    use crate::config::GLOBAL_CONFIG;
    let db_url = &GLOBAL_CONFIG.database;
    let mut option = ConnectOptions::new(db_url);
    option
        .max_connections(5)
        .min_connections(1)
        .sqlx_logging(false);
    let connect = Database::connect(option).await?;
    connect.ping().await?;
    Migrator::up(&connect, None).await?;
    DATABASE_CONNECT
        .set(connect)
        .map_err(|_| crate::error::Error::Static("数据库已初始化"))?;
    super::entity::migrate_legacy_data().await?;
    info!("数据库连接完成");
    Ok(())
}

pub fn database() -> &'static DatabaseConnection {
    DATABASE_CONNECT.get().expect("数据库连接池异常")
}

pub async fn close() {
    let _ = database().clone().close().await;
}

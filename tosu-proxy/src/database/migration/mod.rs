use sea_orm_migration::MigratorTrait;

mod m20240101_000001_create_tables;
mod m20240101_000002_add_updated_at_to_cache;
mod m20240101_000003_add_reason_to_block;
mod m20240101_000004_create_lyric_block_unique_index;
mod m20270101_000001_add_speed_to_lyric_config;
mod m20270102_000001_lyric_origins;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn sea_orm_migration::MigrationTrait>> {
        vec![
            Box::new(m20240101_000001_create_tables::Migration),
            Box::new(m20240101_000002_add_updated_at_to_cache::Migration),
            Box::new(m20240101_000003_add_reason_to_block::Migration),
            Box::new(m20240101_000004_create_lyric_block_unique_index::Migration),
            Box::new(m20270101_000001_add_speed_to_lyric_config::Migration),
            Box::new(m20270102_000001_lyric_origins::Migration),
        ]
    }
}

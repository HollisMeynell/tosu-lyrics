use crate::database::database;
use crate::lyric::Lyric;
use crate::osu_source::OsuSongInfo;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::OnConflict;
use sea_orm::{Condition, PaginatorTrait, QueryOrder, QuerySelect};
use sea_orm::{FromQueryResult, Set};

pub fn now_ms() -> i64 {
    sea_orm::sqlx::types::chrono::Utc::now().timestamp_millis()
}

pub fn is_fresh(updated_at: i64, ttl_ms: i64) -> bool {
    ttl_ms <= 0 || now_ms().saturating_sub(updated_at) < ttl_ms
}

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "lyric_cache")]
pub struct Model {
    pub sid: i32,
    #[sea_orm(primary_key, auto_increment = false)]
    pub bid: i32,
    #[sea_orm(column_type = "Blob")]
    pub cache: Vec<u8>,
    pub title: String,
    pub audio_length: i32,
    #[sea_orm(default_value = 0)]
    pub updated_at: i64,
    pub source_type: String,
    pub source_key: String,
    pub manual: bool,
}

#[derive(Debug, FromQueryResult)]
pub struct Summary {
    pub bid: i32,
    pub sid: i32,
    pub title: String,
    pub audio_length: i32,
    pub updated_at: i64,
    pub size: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Entity {
    pub async fn lookup(
        bid: i32,
        sid: i32,
        binding: Option<&(String, String)>,
        ttl_ms: i64,
    ) -> crate::error::Result<Option<Model>> {
        let mut query = Self::find()
            .filter(Column::Sid.eq(sid))
            .filter(Column::Manual.eq(binding.is_some()));
        if let Some((source, key)) = binding {
            query = query
                .filter(Column::SourceType.eq(source.as_str()))
                .filter(Column::SourceKey.eq(key.as_str()));
        }
        if ttl_ms > 0 {
            query = query.filter(Column::UpdatedAt.gt(now_ms().saturating_sub(ttl_ms)));
        }
        if let Some(row) = query
            .clone()
            .filter(Column::Bid.eq(bid))
            .one(database())
            .await?
        {
            return Ok(Some(row));
        }
        Ok(query
            .order_by_desc(Column::UpdatedAt)
            .one(database())
            .await?)
    }

    pub async fn page(
        query: Option<&str>,
        offset: u64,
        limit: u64,
    ) -> crate::error::Result<Vec<Summary>> {
        let mut select = Self::find();
        if let Some(q) = query.filter(|q| !q.is_empty()) {
            select = select.filter(Column::Title.contains(q));
        }
        Ok(select
            .select_only()
            .columns([
                Column::Bid,
                Column::Sid,
                Column::Title,
                Column::AudioLength,
                Column::UpdatedAt,
            ])
            .expr_as(Expr::cust("length(cache)"), "size")
            .order_by_desc(Column::UpdatedAt)
            .order_by_desc(Column::Bid)
            .offset(offset)
            .limit(limit)
            .into_model::<Summary>()
            .all(database())
            .await?)
    }

    pub async fn count_filtered(query: Option<&str>) -> crate::error::Result<u64> {
        let mut select = Self::find();
        if let Some(q) = query.filter(|q| !q.is_empty()) {
            select = select.filter(Column::Title.contains(q));
        }
        Ok(select.count(database()).await?)
    }

    pub async fn all_count() -> crate::error::Result<u64> {
        Ok(Self::find().count(database()).await?)
    }

    pub async fn delete_by_bid(bid: i32) -> crate::error::Result<u64> {
        let result = <Self as EntityTrait>::delete_by_id(bid)
            .exec(database())
            .await?;
        Ok(result.rows_affected)
    }

    /// 删除一首歌的缓存：bid 精确行 + 相同 sid 的歌曲级回退行。
    /// 同一歌曲的不同谱面共享 sid，其他歌曲（不同 bid 且不同 sid）不受影响。
    pub async fn delete_by_bid_or_sid(bid: i32, sid: i32) -> crate::error::Result<u64> {
        let mut song = Condition::any();
        if bid > 0 {
            song = song.add(Column::Bid.eq(bid));
        }
        if sid > 0 {
            song = song.add(Column::Sid.eq(sid));
        } else if bid <= 0 {
            return Ok(0);
        }
        let result = Self::delete_many().filter(song).exec(database()).await?;
        Ok(result.rows_affected)
    }

    pub async fn delete_by_title(title: &str) -> crate::error::Result<u64> {
        let result = Self::delete_many()
            .filter(Column::Title.eq(title))
            .exec(database())
            .await?;
        Ok(result.rows_affected)
    }

    pub async fn delete_all() -> crate::error::Result<u64> {
        let result = Self::delete_many().exec(database()).await?;
        Ok(result.rows_affected)
    }

    pub async fn purge_expired(ttl_ms: i64) -> crate::error::Result<u64> {
        if ttl_ms <= 0 {
            return Ok(0);
        }
        let cutoff = now_ms().saturating_sub(ttl_ms);
        let result = Self::delete_many()
            .filter(Column::UpdatedAt.lte(cutoff))
            .exec(database())
            .await?;
        Ok(result.rows_affected)
    }

    pub async fn save(
        db: &impl ConnectionTrait,
        song: &OsuSongInfo,
        source: &str,
        key: &str,
        manual: bool,
        lyric: &Lyric,
    ) -> crate::error::Result<()> {
        let model = ActiveModel {
            sid: Set(song.sid as i32),
            bid: Set(song.bid as i32),
            title: Set(song.title_unicode.clone()),
            audio_length: Set(song.length),
            cache: Set(lyric.to_json_cache()?),
            updated_at: Set(now_ms()),
            source_type: Set(source.to_string()),
            source_key: Set(key.to_string()),
            manual: Set(manual),
        };
        let mut on_conflict = OnConflict::column(Column::Bid);
        on_conflict
            .update_column(Column::Sid)
            .update_column(Column::Cache)
            .update_column(Column::Title)
            .update_column(Column::AudioLength)
            .update_column(Column::SourceType)
            .update_column(Column::SourceKey)
            .update_column(Column::Manual)
            .update_column(Column::UpdatedAt);

        Self::insert(model)
            .on_conflict(on_conflict)
            .exec(db)
            .await?;
        Ok(())
    }
}

impl TryInto<Lyric> for &Model {
    type Error = crate::error::Error;

    fn try_into(self) -> crate::error::Result<Lyric> {
        Lyric::from_json_cache(self.cache.as_slice())
    }
}

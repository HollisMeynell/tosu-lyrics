use super::{database, lyric_cache::now_ms};
use crate::error::Result as Res;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::OnConflict;
use sea_orm::{QuerySelect, Set};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "lyric_upload")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub sid: i32,
    pub lrc: String,
    pub active: bool,
    pub updated_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Entity {
    pub async fn status(sid: i32) -> Res<Option<bool>> {
        Ok(Self::find_by_id(sid)
            .select_only()
            .column(Column::Active)
            .into_tuple::<bool>()
            .one(database())
            .await?)
    }

    pub async fn text(sid: i32) -> Res<String> {
        Self::find_by_id(sid)
            .one(database())
            .await?
            .map(|m| m.lrc)
            .ok_or(crate::error::Error::NoUpload)
    }

    pub async fn save(sid: i32, lrc: String) -> Res<()> {
        let model = ActiveModel {
            sid: Set(sid),
            lrc: Set(lrc),
            active: Set(true),
            updated_at: Set(now_ms()),
        };
        Self::insert(model)
            .on_conflict(
                OnConflict::column(Column::Sid)
                    .update_columns([Column::Lrc, Column::Active, Column::UpdatedAt])
                    .to_owned(),
            )
            .exec(database())
            .await?;
        Ok(())
    }

    pub async fn set_active(db: &impl ConnectionTrait, sid: i32, active: bool) -> Res<bool> {
        let result = Self::update_many()
            .col_expr(Column::Active, Expr::value(active))
            .filter(Column::Sid.eq(sid))
            .exec(db)
            .await?;
        Ok(result.rows_affected > 0)
    }

    pub async fn remove(sid: i32) -> Res<bool> {
        Ok(Self::delete_by_id(sid)
            .exec(database())
            .await?
            .rows_affected
            > 0)
    }
}

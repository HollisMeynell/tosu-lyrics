use crate::database::database;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ActiveValue, ColumnTrait, Condition, QueryFilter, QueryOrder};

type Res<T> = crate::error::Result<T>;

pub const SCOPE_BID: &str = "bid";
pub const SCOPE_SID: &str = "sid";
pub const SCOPE_TITLE: &str = "title";

pub fn is_valid_scope(scope: &str) -> bool {
    matches!(scope, SCOPE_BID | SCOPE_SID | SCOPE_TITLE)
}

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "lyric_block")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    #[sea_orm(indexed)]
    pub scope: String,
    #[sea_orm(indexed)]
    pub value: String,
    #[sea_orm(default_value = "")]
    pub title: String,
    #[sea_orm(default_value = 0)]
    pub sid: i32,
    #[sea_orm(default_value = "")]
    pub reason: String,
    #[sea_orm(default_value = 0)]
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Entity {
    pub async fn list_all() -> Res<Vec<Model>> {
        Ok(Self::find()
            .order_by_asc(Column::Id)
            .all(database())
            .await?)
    }

    pub async fn get_by_id(id: i32) -> Res<Option<Model>> {
        Ok(Self::find_by_id(id).one(database()).await?)
    }

    pub(super) async fn get_rule(scope: &str, value: &str) -> Res<Option<Model>> {
        Ok(Self::find()
            .filter(Column::Scope.eq(scope))
            .filter(Column::Value.eq(value))
            .one(database())
            .await?)
    }

    pub async fn upsert(
        scope: &str,
        value: &str,
        title: &str,
        sid: i32,
        reason: &str,
    ) -> Res<Model> {
        if !is_valid_scope(scope) {
            return Err(crate::error::Error::InvalidParam(format!(
                "未知的屏蔽作用域: {scope}"
            )));
        }
        if value.trim().is_empty() {
            return Err(crate::error::Error::InvalidParam(
                "屏蔽作用域取值不能为空".into(),
            ));
        }

        let now = sea_orm::sqlx::types::chrono::Utc::now().timestamp_millis();
        let model = ActiveModel {
            scope: ActiveValue::Set(scope.to_string()),
            value: ActiveValue::Set(value.to_string()),
            title: ActiveValue::Set(title.to_string()),
            sid: ActiveValue::Set(sid),
            reason: ActiveValue::Set(reason.to_string()),
            created_at: ActiveValue::Set(now),
            ..Default::default()
        };

        let mut on_conflict = OnConflict::columns([Column::Scope, Column::Value]);
        on_conflict
            .update_column(Column::Title)
            .update_column(Column::Sid)
            .update_column(Column::Reason);
        Self::insert(model)
            .on_conflict(on_conflict)
            .exec(database())
            .await?;

        Self::get_rule(scope, value)
            .await?
            .ok_or(crate::error::Error::Impossible)
    }

    pub async fn update_meta(id: i32, title: Option<&str>, reason: Option<&str>) -> Res<bool> {
        let mut update = Self::update_many();
        if let Some(title) = title {
            update = update.col_expr(
                Column::Title,
                sea_orm::sea_query::Expr::value(title.to_string()),
            );
        }
        if let Some(reason) = reason {
            update = update.col_expr(
                Column::Reason,
                sea_orm::sea_query::Expr::value(reason.to_string()),
            );
        }
        let result = update.filter(Column::Id.eq(id)).exec(database()).await?;
        Ok(result.rows_affected > 0)
    }

    pub async fn remove_by_id(id: i32) -> Res<bool> {
        let result = <Self as EntityTrait>::delete_by_id(id)
            .exec(database())
            .await?;
        Ok(result.rows_affected > 0)
    }

    pub async fn delete_by_scope_value(scope: &str, value: &str) -> Res<u64> {
        let result = Self::delete_many()
            .filter(Column::Scope.eq(scope))
            .filter(Column::Value.eq(value))
            .exec(database())
            .await?;
        Ok(result.rows_affected)
    }

    pub async fn delete_all() -> Res<u64> {
        let result = Self::delete_many().exec(database()).await?;
        Ok(result.rows_affected)
    }

    pub async fn count() -> Res<u64> {
        Ok(Self::find().count(database()).await?)
    }

    pub async fn is_blocked(bid: i64, sid: i64, title: &str) -> Res<Option<Model>> {
        let rule = |scope: &'static str, value: &str| {
            Condition::all()
                .add(Column::Scope.eq(scope))
                .add(Column::Value.eq(value))
        };
        let mut any = Condition::any()
            .add(rule(SCOPE_BID, &bid.to_string()))
            .add(rule(SCOPE_SID, &sid.to_string()));
        if !title.is_empty() {
            any = any.add(rule(SCOPE_TITLE, title));
        }
        let matches = Self::find().filter(any).all(database()).await?;
        Ok(matches.into_iter().min_by_key(|m| match m.scope.as_str() {
            SCOPE_BID => 0,
            SCOPE_SID => 1,
            _ => 2,
        }))
    }
}

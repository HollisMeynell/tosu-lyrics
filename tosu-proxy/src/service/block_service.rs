use crate::database::lyric_block::{Model, is_valid_scope};
use crate::database::{LyricBlockEntity, SCOPE_BID, SCOPE_SID, SCOPE_TITLE};
use crate::error::Error;
use crate::service::LYRIC_SERVICE;
use serde::{Deserialize, Serialize};

pub type Result<T> = std::result::Result<T, BlockError>;

#[derive(Debug)]
pub enum BlockError {
    InvalidParam(String),
    NotFound(String),
    Internal(Error),
}

impl std::fmt::Display for BlockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidParam(m) | Self::NotFound(m) => write!(f, "{m}"),
            Self::Internal(e) => write!(f, "{e}"),
        }
    }
}

impl From<Error> for BlockError {
    fn from(e: Error) -> Self {
        Self::Internal(e)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BlockRule {
    pub id: i32,
    pub scope: String,
    pub value: String,
    pub title: String,
    pub sid: i32,
    pub reason: String,
    pub created_at: i64,
}

impl From<Model> for BlockRule {
    fn from(m: Model) -> Self {
        Self {
            id: m.id,
            scope: m.scope,
            value: m.value,
            title: m.title,
            sid: m.sid,
            reason: m.reason,
            created_at: m.created_at,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockRuleInput {
    pub scope: String,
    pub value: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub sid: i32,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockRulePatch {
    pub title: Option<String>,
    pub reason: Option<String>,
}

pub async fn list() -> Result<Vec<BlockRule>> {
    Ok(LyricBlockEntity::list_all()
        .await?
        .into_iter()
        .map(BlockRule::from)
        .collect())
}

pub async fn count() -> Result<u64> {
    Ok(LyricBlockEntity::count().await?)
}

pub async fn add(mut input: BlockRuleInput) -> Result<BlockRule> {
    validate(&input.scope, &input.value)?;
    if input.scope != SCOPE_TITLE {
        input.value = input
            .value
            .trim()
            .parse::<i32>()
            .map_err(|_| BlockError::InvalidParam("ID 超出范围".into()))?
            .to_string();
    }
    let model = LyricBlockEntity::upsert(
        &input.scope,
        &input.value,
        &input.title,
        input.sid,
        &input.reason,
    )
    .await?;
    let rule = BlockRule::from(model);

    apply_current_song_effects().await?;
    Ok(rule)
}

pub async fn update(id: i32, patch: BlockRulePatch) -> Result<BlockRule> {
    if patch.title.is_none() && patch.reason.is_none() {
        return Err(BlockError::InvalidParam("请提供 title 或 reason".into()));
    }
    let Some(existing) = LyricBlockEntity::get_by_id(id).await? else {
        return Err(BlockError::NotFound(format!("黑名单规则 {id} 不存在")));
    };
    if !LyricBlockEntity::update_meta(id, patch.title.as_deref(), patch.reason.as_deref()).await? {
        return Err(BlockError::NotFound(format!("黑名单规则 {id} 不存在")));
    }
    let title = patch.title.unwrap_or(existing.title);
    let reason = patch.reason.unwrap_or(existing.reason);
    Ok(BlockRule::from(Model {
        title,
        reason,
        ..existing
    }))
}

pub async fn delete(id: i32) -> Result<Option<BlockRule>> {
    let existing = LyricBlockEntity::get_by_id(id).await?;
    LyricBlockEntity::remove_by_id(id).await?;
    if existing.is_some() {
        apply_current_song_effects().await?;
    }
    Ok(existing.map(BlockRule::from))
}

pub async fn clear_all() -> Result<u64> {
    let removed = LyricBlockEntity::delete_all().await?;
    if removed > 0 {
        apply_current_song_effects().await?;
    }
    Ok(removed)
}

fn validate(scope: &str, value: &str) -> Result<()> {
    if !is_valid_scope(scope) {
        return Err(BlockError::InvalidParam(format!(
            "scope 只能是 bid / sid / title, 收到 {scope}"
        )));
    }
    let value = value.trim();
    if value.is_empty() {
        return Err(BlockError::InvalidParam("value 不能为空".into()));
    }
    let numeric_scope = scope == SCOPE_BID || scope == SCOPE_SID;
    if numeric_scope && value.parse::<i64>().map(|v| v <= 0).unwrap_or(true) {
        return Err(BlockError::InvalidParam(format!(
            "{scope} 的 value 必须是正整数, 收到 {value}"
        )));
    }
    Ok(())
}

async fn apply_current_song_effects() -> Result<()> {
    LYRIC_SERVICE
        .call(|service| Box::pin(service.refresh_block()))
        .await?;
    Ok(())
}

pub fn default_scope(scope: Option<&str>) -> &'static str {
    match scope.unwrap_or(SCOPE_BID) {
        SCOPE_SID => SCOPE_SID,
        SCOPE_TITLE => SCOPE_TITLE,
        _ => SCOPE_BID,
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn scope_validation() {
        assert!(validate(SCOPE_BID, "123").is_ok());
        assert!(validate(SCOPE_SID, "456").is_ok());
        assert!(validate(SCOPE_TITLE, "Lemon").is_ok());

        assert!(validate("playlist", "1").is_err(), "未定义的作用域必须拒绝");
        assert!(validate(SCOPE_BID, "").is_err());
        assert!(validate(SCOPE_BID, "abc").is_err(), "bid 必须是数字");
        assert!(validate(SCOPE_BID, "-1").is_err(), "bid 必须为正");
    }

    #[test]
    fn default_scope_falls_back_to_bid() {
        assert_eq!(default_scope(None), SCOPE_BID);
        assert_eq!(default_scope(Some("sid")), SCOPE_SID);
        assert_eq!(default_scope(Some("title")), SCOPE_TITLE);
        assert_eq!(default_scope(Some("nonsense")), SCOPE_BID);
    }

    #[test]
    fn rule_from_model_maps_all_fields() {
        let rule = BlockRule::from(Model {
            id: 7,
            scope: SCOPE_BID.into(),
            value: "3344501".into(),
            title: "Lemon".into(),
            sid: 900001,
            reason: "太吵".into(),
            created_at: 1234567,
        });
        assert_eq!(rule.id, 7);
        assert_eq!(rule.scope, "bid");
        assert_eq!(rule.value, "3344501");
        assert_eq!(rule.sid, 900001);
        assert_eq!(rule.reason, "太吵");
    }
}

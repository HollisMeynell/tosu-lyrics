use crate::database::LyricUploadEntity;
use crate::error::{Error, Result};
use crate::lyric::{Lyric, LyricLine, LyricSourceEnum, SongInfo};
use crate::model::shared::LyricTiming;
use crate::service::{
    CandidateList, LYRIC_SERVICE, LyricService, SongTicket, SourceRequest, TimingChange,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub source: String,
    pub key: String,
    pub title: String,
    pub artist: String,
    pub length: u32,
    pub active: bool,
    pub title_score: i32,
    pub duration_delta: i64,
}

fn to_candidate(
    source: &str,
    song: &SongInfo,
    binding: Option<&(String, String)>,
    scores: Option<(i32, i64)>,
) -> Candidate {
    let active = binding
        .map(|(st, sk)| st == source && sk == &song.key)
        .unwrap_or(false);
    let (title_score, duration_delta) = scores.unwrap_or_default();
    Candidate {
        source: source.to_string(),
        key: song.key.clone(),
        title: song.title.clone(),
        artist: song.artist.clone(),
        length: song.length,
        active,
        title_score,
        duration_delta,
    }
}

fn ranked_candidates(list: CandidateList) -> (u64, Vec<Candidate>) {
    let songs = list
        .entries
        .songs
        .iter()
        .map(|(source, song)| (*source, song));
    let items = list
        .entries
        .query
        .rank(songs)
        .into_iter()
        .map(|item| {
            let delta = match list.entries.query.length {
                0 => 0,
                length => i64::from(item.song.length) - i64::from(length),
            };
            to_candidate(
                item.source,
                item.song,
                list.binding.as_ref(),
                Some((item.title_score, delta)),
            )
        })
        .collect();
    (list.generation, items)
}

pub async fn candidates(auto: bool) -> Result<(u64, Vec<Candidate>)> {
    let list = LYRIC_SERVICE
        .call(move |svc| Box::pin(async move { Ok(svc.candidate_list(auto)) }))
        .await?;
    Ok(ranked_candidates(list))
}

pub async fn search(
    title: Option<String>,
    artist: Option<String>,
) -> Result<(u64, Vec<Candidate>)> {
    Ok(ranked_candidates(
        LyricService::search_now(title, artist).await?,
    ))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewDto {
    pub source: String,
    pub key: String,
    pub line_count: usize,
    pub lines: Vec<Value>,
}

fn lines_to_json(lines: &[LyricLine]) -> Vec<Value> {
    lines
        .iter()
        .map(|line| {
            let mut item = serde_json::Map::new();
            item.insert("time".into(), json!((line.time * 1000.0).round() as i64));
            if let Some(origin) = &line.origin {
                item.insert("origin".into(), json!(origin));
            }
            if let Some(translation) = &line.translation {
                item.insert("translation".into(), json!(translation));
            }
            Value::Object(item)
        })
        .collect()
}

pub async fn preview(source: &str, key: &str) -> Result<PreviewDto> {
    let lyric = fetch(source, key).await?;
    let lines = lines_to_json(lyric.get_lyrics());
    Ok(PreviewDto {
        source: source.to_string(),
        key: key.to_string(),
        line_count: lines.len(),
        lines,
    })
}

pub(super) async fn fetch(source: &str, key: &str) -> Result<Lyric> {
    LyricSourceEnum::get_by_name(source)
        .ok_or_else(|| Error::InvalidParam(format!("未知的歌词来源 {source}")))?
        .lyric(key)
        .await
}

pub(crate) async fn begin_source(target: SongTicket) -> Result<SourceRequest> {
    LYRIC_SERVICE
        .call(move |svc| Box::pin(async move { svc.begin_source(target) }))
        .await
}

pub async fn apply_source(target: SongTicket, source: String, key: String) -> Result<Candidate> {
    let request = begin_source(target).await?;
    let lyric = fetch(&source, &key).await?;
    LYRIC_SERVICE
        .call(move |svc| {
            Box::pin(async move {
                let meta = svc
                    .apply_source(request, source.clone(), key, lyric)
                    .await?;
                let delta = match svc.current_length() {
                    0 => 0,
                    length => i64::from(meta.length) - i64::from(length),
                };
                Ok(Candidate {
                    active: true,
                    ..to_candidate(&source, &meta, None, Some((100, delta)))
                })
            })
        })
        .await
}

pub async fn clear_source(target: SongTicket) -> Result<bool> {
    LYRIC_SERVICE
        .call(move |svc| Box::pin(svc.clear_source(target)))
        .await
}

pub(crate) async fn upload(
    request: SourceRequest,
    text: Option<String>,
    lyric: Lyric,
) -> Result<String> {
    LYRIC_SERVICE
        .call(move |svc| Box::pin(svc.apply_upload(request, text, lyric)))
        .await
}

pub async fn enable_upload(target: SongTicket) -> Result<()> {
    let request = begin_source(target).await?;
    let text = LyricUploadEntity::text(target.sid).await?;
    let (_, lyric) = Lyric::parse_upload(text).await?;
    upload(request, None, lyric).await?;
    Ok(())
}

pub async fn delete_upload(target: SongTicket) -> Result<bool> {
    LYRIC_SERVICE
        .call(move |svc| Box::pin(svc.delete_upload(target)))
        .await
}

pub async fn set_timing(bid: Option<i32>, change: TimingChange) -> Result<LyricTiming> {
    LYRIC_SERVICE
        .call(move |svc| Box::pin(svc.set_timing(bid, change)))
        .await
}

pub async fn check_translations(
    items: Vec<(String, String)>,
) -> Vec<crate::model::http::lyrics::TranslationCheckItem> {
    use crate::model::http::lyrics::TranslationCheckItem;
    use futures_util::stream::{self, StreamExt};
    stream::iter(items)
        .map(|(source, key)| async move {
            let result = fetch(&source, &key).await;
            let has_translation = result.as_ref().is_ok_and(|lyric| {
                lyric.get_lyrics().iter().any(|line| {
                    line.translation
                        .as_deref()
                        .is_some_and(|s| !s.trim().is_empty())
                })
            });
            TranslationCheckItem {
                source,
                key,
                has_lyric: result.is_ok(),
                has_translation,
                unavailable: !matches!(result, Ok(_) | Err(Error::NoLyrics)),
            }
        })
        .buffer_unordered(8)
        .collect()
        .await
}

#[cfg(test)]
mod test {
    use super::*;

    fn song(key: &str, title: &str, artist: &str) -> SongInfo {
        SongInfo {
            title: title.into(),
            artist: artist.into(),
            album: String::new(),
            length: 256_000,
            key: key.into(),
        }
    }

    #[test]
    fn candidates_keep_their_own_identity() {
        let a = to_candidate("QQ", &song("k1", "Lemon", "米津玄師"), None, None);
        let b = to_candidate("QQ", &song("k2", "アイネクライネ", "米津玄師"), None, None);
        assert_eq!(a.key, "k1");
        assert_eq!(b.key, "k2");
        assert_ne!(a.key, b.key, "不同候选不能共用同一个 key");
        assert_eq!(a.title, "Lemon");
        assert_eq!(b.title, "アイネクライネ");
    }

    #[test]
    fn active_marks_only_the_bound_candidate() {
        let binding = ("QQ".to_string(), "k2".to_string());
        let a = to_candidate("QQ", &song("k1", "A", ""), Some(&binding), None);
        let b = to_candidate("QQ", &song("k2", "B", ""), Some(&binding), None);
        let c = to_candidate("Netease", &song("k2", "B", ""), Some(&binding), None);
        assert!(!a.active);
        assert!(b.active);
        assert!(!c.active, "来源不同即使 key 相同也不能算命中绑定");
    }

    #[test]
    fn no_binding_means_nothing_active() {
        let a = to_candidate("QQ", &song("k1", "A", ""), None, None);
        assert!(!a.active);
    }

    #[test]
    fn lines_are_emitted_in_milliseconds() {
        let lyric = Lyric::parse("[00:01.50]a\n[00:03.00]b", None, None).unwrap();
        let json = lines_to_json(lyric.get_lyrics());
        assert_eq!(json.len(), 2);
        assert_eq!(json[0]["time"], 1500);
        assert_eq!(json[1]["time"], 3000);
        assert_eq!(json[0]["origin"], "a");
    }
}

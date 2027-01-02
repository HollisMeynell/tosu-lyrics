use super::*;
use futures_util::stream::FuturesUnordered;
use futures_util::{FutureExt, StreamExt};
use std::panic::AssertUnwindSafe;

const KEEP_SCORE: i32 = 130;
const UPGRADE_SCORE: i32 = 140;
const UPGRADE_MARGIN: i32 = 20;

fn should_use_match(current: Option<i32>, score: i32) -> bool {
    current.is_none_or(|previous| {
        previous < KEEP_SCORE && score >= UPGRADE_SCORE && score - previous >= UPGRADE_MARGIN
    })
}

#[derive(Clone, Default)]
pub(crate) struct Candidates {
    pub query: MatchQuery,
    pub songs: Vec<(&'static str, SongInfo)>,
}

pub(crate) struct CandidateList {
    pub entries: Arc<Candidates>,
    pub binding: Option<(String, String)>,
    pub generation: u64,
}

struct LoadPlan {
    ticket: SongTicket,
    query: MatchQuery,
    binding: Option<(String, String)>,
    uploaded: bool,
}

pub(super) struct Loaded {
    pub(super) lyric: Lyric,
    pub(super) origin: Option<(String, String)>,
}

impl LoadPlan {
    async fn load(self) -> Result<Option<Loaded>> {
        let SongTicket { bid, sid, .. } = self.ticket;
        if self.uploaded {
            let text = LyricUploadEntity::text(sid).await?;
            let (_, lyric) = Lyric::parse_upload(text).await?;
            return Ok(Some(Loaded {
                lyric,
                origin: None,
            }));
        }
        if sid > 0 && bid > 0 {
            let ttl = crate::service::cache_service::ttl_ms();
            if let Some(row) =
                LyricCacheEntity::lookup(bid, sid, self.binding.as_ref(), ttl).await?
            {
                match Lyric::from_json_cache(&row.cache) {
                    Ok(lyric) => {
                        return Ok(Some(Loaded {
                            lyric,
                            origin: None,
                        }));
                    }
                    Err(err) => error!(%err, bid = row.bid, "忽略无效缓存"),
                }
            }
        }
        if let Some((source, key)) = self.binding {
            let lyric = super::super::lyric_content_service::fetch(&source, &key).await?;
            return Ok(Some(Loaded {
                lyric,
                origin: Some((source, key)),
            }));
        }

        self.search_auto().await?;
        Ok(None)
    }

    async fn search_auto(&self) -> Result<()> {
        let mut searches = search_sources(&self.query);
        let mut matches = FuturesUnordered::new();
        let mut entries = Arc::new(Candidates {
            query: self.query.clone(),
            songs: Vec::new(),
        });
        let mut failure = None;
        let mut current_score = None;
        loop {
            let (name, result) = tokio::select! {
                Some(search) = searches.next() => search,
                Some(result) = matches.next() => {
                    match result {
                        Ok(Some((score, loaded))) if should_use_match(current_score, score) => {
                            self.show_match(loaded, current_score.is_some()).await?;
                            current_score = Some(score);
                            if score >= KEEP_SCORE {
                                matches.clear();
                            }
                        }
                        Ok(_) => (),
                        Err(err) => failure = Some(err),
                    }
                    continue;
                },
                else => break,
            };
            let songs = match result {
                Ok(songs) if songs.is_empty() => continue,
                Ok(songs) => songs,
                Err(err) => {
                    failure = Some(err);
                    continue;
                }
            };
            Arc::make_mut(&mut entries)
                .songs
                .extend(songs.into_iter().map(|song| (name, song)));
            entries.clone().publish(self.ticket).await?;
            if current_score.is_none_or(|score| score < KEEP_SCORE) {
                matches.push(entries.clone().match_source(name));
            }
        }
        if current_score.is_none()
            && let Some(err) = failure
        {
            return Err(err);
        }
        if entries.songs.is_empty() {
            entries.publish(self.ticket).await?;
        }
        Ok(())
    }

    async fn show_match(&self, loaded: Loaded, replacing: bool) -> Result<()> {
        let ticket = self.ticket;
        let expected = if replacing {
            LyricState::Ok
        } else {
            LyricState::Loading
        };
        LYRIC_SERVICE
            .call(move |svc| {
                Box::pin(async move {
                    svc.validate(ticket)?;
                    if svc.state != expected || svc.binding.is_some() || svc.upload == Some(true) {
                        return Err(Error::SongChanged);
                    }
                    svc.apply_loaded(ticket, loaded).await;
                    Ok(())
                })
            })
            .await
    }
}

impl Candidates {
    async fn publish(self: Arc<Self>, ticket: SongTicket) -> Result<()> {
        LYRIC_SERVICE
            .call(move |svc| {
                Box::pin(async move {
                    svc.validate(ticket)?;
                    svc.publish_candidates(self).await;
                    Ok(())
                })
            })
            .await
    }

    async fn match_source(self: Arc<Self>, name: &'static str) -> Result<Option<(i32, Loaded)>> {
        let ranked = self.query.rank(
            self.songs
                .iter()
                .filter_map(|(source, song)| (*source == name).then_some((name, song))),
        );
        let Some((score, key, lyric)) = self.query.best_lyric(&ranked).await? else {
            return Ok(None);
        };
        let loaded = Loaded {
            lyric,
            origin: Some((name.into(), key)),
        };
        Ok(Some((score, loaded)))
    }
}

type SourceResult = (&'static str, Result<Vec<SongInfo>>);

fn search_sources(query: &MatchQuery) -> FuturesUnordered<impl Future<Output = SourceResult>> {
    crate::lyric::LyricSourceEnum::sources()
        .map(|source| async move {
            let name = source.name();
            let result = query.search(source).await;
            if let Err(err) = &result {
                debug!(%err, name, "平台搜索失败");
            }
            (name, result)
        })
        .collect()
}

async fn search_raw(query: MatchQuery) -> Result<Candidates> {
    let mut songs = Vec::new();
    let mut failure = None;
    for (name, result) in search_sources(&query).collect::<Vec<_>>().await {
        match result {
            Ok(list) => songs.extend(list.into_iter().map(|song| (name, song))),
            Err(err) => failure = Some(err),
        }
    }
    if songs.is_empty()
        && let Some(err) = failure
    {
        return Err(err);
    }
    Ok(Candidates { query, songs })
}

impl LyricService {
    pub(super) fn schedule_load(&mut self) {
        if self.state != LyricState::Loading || self.pending_song.is_some() {
            return;
        }
        if self.awaiting_length && self.upload != Some(true) && self.binding.is_none() {
            return;
        }
        let (Some(song), Some(ticket)) = (&self.song, self.ticket()) else {
            return;
        };
        let plan = LoadPlan {
            ticket,
            query: MatchQuery::for_song(song),
            binding: self.binding.clone(),
            uploaded: self.upload == Some(true),
        };
        let delay = Duration::from_millis(100).saturating_sub(self.observed_at.elapsed());
        let task = tokio::spawn(async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let result = AssertUnwindSafe(plan.load())
                .catch_unwind()
                .await
                .unwrap_or_else(|_| Err(Error::SourceUnavailable("加载任务异常".into())));
            if let Err(err) = LYRIC_SERVICE
                .call(move |svc| {
                    Box::pin(async move {
                        svc.commit_search(ticket, result).await;
                        Ok(())
                    })
                })
                .await
            {
                error!(%err, "无法提交歌词结果");
            }
        });
        self.pending_song = Some(task.abort_handle());
    }

    pub(super) async fn commit_search(
        &mut self,
        ticket: SongTicket,
        result: Result<Option<Loaded>>,
    ) {
        if self.ticket() != Some(ticket) {
            return;
        }
        self.pending_song = None;
        if self.state != LyricState::Loading {
            return;
        }
        match result {
            Ok(Some(loaded)) => return self.apply_loaded(ticket, loaded).await,
            Ok(None) | Err(Error::NoLyrics) => self.state = LyricState::None,
            Err(err) => {
                error!(%err, bid = ticket.bid, "加载歌词失败");
                self.state = LyricState::Failed;
            }
        }
        self.publish_state().await;
        if self.auto_candidates.is_none() {
            self.publish_candidates(Arc::default()).await;
        }
    }

    async fn apply_loaded(&mut self, ticket: SongTicket, Loaded { lyric, origin }: Loaded) {
        if let (Some(song), Some((source, key))) = (&self.song, origin)
            && ticket.bid > 0
            && ticket.sid > 0
            && let Err(err) = LyricCacheEntity::save(
                database(),
                song,
                &source,
                &key,
                self.binding.is_some(),
                &lyric,
            )
            .await
        {
            error!(%err, "自动缓存失败, 本次仍展示歌词");
        }
        self.show(lyric).await;
    }

    async fn publish_candidates(&mut self, entries: Arc<Candidates>) {
        self.auto_candidates = Some(entries);
        ALL_SESSIONS
            .send_to_all_client(self.candidates_ready().into())
            .await;
    }

    pub(crate) fn candidate_list(&self, auto: bool) -> CandidateList {
        let entries = if auto {
            self.auto_candidates.as_ref()
        } else {
            self.manual_candidates
                .as_ref()
                .or(self.auto_candidates.as_ref())
        };
        CandidateList {
            entries: entries.cloned().unwrap_or_default(),
            binding: self.binding.clone().filter(|_| self.upload != Some(true)),
            generation: self.generation,
        }
    }

    pub(crate) async fn search_now(
        title: Option<String>,
        artist: Option<String>,
    ) -> Result<CandidateList> {
        let (generation, request, query) = LYRIC_SERVICE
            .call(move |svc| {
                Box::pin(async move {
                    let current = svc.song.as_ref();
                    let title = title.as_deref().map(str::trim).filter(|t| !t.is_empty());
                    let query = match title {
                        Some(title) => MatchQuery::new(
                            title,
                            artist.as_deref().unwrap_or_default(),
                            current.map_or(0, |s| s.length.max(0) as u32),
                        ),
                        None => MatchQuery::for_song(current.ok_or(Error::NoSong)?),
                    };
                    svc.search_request = svc.search_request.wrapping_add(1);
                    Ok((svc.generation, svc.search_request, query))
                })
            })
            .await?;
        let result = search_raw(query).await;
        LYRIC_SERVICE
            .call(move |svc| {
                Box::pin(async move {
                    if svc.generation != generation || svc.search_request != request {
                        return Err(Error::SongChanged);
                    }
                    svc.manual_candidates = Some(Arc::new(result?));
                    Ok(svc.candidate_list(false))
                })
            })
            .await
    }
}

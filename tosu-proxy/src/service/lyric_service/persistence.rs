use super::*;
use sea_orm::TransactionTrait;

#[derive(Clone, Copy)]
pub(crate) struct SourceRequest {
    target: SongTicket,
    sequence: u64,
}

impl LyricService {
    pub(crate) async fn delete_current_cache(&self) -> Result<u64> {
        let Some(target) = self.ticket() else {
            return Ok(0);
        };
        crate::service::cache_service::delete_for_song(target.bid, target.sid).await
    }

    pub(super) async fn restore_preferences(&mut self) -> Result<()> {
        let song = self.ident().ok_or(Error::NoSong)?;
        if song.bid > 0 {
            self.timing = LyricConfigEntity::get_timing(song.bid).await?;
        }
        if song.sid > 0 {
            self.binding = LyricBindingEntity::get(song.sid)
                .await?
                .map(|m| (m.source_type, m.source_key));
            self.upload = LyricUploadEntity::status(song.sid).await?;
        }
        if Self::blocked(&song).await? {
            self.state = LyricState::Blocked;
        }
        Ok(())
    }

    async fn blocked(song: &SongIdent) -> Result<bool> {
        Ok(
            LyricBlockEntity::is_blocked(song.bid.into(), song.sid.into(), &song.title)
                .await?
                .is_some(),
        )
    }

    pub(crate) async fn refresh_block(&mut self) -> Result<()> {
        let Some(song) = self.ident() else {
            return Ok(());
        };
        let blocked = Self::blocked(&song).await?;
        if blocked == (self.state == LyricState::Blocked) {
            return Ok(());
        }
        self.invalidate();
        self.clear_state();
        self.state = if blocked {
            LyricState::Blocked
        } else if self.cleared {
            LyricState::Cleared
        } else {
            LyricState::Loading
        };
        Self::broadcast_clear().await;
        self.publish_state().await;
        self.schedule_load();
        Ok(())
    }

    pub(crate) fn begin_source(&mut self, target: SongTicket) -> Result<SourceRequest> {
        self.validate(target)?;
        if target.sid <= 0 {
            return Err(Error::InvalidParam(
                "没有有效的 sid, 无法保存歌曲来源".into(),
            ));
        }
        self.source_request = self.source_request.wrapping_add(1);
        Ok(SourceRequest {
            target,
            sequence: self.source_request,
        })
    }

    fn validate_request(&self, request: SourceRequest) -> Result<()> {
        self.validate(request.target)?;
        if request.sequence != self.source_request {
            return Err(Error::SongChanged);
        }
        Ok(())
    }

    pub(crate) async fn apply_source(
        &mut self,
        request: SourceRequest,
        source: String,
        key: String,
        lyric: Lyric,
    ) -> Result<SongInfo> {
        self.validate_request(request)?;
        let song = self.song.as_ref().ok_or(Error::NoSong)?;
        let meta = self
            .manual_candidates
            .iter()
            .chain(&self.auto_candidates)
            .flat_map(|list| &list.songs)
            .find(|(name, item)| *name == source && item.key == key)
            .map(|(_, item)| item.clone())
            .unwrap_or_else(|| SongInfo {
                title: song.title_unicode.clone(),
                artist: song.artist_unicode.clone(),
                album: String::new(),
                length: song.length.max(0) as u32,
                key: key.clone(),
            });
        let SongTicket { bid, sid, .. } = request.target;
        let tx = database().begin().await?;
        LyricBindingEntity::upsert(&tx, sid, &source, &key, &meta.title, &meta.artist, bid).await?;
        LyricUploadEntity::set_active(&tx, sid, false).await?;
        if bid > 0 {
            LyricCacheEntity::save(&tx, song, &source, &key, true, &lyric).await?;
        }
        tx.commit().await?;
        self.binding = Some((source, key));
        self.upload = self.upload.map(|_| false);
        self.invalidate();
        self.cleared = false;
        self.show(lyric).await;
        Ok(meta)
    }

    pub(crate) async fn apply_upload(
        &mut self,
        request: SourceRequest,
        text: Option<String>,
        lyric: Lyric,
    ) -> Result<String> {
        self.validate_request(request)?;
        let song = self.ident().ok_or(Error::NoSong)?;
        if let Some(text) = text {
            LyricUploadEntity::save(song.sid, text).await?;
        } else if !LyricUploadEntity::set_active(database(), song.sid, true).await? {
            return Err(Error::NoUpload);
        }
        self.upload = Some(true);
        self.invalidate();
        self.cleared = false;
        self.show(lyric).await;
        Ok(song.title)
    }

    pub(crate) async fn delete_upload(&mut self, target: SongTicket) -> Result<bool> {
        self.begin_source(target)?;
        let removed = LyricUploadEntity::remove(target.sid).await?;
        let active = self.upload.take() == Some(true);
        if active {
            self.reload().await;
        } else {
            self.publish_state().await;
        }
        Ok(removed)
    }

    pub(crate) async fn clear_source(&mut self, target: SongTicket) -> Result<bool> {
        self.begin_source(target)?;
        let tx = database().begin().await?;
        let removed = LyricBindingEntity::remove(&tx, target.sid).await?;
        LyricUploadEntity::set_active(&tx, target.sid, false).await?;
        tx.commit().await?;
        self.binding = None;
        self.upload = self.upload.map(|_| false);
        self.reload().await;
        Ok(removed)
    }

    async fn reload(&mut self) {
        self.invalidate();
        self.clear_state();
        self.cleared = false;
        if self.state != LyricState::Blocked {
            self.state = LyricState::Loading;
        }
        Self::broadcast_clear().await;
        self.publish_state().await;
        self.schedule_load();
    }
}

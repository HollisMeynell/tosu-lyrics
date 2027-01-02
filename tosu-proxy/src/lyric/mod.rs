mod lyric_source;
mod source;

pub use lyric_source::*;
pub use source::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::*;

    #[tokio::test]
    #[ignore = "requires live QQ Music access"]
    async fn test_parse_lyric() -> Result<()> {
        let title = "稻香";
        let query = MatchQuery::new(title, "周杰伦", 203000);
        let songs = query.search(&*QQ_LYRIC_SOURCE).await?;
        let ranked = query.rank(songs.iter().map(|song| ("QQ", song)));
        let (_, _, lyric) = query.best_lyric(&ranked).await?.ok_or(Error::NoLyrics)?;
        assert!(!lyric.get_lyrics().is_empty());
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires live Netease access"]
    async fn test_netease_lyric_parse() -> Result<()> {
        let lyric = NETEASE_LYRIC_SOURCE.fetch_lyrics("3340114785").await?;
        println!("{lyric:?}");
        let l1 = match &lyric.lyric {
            Some(lyric) => lyric,
            None => {
                println!("no lyric");
                return Ok(());
            }
        };
        let l2 = lyric.trans.as_deref();
        let l = Lyric::parse(l1, l2, Some("111"))?;
        println!("parsed lyric: {l:?}");
        assert!(
            l.get_lyrics().len() > 3,
            "应解析到正文歌词，而不只是作词作曲信息"
        );
        assert!(
            l.get_lyrics().iter().any(|line| line.translation.is_some()),
            "应解析并匹配翻译歌词"
        );
        Ok(())
    }
}

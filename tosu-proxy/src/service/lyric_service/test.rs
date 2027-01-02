use super::playback::BEFORE_FIRST_LINE;
use super::*;

#[tokio::test]
async fn rejected_search_does_not_modify_candidates() {
    for stale_generation in [false, true] {
        let mut service = LyricService::new();
        service.replace_song(Some(song(1, 100, "current")));
        let mut ticket = service.ticket().unwrap();
        if stale_generation {
            ticket.generation -= 1;
        } else {
            ticket.bid = 2;
        }
        service
            .commit_search(
                ticket,
                Ok(Some(matching::Loaded {
                    lyric: lyric_3(),
                    origin: None,
                })),
            )
            .await;
        assert!(service.candidate_list(false).entries.songs.is_empty());
        assert!(service.now_lyric.is_none());
        assert_eq!(service.state, LyricState::Loading);
    }
}

#[test]
fn changing_songs_clears_both_candidate_lists() {
    let mut service = LyricService::new();
    let mut entries = Candidates::default();
    for name in [QQ_LYRIC_SOURCE.name(), NETEASE_LYRIC_SOURCE.name()] {
        entries.songs.push((
            name,
            SongInfo {
                title: "candidate".into(),
                artist: String::new(),
                album: String::new(),
                length: 0,
                key: "candidate".into(),
            },
        ));
    }
    service.auto_candidates = Some(Arc::new(entries));
    service.manual_candidates = service.auto_candidates.clone();
    assert_eq!(service.candidate_list(false).entries.songs.len(), 2);
    service.replace_song(None);
    assert!(service.candidate_list(false).entries.songs.is_empty());
    assert!(service.candidate_list(true).entries.songs.is_empty());
}

fn lyric_3() -> Lyric {
    Lyric::parse("[00:01.00]a\n[00:03.00]b\n[00:05.00]c", None, None).expect("测试歌词应能解析")
}

fn in_window(frame: &FrameTime, t: i32) -> bool {
    t >= frame.window_start && t < frame.window_end
}

fn target_index(frame: &FrameTime) -> usize {
    if frame.in_line {
        frame.current as usize
    } else {
        usize::MAX
    }
}

#[test]
fn before_first_line() {
    let lyric = lyric_3();
    let f = LyricTiming::default().frame_at(&lyric, 500);
    assert_eq!(f.current, 0);
    assert!(!f.in_line, "首行之前不应锁定下标");
    assert_eq!(f.next_time, 500, "next_time 应为距离首行的剩余时长");
    assert_eq!(f.window_start, BEFORE_FIRST_LINE);
    assert_eq!(f.window_end, 1000);
}

#[test]
fn before_first_line_window_does_not_swallow_first_line() {
    let lyric = lyric_3();
    let before = LyricTiming::default().frame_at(&lyric, 500);
    assert!(in_window(&before, 500));
    assert!(
        !in_window(&before, 1000),
        "到达首行起点时必须离开窗口, 才能重新推送"
    );
}

#[test]
fn entering_first_line_counts_as_change() {
    let lyric = lyric_3();
    let mut service = LyricService::new();
    service.now_lyric = Some(Arc::new(lyric));

    let before = {
        let lyric = service.now_lyric.as_ref().unwrap();
        LyricTiming::default().frame_at(lyric, 500)
    };
    service.apply_frame(&before);
    assert_eq!(service.now_index, usize::MAX);
    assert!(!service.is_song_changed, "apply_frame 应清掉待下发标志");

    let at_first = {
        let lyric = service.now_lyric.as_ref().unwrap();
        LyricTiming::default().frame_at(lyric, 1000)
    };
    assert_eq!(at_first.current, 0);
    assert_eq!(at_first.next_time, 2000);
    assert_ne!(
        service.now_index,
        target_index(&at_first),
        "进入首行必须被识别为状态变化"
    );
}

#[test]
fn next_time_is_remaining_ms() {
    let lyric = lyric_3();
    let on_start = LyricTiming::default().frame_at(&lyric, 1000);
    assert_eq!(on_start.current, 0);
    assert_eq!(on_start.next_time, 2000);

    let mid_line = LyricTiming::default().frame_at(&lyric, 2200);
    assert_eq!(mid_line.current, 0);
    assert_eq!(mid_line.next_time, 800, "行中应返回剩余时长");
}

#[test]
fn window_boundary_is_half_open() {
    let lyric = lyric_3();
    let prev = LyricTiming::default().frame_at(&lyric, 2999);
    assert_eq!(prev.current, 0);
    assert!(
        !in_window(&prev, 3000),
        "t == window_end 必须离开窗口, 否则边界会被吞掉"
    );

    let at_boundary = LyricTiming::default().frame_at(&lyric, 3000);
    assert_eq!(at_boundary.current, 1);
}

#[test]
fn seek_forward_backward_and_last_line() {
    let lyric = lyric_3();

    let back = LyricTiming::default().frame_at(&lyric, 1500);
    assert_eq!(back.current, 0);
    assert_eq!(back.next_time, 1500);

    let last = LyricTiming::default().frame_at(&lyric, 6000);
    assert_eq!(last.current, 2);
    assert_eq!(last.next_time, -1);
    assert_eq!(last.window_end, i32::MAX);
    assert!(in_window(&last, 6000));
}

#[test]
fn clear_state_invalidates_window() {
    let mut service = LyricService::new();
    service.now_lyric = Some(Arc::new(lyric_3()));
    let f = LyricTiming::default().frame_at(service.now_lyric.as_ref().unwrap(), 3000);
    service.apply_frame(&f);

    service.clear_state();
    assert_eq!(service.now_index, usize::MAX);
    assert!(service.is_song_changed);
    assert!(service.now_lyric.is_none());
    assert_eq!(service.now_time, 0);
    assert!(
        !in_window(
            &FrameTime {
                current: 0,
                next_time: 0,
                window_start: service.current_lyric_start_time,
                window_end: service.current_lyric_end_time,
                in_line: false,
            },
            0
        ),
        "清空后的窗口不应包含任何播放进度"
    );
}

#[test]
fn refresh_uses_latest_progress() {
    let lyric = lyric_3();
    let f = LyricTiming::default().frame_at(&lyric, 3200);
    assert_eq!(f.current, 1);
    assert_eq!(f.next_time, 1800);
}

fn song(bid: i64, sid: i64, title: &str) -> OsuSongInfo {
    OsuSongInfo {
        bid,
        sid,
        length: 100_000,
        now: 0,
        artist: "artist".into(),
        artist_unicode: "artist".into(),
        title: title.into(),
        title_unicode: title.into(),
        source: String::new(),
    }
}

#[test]
fn identity_is_bid_not_title() {
    let a = SongIdent::from_song(&song(1, 100, "Lemon"));
    let b = SongIdent::from_song(&song(2, 200, "Lemon"));
    assert_ne!(a, b, "标题相同不能判定为同一首歌");

    let a2 = SongIdent::from_song(&song(1, 100, "Lemon"));
    assert_eq!(a, a2, "bid 相同即同一首歌");
}

#[test]
fn identity_ignores_artist_and_length() {
    let mut other = song(1, 100, "Lemon");
    other.artist = "别的艺术家".into();
    other.length = 999;
    assert_eq!(
        SongIdent::from_song(&song(1, 100, "Lemon")),
        SongIdent::from_song(&other)
    );
}

#[test]
fn generation_advances_on_every_state_change() {
    let mut service = LyricService::new();
    let g0 = service.generation;
    service.invalidate();
    assert!(service.generation > g0, "清屏必须换代");

    let g1 = service.generation;
    service.clear_state();
    assert_eq!(
        service.generation, g1,
        "clear_state 只是内部重置, 不应自行换代(否则 begin_song 的校验会自相矛盾)"
    );
}

#[test]
fn stale_generation_is_rejected() {
    let mut service = LyricService::new();
    service.replace_song(Some(song(1, 100, "current")));
    service.invalidate();
    let stale = service.generation;
    service.invalidate();

    assert_ne!(stale, service.generation);
    assert!(matches!(
        service.validate(SongTicket {
            bid: 1,
            sid: 100,
            generation: stale
        }),
        Err(Error::SongChanged)
    ));
}

#[test]
fn generation_is_monotonic() {
    let mut service = LyricService::new();
    let mut prev = service.generation;
    for _ in 0..5 {
        service.invalidate();
        assert!(service.generation > prev);
        prev = service.generation;
    }
}

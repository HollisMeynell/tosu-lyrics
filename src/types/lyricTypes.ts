export type LyricRawLine = {
    time: number;
    first: string;
    second?: string;
};

export type LyricWord = {
    text: string;
    startMs: number;
    durationMs?: number;
};

export type VocalTiming = {
    durationMs?: number;
    words?: LyricWord[];
};

export type LyricLine = VocalTiming & {
    main: string;
    origin?: string;
};

export type LyricTiming = {
    offset: number;
    speed: number;
};

export type SongTicket = {
    bid: number;
    sid: number;
    generation: number;
};

export type LyricState =
    | "ok"
    | "none"
    | "blocked"
    | "loading"
    | "cleared"
    | "failed";

export type LyricStateEvent = {
    bid: number | null;
    sid: number | null;
    generation: number;
    state: LyricState | "idle";
};

export type LineTiming = {
    duration: number;
    elapsed: number;
    receivedAt: number;
    paused: boolean;
};

export type LyricFrame = {
    lines: LyricLine[];
    index: number;
    timing: LineTiming | null;
};

export type MusicInfo = {
    title: string;
    artist: string;
    length: number;
    key: number | string;
};

/**
 * 请求到的原始 lyc 格式的字符串
 */
export type UnifiedLyricResult = {
    lyric: string; // 原版歌词
    trans?: string; // 翻译歌词
};

export interface MusicQueryInfoData {
    [key: string]: MusicInfo[];
}

export interface MusicQueryInfo {
    bid: number;
    title: string;
    data: MusicQueryInfoData;
}

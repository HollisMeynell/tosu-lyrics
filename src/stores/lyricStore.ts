import { batch, createSignal } from "solid-js";
import { WebsocketLyric } from "@/api/model.ts";
import {
    LineTiming,
    LyricLine,
    LyricStateEvent,
    SongTicket,
} from "@/types/lyricTypes.ts";

const [lyrics, setLyrics] = createSignal<LyricLine[]>([]);
const [cursor, setCursor] = createSignal(0);
const [lineTiming, setLineTiming] = createSignal<LineTiming | null>(null);
export { lyrics, cursor, lineTiming };
// 歌词是否正在加载 / 搜索: 由后端 `setLyricLoading` 广播驱动。
// 与歌词数据分开, 不参与 applyLyricEvent 的批处理, 避免影响正常歌词显示。
export const [lyricLoading, setLyricLoading] = createSignal(false);
export const [lyricStateEvent, setLyricStateEvent] =
    createSignal<LyricStateEvent>();
export const [candidatesReady, setCandidatesReady] = createSignal<SongTicket>();

const toDisplayLine = (line: {
    origin?: string;
    translation?: string;
}): LyricLine => {
    const { origin, translation } = line;
    if (translation != null) {
        return origin != null
            ? { main: translation, origin }
            : { main: translation };
    }
    return { main: origin ?? "" };
};

export const applyLyricEvent = (data: WebsocketLyric) => {
    const nextLyrics = data.lyric?.map(toDisplayLine) ?? lyrics();
    if (!nextLyrics.length) return clearLyrics();
    if (
        !Number.isInteger(data.current) ||
        data.current < 0 ||
        data.current >= nextLyrics.length
    )
        return;

    // 旧服务端只发剩余时长. 末行缺少音频长度时才用 4 秒兜底.
    const elapsed = data.elapsedTime ?? 0;
    const duration =
        data.durationMs ??
        (data.nextTime >= 0 ? elapsed + data.nextTime : 4000);
    batch(() => {
        setLyrics(nextLyrics);
        setCursor(data.current);
        setLineTiming(
            elapsed < 0
                ? null
                : {
                      duration: Math.max(1, duration),
                      elapsed,
                      receivedAt: performance.now(),
                      paused: data.paused ?? false,
                  }
        );
    });
};

export const clearLyrics = () => {
    batch(() => {
        setLyrics([]);
        setCursor(0);
        setLineTiming(null);
    });
};

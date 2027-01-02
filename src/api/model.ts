import type { FontShape, LyricMotion, Shadow } from "@/types/globalTypes";
import type {
    LyricStateEvent,
    SongTicket,
    VocalTiming,
} from "@/types/lyricTypes";
interface WebsocketMessage {
    type: string;
}

function isWebsocketMessage(obj: unknown): obj is WebsocketMessage {
    return (
        obj !== null &&
        typeof obj === "object" &&
        "type" in obj &&
        typeof obj.type === "string"
    );
}

function isLyric(obj: WebsocketMessage): obj is WebsocketLyric {
    return obj.type === "lyric";
}

function isSetting(obj: WebsocketMessage): obj is WebsocketSetting {
    return obj.type === "setting";
}

type WebsocketLyric = WebsocketMessage & {
    type: "lyric";
    lyric?: LyricLine[];
    current: number;
    nextTime: number;
    durationMs?: number;
    elapsedTime?: number;
    paused?: boolean;
    sequence: "up" | "down";
};

type WebsocketSetting<
    K extends keyof WebsocketSettingTypeMap = keyof WebsocketSettingTypeMap,
> = {
    [Key in K]: WebsocketMessage & {
        type: "setting";
        key: Key;
        value?: WebsocketSettingTypeMap[Key];
        echo?: string;
    };
}[K];

interface WebsocketSettingTypeMap {
    setClear: null;
    setFont: BaseLyricSetter;
    setFontSize: { first?: number; second?: number };
    setAlignment: BaseLyricSetter;
    setColor: BaseLyricSetter;
    setTranslationMain: boolean;
    setSecondShow: boolean;
    /** 歌词行数：1 / 3 / 5 / … / 15（标量，不是 Pair） */
    setLyricLines: number;
    setBlink: null;
    setShadow: { first?: Shadow; second?: Shadow };
    setFontShape: { first?: FontShape; second?: FontShape };
    setMotion: LyricMotion;
    /** 歌词加载中 / 加载结束: 展示端的 `.` 提示据此显示与清除 */
    setLyricLoading: boolean;
    setLyricState: LyricStateEvent;
    setCandidatesReady: SongTicket;
}

interface LyricLine extends VocalTiming {
    origin?: string;
    translation?: string;
}

interface BaseLyricSetter {
    first?: string;
    second?: string;
}

interface SongInfo {
    title: string;
    artist: string;
    length: string;
    key: string;
}

export { isWebsocketMessage, isLyric, isSetting };

export type {
    WebsocketMessage,
    WebsocketLyric,
    WebsocketSetting,
    WebsocketSettingTypeMap,
    BaseLyricSetter,
    SongInfo,
    LyricLine,
};

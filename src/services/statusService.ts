import { BACKEND_API_BASE } from "@/config/constants";
import { ApiError } from "@/services/settingsService";
import type {
    LyricStateEvent,
    LyricTiming,
    SongTicket,
} from "@/types/lyricTypes";

export interface CurrentSong {
    bid: number;
    sid: number;
    title: string;
    artist: string;
    /** 毫秒；-1 表示未能读取到音频时长 */
    length: number;
}

export interface LyricState {
    loaded: boolean;
    cleared: boolean;
    lineCount: number;
    /** 当前行下标；无歌词时为 -1 */
    current: number;
    /** 距离下一行开始的剩余毫秒；末行为 -1 */
    nextTime: number;
}

export interface StatusDto extends LyricTiming {
    song: CurrentSong | null;
    generation: number;
    lyricState: LyricStateEvent["state"];
    lyric: LyricState;
    blocked: boolean;
}

const STATUS_URL = `${BACKEND_API_BASE}/status`;

async function toApiError(res: Response): Promise<ApiError> {
    let code = "unknown";
    let message = `服务器返回错误（编号 ${res.status}）`;
    try {
        const body = await res.json();
        if (body?.error?.code) {
            code = body.error.code;
            message = body.error.message ?? message;
        }
    } catch {
        // 非 JSON 错误体时保留默认信息
    }
    return new ApiError(code, message, res.status);
}

/** 持续清屏，直到换歌 / 换源 / 上传歌词才恢复。独立于样式设置。 */
export async function clearDisplay(ticket: SongTicket): Promise<number> {
    const res = await fetch(`${BACKEND_API_BASE}/display/clear`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ...ticket, clearCache: true }),
    });
    if (!res.ok) throw await toApiError(res);
    const body = (await res.json()) as { ok: true; removed: number };
    return body.removed;
}

export async function fetchStatus(): Promise<StatusDto> {
    const res = await fetch(STATUS_URL);
    if (!res.ok) throw await toApiError(res);
    return (await res.json()) as StatusDto;
}

import { BACKEND_API_BASE } from "@/config/constants";
import { ApiError } from "@/services/settingsService";
import type { LyricTiming } from "@/types/lyricTypes";

export interface LyricLineDto {
    time: number;
    origin?: string;
    translation?: string;
}

export interface SongDto {
    bid: number;
    sid: number;
    title: string;
    artist: string;
    length: number;
}

export interface SourceBinding {
    sid: number;
    source: string;
    key: string;
}

export interface CurrentLyricDto extends LyricTiming {
    song: SongDto;
    current: number;
    nextTime: number;
    lyric: LyricLineDto[] | null;
    lyricState: "ok" | "blocked" | "none";
    blocked: boolean;
    source: SourceBinding | null;
}

export interface Candidate {
    source: string;
    key: string;
    title: string;
    artist: string;
    length: number;
    active: boolean;
    titleScore: number;
    durationDelta: number;
}

export interface CandidateListDto {
    total: number;
    items: Candidate[];
}

export interface PreviewDto {
    source: string;
    key: string;
    lineCount: number;
    lines: LyricLineDto[];
}

/**
 * 候选歌词状态：需加载（未检查）→ 无歌词 / 仅原文 / 有翻译。
 * 「无歌词」= 检查完成但没有可用歌词；「仅原文」= 有歌词但没有翻译。
 */
export type LyricStatus = "no-lyric" | "original-only" | "with-translation";

const LYRICS_URL = `${BACKEND_API_BASE}/lyrics`;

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
        /* 响应体不是 JSON 时保留默认的状态码提示 */
    }
    return new ApiError(code, message, res.status);
}

async function jsonOrThrow<T>(res: Response): Promise<T> {
    if (!res.ok) throw await toApiError(res);
    return (await res.json()) as T;
}

export async function fetchCurrentLyric(): Promise<CurrentLyricDto> {
    return jsonOrThrow<CurrentLyricDto>(await fetch(`${LYRICS_URL}/current`));
}

export async function fetchCandidates(): Promise<CandidateListDto> {
    return jsonOrThrow<CandidateListDto>(
        await fetch(`${LYRICS_URL}/search-results`)
    );
}

export async function searchLyrics(
    title?: string,
    artist?: string
): Promise<CandidateListDto> {
    return jsonOrThrow<CandidateListDto>(
        await fetch(`${LYRICS_URL}/search`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ title, artist }),
        })
    );
}

export async function previewCandidate(
    source: string,
    key: string
): Promise<PreviewDto> {
    const query = new URLSearchParams({ source, key });
    return jsonOrThrow<PreviewDto>(
        await fetch(`${LYRICS_URL}/preview?${query}`)
    );
}

export async function applySource(source: string, key: string): Promise<void> {
    await jsonOrThrow(
        await fetch(`${LYRICS_URL}/source`, {
            method: "PUT",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ source, key }),
        })
    );
}

export async function clearSource(): Promise<void> {
    await jsonOrThrow(
        await fetch(`${LYRICS_URL}/source`, { method: "DELETE" })
    );
}

export async function setLyricTiming(
    bid: number,
    field: keyof LyricTiming,
    value: number
): Promise<LyricTiming> {
    return jsonOrThrow<LyricTiming>(
        await fetch(`${LYRICS_URL}/${field}`, {
            method: "PUT",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ bid, [field]: value }),
        })
    );
}

export async function checkTranslations(
    items: { source: string; key: string }[]
): Promise<{ source: string; key: string; status: LyricStatus }[]> {
    if (items.length === 0) return [];
    const res = await fetch(`${LYRICS_URL}/translation-check`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ items }),
    });
    if (!res.ok) throw await toApiError(res);
    const body = (await res.json()) as {
        items: {
            source: string;
            key: string;
            hasLyric: boolean;
            hasTranslation: boolean;
        }[];
    };
    return (body.items ?? []).map((item) => ({
        source: item.source,
        key: item.key,
        status: !item.hasLyric
            ? "no-lyric"
            : item.hasTranslation
              ? "with-translation"
              : "original-only",
    }));
}

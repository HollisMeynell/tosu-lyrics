import {
    batch,
    createEffect,
    createMemo,
    createSignal,
    on,
    onCleanup,
} from "solid-js";
import {
    Candidate,
    CurrentLyricDto,
    LyricStatus,
    PreviewDto,
    applySource,
    clearSource,
    checkTranslations,
    fetchCurrentLyric,
    fetchCandidates,
    previewCandidate,
    searchLyrics,
    setLyricTiming,
} from "@/services/lyricsContentService";
import type { LyricTiming, SongTicket } from "@/types/lyricTypes";
import { ApiError } from "@/services/settingsService";
import { clearDisplay } from "@/services/statusService";
import { deleteLrc, enableLrc, uploadLrc } from "@/services/uploadService";
import { candidatesReady, lyricStateEvent } from "@/stores/lyricStore";

const message = (err: unknown) =>
    err instanceof Error ? err.message : String(err);

const candidateId = (c: { source: string; key: string }) =>
    `${c.source}|${c.key}`;

export function createLyricsContentController(withCandidates = false) {
    const [current, setCurrent] = createSignal<CurrentLyricDto | null>(null);
    const [noSong, setNoSong] = createSignal(false);
    const [loadError, setLoadError] = createSignal<string | null>(null);
    const [searching, setSearching] = createSignal(false);
    const [saving, setSaving] = createSignal(false);
    const [error, setError] = createSignal<string | null>(null);
    const [notice, setNotice] = createSignal<string | null>(null);
    const [autoItems, setAutoItems] = createSignal<Candidate[]>([]);
    const [manualSearch, setManualSearch] = createSignal<{
        items: Candidate[];
        songOnly: boolean;
    }>();
    const candidates = createMemo(() => manualSearch()?.items ?? autoItems());
    const [previews, setPreviews] = createSignal<Record<string, PreviewDto>>(
        {}
    );
    const [listLoading, setListLoading] = createSignal(false);
    const [previewTarget, setPreviewTarget] = createSignal<string | null>(null);
    const [lyricStatuses, setLyricStatuses] = createSignal<
        Record<string, LyricStatus>
    >({});

    let currentRequest = 0;
    let autoRequest = 0;
    let disposed = false;
    onCleanup(() => {
        disposed = true;
        currentRequest++;
        autoRequest++;
    });

    const resetSong = () => {
        setCurrent(null);
        setAutoItems([]);
        if (manualSearch()?.songOnly) setManualSearch(undefined);
        setPreviewTarget(null);
        setNotice(null);
        setError(null);
    };

    const loadCurrent = async () => {
        const request = ++currentRequest;
        setLoadError(null);
        try {
            const result = await fetchCurrentLyric();
            if (request !== currentRequest) return;
            const event = lyricStateEvent();
            if (event && result.generation < event.generation) return;
            batch(() => {
                const previous = current()?.song;
                if (
                    previous?.bid !== result.song.bid ||
                    previous.sid !== result.song.sid
                )
                    resetSong();
                setCurrent(result);
                setNoSong(false);
            });
        } catch (err) {
            if (request !== currentRequest) return;
            if (err instanceof ApiError && err.code === "no_song") {
                resetSong();
                setNoSong(true);
            } else {
                setLoadError(message(err));
            }
        }
    };

    createEffect(
        on(lyricStateEvent, (event) => {
            if (event) {
                const song = current()?.song;
                if (event.bid !== song?.bid || event.sid !== song?.sid)
                    resetSong();
                if (event.state === "idle") {
                    currentRequest++;
                    setNoSong(true);
                    setLoadError(null);
                    return;
                }
                setNoSong(false);
            }
            void loadCurrent();
        })
    );

    const ticket = createMemo<SongTicket | null>(() => {
        const value = current();
        if (!value) return null;
        const event = lyricStateEvent();
        if (event && event.generation > value.generation) return null;
        const { bid, sid } = value.song;
        return { bid, sid, generation: value.generation };
    });
    const generation = () =>
        ticket()?.generation ?? lyricStateEvent()?.generation;

    if (withCandidates) {
        let autoGeneration: number | undefined;
        const ready = createMemo(() => {
            if (manualSearch()) return null;
            const target = ticket();
            if (!target) return null;
            const event = candidatesReady();
            if (
                event &&
                event.generation === target.generation &&
                event.bid === target.bid &&
                event.sid === target.sid
            )
                return event;
            return current()?.lyricState === "loading"
                ? null
                : target.generation;
        });
        createEffect(
            on(ready, async (value) => {
                const request = ++autoRequest;
                if (value === null) {
                    setAutoItems([]);
                    return;
                }
                const expected = generation();
                try {
                    const result = await fetchCandidates();
                    if (
                        request !== autoRequest ||
                        result.generation !== expected ||
                        expected !== generation()
                    )
                        return;
                    const previous =
                        autoGeneration === result.generation ? autoItems() : [];
                    const existing = new Map(
                        previous.map((item) => [candidateId(item), item])
                    );
                    autoGeneration = result.generation;
                    setAutoItems(
                        result.items.map(
                            (item) => existing.get(candidateId(item)) ?? item
                        )
                    );
                } catch (err) {
                    if (request === autoRequest) setError(message(err));
                }
            })
        );
        createEffect(
            on(candidates, (items, previous) => {
                if (
                    previous?.length &&
                    previous.every((item) => items.includes(item))
                )
                    return;
                setPreviewTarget(null);
                setPreviews({});
                setLyricStatuses({});
            })
        );
    }

    const isBound = (candidate: Candidate) => {
        const binding = current()?.source;
        return (
            binding?.source === candidate.source &&
            binding.key === candidate.key
        );
    };

    const fillTranslations = async (items: Candidate[]) => {
        if (items.length === 0) return;
        try {
            // LRCLIB 不提供独立译文, 避免为状态标记串行下载整批歌词.
            const results = await checkTranslations(
                items
                    .filter(({ source }) => source !== "LRCLIB")
                    .slice(0, 60)
                    .map(({ source, key }) => ({ source, key }))
            );
            if (disposed || items !== candidates()) return;
            setLyricStatuses((prev) => {
                const next = { ...prev };
                for (const result of results) {
                    const id = candidateId(result);
                    if (!previews()[id]) next[id] = result.status;
                }
                return next;
            });
        } catch {
            // 状态查询失败不应隐藏可预览和绑定的候选.
        }
    };

    const search = async (title?: string, artist?: string) => {
        if (searching() || (!title && !ticket())) return;
        const expected = generation();
        setSearching(true);
        setError(null);
        setNotice(null);
        try {
            const result = await searchLyrics(title, artist);
            if (disposed) return;
            const latest = generation();
            if (
                (expected != null && expected !== result.generation) ||
                (latest != null && latest !== result.generation)
            ) {
                setNotice("歌曲已切换, 搜索结果已丢弃");
                return;
            }
            setManualSearch({ items: result.items, songOnly: !title });
            void fillTranslations(result.items);
            if (result.items.length === 0) setNotice("没有找到候选");
        } catch (err) {
            if (disposed) return;
            if (err instanceof ApiError && err.code === "song_changed") {
                setNotice("歌曲已切换, 搜索结果已丢弃");
            } else if (expected === generation()) {
                setError(message(err));
            }
        } finally {
            setSearching(false);
        }
    };

    const preview = async (candidate: Candidate, silent = false) => {
        const id = candidateId(candidate);
        try {
            const result = await previewCandidate(
                candidate.source,
                candidate.key
            );
            if (disposed || !candidates().includes(candidate)) return;
            setPreviews((prev) => ({ ...prev, [id]: result }));
            setLyricStatuses((prev) => ({
                ...prev,
                [id]: result.lines.some((line) => line.translation?.trim())
                    ? "with-translation"
                    : "original-only",
            }));
        } catch (err) {
            if (disposed || !candidates().includes(candidate)) return;
            if (err instanceof ApiError && err.code === "no_lyric") {
                setLyricStatuses((prev) => ({ ...prev, [id]: "no-lyric" }));
            } else {
                setLyricStatuses((prev) => ({ ...prev, [id]: "unavailable" }));
            }
            if (!silent && previewTarget() === id) {
                setPreviewTarget(null);
                setError(message(err));
            }
        }
    };

    const loadAllCandidateLyrics = async () => {
        if (listLoading()) return;
        const items = candidates();
        const queue = items.filter((item) => !previews()[candidateId(item)]);
        const worker = async () => {
            while (!disposed) {
                const next = queue.shift();
                if (!next || !candidates().includes(next)) return;
                await preview(next, true);
            }
        };
        setListLoading(true);
        try {
            await Promise.all([worker(), worker(), worker()]);
        } finally {
            setListLoading(false);
        }
    };

    const showPreview = async (candidate: Candidate) => {
        const id = candidateId(candidate);
        if (previewTarget() === id) {
            setPreviewTarget(null);
            return;
        }
        setError(null);
        setPreviewTarget(id);
        if (!previews()[id]) await preview(candidate);
    };

    const save = async (operation: (target: SongTicket) => Promise<string>) => {
        const target = ticket();
        if (!target || saving() || disposed) return false;
        const before = currentRequest;
        setSaving(true);
        setError(null);
        setNotice(null);
        try {
            const text = await operation(target);
            if (disposed) return false;
            if (before === currentRequest) await loadCurrent();
            const song = current()?.song;
            if (song?.bid !== target.bid || song.sid !== target.sid)
                return false;
            setNotice(text);
            return true;
        } catch (err) {
            if (disposed) return false;
            if (err instanceof ApiError && err.code === "song_changed") {
                await loadCurrent();
                setError("歌曲或歌词已变更, 操作未生效");
            } else if (target.generation === generation()) {
                setError(message(err));
            }
            return false;
        } finally {
            setSaving(false);
        }
    };

    const apply = (candidate: Candidate) =>
        save(async (target) => {
            await applySource(target, candidate.source, candidate.key);
            return `已绑定 ${candidate.title} (${candidate.source})`;
        });

    const revertToAuto = () =>
        save(async (target) => {
            await clearSource(target);
            return "已恢复自动匹配";
        });

    const clear = () =>
        save(async (target) => {
            const removed = await clearDisplay(target);
            return removed > 0
                ? `已清屏, 删除当前歌曲缓存 ${removed} 条`
                : "已清屏";
        });

    const upload = (file: File) =>
        save(async (target) => {
            const result = await uploadLrc(target, file);
            return `已保存 ${file.name} (${result.lines} 行)`;
        });

    const enableUpload = () =>
        save(async (target) => {
            await enableLrc(target);
            return "已启用上传的歌词";
        });

    const deleteUpload = () =>
        save(async (target) => {
            await deleteLrc(target);
            return "已永久删除上传的歌词";
        });

    const updateTiming = (field: keyof LyricTiming, value: number) =>
        save(async (target) => {
            const { offset, speed } = await setLyricTiming(
                target.bid,
                field,
                value
            );
            if (generation() === target.generation) {
                setCurrent((prev) =>
                    prev ? { ...prev, offset, speed } : prev
                );
            }
            return field === "speed"
                ? `歌词倍速已设为 ${speed}x`
                : `偏移已设为 ${offset} 毫秒`;
        });

    return {
        current,
        noSong,
        candidates,
        listLoading,
        loadAllCandidateLyrics,
        previews,
        lyricStatuses,
        previewTarget,
        searching,
        saving,
        canEdit: () => !!ticket() && !saving(),
        error: () => error() ?? loadError(),
        notice,
        candidateId,
        isBound,
        search,
        showPreview,
        apply,
        revertToAuto,
        upload,
        enableUpload,
        deleteUpload,
        updateTiming,
        clear,
        clearNotice: () => setNotice(null),
        setError,
    };
}

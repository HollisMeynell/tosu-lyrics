import {
    For,
    Show,
    Component,
    createSignal,
    createMemo,
    createEffect,
    onCleanup,
} from "solid-js";
import { Copy } from "@/assets/Icons";
import { Button } from "@/components/ui";
import { createLyricsContentController } from "@/hooks/useLyricsContent";
import { cursor, lineTiming } from "@/stores/lyricStore";
import { elapsedMs } from "@/utils/lyricScroll";
import { LyricLineDto } from "@/services/lyricsContentService";
import type { LyricState, LyricTiming } from "@/types/lyricTypes";

const stateHints: Record<LyricState, string> = {
    ok: "暂无歌词",
    none: "没有找到可用歌词",
    blocked: "这首歌已被拉黑, 不会显示歌词",
    loading: "正在加载歌词...",
    cleared: "已清屏, 换歌, 换源或上传后恢复显示",
    failed: "歌词加载失败, 请稍后重试或手动选择来源",
};

/** 最后一行返回 null，由调用方显示占位符 */
export const lineDuration = (
    lines: LyricLineDto[],
    index: number
): number | null => {
    const next = lines[index + 1];
    if (!next) return null;
    const delta = next.time - lines[index].time;
    return delta > 0 ? delta : null;
};

/**
 * 歌词行开始时间 → 固定 mm:ss（不显示毫秒，分钟允许超过 59）。
 *
 * 单位提醒：`/api/lyrics/current` 与 `/api/lyrics/preview` 返回的 `time` 都是
 * **毫秒**（后端把内部的秒 ×1000，见 server/lyrics.rs 与
 * lyric_content_service.rs 的 lines_to_json），所以必须先 /1000 ——
 * 直接把毫秒当秒用会得到几十倍偏大的分钟数。
 */
const formatTime = (milliseconds: number): string => {
    const totalSeconds = Math.max(0, Math.floor(milliseconds / 1000));
    const mm = String(Math.floor(totalSeconds / 60)).padStart(2, "0");
    const ss = String(totalSeconds % 60).padStart(2, "0");
    return `${mm}:${ss}`;
};

const MS_PER_PX = 10;
const timingInputClass =
    "max-md:flex-1 min-w-0 w-24 px-2 py-1 min-h-11 text-base tabular-nums border rounded-md";

const CurrentLyrics: Component<{
    controller: ReturnType<typeof createLyricsContentController>;
}> = (props) => {
    const c = props.controller;
    const [copied, setCopied] = createSignal(false);
    const [draggingMs, setDraggingMs] = createSignal<number | null>(null);
    let listRef: HTMLDivElement | undefined;

    const lines = createMemo<LyricLineDto[]>(() => c.current()?.lyric ?? []);

    const offsetShown = () => draggingMs() ?? c.current()?.offset ?? 0;
    const playbackTime = (line: LyricLineDto, offset = offsetShown()) =>
        Math.round(line.time / (c.current()?.speed ?? 1)) - offset;
    const [remaining, setRemaining] = createSignal(0);

    createEffect(() => {
        const timing = lineTiming();
        if (!timing || !lines()[cursor() + 1]) return;
        const refresh = () =>
            setRemaining(
                Math.max(0, Math.round(timing.duration - elapsedMs(timing)))
            );
        refresh();
        if (timing.paused) return;
        const timer = setInterval(refresh, 200);
        onCleanup(() => clearInterval(timer));
    });

    const copyAll = async () => {
        const text = lines()
            .map((l) => l.origin ?? "")
            .filter((t) => t.length > 0)
            .join("\n");
        if (!text) return;
        try {
            await navigator.clipboard.writeText(text);
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
        } catch {
            c.setError("复制失败：浏览器不允许使用剪贴板");
        }
    };

    const applyTiming = async (
        field: keyof LyricTiming,
        input: HTMLInputElement
    ) => {
        c.clearNotice();
        const value = input.valueAsNumber;
        if (field === "offset" && !Number.isInteger(value)) {
            c.setError("偏移请填整数 (毫秒)");
        } else if (field === "speed" && !(value >= 0.25 && value <= 4)) {
            c.setError("歌词倍速应在 0.25 到 4 之间");
        } else if (await c.updateTiming(field, value)) {
            return;
        }
        input.value = String(c.current()?.[field] ?? "");
    };

    // 拖动调整 offset：往下拖 = 希望歌词晚一点出现 = offset 变小
    let dragStartY = 0;
    let dragStartOffset = 0;
    let dragBid: number | undefined;
    let dragging = false;

    createEffect(() => {
        if (c.current()?.song.bid !== dragBid) {
            dragging = false;
            setDraggingMs(null);
        }
    });

    const onDragStart = (e: PointerEvent) => {
        if (!c.canEdit()) return;
        if (e.button !== 0) return;
        const target = e.currentTarget as HTMLElement;
        target.setPointerCapture(e.pointerId);
        dragging = true;
        dragBid = c.current()?.song.bid;
        dragStartY = e.clientY;
        dragStartOffset = c.current()?.offset ?? 0;
        setDraggingMs(dragStartOffset);
    };

    const onDragMove = (e: PointerEvent) => {
        if (!dragging) return;
        const deltaPx = e.clientY - dragStartY;
        setDraggingMs(dragStartOffset - Math.round(deltaPx * MS_PER_PX));
    };

    const onDragEnd = async (e: PointerEvent) => {
        if (!dragging) return;
        dragging = false;
        const target = e.currentTarget as HTMLElement;
        try {
            target.releasePointerCapture(e.pointerId);
        } catch {
            /* 指针已释放 */
        }
        const pending = draggingMs();
        setDraggingMs(null);
        if (pending === null || e.type === "pointercancel") return;
        if (pending === c.current()?.offset) return;
        await c.updateTiming("offset", pending);
    };

    const activeIndex = createMemo(() => {
        const live = cursor();
        const draggingOffset = draggingMs();
        if (draggingOffset === null) return live;
        const rows = lines();
        if (live < 0 || live >= rows.length) return live;
        const timing = lineTiming();
        const now =
            playbackTime(rows[live], c.current()?.offset ?? 0) +
            (timing ? elapsedMs(timing) : 0);
        let found = 0;
        for (let i = 0; i < rows.length; i++) {
            if (playbackTime(rows[i], draggingOffset) <= now) found = i;
            else break;
        }
        return found;
    });

    /** 本页阅读区是否自动跟随当前时间戳（只影响本页，不影响展示端） */
    const [autoFollow, setAutoFollow] = createSignal(true);

    /**
     * 只滚动歌词列表**自身**，刻意不使用 `scrollIntoView`。
     *
     * `scrollIntoView` 会连带滚动**所有可滚动祖先** —— 包括 Controller 外层的
     * `overflow-y-auto` 容器，于是每次当前行变化都会把整个页面拽回当前行位置，
     * 表现就是"鼠标滚轮往下滚之后又跳回原位"。这里直接设置列表自身的 scrollTop，
     * 外层页面的滚动位置完全不受影响。
     */
    const scrollToIndex = (index: number) => {
        const box = listRef;
        if (index < 0 || !box) return;
        const el = box.querySelector<HTMLElement>(`[data-line="${index}"]`);
        if (!el) return;
        // 列表容器带 relative，offsetTop 就是相对列表内容区的偏移
        const target = el.offsetTop - (box.clientHeight - el.clientHeight) / 2;
        const reduced = window.matchMedia(
            "(prefers-reduced-motion: reduce)"
        ).matches;
        box.scrollTo({
            top: Math.max(0, target),
            behavior: reduced || dragging ? "auto" : "smooth",
        });
    };

    const shouldFollow = createMemo(
        () => draggingMs() !== null || autoFollow()
    );
    createEffect(() => {
        if (shouldFollow() && lines().length) scrollToIndex(activeIndex());
    });

    return (
        <div class="flex flex-col gap-3">
            <div class="flex flex-row items-center flex-wrap gap-2 md:gap-3">
                <Show when={lines().length > 0}>
                    <Button
                        class="max-md:flex-auto px-2 md:px-4 py-1"
                        onClick={copyAll}
                    >
                        <Copy
                            stroke="currentColor"
                            class="mr-2 w-4 h-4 inline"
                        />
                        {copied() ? "已复制" : "复制原文"}
                    </Button>
                </Show>

                <Button
                    class="max-md:flex-auto px-2 md:px-4 py-1"
                    onClick={() => c.clear()}
                    disabled={!c.canEdit()}
                >
                    清屏
                </Button>

                <Button
                    class="max-md:flex-auto px-2 md:px-4 py-1"
                    onClick={() => setAutoFollow(!autoFollow())}
                >
                    {autoFollow() ? "停止滚动" : "继续滚动"}
                </Button>

                <Show when={c.current()}>
                    {(cur) => (
                        <>
                            <div class="flex items-center gap-2 text-sm max-md:w-full">
                                <label for="lyric-offset" class="w-20">
                                    偏移 (毫秒)
                                </label>
                                <input
                                    id="lyric-offset"
                                    type="number"
                                    class={timingInputClass}
                                    value={offsetShown()}
                                    onChange={(e) =>
                                        applyTiming("offset", e.currentTarget)
                                    }
                                    disabled={!c.canEdit()}
                                />
                                <Button
                                    class="px-3 py-1"
                                    onClick={() => c.updateTiming("offset", 0)}
                                    disabled={
                                        !c.canEdit() || cur().offset === 0
                                    }
                                >
                                    归零
                                </Button>
                            </div>
                            <div class="flex items-center gap-2 text-sm max-md:w-full">
                                <label for="lyric-speed" class="max-md:w-20">
                                    歌词倍速
                                </label>
                                <input
                                    id="lyric-speed"
                                    type="number"
                                    inputmode="decimal"
                                    min="0.25"
                                    max="4"
                                    step="0.001"
                                    title="当前谱面可调 0.25 到 4 倍, 大于 1 加快, 小于 1 放慢"
                                    class={timingInputClass}
                                    value={cur().speed}
                                    onChange={(e) =>
                                        applyTiming("speed", e.currentTarget)
                                    }
                                    disabled={!c.canEdit()}
                                />
                                <Button
                                    class="px-3 py-1"
                                    onClick={() => c.updateTiming("speed", 1)}
                                    disabled={!c.canEdit() || cur().speed === 1}
                                >
                                    原速
                                </Button>
                            </div>
                            <Show when={lines().length > 0 && lineTiming()}>
                                <span class="text-sm text-gray-500 tabular-nums max-md:basis-full">
                                    当前第 {cursor() + 1} 行
                                    <Show when={lines()[cursor() + 1]}>
                                        {" · 距下一行 "}
                                        {remaining()} 毫秒
                                    </Show>
                                </span>
                            </Show>
                        </>
                    )}
                </Show>
            </div>

            <Show when={c.current()?.source || c.current()?.uploadActive}>
                <div class="flex flex-row flex-wrap items-center gap-3 text-sm">
                    <Show when={c.current()?.source}>
                        {(binding) => (
                            <span class="px-2 py-1 rounded bg-gray-100 dark:bg-gray-800">
                                {c.current()?.uploadActive
                                    ? "备用绑定"
                                    : "已绑定"}
                                : {binding().source}
                            </span>
                        )}
                    </Show>
                    <Button
                        class="px-3 py-1"
                        onClick={() => c.revertToAuto()}
                        disabled={!c.canEdit()}
                    >
                        恢复自动匹配
                    </Button>
                </div>
            </Show>

            <Show when={lines().length === 0 && c.current()}>
                {(value) => (
                    <p class="text-sm text-gray-500">
                        {stateHints[value().lyricState]}
                    </p>
                )}
            </Show>

            <Show when={lines().length > 0}>
                <div class="flex flex-col items-start gap-2 md:flex-row md:items-center md:gap-3 text-xs text-gray-500">
                    <span
                        class="cursor-ns-resize select-none touch-none px-4 py-2 min-h-11 md:px-6 md:py-3 text-base rounded-lg border md:border-2 border-dashed border-gray-400 hover:border-[#ec4899] hover:text-[#ec4899] transition-colors"
                        onPointerDown={onDragStart}
                        onPointerMove={onDragMove}
                        onPointerUp={onDragEnd}
                        onPointerCancel={onDragEnd}
                        title="按住上下拖动可微调偏移"
                    >
                        ⇕ 拖动这里调整偏移
                    </span>
                    <Show when={draggingMs() !== null}>
                        <span class="text-[#ec4899]">
                            拖动中: {offsetShown()} 毫秒 (松手后生效)
                        </span>
                    </Show>
                    <span>
                        共 {lines().length} 行 · 每行左侧是开始时间（分:秒）
                    </span>
                </div>
            </Show>

            <div
                ref={listRef}
                class="relative max-md:empty:hidden max-h-[clamp(12rem,42dvh,420px)] md:max-h-[420px] overflow-y-auto rounded-md border border-gray-200 dark:border-gray-700 p-1 md:p-2"
            >
                <For each={lines()}>
                    {(item, index) => (
                        <div
                            data-line={index()}
                            class={`flex flex-row items-start my-1 gap-2 md:gap-3 max-w-[820px] px-2 py-1 rounded ${
                                index() === activeIndex()
                                    ? "bg-pink-50 dark:bg-pink-900/20"
                                    : ""
                            }`}
                        >
                            <span class="text-xs text-gray-400 w-10 md:w-16 shrink-0 pt-1 text-right tabular-nums">
                                {formatTime(playbackTime(item))}
                            </span>
                            <div class="grow min-w-0 wrap-anywhere flex flex-col">
                                <p
                                    class={
                                        index() === activeIndex()
                                            ? "text-base md:text-xl text-[#ec4899]"
                                            : "text-base md:text-xl"
                                    }
                                >
                                    {item.origin}
                                </p>
                                <Show when={item.translation}>
                                    <p class="text-sm text-gray-500">
                                        {item.translation}
                                    </p>
                                </Show>
                            </div>
                        </div>
                    )}
                </For>
            </div>
        </div>
    );
};

export default CurrentLyrics;

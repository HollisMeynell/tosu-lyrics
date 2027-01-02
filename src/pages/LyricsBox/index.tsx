import {
    Component,
    createEffect,
    createMemo,
    createSignal,
    For,
    on,
    onCleanup,
    Show,
} from "solid-js";
import {
    alignment,
    font,
    fontSize,
    lyricLines,
    motion,
    secondFont,
    showSecond,
    useTranslationAsMain,
} from "@/stores/settingsStore";
import { cursor, lineTiming, lyricLoading, lyrics } from "@/stores/lyricStore";
import type { LyricFrame } from "@/types/lyricTypes";
import { loadFont } from "@/utils/fonts";
import {
    boxLineCount,
    lineDistance,
    lineLevel,
    lineLevelScale,
    lineOffset,
    lyricBoxHeight,
    lyricHeightScale,
    visibleSideCount,
    windowLineCount,
} from "@/utils/lyricLines";
import { LYRIC_CURVES } from "@/utils/lyricScroll";
import LyricText from "./LyricText";
import "./LyricsBox.css";

const BLINK_FRAME: LyricFrame = {
    lines: [
        { main: "调试中", origin: "Testing" },
        { main: "正在调试中", origin: "Testing..." },
        { main: "调试中", origin: "Testing" },
    ],
    index: 1,
    timing: null,
};

const [blinkRequest, requestBlink] = createSignal(0);
export const lyricBlink = () => requestBlink((n) => n + 1);

export interface LyricsBoxProps {
    viewportLines?: number;
    preview?: LyricFrame;
}

interface PageProps {
    frame: LyricFrame;
    side: number;
    heightScale: number;
    reduced: boolean;
    leaving: boolean;
}

const LyricPage: Component<PageProps> = (props) => {
    // 上下各保留一行, 滚动时复用原有节点, 不渲染整首歌.
    const start = () => Math.max(0, props.frame.index - props.side - 1);
    const rows = () => {
        const { index, lines, timing } = props.frame;
        // 前奏和首句共用行号 0, 逐字入场前不能先显示整句.
        if (
            index === 0 &&
            !timing &&
            !props.reduced &&
            motion().character !== "none"
        )
            return [];
        return lines.slice(start(), index + props.side + 2);
    };

    return (
        <ul
            class="lyric-page"
            classList={{ "is-leaving": props.leaving }}
            aria-hidden={props.leaving}
        >
            <For each={rows()}>
                {(line, offset) => {
                    const index = () => start() + offset();
                    const translatedMain = () =>
                        useTranslationAsMain() && !!line.origin && !!line.main;
                    const main = () =>
                        translatedMain() ? line.main : line.origin || line.main;
                    const second = () =>
                        showSecond() && line.origin && line.main
                            ? translatedMain()
                                ? line.origin
                                : line.main
                            : undefined;
                    const distance = () =>
                        lineDistance(index(), props.frame.index);
                    const active = () => distance() === 0;
                    const level = () => lineLevel(distance());
                    const position = () =>
                        (lineOffset(index() - props.frame.index) *
                            props.heightScale) /
                        16;
                    const timing = createMemo(() => {
                        const clock = active() ? props.frame.timing : null;
                        return clock && line.durationMs
                            ? { ...clock, duration: line.durationMs }
                            : clock;
                    });
                    return (
                        <li
                            class="lyric-row"
                            classList={{ "is-active": active() }}
                            aria-hidden={!active()}
                            style={{
                                transform: `translateY(${position()}em) scale(${lineLevelScale(level())})`,
                                opacity:
                                    distance() > props.side
                                        ? 0
                                        : [1, 0.68, 0.44][level()],
                            }}
                        >
                            <LyricText
                                text={main()}
                                words={
                                    translatedMain() ? undefined : line.words
                                }
                                timing={timing()}
                                reduced={props.reduced}
                            />
                            <Show when={second()}>
                                {(text) => (
                                    <LyricText
                                        secondary
                                        text={text()}
                                        words={
                                            translatedMain()
                                                ? line.words
                                                : undefined
                                        }
                                        timing={timing()}
                                        reduced={props.reduced}
                                    />
                                )}
                            </Show>
                        </li>
                    );
                }}
            </For>
        </ul>
    );
};

const LyricsBox: Component<LyricsBoxProps> = (props) => {
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const [reduced, setReduced] = createSignal(media.matches);
    const syncMotion = () => setReduced(media.matches);
    media.addEventListener("change", syncMotion);
    onCleanup(() => media.removeEventListener("change", syncMotion));

    const [blinking, setBlinking] = createSignal(false);
    createEffect(
        on(
            blinkRequest,
            () => {
                setBlinking(true);
                const timer = setTimeout(() => setBlinking(false), 2500);
                onCleanup(() => clearTimeout(timer));
            },
            { defer: true }
        )
    );

    const [loadingDots, setLoadingDots] = createSignal(1);
    const loading = () => lyricLoading() && !lyrics().length && !blinking();
    createEffect(() => {
        if (!loading()) return;
        setLoadingDots(1);
        const timer = setInterval(
            () => setLoadingDots((n) => (n % 5) + 1),
            500
        );
        onCleanup(() => clearInterval(timer));
    });
    createEffect(on([font, secondFont], () => void loadFont()));

    const current = createMemo<LyricFrame>(() => {
        if (blinking() && !lyrics().length) return BLINK_FRAME;
        return (
            props.preview ?? {
                lines: lyrics(),
                index: cursor(),
                timing: lineTiming(),
            }
        );
    });
    const visibleLines = () =>
        windowLineCount(lyricLines(), props.viewportLines);
    const scale = () =>
        lyricHeightScale(
            fontSize().first,
            showSecond() ? fontSize().second : 0
        );
    const height = (lines: number) => (lyricBoxHeight(lines) * scale()) / 16;
    const boxHeight = () =>
        height(boxLineCount(lyricLines(), props.viewportLines));
    const transition = createMemo(() =>
        reduced() ? "none" : motion().transition
    );
    const duration = () =>
        Math.min(
            motion().durationMs,
            (current().timing?.duration ?? 2400) * 0.55
        );
    const [scene, setScene] = createSignal<{
        active: LyricFrame;
        leaving?: LyricFrame;
        scroll?: boolean;
    }>({ active: current() });
    let exitTimer: number | undefined;
    onCleanup(() => window.clearTimeout(exitTimer));

    createEffect(
        on([current, transition], ([active, mode], previous) => {
            const before = previous?.[0];
            const sameSong = before && active.lines === before.lines;
            // 同行校时只更新播放时钟, 不打断正在进行的换行.
            if (
                sameSong &&
                active.index === before.index &&
                mode === previous?.[1]
            ) {
                setScene((scene) => ({ ...scene, active }));
                return;
            }
            window.clearTimeout(exitTimer);
            const adjacent =
                sameSong &&
                active.index !== before.index &&
                (Math.abs(active.index - before.index) === 1 ||
                    !!props.preview);
            if (!adjacent || mode === "none" || mode === "scroll") {
                setScene({ active, scroll: adjacent && mode === "scroll" });
                return;
            }
            setScene({ active, leaving: before });
            exitTimer = window.setTimeout(() => {
                setScene(({ active }) => ({ active }));
            }, duration());
        })
    );

    // 纵向滚动只移动行. 横向与淡化需要同时保留上一页和新页.
    const pageKeys = () => {
        const { active, leaving } = scene();
        if (transition() === "scroll" || transition() === "none") return [-1];
        return leaving ? [leaving.index, active.index] : [active.index];
    };

    return (
        <div
            class="lyric-stage"
            classList={{
                "is-blinking": blinking(),
                "is-empty": !loading() && !current().lines.length,
            }}
            data-transition={transition()}
            style={{
                height: `${boxHeight()}em`,
                "--lyric-em-height": boxHeight(),
                "font-size": props.viewportLines
                    ? `calc(var(--preview-size, 1rem) / ${scale()})`
                    : undefined,
                "--lyric-align": alignment(),
                "--lyric-justify":
                    alignment() === "left"
                        ? "flex-start"
                        : alignment() === "right"
                          ? "flex-end"
                          : "center",
                "--lyric-curve": LYRIC_CURVES[motion().easing],
                "--lyric-duration": `${duration()}ms`,
                "--lyric-progress": motion().progressColor,
                "--lyric-sub-height": `${fontSize().second * 1.1}em`,
            }}
        >
            <Show when={loading()}>
                <div class="lyric-loading">
                    <LyricText
                        text={".".repeat(loadingDots())}
                        timing={null}
                        reduced={reduced()}
                    />
                </div>
            </Show>
            <div
                class="lyric-window"
                classList={{
                    "is-scrolling": scene().scroll && transition() === "scroll",
                    "is-switching": !!scene().leaving,
                }}
                style={{ height: `${height(visibleLines())}em` }}
            >
                <For each={pageKeys()}>
                    {(key) => {
                        const leaving = () => key === scene().leaving?.index;
                        return (
                            <LyricPage
                                frame={
                                    leaving()
                                        ? scene().leaving!
                                        : scene().active
                                }
                                leaving={leaving()}
                                side={visibleSideCount(visibleLines())}
                                heightScale={scale()}
                                reduced={reduced()}
                            />
                        );
                    }}
                </For>
            </div>
        </div>
    );
};

export default LyricsBox;

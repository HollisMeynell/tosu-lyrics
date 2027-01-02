import { createEffect, createSignal, on, onCleanup, Show } from "solid-js";
import LyricsBox from "@/pages/LyricsBox";
import { lyricLoading, lyrics } from "@/stores/lyricStore";
import { motion, textColor } from "@/stores/settingsStore";
import type { LyricFrame, LineTiming } from "@/types/lyricTypes";
import { parseColor } from "@/utils/color";
import { elapsedMs } from "@/utils/lyricScroll";
import { CONTROLLER_VIEWPORT_LINES } from "@/utils/lyricLines";

const sample = [
    { main: "晚风吹过长街", origin: "Evening winds drift by" },
    { main: "灯火沿着河岸亮起", origin: "Lights bloom along the river" },
    { main: "云影掠过水面", origin: "Clouds skim the water" },
    { main: "星光落在你肩上", origin: "Starlight on your shoulder" },
    { main: "月亮藏进屋檐", origin: "The moon slips behind the roofs" },
];
const lines = [...sample.slice(-2), ...sample, ...sample.slice(0, 2)];
const advance = (index: number) => ((index - 1) % sample.length) + 2;
const nextLine = (index: number): LyricFrame => ({
    lines,
    index,
    timing: {
        duration: 3600,
        elapsed: 0,
        receivedAt: performance.now(),
        paused: false,
    },
});

export default function ControllerPreview(props: { allowSample: boolean }) {
    const lightBackground = () => {
        const { rgb } = parseColor(textColor().first);
        const [r, g, b] = [1, 3, 5].map((i) =>
            parseInt(rgb.slice(i, i + 2), 16)
        );
        return 0.2126 * r + 0.7152 * g + 0.0722 * b < 120;
    };
    const [preview, setPreview] = createSignal<LyricFrame>();
    const useSample = () =>
        props.allowSample && !lyrics().length && !lyricLoading();
    createEffect(() => setPreview(useSample() ? nextLine(2) : undefined));

    createEffect(
        on(motion, (value, before) => {
            const frame = preview();
            if (!frame || frame.timing?.paused || !before) return;
            if (
                value.transition !== before.transition ||
                value.easing !== before.easing ||
                value.durationMs !== before.durationMs
            ) {
                setPreview(nextLine(advance(frame.index)));
            } else if (
                value.character !== before.character ||
                value.slideEasing !== before.slideEasing ||
                value.staggerMs !== before.staggerMs ||
                value.progress !== before.progress ||
                value.progressTarget !== before.progressTarget
            ) {
                setPreview(nextLine(frame.index));
            }
        })
    );

    createEffect(() => {
        const frame = preview();
        if (!frame?.timing || frame.timing.paused) return;
        const timer = setTimeout(() => {
            setPreview(nextLine(advance(frame.index)));
        }, frame.timing.duration - frame.timing.elapsed);
        onCleanup(() => clearTimeout(timer));
    });

    const toggle = (timing: LineTiming) => {
        const now = performance.now();
        const elapsed = elapsedMs(timing, now);
        setPreview({
            ...preview()!,
            timing: {
                ...timing,
                elapsed,
                receivedAt: now,
                paused: !timing.paused,
            },
        });
    };

    return (
        <div
            class="controller-preview"
            classList={{ "light-backdrop": lightBackground() }}
        >
            <LyricsBox
                viewportLines={CONTROLLER_VIEWPORT_LINES}
                preview={preview()}
            />
            <Show when={preview()?.timing}>
                {(timing) => (
                    <button
                        class="sample-control"
                        type="button"
                        aria-label={
                            timing().paused ? "继续示例预览" : "暂停示例预览"
                        }
                        onClick={() => toggle(timing())}
                    >
                        <svg
                            class="size-3"
                            viewBox="0 0 16 16"
                            fill="currentColor"
                            aria-hidden="true"
                        >
                            <path
                                d={
                                    timing().paused
                                        ? "M4 2V14L14 8Z"
                                        : "M3 2H6V14H3ZM10 2H13V14H10Z"
                                }
                            />
                        </svg>
                        示例预览
                    </button>
                )}
            </Show>
        </div>
    );
}

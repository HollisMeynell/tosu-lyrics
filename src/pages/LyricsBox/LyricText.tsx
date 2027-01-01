import { createEffect, createMemo, Index, onCleanup, Show } from "solid-js";
import {
    alignment,
    font,
    fontShape,
    fontSize,
    loadedSubFamily,
    motion,
    secondFont,
    shadow,
    textColor,
} from "@/stores/settingsStore";
import type { LineTiming } from "@/types/lyricTypes";
import { resolveFamily } from "@/utils/fonts";
import { followLongLine, syncAnimation } from "@/utils/lyricScroll";

const segmenter =
    typeof Intl.Segmenter === "function"
        ? new Intl.Segmenter(undefined, { granularity: "grapheme" })
        : null;

function splitCharacters(text: string) {
    // 限制异常长的上传行创建的动画数, 不截断显示文本.
    if (text.length > 512) return [];
    const chars = segmenter
        ? Array.from(segmenter.segment(text), (item) => item.segment)
        : Array.from(text);
    return chars.length <= 160 ? chars : [];
}

const entrance = {
    typewriter: [{ opacity: 0 }, { opacity: 1 }],
    rise: [
        { opacity: 0, transform: "translateY(0.32em)" },
        { opacity: 1, transform: "translateY(0)" },
    ],
    pop: [
        { opacity: 0, transform: "scale(0.55) translateY(0.18em)" },
        { opacity: 1, transform: "scale(1.1)", offset: 0.65 },
        { opacity: 1, transform: "scale(1)" },
    ],
};

function sweep(node: Element, timing: LineTiming, index = 0, count = 1) {
    const duration = timing.duration / count;
    const animation = node.animate(
        [{ backgroundPosition: "100% 0" }, { backgroundPosition: "0% 0" }],
        { duration, delay: duration * index, fill: "both" }
    );
    syncAnimation(animation, timing);
    onCleanup(() => animation.cancel());
}

interface LyricTextProps {
    text: string;
    timing: LineTiming | null;
    reduced: boolean;
    secondary?: boolean;
}

export default function LyricText(props: LyricTextProps) {
    let box!: HTMLParagraphElement;
    let ink!: HTMLSpanElement;
    const kind = props.secondary ? "second" : "first";
    const active = () => !props.secondary && !!props.timing;
    const progress = createMemo(() => active() && motion().progress);
    const style = () => {
        const shape = fontShape()[kind];
        const shade = shadow()[kind];
        const shadeValue = `${shade.offsetX}px ${shade.offsetY}px ${shade.blur}px ${shade.color}`;
        const family =
            props.secondary && !secondFont()
                ? loadedSubFamily() || resolveFamily(font())
                : resolveFamily(props.secondary ? secondFont() : font());
        return {
            "--lyric-color": textColor()[kind],
            "font-family": family,
            "font-size": `${fontSize()[kind]}em`,
            "font-weight": shape.weight,
            "font-stretch": `${shape.width}%`,
            "font-style": shape.slant ? `oblique ${shape.slant}deg` : "normal",
            "text-shadow": shade.enable && !progress() ? shadeValue : "none",
            filter:
                shade.enable && progress()
                    ? `drop-shadow(${shadeValue})`
                    : "none",
        };
    };
    const character = createMemo(() =>
        active() && !props.reduced ? motion().character : "none"
    );
    const stagger = createMemo(() => motion().staggerMs);
    const chars = createMemo(() =>
        character() === "none" ? [] : splitCharacters(props.text)
    );

    createEffect(() => {
        if (props.timing) {
            onCleanup(
                followLongLine(
                    box,
                    ink,
                    alignment(),
                    props.timing,
                    props.reduced
                )
            );
        }
    });

    createEffect(() => {
        const timing = props.timing;
        if (!timing || props.secondary) return;
        const mode = character();
        const count = chars().length;
        if (mode === "none" || !count) {
            if (progress()) sweep(ink, timing);
            return;
        }

        const duration =
            mode === "typewriter" ? 1 : Math.min(260, timing.duration * 0.25);
        const maxStep =
            Math.max(0, timing.duration * 0.85 - duration) /
            Math.max(1, count - 1);
        const step = Math.min(stagger() || 5000 / count, maxStep);
        Array.from(ink.children).forEach((node, index) => {
            const animation = node.animate(entrance[mode], {
                delay: step * index,
                duration,
                easing: "cubic-bezier(.22,.8,.28,1)",
                fill: "both",
            });
            syncAnimation(animation, timing);
            onCleanup(() => animation.cancel());
            if (progress()) sweep(node, timing, index, count);
        });
    });

    return (
        <p
            ref={box}
            class="lyric-text"
            classList={{ "lyric-secondary": props.secondary }}
        >
            <span
                ref={ink}
                class="lyric-ink"
                style={style()}
                classList={{ "lyric-sweep": progress() && !chars().length }}
                aria-label={chars().length ? props.text : undefined}
            >
                <Show when={chars().length} fallback={props.text}>
                    <Index each={chars()}>
                        {(char) => (
                            <span
                                aria-hidden="true"
                                class="lyric-glyph"
                                classList={{ "lyric-sweep": progress() }}
                            >
                                {char()}
                            </span>
                        )}
                    </Index>
                </Show>
            </span>
        </p>
    );
}

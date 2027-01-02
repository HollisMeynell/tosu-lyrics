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
import type { LineTiming, LyricWord } from "@/types/lyricTypes";
import { resolveFamily } from "@/utils/fonts";
import {
    followLongLine,
    LYRIC_CURVES,
    syncAnimation,
} from "@/utils/lyricScroll";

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

type Glyph = { text: string; startMs?: number; durationMs?: number };

function splitGlyphs(
    text: string,
    words: LyricWord[] | undefined,
    animate: boolean,
    lineDuration: number
): Glyph[] {
    const chars = splitCharacters(text);
    if (!chars.length) return [];
    const fallback = () => (animate ? chars.map((text) => ({ text })) : []);
    if (!words?.length || words.map((word) => word.text).join("") !== text)
        return fallback();

    const glyphs: Glyph[] = [];
    let cursor = 0;
    for (const word of words) {
        const first = cursor;
        let width = 0;
        while (width < word.text.length && cursor < chars.length) {
            width += chars[cursor++].length;
        }
        // 词边界不能切开组合字符. 词内只给可见字素分配演唱时间.
        if (!width || width !== word.text.length) return fallback();
        const span =
            word.durationMs ?? Math.max(1, lineDuration - word.startMs);
        if (!animate) {
            glyphs.push({ ...word, durationMs: span });
            continue;
        }
        const group = chars.slice(first, cursor);
        const count = group.filter((char) => char.trim()).length;
        const durationMs = span / Math.max(1, count);
        let startMs = word.startMs;
        for (const char of group) {
            glyphs.push({ text: char, startMs, durationMs });
            if (char.trim()) startMs += durationMs;
        }
    }
    return glyphs;
}

const slideIn = (turns: number) => [
    {
        opacity: 0,
        transform: "translateX(3em) rotate(0turn)",
        transformOrigin: "center",
    },
    { opacity: 1, offset: 0.2 },
    {
        opacity: 1,
        transform: `translateX(0) rotate(${turns}turn)`,
        transformOrigin: "center",
    },
];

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
    slide: slideIn(0),
    roll: slideIn(-1),
};

function sweep(
    node: Element,
    timing: LineTiming,
    delay = 0,
    duration = timing.duration
) {
    const animation = node.animate(
        [{ backgroundPosition: "100% 0" }, { backgroundPosition: "0% 0" }],
        { duration, delay, fill: "both" }
    );
    syncAnimation(animation, timing);
    onCleanup(() => animation.cancel());
}

interface LyricTextProps {
    text: string;
    words?: LyricWord[];
    timing: LineTiming | null;
    reduced: boolean;
    secondary?: boolean;
}

export default function LyricText(props: LyricTextProps) {
    let box!: HTMLParagraphElement;
    let ink!: HTMLSpanElement;
    const kind = props.secondary ? "second" : "first";
    const target = props.secondary ? "secondary" : "main";
    const progress = createMemo(
        () =>
            !!props.timing &&
            motion().progress &&
            motion().progressTarget === target
    );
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
        !props.secondary && props.timing && !props.reduced
            ? motion().character
            : "none"
    );
    const slideEasing = createMemo(() => LYRIC_CURVES[motion().slideEasing]);
    const stagger = createMemo(() => motion().staggerMs);
    const glyphs = createMemo(() => {
        const timing = props.timing;
        if (!timing) return [];
        const animate = character() !== "none";
        if (!animate && !(progress() && props.words?.length)) return [];
        return splitGlyphs(props.text, props.words, animate, timing.duration);
    });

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
        if (!timing) return;
        const mode = character();
        const parts = glyphs();
        const count = parts.length;
        if (!count) {
            if (progress()) sweep(ink, timing);
            return;
        }

        const sliding = mode === "slide" || mode === "roll";
        const easing = sliding ? slideEasing() : "cubic-bezier(.22,.8,.28,1)";
        const duration =
            mode === "typewriter"
                ? 1
                : Math.min(sliding ? 400 : 260, timing.duration * 0.25);
        const maxStep =
            Math.max(0, timing.duration * 0.85 - duration) /
            Math.max(1, count - 1);
        const step = Math.min(stagger() || 5000 / count, maxStep);
        Array.from(ink.children).forEach((node, index) => {
            const part = parts[index];
            if (mode !== "none") {
                const animation = node.animate(entrance[mode], {
                    delay: part.startMs ?? step * index,
                    duration: Math.min(duration, part.durationMs ?? duration),
                    easing,
                    fill: "both",
                });
                syncAnimation(animation, timing);
                onCleanup(() => animation.cancel());
            }
            if (progress()) {
                const span = part.durationMs ?? timing.duration / count;
                sweep(node, timing, part.startMs ?? span * index, span);
            }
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
                classList={{ "lyric-sweep": progress() && !glyphs().length }}
                aria-label={glyphs().length ? props.text : undefined}
            >
                <Show when={glyphs().length} fallback={props.text}>
                    <Index each={glyphs()}>
                        {(glyph) => (
                            <span
                                aria-hidden="true"
                                class="lyric-glyph"
                                classList={{ "lyric-sweep": progress() }}
                            >
                                {glyph().text}
                            </span>
                        )}
                    </Index>
                </Show>
            </span>
        </p>
    );
}

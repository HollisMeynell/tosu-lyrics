import type { AlignType } from "@/types/globalTypes";
import type { LineTiming } from "@/types/lyricTypes";

export const LYRIC_CURVES = {
    smooth: "cubic-bezier(.4,0,.2,1)",
    easeOut: "cubic-bezier(.16,1,.3,1)",
    linear: "linear",
    spring: "cubic-bezier(.24,1.35,.4,1)",
};

export function elapsedMs(timing: LineTiming, now = performance.now()) {
    return timing.elapsed + (timing.paused ? 0 : now - timing.receivedAt);
}

export function syncAnimation(animation: Animation, timing: LineTiming) {
    if (timing.paused) animation.pause();
    animation.currentTime = elapsedMs(timing);
}

// 主副行分别测量. 切换用 transform 缩放, 不影响未缩放的布局宽度.
export function followLongLine(
    box: HTMLElement,
    text: HTMLElement,
    align: AlignType,
    timing: LineTiming,
    reduced: boolean
) {
    let animation: Animation | undefined;
    let lastWidth = 0;
    let lastTextWidth = 0;
    const measure = () => {
        const width = box.clientWidth;
        const textWidth = text.offsetWidth;
        if (width === lastWidth && textWidth === lastTextWidth) return;
        lastWidth = width;
        lastTextWidth = textWidth;
        animation?.cancel();
        text.style.removeProperty("transform");
        const overflow = textWidth - width;
        if (!width || overflow <= 1) return;

        if (reduced) {
            text.style.transform = `scaleX(${width / textWidth})`;
            return;
        }
        const start =
            align === "left" ? 0 : align === "right" ? overflow : overflow / 2;
        const hold = Math.min(0.2, width / (2 * textWidth));
        const from = `translateX(${start}px)`;
        const to = `translateX(${start - overflow}px)`;
        animation = text.animate(
            [
                { transform: from },
                { transform: from, offset: hold },
                { transform: to, offset: 1 - hold },
                { transform: to },
            ],
            { duration: timing.duration, fill: "both" }
        );
        syncAnimation(animation, timing);
    };
    const observer = new ResizeObserver(measure);
    observer.observe(box);
    observer.observe(text);
    return () => {
        observer.disconnect();
        animation?.cancel();
        text.style.removeProperty("transform");
    };
}

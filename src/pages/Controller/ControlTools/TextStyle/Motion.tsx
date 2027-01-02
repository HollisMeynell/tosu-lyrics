import { createSignal, Show } from "solid-js";
import { ColorSelector, ToggleNSwitch, ToggleSwitch } from "@/components/ui";
import { motion } from "@/stores/settingsStore";
import type { LyricMotion, SettingsPatch } from "@/types/globalTypes";

const transitions = [
    { key: "上滚", value: "scroll", path: "M4 20h16M12 16V3m-6 6 6-6 6 6" },
    { key: "左滚", value: "slideLeft", path: "M21 12H3m7-7-7 7 7 7" },
    { key: "右滚", value: "slideRight", path: "M3 12h18m-7-7 7 7-7 7" },
    {
        key: "淡入淡出",
        value: "fade",
        path: "M3 7v10m4-13v16m5-16v16m5-14v12m4-9v6",
    },
    {
        key: "无",
        value: "none",
        path: "M5 5l14 14M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0",
    },
] as const;

const curves = [
    { key: "平滑", value: "smooth", path: "M2 20C15 20 9 4 22 4" },
    { key: "缓出", value: "easeOut", path: "M2 20C5 5 8 4 22 4" },
    { key: "匀速", value: "linear", path: "M2 20 22 4" },
    { key: "回弹", value: "spring", path: "M2 20C9-12 13 13 22 6" },
] as const;

const characters = [
    { key: "关闭", value: "none" },
    { key: "打字", value: "typewriter" },
    { key: "浮现", value: "rise" },
    { key: "弹跳", value: "pop" },
    { key: "滑入", value: "slide" },
    { key: "滚入", value: "roll" },
] as const;

const progressTargets = [
    { key: "主歌词", value: "main" },
    { key: "副歌词", value: "secondary" },
] as const;

interface MotionProps {
    update: (patch: SettingsPatch) => Promise<boolean>;
    disabled: boolean;
}

function TimingSlider(props: {
    label: string;
    value: number;
    min: number;
    max: number;
    step: number;
    disabled: boolean;
    commit: (value: number) => Promise<boolean>;
}) {
    const [draft, setDraft] = createSignal<number>();
    const shown = () => draft() ?? props.value;
    const formatted = () => (shown() ? `${shown()} ms` : "自动");
    return (
        <label class="flex items-center gap-3 text-sm">
            <span class="shrink-0">{props.label}</span>
            <input
                class="flex-1"
                type="range"
                min={props.min}
                max={props.max}
                step={props.step}
                disabled={props.disabled}
                value={shown()}
                aria-valuetext={formatted()}
                onInput={(e) => setDraft(e.currentTarget.valueAsNumber)}
                onPointerCancel={() => setDraft(undefined)}
                onChange={async (e) => {
                    const value = e.currentTarget.valueAsNumber;
                    if (props.value !== value) await props.commit(value);
                    setDraft(undefined);
                }}
            />
            <span class="w-16 shrink-0 text-right tabular-nums text-[var(--muted)]">
                {formatted()}
            </span>
        </label>
    );
}

export default function Motion(props: MotionProps) {
    const commit = (motion: Partial<LyricMotion>) => props.update({ motion });
    return (
        <section class="flex flex-col gap-4 min-w-0" aria-label="歌词切换">
            <p class="hidden motion-reduce:block text-sm text-gray-500">
                系统已开启减少动态效果, 本机仅预览进度着色.
            </p>
            <div class="grid gap-2">
                <h2 class="font-semibold">歌词切换</h2>
                <ToggleNSwitch
                    label="歌词切换"
                    options={transitions}
                    disabled={props.disabled}
                    selectedValue={motion().transition}
                    onUpdateSelectedValue={(transition) =>
                        void commit({ transition })
                    }
                />
            </div>
            <Show when={motion().transition !== "none"}>
                <div class="grid gap-2">
                    <h2 class="font-medium">动画曲线</h2>
                    <ToggleNSwitch
                        label="动画曲线"
                        options={curves}
                        disabled={props.disabled}
                        selectedValue={motion().easing}
                        onUpdateSelectedValue={(easing) =>
                            void commit({ easing })
                        }
                    />
                    <TimingSlider
                        label="切换时长"
                        value={motion().durationMs}
                        min={100}
                        max={1200}
                        step={50}
                        disabled={props.disabled}
                        commit={(durationMs) => commit({ durationMs })}
                    />
                </div>
            </Show>
            <div class="grid gap-2">
                <h2 class="font-medium">逐字效果</h2>
                <ToggleNSwitch
                    label="逐字效果"
                    options={characters}
                    disabled={props.disabled}
                    selectedValue={motion().character}
                    onUpdateSelectedValue={(character) =>
                        void commit({ character })
                    }
                />
                <Show
                    when={
                        motion().character === "slide" ||
                        motion().character === "roll"
                    }
                >
                    <h2 class="font-medium">滑入曲线</h2>
                    <ToggleNSwitch
                        label="滑入曲线"
                        options={curves}
                        disabled={props.disabled}
                        selectedValue={motion().slideEasing}
                        onUpdateSelectedValue={(slideEasing) =>
                            void commit({ slideEasing })
                        }
                    />
                </Show>
                <Show when={motion().character !== "none"}>
                    <TimingSlider
                        label="逐字间隔"
                        value={motion().staggerMs}
                        min={0}
                        max={200}
                        step={10}
                        disabled={props.disabled}
                        commit={(staggerMs) => commit({ staggerMs })}
                    />
                    <span class="text-xs text-gray-500">
                        有逐词时间时跟随原唱, 不使用固定间隔.
                    </span>
                </Show>
            </div>
            <div class="flex items-center gap-5 border-t border-[var(--edge)] pt-3">
                <h2 class="mr-auto font-medium">进度着色</h2>
                <Show when={motion().progress}>
                    <ColorSelector
                        value={motion().progressColor}
                        disabled={props.disabled}
                        onCommit={(progressColor) =>
                            void commit({ progressColor })
                        }
                    />
                </Show>
                <ToggleSwitch
                    label="进度着色"
                    modelValue={motion().progress}
                    disabled={props.disabled}
                    onUpdateModelValue={(progress) => void commit({ progress })}
                />
            </div>
            <Show when={motion().progress}>
                <div class="grid gap-2">
                    <h2 class="font-medium">着色位置</h2>
                    <ToggleNSwitch
                        label="着色位置"
                        options={progressTargets}
                        disabled={props.disabled}
                        selectedValue={motion().progressTarget}
                        onUpdateSelectedValue={(progressTarget) =>
                            void commit({ progressTarget })
                        }
                    />
                    <Show when={motion().progressTarget === "secondary"}>
                        <span class="text-xs text-gray-500">
                            副歌词隐藏或缺失时不着色.
                        </span>
                    </Show>
                </div>
            </Show>
        </section>
    );
}

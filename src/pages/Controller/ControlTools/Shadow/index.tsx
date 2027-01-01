import { ColorSelector } from "@/components/ui";
import { createSignal, For, Show } from "solid-js";
import { shadow } from "@/stores/settingsStore";
import type { SettingsPatch, Shadow } from "@/types/globalTypes";

const KIND_LABEL = { first: "主歌词", second: "副歌词" } as const;
type Kind = keyof typeof KIND_LABEL;

const OFFSET_MIN = -20;
const OFFSET_MAX = 20;
const BLUR_MAX = 30;

export default function ShadowPage(settings: {
    update: (patch: SettingsPatch) => Promise<boolean>;
    disabled: boolean;
}) {
    const value = (kind: Kind): Shadow => shadow()[kind];

    const commit = (kind: Kind, next: Partial<Shadow>) => {
        const merged = { ...value(kind), ...next };
        void settings.update({
            shadow:
                kind === "first"
                    ? { first: merged, second: value("second") }
                    : { first: value("first"), second: merged },
        });
    };

    const toggleEnable = (kind: Kind, enabled: boolean) =>
        commit(kind, { enable: enabled });

    const KindEditor = (props: { kind: Kind }) => {
        const v = () => value(props.kind);
        return (
            <div class="flex flex-col gap-3 p-3 rounded-xl border border-[var(--edge)]">
                <div class="flex flex-row items-center gap-3 flex-wrap text-sm">
                    <h3 class="font-medium">{KIND_LABEL[props.kind]}</h3>
                    <button
                        class={`px-3 py-1 min-h-11 select-none rounded border transition-colors ${
                            v().enable
                                ? "border-red-400 text-red-600 dark:text-red-400"
                                : "border-green-500 text-green-700 dark:text-green-400"
                        }`}
                        disabled={settings.disabled}
                        onClick={() => toggleEnable(props.kind, !v().enable)}
                    >
                        {v().enable ? "关闭阴影" : "开启阴影"}
                    </button>
                    <span class="text-xs text-gray-500">
                        {v().enable ? "当前：已启用" : "当前：已关闭"}
                    </span>
                    <Show when={v().enable}>
                        <label class="flex flex-row items-center gap-2 text-sm ml-auto">
                            颜色
                            <ColorSelector
                                value={v().color}
                                disabled={settings.disabled}
                                onCommit={(value) =>
                                    commit(props.kind, { color: value })
                                }
                            />
                        </label>
                    </Show>
                </div>

                <Show when={v().enable}>
                    <div class="flex flex-col gap-3">
                        <For
                            each={[
                                {
                                    key: "offsetX" as const,
                                    label: "X 偏移",
                                    min: OFFSET_MIN,
                                    max: OFFSET_MAX,
                                },
                                {
                                    key: "offsetY" as const,
                                    label: "Y 偏移",
                                    min: OFFSET_MIN,
                                    max: OFFSET_MAX,
                                },
                                {
                                    key: "blur" as const,
                                    label: "模糊",
                                    min: 0,
                                    max: BLUR_MAX,
                                },
                            ]}
                        >
                            {(slider) => (
                                <div class="flex flex-row items-center gap-3 text-sm">
                                    <span class="w-16 shrink-0">
                                        {slider.label}
                                    </span>
                                    <input
                                        type="range"
                                        class="flex-1 min-w-0 h-11"
                                        aria-label={`${KIND_LABEL[props.kind]} ${slider.label}`}
                                        min={slider.min}
                                        max={slider.max}
                                        step="1"
                                        value={v()[slider.key]}
                                        disabled={settings.disabled}
                                        onChange={(e) =>
                                            commit(props.kind, {
                                                [slider.key]: Number(
                                                    e.currentTarget.value
                                                ),
                                            })
                                        }
                                    />
                                    <span class="w-14 text-right tabular-nums">
                                        {v()[slider.key]} px
                                    </span>
                                </div>
                            )}
                        </For>
                    </div>
                </Show>
            </div>
        );
    };

    const [expanded, setExpanded] = createSignal(false);

    const summary = () => {
        const pair = shadow();
        const enabled = Number(pair.first.enable) + Number(pair.second.enable);
        if (enabled === 0) return "已关闭";
        return enabled === 2 ? "已开启" : "部分开启";
    };

    return (
        <div class="border-t border-[var(--edge)] pt-2">
            <button
                type="button"
                class="min-h-11 flex w-full items-center gap-3 rounded-md text-left cursor-pointer select-none transition-colors hover:text-[var(--accent)]"
                aria-expanded={expanded()}
                aria-controls="shadow-settings-panel"
                onClick={() => setExpanded((v) => !v)}
            >
                <span class="font-medium">阴影</span>
                <span
                    class={`text-sm ${
                        summary() === "已关闭"
                            ? "text-gray-500"
                            : "text-green-600 dark:text-green-400"
                    }`}
                >
                    {summary()}
                </span>
                <span class="ml-auto flex flex-row items-center gap-1 text-sm text-gray-500">
                    {expanded() ? "收起" : "展开"}
                    <svg
                        class="size-4 transition-transform duration-300 motion-reduce:transition-none"
                        classList={{ "rotate-90": expanded() }}
                        viewBox="0 0 16 16"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.5"
                        aria-hidden="true"
                    >
                        <path
                            d="m6 3 5 5-5 5"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        />
                    </svg>
                </span>
            </button>
            <div
                id="shadow-settings-panel"
                inert={!expanded()}
                class={`grid transition-[grid-template-rows] duration-300 ease-out motion-reduce:transition-none ${
                    expanded() ? "grid-rows-[1fr]" : "grid-rows-[0fr]"
                }`}
            >
                <div class="min-h-0 overflow-hidden">
                    <div class="flex flex-col gap-4 pb-1">
                        <KindEditor kind="first" />
                        <KindEditor kind="second" />
                    </div>
                </div>
            </div>
        </div>
    );
}

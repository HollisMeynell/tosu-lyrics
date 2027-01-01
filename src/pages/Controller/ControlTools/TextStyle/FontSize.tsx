// 功能: 面板-文字样式（字号）
import { fontSize } from "@/stores/settingsStore";
import type { SettingsPatch } from "@/types/globalTypes";

interface FontSizeProps {
    update: (patch: SettingsPatch) => Promise<boolean>;
    disabled?: boolean;
}

/** 与后端 `MIN_FONT_SIZE` / `MAX_FONT_SIZE` 保持一致 */
const MIN = 0.5;
const MAX = 12;

const inputClass =
    "w-full min-w-0 min-h-11 px-3 border border-[var(--edge)] rounded-xl bg-[var(--control)] " +
    "focus:border-[#eb4898] hover:border-[#94a3b8] transition-colors disabled:opacity-50 disabled:cursor-not-allowed";

export default function FontSize(props: FontSizeProps) {
    const commit = async (
        order: "first" | "second",
        input: HTMLInputElement
    ) => {
        const value = input.valueAsNumber;
        const current = fontSize();
        if (current[order] === value) return;
        if (Number.isFinite(value) && value >= MIN && value <= MAX) {
            await props.update({ fontSize: { ...current, [order]: value } });
        }
        input.value = String(fontSize()[order]);
    };

    return (
        <div class="grid gap-2">
            <h2 class="font-medium">字号</h2>
            <div class="grid grid-cols-2 gap-3">
                {(["first", "second"] as const).map((order) => (
                    <label class="flex items-center gap-2 text-sm">
                        <span class="shrink-0">
                            {order === "first" ? "主歌词:" : "副歌词:"}
                        </span>
                        <input
                            type="number"
                            inputmode="decimal"
                            class={inputClass}
                            min={MIN}
                            max={MAX}
                            step="0.5"
                            disabled={props.disabled}
                            value={fontSize()[order]}
                            onChange={(e) =>
                                void commit(order, e.currentTarget)
                            }
                        />
                    </label>
                ))}
            </div>
        </div>
    );
}

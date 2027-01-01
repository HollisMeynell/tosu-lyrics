import { For, Show } from "solid-js";

interface Option<T extends string> {
    key: string;
    value: T;
    path?: string;
}

interface ToggleNSwitchProps<T extends string> {
    options: readonly Option<T>[];
    selectedValue?: T;
    label?: string;
    disabled?: boolean;
    class?: string;
    onUpdateSelectedValue?: (value: T) => void;
}

export default function ToggleNSwitch<T extends string>(
    props: ToggleNSwitchProps<T>
) {
    return (
        <div
            role="group"
            aria-label={props.label}
            class={`grid grid-flow-col auto-cols-fr gap-0.5 rounded-xl bg-[var(--control)] p-1 select-none ${props.class ?? ""}`}
        >
            <For each={props.options}>
                {(option) => {
                    const selected = () =>
                        option.value ===
                        (props.selectedValue ?? props.options[0]?.value);
                    return (
                        <button
                            type="button"
                            class={`flex flex-col gap-1 items-center justify-center rounded-lg cursor-pointer whitespace-nowrap transition-colors disabled:cursor-not-allowed ${
                                option.path
                                    ? "min-h-14 py-1.5 text-xs sm:text-sm"
                                    : "min-h-11 px-2 text-sm"
                            } ${
                                selected()
                                    ? "font-semibold shadow-sm bg-[var(--panel)] text-[var(--accent)]"
                                    : "text-[var(--muted)] enabled:hover:text-[var(--ink)]"
                            }`}
                            disabled={props.disabled}
                            aria-pressed={selected()}
                            onClick={() => {
                                if (!selected())
                                    props.onUpdateSelectedValue?.(option.value);
                            }}
                        >
                            <Show when={option.path}>
                                <svg
                                    class="size-5"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="1.8"
                                    stroke-linecap="round"
                                    stroke-linejoin="round"
                                    aria-hidden="true"
                                >
                                    <path d={option.path} />
                                </svg>
                            </Show>
                            {option.key}
                        </button>
                    );
                }}
            </For>
        </div>
    );
}

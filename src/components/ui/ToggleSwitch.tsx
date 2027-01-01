import { Component } from "solid-js";

interface ToggleSwitchProps {
    modelValue?: boolean;
    disabled?: boolean;
    label: string;
    class?: string;
    onUpdateModelValue?: (value: boolean) => void;
}

const ToggleSwitch: Component<ToggleSwitchProps> = (props) => {
    const toggle = () => {
        if (!props.disabled) {
            const newValue = !props.modelValue;
            props.onUpdateModelValue?.(newValue);
        }
    };

    return (
        <button
            type="button"
            role="switch"
            aria-checked={!!props.modelValue}
            aria-label={props.label}
            disabled={props.disabled}
            class={[
                "flex items-center shrink-0 h-11 w-11 cursor-pointer rounded-full disabled:opacity-50 disabled:cursor-not-allowed",
                props.class,
            ].join(" ")}
            onClick={toggle}
        >
            <span
                class={`w-full h-6 rounded-full p-0.5 transition-colors ${props.modelValue ? "bg-[#ec4899]" : "bg-gray-300 dark:bg-gray-600"}`}
            >
                <span
                    class="block size-5 bg-white rounded-full shadow-sm motion-safe:transition-transform"
                    classList={{ "translate-x-5": props.modelValue }}
                />
            </span>
        </button>
    );
};

export default ToggleSwitch;

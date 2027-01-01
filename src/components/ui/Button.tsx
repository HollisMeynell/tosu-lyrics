import { JSX } from "solid-js";

export default function Button(props: {
    onClick: () => void;
    class?: string;
    children: string | JSX.Element;
    disabled?: boolean;
}) {
    return (
        <button
            type="button"
            class={[
                props.class,
                `bg-[var(--control)] hover:bg-[var(--tint)] hover:text-[var(--accent)]
                    border border-[var(--edge)] text-sm text-[var(--ink)]
                    min-w-18 min-h-11 p-2.5 rounded-xl cursor-pointer select-none font-medium
                    transition-colors duration-150 enabled:active:bg-[var(--tint)]
                    disabled:opacity-50 disabled:cursor-not-allowed
                    flex justify-center items-center
                    `,
            ].join(" ")}
            onClick={props.onClick}
            disabled={props.disabled}
        >
            {props.children}
        </button>
    );
}

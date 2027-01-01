import { darkMode, toggleDarkMode } from "@/stores/settingsStore";
import { Match, Switch } from "solid-js";

export default function DarkModeToggle() {
    return (
        <button
            type="button"
            aria-label={darkMode() ? "切换到浅色模式" : "切换到深色模式"}
            title={darkMode() ? "切换到浅色模式" : "切换到深色模式"}
            class="size-11 shrink-0 rounded-xl cursor-pointer select-none flex items-center justify-center hover:bg-gray-100 dark:hover:bg-white/10"
            onClick={toggleDarkMode}
        >
            <svg
                xmlns="http://www.w3.org/2000/svg"
                class="size-5"
                fill="none"
                viewBox="0 0 24 24"
                stroke="currentColor"
                stroke-width={2}
            >
                <Switch>
                    <Match when={darkMode()}>
                        <circle cx="12" cy="12" r="4" />
                        <path d="M12 2v2" />
                        <path d="M12 20v2" />
                        <path d="m4.93 4.93 1.41 1.41" />
                        <path d="m17.66 17.66 1.41 1.41" />
                        <path d="M2 12h2" />
                        <path d="M20 12h2" />
                        <path d="m6.34 17.66-1.41 1.41" />
                        <path d="m19.07 4.93-1.41 1.41" />
                    </Match>
                    <Match when={!darkMode()}>
                        <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
                    </Match>
                </Switch>
            </svg>
        </button>
    );
}

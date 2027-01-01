import { A, useLocation } from "@solidjs/router";
import { createEffect, For, JSX, on, onCleanup } from "solid-js";
import { SettingIcon } from "@/assets/Icons";
import { DarkModeToggle } from "@/components/ui";
import ControllerPreview from "./ControllerPreview";
import "./Controller.css";

const primary = [
    { route: "content", icon: "content", label: "歌词内容" },
    { route: "lyricSearch", icon: "search", label: "歌词搜索" },
    { route: "textstyle", icon: "palette", label: "文字样式" },
    { route: "fontSettings", icon: "font", label: "字体设置" },
];

const management = [
    { route: "blackList", icon: "blackList", label: "黑名单" },
    { route: "cacheManager", icon: "cache", label: "缓存管理" },
    { route: "client", icon: "client", label: "在线展示端" },
    { route: "qrcode", icon: "qr", label: "连接二维码" },
];

export default function Controller(props: { children: JSX.Element }) {
    const location = useLocation();
    const route = () => location.pathname.split("/")[3] || "content";
    const more = () => management.find((item) => item.route === route());
    let content!: HTMLElement;
    let menu!: HTMLDialogElement;
    const desktop = window.matchMedia("(min-width: 48rem)");
    const close = () => menu.close();
    desktop.addEventListener("change", close);
    onCleanup(() => desktop.removeEventListener("change", close));

    createEffect(
        on(route, () => {
            close();
            content.scrollTop = 0;
        })
    );

    const link = (item: (typeof primary)[number]) => (
        <A
            class="controller-link"
            href={`/lyrics/controller/${item.route}`}
            classList={{ "is-current": route() === item.route }}
            aria-current={route() === item.route ? "page" : undefined}
            title={item.label}
            onClick={close}
        >
            <SettingIcon type={item.icon} class="size-[1.35rem] shrink-0" />
            <span>{item.label}</span>
        </A>
    );

    return (
        <div class="controller-shell">
            <ControllerPreview
                allowSample={
                    route() === "textstyle" || route() === "fontSettings"
                }
            />
            <div class="controller-deck">
                <nav class="controller-nav" aria-label="控制台">
                    <For each={primary}>{link}</For>
                    <div class="hidden md:contents">
                        <For each={management}>{link}</For>
                        <div class="mt-auto pt-3 flex justify-center lg:justify-start">
                            <DarkModeToggle />
                        </div>
                    </div>
                    <button
                        type="button"
                        class="controller-link controller-more"
                        classList={{ "is-current": !!more() }}
                        aria-haspopup="dialog"
                        aria-label={
                            more() ? `更多, 当前为${more()!.label}` : "更多"
                        }
                        onClick={() => menu.showModal()}
                    >
                        <SettingIcon type="default" class="size-[1.35rem]" />
                        <span>{more()?.label ?? "更多"}</span>
                    </button>
                </nav>
                <main ref={content} class="controller-content">
                    {props.children}
                </main>
            </div>
            <dialog
                ref={menu}
                class="controller-menu"
                aria-label="更多"
                onClick={(e) => {
                    if (e.target === menu) close();
                }}
            >
                <div class="p-4 pt-2">
                    <div class="mb-2 flex items-center justify-between">
                        <DarkModeToggle />
                        <button
                            type="button"
                            class="grid size-11 place-items-center"
                            aria-label="关闭菜单"
                            onClick={close}
                        >
                            <svg
                                class="size-5"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2"
                                stroke-linecap="round"
                                aria-hidden="true"
                            >
                                <path d="m6 6 12 12M18 6 6 18" />
                            </svg>
                        </button>
                    </div>
                    <nav class="grid grid-cols-2 gap-2" aria-label="更多">
                        <For each={management}>{link}</For>
                    </nav>
                </div>
            </dialog>
        </div>
    );
}

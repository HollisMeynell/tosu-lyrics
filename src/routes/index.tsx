// routes/index.tsx
import { onMount, onCleanup } from "solid-js";
import {
    useNavigate,
    useLocation,
    Route,
    RouteSectionProps,
} from "@solidjs/router";
import { Component } from "solid-js";
import { lazy } from "solid-js";

const LyricsBox = lazy(() => import("@/pages/LyricsBox"));
const Controller = lazy(() => import("@/pages/Controller"));
const ClientList = lazy(() => import("@/pages/Controller/ControlTools/Client"));
const BlackListLyrics = lazy(
    () => import("@/pages/Controller/ControlTools/BlackList")
);
const Content = lazy(() => import("@/pages/Controller/ControlTools/Content"));
const LyricSearch = lazy(
    () => import("@/pages/Controller/ControlTools/LyricSearch")
);
const TextStyle = lazy(
    () => import("@/pages/Controller/ControlTools/TextStyle")
);
const FontSettings = lazy(
    () => import("@/pages/Controller/ControlTools/FontSettings")
);
const CacheManager = lazy(
    () => import("@/pages/Controller/ControlTools/CacheManager")
);
const QrCode = lazy(() => import("@/pages/Controller/ControlTools/QrCode"));

const RoutesRoot: Component<RouteSectionProps<unknown>> = (props) => {
    const navigate = useNavigate();
    const location = useLocation();

    function toggleController() {
        // 切换设置页
        const isController = location.pathname.startsWith("/lyrics/controller");
        if (isController) {
            navigate("/lyrics");
        } else {
            // 通过后端页面路由触发局域网登录, 而不是等管理请求失败.
            window.location.assign("/lyrics/controller");
        }
    }

    onMount(() => {
        const handleKeydown = (e: KeyboardEvent) => {
            if (e.ctrlKey && e.altKey && e.key === "t") {
                toggleController();
            }
        };

        const handleTouchstart = (e: TouchEvent) => {
            if (e.touches.length === 3) {
                toggleController();
                e.preventDefault();
            }
        };

        window.addEventListener("keydown", handleKeydown);
        window.addEventListener("touchstart", handleTouchstart);

        onCleanup(() => {
            window.removeEventListener("keydown", handleKeydown);
            window.removeEventListener("touchstart", handleTouchstart);
        });
    });

    return <>{props.children}</>;
};

const ControllerLayout: Component<RouteSectionProps<unknown>> = (props) => (
    <Controller>{props.children}</Controller>
);

/**
 * `/lyrics` 展示页。
 *
 * OBS 浏览器源是细指针（`pointer: fine`），保持原有顶对齐 + 透明背景；
 * 触屏设备（手机 / 平板，`pointer: coarse`）竖直居中、避开刘海安全区，
 * 并铺深色底 —— 默认歌词是浅色，透明背景在手机浏览器里会白底白字。
 */
const LyricsDisplay = () => (
    <div
        class="h-full flex flex-col justify-start
        [@media(pointer:coarse)]:justify-center
        [@media(pointer:coarse)]:bg-[#141414]
        [@media(pointer:coarse)]:pt-[env(safe-area-inset-top)]
        [@media(pointer:coarse)]:pb-[env(safe-area-inset-bottom)]"
    >
        <LyricsBox />
    </div>
);

export default function AppRoutes() {
    return (
        <Route path="/lyrics" component={(props) => <RoutesRoot {...props} />}>
            <Route path="/" component={LyricsDisplay} />
            <Route path="/lyric" component={LyricsDisplay} />
            <Route path="/controller" component={ControllerLayout}>
                <Route path="/" component={Content} />
                <Route path="/blackList" component={BlackListLyrics} />
                <Route path="/client" component={ClientList} />
                <Route path="/content" component={Content} />
                <Route path="/lyricSearch" component={LyricSearch} />
                <Route path="/textstyle" component={TextStyle} />
                <Route path="/fontSettings" component={FontSettings} />
                <Route path="/cacheManager" component={CacheManager} />
                <Route path="/qrcode" component={QrCode} />
            </Route>
        </Route>
    );
}

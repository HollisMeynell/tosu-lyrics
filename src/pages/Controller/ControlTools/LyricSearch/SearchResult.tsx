import { Component, For, Show, createSignal } from "solid-js";
import { Button } from "@/components/ui";
import { Candidate, LyricStatus } from "@/services/lyricsContentService";
import { createLyricsContentController } from "@/hooks/useLyricsContent";

const deltaView = (deltaMs: number) => {
    const seconds = Math.round(deltaMs / 1000);
    if (seconds === 0) return { text: "0s", cls: "text-gray-500" };
    if (seconds > 0)
        return {
            text: `+${seconds}s`,
            cls: "text-blue-600 dark:text-blue-400",
        };
    return { text: `${seconds}s`, cls: "text-red-600 dark:text-red-400" };
};

/**
 * 歌词状态标识：需加载（未检查）/ 无歌词（红字）/ 仅原文 / 有翻译。
 * 「仅原文」复用「有翻译」的绿色系但降低饱和度，与中性的「需加载」区分开。
 */
const lyricBadge = (status: LyricStatus | undefined) => {
    if (status === undefined)
        return {
            text: "需加载",
            cls: "bg-gray-100 dark:bg-gray-800 text-gray-500",
        };
    if (status === "no-lyric")
        return {
            text: "无歌词",
            cls: "bg-gray-100 dark:bg-gray-800 text-red-600 dark:text-red-400",
        };
    if (status === "with-translation")
        return {
            text: "有翻译",
            cls: "bg-green-100 dark:bg-green-900/40 text-green-700 dark:text-green-300",
        };
    return {
        text: "仅原文",
        cls: "bg-green-50 dark:bg-green-900/20 text-green-600/70 dark:text-green-300/60",
    };
};

/** 候选歌曲 → 音乐平台详情页；key 就是平台歌曲 id（QQ= songmid，网易云= 歌曲 id） */
const platformUrl = (candidate: Candidate) => {
    if (candidate.source === "QQ")
        return `https://y.qq.com/n/ryqq/songDetail/${candidate.key}`;
    if (candidate.source === "Netease")
        return `https://music.163.com/#/song?id=${candidate.key}`;
    return null;
};
const SearchResult: Component<{
    controller: ReturnType<typeof createLyricsContentController>;
}> = (props) => {
    const c = props.controller;
    const [keyword, setKeyword] = createSignal("");

    /**
     * 执行搜索。
     *
     * - 输入为空 → 按当前播放歌曲搜索（不传条件）。
     * - 有输入   → 按「歌曲标题/艺术家」解析，`/` 与 `|` 都支持。
     *
     * **为什么要处理单值**：后端 `lyric_content_service::search` 要求 title 与
     * artist **同时非空**，否则会退回"按当前歌曲搜索" —— 表现就是"点了搜索却没生效"。
     * 所以只填一个值时把它同时作为标题与艺术家发送，确保请求真的带上用户输入。
     * 后端与搜索评分逻辑未做任何修改。
     */
    const doSearch = async () => {
        const raw = keyword().trim();
        if (!raw) {
            await c.search();
            return;
        }
        const parts = raw
            .split(/[/|]/)
            .map((s) => s.trim())
            .filter((s) => s.length > 0);
        const title = parts[0] ?? raw;
        const artist = parts[1] ?? title;
        await c.search(title, artist);
    };

    const statusOf = (candidate: Candidate) =>
        c.lyricStatuses()[c.candidateId(candidate)];

    const currentLength = () => c.current()?.song.length ?? 0;

    return (
        <div class="flex flex-col gap-3">
            <div class="grid grid-cols-2 items-center gap-2 md:flex md:flex-col md:items-start md:gap-3">
                <h3 class="text-xl font-normal">搜索结果</h3>
                <input
                    type="text"
                    class="col-span-2 min-w-0 md:min-w-64 px-3 py-1 min-h-11 text-base border border-gray-300 dark:border-gray-600 rounded-md dark:bg-gray-700 dark:text-white"
                    enterkeyhint="search"
                    placeholder="歌曲标题/艺术家"
                    value={keyword()}
                    onInput={(e) => setKeyword(e.currentTarget.value)}
                    onKeyDown={(e) => {
                        if (e.isComposing || e.key !== "Enter") return;
                        if (c.searching()) return;
                        void doSearch();
                    }}
                />
                <Button
                    class="px-4 py-1"
                    onClick={doSearch}
                    disabled={c.searching()}
                >
                    {c.searching()
                        ? "搜索中..."
                        : keyword().trim()
                          ? "搜索"
                          : "搜索原曲"}
                </Button>
                <Button
                    class="px-4 py-1"
                    disabled={c.listLoading() || c.candidates().length === 0}
                    onClick={() => void c.loadAllCandidateLyrics()}
                >
                    {c.listLoading() ? "加载中..." : "加载列表歌词"}
                </Button>
                <span class="col-start-2 row-start-1 justify-self-end text-sm text-gray-500">
                    共 {c.candidates().length} 项
                </span>
            </div>

            <div class="flex flex-col gap-3 md:max-h-[420px] md:overflow-y-auto">
                <For each={c.candidates()}>
                    {(candidate) => (
                        <div class="flex flex-col gap-2 p-3 rounded-lg border border-gray-200 dark:border-gray-700">
                            <div class="flex flex-row items-center gap-2 md:gap-3 flex-wrap wrap-anywhere">
                                <span
                                    class={`px-2 py-0.5 text-xs rounded shrink-0 ${lyricBadge(statusOf(candidate)).cls}`}
                                >
                                    {lyricBadge(statusOf(candidate)).text}
                                </span>
                                <span class="px-2 py-0.5 text-xs rounded bg-gray-100 dark:bg-gray-800">
                                    {candidate.source}
                                </span>
                                <Show
                                    when={platformUrl(candidate)}
                                    fallback={
                                        <span class="max-md:order-first max-md:basis-full text-base">
                                            {candidate.title} —{" "}
                                            {candidate.artist}
                                        </span>
                                    }
                                >
                                    {(url) => (
                                        <a
                                            class="max-md:order-first max-md:basis-full max-md:py-2.5 text-base text-inherit hover:text-[#ec4899] hover:underline"
                                            href={url()}
                                            target="_blank"
                                            rel="noopener noreferrer"
                                            title="在音乐平台打开"
                                        >
                                            {candidate.title} —{" "}
                                            {candidate.artist}
                                        </a>
                                    )}
                                </Show>
                                <span class="text-xs text-gray-500">
                                    {Math.round(candidate.length / 1000)}s
                                </span>
                                <span
                                    class={`text-xs font-medium ${deltaView(candidate.durationDelta).cls}`}
                                    title={
                                        currentLength() > 0
                                            ? `当前 ${Math.round(currentLength() / 1000)}s，候选 ${Math.round(candidate.length / 1000)}s`
                                            : "当前没有在播歌曲"
                                    }
                                >
                                    {deltaView(candidate.durationDelta).text}
                                </span>
                                <Show when={candidate.active}>
                                    <span class="px-2 py-0.5 text-xs rounded bg-green-100 dark:bg-green-900/40 text-green-700 dark:text-green-300">
                                        当前绑定
                                    </span>
                                </Show>
                                <Show
                                    when={
                                        c.previewTarget() ===
                                        c.candidateId(candidate)
                                    }
                                >
                                    <span class="px-2 py-0.5 text-xs rounded bg-amber-100 text-amber-800 dark:bg-amber-900/40 dark:text-amber-200">
                                        预览中
                                    </span>
                                </Show>
                                <div class="flex flex-row gap-2 ml-auto">
                                    <Button
                                        class="px-3 py-1"
                                        onClick={() => c.apply(candidate)}
                                        disabled={c.saving()}
                                    >
                                        应用
                                    </Button>
                                </div>
                            </div>
                        </div>
                    )}
                </For>
            </div>
        </div>
    );
};

export default SearchResult;

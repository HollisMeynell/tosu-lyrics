import { Show } from "solid-js";
import CurrentLyrics from "./CurrentLyrics";
import LrcUpload from "./LrcUpload";
import { createLyricsContentController } from "@/hooks/useLyricsContent";

export default function Content() {
    const controller = createLyricsContentController();

    return (
        <div class="flex flex-col gap-4 min-w-0 md:h-full">
            <div class="header space-x-4">
                <h2 class="text-xl font-medium inline">歌词内容控制</h2>
                <Show when={controller.current()}>
                    {(cur) => (
                        <p class="text-sm inline text-gray-500">
                            当前歌曲: {cur().song.title} — {cur().song.artist}
                        </p>
                    )}
                </Show>
                <Show when={controller.noSong()}>
                    <p class="text-sm inline text-gray-500">
                        当前没有播放中的歌曲
                    </p>
                </Show>
            </div>

            <hr class="w-30 border-gray-400 dark:border-gray-600" />

            <Show when={controller.error()}>
                <div class="px-4 py-2 rounded-md bg-red-100 dark:bg-red-900/40 text-red-700 dark:text-red-300 text-sm w-fit">
                    操作失败：{controller.error()}
                </div>
            </Show>
            <Show when={controller.notice()}>
                <div class="px-4 py-2 rounded-md bg-blue-100 dark:bg-blue-900/40 text-blue-800 dark:text-blue-200 text-sm w-fit">
                    {controller.notice()}
                </div>
            </Show>

            <CurrentLyrics controller={controller} />

            <LrcUpload controller={controller} />
        </div>
    );
}

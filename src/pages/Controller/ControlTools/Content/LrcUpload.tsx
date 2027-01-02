import { Show } from "solid-js";
import { Button, DropZone } from "@/components/ui";
import type { createLyricsContentController } from "@/hooks/useLyricsContent";

export default function LrcUpload(props: {
    controller: ReturnType<typeof createLyricsContentController>;
}) {
    const c = props.controller;
    const songName = () => {
        const song = c.current()?.song;
        return song && (song.title || `SID ${song.sid}`);
    };

    const upload = (file: File) => {
        if (!c.canEdit()) return;
        if (
            c.current()?.hasUpload &&
            !window.confirm(
                `确定用 ${file.name} 替换 ${songName()} 已保存的歌词?`
            )
        )
            return;
        void c.upload(file);
    };

    const remove = () => {
        if (
            window.confirm(
                `永久删除 ${songName()} 上传的歌词? 同一谱面集的全部难度都将失去这份文件, 删除后无法恢复.`
            )
        ) {
            void c.deleteUpload();
        }
    };

    return (
        <section class="flex flex-col gap-3 p-3 md:p-4 rounded-lg border border-gray-200 dark:border-gray-700">
            <div class="flex flex-wrap items-center gap-2 md:gap-3">
                <h3 class="text-lg md:text-xl font-normal">歌词文件 (.lrc)</h3>
                <Show when={c.current()}>
                    {(value) => (
                        <span class="text-sm text-gray-500 wrap-anywhere">
                            {songName()} -{" "}
                            {value().uploadActive
                                ? "已启用"
                                : value().hasUpload
                                  ? "已保存, 未启用"
                                  : "未上传"}
                        </span>
                    )}
                </Show>
            </div>
            <Show when={c.current()?.hasUpload}>
                <div class="flex flex-wrap gap-3">
                    <Show
                        when={
                            !c.current()?.uploadActive ||
                            c.current()?.lyricState === "cleared"
                        }
                    >
                        <Button
                            class="px-3 py-1"
                            onClick={() => c.enableUpload()}
                            disabled={!c.canEdit()}
                        >
                            {c.current()?.uploadActive
                                ? "重新显示已存歌词"
                                : "启用已存歌词"}
                        </Button>
                    </Show>
                    <Button
                        class="px-3 py-1 text-red-600 dark:text-red-400"
                        onClick={remove}
                        disabled={!c.canEdit()}
                    >
                        永久删除上传歌词
                    </Button>
                </div>
            </Show>
            <Show keyed when={c.current() && String(c.current()?.generation)}>
                {(generation) => (
                    <>
                        <DropZone
                            hint={
                                c.current()?.hasUpload
                                    ? "拖入 .lrc 替换已存歌词"
                                    : "把 .lrc 文件拖到这里"
                            }
                            accept=".lrc,.txt,text/plain"
                            disabled={!c.canEdit()}
                            onFile={(file) => {
                                if (
                                    generation ===
                                    String(c.current()?.generation)
                                )
                                    upload(file);
                            }}
                        />
                        <p class="text-xs text-gray-500">
                            上传后按谱面集永久保存并启用. 换源,
                            恢复自动匹配或清理缓存都不会删除文件.
                        </p>
                    </>
                )}
            </Show>
        </section>
    );
}

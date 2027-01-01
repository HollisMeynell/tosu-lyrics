import { Show, onMount } from "solid-js";
import { Button, ToggleSwitch, ToggleNSwitch } from "@/components/ui";
import { createSettingsController } from "@/hooks/useSettings";
import { alignmentOptions, SettingsPatch } from "@/types/globalTypes";
import {
    alignment,
    DEFAULT_FONT_SHAPE,
    DEFAULT_FONT_SIZE,
    DEFAULT_MOTION,
    DEFAULT_SHADOW,
    DEFAULT_TEXT_COLOR,
    lyricLines,
    showSecond,
    useTranslationAsMain,
} from "@/stores/settingsStore";
import { setFontMode, clearSplitBackup } from "@/stores/fontModeStore";
import { DEFAULT_LYRIC_LINES } from "@/utils/lyricLines";
import TextColor from "./TextColor";
import FontSize from "./FontSize";
import FontShape from "./FontShape";
import LyricLines from "./LyricLines";
import LyricLinesPreview from "./LyricLinesPreview";
import Motion from "./Motion";
import Shadow from "../Shadow";

const DEFAULT_TEXT_STYLE: SettingsPatch = {
    textColor: DEFAULT_TEXT_COLOR,
    fontSize: DEFAULT_FONT_SIZE,
    font: { first: "", second: "" },
    fontShape: { first: DEFAULT_FONT_SHAPE, second: DEFAULT_FONT_SHAPE },
    alignment: "center",
    translationMain: true,
    secondShow: true,
    lyricLines: DEFAULT_LYRIC_LINES,
    shadow: { first: DEFAULT_SHADOW, second: DEFAULT_SHADOW },
    motion: DEFAULT_MOTION,
};

export default function TextStyle() {
    const settings = createSettingsController();
    onMount(() => void settings.load());

    const reset = async () => {
        if (await settings.update(DEFAULT_TEXT_STYLE)) {
            setFontMode("split");
            clearSplitBackup();
        }
    };

    return (
        <div class="flex flex-col gap-5">
            <div class="flex items-center gap-4">
                <h1 class="text-xl font-semibold">文字样式</h1>
                <Show when={settings.saving()}>
                    <p class="text-sm text-gray-500" role="status">
                        正在保存…
                    </p>
                </Show>
            </div>
            <Show when={settings.error()}>
                <p class="text-sm text-red-500" role="alert">
                    设置未保存（已保留原值）：{settings.error()}
                </p>
            </Show>
            <Show
                when={!settings.loading()}
                fallback={<p class="text-gray-500">正在读取设置…</p>}
            >
                <div class="grid gap-5 lg:grid-cols-2 lg:gap-7 items-start">
                    <div class="min-w-0 grid gap-6 lg:p-5 lg:rounded-2xl lg:border lg:border-[var(--edge)]">
                        <Motion
                            update={settings.update}
                            disabled={settings.saving()}
                        />
                        <Show when={lyricLines() > 3}>
                            <LyricLinesPreview />
                        </Show>
                    </div>
                    <div class="min-w-0 flex flex-col gap-4 border-[var(--edge)] max-lg:border-t max-lg:pt-5 lg:border lg:rounded-2xl lg:p-5">
                        <TextColor
                            update={settings.update}
                            disabled={settings.saving()}
                        />
                        <FontSize
                            update={settings.update}
                            disabled={settings.saving()}
                        />
                        <LyricLines
                            update={settings.update}
                            disabled={settings.saving()}
                        />
                        <div class="grid gap-2">
                            <h2 class="font-medium">对齐方式</h2>
                            <ToggleNSwitch
                                label="对齐方式"
                                options={alignmentOptions}
                                disabled={settings.saving()}
                                selectedValue={alignment()}
                                onUpdateSelectedValue={(alignment) =>
                                    void settings.update({ alignment })
                                }
                            />
                        </div>
                        <div class="flex items-center justify-between gap-3">
                            <h2 class="font-medium">以翻译歌词为主</h2>
                            <ToggleSwitch
                                label="以翻译歌词为主"
                                disabled={settings.saving()}
                                modelValue={useTranslationAsMain()}
                                onUpdateModelValue={(translationMain) =>
                                    void settings.update({ translationMain })
                                }
                            />
                        </div>
                        <div class="flex items-center justify-between gap-3">
                            <h2 class="font-medium">显示副歌词</h2>
                            <ToggleSwitch
                                label="显示副歌词"
                                disabled={settings.saving()}
                                modelValue={showSecond()}
                                onUpdateModelValue={(secondShow) =>
                                    void settings.update({ secondShow })
                                }
                            />
                        </div>
                        <FontShape
                            update={settings.update}
                            disabled={settings.saving()}
                        />
                        <Shadow
                            update={settings.update}
                            disabled={settings.saving()}
                        />
                    </div>
                </div>
                <div class="flex flex-row items-center gap-3 flex-wrap border-t border-[var(--edge)] pt-5">
                    <Button
                        class="px-4 py-1"
                        onClick={reset}
                        disabled={settings.saving()}
                    >
                        恢复默认样式
                    </Button>
                    <span class="text-xs text-gray-500">
                        一键把颜色、字号、字体、行数、对齐、阴影等全部恢复为初始设置
                    </span>
                </div>
            </Show>
        </div>
    );
}

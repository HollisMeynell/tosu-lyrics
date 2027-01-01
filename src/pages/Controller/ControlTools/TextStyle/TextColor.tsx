// 功能: 面板-文字样式（颜色、字体、显示效果）
import { ColorSelector } from "@/components/ui";
import { textColor } from "@/stores/settingsStore";
import type { SettingsPatch } from "@/types/globalTypes";

interface TextColorProps {
    update: (patch: SettingsPatch) => Promise<boolean>;
    disabled?: boolean;
}

export default function TextColor(props: TextColorProps) {
    const commit = (order: "first" | "second", value: string) => {
        void props.update({
            textColor: { ...textColor(), [order]: value },
        });
    };

    return (
        <div class="flex items-center justify-between gap-3 min-h-11 flex-wrap">
            <h2 class="font-medium">文字颜色</h2>
            <div class="flex items-center gap-5 pr-2 text-sm">
                <div class="flex items-center gap-3">
                    <p>主歌词:</p>
                    <ColorSelector
                        class="min-w-6"
                        value={textColor().first}
                        disabled={props.disabled}
                        onCommit={(value) => commit("first", value)}
                    />
                </div>
                <div class="flex items-center gap-3">
                    <p>副歌词:</p>
                    <ColorSelector
                        class="min-w-6"
                        value={textColor().second}
                        disabled={props.disabled}
                        onCommit={(value) => commit("second", value)}
                    />
                </div>
            </div>
        </div>
    );
}

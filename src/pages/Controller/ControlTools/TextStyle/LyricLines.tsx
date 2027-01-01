// 功能: 面板-文字样式（歌词行数）
import { Select } from "@/components/ui";
import { lyricLines } from "@/stores/settingsStore";
import type { SettingsPatch } from "@/types/globalTypes";
import {
    DEFAULT_LYRIC_LINES,
    LYRIC_LINE_OPTIONS,
    normalizeLyricLines,
} from "@/utils/lyricLines";

interface LyricLinesProps {
    update: (patch: SettingsPatch) => Promise<boolean>;
    disabled?: boolean;
}

/**
 * 只给出合法奇数，界面上不可能选出偶数。
 * 后端 / 广播回来的值仍会再走一次 `normalizeLyricLines`（见 settingsStore）。
 */
const options = LYRIC_LINE_OPTIONS.map((value) => ({
    code: String(value),
    name: value === DEFAULT_LYRIC_LINES ? `${value} 行（默认）` : `${value} 行`,
}));

export default function LyricLines(props: LyricLinesProps) {
    const commit = (raw: string) => {
        const value = normalizeLyricLines(raw);
        if (value === lyricLines()) return;
        void props.update({ lyricLines: value });
    };

    return (
        <div class="flex items-center justify-between gap-3">
            <h2 class="font-medium">歌词行数</h2>
            <Select
                label="歌词行数"
                class="min-w-[10rem]"
                clearable={false}
                options={options}
                value={String(lyricLines())}
                disabled={props.disabled}
                onChange={commit}
            />
        </div>
    );
}

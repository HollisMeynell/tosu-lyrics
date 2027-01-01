<!-- markdownlint-disable MD028 -->

# HTTP API

全部挂在 `/api` 下，成功返回结构化 JSON，失败统一为
`{"error":{"code":"...","message":"..."}}` 并配合语义化状态码。

| 方法           | 路径                               | 说明                                                                                                      |
| -------------- | ---------------------------------- | --------------------------------------------------------------------------------------------------------- |
| GET            | `/api/status`                      | 当前歌曲, 歌词状态, 生效偏移和倍速, 是否被屏蔽                                                             |
| GET            | `/api/lyrics/current`              | 当前歌词 + 身份 + 偏移 + 倍速 + 来源绑定 + `lyricState`                                                   |
| GET            | `/api/lyrics/search-results`       | 已有候选（每项带自己的 `source` / `key`）                                                                 |
| POST           | `/api/lyrics/search`               | 主动搜索（空 body = 按当前歌曲）                                                                          |
| GET            | `/api/lyrics/preview?source=&key=` | 预览候选，**不改变播放**                                                                                  |
| POST           | `/api/lyrics/translation-check`    | 批量检查候选歌词状态（`hasLyric` / `hasTranslation`，一次最多 60 项）                                     |
| PUT / DELETE   | `/api/lyrics/source`               | 应用来源绑定 / 恢复自动匹配                                                                               |
| PUT            | `/api/lyrics/offset`               | 设置当前谱面的歌词偏移 (整数毫秒)                                                                          |
| PUT            | `/api/lyrics/speed`                | 设置当前谱面的歌词倍速 (0.25~4, 默认 1)                                                                    |
| POST           | `/api/lyrics/upload`               | 上传 LRC（multipart），绑定到发起时歌曲的 `sid`                                                           |
| POST           | `/api/display/clear`               | 清空所有展示端（持续清屏，直到换歌 / 换源 / 上传）                                                        |
| GET / PATCH    | `/api/settings`                    | 展示设置 (颜色 / 字号 / 字体 / 字形 / 对齐 / 翻译优先 / 副歌词 / 行数 / 阴影 / 动画) |
| GET / POST     | `/api/blocks`                      | 黑名单列表 / 新增（幂等）                                                                                 |
| PATCH / DELETE | `/api/blocks/{id}`                 | 修改备注与名称 / 删除单条                                                                                 |
| DELETE         | `/api/blocks`                      | 清空（幂等）                                                                                              |
| GET            | `/api/cache?page=&size=&q=`        | 缓存分页 + 标题过滤                                                                                       |
| GET            | `/api/cache/count`                 | 缓存总数                                                                                                  |
| DELETE         | `/api/cache/{bid}`                 | 删除单条缓存                                                                                              |
| DELETE         | `/api/cache/current`               | 删除**当前播放歌曲**的歌词缓存（bid 精确 + sid 歌曲级，只动该歌曲，不影响其他缓存；无歌曲时 `removed=0`） |
| DELETE         | `/api/cache?title=`                | 按标题删除缓存                                                                                            |
| DELETE         | `/api/cache`                       | 清空缓存                                                                                                  |
| POST           | `/api/cache/cleanup`               | 清理过期条目                                                                                              |
| PATCH          | `/api/cache/ttl`                   | 设置缓存过期时间（`ttlHours` 小时，0 = 永不过期；立即生效，持久化后重启保留）                             |
| GET            | `/api/clients`                     | 在线展示端列表                                                                                            |
| POST           | `/api/clients/{id}/blink`          | 定向闪烁（`id` 可为会话 key 或自报身份）                                                                  |
| POST           | `/api/clients/blink`               | 全部展示端闪烁                                                                                            |
| GET            | `/api/font/list`                   | 字体库列表                                                                                                |
| POST           | `/api/font/upload`                 | 上传字体（multipart）                                                                                     |
| GET            | `/api/font/{name}`                 | 按名称下载字体                                                                                            |
| GET            | `/api/server/addresses`            | 本机可访问地址列表（`host` / `port` / `addresses`，首位 `preferred` 为推荐局域网地址）                    |

## 歌词搜索

`POST /api/lyrics/search` 可只传 `{"title":"Rain"}`, 也可附带 `artist`. 不传标题或标题为空时使用当前歌曲的原文与罗马字信息. `GET /api/lyrics/search-results` 返回已保存的候选, 沿用搜索时的条件和排序.

两个接口都按[歌词匹配](backend.md#歌词匹配)中的元数据规则排序, 不可自动采用的候选放在后面, 仍可手动预览和绑定. `titleScore` 只表示标题匹配分, 不是综合分. `durationDelta` 为候选时长减去当前音频时长, 单位 ms, 当前时长未知时返回 0.

## 单曲歌词校准

`PUT /api/lyrics/speed` 接收 `{"bid":123,"speed":1.1}`, `PUT /api/lyrics/offset` 接收 `{"bid":123,"offset":200}`. 两者只修改各自的字段, 成功时返回 `{"ok":true,"offset":200,"speed":1.1}`. `bid` 可省略, 控制台会传入以防切歌误写. 参数无效返回 400, 无歌曲或谱面已切换返回 409, 写入失败不改变播放状态.

`/api/status` 和 `/api/lyrics/current` 均返回顶层 `offset` 和 `speed`. 歌词行的 `time` 保留原始毫秒数, 在音频中的起点为 `round(time / speed) - offset`. 正偏移使歌词提前. HTTP 和 WS 的 `nextTime`, WS 的 `elapsedTime` 和 `durationMs` 已换算为音频时间, 客户端不再缩放.

## 歌词动画设置

`PATCH /api/settings` 支持局部更新 `motion` 内的字段, 如 `{"motion":{"transition":"fade","progress":true}}`. 未提供的字段保留原值. 响应为完整设置, 持久化成功后广播 `setMotion`, 值为完整 `motion` 对象. 新连接也会收到此快照.

| 字段 | 可选值 | 默认值 |
| --- | --- | --- |
| `transition` | `scroll` 上滚, `slideLeft` 左滚, `slideRight` 右滚, `fade` 淡入淡出, `none` 无 | `scroll` |
| `easing` | `smooth` 平滑, `easeOut` 缓出, `linear` 匀速, `spring` 回弹 | `smooth` |
| `durationMs` | 切换时长, 100~1200 ms | `300` |
| `character` | `none` 关闭, `typewriter` 打字, `rise` 浮现, `pop` 弹跳 | `none` |
| `staggerMs` | 逐字间隔, 0~200 ms, 0 按行时长自动分配 | `0` |
| `progress` | 是否给当前主歌词显示进度色 | `false` |
| `progressColor` | `#rgb`, `#rgba`, `#rrggbb` 或 `#rrggbbaa` | `#ff8cc6` |

---

# WebSocket

| 路径            | 方向        | 说明                                                                                                                                               |
| --------------- | ----------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/ws`           | 后端 → 前端 | 歌词推送, `setColor` / `setFont` / `setFontSize` / `setFontShape` / `setAlignment` / `setTranslationMain` / `setSecondShow` / `setLyricLines` / `setShadow` / `setMotion` / `setClear` / `setBlink` / `setLyricLoading` |
| `/ws?id=<名字>` | —           | 展示端**自报稳定身份**，便于定向操作与识别（可选）                                                                                                 |

`type: "lyric"` 的 `current` 为从 0 开始的行号. `nextTime` 为距离下一行的剩余毫秒数, 末行为 -1. `elapsedTime` 为本行已播放毫秒数, 首行前为 -1, 此时 `nextTime` 为距离首行的时间. `durationMs` 是本行总时长, 在首行前或末行音频长度未知时省略. `paused` 来自 tosu 播放位置停滞的推断. 行号不变时也可能收到校时帧, 未附 `lyric` 数组时继续使用原列表.

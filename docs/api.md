<!-- markdownlint-disable MD028 -->

# HTTP API

全部挂在 `/api` 下，成功返回结构化 JSON，失败统一为
`{"error":{"code":"...","message":"..."}}` 并配合语义化状态码。

管理 API 和 `/lyrics/controller` 页面只对 TCP 对端与 Host 都为本机回环的请求免登录. 其他设备使用 HTTP Basic, 账号 `admin`, 密码见[局域网访问](../README.md#局域网访问). 未登录返回 401 `unauthorized`, 不合法的 Host 或跨源管理请求返回 403 `forbidden`. 展示页, `/ws`, 字体列表和字体下载公开. 旧接口 `GET /api/audio/len?path=` 只允许本机回环访问.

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
| POST / PUT / DELETE | `/api/lyrics/upload`          | 保存并启用 LRC / 重新启用 / 永久删除, 按 `sid` 共享 |
| POST           | `/api/display/clear`               | 持续清屏, 可同时删除当前歌曲缓存 |
| GET / PATCH    | `/api/settings`                    | 展示设置 (颜色 / 字号 / 字体 / 字形 / 对齐 / 翻译优先 / 副歌词 / 行数 / 阴影 / 动画) |
| GET / POST     | `/api/blocks`                      | 黑名单列表 / 新增（幂等）                                                                                 |
| PATCH / DELETE | `/api/blocks/{id}`                 | 修改备注与名称 / 删除单条                                                                                 |
| DELETE         | `/api/blocks`                      | 清空（幂等）                                                                                              |
| GET            | `/api/cache?page=&size=&q=`        | 缓存分页 + 标题过滤                                                                                       |
| GET            | `/api/cache/count`                 | 缓存总数                                                                                                  |
| DELETE         | `/api/cache/{bid}`                 | 删除单条缓存                                                                                              |
| DELETE         | `/api/cache/current`               | 删除**当前播放歌曲**的歌词缓存（bid 精确 + sid 歌曲级，只动该歌曲，不影响其他缓存；无歌曲时 `removed=0`） |
| DELETE         | `/api/cache?title=`                | 精确匹配原始标题. 缺失, 重复或纯空白的 title 返回 400, 不执行删除 |
| DELETE         | `/api/cache/all`                   | 显式清空所有缓存, 不删除上传或其他用户数据 |
| POST           | `/api/cache/cleanup`               | 清理过期条目                                                                                              |
| PATCH          | `/api/cache/ttl`                   | 设置缓存过期时间（`ttlHours` 小时，0 = 永不过期；立即生效，持久化后重启保留）                             |
| GET            | `/api/clients`                     | 在线展示端列表                                                                                            |
| POST           | `/api/clients/{id}/blink`          | 定向闪烁（`id` 可为会话 key 或自报身份）                                                                  |
| POST           | `/api/clients/blink`               | 全部展示端闪烁                                                                                            |
| GET            | `/api/font/list`                   | 字体库列表                                                                                                |
| POST           | `/api/font/upload`                 | 上传字体, multipart 字段 `file`, 请求上限 32 MiB |
| GET            | `/api/font/{name}`                 | 按名称下载, 仅 `?v=` 匹配文件当前版本时返回长期 immutable 缓存 |
| GET            | `/api/server/addresses`            | 本机可访问地址列表（`host` / `port` / `addresses`，首位 `preferred` 为推荐局域网地址）                    |

## 歌曲状态和写操作

`GET /api/status` 和 `GET /api/lyrics/current` 都返回 `generation` 和 `lyricState`. 状态为 `loading` 加载中, `ok` 有歌词, `none` 未匹配, `failed` 加载失败, `blocked` 被屏蔽或 `cleared` 主动清屏. 无歌曲时前者返回 `song: null` 和 `idle`, 后者返回 404 `no_song`. `lyric.cleared` 仅在 `cleared` 时为真. `current` 接口还返回 `hasUpload`, `uploadActive` 和可选的 `source` 绑定, 上传启用时绑定为备用.

写操作使用当前快照中的 `song.bid`, `song.sid` 和顶层 `generation`. 切歌, 换源, 清屏或屏蔽状态变化后重新读取快照, 不要替旧请求自动重试.

- `PUT /api/lyrics/source` 的 JSON 为 `{"source":"QQ","key":"...","bid":123,"sid":45,"generation":7}`. `DELETE /api/lyrics/source?bid=123&sid=45&generation=7` 删除绑定, 停用上传, 恢复自动匹配.
- `/api/lyrics/upload?bid=123&sid=45&generation=7` 三种方法都要求这三个查询参数. POST 接收 multipart 文件或 UTF-8 正文, 支持 BOM, 文件最大 1 MiB, 旧路径 `POST /api/lyric/upload` 同样校验. PUT 不需要重新发送文件. DELETE 只删除该谱面集的上传, 返回 `{ok,removed}`. 删除启用的文件后恢复备用绑定或自动匹配.
- `POST /api/display/clear` 的 JSON 为 `{"bid":123,"sid":45,"generation":7,"clearCache":true}`. 在同一次歌曲校验后删除当前 bid 或同 sid 的缓存并清屏, 返回 `{ok,removed}`, `removed` 为删除条数. 兼容空请求体, 此时只清屏, 不删缓存.
- 缺少必要参数返回 400 `invalid_param`, 请求已过时返回 409 `song_changed`, 重新启用不存在的文件返回 404 `not_found`. 超大文件返回 413, 无歌词和正文无法解析分别为 422 `no_lyric` 和 `lyric_parse`, 平台不可用返回 502 `source_failed`, 存储失败返回 500 `write_failed`.

## 歌词搜索

`POST /api/lyrics/search` 可只传 `{"title":"Rain"}`, 也可附带 `artist`. 不传标题或标题为空时使用当前歌曲的原文与罗马字信息, 无歌曲则返回 409 `no_song`. `GET /api/lyrics/search-results` 优先返回最近一次手动搜索, 没有时返回自动候选. 加 `?auto=true` 只读自动候选, 不发起联网搜索. 两者均返回 `{generation,total,items}`. `translation-check` 每项的 `unavailable: true` 表示请求或解析失败, 不等于确定没有歌词.

自动候选按平台返回顺序更新, 同一 `generation` 可能多次收到 `setCandidatesReady`, 每次读取的是已返回平台的合并结果. 手动搜索一次返回全部候选.

两个接口都按[歌词匹配](backend.md#歌词匹配)中的元数据规则排序, 不可自动采用的候选放在后面, 仍可手动预览和绑定. `titleScore` 只表示标题匹配分, 不是综合分. `durationDelta` 为候选时长减去当前音频时长, 单位 ms. 任一 `length` 为 0 表示曲长未知, 此时 `durationDelta` 为 0, 不代表时长匹配.

`source` 为 `QQ`, `Netease`, `AMLL`, `LRCLIB` 或 `Soda` (汽水音乐). `key` 一律按字符串原样传回, AMLL 使用完整的 `.ttml` 文件名, 其他来源使用各自的曲目或记录 ID. `translation-check` 每批最多 60 项.

## 单曲歌词校准

`PUT /api/lyrics/speed` 接收 `{"bid":123,"speed":1.1}`, `PUT /api/lyrics/offset` 接收 `{"bid":123,"offset":200}`. 两者只修改各自的字段, 成功时返回 `{"ok":true,"offset":200,"speed":1.1}`. `bid` 可省略, 控制台会传入以防切歌误写. 参数无效返回 400, 无歌曲或谱面已切换返回 409, 写入失败不改变播放状态.

`/api/status` 和 `/api/lyrics/current` 均返回顶层 `offset` 和 `speed`. 歌词行的 `time` 保留原始毫秒数, 在音频中的起点为 `round(time / speed) - offset`. 正偏移使歌词提前. HTTP 和 WS 的 `nextTime`, WS 的 `elapsedTime` 和 `durationMs` 已换算为音频时间, 客户端不再缩放.

当前歌词和预览的行对象可含 `durationMs` (演唱时长) 及 `words: [{text,startMs,durationMs?}]`. `startMs` 相对行起点, `text` 按序拼接为原文. 缺词尾时优先用下一词起点或行尾, 仍未知的末词由展示端按本行显示窗口补齐. HTTP 返回原始毫秒, WS 整帧中的行和词时间已按 `speed` 换算. 偏移只影响行起点.

## 歌词动画设置

`PATCH /api/settings` 支持局部更新 `motion` 内的字段, 如 `{"motion":{"transition":"fade","progress":true}}`. 未提供的字段保留原值. 响应为完整设置, 持久化成功后广播 `setMotion`, 值为完整 `motion` 对象. 新连接也会收到此快照.

| 字段 | 可选值 | 默认值 |
| --- | --- | --- |
| `transition` | `scroll` 上滚, `slideLeft` 左滚, `slideRight` 右滚, `fade` 淡入淡出, `none` 无 | `scroll` |
| `easing` | `smooth` 平滑, `easeOut` 缓出, `linear` 匀速, `spring` 回弹 | `smooth` |
| `durationMs` | 切换时长, 100~1200 ms | `300` |
| `character` | 主歌词逐字效果: `none` 关闭, `typewriter` 打字, `rise` 浮现, `pop` 弹跳, `slide` 从右向左滑入, `roll` 滑入时逆时针旋转一圈 | `none` |
| `slideEasing` | `slide` 和 `roll` 共用的滑入曲线, 取值同 `easing`, 与换行曲线独立 | `smooth` |
| `staggerMs` | 没有可用逐词时间时的逐字间隔, 0~200 ms, 0 自动分配 | `0` |
| `progress` | 是否显示当前行的进度色 | `false` |
| `progressTarget` | `main` 仅主歌词, `secondary` 仅副歌词. 副歌词隐藏或缺失时不回退到主歌词 | `main` |
| `progressColor` | `#rgb`, `#rgba`, `#rrggbb` 或 `#rrggbbaa` | `#ff8cc6` |

---

# WebSocket

| 路径            | 方向        | 说明                                                                                                                                               |
| --------------- | ----------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/ws`           | 后端到前端 | 歌词推送, `setColor` / `setFont` / `setFontSize` / `setFontShape` / `setAlignment` / `setTranslationMain` / `setSecondShow` / `setLyricLines` / `setShadow` / `setMotion` / `setClear` / `setBlink` / `setLyricLoading` / `setLyricState` / `setCandidatesReady` |
| `/ws?id=<名字>` | —           | 展示端**自报稳定身份**，便于定向操作与识别（可选）                                                                                                 |

`type: "lyric"` 的 `current` 为从 0 开始的行号. `nextTime` 为距离下一行的剩余毫秒数, 末行为 -1. `elapsedTime` 为本行已播放毫秒数, 首行前为 -1, 此时 `nextTime` 为距离首行的时间. 顶层 `durationMs` 是本行到下一行或音频结尾的显示窗口, 在首行前或末行音频长度未知时省略. `lyric[current].durationMs` 则是演唱时长, 可在换行前结束. `paused` 来自 tosu 播放位置停滞的推断. 行号不变时也可能收到校时帧, 未附 `lyric` 数组时继续使用原列表.

连接和重连时推送完整设置, 当前歌词整帧或 `setClear`, 加载状态和歌曲状态. `type: "setting"` 的 `setLyricState` 携带 `value: {bid,sid,generation,state}`, 其中 `state` 与 HTTP 的 `lyricState` 一致, 空闲时两个 ID 为 `null`. 自动候选就绪时发送 `setCandidatesReady`, 值为 `{bid,sid,generation}`, 既有候选也会随重连快照通知. 两个事件都只是刷新通知, 不通过 WS 写入或传输管理数据.

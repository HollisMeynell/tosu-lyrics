# 歌词源接入评估

优先选择能用 osu! 已有的歌名和歌手搜索, 能区分录音版本, 并能提供演唱时间的源. 下面的难度包括后续维护和展示要求. 判断依据是接口文档和公开实现, 未用实际歌曲测命中率, 延迟或地区可用性. 标注的最高时间精度不代表每首歌都有.

| 来源 | 时间精度 | 难度 | 结论与依据 |
| --- | --- | --- | --- |
| [AMLL Hub](https://amllhub.bikonoo.com/docs/api-hub-library) | 行, 词或字 | 低 | 已接入. 按歌名查 TTML, 直接读[结构化预览](https://github.com/amll-dev/amll-hub/blob/main/backend/internal/service/lyric_view.go)和翻译. 搜索不返回曲长, 同名不同版本需留意. |
| [LRCLIB](https://lrclib.net/docs.txt) | 行, 部分逐词 | 低到中 | 已接入. v2 搜索返回时长和同步标记, 按 ID 取 [Lyricsfile](https://github.com/tranxuanthang/lyricsfile/blob/main/SPECIFICATION.md) 或 LRC. v2 仍是 beta, 逐词覆盖取决于投稿. |
| [汽水音乐](https://github.com/WXRIW/Lyricify-Lyrics-Helper/blob/master/Lyricify.Lyrics.Helper/Providers/Web/SodaMusic/Api.cs) | 行, 词或字 | 中 | 已接入. 搜索拿曲目 ID, [H5 详情](https://github.com/Yudaotor/lyrimuse/blob/main/lyrimuse-engine/soda.go)可返回行内偏移, 字长和中文翻译. 非正式接口, 可能变更或停用. |
| [Megalobiz](https://megalobiz.com/developers) | 行 | 接口低, 展示中 | 暂缓. 仅查用户实际播放的歌曲, 不进入任意关键词搜索或批量预取. 还需在展示处回链到对应歌词页, 限个人非商业使用. |
| [VIBE](https://github.com/Yudaotor/lyrimuse/blob/main/lyrimuse-engine/vibe.go) | 行 | 中 | 若优先补韩语歌可先考虑. 可读行起点和部分翻译, 需处理韩文与罗马字异名, 依赖非正式接口. |
| [Genie](https://github.com/Yudaotor/lyrimuse/blob/main/lyrimuse-engine/genie.go) | 行 | 中 | 可补韩语歌. 需解析网页搜索和 JSONP, 部分结果带音译, 不等于逐字时间. |
| [酷我](https://github.com/real-zony/ZonyLrcToolsX/blob/master/src/ZonyLrcTools.Common/Lyrics/Providers/KuWo/KuWoLyricsProvider.cs) | 行 | 中 | 公开实现能按曲目 ID 获取逐行数据. 搜索依赖网页接口和请求上下文, 对逐字效果增益有限. |
| [Better Lyrics](https://docs.betterlyrics.org/) | 词或音节 | 中到高 | TTML 缓存键含专辑和时长, osu! 缺可靠专辑名. [未命中可能需要密钥](https://docs.betterlyrics.org/docs/authentication), 目前不向新用户发放. |
| [Unison](https://docs.betterlyrics.org/unison) | 行, 词或音节 | 中到高 | 可用视频 ID 或元数据匹配. 需先核对使用许可, 并在展示和缓存链路保留平台与投稿者的署名和链接. |
| [LyricFind 经 YouTube Music](https://ytmusicapi.readthedocs.io/en/stable/reference/browsing.html#ytmusicapi.YTMusic.get_lyrics) | 纯文本或行 | 高 | 需要先定位视频, 再取歌词页 ID. 非正式接口, 不能保证返回同步版本或指定供应商. |
| [Deezer](https://github.com/adidotzip/lyrics/pull/15) | 行, 部分逐词 | 高 | 逐词能力见[网页 GraphQL 实现](https://github.com/Alexeido/deezer2EchoMini/commit/32a538ff1053b2f5b36efdb4cfc6469591fb0265), 依赖会话及网页接口, 不适合默认后台查询. |
| [酷狗](https://github.com/adaozi/LDDC-Android) | 行, KRC 逐字 | 高 | 逐字版涉及受保护的 KRC, 本次不处理. 普通逐行版的收益低于直接提供词时间的源. |
| [咪咕](https://github.com/Domdkw/miguMusic-api-enhanced) | 行, 部分逐字 | 高 | 有 LRC, TRC 和 MRC 等格式, 但搜索和取词依赖非正式客户端接口. 暂不引入多套格式和会话依赖. |
| [PetitLyrics](https://petitlyrics.com/contents/help) | 行, 字 | 高 | 日语逐字有价值, 但[现有实现](https://github.com/Yudaotor/lyrimuse/blob/main/lyrimuse-engine/petitlyrics.go)涉及 SDK 应用身份. 需先取得自己的授权. |
| [Zing MP3](https://github.com/Yudaotor/lyrimuse/blob/main/lyrimuse-engine/zing.go) | 行, 词 | 高 | 能补越南语卡拉 OK 时间, 但依赖带签名的非公开接口和会话, 暂缓. |

## 如何确认当前歌词用了哪些时间

在控制台预览候选, 有一行返回多个有效词段时显示 `逐词同步`. 需要特定版本可手动绑定, 自动匹配不会仅因某个源提供逐词时间就覆盖已选的高分版本. 已有网易云来源也会尝试读取 [YRC](https://github.com/jav76/Cantus/issues/65), 不可用时保留 LRC.

原文按词段开始时间和时长驱动动画与着色. 一个词段包含多个字时, 只有词段边界来自上游, 词内按字素均分. 只有行起点时仍按换行窗口估算. 旧缓存不会自动补出时间, 可重新选择来源获取新版数据. 参见[匹配规则](backend.md#歌词匹配)和[时间字段](api.md#单曲歌词校准).

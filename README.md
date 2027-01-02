<!-- markdownlint-disable MD033 -->
<h1 align="center">osu! 歌词显示器</h1>

通过 [tosu](https://github.com/tosuapp/tosu) 获取 osu! 当前播放的歌曲信息，
由 Rust 后端从网易云 / QQ 音乐等平台匹配并解析歌词，推送到网页显示，作为 OBS 的浏览器源使用。

> **安全声明**：本项目所有代码均已开源。如对安全性有疑虑，可自行查看代码并编译。

详细文档见 [`docs/`](docs/) 目录：[开发规范](docs/README.md) · [架构](docs/architecture.md) · [接口](docs/api.md) · [数据表](docs/data.md)

---

## 运行

1. 下载 [tosu](https://github.com/tosuapp/tosu/releases) 并解压到任意目录（**无需运行 `tosu.exe`**）。
2. 把 `tosu-lyrics.exe`（后端）放到 tosu 同目录。
3. 运行 `tosu-lyrics.exe`, 首次运行会在程序同目录的 `lyrics/` 下创建 `config.json5`, `lyric.db` 和 `admin-password.txt`.
4. 本机展示页为 `http://127.0.0.1:41280/lyrics`, 控制台为 `http://127.0.0.1:41280/lyrics/controller/content`.

### 局域网访问

- 默认监听 `0.0.0.0:41280`. 本机通过 `127.0.0.1` 或 `localhost` 打开控制台无需登录. 免登录要求 TCP 对端和请求主机均为回环地址, 不信任代理转发头.
- 其他设备可扫描控制台的连接二维码, 或把上面的地址换成本机局域网 IP. 浏览器询问时输入用户名 `admin` 和 `lyrics/admin-password.txt` 中的密码. 在本机使用局域网 IP 也需要登录. 密码不会写入二维码或日志.
- 首次生成 32 位随机字母数字密码. 要修改密码, 停止程序, 将文件内容换为单行 12-128 位可见 ASCII 字符 (不含空格), 再启动. 移走文件后重启会生成新密码. 文件不可读或密码无效时服务拒绝启动.
- `/lyrics/controller` 及子页面和管理 API 需要认证. `/lyrics` 展示页, `/ws` 和字体列表及下载保持公开. 字体上传需要管理权限. 旧接口 `/api/audio/len` 即使有密码也仅限本机回环访问.
- 管理请求请使用 IP, `localhost` 或配置的主机名, 浏览器请求须同源. 本机 Vite 开发代理可正常使用, 不要将其或改写 Host 为回环地址的本机代理开放到局域网.

**HTTP Basic 不加密网络传输.** 仅在可信网络使用, 不要映射到公网或分享密码文件. 不需要局域网访问时可将 `server` 改为 `127.0.0.1`.

### 上传歌词与升级

控制台的歌词内容页可上传 UTF-8 LRC (最大 1 MiB). 同一谱面集的不同难度共享上传文件. 换源或恢复自动匹配只停用文件, 可随时重新启用. 清屏和清理缓存不会删除上传文件或来源绑定.

旧版上传与联网歌词混存在缓存中, 无法可靠辨认. 升级前请备份运行目录, 升级后请重新上传需要长期保留的旧文件, 再清理缓存.

### 校准 Remix 歌词

在控制台的 `歌词内容` 中, 如果歌词逐渐落后于人声, 调高 `歌词倍速`; 如果逐渐超前, 则调低. 例如 Remix 比原曲快 10%, 填 `1.1`. 再用 `偏移` 对齐起点, 正值提前, 负值延后. 两项按当前谱面独立保存, 不改变音频.

## 配置 `config.json5`

```json5
{
    server: "0.0.0.0",
    log: "info",
    port: 41280,
    database: "sqlite://lyric.db?mode=rwc",
    open_console: true,
    tosu: {
        url: "ws://127.0.0.1:24050/websocket/v2"
    },
    // 歌词缓存有效期（小时）。不填默认 30 天；填 0 表示不过期。
    lyric_cache_ttl_hours: 720
}
```

| 字段 | 说明 |
|---|---|
| `server` / `port` | 后端监听地址与端口, 默认 `0.0.0.0:41280` |
| `log` | `trace` / `debug` / `info` / `warn` / `error` / `off`, 缺省控制台 `info`, 文件 `warn` |
| `database` | SQLite 连接串 |
| `open_console` | 自动打开浏览器进入控制台, 默认 `true` |
| `tosu.url` | tosu 的 v2 WebSocket 地址 |
| `lyric_cache_ttl_hours` | 歌词缓存初始 TTL, 缺省 30 天, `0` 为不过期. 控制台设置后以数据库为准 |

修改配置后重启生效. 旧写法 `openConsole` 和 `lyricCacheTtlHours` 仍可使用, 同一个字段只写一种形式.

## 在 OBS 中使用

把 `http://127.0.0.1:41280/lyrics` 添加为浏览器源。建议宽 1200、高 300。
夜间模式下若希望背景透明，在自定义 CSS 中加入：

```css
.dark body { background-color: rgba(0, 0, 0, 0); }
```
## 使用 tosu 游戏叠加层

此操作需要手动处理, 您可以按照如下步骤或者直接粘贴给 Agent 完成

- 打开 tosu 的 `static` 目录
- 创建 lyrics 目录
- 创建一个空文件, 将下面代码内容写入后按需修改, 将此文件重命名为 `index.html`
- 如果您修改了本服务的端口, 请修改 41280 为您目前使用的端口

```html
<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <meta http-equiv="refresh" content="0;url=http://127.0.0.1:41280/lyrics">
</head>
<body></body>
</html>
```

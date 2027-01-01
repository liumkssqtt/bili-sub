# bili-sub

下载 B 站视频的 **AI 字幕**（含课程类需登录视频），输出对大模型友好的文本。
单文件 Rust CLI，零外部依赖，专为"把长视频内容喂给大模型学习"的场景设计。

## 特性

- **AI 字幕直取**：调 B 站官方接口，不下载视频，几秒拿到逐句字幕
- **登录态支持**：付费课程、会员视频都能下（只要你账号能看）
- **多 P 批量**：`--all-pages` 一次下完整个课程（实测 99 P 课程）；个别 P 无字幕自动跳过不中断
- **按分P命名**：多 P 视频文件名用各 P 自己的标题（`P01 课程导学.txt`、`P02 线性回归.txt`...），前缀编号保证排序
- **大模型友好**：默认输出 `[mm:ss] 文本` 行式纯文本，比 SRT 省约 3 倍 token
- **剪贴板直达**：下载完自动复制全文，直接粘贴给大模型
- **本地缓存**：重复下载同一视频直接用本地文件
- **错误可操作**：cookie 失效、风控、无字幕都给出明确的下一步

## 为什么需要它

B 站的 AI 字幕接口**要求登录态**——匿名请求返回空字幕列表（2026 年起的策略）。
本工具用你账号的 Cookie 直接请求官方接口，合法合规地取回你自己账号能看的内容。

## 安装

需要 [Rust 工具链](https://rustup.rs)：

```
cargo build --release
```

产物：`target/release/bili-sub.exe`（单文件，拷到哪都能用）。

## 配置 Cookie（必须，一次性）

B 站 AI 字幕接口需要登录 Cookie，核心是 `SESSDATA`。

### 方法一：浏览器开发者工具（推荐）

1. Chrome 登录 [bilibili.com](https://www.bilibili.com)
2. F12 → **Application** → 左侧 **Cookies** → `https://www.bilibili.com`
3. 找到 `SESSDATA`，复制它的 **Value**
4. 创建 `%APPDATA%\bili-sub\config.toml`（资源管理器地址栏输入 `%APPDATA%\bili-sub` 回车），写入：

```toml
cookie = "SESSDATA=你复制的值"
```

### 方法二：cookie 导出插件

用任意 Chrome cookie 导出插件（Get cookies.txt、EditThisCookie 等）导出
bilibili.com 的 cookie，把整串放进 `cookie = "..."`。
工具会自动清洗格式：换行、引号、空段、多余空格都能处理。
Netscape 格式（cookie jar）可先转成 `name=value; ...` 串。

### 方法三：临时指定（不写配置文件）

```
bili-sub.exe BV1xx --cookie "SESSDATA=xxx"
bili-sub.exe BV1xx --cookie C:\path\cookie.txt
```

> **安全提醒**：cookie 等于你的登录态。config.toml 只放在自己电脑上，
> 不要提交到 git、不要分享给他人。

## 使用

```bash
# 下载第 1 P 的 AI 字幕，全文自动进剪贴板
bili-sub.exe https://www.bilibili.com/video/BV1xx411c7mD

# 直接给 BV 号 / av 号 / 带参数的链接都行
bili-sub.exe BV1xx411c7mD --no-clipboard

# 先看看这个视频有哪些字幕轨（确认 AI 字幕存在）
bili-sub.exe BV1xx411c7mD --list

# 多 P 课程全部下载，按分P标题命名，输出到指定目录
bili-sub.exe BV1xx411c7mD --all-pages -o D:\课程字幕

# 输出 SRT 格式
bili-sub.exe BV1xx411c7mD --format srt

# 指定字幕语言（默认自动优先 ai-zh）
bili-sub.exe BV1xx411c7mD --lang ai-en

# 强制重新下载（忽略本地缓存）
bili-sub.exe BV1xx411c7mD --refresh
```

### 选项

| 选项 | 说明 | 默认 |
|------|------|------|
| `-o, --output <路径>` | 输出目录；单 P 时也可直接给文件名 | 缓存目录 |
| `--format <txt\|srt>` | txt = 每行 `[mm:ss] 文本`；srt = 标准字幕 | txt |
| `--lang <代码>` | 字幕语言代码（如 `ai-zh`、`ai-en`、`zh-CN`） | 自动：ai-zh → 任意 ai-* → 人工字幕 |
| `--list` | 只列出可用字幕轨，不下载 | — |
| `--all-pages` | 下载全部 P（个别无字幕的 P 跳过并计数） | 只下第 1 P |
| `--refresh` | 忽略缓存强制重下 | — |
| `--no-clipboard` | 不复制全文到剪贴板 | — |
| `--cookie <串或文件>` | 临时指定 cookie，覆盖配置文件 | — |

### 输出说明

- 默认写入 `%APPDATA%\bili-sub\cache\`
- 单 P：`<视频标题>.txt`；多 P：`P01 <分P标题>.txt`、`P02 <分P标题>.txt`...（编号前缀保证资源管理器按序排列）
- 下载成功后全文（多 P 为合并全文）自动复制到剪贴板
- 再次运行同一视频直接读缓存，不重复请求（`--refresh` 强制重下）

### 典型学习流

```bash
bili-sub.exe https://www.bilibili.com/video/BV1HmJZzNEeT --all-pages -o D:\机器学习课
# 然后把任意 P0x 文件内容粘贴给大模型：
# "根据这份课程字幕，给我讲解XX概念并举例"
```

## 常见问题

**Q: 提示"未登录或 cookie 失效"**
SESSDATA 过期（一般几个月）或被顶号。重新复制一次 SESSDATA 更新 config.toml。

**Q: `--list` 显示无字幕，但网页上有"AI 生成字幕"**
几乎总是 cookie 问题：确认 config.toml 写对、且账号在网页上确实能看到该字幕。
课程视频必须用**已购课账号**的 cookie。

**Q: 触发风控（code -412）**
请求过于频繁。等几分钟重试；批量下载建议控制频率。

**Q: 有的 P 下了、有的没下？**
个别 P 确实可能没有 AI 字幕（如纯音乐、静音片段）。批量模式下自动跳过并在结尾计数，不中断其余 P。

**Q: 字幕是 AI 生成的，准确吗？**
B 站 AI 字幕（语音识别）中文准确率不错，人名/专业术语可能有误。喂给大模型时它通常能自行纠正上下文。

## 工作原理

四个 HTTP 请求完成一个 P 的字幕：

1. `GET /x/web-interface/nav` — 取 WBI 签名密钥（每进程一次，多 P 复用）
2. `GET /x/web-interface/view?bvid=` — 视频 aid、标题、全部分 P 的 cid
3. `GET /x/player/wbi/v2?aid=&cid=` + WBI 签名 + Cookie — 字幕轨列表与带 auth_key 的下载地址
4. `GET <subtitle_url>` — 字幕 JSON（逐句 from/to/content）

WBI 签名：参数加 `wts` 时间戳 → 按 key 排序 → 过滤 `!'()*` 字符 → urlencode →
`w_rid = md5(query + mixin_key)`。mixin_key 由 nav 返回的两个图片文件名经固定 64 位索引表重排取前 32 字符。

> 接口为 B 站网页版所用，随时可能变更。若失效请提 issue 附上报错信息。

## 开发

```
cargo test          # 31 个单元测试
cargo build --release
```

模块划分（`src/`）：`bili/`（client、view、wbi、subtitle）、`format`（txt/srt）、
`config`（cookie 解析）、`cache`（文件名清洗与读写）、`clip`（剪贴板）、`cli`、`error`。
`bili/` 与 `format/` 不依赖 CLI，可供其他前端（如浏览器插件）复用。

## 许可

[MIT](LICENSE)

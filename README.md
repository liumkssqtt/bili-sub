# bili-sub

下载 B 站视频的 AI 字幕，输出对大模型友好的文本。单文件 Rust CLI，无外部依赖。

## 为什么需要它

B 站的 AI 字幕（网页上标注"AI 生成"的字幕）**必须登录才能通过接口获取**——匿名请求返回空列表。
本工具用你账号的登录 Cookie 直接调 B 站官方接口下载字幕，不下载视频，速度极快。

## 编译 / 获取

需要 Rust 工具链（rustup）：

```
cargo build --release
```

产物在 `target/release/bili-sub.exe`。

## 第一步：配置 Cookie（必须）

1. 用 Chrome 登录 [bilibili.com](https://www.bilibili.com)
2. 按 F12 打开开发者工具 → **Application** 标签 → 左侧 **Cookies** → `https://www.bilibili.com`
3. 找到名为 `SESSDATA` 的一行，复制它的 **Value**
4. 创建配置文件 `%APPDATA%\bili-sub\config.toml`（在文件资源管理器地址栏粘贴 `%APPDATA%\bili-sub` 回车即可直达），内容：

```toml
cookie = "SESSDATA=你复制的值"
```

> 也可以用 Chrome 的 cookie 导出类插件导出整串 cookie（含 SESSDATA、bili_jct 等），
> 把整串放进 `cookie = "..."` 里即可，工具会自动清洗格式（换行、引号、空段都能处理）。

也可以每次运行时临时指定，不写配置文件：

```
bili-sub.exe BV1xx --cookie "SESSDATA=xxx"
bili-sub.exe BV1xx --cookie C:\path\to\cookie.txt
```

## 使用

```
# 下载第 1 P 的 AI 字幕（默认中文），全文自动进剪贴板
bili-sub.exe https://www.bilibili.com/video/BV1xx411c7mD

# 只查看这个视频有哪些字幕轨
bili-sub.exe BV1xx411c7mD --list

# 多 P 视频全部下载，输出 SRT 格式到指定目录
bili-sub.exe BV1xx411c7mD --all-pages --format srt -o D:\subs

# 指定字幕语言（如 ai-zh、ai-en）
bili-sub.exe BV1xx411c7mD --lang ai-en

# 强制重新下载（忽略缓存）
bili-sub.exe BV1xx411c7mD --refresh
```

### 选项一览

| 选项 | 说明 |
|------|------|
| `-o, --output <路径>` | 输出目录；单 P 时也可直接给文件名 |
| `--format txt\|srt` | 输出格式，默认 txt（每行 `[mm:ss] 文本`，喂大模型更省 token） |
| `--lang <代码>` | 指定字幕语言，默认自动优先 `ai-zh` |
| `--list` | 只列出可用字幕轨 |
| `--all-pages` | 多 P 视频下载全部 P（默认只下第 1 P） |
| `--refresh` | 忽略缓存强制重下 |
| `--no-clipboard` | 不复制全文到剪贴板 |
| `--cookie <串或文件>` | 临时指定 cookie，覆盖配置文件 |

### 输出位置

默认写入 `%APPDATA%\bili-sub\cache\<视频标题>.txt`。下载过的字幕会缓存，
重复运行同一视频直接用本地文件（`--refresh` 强制重下）。下载成功后全文自动复制到剪贴板，
直接粘贴给大模型即可。

## 常见问题

- **提示"未登录或 cookie 失效"**：SESSDATA 过期或被顶号。重新按上面步骤复制一次。
- **`--list` 显示无字幕，但网页上明明有 AI 字幕**：几乎总是 cookie 问题——确认配置文件写对、
  且是用能看到该字幕的账号登录的。
- **触发风控（code -412）**：请求太频繁。等几分钟再试；批量下载时建议脚本里加延时。
- **课程视频**：只要你的账号登录后能在网页上看，本工具就能下它的字幕（用的就是同一登录态）。

## 原理

四个 HTTP 请求：`nav`（取 WBI 签名密钥）→ `view`（取 aid/cid/分P）→
`player/wbi/v2`（WBI 签名 + Cookie，取字幕轨与下载地址）→ 字幕 CDN（JSON 逐句文本+时间轴）。
详细协议笔记见 `docs/superpowers/specs/`。

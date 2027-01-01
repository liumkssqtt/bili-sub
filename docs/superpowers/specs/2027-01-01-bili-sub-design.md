# bili-sub 设计文档（B站AI字幕下载 CLI）

日期：2027-01-01 · 状态：待用户批准

## 意图与背景

用户看B站长视频学习效率低，想把视频字幕（B站自动生成的 AI 字幕）下载为文本，
喂给大模型，让大模型根据字幕内容教学。用户有B站账号（含课程类需登录观看的视频），
已会用 Chrome 插件导出 cookie。

用户最初提到的 "ylt" 经确认为 yt-dlp。经讨论选定**方案B：纯 Rust 独立实现**，
不依赖 yt-dlp，直接调 B 站官方 web API。

## 目标

- 输入一个 B 站视频（URL / BV号 / AV号），下载其 AI 字幕
- 输出对大模型友好的文本：带 `[mm:ss]` 时间戳的行式纯文本（默认），可选 SRT
- 多 P 视频逐 P 下载，每 P 一个文件（或合并输出）
- 登录态：从配置文件读 cookie 字符串（支持用户用 Chrome 插件导出的格式）
- 本地缓存：已下载的字幕存盘，重复请求直接复用（`--refresh` 强制重下）
- 下载成功后自动复制全文到 Windows 剪贴板（可 `--no-clipboard` 关闭）
- 单个 Windows exe，零外部依赖

## 非目标（本期不做）

- GUI / 系统托盘程序（未来可在同一核心逻辑上加）
- Chrome 插件（助学 agent：字幕导入、截图提问、自定义 API）——用户已提出，
  作为后续独立项目，本期只保证 CLI 核心逻辑清晰可复用
- 弹幕下载、视频/音频下载、硬字幕 OCR
- 多语言字幕翻译（只按语言代码筛选原字幕）

## 约束

- Rust，Windows 10/11 x64；Rust 工具链已装（1.100）
- B 站 AI 字幕接口**必须登录态**（SESSDATA cookie），匿名请求返回空列表——已实测验证
- `/x/player/wbi/v2` 需要 WBI 签名（算法见下）；`subtitle_url` 的 CDN 链接带 auth_key，
  必须原样请求，不能丢 query 参数
- B 站接口随时可能变（社区文档仓库曾收律师函关停），错误信息要能引导用户自查

## 已核实的 API 链路（2027-01-01 本机实测 + 社区协议笔记交叉验证）

1. `GET https://api.bilibili.com/x/web-interface/nav`
   → 取 `data.wbi_img.img_url` / `sub_url`，文件名（去扩展名）即 imgKey / subKey
2. `GET https://api.bilibili.com/x/web-interface/view?bvid=BV...`（或 `?aid=...`）
   → `data.aid`、`data.title`、`data.pages[]`（每 P 的 `cid` 与 `part` 名）
3. `GET https://api.bilibili.com/x/player/wbi/v2?aid=<aid>&cid=<cid>` + WBI 签名
   + Cookie → `data.subtitle.subtitles[]`，每项含 `lan`（如 `ai-zh`）、`lan_doc`、
   `subtitle_url`（协议相对 URL，需补 `https:`）
4. `GET https:<subtitle_url>` → `{"body":[{"from":秒,"to":秒,"content":"句"},...]}`

WBI 签名（算法已核实，来自社区协议笔记 Python demo）：
- mixinKeyEncTab 为固定 64 元素索引表；mixinKey = 按表重排 (imgKey+subKey) 后取前 32 字符
- 参数加 `wts`=当前 unix 秒 → 按 key 排序 → 值中过滤 `!'()*` 字符 → urlencode
  → `w_rid = md5(query + mixinKey)` 十六进制小写

## 方案（已选定）

**方案B：纯 Rust CLI**。备选方案 A（Rust 壳调用 yt-dlp）被否：多一个外部依赖，
且本场景只需两三个 HTTP 请求；方案 C（混合回退）第一版工作量过大，留作未来选项。

## 技术选型（自主决策，非用户指定）

- HTTP：`reqwest`（rustls，避免 OpenSSL 麻烦）+ JSON 序列化 `serde_json`
- MD5：`md-5` crate（WBI 签名用）
- CLI 参数：`clap`（derive）
- Cookie 存储：`%APPDATA%\bili-sub\config.toml`，内容为用户粘贴的完整 cookie 串
  （接受 `SESSDATA=xxx; bili_jct=yyy; ...` 整串，或只含 SESSDATA 的最小程序）
- 缓存目录：`%APPDATA%\bili-sub\cache\<safe_title>-P<n>.txt`
- 剪贴板：调 Windows `clip.exe`（零依赖，子进程方式）
- 字幕语言选择：默认 `ai-zh`，找不到回退任何 `ai-` 前缀字幕，再回退人工字幕；
  `--lang <code>` 可显式指定；`--list` 只列出可用字幕轨

## 命令行界面

```
bili-sub <URL|BV号|AV号> [选项]
  -o, --output <DIR|FILE>   输出目录或文件（默认：缓存目录 + 打印到剪贴板）
      --format <txt|srt>    输出格式（默认 txt，带 [mm:ss] 时间戳）
      --lang <code>         指定字幕语言代码（默认自动选 ai-zh 优先）
      --list                只列出该视频可用字幕轨，不下载
      --all-pages           多 P 视频下载全部 P（默认只下第 1 P）
      --refresh             忽略缓存强制重下
      --no-clipboard        不复制全文到剪贴板
      --cookie <STRING|FILE> 临时指定 cookie（覆盖配置文件）
```

错误信息要求：未登录/cookie 失效时明确提示"请更新 SESSDATA"并给出获取路径；
无字幕时区分"该视频确实没有字幕"与"cookie 缺失导致的空列表"。

## 留给实现者的决定

- crate 版本选择、模块内部划分（计划文档已定文件结构）
- 标题中非法文件字符的清洗规则

# bili-study Chrome 扩展实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Chrome MV3 扩展：B 站视频字幕流定位、截图、笔记、BYOK AI 对话、AI 生成要点+题目、间隔重复复习。

**Architecture:** 原生 TypeScript MV3 扩展，无框架无运行时依赖。Background SW 是存储 hub 和 agent 循环所在地；Side Panel 是主 UI（四个 tab）；content script 注入 B 站页面做字幕高亮/跳转/框选。esbuild 单步打包，Vitest 跑纯逻辑单元测试（chrome API 全部经薄封装注入，测试不依赖浏览器）。

**Tech Stack:** TypeScript 5 + esbuild + Vitest + Chrome MV3（Chrome 138+）。WBI 签名用 Web Crypto（md5 用 ~60 行 vendored 实现，无 npm 依赖）。

**Spec:** `docs/superpowers/specs/2027-01-01-bili-study-extension-design.md`

## Global Constraints

- 目录：所有扩展代码在 `extension/`，与仓库根部 Rust CLI 并存；`npm run build` 产出 `extension/dist/`
- 零运行时 npm 依赖（devDependencies 允许 typescript/esbuild/vitest/@types/chrome）
- 一切 IndexedDB 写经 background SW；content script 只发消息上报事件；panel 只读+订阅
- 上下文身份 = 激活 tab 的 `bvid + cid`；笔记/对话/字幕全部按此键控
- API 密钥只存 `chrome.storage.local`；除用户配置的 endpoint 外不向任何第三方发请求
- 字幕链路：nav（WBI 密钥）→ view（aid/cid）→ player/wbi/v2（WBI 签名，cookie 自动附带）→ 字幕 CDN JSON
- 截图：先暂停视频 → captureVisibleTab → CSS 像素框选 → 按 `捕获图宽/window.innerWidth` 换算裁剪 → JPEG 0.8、≤1280px 宽
- UI 文案全部中文；错误消息必须可操作（未登录→指引更新 cookie；429→重试倒计时）
- 测试只测纯逻辑（WBI 签名、SM-2、上下文组装、坐标换算、SSE 解析、消息路由）；chrome API 经 `src/chrome-api.ts` 薄封装，测试时注入 stub

## Review Focus

- 用户未登录 B 站 / cookie 失效 → 字幕面板显示明确"未登录"指引而非空白或"无字幕"（Task 4 测试：mock nav 返回 code -101）
- WBI 签名与已验证 Rust 实现逐位一致（Task 4 测试：用 bili-sub 计划里的固定测试向量断言 mixin key 与 w_rid）
- BYOK endpoint 不支持 tools / 流式中断 / 401 / 429 → agent 循环降级或可恢复，不崩溃（Task 6 测试：mock fetch 各错误响应）
- 多 P 切 P、SPA 路由变化 → 上下文正确重推导为新的 bvid+cid，旧对话不混入（Task 5 测试：parseUrl 纯函数）
- 复习到期计算跨月/跨年、自评三档的 interval 演进 → 简化 SM-2 数值正确（Task 7 测试：固定日期序列断言）
- 截图坐标：devicePixelRatio=2 的屏幕上框选区域裁剪位置正确（Task 8 测试：cropRect 纯函数）

---

### Task 1: 项目脚手架 + manifest + 空扩展可加载

**Files:**
- Create: `extension/package.json`、`extension/tsconfig.json`、`extension/esbuild.mjs`、`extension/vitest.config.ts`
- Create: `extension/manifest.json`
- Create: `extension/src/types.ts` — 全局类型（Note/Quiz/ChatMessage/Track/SubtitleLine/VideoContext）
- Create: `extension/src/chrome-api.ts` — chrome.* 薄封装（storage/IDB/tabs/runtime 各一个可注入接口）
- Test: `extension/test/smoke.test.ts`

**Interfaces:**
- Produces: `types.ts` 全部类型定义（后续所有任务消费）：
  ```ts
  interface VideoContext { bvid: string; cid: number; aid: number; title: string; part: string; pageIdx: number; pageCount: number }
  interface SubtitleLine { from: number; to: number; content: string }
  interface Track { lan: string; lanDoc: string; url: string }
  interface ReviewState { due: number; interval: number; ease: number; reps: number }
  interface Note { id: string; videoTitle: string; ctx: VideoContext; kind: 'subtitle'|'screenshot'|'text'|'ai-summary'; timeSec?: number; text: string; screenshotId?: string; source: 'user'|'ai'; createdAt: number; review: ReviewState }
  interface Quiz { id: string; noteId: string; ctx: VideoContext; questions: {q:string;a:string}[]; createdAt: number; review: ReviewState }
  interface ChatMessage { id: string; role: 'user'|'assistant'|'tool'; content: string; imageIds?: string[]; noteIds?: string[]; ts: number; interrupted?: boolean }
  interface Settings { endpoint: string; apiKey: string; model: string; supportsTools: boolean; supportsVision: boolean }
  ```
- Produces: `chrome-api.ts` — `storageGet/storageSet`、`idbPut(id,store,val)/idbGet/idbDelete`、`onMessage/port` 封装；全部经可替换的 `ChromeEnv` 接口（默认实现用全局 chrome，测试注入 stub）
- Produces: manifest.json（权限按 spec：host_permissions 三项、permissions 五项、side_panel、action、commands Alt+S/Alt+N、content_scripts matches bilibili.com）
- Produces: `npm run build`（esbuild 打包 SW + panel + content script 到 dist/）、`npm test`（vitest）

- [ ] **Step 1:** `extension/` 下 `npm init -y`，devDeps: typescript esbuild vitest @types/chrome；写 tsconfig（strict、ES2022、module ESNext）、esbuild.mjs（三个 entry：background/panel/content → dist/，manifest.json 复制到 dist/）、vitest.config.ts
- [ ] **Step 2: 写失败测试** `test/smoke.test.ts`：`import { parseBvid } from '../src/url'` —— 先建空 `src/url.ts` 导出 `parseBvid(): never { throw 'todo' }`，测试断言 `parseBvid('https://www.bilibili.com/video/BV1GJ411x7h7/') === 'BV1GJ411x7h7'`，运行 `npm test` 确认 FAIL
- [ ] **Step 3:** 写 types.ts、chrome-api.ts（ChromeEnv 接口 + 默认实现 + `setChromeEnv()` 注入口）、manifest.json、url.ts 最小实现（正则提取 BV 号）
- [ ] **Step 4:** `npm test` PASS；`npm run build` 成功且 `dist/manifest.json` 存在
- [ ] **Step 5: 手动验证** chrome://extensions 加载 `extension/dist`（未打包），工具栏图标出现、点击打开空 Side Panel 不报错
- [ ] **Step 6:** commit `feat(ext): scaffold MV3 extension with manifest, types, chrome-api seam`

### Task 2: WBI 签名 + B 站 API 客户端（TS 移植）

**Files:**
- Create: `extension/src/bili/md5.ts`（vendored 纯函数 md5，~60 行，无依赖）
- Create: `extension/src/bili/wbi.ts`
- Create: `extension/src/bili/client.ts`
- Test: `extension/test/wbi.test.ts`、`extension/test/md5.test.ts`

**Interfaces:**
- Consumes: Task 1 的 `Track` 类型、chrome-api
- Produces: `md5.ts` — `md5(input: string): string`（小写 hex）
- Produces: `wbi.ts` — `mixinKey(img: string, sub: string): string`；`signParams(params: [string,string][], img: string, sub: string, wts: number): [string,string][]`（与 Rust bili-sub 完全同构：加 wts→排序→过滤 `!'()*`→拼 query→md5(query+mixin)→w_rid 追加末尾）；`fetchKeys(): Promise<[string,string]>`
- Produces: `client.ts` — `getJson(url, params): Promise<any>`（统一 UA/Referer，code≠0 映射错误：-101→"未登录或 cookie 失效，请在浏览器登录 B 站"、-404、-412、其他）；`ApiError { code: number; message: string; hint?: string }`

- [ ] **Step 1: 写失败测试** `md5.test.ts`：`md5("") === "d41d8cd98f00b204e9800998ecf8427e"`、`md5("abc") === "900150983cd24fb0d6963f7d28e17f72"`
- [ ] **Step 2: 写失败测试** `wbi.test.ts`（用 bili-sub 已验证向量）：
  ```ts
  mixinKey("7cd084941338484aae1ad9425b84077c","4932caff0ff746eab6f01bf08b70ac45") === "ea1db124af3c7062474693fa704f4ff8"
  signParams([["foo","114"],["bar","514"],["baz","1919810"]], 同两key, 1702204169)
    // === [["bar","514"],["baz","1919810"],["foo","114"],["wts","1702204169"],["w_rid","6149fdadf571698ca7e6a567265cd0ee"]]
  ```
- [ ] **Step 3:** `npm test` 确认 FAIL，实现 md5.ts 与 wbi.ts
- [ ] **Step 4:** 实现 client.ts（fetch + host permission 下 cookie 自动附带；错误映射同 Rust 版）；`npm test` PASS
- [ ] **Step 5: 手动验证**：临时在 SW console 跑 `fetchKeys()` 与对真实 BV 号的 listTracks（用扩展的 fetch 带 cookie），确认返回字幕轨
- [ ] **Step 6:** commit `feat(ext): WBI signing ported from verified Rust implementation`

### Task 3: 字幕获取 + 视频上下文解析

**Files:**
- Create: `extension/src/bili/subtitle.ts`（listTracks/pickTrack/downloadLines）
- Create: `extension/src/url.ts`（补全：parseBvid/parseCidFromUrl/buildVideoContext）
- Test: `extension/test/url.test.ts`、`extension/test/subtitle.test.ts`

**Interfaces:**
- Consumes: Task 2 client/wbi
- Produces: `url.ts` — `parseBvid(s): string|null`；`parseCid(s): number|null`（URL `?p=` 是分P序号不是 cid，需经 view API 映射——此函数只提取 p 序号）；`parsePageParam(s): number|null`
- Produces: `subtitle.ts` — `listTracks(aid, cid): Promise<Track[]>`；`pickTrack(tracks, lang?): Track|null`（回退链同 Rust：显式→ai-zh→任意 ai-→人工）；`downloadLines(track): Promise<SubtitleLine[]>`（按 from 排序）
- Produces: `store.ts` — `getCachedTracks(bvid,cid): Promise<Track[]|null>` / `setCachedTracks`（IndexedDB，键 `bvid:cid`）

- [ ] **Step 1: 写失败测试** `url.test.ts`：带 `?p=3` 的 URL → pageIdx=3；无 p → 1；`parseCid` 对纯 bvid 返回 null（cid 必须经 API）
- [ ] **Step 2: 写失败测试** `subtitle.test.ts` pickTrack 用例照搬 Rust 版五个断言（ai-zh 优先/任意 ai-/人工回退/空→null/显式不回退）
- [ ] **Step 3:** 实现三文件，`npm test` PASS
- [ ] **Step 4: 手动验证**：B 站打开有 AI 字幕的视频，SW console 调 listTracks 返回非空
- [ ] **Step 5:** commit `feat(ext): subtitle pipeline and video context parsing`

### Task 4: 消息总线 + 视频上下文跟踪（content script ↔ SW ↔ panel）

**Files:**
- Create: `extension/src/bus.ts`（消息协议定义 + 路由注册）
- Create: `extension/src/content.ts`（B 站注入：video 时间监听、字幕点击跳转、划词保存按钮）
- Test: `extension/test/bus.test.ts`

**Interfaces:**
- Consumes: Task 1 chrome-api、Task 3 url
- Produces: `bus.ts` — 消息类型联合 `Msg`（`{t:'video-context', ctx:VideoContext}`、`{t:'time-update', sec:number}`、`{t:'seek', sec:number}`、`{t:'save-selection', text:string, sec:number}`、`{t:'screenshot-done', imageId:string, sec:number}`、`{t:'notes-changed'}`、`{t:'chat-chunk', ...}` 等，全部带 `from: 'content'|'panel'|'sw'`）；`onMsg(handler): void`、`send(msg): void`；SW 侧维护 `currentCtx: VideoContext|null` 并广播
- Produces: `content.ts` — 监听 video timeupdate（节流 500ms）发 time-update；接收 seek 消息设 `video.currentTime`；window selection 变化显示浮动"保存"按钮；SPA 路由变化（history pushState 钩子 + MutationObserver 兜底）重发 video-context
- Produces: ctx 解析流程 `resolveContext(bvid, pageParam): Promise<VideoContext>`（view API 取 aid/title/pages，映射 p 序号→cid/part）

- [ ] **Step 1: 写失败测试** `bus.test.ts`：stub ChromeEnv 后，`send({t:'time-update',sec:5,from:'content'})` → 注册的 handler 收到且 from 正确；未注册类型不崩溃
- [ ] **Step 2:** 实现 bus.ts（chrome.runtime.onMessage + connect port 双通道：一次性消息走 onMessage，流式走 port）
- [ ] **Step 3:** 实现 content.ts 三件事（时间监听/seek/划词按钮/路由跟踪），esbuild 打包成功
- [ ] **Step 4: 手动验证**：B 站视频页 console 看到 time-update 消息流；点字幕占位（此时无 UI）不报错；切 P 后 ctx 更新
- [ ] **Step 5:** commit `feat(ext): message bus and video context tracking`

### Task 5: Side Panel UI 骨架（四 tab + 字幕流）

**Files:**
- Create: `extension/src/panel/index.html`、`panel.ts`、`panel/ui.ts`（h() 渲染函数）、`panel/subtitles-tab.ts`、`panel/style.css`
- Test: `extension/test/pick-ui.test.ts`（当前句高亮查找纯函数）

**Interfaces:**
- Consumes: Task 3 subtitle、Task 4 bus
- Produces: `ui.ts` — `h(tag, attrs, ...children): HTMLElement`、`mount(root, render: () => HTMLElement)`（重渲染模式：状态变更→重跑 render→diff 替换，简单够用）
- Produces: `subtitles-tab.ts` — `findCurrentLine(lines, sec): number`（二分查找当前句索引，-1=无）；字幕流渲染：每行 `[mm:ss] 文本`，点击→send seek；当前行高亮（订阅 time-update）；顶部"生成本章要点+题目"按钮（Task 9 接线）；无字幕/未登录错误态展示 ApiError.hint
- Produces: panel 主框架：四 tab 切换（字幕/对话/笔记/复习），tab 状态存 chrome.storage.session

- [ ] **Step 1: 写失败测试** `findCurrentLine`：lines=[{0,2},{2,5},{5,9}]，sec=3→1；sec=10→-1；sec=0→0；空数组→-1
- [ ] **Step 2:** 实现 ui.ts h()/mount()（重渲染 + 简单 key diff）
- [ ] **Step 3:** 实现 subtitles-tab.ts 与 panel 框架；`npm test` PASS、`npm run build` 成功
- [ ] **Step 4: 手动验证**：打开 B 站视频→侧边栏字幕 tab 显示字幕流，点某句视频跳转，播放时当前句高亮跟随
- [ ] **Step 5:** commit `feat(ext): side panel skeleton with live subtitle stream`

### Task 6: AI 客户端 + agent 循环（BYOK）

**Files:**
- Create: `extension/src/ai/client.ts`（SSE 流式解析 + 错误映射）
- Create: `extension/src/ai/agent.ts`（工具循环）
- Create: `extension/src/ai/tools.ts`（save_note/search_notes/get_subtitle_range/create_quiz 四工具定义与执行）
- Test: `extension/test/ai-client.test.ts`、`extension/test/agent.test.ts`

**Interfaces:**
- Consumes: Task 2/3、chrome-api、bus
- Produces: `client.ts` — `chatStream(settings, messages, onChunk: (text)=>void, signal?): Promise<AiResult>`；`AiResult = { content: string; toolCalls?: ToolCall[]; interrupted: boolean }`；SSE 逐行解析（`data: ` 前缀、`[DONE]` 终止）；错误映射：401→"检查 API key"、429→含 Retry-After 秒数、网络断→interrupted=true 部分内容保留
- Produces: `tools.ts` — `TOOL_DEFS`（OpenAI function 格式四工具）；`executeTool(name, args): Promise<ToolResult>`（save_note 经 bus 写 SW 存储；search_notes 查 IndexedDB；get_subtitle_range 取缓存字幕段；create_quiz 存 Quiz）
- Produces: `agent.ts` — `runAgent(settings, ctx: ChatMessage[], onChunk, port): Promise<ChatMessage>`：调 client → 有 toolCalls 则执行并把 tool 结果追加进 messages 再调（最多 5 轮）→ 无 tools 支持或调用失败降级纯文本（bus 发 `{t:'degraded', reason}`）；assistant 消息增量写 IndexedDB（每 500ms 或每 20  token 落盘一次）

- [ ] **Step 1: 写失败测试** `ai-client.test.ts`：mock fetch 返回构造的 SSE 流（三个 data chunk + [DONE]）→ onChunk 收到三段拼接、content 完整；mock 401 → 抛 ApiError 含"检查 API key"；mock 流中途断 → interrupted=true 且已收内容保留
- [ ] **Step 2: 写失败测试** `agent.test.ts`：stub client 第一轮返回 toolCall(save_note)、第二轮返回文本 → runAgent 最终消息是文本、save_note 被执行一次（stub executeTool 记录）；stub client 抛 400 "tools not supported" → 降级纯文本且 bus 收到 degraded
- [ ] **Step 3:** 实现三文件，`npm test` PASS
- [ ] **Step 4:** 设置页（panel 内齿轮图标→endpoint/key/model/两个 supports 开关，预置模板五个：OpenAI/DeepSeek/通义/OpenRouter/Ollama）；存 chrome.storage.local
- [ ] **Step 5: 手动验证**：配一个真实 key（用户自备），对话 tab 发"你好"收到流式回复
- [ ] **Step 6:** commit `feat(ext): BYOK AI client with tool-calling agent loop`

### Task 7: 对话 tab + 笔记存储 + 上下文组装

**Files:**
- Create: `extension/src/panel/chat-tab.ts`、`extension/src/store.ts`（补全：notes/quizzes/chat 的 CRUD + 按 bvid:cid 查询）
- Create: `extension/src/context.ts`（上下文组装：字幕段+相关笔记+视频元信息+历史，token 预算控制）
- Test: `extension/test/store.test.ts`、`extension/test/context.test.ts`

**Interfaces:**
- Consumes: Task 6 agent、chrome-api（IndexedDB stub 可注入内存实现）
- Produces: `store.ts` — `saveNote(n)/getNotes(bvid,cid)/deleteNote(id)`、`saveQuiz/getQuizzes`、`appendChat(msg)/getChat(bvid,cid)/markInterrupted(chatId)`；索引存 storage.local（id/kind/createdAt/due），正文存 IndexedDB
- Produces: `context.ts` — `buildContext(ctx: VideoContext, lines: SubtitleLine[], sec: number, images: string[], chatHistory: ChatMessage[], notes: Note[], settings): ChatMessage[]`：system（学习助手人设）+ 视频元信息 + 当前时间点前后 ±120s 字幕段 + 最近 5 条相关笔记标题 + 历史（超 20 条时旧轮次摘要压缩为一条）+ vision 图最多 3 张
- Produces: `chat-tab.ts` — 消息列表渲染（markdown 粗体/代码块最小渲染）、图片缩略图、输入框、发送→runAgent、流式追加、中断按钮

- [ ] **Step 1: 写失败测试** `store.test.ts`（内存 IndexedDB stub）：saveNote→getNotes(bvid,cid) 返回该条；不同 cid 不互串；deleteNote 后消失；markInterrupted 后 interrupted=true
- [ ] **Step 2: 写失败测试** `context.test.ts`：字幕段只含 sec±120s 内的行；历史 25 条时结果 ≤21 条（旧轮次被压缩为 1 条摘要）；4 张图只带 3 张
- [ ] **Step 3:** 实现 store/context/chat-tab，`npm test` PASS
- [ ] **Step 4: 手动验证**：对话提问"刚才讲的 X 是什么意思"，AI 回答引用了字幕内容（证明上下文组装生效）
- [ ] **Step 5:** commit `feat(ext): chat tab, note store, context assembly`

### Task 8: 截图（框选 + 裁剪 + 进上下文）

**Files:**
- Create: `extension/src/screenshot.ts`（SW：captureVisibleTab + 裁剪）
- Create: `extension/src/content/overlay.ts`（content：框选覆盖层）
- Test: `extension/test/crop.test.ts`

**Interfaces:**
- Consumes: Task 4 bus、Task 7 store
- Produces: `screenshot.ts` — `cropRect(fullImgDataUrl, rect: {x,y,w,h}, imgWidth, viewportWidth): Promise<string>`（纯几何：scale = imgWidth/viewportWidth；canvas 裁剪；输出 JPEG 0.8；宽 >1280 再降采样）；`captureAndCrop(rect): Promise<string>`（SW 流程：暂停视频消息→captureVisibleTab→cropRect→存 IndexedDB 返回 imageId）
- Produces: `overlay.ts` — Alt+S（chrome.commands→SW 转发 content）→ 暂停视频→SW 截图→覆盖层显示截图为底→鼠标框选→mouseup→回传 rect→SW 裁剪→bus 发 screenshot-done（带 imageId+当前 sec）→ panel 对话输入框上方出现缩略图

- [ ] **Step 1: 写失败测试** `crop.test.ts`：imgWidth=2560, viewportWidth=1280（dpr=2），rect={x:100,y:50,w:400,h:300} → 裁剪源坐标 {200,100,800,600}；缩放后宽≤1280；rect 超界 clamp 到图内
- [ ] **Step 2:** 实现 cropRect（纯函数，canvas 在测试环境用 node-canvas 不可用——改为纯坐标计算函数 + DOM canvas 执行分离，测试只测坐标）
- [ ] **Step 3:** 实现 overlay.ts 与 SW 截图流程；build 成功
- [ ] **Step 4: 手动验证**：B 站全屏播放→Alt+S→框选→缩略图出现在对话输入框上方→提问带图
- [ ] **Step 5:** commit `feat(ext): region screenshot into chat context`

### Task 9: AI 生成要点 + 理解题（生成优先流程）

**Files:**
- Create: `extension/src/panel/generate.ts`（要点骨架→用户填→AI 补全→题目）
- Modify: `extension/src/panel/subtitles-tab.ts`（"生成本章要点+题目"按钮接线）
- Test: `extension/test/generate.test.ts`

**Interfaces:**
- Consumes: Task 6 agent/tools、Task 7 store
- Produces: `generate.ts` — `extractSkeleton(lines: SubtitleLine[], settings): Promise<string[]>`（一次 AI 调用：从分P全量字幕提取 3-5 个要点标题，fenced JSON 解析，失败重试一次后报错）；`polishNotes(skeleton: string[], userDrafts: string[], lines, settings): Promise<{notes: string[]; quiz: {q,a}[]}>`（第二次调用：用户草稿可为空串=跳过）；保存为 kind:'ai-summary' 笔记 + Quiz（review 初始 due=now+1天）
- 流程 UI：点按钮→骨架列表（每项可编辑输入框）→"让 AI 补全"或"直接生成"→展示 AI 笔记+题目→用户编辑→保存

- [ ] **Step 1: 写失败测试** `generate.test.ts`：stub client 返回含 fenced JSON 的响应 → extractSkeleton 解析出标题数组；响应非法 JSON → 重试一次→再失败抛 ApiError"AI 返回格式异常"
- [ ] **Step 2:** 实现 generate.ts 与按钮接线，`npm test` PASS
- [ ] **Step 3: 手动验证**：真实视频生成要点+3 道题，保存后笔记 tab 可见
- [ ] **Step 4:** commit `feat(ext): AI outline generation with retrieval quiz`

### Task 10: 笔记 tab + 检索 + 复习模式（简化 SM-2）

**Files:**
- Create: `extension/src/spaced.ts`、`extension/src/panel/notes-tab.ts`、`extension/src/panel/review-tab.ts`、SW 内 alarm 调度
- Test: `extension/test/spaced.test.ts`

**Interfaces:**
- Consumes: Task 7 store
- Produces: `spaced.ts` — `initialReview(now: number): ReviewState`（due=now+1天, interval=1, ease=2.5, reps=0）；`applyReview(state: ReviewState, rating: 'good'|'fuzzy'|'forgot', now: number): ReviewState`（good: interval×ease 依次 1→3→7→15→30 封顶；fuzzy: ×1.2；forgot: 重置 1 天 reps=0；ease 下限 1.3）；`dueItems(items: {review: ReviewState}[], now): items[]`
- Produces: notes-tab — 按当前视频列笔记（kind 图标区分）、搜索框（标题/正文 substring）、点击笔记→seek 到 timeSec、删除；划词保存/字幕句保存/截图保存全部入口落笔记
- Produces: review-tab — 到期列表（跨视频）→ 逐条：先显示题目/要点标题→" revealed"展开原文→自评三按钮→applyReview 存回；SW alarms.everyMinute 检查 due 数→action badge
- 保存入口补全：字幕行 hover 出现"存为笔记"小按钮（subtitle-tab 内）；划词按钮（content overlay）发 save-selection

- [ ] **Step 1: 写失败测试** `spaced.test.ts`：固定 now=2027-01-01：initial→due=01-02；good×4 次 interval 序列 1→3→7→15（注意 1×2.5=2.5 取整规则：先 ×ease 再 round，封顶 30）；forgot 后 interval=1 reps=0；fuzzy 1→1.2→round=1（验证取整不早进位：1.2 round 为 1，第二档从 1 起——若产品想要 1→2 需 ceil，测试钉住 round 行为）；跨年 12-31 + 15 天 = 01-15 正确
- [ ] **Step 2:** 实现 spaced.ts 三函数，`npm test` PASS
- [ ] **Step 3:** 实现 notes-tab、review-tab、alarm badge、三个保存入口；build 成功
- [ ] **Step 4: 手动验证**：存三条笔记→复习 tab 看到到期→答题→自评→badge 数字变化
- [ ] **Step 5:** commit `feat(ext): notes tab, search, spaced-repetition review`

### Task 11: 打磨 + README + 端到端验证

**Files:**
- Modify: `README.md`（加扩展章节）或 `extension/README.md`
- Create: `extension/dist` 构建产物说明、图标文件（PNG 16/48/128，简单生成）

- [ ] **Step 1:** 错误态全覆盖检查：未登录 B 站、无字幕、API key 未配、429、截图失败（DRM 页）、IndexedDB 写失败——每种有中文可操作提示
- [ ] **Step 2:** 图标生成（16/48/128 PNG）+ manifest 接线
- [ ] **Step 3:** README 扩展章节：加载步骤、API 配置示例（五个模板）、快捷键表、数据存储位置说明、常见问题
- [ ] **Step 4: 端到端**：真实 B 站课程视频完整走一遍：字幕流→跳转→截图→提问→生成要点题目→保存笔记→复习
- [ ] **Step 5:** `npm test` 全绿 + commit `feat(ext): polish, icons, docs; e2e verified`

## 计划外（明确记录）

- 上架 Chrome 商店（个人使用，加载已解压即可）
- 多站点字幕 adapter（架构预留 interface，第一版只做 B 站）
- 云同步/导出 markdown（笔记在 IndexedDB，未来可加导出按钮）
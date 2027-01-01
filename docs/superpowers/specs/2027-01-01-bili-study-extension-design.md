# 学习助手 Chrome 扩展（bili-study）设计文档

日期：2027-01-01 · 状态：待用户批准

## 意图与背景

用户用 B 站长视频课程学习，已验证可用 bili-sub（Rust CLI）下载 AI 字幕喂给大模型。
现要一个 Chrome 扩展，把"看视频 → 截屏 → 记笔记 → 问 AI → 整理笔记"做成一边学习闭环。

用户明确同意加入认知科学增强的三件套（检索练习、间隔重复、生成优先），
理由：纯被动输入（看、记、读 AI 总结）留存率差，提取练习是证据最强的学习机制。

## 目标

1. **字幕定位**：侧边栏显示当前 B 站视频字幕流，点字幕跳视频时间点；当前句高亮跟随
2. **截图**：Alt+S → 自动暂停视频 → captureVisibleTab 截全屏 → 页面覆盖框选 → 松开鼠标裁剪。截图转 JPEG（~0.8 质量）降采样到 1280px 宽后进 vision 上下文与存储。坐标按捕获图宽/innerWidth 换算（captureVisibleTab 是设备像素，框选是 CSS 像素）
3. **笔记**：保存字幕句/截图/自选文字为笔记，自动带时间戳、视频链接、分P信息；可按视频/关键词检索
4. **问 AI**：对话带上下文（当前字幕段 + 截图 + 相关笔记 + 视频元信息），BYOK 直连 API
5. **AI 辅助笔记**：按章节生成要点笔记 + **3-5 道理解题**（先答后看解析）
6. **复习模式**：笔记/题目按间隔重复调度（简化 SM-2：1/3/7/15 天），先回忆后展开
7. **生成优先**：笔记生成采用"你先写要点 → AI 补全纠错"流程，可跳过

## 非目标

- 不做通用浏览器 agent（不自动操作页面、不跨站执行任务）——只做 B 站学习场景
- 不做多用户/云同步/账号系统——笔记只存本机
- 不下载视频/音频——只取字幕文本
- 第一版不支持 B 站之外的站点字幕（架构预留 site adapter 接口）

## 约束

- Chrome MV3（Manifest V3），Chrome 138+；Node 24 构建环境已就绪
- **零外部运行时依赖**：不引入 PI SDK、不用框架，原生 TS + 少量 vendored 库
- API 密钥只存 `chrome.storage.local`，绝不上传任何第三方（除用户配置的 API endpoint）
- 字幕获取复用 bili-sub 已验证的链路（nav → WBI 签名 → player/wbi/v2 → 字幕 CDN），
  TS 重写；B 站接口需登录态，扩展直接复用浏览器里已有的 B 站 cookie（同域 fetch 自动带）
- 权限（个人使用，一次授足）：`host_permissions: ["*://*.bilibili.com/*", "*://*.hdslb.com/*", "<all_urls>"]`
  + `permissions: ["sidePanel","storage","tabs","alarms","commands"]`。
  说明：SW 跨源 fetch 与 SESSDATA cookie 附带都依赖目标域 host permission（"同域自动带 cookie"不成立）；
  BYOK 任意 endpoint 无法穷举，故 <all_urls>；captureVisibleTab 由 host permission 覆盖，不依赖手势。
  content script 注入由 content_scripts.matches 声明。
  （备选未选：optional_permissions 逐项申请——个人使用不值得多一层安装摩擦）
- 所有数据本机存储：`chrome.storage.local`（设置、笔记索引）+ IndexedDB（笔记正文、截图 blob）

## 方案（已选定）

**方案 A：纯 TypeScript MV3 扩展，自写轻量 agent 循环。**
- 备选 B（接 PI agent SDK）被否：alpha 外部依赖、面向编码场景、调试穿透深；参考其思想即可
- 备选 C（扩展 + 本地 companion 进程）被否：多一个常驻依赖，破坏"拖进 Chrome 即用"

## 架构

```
┌─ Side Panel（主 UI：字幕流 / 对话 / 笔记 / 复习 四个 tab）
│    React 不引入——原生 TS + 轻量 h() 渲染函数（预估 <800 行 UI 代码）
├─ Background Service Worker
│    · API 调用代理（流式转发、重试、key 管理）
│    · captureVisibleTab 截图
│    · 复习调度器（alarm API 触发到期提醒 badge）
│    · B 站字幕请求（WBI 签名移植自 bili-sub，已验证算法）
├─ Content Script（bilibili.com 注入）
│    · 字幕流面板数据源：监听 <video> 时间 → 高亮当前句
│    · 字幕点击 → video.currentTime = t
│    · 截图框选覆盖层（快捷键触发）
│    · 页面文字选择 → "保存为笔记"浮动按钮
└─ 存储
     · chrome.storage.local：设置（endpoint/key/model）、笔记元数据索引
     · IndexedDB：笔记正文、截图 blob、对话历史
     · **写入拓扑**：一切 IndexedDB 写经 SW（存储 hub）；content script 只上报事件
       （timeupdate、选区、划词），面板只读 + 订阅变更。content script 的 IndexedDB
       是页面 origin，写不进扩展的库，必须中转。
```

Agent 循环（background SW 内，~300 行）：
组装 system prompt（学习助手人设 + 当前上下文摘要）→ 流式调 API →
若响应含工具调用（save_note / search_notes / get_subtitle_range / create_quiz）→
执行后把结果追加回对话再调一轮 → 纯文本响应流给 UI。
工具集小而封闭（4 个），不做任意代码执行。

**循环归属与中断语义（builder check 裁定）**：循环留 SW，Side Panel 经
`runtime.connect` 长连接 port 接收逐 token 增量（一次性 sendMessage 无法流式）。
SW 被回收风险用 panel port 心跳保活缓解；assistant 消息**增量写 IndexedDB**，
关面板不丢已生成内容，重开面板续读；SW 真被杀且 port 断 → 该轮标记为中断，可手动重发。
字幕缓存也放 SW 内存 + IndexedDB 落盘（get_subtitle_range 工具需要 SW 内可达）。

**工具调用降级**：部分端点（Ollama 本地模型等）不支持 tools 参数或流式 tool_calls。
调用失败（400/无 tool_calls 返回）→ 回退纯文本模式 + 面板提示"当前模型不支持工具，
已切换纯对话"。预置模板标注各 provider 的 tools 支持情况。

## 核心数据模型

```ts
Note {
  id: string; videoTitle: string;
  kind: 'subtitle' | 'screenshot' | 'text' | 'ai-summary';
  bvid: string; cid: number;  // 身份 = bvid+cid（多 P 各自独立）
  timeSec?: number;          // 字幕/截图对应的视频时间点
  text: string;              // 笔记正文（markdown）
  screenshotId?: string;     // IndexedDB blob 引用
  source: 'user' | 'ai';     // 用户自己写的还是 AI 生成的
  createdAt: number;
  // 间隔重复字段
  review: { due: number; interval: number; ease: number; reps: number };
}
Quiz { id; noteId; videoBvid; questions: {q: string; a: string}[]; createdAt; review: {...} }
ChatMessage { id; role; content; images?: string[]; noteRefs?: string[]; ts }
```

## 界面草图（Side Panel，4 个 tab）

```
┌────────────────────────────┐
│ [字幕] [对话] [笔记] [复习] │
├────────────────────────────┤
│ 字幕 tab（看视频时）:        │
│  [00:10] 同学们大家好   ▶  │
│  [00:11] 很高兴为大家讲解  │ ← 当前句高亮
│  [00:15] 玩转机器学习…     │
│  ⬇ 生成本章要点+题目       │
├────────────────────────────┤
│ 对话 tab:                   │
│  🖼 截图×2  📄 引用笔记×1   │
│  [输入框........] [发送]    │
└────────────────────────────┘
快捷键: Alt+S 截图框选 / Alt+N 保存当前句为笔记（chrome.commands，浏览器级；
        预留 Ctrl+Shift+S / Ctrl+Shift+N 备选防中文输入法抢占）
打开方式: setPanelBehavior({openPanelOnActionClick:true})，不设 default_popup；
          manifest 保留 "action" 键（复习 badge 需要 chrome.action 存在）
```

## 复习模式（简化 SM-2）

- 每条笔记/题目有 `review.due` 时间戳；到期的在复习 tab 列出，badge 显示数量
- 复习流程：先显示题目/要点标题 → 用户自己回忆或作答 → 展开原文对照 →
  自评"记得/模糊/忘了" → 更新 interval（记得 ×ease，模糊 ×1.2，忘了重置 1 天）
- 初始间隔：1、3、7、15 天

## "本章"的定义与上下文预算

- **"本章" = 当前分P（bvid+cid）**。B 站没有章节实体，分P 是天然单位；用户也可在面板
  里选时间段（起始句→结束句）缩小范围。
- **上下文预算**：字幕全量优先（单 P 通常 <2 万 token）；对话历史超限时对旧轮次做
  摘要压缩；vision 图最多带 3 张（超出提示用户清理）。token 数用本地估算（字符/4）。

## 生成优先流程（AI 辅助笔记）

1. 用户点"生成本章要点" → 面板先出一个空要点骨架（3-5 个待填标题，AI 从字幕提取）
2. 用户对着骨架先自己填一两句（可跳过，跳过后 AI 直接生成）
3. AI 补全 + 纠错 + 生成理解题 → 用户编辑后保存为笔记

## API 配置（BYOK）

- 设置页：endpoint URL（默认 OpenAI 兼容 `/v1/chat/completions`）、API key、模型名
- 预置模板：OpenAI / DeepSeek / 通义千问 / OpenRouter / 本地 Ollama（`http://localhost:11434/v1`）
- 流式（SSE）解析在 background 完成，逐 token 转发给 Side Panel
- 支持 vision 的模型才发截图；设置里标记当前模型是否支持图片

## 错误处理

- 字幕请求失败（风控/未登录）：面板显示明确原因与 bili-sub README 同款指引
- API 错误：401 提示检查 key；429 显示重试倒计时；网络错误可手动重发
- 截图失败（受 DRM 保护页面）：提示该页面无法截图

## 构建与分发

- 仓库内新目录 `extension/`（与 Rust CLI 并存，同一 repo 双子项目）
- `npm run build` → `extension/dist/`，chrome://extensions 加载已解压扩展
- 不上 Chrome 商店（个人使用），README 写清加载步骤
- 许可：沿用 MIT

## 自主决策记录（非用户指定）

- UI 用原生 TS 不用 React：MV3 侧边栏 + 四个 tab 的复杂度不值得引入框架运行时
- 复习算法用简化 SM-2 固定档位（1/3/7/15 天起步）而非完整 SM-2：个人学习场景够用，可调
- 笔记存 IndexedDB 而非 storage.local：截图 blob 和大文本会超 storage.local 配额（10MB）
- 对话历史按视频分组存，不跨视频混上下文：学习场景每次看一个视频，避免上下文污染
- **上下文身份 = 激活 tab 的当前 bvid+cid**（builder check 裁定）：笔记/对话/字幕全部
  按 bvid+cid 键控；B 站是 SPA，监听 URL 变化与 video 元素属性重推导；面板跟随激活 tab，
  切 tab 即切上下文
- WBI 签名从 Rust 移植到 TS：算法已用真实接口验证（md5(query+mixin)），移植成本低

## 留给实现者的决定

- h() 渲染函数的具体形态、CSS 方案（注入 shadow DOM 样式隔离 B 站页面）
- IndexedDB schema 版本策略
- 字幕轮询 vs MutationObserver 监听 video 元素的取舍
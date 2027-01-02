# 更新日志（中文）

## 0.7.2 (2027-01-02)

### 亮点
- **P2 性能调优**：自动更新检查延迟到启动后 10 秒；SQLite 增加 `cache_size`/`mmap_size` PRAGMA；图片纹理缓存预算改为按窗口分辨率折算（64–288 MB，替代固定 192 MB）。
- **英文词典懒加载**：拼写检查词典改为进入编辑器视图时才加载，节省启动 CPU 与常驻内存。
- **更新源修正**：应用内更新器改为检查本 fork（`hy1174593347/Krono`）的 Release，不再指向上游。
- **README 更新**：徽章与下载链接指向本 fork；新增 fork 说明及思维导图集成来源（wang5333/ramo）说明。

## 0.6.0 (2026-12-15)

### 亮点
- **A/V 制作工作台与无损分镜 ↔ Markdown 同步（Wave 4.2）**：新增镜头列表（Shot List）工作流、带 SHA-256 冲突防护与草稿保护的双向无损 Markdown 同步、upsert 失败时的索引恢复，以及 `krono-core` 中的纯净 Markdown 投影内核。
- **UI 大改版、表面样式与视觉打磨（Wave 4.1 + Phase 1A）**：引入几何 `K` 标志、4 种表面预设（Liquid Glass、Chronos、Ink、Warm Paper）、统一的玻璃壁纸与遮罩、提升文字对比度、修复 egui 滚动边缘渐隐裁切、对齐侧栏行、更新外观预览，并打磨设置页与浮动选区工具栏。
- **审计加固、144Hz 性能与同步韧性（Wave 0–?）**：加固存储、加密与 GitHub 同步的边界情况，改进帧节奏与 UI 响应，刷新 `README`、`ARCHITECTURE` 与 MCP 文档。

## 0.5.1 (2026-12-07)

### 修复
- **安全的文件夹层级与日记保护**：禁用文件夹拖拽嵌套（拖拽现在只在同级间排序），保护系统 `daily` 文件夹及其子项不被移动或作为目标，并新增右键**移动到…**子菜单（嵌套文件夹含**知识库根目录**选项）。
- **Linux 打包**：更新发布工作流中 `appimagetool` 1.9.1 的 SHA-256 校验和。

## 0.5.0 (2026-12-06)

### 亮点
- **无缝 Obsidian 风格自动保存**：笔记、分屏、集合、画布、分镜与英语词卡的本地自动保存全面无条件化；新增窗口失焦（`Alt+Tab`）与关闭时落盘，同时保留 `external_conflict`（C-07）保护；保留静默 `Ctrl+S`；移除手动保存按钮、脏点标记与自动保存开关；为 `EnglishVocab` 建立 `blob_sha` 索引，同步后左下角 GitHub 同步指示灯变绿。
- **新工作区与外观**：新增英语学习中心（词卡包、SRS 练习模式、侧栏集成）、分镜/AV 脚本工作区、12 套主题 + 8 种强调色预设 + WebP 背景画廊、浮动笔记窗口、画布分屏视图、MRU `Ctrl+Tab` 切换器，以及带两级 LOD 与分组边的 Canvas FigCraft HUD。
- **安全与可靠性**：`external_conflict` 自动保存/落盘防护、加密冲突副本、Windows `MoveFileExW` 在 `AccessDenied`/`SharingViolation` 下重试、Ed25519 发布签名校验、TMDB 密钥脱敏、`krono-mcp` 原子/限界加固、`deny.toml` 与依赖更新。
- **性能**：消除 GitHub 同步期间的整库/blob 内存缓冲（流式 + 截断树遍历 + blob 去重）、侧栏/画廊/词卡/历史/看板/表格虚拟化渲染、O(1) 画布节点查找、UI 线程之外的 PDF/HTML/MD 导出、拼写词典懒加载、事件驱动托盘处理与有界缓存。
- **架构与质量**：模块化拆分 `KronoApp` 子状态、`app/frame/*`、`ui/markdown_editor/*`、`ui/markdown_preview/*`、`ui/sidebar/*`、`ui/collection_gallery/*` 与按领域划分的 `UiAction` 枚举；知识库可见性规则集中到 `krono-core`；优化 CI 工作流；**400** 个工作区测试通过（`krono-core` 140、`krono-desktop` 244、`krono-mcp` 16），`clippy` **0** 警告。

## 0.4.1 (2026-12-04)

### 亮点
- **帧时间热路径**：光标字节偏移改为通过分段映射解析，不再每帧扫描整个文档（256 KB 表格密集笔记上 `144 µs → 0.55 µs`，`254` 个工作区测试）。新增测试遍历每个光标位置并与全量扫描结果比对。
- **更小的 CI 缓存**：移除 `cargo test` 之后重复的 `cargo check` 步骤（测试构建已编译整个工作区），并在 CI 上关闭增量编译（它只会膨胀缓存的 `target` 目录）。
- 0.4.0 的分块单遍字符偏移优化（每帧 `2 757 µs → 19 µs`）随本版本二进制一并发布。

## 0.4.0 (2026-12-04)

### 亮点
- **整篇笔记选择、复制与剪切**：`Ctrl+A` 选中整篇笔记且不再把光标甩到末尾；`Ctrl+C` 复制原始 Markdown（表格保持 `| – |`、图片保持 `![]()`，不再被当作部件跳过）；`Ctrl+X` 将整篇剪切到剪贴板并建立 `Ctrl+Z` 恢复点。选中文档以浅色底色标记；删除块不再移动光标。
- **侧栏直接导出**：右键笔记 → **导出为 PDF** / **导出为 Markdown**，打开的笔记使用实时缓冲区、否则读磁盘文件，原子写入并弹出路径提示。
- **块删除清理**：删除笔记中最后一个表格/图片时连同其 `\n\n` 分隔符一起移除，不再留下多余空行。
- **性能**：PDF 导出将内嵌照片降采样到约 150 dpi 并直接解码 JPEG 到缩小尺寸（单张 12 Mpx 照片 `251 ms / 2071 KB → 约 141 ms / 514 KB`；JPEG 解码 `93 ms → 38 ms`）；`MarkDirty` 在标记缺失时跳过大纲/看板重扫（256 KB 笔记每次按键 `606 µs → 约 0`）；每块字符偏移单遍计算而非逐块计算（256 KB 笔记每帧 `2 757 µs → 19 µs`）。仅供测试的 `perf_probe` 工具保证这些数字可复现（`cargo test --release -p krono-desktop perf_probe -- --ignored --nocapture`）。

## 0.3.6 (2026-12-03)

### 亮点
- **编辑器与预览打磨**：新增 `Ctrl+F` 笔记内查找（预览高亮按面板作用域）、小地图重叠修复、分块 `Ctrl+Z` 撤销、Escape 优先级顺序、灯箱加载状态、拼写弹窗位置钳制、实时表格撤销防抖与模态框自动聚焦。
- **存储、同步与数据完整性**：加固 `.trash` 软删除与原子写入（`fsync` / `MoveFileExW`）、GitHub 同步对本地编辑竞争与脏文档的防护、分屏面板同步、文件夹删除确认，YAML frontmatter 升级为无损保留（注释与嵌套块）。
- **集合、画布、图谱与 UI**：修复小数输入、看板筛选、TMDB 搜索竞争、画布单选与 `Ctrl+F`、图谱拖拽、可点击的检查器大纲、侧栏抽屉固定、标签滚动、俄语存储复数形式与知识库地图布局。
- **性能与依赖**：`VaultWatcher` 切换为事件驱动 `notify`（180 ms 防抖 + 60 s 兜底扫描）、混合睡眠+自旋帧节奏、`rusqlite` 升级到 `0.43`、`url` 升级到 `2.5.9`、`printpdf` 从 `0.7` 迁移到 `0.13`，CI 增加 `fmt` / `clippy` / `cargo-audit` 检查（`249` 个工作区测试通过）。

## 0.3.5 (2026-12-02)

### 亮点
- **系统剪贴板与外部链接修复（`eframe 0.37`）**：启用 `eframe` 的 `"clipboard"` 与 `"links"` 特性，系统 `Ctrl+C` / `Ctrl+X` / `Ctrl+V` 与外部 URL 点击在 Windows、Linux、macOS 上稳定工作。
- **编辑模式内嵌实时图片**：本地 Markdown 图片（`![alt](assets/...)`）与嵌入（`![[assets/...]]`）现在直接在编辑模式内渲染，异步加载、图片前后/之间可编辑文本、点击打开灯箱、`</> MD` 原文切换、一键删除，并即时处理 `egui::Event::PasteImage`（`Ctrl+V`）。

## 0.3.4 (2026-12-02)

### 亮点
- **安全与可靠性**：加固 `.md.enc` 处理（不经 `.trash/` 直接清除、锁库前自动保存、安全的后台同步/重载、fail-closed 的 SHA-256 更新器）、`Argon2id` 会话密钥缓存、可靠的 `krono-mcp` 搜索/追加、GitHub 同步检查点与 `VaultWatcher` 防护。
- **144 / 240+ FPS 性能引擎**：`FrameRateMode`（`AutoVsync` / `Hz144` / `Hz240` / `Uncapped`）带反应式 `0% CPU` 空闲节奏器、与 `dt` 无关的图谱物理、`Arc<Galley>` 与 Markdown AST/高亮 LRU 缓存、细粒度 `DirtyCaches`、虚拟化表格/任务、异步图片解码与 `192 MB` VRAM LRU 预算。
- **UX 2.0 与实时的表格**：`[[Wikilink]]` 悬停预览弹窗（兼容 `.md.enc`）、双栏命令面板 2.0（`@` 标题、`>` 命令、`+ ` 快速任务、`Ctrl+Enter` 分屏、`Shift+Enter` 新建笔记）、浮动选区小工具栏、`Alt+↑/↓` 移动行、阅读模式标题折叠（`H1–H3`）、可交互文件夹面包屑、拖拽到分屏视图与画布、画布水平/垂直分布、图谱视图文件夹过滤与平滑透明度衰减，以及实时表格改进（表格前后可编辑文本槽、一键删除、即时渲染）。
- **代码健康度**：`cargo clippy --workspace --all-targets -- -D warnings` 零警告，模块化 `ui/settings/`、`ui/canvas/` 与 `ui/collection/`，`231` 个工作区测试通过。

## 0.3.3 (2026-12-01)

### 亮点
- **egui / eframe 0.37 迁移**：桌面 UI 引擎从 `0.29` 升级到 `0.37`，采用新的 `skrifa` + `vello_cpu` 文字渲染器，更新 `Panel`/`Popup`/`CornerRadius`/`ScrollSource` API，高 DPI 渲染更干净。
- **统一 Liquid Glass UI**：侧栏、自定义标题栏、顶栏、检查器、主工作区背景、卡片与模态框贯通的屏幕空间磨砂玻璃，单一 Liquid Glass 开关 + 实时模糊半径滑杆与 4 槽 GPU 纹理缓存（零帧延迟）。
- **全新侧栏与导航**：干净的等距主图标停靠区（移除重复的设置齿轮）、全宽主题自适应 `+ 新建`（`Ctrl+N`）按钮、媒体库与语言学习的独立 `空间` 分区，点击笔记图标打开干净的开始/空白页。
- **可视化 README**：英文 `README.md` 换上全新的 `egui 0.37` Chronos 与 Paper 截图。

## 0.3.1 (2026-11-22)

### 亮点
- **媒体库 2.0**：紧凑的两行头部、Spotlight 风格添加弹窗（影视用 TMDB + 书籍用 OpenLibrary + 手动输入）、查重、带海报与自适应字段的双栏卡片视图、随机推荐"来一个"。
- **独立浮动记事本**：独立于 Krono 主窗口之外、置顶于所有窗口之上的 always-on-top 视口，可拖动标题栏，全局快捷键（`Ctrl+Shift+Space`，带兜底）。
- **设置 2.0 与自定义快捷键**：3 个逻辑分组的设置、设置项实时搜索（俄/英）、可自定义热键并带冲突检测与高亮。
- **UX 与导航**：UI 状态持久化到 `.krono/ui_state.json`、任务视图按截止日排序（`✖ YYYY-MM-DD`）、侧栏循环/自动滚动、按领域自动聚焦的导航（`Ctrl+Tab`、`Ctrl+1..9`、`Alt+1..3`，切换标签页/文档/画廊）。
- **编辑器、性能与发布自动化**：修复编辑器中大段文本选择与自动滚动、优化 SQLite FTS5 与图谱（空间哈希网格）、从 Git 标签自动确定应用版本（`KRONO_APP_VERSION`）。

## 0.2.0-beta.1 (2026-11-20)

Krono 首个公开跨平台 beta（`Windows`、`Linux`、`macOS Apple Silicon`、`macOS Intel`）。

### 亮点
- **Markdown 知识库与索引**：本地优先的 `.md` 存储，无损 YAML frontmatter（`order`、`pinned`、`status`、`tags`）、重命名时自动改写 `[[wikilink]]`、软删除到 `.trash/`、自愈的 SQLite FTS5 索引。
- **交互式 Markdown 编辑器**：编辑/分屏/阅读模式、斜杠（`/`）块菜单、自定义片段、`[[wikilink]]` 自动补全、选区包裹、行内任务截止日/优先级徽章（`@YYYY-MM-DD`、`@today`、`!high`/`!med`/`!low`），以及一键发送/移动任务到看板。
- **导航历史与快捷标签**：`后退`/`前进`（`Alt+←` / `Alt+→`）与可关闭的最近标签栏。
- **内置看板、自定义集合与表格**：拖拽排序带流畅的槽位与落位动画、自定义字段、智能筛选（逾期/今天/本周/标签/选项）与保存的集合视图。
- **知识图谱、无限画布与知识库总览地图**：力导向局部与全局图谱、无限画布（卡片、笔记、图片选择器/Ctrl+V、分组、样式箭头、框选多选、智能对齐参考线、小地图、Markdown 导出），以及按文件夹分组的总览地图。
- **日记层级与附件审计**：年/月日记与日记看板组织（`daily/YYYY/MM`、`daily/boards/YYYY/MM`）、月历部件、"设置 → 存储"下的孤儿附件扫描与清理，以及可选的三方私有 GitHub 同步。

---

# Changelog (English)


## 0.7.2 (2027-01-02)

### Highlights
- **P2 performance tuning**: deferred the automatic update check to 10 s after startup, added SQLite `cache_size`/`mmap_size` PRAGMAs, and made the image texture cache budget adapt to window resolution (64–288 MB instead of a fixed 192 MB).
- **Lazy English dictionary**: the spell-check dictionary now loads only when the editor view is opened, saving startup CPU and resident memory.
- **Update source fix**: the in-app updater now checks releases of `hy1174593347/Krono` (this fork) instead of upstream.
- **README updates**: badges and download links point to this fork; added fork and integrated-mind-map (wang5333/ramo) notes.

## 0.6.0 (2026-12-15)

### Highlights
- **A/V Production Studio & Lossless Storyboard ↔ Markdown Sync (Wave 4.2)**: added the Shot List workflow, two-way lossless Markdown synchronization with SHA-256 conflict guards and draft protection, index recovery on upsert failures, and the clean-Markdown projection core in `krono-core`.
- **UI Overhaul, Surface Styles & Visual Polish (Wave 4.1 + Phase 1A)**: introduced the geometric `K` logo, 4 surface presets (Liquid Glass, Chronos, Ink, Warm Paper), unified glass wallpaper & scrims, raised text contrast, disabled egui scroll-edge fade clipping, aligned sidebar rows, updated Appearance previews, and refined Settings & floating selection toolbar.
- **Audit Hardening, 144Hz Performance & Sync Resilience (Waves 0–3)**: hardened storage, encryption, and GitHub Sync edge cases, improved frame-pacing and UI responsiveness, and refreshed `README`, `ARCHITECTURE`, and MCP documentation.

## 0.5.1 (2026-12-07)

### Fixes
- **Safe folder hierarchy & Diary protection**: disabled drag-and-drop nesting of folders into other folders (drag-and-drop now only reorders sibling folders), protected the system `daily` folder and its children from being moved or targeted, and added a right-click **Move to…** submenu (including **Vault root** for nested folders).
- **Linux packaging**: updated `appimagetool` 1.9.1 SHA-256 checksum in the release workflow.

## 0.5.0 (2026-12-06)

### Highlights
- **Seamless Obsidian-style auto-save**: made local auto-save unconditional across Notes, Split, Collection, Canvas, Storyboard, and English vocab, added window focus-loss (`Alt+Tab`) and close flush while preserving `external_conflict` (`C-07`) protection, kept silent `Ctrl+S`, removed manual Save buttons, dirty dots, and the auto-save toggle, and indexed `EnglishVocab` `blob_sha` so the bottom-left GitHub Sync indicator turns green after sync.
- **New workspaces & appearance**: added the English Learning Hub (vocab packs, SRS practice modes, sidebar integration), Storyboard / A-V Script workspace, 12 themes + 8 accent presets + WebP background gallery, floating note window, canvas split view, MRU `Ctrl+Tab` switcher, and Canvas FigCraft HUD with two-level LOD and group edges.
- **Security & reliability**: guarded `external_conflict` autosave/flush, encrypted conflict copies, added Windows `MoveFileExW` retries on `AccessDenied`/`SharingViolation`, Ed25519 release signature verification, TMDB secret redaction, `krono-mcp` atomic/bounded hardening, `deny.toml`, and dependency updates.
- **Performance**: eliminated full-vault/blob RAM buffering during GitHub Sync (streaming + truncated tree traversal + blob deduplication), virtualized sidebar/gallery/vocab/history/board/table rendering, added O(1) Canvas node lookup, off-UI-thread PDF/HTML/MD export, lazy spellcheck dictionary loading, event-driven tray handling, and bounded caches.
- **Architecture & quality**: modularized `KronoApp` sub-states, `app/frame/*`, `ui/markdown_editor/*`, `ui/markdown_preview/*`, `ui/sidebar/*`, `ui/collection_gallery/*`, and per-domain `UiAction` enums; centralized vault visibility rules in `krono-core`; optimized CI workflows; **400** passing workspace tests (`140` `krono-core`, `244` `krono-desktop`, `16` `krono-mcp`) and **0** `clippy` warnings.

## 0.4.1 (2026-12-04)

### Highlights
- **Frame-time hot path**: the caret's byte offset is now resolved through the segment map instead of scanning the whole document every frame (`144 µs → 0.55 µs` on a 256 KB table-heavy note, `254` workspace tests). A test walks every caret position and matches the result against a full scan.
- **Smaller CI cache**: dropped the `cargo check` step that ran after `cargo test` (the test build already compiles the workspace) and disabled incremental compilation on CI, which only inflates the cached `target` directory there.
- 0.4.0's single-pass per-chunk char offsets (`2 757 µs → 19 µs` per frame) ship in this release's binaries as well.

## 0.4.0 (2026-12-04)

### Highlights
- **Whole-note selection, copy & cut**: `Ctrl+A` now selects the entire note without yanking the caret to the bottom, `Ctrl+C` copies its raw Markdown (tables as `| … |` and photos as `![]()` instead of being skipped as widgets), and `Ctrl+X` cuts the whole note into the clipboard with a `Ctrl+Z` restore point. A light tint marks the active document selection; deleting a block no longer moves the caret.
- **Export straight from the sidebar**: right-click a note → **Export to PDF…** / **Export to Markdown…**, using the live buffer for the open note or the file on disk otherwise, atomic writes and a path toast.
- **Block removal cleanup**: deleting the last table/image in a note takes its `\n\n` separator with it instead of leaving stray blank lines at the end.
- **Performance**: PDF export downscales embedded photos to ~150 dpi and decodes JPEGs straight into the reduced size (`251 ms / 2071 KB → ~141 ms / 514 KB` for one 12 Mpx photo; JPEG decode `93 ms → 38 ms`), `MarkDirty` skips the outline/board rescans when their markers are absent (`606 µs → ~0` per keystroke on a 256 KB note), and per-chunk char offsets are computed in a single pass instead of once per chunk (`2 757 µs → 19 µs` per frame on a 256 KB note). A test-only `perf_probe` harness keeps these numbers reproducible (`cargo test --release -p krono-desktop perf_probe -- --ignored --nocapture`).

## 0.3.6 (2026-12-03)

### Highlights
- **Editor & Preview Polish**: added `Ctrl+F` find-in-note with pane-scoped preview highlights, minimap overlap fixes, chunked `Ctrl+Z` undo, Escape priority order, lightbox loading state, spellcheck popup clamping, debounced live-table undo, and modal autofocus.
- **Storage, Sync & Data Integrity**: hardened `.trash` soft-delete and atomic writes (`fsync` / `MoveFileExW`), guarded GitHub Sync against local edit races and dirty docs, synced split panes, added folder delete confirmation, and upgraded YAML frontmatter to lossless preservation (comments & nested blocks).
- **Collections, Canvas, Graph & UI**: fixed decimal input, board filters, TMDB search race, Canvas single-select and `Ctrl+F`, graph dragging, clickable inspector outline, sidebar drawer pins, tab scrolling, RU storage plurals, and vault map layout.
- **Performance & Dependencies**: switched `VaultWatcher` to event-driven `notify` (180 ms debounce + 60 s fallback), added hybrid sleep+spin frame pacing, upgraded `rusqlite` to `0.43`, `url` to `2.5.9`, migrated `printpdf` `0.7 -> 0.13`, and added CI `fmt` / `clippy` / `cargo-audit` checks (`249` passing workspace tests).

## 0.3.5 (2026-12-02)

### Highlights
- **OS Clipboard & External Links Fix (`eframe 0.37`)**: enabled `eframe` `"clipboard"` and `"links"` features so system `Ctrl+C` / `Ctrl+X` / `Ctrl+V` copy/cut/paste and clicking external URLs work reliably across Windows, Linux, and macOS.
- **Inline Live Images in Edit Mode**: local Markdown images (`![alt](assets/...)`) and embeds (`![[assets/...]]`) now render inline directly inside Edit mode with async loading, editable text before/between/after images, click-to-lightbox, `</> MD` raw toggle, 1-click Delete, and immediate `egui::Event::PasteImage` (`Ctrl+V`) handling.

## 0.3.4 (2026-12-02)

### Highlights
- **Security & Reliability**: hardened `.md.enc` handling (direct purge without `.trash/` copy, auto-save before vault lock, safe background sync/reload, fail-closed SHA-256 updater), `Argon2id` session key caching, reliable `krono-mcp` search/append, GitHub Sync checkpoints, and `VaultWatcher` guards.
- **144 / 240+ FPS Performance Engine**: `FrameRateMode` (`AutoVsync` / `Hz144` / `Hz240` / `Uncapped`) with reactive `0% CPU` idle pacer, `dt`-independent Graph physics, `Arc<Galley>` & Markdown AST/highlight LRU caching, granular `DirtyCaches`, virtualized tables/tasks, and async image decoding with a `192 MB` VRAM LRU budget.
- **UX 2.0 & Live Tables**: `[[Wikilink]]` Hover Peek popover (`.md.enc`-safe), two-column Command Palette 2.0 (`@` headings, `>` commands, `+ ` quick task, `Ctrl+Enter` Split View, `Shift+Enter` create note), floating selection mini-toolbar, `Alt+↑/↓` line move, Read-mode heading folding (`H1–H3`), interactive folder breadcrumbs, Drag-and-Drop to Split View & Canvas, Canvas Distribute H/V, Graph View folder filter & smooth alpha-dimming, and Live Table improvements (editable text slots before/after tables, 1-click delete, instant rendering).
- **Code Health**: zero `cargo clippy --workspace --all-targets -- -D warnings` warnings, modular `ui/settings/`, `ui/canvas/`, and `ui/collection/` packages, and `231` passing workspace tests.

## 0.3.3 (2026-12-01)

### Highlights
- **egui / eframe 0.37 Migration**: upgraded the desktop UI engine from `0.29` to `0.37` with the new `skrifa` + `vello_cpu` text renderer, updated `Panel`/`Popup`/`CornerRadius`/`ScrollSource` APIs, and cleaner high-DPI rendering.
- **Unified Liquid Glass UI**: seamless screen-space frosted glass across the sidebar, custom titlebar, topbar, inspector, main workspace background, cards, and modals, with a single Liquid Glass toggle + real-time blur-radius slider and 4-slot GPU texture caching (zero frame lag).
- **Refreshed Sidebar & Navigation**: clean evenly-spaced primary icon dock (removed duplicate settings gear), full-width theme-adaptive `+ Create` (`Ctrl+N`) CTA button, dedicated `Spaces` section for Media Library and Language study, and clicking the Notes icon opens the clean Start / Empty page.
- **Visual README**: updated English `README.md` with fresh `egui 0.37` Chronos & Paper screenshots.

## 0.3.1 (2026-11-22)

### Highlights
- **Media Library 2.0**: компактная 2-строчная шапка, Spotlight-модалка добавления (TMDB для кино/сериалов + OpenLibrary для книг + ручной ввод), защита от дублей, 2-колоночный просмотр карточки с постером и адаптивными полями, случайный подбор «Подобрать».
- **Standalone Floating Scratchpad**: независимый always-on-top viewport поверх всех окон без разворачивания главного окна Krono, перетаскивание за шапку, глобальный хоткей (`Ctrl+Shift+Space` с fallback).
- **Settings 2.0 & Customizable Keybindings**: 3 логические группы настроек, живой поиск по настройкам (RU/EN), настраиваемые горячие клавиши с детектором и подсветкой конфликтов.
- **UX & Navigation**: сохранение фильтров в `.krono/ui_state.json`, архив выполненных задач с датой (`✅ YYYY-MM-DD`), кириллический поиск/автодополнение тегов, полная клавиатурная навигация (`Ctrl+Tab`, `Ctrl+1..9`, `Alt+1..3`, стрелки в сайдбаре/доске/галерее).
- **Editor, Performance & Release Automation**: фикс выделения больших участков текста и автоскролла в редакторе, оптимизация SQLite FTS5 и графа (spatial hash grid), автоматическое определение версии приложения из Git-тега (`KRONO_APP_VERSION`).

## 0.2.0-beta.1 (2026-11-20)

First public cross-platform beta of Krono (`Windows`, `Linux`, `macOS Apple Silicon`, `macOS Intel`).

### Highlights
- **Markdown Vault & Index**: Local-first `.md` storage with lossless YAML frontmatter (`order`, `pinned`, `status`, `tags`), automatic `[[wikilink]]` rewriting on rename, soft delete to `.trash/`, and self-healing SQLite FTS5 index.
- **Interactive Markdown Editor**: Edit / Split / Read modes, slash (`/`) block menu, custom snippets, `[[wikilink]]` autocomplete, selection wrapping, inline task due-date/priority badges (`@YYYY-MM-DD`, `@today`, `!high`/`!med`/`!low`), and one-click send/move tasks to Kanban boards.
- **Navigation History & Quick Tabs**: `Back` / `Forward` (`Alt+ArrowLeft` / `Alt+ArrowRight`) and closable recent tabs strip.
- **Built-in Kanban, Custom Boards & Tables**: Drag-and-drop reordering with smooth slot and settle animations, customizable fields, smart filters (overdue/today/week/tags/select), and saved collection views.
- **Knowledge Graph, Infinite Canvas & Vault Overview Map**: Force-directed local & global graph, infinite Canvas (cards, notes, images via picker/Ctrl+V, groups, styled arrows, Marquee multi-select, Smart Alignment Guides, mini-map, Markdown export), and folder-grouped Vault Overview map.
- **Diary Hierarchy & Asset Audit**: Year/month diary and diary-board organization (`daily/YYYY/MM`, `daily/boards/YYYY/MM`), monthly calendar widget, orphan attachment scanner & cleanup under **Settings -> Storage**, and optional 3-way private GitHub Sync.

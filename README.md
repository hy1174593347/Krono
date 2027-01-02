<div align="center">

<img src="packaging/icons/krono.png" alt="Krono" width="92" height="92" />

# Krono

**快速、本地优先的 Markdown 知识工作区。**

笔记、看板、数据库、画布与关系图谱，全部集成在一个原生 Rust 应用中。<br />
你的知识库以纯文本文件的形式保存在你自己的磁盘上。

<a href="https://github.com/hy1174593347/Krono/releases/latest"><img src="https://img.shields.io/badge/DOWNLOAD_KRONO-B87D4B?style=for-the-badge&logo=github&logoColor=white" alt="下载 Krono" /></a>

<sub>Windows · macOS · Linux</sub>

<p>
  <a href="https://github.com/hy1174593347/Krono/releases/latest"><img src="https://img.shields.io/github/v/release/hy1174593347/Krono?style=flat-square&color=4FA876" alt="最新版本" /></a>
  <a href="https://github.com/hy1174593347/Krono/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/hy1174593347/Krono/ci.yml?branch=main&style=flat-square" alt="CI 状态" /></a>
  <img src="https://img.shields.io/badge/status-early%20alpha-E06C75?style=flat-square" alt="早期 Alpha" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8C8980?style=flat-square" alt="MIT 许可证" /></a>
</p>

<p>
  <strong>中文</strong> &nbsp;·&nbsp; <a href="README.en.md">English</a> &nbsp;·&nbsp; <a href="README.ru.md">Русский</a> &nbsp;·&nbsp; <a href="docs/mcp.md">本地 AI MCP</a> &nbsp;·&nbsp; <a href="ARCHITECTURE.md">架构</a> &nbsp;·&nbsp; <a href="CHANGELOG.md">更新日志</a>
</p>

<br />

<img src="docs/screenshots/editor-chronos.png" alt="Krono Chronos 主题下的分屏 Markdown 编辑器与 Liquid Glass" width="100%" />

<sub><em><strong>Chronos</strong> 主题下启用 <strong>Liquid Glass</strong> 的分屏 Markdown 编辑器与实时预览。</em></sub>

</div>

> [!WARNING]
> **早期 Alpha：** Krono 目前处于积极开发的早期 Alpha 阶段。功能、界面布局和配置格式仍在演进，可能存在 bug 或不兼容变更。即使使用 GitHub 同步，也请定期备份你的知识库。

> [!NOTE]
> **关于本仓库：** 这是 [M1NATON/Krono](https://github.com/M1NATON/Krono) 的 fork，版本与上游保持独立演进。
> 其中的思维导图功能集成自 [wang5333/ramo](https://github.com/wang5333/ramo)（千枝 Ramo，纯 Rust 编写的开源思维导图应用）。

---

## 为什么选择 Krono？

**Krono** 是用 Rust 编写的原生 OpenGL 桌面应用（`eframe`/`egui 0.37` + `skrifa` 文字渲染 + SQLite FTS5）。你的笔记、看板和画布全部保存在本地，并可选择通过自己的私有 GitHub 仓库同步。

- **零锁定：** 纯 `.md` 文件 + YAML frontmatter，JSON 格式的 `.board.json` / `.table.json` 集合、`.canvas` 画布、`.storyboard.json` 分镜脚本、`.english.json` 单词卡包。
- **原生性能：** 清晰的排版、响应式的 **144/240 Hz+** 帧率调节器（`AutoVsync` / `144 Hz` / `240 Hz` / `无限制`，空闲时降低 CPU 占用）、虚拟化的侧栏/画廊/表格渲染、UI 线程之外的 PDF 与 Markdown 导出、顺滑的滑动光标、基于 SQLite FTS5 的秒级全文搜索。
- **默认私有：** 离线优先存储、可选的逐笔记加密（**Argon2id + ChaCha20-Poly1305**，`.md.enc`）、系统钥匙串凭据存储、GitHub Git Data API 直接同步。

---

## 功能一览

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/canvas.png" alt="Everforest 主题下的 Krono 无限画布" width="100%" />
      <p align="center"><strong>无限空间画布 · <em>Everforest</em></strong><br /><sub>文本卡片、链接笔记、分组、粘贴图片、带标签箭头、框选多选、智能对齐参考线与小地图。</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/kanban.png" alt="Warm Espresso 主题下的 Krono 看板" width="100%" />
      <p align="center"><strong>看板与集合 · <em>Warm Espresso</em></strong><br /><sub>带 FLIP 动画的拖拽卡片、自定义字段（<code>单选</code>、<code>日期</code>、<code>复选框</code>、<code>数字</code>、<code>笔记链接</code>）、筛选器与持久化保存视图。</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/graph.png" alt="Obsidian OLED 主题下的 Krono 知识图谱" width="100%" />
      <p align="center"><strong>知识图谱 · <em>Obsidian OLED</em></strong><br /><sub>交互式力导向全局与局部图谱，支持实时链接过滤、邻域深度与即时笔记预览。</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/overview.png" alt="Editorial Sand 主题下的 Krono 知识库总览地图" width="100%" />
      <p align="center"><strong>知识库总览地图 · <em>Editorial Sand</em></strong><br /><sub>空间鸟瞰视图，将文件夹、看板、表格与跨文件夹连接聚合为可拖拽的集群。</sub></p>
    </td>
  </tr>
</table>

---

## 主题与 Liquid Glass

Krono 内置 **12 套精选深浅主题**：

- **深色（7 套）：** `Graphite`、`Obsidian OLED`、`Everforest`、`Warm Espresso`、`Chronos`、`Nordic Night`、`Monochrome Ink`。
- **浅色（5 套）：** `Paper`、`Editorial Sand`、`Nordic Mist`、`Sage Paper`、`Athena Marble`。

此外还提供 **8 种强调色预设**、**WebP 背景画gallery**（`Chronos`、`Astrolabe`、`Alexandria`、`Atlas`、`Herbarium`、`Mountains`、`Nightsky`，也支持自定义图片），以及可实时调节磨砂模糊强度的可选 **Liquid Glass** 模式。

<div align="center">
  <img src="docs/screenshots/editor-paper.png" alt="Krono Paper 浅色主题" width="92%" />
  <br />
  <sub><em><strong>Paper</strong> 主题下干净的编辑风浅色模式——在设置中平滑切换主题与强调色。</em></sub>
</div>

---

## 功能亮点

| 模块 | 说明 |
| --- | --- |
| **Markdown 知识库与 FTS5 搜索** | 纯 `.md` 文件 + 无损 YAML frontmatter（`title`、`status`、`tags`、`pinned`、`order`），SQLite FTS5 秒级搜索（`Ctrl+K`）、反向链接、重命名时自动改写 `[[wikilink]]`、软删除到 `.trash/`。 |
| **交互式编辑器** | **编辑 / 分屏 / 阅读** 三种模式、并排分屏、禅模式（**Zen Mode**）、Obsidian 式无缝自动保存（无条件本地保存 + 失焦/关闭时刷盘 + `external_conflict` 保护，另有静默 `Ctrl+S` 强制保存）、编辑模式内联实时图片、顺滑滑动光标、光标锚定的 Slash（`/`）菜单、自定义代码片段、`[[wikilink]]` 自动补全、交互式实时表格、拼写检查、行内任务徽标（`@YYYY-MM-DD`、`@today`、`!high`/`!med`/`!low`）。 |
| **看板、表格与媒体画廊** | 内置任务看板，外加自定义 `.board.json` / `.table.json` 集合，支持表格、看板与可视化画廊视图（含海报卡片与媒体库 TMDB 检索）、智能筛选与持久化**保存视图**。 |
| **无限画布** | 空间式 `.canvas` 画布：文本卡片、链接文件、分组、剪贴板贴图（`Ctrl/Cmd+V`）、带样式标签的箭头、`Ctrl+F` 搜索、框选（`Shift+拖拽` 或 `V`）、智能对齐参考线、小地图、撤销/重做、**画布分屏视图**、**FigCraft HUD**（两级 LOD 与分组连线）、线性 `.md` 导出。 |
| **分镜与 A-V 脚本** | `.storyboard.json` 脚本：场景、**A-Roll / B-Roll / 音效 / 屏幕内容** 镜头、按 WPM 自动计算时长、逐镜头配图，以及拍摄现场用的条状视图与提词器视图。 |
| **英语学习中心** | `.english.json` 单词卡包，内置词库（100 / 300 / 500 / 800 核心词 + 200 短语），SM-2 间隔重复练习与打字模式、每日目标与连续打卡统计，以及专属侧栏**空间（Spaces）**集成。 |
| **图谱与知识库总览** | 力导向的全局与局部**知识图谱**，以及将文件夹与跨文件夹链接聚合为可拖拽集群的空间式**知识库总览**。 |
| **日记与任务** | 自动 `daily/YYYY/MM/` 日记层级、月历组件、写作连续天数统计、统一任务中心与桌面提醒。 |
| **隐私、同步与导出** | 可选的逐笔记加密（**Argon2id + ChaCha20-Poly1305**，`.md.enc`）、系统钥匙串令牌存储、GitHub Git Data API 直接三方合并（LF 规范化与冲突保护）、侧栏右键菜单导出 **PDF** 与 **Markdown**（在 UI 线程之外执行）、**附件归档**（`assets/`）审计器。 |
| **本地 AI MCP 服务器** | 内置 `krono-mcp` stdio 服务器，让本地 AI 助手（Claude Desktop、Cursor 等）零开放网络端口地安全接入你的知识库——见 [docs/mcp.md](docs/mcp.md)。 |
| **导航与本地化** | 浏览器式**后退 / 前进**（`Alt+←` / `Alt+→`）、置顶与最近标签栏 + MRU `Ctrl+Tab` 切换器、**浮动笔记**窗口、快速浮动便签、带日记保护的文件夹层级（仅同级重排序 + 右键**移动到…** 子菜单）、系统托盘与全局快捷键，以及完整的**中 / EN / RU** 本地化。 |

---

## 下载与安装

预构建包发布在 **[GitHub Releases](../../releases)** 页面：

| 平台 | 安装包 | 安装方式 |
| --- | --- | --- |
| **Windows (x86_64)** | `krono-<tag>-windows-x86_64-setup.exe` *（或 `.zip`）* | 运行安装程序（无需管理员权限），或解压便携版 `.zip`。 |
| **macOS（Apple Silicon — M1–M4）** | `krono-<tag>-macos-arm64.dmg` | 打开 `.dmg`，将 **Krono.app** 拖入**应用程序**。 |
| **macOS（Intel，10.13+）** | `krono-<tag>-macos-x86_64.dmg` | 打开 `.dmg`，将 **Krono.app** 拖入**应用程序**。 |
| **Linux (x86_64)** | `krono-<tag>-linux-x86_64.AppImage` *（或 `.tar.gz`）* | `chmod +x` 后直接运行 AppImage，或解压 `.tar.gz` 运行 `./install.sh`。 |

> **macOS Alpha 说明：** Alpha 构建使用临时签名（`codesign -s -`）。如果 macOS Gatekeeper 阻止首次启动，请在终端执行一次：
> ```sh
> xattr -cr /Applications/Krono.app
> ```

> **Linux 运行库说明：** 请确保发行版已安装标准图形/窗口运行时库（`libxkbcommon`、`mesa`/`libGL`、`wayland` 或 `libX11`）。

---

## 键盘快捷键

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 命令面板 | `Ctrl+K` | `Cmd+K` |
| 新建项目 | `Ctrl+N` | `Cmd+N` |
| 今日日记 | `Ctrl+D` | `Cmd+D` |
| 后退 / 前进 | `Alt+←` / `Alt+→` | `Option+←` / `Option+→` |
| 笔记 / 画布内查找 | `Ctrl+F` | `Cmd+F` |
| 最近标签（MRU 切换器） | `Ctrl+Tab` | `Cmd+Tab` |
| 保存当前文档 *（静默强制保存）* | `Ctrl+S` | `Cmd+S` |
| 与 GitHub 同步 | `Ctrl+Shift+S` | `Cmd+Shift+S` |
| 切换分屏视图 | `Ctrl+Shift+\` | `Cmd+Shift+\` |
| 禅模式 | `F11` | `F11` |
| 知识图谱 | `Ctrl+G` | `Cmd+G` |
| 画布框选 | `V` 或 `Shift+拖拽` | `V` 或 `Shift+拖拽` |
| 切换侧栏 | `Ctrl+\` | `Cmd+\` |
| 切换检查器 | `Ctrl+Shift+I` | `Cmd+Shift+I` |
| 设置 | `Ctrl+,` | `Cmd+,` |

---

## 从源码构建

需要 [Rust（`stable`）](https://rustup.rs/)。

### Windows / macOS
```sh
cargo test --workspace --locked
cargo build --release --locked -p krono-desktop
```

### Linux（Ubuntu / Debian）
```sh
sudo apt-get install -y pkg-config libxkbcommon-dev libwayland-dev libx11-dev \
  libxi-dev libxcursor-dev libxrandr-dev libxinerama-dev libgl1-mesa-dev libegl1-mesa-dev libdbus-1-dev
cargo test --workspace --locked
cargo build --release --locked -p krono-desktop
```

### 在 Apple Silicon 上交叉编译 macOS Intel
```sh
rustup target add x86_64-apple-darwin
MACOSX_DEPLOYMENT_TARGET=10.13 cargo build --release --locked --target x86_64-apple-darwin -p krono-desktop
```

---

## 自动化发布（CI/CD）

[`.github/workflows`](.github/workflows) 中的工作流：
- **`ci.yml`** — 每次推送/PR 到 `main`/`master` 时，在 Windows (x86_64)、Linux (x86_64)、macOS Apple Silicon 与 macOS Intel 上运行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo deny check`、`cargo machete` 与 `cargo test --workspace --locked`。
- **`release.yml`** — 在 `v*` 标签上自动构建并发布 Windows 安装器/ZIP、Linux AppImage/tar.gz 与 macOS `.dmg`（`arm64` 与 `x86_64`），生成 `SHA256SUMS`、用 **Ed25519** 签名（`SHA256SUMS.sig`），并附加**构建来源证明（attestations）**：

```sh
git tag v0.7.1
git push origin v0.7.1
```

---

## 许可证

基于 [MIT 许可证](LICENSE) 发布。

# Krono — 架构地图（中文）

Rust workspace `v0.7.1` · **188 个 `.rs` 文件（约 11.12 万行）**（`src/` 中 187 个 + `krono-desktop/build.rs`）。
**400 个活跃测试**（`krono-core` 140、`krono-desktop` 244、`krono-mcp` 16）+ desktop 中 2 个 `#[ignore]` 性能探针。`clippy` — `0` 警告。

```text
krono-core      领域逻辑，不含 UI、磁盘与网络
krono-desktop   eframe / egui 0.37（OpenGL/glow）、存储、GitHub 同步 → krono-core
krono-mcp       本地 stdio JSON-RPC 2.0 服务器 → krono-core
```

> 说明：本仓库是 [M1NATON/Krono](https://github.com/M1NATON/Krono) 的 fork；思维导图功能集成自 [wang5333/ramo](https://github.com/wang5333/ramo)（`mindmap/*` 工作区成员）。

## `krono-core`（`krono-core/src/`，23 个文件，约 1.32 万行）

`lib.rs` — 各模块与 `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]`。

| 文件 | 内容 |
|---|---|
| `note.rs` | `NoteDocument`、`Frontmatter`、`NoteMeta`、`NoteStatus`，无损 YAML 读写 |
| `markdown.rs` | 标题、字数统计、wiki 链接提取与更新（跳过代码块） |
| `path.rs` | `VaultFileKind` 的 8 种取值——`.md`、`.md.enc`、`.board.json`、`.table.json`、`.canvas`、`.storyboard.json`、`.english.json`、`Asset` |
| `path.rs` | `SYSTEM_DIR_NAMES`、`validate_vault_path`、`is_indexable`、`is_syncable`、`is_mcp_accessible`、`detect_case_collisions` |
| `index_schema.rs` | 共享 SQLite 模式（`SCHEMA_REV = "3"`）、带 `encrypted = 0` 的 `NOTES_FTS_SELECT`、文件夹边界 `DirScope` |
| `mcp_policy.rs` | 默认拒绝的 `McpPolicy`，限定文件夹并单独校验写权限 |
| `hash.rs`、`sync_plan.rs` | `git_blob_sha1`、`plan_sync(base, local, remote)`、处理重命名与去重的 `optimize_plan_transfers` |
| `daily.rs` | `SimpleDate`、月网格、`daily_note_rel_path`、记录序列 |
| `collection.rs` | `CollectionDoc`、`ColumnDef`、`ColumnType`、`FieldValue`、`SavedCollectionView`、智能筛选 |
| `canvas.rs` | JSON Canvas、`CanvasDoc`、`CanvasNodeKind` 节点、边与连接点 |
| `storyboard.rs` | 分镜脚本、场景、镜头与按语速计算时长 |
| `english.rs` | 词卡包、SM-2 间隔重复、目标与学习连续记录 |
| `crypto.rs` | `.md.enc`（Argon2id + ChaCha20-Poly1305）、`Zeroizing`、会话级 `DerivedNoteKey`、`nonce` 轮换 |
| `search.rs`、`tasks.rs` | 路径/标签/状态过滤、`build_fts5_match_expr`、任务清单与截止日 |
| `smart_text.rs`、`bulk_edit.rs` | 排版、HTML → Markdown、批量替换与标签重命名 |
| `capture.rs`、`templates.rs`、`weekly_review.rs` | 快速捕获、模板占位符替换、每周回顾 |
| `diff.rs`、`export.rs` | 逐行差异与导出 |

## `krono-mcp`（`krono-mcp/src/`，3 个文件，约 2.1k 行）

- `main.rs` — `deny` `clippy::unwrap_used` 与 `clippy::expect_used`；CLI：`krono-mcp [mcp] --vault <path> [--allow-dir <dir>]... [--allow-all] [--allow-write] [-h|--help]`。`stdin` 单行上限 4 MiB。
- `protocol.rs` — `initialize`（`protocolVersion: "2024-11-05"`）、`ping`、`tools/list`、`tools/call`。响应写 `stdout`，诊断写 `stderr`。
- `tools.rs` — `VaultSandbox` 只允许授权文件夹中的普通 `.md`。四个工具详见 [MCP 指南](docs/mcp.md)。
  - `list_files` 列出文件。`search` 以只读模式查询 SQLite FTS5，并用磁盘遍历补充结果（TTL `5s`）。
  - `read` — 文件上限 2 MiB，默认返回 400 行、最多 2000 行、返回量至多 64 KiB。
  - `append` 仅在 `--allow-write` 下可用。Windows 上通过 `MoveFileExW` 原子替换并重试 12 次。

## `krono-desktop`（`krono-desktop/src/`，161 个文件，约 9.58 万行）

### 顶层（11 个文件）
- `main.rs` — 窗口、字体、VSync。`cli.rs` — CLI；`shot_runner.rs` — 截图；`perf_probe.rs` — 性能探针（`#[cfg(test)]`）。
- `config.rs` — `AppConfig`（12 套主题、8 种强调色、WebP 画廊 `BgArtPreset`、`FrameRateMode`、语言、存储、GitHub、编辑器）。Windows 上原子 JSON 写入使用 `MoveFileExW` 重试 12 次。
- `i18n.rs` — `Lang`、`Strings`、俄/英双语。旁边还有 `keybindings.rs`、`spellcheck.rs`、`export_pdf.rs`、`notifications.rs`、`tray.rs`。

### 状态与动作（`app/`，24 个文件）
- `app/mod.rs` — `KronoApp`（`eframe::App`）、反应式重绘、`DirtyCaches`。`app/state.rs` 集中保存各界面分区的状态。
- `app/frame/{mod,central,chrome,overlays,side_panels}.rs` — 帧组装、按 `ViewMode` 的中央区域、边框装饰、覆盖层与侧栏面板。
- `app/actions.rs` — `handle_actions`。`app/shortcuts.rs` — 快捷键；`app/mru.rs` — 最近标签切换；`app/history.rs` — 历史。
- `app/notes.rs`、`app/vault_ops.rs`、`app/vault_crypto.rs` — 文档、文件操作与加密会话。
- 自动保存始终开启（约 1.4 秒）。失焦、关闭与 `on_exit` 时把变更落盘。`external_conflict`（C-07）防止外部修改被覆盖。
- `app/collections.rs`、`app/canvas.rs`、`app/storyboard.rs`、`app/english.rs`、`app/tasks.rs` — 按领域的处理器。
- `app/split.rs`、`app/bulk.rs`、`app/capture.rs`、`app/export.rs` — 面板与操作。`app/sync.rs` — 文件系统、同步与更新事件。

### 界面（`ui/`，114 个文件）
`ui/mod.rs` — 公共类型、11 种 `ViewMode`（含 `Storyboard` 与 `English`）以及各视图的再导出。
`ui/actions.rs` — `UiAction` 汇总 10 个领域枚举——`NoteAction`、`TaskAction`、`CollectionAction`、`CanvasAction`、`StoryboardAction`、`EnglishAction`、`VaultAction`、`SyncAction`、`CryptoAction`、`ShellAction`。

| 领域 | 相对 `ui/` 的文件 |
|---|---|
| 导航 | `sidebar/{tree,folder}.rs` — 自 `v0.5.1` 起拖拽只在同级间排序，跨文件夹移动走"移动到…"，`daily/*` 层级受保护 |
| 框架 | `titlebar.rs`、`topbar.rs`、`mobile_nav.rs`、`inspector.rs`、`command_palette.rs`、`floating_note.rs`、`scratchpad.rs`、`dialogs.rs` |
| 编辑器 | `editor_view.rs`、`markdown_editor/`（`Arc<Galley>` 缓存）、`live_table.rs`、`markdown_assist.rs`、`markdown_preview/`（线程缓存最多 16 棵 AST 与 32 组高亮结果）、`code_highlight.rs` |
| 概览 | `calendar_widget.rs`、`table_view.rs`、`board_view.rs`、`board_dnd.rs`、`tasks_view.rs` |
| 集合 | `collection/{mod,header,table,widgets,record_modal,schema_modals}.rs`、`collection_board.rs`、`collection_gallery/`、`embedded_board.rs` |
| 分镜与学习 | `storyboard/` — 场景、时间线、提词器。`english/` — 词卡包与训练 |
| 画布与图谱 | `canvas/{mod,state,geometry,panels,overlays}.rs`、`viewport_2d.rs`、`graph_view.rs`、`vault_map_view.rs`、`image_cache.rs` |
| 设置与外观 | `settings/`、`theme.rs`、`bg_art.rs`、`empty_state.rs`（Liquid Glass）、`components.rs`、`icons.rs`、`motion.rs` |

### 存储（`storage/`，5 个文件）与同步（`sync/`，7 个文件）
- `storage/vault.rs` — 原子文件操作、链接更新、日记与附件审计。`storage/cover_cache.rs` — 有界封面缓存。
- `storage/index.rs` — `VaultIndex`（SQLite FTS5、`sync_state`、`meta`），`sync_from_disk` 按 `(modified, size, blob_sha)` 增量同步。
- `storage/watcher.rs` — `notify`、高频事件合并、兜底扫描与 RAII 的 `scoped_write()`。
- `sync/github.rs` — 基于 Git Data API 的流式 GitHub 同步：广度优先遍历被截断的树、复用 SHA、blob 去重与 `sync_checkpoint.json`。
- `sync/worker.rs` — `SyncRequest`；`sync/history.rs` — 历史；`sync/secrets.rs` — `KeyringSlot`；`sync/tmdb.rs` — 媒体库。
- `sync/updater.rs` — 安装前校验大小、SHA-256 与 Ed25519 签名（`SHA256SUMS.sig`）。

## 数据流
```text
输入 → ui::render_* → Vec<UiAction> → KronoApp::handle_actions → 文档状态
保存 → external_conflict 检查 → storage::vault（scoped_write）→ VaultIndex → DirtyCaches → 帧
外部修改 → storage::watcher → app/sync.rs → 重载或 external_conflict
SyncRequest → SyncWorker → github::sync_with_github → SyncEvent → poll_background_events
MCP → McpPolicy → VaultSandbox → SQLite / 授权文件夹中的文件
```

## 如何添加……
- **UI 动作** — 在 `ui/actions.rs` 的领域枚举中加变体 → 控件 → `app/actions.rs` 的 `handle_actions`。
- **视图模式** — `ViewMode` → `ui/` 中的模块 → `app/frame/central.rs` → `app/` 中的处理器。
- **文件类型** — `krono-core/src/path.rs` 的 `VaultFileKind` 与 `from_path` → 索引/同步/MCP 规则 → `storage/{vault,index}.rs`。
- **列类型** — `krono-core/src/collection.rs` 的 `ColumnType` 与 `FieldValue` → `ui/collection/{table,widgets,record_modal}.rs` → `i18n::column_type_label`。
- **设置项** — `AppConfig`（`#[serde(default)]`）→ 必要时 `EditorPrefs` → `ui/settings/` → `i18n.rs` 的两种语言。

## 不变量
- `desktop / mcp → core`。存储文件是数据源，SQLite 是可重建的索引。SQL 全部参数化。
- 路径统一用 `/` 规范化，参与哈希的文本统一用 LF。写入是原子的。`.md.enc` 内容排除在 FTS 与 MCP 之外。

## 已知薄弱点
- 大文件（数千行）——`i18n.rs` 约 2.9 万行、`ui/editor_view.rs` 约 2.8 万、`krono-core/src/collection.rs` 约 2.75 万、`storage/index.rs` 约 2.7 万、`storage/vault.rs` 约 2.25 万、`app/vault_ops.rs` 约 2.1 万、`ui/canvas/mod.rs` 约 2.05 万、`ui/markdown_editor/render_chunk.rs` 约 1.83 万。
- `KronoApp` 约有 90 个字段。修改文档时需要通过 `DirtyCaches` 手动失效缓存，并注意 `external_conflict` 的重置。

---

# Krono — карта архитектуры (Русский)


Rust workspace `v0.7.1` · **188 `.rs`-файлов (~111.2k строк)** (`187` в `src/` + `krono-desktop/build.rs`).
**400 активных тестов** (`140` в `krono-core`, `244` в `krono-desktop`, `16` в `krono-mcp`) + `2` перф-пробы `#[ignore]` в desktop. `clippy` — `0` предупреждений.

```text
krono-core      доменная логика без UI, диска и сети
krono-desktop   eframe / egui 0.37 (OpenGL/glow), хранилище, GitHub Sync → krono-core
krono-mcp       локальный сервер stdio JSON-RPC 2.0 → krono-core
```

## `krono-core` (`krono-core/src/`, 23 файла, ~13.2k строк)

`lib.rs` — модули и `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]`.

| Файл | Что внутри |
|---|---|
| `note.rs` | `NoteDocument`, `Frontmatter`, `NoteMeta`, `NoteStatus`, чтение и запись YAML без потерь |
| `markdown.rs` | Заголовки, подсчёт слов, извлечение и обновление вики-ссылок с пропуском блоков кода |
| `path.rs` | 8 вариантов `VaultFileKind` — `.md`, `.md.enc`, `.board.json`, `.table.json`, `.canvas`, `.storyboard.json`, `.english.json`, `Asset` |
| `path.rs` | `SYSTEM_DIR_NAMES`, `validate_vault_path`, `is_indexable`, `is_syncable`, `is_mcp_accessible`, `detect_case_collisions` |
| `index_schema.rs` | Общая схема SQLite (`SCHEMA_REV = "3"`), `NOTES_FTS_SELECT` с `encrypted = 0`, границы папок `DirScope` |
| `mcp_policy.rs` | `McpPolicy` закрывает доступ по умолчанию, ограничивает папки и отдельно проверяет право записи |
| `hash.rs`, `sync_plan.rs` | `git_blob_sha1`, `plan_sync(base, local, remote)`, `optimize_plan_transfers` для переименований и дедупликации |
| `daily.rs` | `SimpleDate`, сетка месяца, `daily_note_rel_path`, серии записей |
| `collection.rs` | `CollectionDoc`, `ColumnDef`, `ColumnType`, `FieldValue`, `SavedCollectionView`, умные фильтры |
| `canvas.rs` | JSON Canvas, `CanvasDoc`, узлы `CanvasNodeKind`, рёбра и точки привязки |
| `storyboard.rs` | Сценарии, сцены, кадры и расчёт длительности по темпу речи |
| `english.rs` | Словарные колоды, интервальные повторения SM-2, цели и серии занятий |
| `crypto.rs` | `.md.enc` (Argon2id + ChaCha20-Poly1305), `Zeroizing`, сессионный `DerivedNoteKey`, ротация `nonce` |
| `search.rs`, `tasks.rs` | Фильтры путей, тегов и статусов, `build_fts5_match_expr`, чек-листы и сроки задач |
| `smart_text.rs`, `bulk_edit.rs` | Типографика, HTML → Markdown, массовая замена и переименование тегов |
| `capture.rs`, `templates.rs`, `weekly_review.rs` | Быстрый захват, подстановки в шаблонах, еженедельный обзор |
| `diff.rs`, `export.rs` | Построчные различия и экспорт |

## `krono-mcp` (`krono-mcp/src/`, 3 файла, ~2.1k строк)

- `main.rs` — `deny` для `clippy::unwrap_used` и `clippy::expect_used`, CLI `krono-mcp [mcp] --vault <path> [--allow-dir <dir>]... [--allow-all] [--allow-write] [-h|--help]`. Лимит `stdin` — `4 MiB` на строку.
- `protocol.rs` — `initialize` (`protocolVersion: "2024-11-05"`), `ping`, `tools/list`, `tools/call`. Ответы идут в `stdout`, диагностика в `stderr`.
- `tools.rs` — `VaultSandbox` допускает только обычные `.md` в разрешённых папках. Четыре инструмента описаны в [руководстве MCP](docs/mcp.ru.md).
  - `list_files` перечисляет файлы. `search` читает SQLite FTS5 в режиме read-only и дополняет результаты обходом диска (TTL `5s`).
  - `read` — файл до `2 MiB`, по умолчанию `400` строк, максимум `2000`, возврат до `64 KiB`.
  - `append` доступен только с `--allow-write`. Атомарная замена на Windows через `MoveFileExW` с 12 повторами.

## `krono-desktop` (`krono-desktop/src/`, 161 файл, ~95.8k строк)

### Верхний уровень (11 файлов)
- `main.rs` — окно, шрифты, VSync. `cli.rs` — CLI, `shot_runner.rs` — скриншоты, `perf_probe.rs` — перф-пробы (`#[cfg(test)]`).
- `config.rs` — `AppConfig` (12 тем, 8 акцентов, WebP-галерея `BgArtPreset`, `FrameRateMode`, язык, хранилище, GitHub, редактор). Атомарная запись JSON на Windows использует `MoveFileExW` с 12 повторами.
- `i18n.rs` — `Lang`, `Strings`, `RU`/`EN`. Рядом `keybindings.rs`, `spellcheck.rs`, `export_pdf.rs`, `notifications.rs`, `tray.rs`.

### Состояние и действия (`app/`, 24 файла)
- `app/mod.rs` — `KronoApp` (`eframe::App`), реактивная отрисовка, `DirtyCaches`. `app/state.rs` группирует состояние отдельных частей интерфейса.
- `app/frame/{mod,central,chrome,overlays,side_panels}.rs` — сборка кадра, центральная область по `ViewMode`, обрамление, оверлеи и боковые панели.
- `app/actions.rs` — `handle_actions`. `app/shortcuts.rs` — сочетания клавиш, `app/mru.rs` — переключение недавних вкладок, `app/history.rs` — история.
- `app/notes.rs`, `app/vault_ops.rs`, `app/vault_crypto.rs` — документы, операции с файлами и сессия шифрования.
- Автосохранение включено всегда (~1,4 с). При потере фокуса, закрытии и в `on_exit` приложение сбрасывает изменения на диск. `external_conflict` (C-07) защищает внешние правки от перезаписи.
- `app/collections.rs`, `app/canvas.rs`, `app/storyboard.rs`, `app/english.rs`, `app/tasks.rs` — обработчики по областям.
- `app/split.rs`, `app/bulk.rs`, `app/capture.rs`, `app/export.rs` — панели и операции. `app/sync.rs` — события файловой системы, синхронизации и обновлений.

### Интерфейс (`ui/`, 114 файлов)
`ui/mod.rs` — общие типы, 11 режимов `ViewMode`, включая `Storyboard` и `English`, и реэкспорты представлений.
`ui/actions.rs` — `UiAction` объединяет 10 доменных enum — `NoteAction`, `TaskAction`, `CollectionAction`, `CanvasAction`, `StoryboardAction`, `EnglishAction`, `VaultAction`, `SyncAction`, `CryptoAction`, `ShellAction`.

| Область | Файлы относительно `ui/` |
|---|---|
| Навигация | `sidebar/{tree,folder}.rs` — с `v0.5.1` перетаскивание меняет порядок только среди соседей, перенос в другую папку идёт через «Move to…», иерархия `daily/*` защищена |
| Каркас | `titlebar.rs`, `topbar.rs`, `mobile_nav.rs`, `inspector.rs`, `command_palette.rs`, `floating_note.rs`, `scratchpad.rs`, `dialogs.rs` |
| Редактор | `editor_view.rs`, `markdown_editor/` (кэш `Arc<Galley>`), `live_table.rs`, `markdown_assist.rs`, `markdown_preview/` (кэш на поток до 16 AST и 32 результатов подсветки), `code_highlight.rs` |
| Обзоры | `calendar_widget.rs`, `table_view.rs`, `board_view.rs`, `board_dnd.rs`, `tasks_view.rs` |
| Коллекции | `collection/{mod,header,table,widgets,record_modal,schema_modals}.rs`, `collection_board.rs`, `collection_gallery/`, `embedded_board.rs` |
| Сценарии и обучение | `storyboard/` — сцены, лента, суфлёр. `english/` — колоды и тренировки |
| Холст и граф | `canvas/{mod,state,geometry,panels,overlays}.rs`, `viewport_2d.rs`, `graph_view.rs`, `vault_map_view.rs`, `image_cache.rs` |
| Настройки и оформление | `settings/`, `theme.rs`, `bg_art.rs`, `empty_state.rs` (Liquid Glass), `components.rs`, `icons.rs`, `motion.rs` |

### Хранилище (`storage/`, 5 файлов) и синхронизация (`sync/`, 7 файлов)
- `storage/vault.rs` — атомарные операции с файлами, обновление ссылок, дневник и аудит вложений. `storage/cover_cache.rs` — ограниченный кэш обложек.
- `storage/index.rs` — `VaultIndex` (SQLite FTS5, `sync_state`, `meta`), `sync_from_disk` по `(modified, size, blob_sha)`.
- `storage/watcher.rs` — `notify`, объединение частых событий, резервное сканирование и RAII-объект `scoped_write()`.
- `sync/github.rs` — потоковый GitHub Sync через Git Data API, обход усечённых деревьев в ширину, повторное использование SHA, дедупликация блобов и `sync_checkpoint.json`.
- `sync/worker.rs` — `SyncRequest`, `sync/history.rs` — история, `sync/secrets.rs` — `KeyringSlot`, `sync/tmdb.rs` — медиатека.
- `sync/updater.rs` — проверка размера, SHA-256 и подписи Ed25519 (`SHA256SUMS.sig`) перед установкой.

## Поток данных
```text
Ввод → ui::render_* → Vec<UiAction> → KronoApp::handle_actions → состояние документа
Сохранение → проверка external_conflict → storage::vault (scoped_write) → VaultIndex → DirtyCaches → кадр
Внешняя правка → storage::watcher → app/sync.rs → перезагрузка или external_conflict
SyncRequest → SyncWorker → github::sync_with_github → SyncEvent → poll_background_events
MCP → McpPolicy → VaultSandbox → SQLite / файлы разрешённых папок
```

## Как добавить…
- **Действие UI** — вариант доменного enum в `ui/actions.rs` → виджет → `handle_actions` в `app/actions.rs`.
- **Режим** — `ViewMode` → модуль в `ui/` → `app/frame/central.rs` → обработчики в `app/`.
- **Тип файла** — `VaultFileKind` и `from_path` в `krono-core/src/path.rs` → правила индексации, синхронизации и MCP → `storage/{vault,index}.rs`.
- **Тип столбца** — `ColumnType` и `FieldValue` в `krono-core/src/collection.rs` → `ui/collection/{table,widgets,record_modal}.rs` → `i18n::column_type_label`.
- **Настройку** — `AppConfig` (`#[serde(default)]`) → при необходимости `EditorPrefs` → `ui/settings/` → обе локали в `i18n.rs`.

## Инварианты
- `desktop / mcp → core`. Файлы хранилища — источник данных, SQLite — восстанавливаемый индекс. SQL параметризован.
- Пути нормализованы через `/`, хэшируемый текст — через LF. Записи атомарны. Содержимое `.md.enc` исключено из FTS и MCP.

## Известные слабые места
- Крупные файлы (тыс. строк) — `i18n.rs` ~2.9, `ui/editor_view.rs` ~2.8, `krono-core/src/collection.rs` ~2.75, `storage/index.rs` ~2.7, `storage/vault.rs` ~2.25, `app/vault_ops.rs` ~2.1, `ui/canvas/mod.rs` ~2.05, `ui/markdown_editor/render_chunk.rs` ~1.83.
- У `KronoApp` около 90 полей. При изменении документа приходится вручную инвалидировать кэши через `DirtyCaches` и следить за сбросом `external_conflict`.

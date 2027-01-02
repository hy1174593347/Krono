// 应用层入口：KronoApp 的状态定义与命令分发。（AI 补充的中文注释）
use crate::config::AppConfig;
use crate::i18n::strings;
use crate::notifications::TaskNotificationTracker;
#[cfg(debug_assertions)]
use crate::shot_runner::ShotRunner;
use crate::storage::cover_cache::CoverCache;
use crate::storage::index::{SearchHit, VaultIndex};
use crate::storage::vault::{
    ensure_starter_vault, list_vault_files, list_vault_folders,
    migrate_diary_hierarchy_from_walk, read_disk_file_state, seed_starter_notes, AssetAuditEntry,
    DiskFileState,
};
use crate::storage::watcher::VaultWatcher;
use crate::sync::github::{canonical_sync_target_repo, CheckpointReconcileOutcome};
use crate::sync::secrets::{
    has_github_token, has_tmdb_token, load_github_token, migrate_legacy_token,
};
use crate::sync::tmdb::TmdbEvent;
use crate::sync::updater::{AvailableUpdate, UpdateWorker};
use crate::sync::worker::{SyncOrigin, SyncWorker};
use crate::tray::SystemTrayHandle;
use crate::ui::canvas_view::CanvasEditorState;
use crate::ui::collection_view::CollectionEditorState;
use crate::ui::components::{render_toasts, Toast, ToastKind};
use crate::ui::dialogs::{render_first_run_screen, FirstRunAction};
use crate::ui::graph_view::GraphState;
use crate::ui::image_cache::ImageTextureCache;
use crate::ui::motion::ease_in_out_cubic;
use crate::ui::scratchpad::ScratchpadState;
use crate::ui::storyboard::state::StoryboardEditorState;
use crate::ui::tasks_view::TasksViewState;
use crate::ui::theme::{apply_palette, setup_fonts, ThemePalette};
use crate::ui::vault_map_view::VaultMapState;
use crate::ui::BoardSort;
use crate::ui::EditorMode;
use crate::ui::LayoutClass;
use crate::ui::NavTarget;
use crate::ui::SettingsTab;
use crate::ui::TableColumnWidths;
use crate::ui::TableSort;
use crate::ui::VaultCounts;
use crate::ui::ViewMode;
use chrono::Datelike;
use eframe::egui;
use krono_core::daily::{parse_daily_note_path, SimpleDate};
use krono_core::note::NoteStatus;
use krono_core::path::VaultFileKind;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

mod actions;
mod bulk;
mod canvas;
mod capture;
mod collections;
pub(crate) mod english;
mod export;
mod frame;
pub(crate) mod git;
pub(crate) mod history;
mod index_refresh;
pub(crate) mod mindmap;
pub(crate) mod mru;
mod notes;
mod shortcuts;
mod split;
mod state;
mod storyboard;
mod sync;
mod tasks;
pub(crate) mod vault_crypto;
mod vault_ops;

pub(crate) use state::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FlushFailureReason {
    Conflict,
    LockedVault,
    DiskReadError(String),
    WriteError(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FlushFailure {
    pub(crate) path: String,
    pub(crate) reason: FlushFailureReason,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use]
pub(crate) struct FlushOutcome {
    pub(crate) saved: usize,
    pub(crate) failures: Vec<FlushFailure>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BaselineSha<'a> {
    Known(&'a str),
    Unknown,
}

/// Viewport geometry snapshot handed to `track_window_geometry`:
/// `(inner_size, maximized)` from eframe's `ViewportInfo`.
type WindowGeometryViewport = (Option<([f32; 2], [f32; 2])>, Option<bool>);

impl FlushOutcome {
    pub(crate) fn is_ok(&self) -> bool {
        self.failures.is_empty()
    }
}

pub(crate) fn compute_debounce_remaining(elapsed: Duration, delay: Duration) -> Option<Duration> {
    if elapsed >= delay {
        None
    } else {
        Some((delay - elapsed).max(Duration::from_millis(16)))
    }
}

pub(crate) fn min_some_duration(a: Option<Duration>, b: Option<Duration>) -> Option<Duration> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

pub(crate) fn compute_frame_pace_sleep(
    mode: crate::config::FrameRateMode,
    frame_elapsed: Duration,
) -> Option<Duration> {
    let period = match mode {
        crate::config::FrameRateMode::Hz144 => Duration::from_micros(6_944),
        crate::config::FrameRateMode::Hz240 => Duration::from_micros(4_167),
        crate::config::FrameRateMode::AutoVsync | crate::config::FrameRateMode::Uncapped => {
            return None
        }
    };
    let remaining = period.checked_sub(frame_elapsed)?;
    (remaining >= Duration::from_micros(500)).then_some(remaining)
}

pub(crate) fn check_safe_to_overwrite(
    disk_state: Result<DiskFileState, String>,
    baseline: BaselineSha<'_>,
    shown_conflict_sha: Option<&Option<String>>,
    force_overwrite_shown: bool,
) -> Result<(), (FlushFailureReason, Option<Option<String>>)> {
    let state = disk_state.map_err(|e| (FlushFailureReason::DiskReadError(e), None))?;
    match state {
        DiskFileState::Present { blob_sha, .. } => {
            if force_overwrite_shown {
                if shown_conflict_sha == Some(&Some(blob_sha.clone())) {
                    Ok(())
                } else {
                    Err((FlushFailureReason::Conflict, Some(Some(blob_sha))))
                }
            } else {
                match baseline {
                    BaselineSha::Known(base) if base == blob_sha => Ok(()),
                    BaselineSha::Known(_) | BaselineSha::Unknown => {
                        Err((FlushFailureReason::Conflict, Some(Some(blob_sha))))
                    }
                }
            }
        }
        DiskFileState::Missing => {
            if force_overwrite_shown {
                if shown_conflict_sha == Some(&None) {
                    Ok(())
                } else {
                    Err((FlushFailureReason::Conflict, Some(None)))
                }
            } else {
                Err((FlushFailureReason::Conflict, Some(None)))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ImagePickTarget {
    Editor {
        pane: crate::ui::actions::ActionPane,
        path: String,
    },
    Canvas {
        path: String,
    },
}

/// Editor caret/selection captured before the command palette opens.
#[derive(Clone)]
pub(super) struct PaletteRestore {
    pub pane: crate::ui::actions::ActionPane,
    pub path: String,
    pub focused_id: egui::Id,
    pub cursor: Option<usize>,
    pub range: Option<(usize, usize)>,
}

pub(crate) fn today_local() -> SimpleDate {
    let d = chrono::Local::now().date_naive();
    SimpleDate::from_ymd(d.year(), d.month(), d.day()).unwrap_or(SimpleDate {
        year: 2026,
        month: 1,
        day: 1,
    })
}

pub(crate) struct TableFilterUiState {
    pub(crate) filter_query: String,
    pub(crate) status_filter: Option<NoteStatus>,
    pub(crate) sort: TableSort,
    pub(crate) col_widths: TableColumnWidths,
}

impl Default for TableFilterUiState {
    fn default() -> Self {
        Self {
            filter_query: String::new(),
            status_filter: None,
            sort: TableSort::ModifiedDesc,
            col_widths: TableColumnWidths::default(),
        }
    }
}

#[derive(Default)]
pub(crate) struct BoardQuickAddState {
    pub(crate) sort: BoardSort,
    pub(crate) quick_add_status: Option<NoteStatus>,
    pub(crate) quick_add_title: String,
    pub(crate) quick_add_tags: Vec<String>,
    pub(crate) quick_add_tag_input: String,
}

#[derive(Default)]
pub(crate) struct SnippetDraftState {
    pub(crate) trigger: String,
    pub(crate) label: String,
    pub(crate) content: String,
}

#[derive(Default)]
pub(crate) struct CommandPaletteState {
    pub(crate) open: bool,
    pub(crate) query: String,
    pub(crate) selected: usize,
    pub(crate) hits: Vec<SearchHit>,
    pub(super) restore: Option<PaletteRestore>,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingLocalSyncCommit {
    pub(crate) repo: String,
    pub(crate) branch: String,
    pub(crate) base_hashes: HashMap<String, String>,
    pub(crate) head_sha: String,
    pub(crate) synced_at: i64,
}

/// 启动后台线程回传的初始化结果：git 自动关联探测与启动同步计划，
/// 两者各自独立、可能为 None。
#[derive(Debug)]
pub(crate) struct StartupProbeResult {
    pub(crate) auto_linked_repo: Option<String>,
    pub(crate) start_sync: Option<StartupSyncPlan>,
}

/// 启动同步的完整计划（checkpoint reconcile 已在后台完成），
/// 由 UI 线程拿到后补上 vault_epoch 并调用 SyncWorker::start_sync。
#[derive(Debug)]
pub(crate) struct StartupSyncPlan {
    pub(crate) vault_dir: PathBuf,
    pub(crate) base_hashes: HashMap<String, String>,
    pub(crate) repo: String,
    pub(crate) branch: String,
    pub(crate) token: Zeroizing<String>,
    pub(crate) lang: crate::i18n::Lang,
}

pub(crate) struct SyncRuntimeState {
    pub(crate) last_sync_ts: Option<i64>,
    pub(crate) last_sync_commit: Option<String>,
    pub(crate) last_auto_sync_check: Instant,
    pub(crate) next_sync_attempt_at: Option<Instant>,
    pub(crate) consecutive_sync_failures: u32,
    pub(crate) last_bg_sync_error: Option<String>,
    pub(crate) last_sync_attempt_at: Option<Instant>,
    vault_epoch: u64,
    last_save_at_sync_start: Option<Instant>,
    pub(crate) sync_angle: f32,
    pub(crate) pending_sync_changes: usize,
    pub(crate) pending_local_sync_reconcile: bool,
    pub(crate) pending_local_sync_commits: HashMap<(String, String), PendingLocalSyncCommit>,
    /// Set when a sync deferred modify/modify conflicts for the user to
    /// resolve; rendered as a modal dialog.
    pub(crate) conflict_dialog: Option<crate::ui::dialogs::SyncConflictDialogState>,
    /// Decisions collected from the conflict dialog, consumed by the next
    /// sync run.
    pub(crate) conflict_resolutions: HashMap<String, crate::sync::github::ConflictSide>,
}

pub(crate) struct SettingsUiState {
    pub(crate) tab: SettingsTab,
    pub(crate) recording_shortcut: Option<crate::keybindings::ShortcutAction>,
    pub(crate) vault_draft: String,
    pub(crate) has_saved_github_token: bool,
    pub(crate) has_saved_tmdb_token: bool,
    pub(crate) token_replace_mode: bool,
    pub(crate) token_draft: Zeroizing<String>,
    pub(crate) tmdb_token_replace_mode: bool,
    pub(crate) tmdb_token_draft: Zeroizing<String>,
    pub(crate) test_feedback: Option<(bool, String)>,
    pub(crate) snippet_draft: SnippetDraftState,
}

#[derive(Default)]
pub(crate) struct NavHistoryState {
    pub(crate) history: Vec<NavTarget>,
    pub(crate) cursor: usize,
    pub(crate) suppress_push: bool,
    pub(crate) recent_tabs: Vec<NavTarget>,
    pub(crate) tab_mru: mru::TabMru,
    pub(crate) ctrl_tab: Option<mru::CtrlTabState>,
}

pub(crate) struct ResponsiveDrawerState {
    pub(crate) last_layout_class: LayoutClass,
    pub(crate) drawer_sidebar_open: bool,
    pub(crate) drawer_inspector_open: bool,
    pub(crate) mobile_showing_list: bool,
    pub(crate) last_notes_tab_mode: ViewMode,
    pub(crate) last_notes_showing_list: bool,
    pub(crate) mobile_board_tab: NoteStatus,
}

impl Default for ResponsiveDrawerState {
    fn default() -> Self {
        Self {
            last_layout_class: LayoutClass::Desktop,
            drawer_sidebar_open: false,
            drawer_inspector_open: false,
            mobile_showing_list: false,
            last_notes_tab_mode: ViewMode::Editor,
            last_notes_showing_list: false,
            mobile_board_tab: NoteStatus::Todo,
        }
    }
}

pub struct KronoApp {
    pub(crate) config: AppConfig,
    pub(crate) palette: ThemePalette,
    index: VaultIndex,
    watcher: VaultWatcher,
    sync_worker: SyncWorker,
    pub(crate) git_ui: git::GitUiState,
    pub(crate) index_refresh_worker: index_refresh::IndexRefreshWorker,
    /// 启动后台初始化的接收端（无重活时为 None）：git 仓库自动关联探测
    /// 与启动同步调度的结果，由 poll_background_events 消费。
    startup_probe_rx: Option<mpsc::Receiver<StartupProbeResult>>,

    pub(crate) vault: VaultCaches,
    pub(crate) note: ActiveNoteState,
    pub(crate) sidebar: SidebarFilterState,
    pub(crate) modals: ModalDialogsState,
    pub(crate) input: InputTelemetryState,

    pub(crate) active_collection: CollectionEditorState,
    pub(crate) active_canvas: CanvasEditorState,
    pub(crate) active_mindmap: crate::ui::mindmap::MindmapState,
    /// 上一帧是否处于思维导图视图；离开时要把被内嵌编辑器覆盖的全局外观换回来。
    was_mindmap_view: bool,
    pub(crate) active_storyboard: StoryboardEditorState,
    pub(crate) active_english: crate::ui::english::state::EnglishHubState,
    pub(crate) image_cache: ImageTextureCache,
    pub(crate) cover_cache: CoverCache,
    pub(crate) spellchecker: crate::spellcheck::SpellChecker,
    pending_image_pick: Option<(ImagePickTarget, u64, mpsc::Receiver<Option<PathBuf>>)>,
    pending_export: Option<mpsc::Receiver<Result<String, String>>>,

    pub(crate) graph_state: GraphState,

    pub(crate) view_mode: ViewMode,
    previous_view_mode: ViewMode,
    pub(crate) editor_mode: EditorMode,
    pub(crate) vault_ui_state: crate::config::VaultUiState,

    // Sidebar / Editor / Table / Board transient UI states
    table_ui: TableFilterUiState,
    board_ui: BoardQuickAddState,
    pub(crate) tasks_view_state: TasksViewState,
    task_notifier: TaskNotificationTracker,

    // Command palette
    pub(crate) cmd_palette: CommandPaletteState,

    // Settings & Dialogs & Toasts
    pub(crate) settings_ui: SettingsUiState,

    // Sync & Clipboard indicators
    pub(crate) sync_ui: SyncRuntimeState,

    // Responsive layout & mobile navigation state
    pub(crate) responsive: ResponsiveDrawerState,

    // Mega sprint: History/Recent Tabs, Global Vault Map, Global Attachment Archive
    pub(crate) nav: NavHistoryState,
    pub(crate) vault_map: VaultMapState,
    pub(crate) asset_audit: Vec<AssetAuditEntry>,
    pub(crate) asset_audit_only_unused: bool,

    // In-app GitHub Releases auto-updater
    update_worker: UpdateWorker,
    /// 启动后延迟触发自动更新检查的时间戳（None = 不检查或已触发）。
    pub(crate) startup_update_check_at: Option<Instant>,
    pub(crate) available_update: Option<AvailableUpdate>,
    pub(crate) update_status_msg: Option<String>,

    // Quick capture (Scratchpad + Tray)
    pub(crate) scratchpad: ScratchpadState,
    pub(crate) floating_note: crate::ui::floating_note::FloatingNoteState,
    tray: SystemTrayHandle,

    // Stage 5.2 / 5.3 shell state
    pub(crate) zen_mode: bool,
    pub(crate) applied_custom_titlebar: bool,
    pub(crate) split: split::SplitViewState,
    pub(crate) history: history::HistoryState,
    pub(crate) vault_crypto: vault_crypto::VaultCryptoState,

    // TMDB background channel
    pub(crate) tmdb_tx: mpsc::Sender<TmdbEvent>,
    pub(crate) tmdb_rx: mpsc::Receiver<TmdbEvent>,

    #[cfg(debug_assertions)]
    pub(crate) shot_runner: Option<ShotRunner>,
}

impl KronoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        let (mut config, config_existed) = AppConfig::load_with_existed();
        config.ui_zoom = AppConfig::clamp_ui_zoom(config.ui_zoom);
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        cc.egui_ctx.set_zoom_factor(config.ui_zoom);
        setup_fonts(&cc.egui_ctx);
        let palette = ThemePalette::for_preset_styled(
            config.theme,
            config.accent,
            config.effective_surface_style(),
        );
        apply_palette(&cc.egui_ctx, &palette);

        #[cfg(debug_assertions)]
        let shot_runner = ShotRunner::from_env();
        let is_shot_mode = {
            #[cfg(debug_assertions)]
            {
                shot_runner.is_some()
            }
            #[cfg(not(debug_assertions))]
            {
                false
            }
        };

        let first_run_open = !config_existed && !is_shot_mode;

        let mut startup_migration_err: Option<String> = None;
        if !is_shot_mode && !config.legacy_github_token.trim().is_empty() {
            match migrate_legacy_token(&mut config.legacy_github_token) {
                Ok(true) => {
                    if config_existed {
                        let _ = config.save();
                    }
                }
                Ok(false) => {}
                Err(e) => {
                    startup_migration_err = Some(e);
                }
            }
        }
        let has_saved_github_token = if is_shot_mode {
            false
        } else {
            has_github_token()
        };

        // 启动路径只做一次磁盘遍历：starter 检查、日记迁移判定与
        // warm 索引判定共用同一份结果（旧实现每次启动要全量扫 3→4 遍）。
        let (md_files, vault_exists) = if first_run_open {
            (Vec::new(), false)
        } else {
            let disk = list_vault_files(&config.vault_dir);
            let md: Vec<_> = disk
                .iter()
                .filter(|f| f.kind == krono_core::path::VaultFileKind::Markdown)
                .cloned()
                .collect();
            let vault_exists = !disk.is_empty() || config.vault_dir.is_dir();
            (md, vault_exists)
        };

        // Auto-associate an enclosing git repository when no sync repository
        // is configured yet. The vault may live inside a larger repository
        // (e.g. `local_game_data/Krono` inside repo `local_game_data`); the
        // sync engine maps the subdirectory prefix automatically. 探测是纯文件
        // I/O（不起 git 子进程），但在大仓库上仍有感，改为启动后
        // 在后台线程完成，不再占用首帧前的主线程时间。
        let git_probe_enabled =
            !is_shot_mode && config.github_repo.trim().is_empty() && vault_exists;

        let (mut index, index_recovered) = if first_run_open {
            match VaultIndex::open_in_memory_checked() {
                Ok(idx) => (idx, false),
                Err(_) => VaultIndex::open_or_recover(&config.vault_dir)?,
            }
        } else {
            if md_files.is_empty() {
                // 空 vault：种入示例笔记（复用上面的遍历结果判定）。
                let _ = seed_starter_notes(&config.vault_dir, config.language);
            }
            if !is_shot_mode {
                // 日记层级迁移只在磁盘上真的存在待迁移日记时才启动，
                // 并复用启动遍历结果，面向已有正常结构的 vault 零成本。
                if md_files.iter().any(|f| f.rel_path.starts_with("daily/")) {
                    let _ = migrate_diary_hierarchy_from_walk(
                        &config.vault_dir,
                        config.language,
                        md_files,
                    );
                }
            }
            let (mut idx, rec) = VaultIndex::open_or_recover(&config.vault_dir)?;
            let is_warm_cache = !rec
                && !is_shot_mode
                && idx.count_notes().is_ok_and(|count| count > 0);
            // Read-only startup for an existing vault: when the index is
            // already warm, use it as-is. No startup reconcile job — that
            // rewrote `.krono/index.db` on every program open. The index
            // is refreshed lazily on user edits or an explicit refresh.
            if !is_warm_cache {
                // Cold/empty index: build it once from disk.
                let _ = idx.sync_from_disk(&config.vault_dir);
            }
            (idx, rec)
        };

        // Keep `.gitignore` complete for the vault and its enclosing git
        // repository so local commits never pick up `.krono` / `.trash`.
        if !is_shot_mode {
            crate::sync::git_local::ensure_gitignore_files(&config.vault_dir);
        }

        let today = today_local();

        let github_configured = config.is_github_configured(has_saved_github_token);
        let mut recovered_metadata = (None, None);
        let mut pending_local_sync_reconcile = false;
        if github_configured {
            match crate::sync::github::try_reconcile_pending_checkpoint_for_target(
                &config.vault_dir,
                &mut index,
                &config.github_repo,
                &config.github_branch,
            ) {
                Ok(CheckpointReconcileOutcome::Applied {
                    synced_at,
                    head_sha,
                    ..
                }) => recovered_metadata = (synced_at, head_sha),
                Ok(
                    CheckpointReconcileOutcome::Missing
                    | CheckpointReconcileOutcome::TargetMismatch,
                ) => {}
                Err(err) => {
                    eprintln!("startup local sync checkpoint reconciliation failed: {err}");
                    pending_local_sync_reconcile = true;
                }
            }
        }

        let watcher = VaultWatcher::spawn(config.vault_dir.clone(), cc.egui_ctx.clone());
        let sync_worker = SyncWorker::new();

        // 启动后台初始化：git 自动关联探测 → 启动同步调度，串行在一个
        // 短命后台线程里，结果通过通道交回 UI 线程消费。既有的启动同步
        // 重活（checkpoint reconcile）从主线程移出，也不再阻塞首帧。
        let (startup_probe_tx, startup_probe_rx) = mpsc::channel::<StartupProbeResult>();
        let needs_startup_bg = git_probe_enabled
            || (config.auto_sync_on_start
                && github_configured
                && !pending_local_sync_reconcile);
        if needs_startup_bg {
            std::thread::Builder::new()
                .name("krono-startup".into())
                .stack_size(crate::BG_THREAD_STACK_BYTES)
                .spawn(move || {
                    let mut cfg = match crate::config::AppConfig::load_with_existed().0 {
                        cfg => cfg,
                    };
                    // 1) git 自动关联：仅当用户未配置同步仓库时探测外层仓库。
                    let mut auto_linked_repo: Option<String> = None;
                    if git_probe_enabled {
                        if let Some(ctx) =
                            crate::sync::git_local::detect_local_git_context(&cfg.vault_dir)
                        {
                            if !ctx.remote_url.is_empty() {
                                cfg.github_repo = ctx.remote_url.clone();
                                if let Some(branch) =
                                    ctx.branch.filter(|b| !b.trim().is_empty())
                                {
                                    cfg.github_branch = branch;
                                }
                                if cfg.save().is_ok() {
                                    auto_linked_repo = Some(ctx.remote_url);
                                }
                            }
                        }
                    }
                    let _ = startup_probe_tx.send(StartupProbeResult {
                        auto_linked_repo,
                        start_sync: None,
                    });

                    // 2) 启动同步：在后台完成 checkpoint reconcile，
                    // 成功后把完整同步计划交回 UI 线程去 start_sync。
                    let mut idx = match VaultIndex::open_for_vault(&cfg.vault_dir) {
                        Ok(idx) => idx,
                        Err(err) => {
                            eprintln!("startup sync index open failed: {err}");
                            return;
                        }
                    };
                    if let Ok(Some(token)) = load_github_token() {
                        match crate::sync::github::reconcile_sync_checkpoint_for_target(
                            &cfg.vault_dir,
                            &mut idx,
                            &cfg.github_repo,
                            &cfg.github_branch,
                        ) {
                            Ok(reconciled) => {
                                let _ = startup_probe_tx.send(StartupProbeResult {
                                    auto_linked_repo: None,
                                    start_sync: Some(StartupSyncPlan {
                                        vault_dir: cfg.vault_dir.clone(),
                                        base_hashes: reconciled.base_hashes,
                                        repo: cfg.github_repo.clone(),
                                        branch: cfg.github_branch.clone(),
                                        token,
                                        lang: cfg.language,
                                    }),
                                });
                            }
                            Err(err) => eprintln!("startup sync aborted: {err}"),
                        }
                    }
                })
                .ok();
        }
        let last_sync_ts = recovered_metadata.0.or_else(|| {
            index
                .get_meta("last_sync_time")
                .ok()
                .flatten()?
                .parse()
                .ok()
        });
        let last_sync_commit = recovered_metadata
            .1
            .or_else(|| index.get_meta("last_sync_commit").ok().flatten());

        // 自动更新检查不再占用启动首秒：记录一个 10 秒后的启动时间戳，
        // 由 ui() 帧循环到点后触发，避开启动期的磁盘/网络竞争。
        let startup_update_check_at = if !is_shot_mode && config.auto_check_updates {
            Some(Instant::now() + Duration::from_secs(10))
        } else {
            None
        };

        let vault_draft = config.vault_dir.to_string_lossy().to_string();
        let app_lang = config.language;
        let cover_cache = CoverCache::new(config.vault_dir.clone());
        let spellchecker = crate::spellcheck::SpellChecker::new(&config.vault_dir);
        let (tmdb_tx, tmdb_rx) = mpsc::channel::<TmdbEvent>();
        let applied_custom_titlebar = config.custom_titlebar;
        let vault_ui_state = crate::config::VaultUiState::load(&config.vault_dir);
        let restored_table_status = vault_ui_state
            .table
            .status_filter
            .as_deref()
            .and_then(|raw| {
                NoteStatus::ALL
                    .iter()
                    .copied()
                    .find(|st| st.as_yaml_str() == raw)
            });

        let mut app = Self {
            config,
            palette,
            index,
            watcher,
            sync_worker,
            git_ui: Default::default(),
            index_refresh_worker: index_refresh::IndexRefreshWorker::new(cc.egui_ctx.clone()),
            startup_probe_rx: Some(startup_probe_rx),
            vault: VaultCaches::default(),
            note: ActiveNoteState::default(),
            sidebar: SidebarFilterState {
                active_tag_filters: vault_ui_state.sidebar.active_tags.clone(),
                tag_filter_mode: vault_ui_state.sidebar.tag_mode,
                pages_filter: vault_ui_state.sidebar.pages_filter,
                pages_sort: vault_ui_state.sidebar.pages_sort,
                sidebar_tree_tab: vault_ui_state.sidebar.tree_tab,
                calendar_year: today.year,
                calendar_month: today.month,
                ..Default::default()
            },
            modals: ModalDialogsState {
                first_run_open,
                first_run_seed_examples: true,
                ..Default::default()
            },
            input: InputTelemetryState::for_palette(palette),
            active_collection: CollectionEditorState::default(),
            active_canvas: CanvasEditorState::default(),
            active_mindmap: Default::default(),
            was_mindmap_view: false,
            active_storyboard: StoryboardEditorState::default(),
            active_english: crate::ui::english::state::EnglishHubState::default(),
            image_cache: ImageTextureCache::default(),
            cover_cache,
            spellchecker,
            pending_image_pick: None,
            pending_export: None,
            graph_state: GraphState::default(),
            view_mode: ViewMode::Editor,
            previous_view_mode: ViewMode::Editor,
            // Notes open in the WYSIWYG reading view by default.
            editor_mode: EditorMode::Read,
            table_ui: TableFilterUiState {
                filter_query: vault_ui_state.table.filter_query.clone(),
                status_filter: restored_table_status,
                sort: vault_ui_state.table.sort,
                ..Default::default()
            },
            board_ui: BoardQuickAddState {
                sort: vault_ui_state.board_sort,
                ..Default::default()
            },
            vault_ui_state,
            tasks_view_state: TasksViewState::default(),
            task_notifier: TaskNotificationTracker::default(),
            cmd_palette: CommandPaletteState::default(),
            settings_ui: SettingsUiState {
                tab: SettingsTab::General,
                recording_shortcut: None,
                vault_draft,
                has_saved_github_token,
                has_saved_tmdb_token: has_tmdb_token(),
                token_replace_mode: false,
                token_draft: Zeroizing::new(String::new()),
                tmdb_token_replace_mode: false,
                tmdb_token_draft: Zeroizing::new(String::new()),
                test_feedback: None,
                snippet_draft: SnippetDraftState::default(),
            },
            sync_ui: SyncRuntimeState {
                last_sync_ts,
                last_sync_commit,
                last_auto_sync_check: Instant::now(),
                next_sync_attempt_at: None,
                consecutive_sync_failures: 0,
                last_bg_sync_error: None,
                last_sync_attempt_at: None,
                vault_epoch: 1,
                last_save_at_sync_start: None,
                sync_angle: 0.0,
                pending_sync_changes: 0,
                pending_local_sync_reconcile,
                pending_local_sync_commits: HashMap::new(),
                conflict_dialog: None,
                conflict_resolutions: HashMap::new(),
            },
            responsive: ResponsiveDrawerState::default(),
            nav: NavHistoryState::default(),
            vault_map: VaultMapState::default(),
            asset_audit: Vec::new(),
            asset_audit_only_unused: false,
            update_worker: UpdateWorker::new(),
            startup_update_check_at,
            available_update: None,
            update_status_msg: None,
            scratchpad: ScratchpadState::default(),
            floating_note: Default::default(),
            tray: SystemTrayHandle::start(cc.egui_ctx.clone(), app_lang),
            zen_mode: false,
            applied_custom_titlebar,
            split: split::SplitViewState::default(),
            history: history::HistoryState::default(),
            vault_crypto: vault_crypto::VaultCryptoState::default(),
            tmdb_tx,
            tmdb_rx,
            #[cfg(debug_assertions)]
            shot_runner,
        };

        app.reload_index_caches();
        if let Some(err) = startup_migration_err {
            app.push_toast(err, ToastKind::Error);
        }
        if index_recovered {
            let s = strings(app.config.language);
            app.push_toast(s.toast_index_recovered, ToastKind::Info);
        }
        match app.config.startup_mode {
            crate::config::StartupMode::EmptyScreen => {
                app.nav.recent_tabs.clear();
                app.seed_tab_mru(None);
                app.enter_empty_state();
            }
            crate::config::StartupMode::RestoreTabs => {
                let saved_keys = app.config.open_tab_keys.clone();
                for key in &saved_keys {
                    if let Some(tgt) = vault_ops::nav_target_from_key(key) {
                        let exists = match &tgt {
                            NavTarget::Note(p) => app.vault.notes.iter().any(|n| n.path == *p),
                            NavTarget::Collection(p)
                            | NavTarget::Canvas(p)
                            | NavTarget::Storyboard(p) => {
                                app.vault.collections.iter().any(|c| c.path == *p)
                            }
                            NavTarget::View(_) => false,
                        };
                        if exists && !app.nav.recent_tabs.contains(&tgt) {
                            app.nav.recent_tabs.push(tgt);
                        }
                    }
                }
                app.sync_pinned_tabs_into_recent();
                let active_tgt = app
                    .config
                    .last_active_tab_key
                    .as_deref()
                    .and_then(vault_ops::nav_target_from_key)
                    .filter(|t| app.nav.recent_tabs.contains(t))
                    .or_else(|| app.nav.recent_tabs.last().cloned());
                let active_for_seed = active_tgt.clone();
                app.seed_tab_mru(active_for_seed.as_ref());
                if let Some(tgt) = active_tgt {
                    app.navigate_to_target(tgt, false);
                } else {
                    let initial_path = app
                        .vault
                        .notes
                        .iter()
                        .find(|n| n.path.eq_ignore_ascii_case("welcome.md"))
                        .or_else(|| app.vault.notes.first())
                        .map(|n| n.path.clone());
                    if let Some(first) = initial_path {
                        app.open_note(&first);
                    }
                }
            }
        }
        app.sidebar.expanded_folders.clear();
        // 启动后台初始化无重活时不留接收端，避免空轮询。
        if !needs_startup_bg {
            app.startup_probe_rx = None;
        }
        Ok(app)
    }

    fn push_toast(&mut self, msg: impl Into<String>, kind: ToastKind) {
        Toast::enqueue(&mut self.modals.toasts, Toast::new(msg, kind));
    }

    pub(super) fn push_toast_with_key(
        &mut self,
        msg: impl Into<String>,
        kind: ToastKind,
        dedup_key: impl Into<String>,
        details: Option<String>,
    ) {
        let mut toast = Toast::new(msg, kind).with_dedup_key(dedup_key);
        if let Some(details) = details {
            toast = toast.with_details(details);
        }
        Toast::enqueue(&mut self.modals.toasts, toast);
    }

    pub(super) fn schedule_background_index_refresh(
        &mut self,
        _ctx: &egui::Context,
        hinted_paths: Vec<String>,
        force_full_hash_check: bool,
        reload_active_docs: bool,
        from_github_sync: bool,
    ) {
        let Ok(existing) = self.index.snapshot_index_fingerprints() else {
            return;
        };
        self.index_refresh_worker
            .schedule(index_refresh::IndexRefreshJob {
                job_id: 0,
                vault_epoch: self.watcher.vault_epoch(),
                base_mutation_seq: self.index.mutation_seq(),
                vault_dir: self.config.vault_dir.clone(),
                existing,
                hinted_paths,
                force_full_hash_check,
                reload_active_docs,
                from_github_sync,
            });
    }

    pub(super) fn schedule_index_recovery(&mut self, hinted_paths: Vec<String>) {
        let existing = self.index.snapshot_index_fingerprints().unwrap_or_default();
        self.index_refresh_worker
            .schedule(index_refresh::IndexRefreshJob {
                job_id: 0,
                vault_epoch: self.watcher.vault_epoch(),
                base_mutation_seq: self.index.mutation_seq(),
                vault_dir: self.config.vault_dir.clone(),
                existing,
                hinted_paths,
                force_full_hash_check: true,
                reload_active_docs: false,
                from_github_sync: false,
            });
    }

    fn refresh_sync_vault_epoch(&mut self) {
        let epoch = self.watcher.vault_epoch();
        if self.sync_ui.vault_epoch != epoch {
            self.sync_ui.vault_epoch = epoch;
            self.sync_ui.pending_local_sync_reconcile = false;
            self.sync_ui.pending_local_sync_commits.clear();
            self.sync_ui.last_auto_sync_check = Instant::now();
            self.sync_ui.last_sync_attempt_at = None;
            self.sync_ui.next_sync_attempt_at = None;
            self.sync_ui.consecutive_sync_failures = 0;
            if self
                .settings_ui
                .test_feedback
                .as_ref()
                .is_some_and(|(_, msg)| self.sync_ui.last_bg_sync_error.as_ref() == Some(msg))
            {
                self.settings_ui.test_feedback = None;
            }
            self.sync_ui.last_bg_sync_error = None;
            self.sync_ui.last_save_at_sync_start = None;
            self.input.clear_last_local_save();
            self.vault.open_doc_saved_shas.clear();
            self.vault.conflict_disk_shas.clear();
        }
    }

    pub(super) fn ensure_flushed_or_toast(&mut self) -> bool {
        let outcome = self.flush_unsaved_documents();
        if !outcome.is_ok() || self.active_storyboard.md_draft_dirty {
            let msg = strings(self.config.language).toast_action_blocked_unsaved;
            self.push_toast_with_key(msg, ToastKind::Error, "action_blocked_unsaved", None);
            return false;
        }
        true
    }

    pub(super) fn set_doc_baseline_sha(&mut self, rel_path: &str, blob_sha: String) {
        self.refresh_sync_vault_epoch();
        self.update_doc_baseline(rel_path, blob_sha);
    }

    // Multi-document operations also update any other editors they changed.
    fn update_doc_baseline(&mut self, rel_path: &str, blob_sha: String) {
        self.vault
            .open_doc_saved_shas
            .insert(rel_path.to_owned(), blob_sha);
        self.vault.conflict_disk_shas.remove(rel_path);
    }

    pub(super) fn verify_safe_to_overwrite(
        &mut self,
        rel_path: &str,
        force_overwrite_shown: bool,
    ) -> Result<(), FlushFailureReason> {
        let baseline = match self.vault.open_doc_saved_shas.get(rel_path) {
            Some(sha) => BaselineSha::Known(sha.as_str()),
            None => BaselineSha::Unknown,
        };
        let shown = self.vault.conflict_disk_shas.get(rel_path);
        match check_safe_to_overwrite(
            read_disk_file_state(&self.config.vault_dir, rel_path),
            baseline,
            shown,
            force_overwrite_shown,
        ) {
            Ok(()) => Ok(()),
            Err((reason, disk_sha)) => {
                if let Some(disk_sha) = disk_sha {
                    self.vault
                        .conflict_disk_shas
                        .insert(rel_path.to_owned(), disk_sha);
                }
                Err(reason)
            }
        }
    }

    pub(in crate::app) fn on_local_commit(&mut self, commit: LocalCommit<'_>) {
        self.refresh_sync_vault_epoch();
        if let Some((rel_path, blob_sha)) = commit.baseline {
            self.update_doc_baseline(rel_path, blob_sha);
        }
        self.input.save_revision += 1;
        self.input.record_local_save();
        if !commit.dirty_caches.is_empty() {
            self.reload_dirty_caches(commit.dirty_caches);
        }
    }

    // A secondary file was created even if saving the referencing editor failed.
    fn finish_creation_with_editor_save(&mut self, revision_before_save: u64) {
        if self.input.save_revision == revision_before_save {
            self.on_local_commit(LocalCommit::caches(DirtyCaches::ALL));
        } else {
            self.reload_index_caches();
        }
    }

    pub(super) fn compute_sync_backoff_secs(consecutive_failures: u32, salt: u64) -> u64 {
        let step = consecutive_failures.saturating_sub(1).min(4) as usize;
        [30, 60, 120, 300, 600][step] + salt % 10
    }

    fn current_sync_target_key(&self) -> (String, String) {
        (
            canonical_sync_target_repo(&self.config.github_repo),
            self.config.github_branch.trim().to_owned(),
        )
    }

    pub(crate) fn has_pending_local_sync_reconcile(&self) -> bool {
        self.sync_ui.pending_local_sync_reconcile
            || self
                .sync_ui
                .pending_local_sync_commits
                .contains_key(&self.current_sync_target_key())
    }

    /// 消费启动后台线程的初始化结果：git 自动关联提示，
    /// 以及启动同步计划的实际发起（补上 vault_epoch）。
    fn poll_startup_probe(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.startup_probe_rx.as_ref() else {
            return;
        };
        let mut results = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(result) => results.push(result),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.startup_probe_rx = None;
                    break;
                }
            }
        }
        if results.is_empty() {
            return;
        }
        ctx.request_repaint();
        for result in results {
            if let Some(repo) = result.auto_linked_repo {
                let s = strings(self.config.language);
                self.push_toast(
                    s.toast_git_auto_linked.replace("{}", repo.as_str()),
                    ToastKind::Info,
                );
            }
            if let Some(plan) = result.start_sync {
                if !self.sync_worker.is_busy() {
                    self.sync_worker.start_sync(
                        crate::sync::worker::SyncRequest {
                            vault_dir: plan.vault_dir,
                            base_hashes: plan.base_hashes,
                            repo: plan.repo,
                            branch: plan.branch,
                            token: plan.token,
                            lang: plan.lang,
                            vault_epoch: self.watcher.vault_epoch(),
                            origin: SyncOrigin::Auto,
                            save_revision: 0,
                            conflict_resolutions: HashMap::new(),
                        },
                        ctx.clone(),
                    );
                }
            }
        }
    }

    fn schedule_auto_sync(&mut self, ctx: &egui::Context) {
        if self.sync_worker.is_busy() {
            return;
        }
        let now = Instant::now();
        let max_periodic_sleep = Duration::from_secs(60);
        if self.has_pending_local_sync_reconcile() {
            if self.sync_ui.next_sync_attempt_at.is_none_or(|at| now >= at)
                && self.try_reconcile_pending_local_sync()
            {
                ctx.request_repaint();
            } else if let Some(at) = self.sync_ui.next_sync_attempt_at {
                ctx.request_repaint_after(
                    at.saturating_duration_since(now).min(max_periodic_sleep),
                );
            }
            return;
        }
        if self.note.dirty
            || self.active_collection.dirty
            || self.active_canvas.dirty
            || self.active_storyboard.dirty
            || self.active_english.dirty
            || self.split.right.as_ref().is_some_and(|r| r.is_dirty())
            || !self
                .config
                .is_github_configured(self.settings_ui.has_saved_github_token)
        {
            return;
        }
        if let Some(at) = self.sync_ui.next_sync_attempt_at.filter(|&at| now < at) {
            ctx.request_repaint_after(at.saturating_duration_since(now).min(max_periodic_sleep));
            return;
        }

        if self.config.auto_sync_interval_mins > 0 {
            let interval = Duration::from_secs(u64::from(self.config.auto_sync_interval_mins) * 60);
            let since_success = self.sync_ui.last_sync_ts.map_or_else(
                || now.duration_since(self.sync_ui.last_auto_sync_check),
                |ts| {
                    Duration::from_secs(
                        chrono::Utc::now().timestamp().saturating_sub(ts).max(0) as u64
                    )
                },
            );
            let since_attempt = self
                .sync_ui
                .last_sync_attempt_at
                .map_or(interval, |at| now.duration_since(at));
            let remaining = interval.saturating_sub(since_success.min(since_attempt));
            if remaining.is_zero() {
                self.trigger_sync_with_origin(ctx, SyncOrigin::Auto);
                return;
            }
            ctx.request_repaint_after(remaining.min(max_periodic_sleep));
        }
        if self.config.auto_sync_after_save && self.sync_ui.pending_sync_changes > 0 {
            if let Some(saved_at) = self.input.last_local_save_at() {
                let remaining =
                    Duration::from_secs(15).saturating_sub(now.duration_since(saved_at));
                if remaining.is_zero() {
                    self.trigger_sync_with_origin(ctx, SyncOrigin::Auto);
                } else {
                    ctx.request_repaint_after(remaining);
                }
            }
        }
    }

    pub(crate) fn reload_index_caches(&mut self) {
        self.refresh_sync_vault_epoch();
        self.reload_dirty_caches(DirtyCaches::ALL);
    }

    pub(crate) fn reload_dirty_caches(&mut self, dirty: DirtyCaches) {
        if dirty.contains(DirtyCaches::NOTES) {
            self.vault.notes = self.index.list_notes().unwrap_or_default();
            self.vault.resolved_titles.clear();
            self.vault.daily_dates.clear();
            for n in &self.vault.notes {
                self.vault.resolved_titles.insert(n.title.to_lowercase());
                if let Some(no_ext) = n.path.strip_suffix(".md") {
                    self.vault.resolved_titles.insert(no_ext.to_lowercase());
                }
                if let Some(stem) = std::path::Path::new(&n.path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                {
                    self.vault.resolved_titles.insert(stem.to_lowercase());
                }
                if let Some(date) = parse_daily_note_path(&n.path) {
                    self.vault.daily_dates.insert(date);
                }
            }
        }
        if dirty.contains(DirtyCaches::COLLECTIONS) {
            self.vault.collections = self.index.list_collections().unwrap_or_default();
        }
        if dirty.contains(DirtyCaches::TASKS) {
            self.vault.vault_tasks = self.index.list_tasks().unwrap_or_default();
        }
        if dirty.contains(DirtyCaches::FOLDERS) {
            self.vault.vault_folders = if self.modals.first_run_open {
                Vec::new()
            } else {
                list_vault_folders(&self.config.vault_dir)
            };
        }
        if dirty.contains(DirtyCaches::LINKS) {
            self.vault.all_links = self.index.list_all_links().unwrap_or_default();
            self.vault.cached_link_count = self.index.total_links_count();
        }
        if dirty.contains(DirtyCaches::TAGS) {
            self.vault.tag_counts = self.index.tag_counts().unwrap_or_default();
        }
        if dirty.contains(DirtyCaches::SYNC) {
            self.sync_ui.pending_sync_changes = if self
                .config
                .is_github_configured(self.settings_ui.has_saved_github_token)
            {
                self.index.count_unsynced_changes()
            } else {
                0
            };
        }
        if dirty == DirtyCaches::ALL
            || (self.cmd_palette.open
                && (dirty.contains(DirtyCaches::NOTES) || dirty.contains(DirtyCaches::COLLECTIONS)))
        {
            self.refresh_palette_hits();
        }
        if dirty != DirtyCaches::SYNC {
            self.vault.vault_revision = self.vault.vault_revision.wrapping_add(1).max(1);
            self.vault.cached_custom_templates = None;
        }
    }

    fn vault_counts(&self) -> VaultCounts {
        let mut counts = VaultCounts {
            notes: self.vault.notes.len(),
            tags: self.vault.tag_counts.len(),
            links: self.vault.cached_link_count,
            ..Default::default()
        };
        for c in &self.vault.collections {
            match c.kind {
                VaultFileKind::Board => counts.boards += 1,
                VaultFileKind::Table => counts.tables += 1,
                VaultFileKind::Canvas | VaultFileKind::Mindmap => counts.canvases += 1,
                VaultFileKind::Storyboard => {}
                VaultFileKind::EnglishVocab
                | VaultFileKind::Asset
                | VaultFileKind::Markdown
                | VaultFileKind::EncryptedMarkdown
                | VaultFileKind::Gitignore => {}
            }
        }
        counts
    }

    pub(crate) fn set_target_palette(&mut self, ctx: &egui::Context, snap: bool) {
        let next = ThemePalette::for_preset_styled(
            self.config.theme,
            self.config.accent,
            self.config.effective_surface_style(),
        );
        if snap {
            self.input.palette_from = next;
            self.input.palette_target = next;
            self.palette = next;
            self.input.palette_anim_at = None;
            apply_palette(ctx, &next);
        } else if self.input.palette_target.is_dark != next.is_dark
            || self.input.palette_target.bg_canvas != next.bg_canvas
            || self.input.palette_target.bg_card != next.bg_card
            || self.input.palette_target.border_hairline != next.border_hairline
            || self.input.palette_target.accent != next.accent
        {
            self.input.palette_from = self.palette;
            self.input.palette_target = next;
            self.input.palette_anim_at = Some(Instant::now());
        }
    }

    pub(super) fn should_auto_save_note(&self) -> bool {
        self.note.dirty && !self.note.external_conflict
    }

    pub(super) fn flush_unsaved_documents(&mut self) -> FlushOutcome {
        let mut outcome = FlushOutcome::default();
        if self.note.dirty || self.note.external_conflict {
            let path = self.note.selected_path.clone().unwrap_or_default();
            match self.save_current_note_guarded(false, false) {
                Ok(()) => outcome.saved += 1,
                Err(reason) => outcome.failures.push(FlushFailure { path, reason }),
            }
        }
        if self.active_collection.dirty || self.active_collection.external_conflict {
            let path = self.active_collection.path.clone().unwrap_or_default();
            match self.save_current_collection_guarded(false) {
                Ok(()) => outcome.saved += 1,
                Err(reason) => outcome.failures.push(FlushFailure { path, reason }),
            }
        }
        if self.active_canvas.dirty || self.active_canvas.external_conflict {
            let path = self.active_canvas.path.clone().unwrap_or_default();
            match self.save_current_canvas_guarded(false) {
                Ok(()) => outcome.saved += 1,
                Err(reason) => outcome.failures.push(FlushFailure { path, reason }),
            }
        }
        if self.active_mindmap.app.is_some() {
            // 会话在内嵌编辑器里，脏不脏由它自己判断；未弄脏时保存是空操作。
            self.active_mindmap.flush();
            outcome.saved += 1;
        }
        if self.active_storyboard.dirty || self.active_storyboard.external_conflict {
            let path = self.active_storyboard.path.clone().unwrap_or_default();
            match self.save_current_storyboard_guarded(false) {
                Ok(()) => outcome.saved += 1,
                Err(reason) => outcome.failures.push(FlushFailure { path, reason }),
            }
        }
        if self.active_english.dirty || self.active_english.external_conflict {
            let path = self.active_english.vocab_path.clone().unwrap_or_default();
            match self.save_current_english_vocab_guarded(false) {
                Ok(()) => outcome.saved += 1,
                Err(reason) => outcome.failures.push(FlushFailure { path, reason }),
            }
        }
        if self
            .split
            .right
            .as_ref()
            .is_some_and(|r| r.is_dirty() || r.has_external_conflict())
        {
            let path = self
                .split
                .right
                .as_ref()
                .and_then(|r| r.path())
                .unwrap_or_default()
                .to_owned();
            match self.save_split_pane_guarded(false) {
                Ok(()) => outcome.saved += 1,
                Err(reason) => outcome.failures.push(FlushFailure { path, reason }),
            }
        }
        outcome
    }

    pub(super) fn handle_window_lifecycle(
        &mut self,
        ctx: &egui::Context,
        focused: Option<bool>,
        close_requested: bool,
    ) {
        let lost_focus = self.input.last_window_focused == Some(true) && focused == Some(false);
        self.input.last_window_focused = focused;
        if lost_focus {
            let _ = self.flush_unsaved_documents();
        }
        if close_requested && !self.modals.force_close_confirmed {
            let outcome = self.flush_unsaved_documents();
            let active_dirty = self.note.dirty
                || self.note.external_conflict
                || self.active_collection.dirty
                || self.active_collection.external_conflict
                || self
                    .split
                    .right
                    .as_ref()
                    .is_some_and(|r| r.is_dirty() || r.has_external_conflict());
            if !outcome.is_ok() || active_dirty {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.modals.confirm_close_dirty = true;
                self.push_toast_with_key(
                    strings(self.config.language).toast_close_blocked_unsaved,
                    ToastKind::Error,
                    "close_blocked",
                    None,
                );
            } else {
                self.persist_scratchpad_draft();
                let _ = self.config.save();
            }
        }
    }

    /// Track the current window geometry; persist to config when the window
    /// loses focus or on exit so the next launch reuses it.
    fn track_window_geometry(&mut self, vp: WindowGeometryViewport) {
        let Some((size, pos)) = vp.0 else {
            return;
        };
        let w = size[0];
        let h = size[1];
        let pos_x = pos[0];
        let pos_y = pos[1];
        let max_now = vp.1.unwrap_or(false);
        if !(w.is_finite() && h.is_finite()) || w < 1.0 || h < 1.0 {
            return;
        }
        let changed = self
            .config
            .window_width
            .map(|v| (v - w).abs() > 1.0)
            .unwrap_or(true)
            || self
                .config
                .window_height
                .map(|v| (v - h).abs() > 1.0)
                .unwrap_or(true)
            || self
                .config
                .window_x
                .map(|v| (v - pos_x).abs() > 1.0)
                .unwrap_or(true)
            || self
                .config
                .window_y
                .map(|v| (v - pos_y).abs() > 1.0)
                .unwrap_or(true)
            || self.config.window_maximized != max_now;
        if !changed {
            return;
        }
        self.config.window_width = Some(w);
        self.config.window_height = Some(h);
        self.config.window_x = Some(pos_x);
        self.config.window_y = Some(pos_y);
        self.config.window_maximized = max_now;
        // Only write when focus is lost (or shortly after a change settles)
        // to avoid hitting the disk on every resize frame.
        if self.input.last_window_focused == Some(false) {
            self.persist_window_geometry();
        }
    }

    pub(super) fn persist_window_geometry(&mut self) {
        if self.config.window_width.is_none() {
            return;
        }
        let _ = self.config.save();
    }

    fn refresh_palette_hits(&mut self) {
        if crate::ui::command_palette::parse_palette_mode(&self.cmd_palette.query)
            != crate::ui::command_palette::PaletteMode::All
        {
            self.cmd_palette.hits.clear();
            return;
        }
        self.cmd_palette.hits = self
            .index
            .search(&self.cmd_palette.query)
            .unwrap_or_default();
    }
}

impl eframe::App for KronoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame_start = Instant::now();
        if let Some(prev) = self.input.fps_last_frame_at {
            let dt_ms = prev.elapsed().as_secs_f32() * 1000.0;
            if dt_ms > 0.1 && dt_ms < 250.0 {
                self.input.fps_ema_ms = if self.input.fps_ema_ms <= 0.01 {
                    dt_ms
                } else {
                    self.input.fps_ema_ms * 0.9 + dt_ms * 0.1
                };
            }
        }
        self.input.fps_last_frame_at = Some(frame_start);

        let ctx = &ui.ctx().clone();
        // 离开思维导图视图时兜底换回 Krono 主题：内嵌编辑器安装样式后
        // 宿主调色板仍是权威，这里保证切回其他视图时外观立即一致。
        let in_mindmap = self.view_mode == crate::ui::ViewMode::Mindmap;
        if self.was_mindmap_view && !in_mindmap {
            let palette = self.palette;
            crate::ui::theme::apply_palette(ctx, &palette);
        }
        self.was_mindmap_view = in_mindmap;
        let (window_focused, close_requested, vp) = ctx.input(|i| {
            let vp = i.viewport();
            let rect = vp.inner_rect;
            (
                vp.focused,
                vp.close_requested(),
                (
                    rect.map(|r| ([r.width(), r.height()], [r.min.x, r.min.y])),
                    vp.maximized,
                ),
            )
        });
        self.poll_background_events(ctx);
        self.handle_window_lifecycle(ctx, window_focused, close_requested);
        // Remember the current window geometry for the next launch; only
        // write when it actually changed to keep config saves rare.
        self.track_window_geometry(vp);
        self.history
            .reset_for_path(self.note.selected_path.as_deref());
        self.poll_history_channels(ctx);
        self.tick_vault_autolock(ctx);
        self.poll_tray_commands(ctx);
        self.process_dropped_files(ctx);
        self.handle_shortcuts(ctx);

        #[cfg(debug_assertions)]
        self.drive_screenshots(ctx);

        if self.modals.first_run_open {
            let palette = self.palette;
            let lang = self.config.language;
            crate::ui::titlebar::render_custom_titlebar(
                ui,
                &palette,
                lang,
                "",
                self.config.custom_titlebar,
            );
            let mut first_run_action = None;
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(palette.bg_canvas))
                .show(ui, |ui| {
                    first_run_action = render_first_run_screen(
                        ui,
                        &palette,
                        lang,
                        &mut self.settings_ui.vault_draft,
                        &mut self.modals.first_run_seed_examples,
                    );
                });
            render_toasts(ctx, &palette, self.config.language, &mut self.modals.toasts);
            if let Some(act) = first_run_action {
                match act {
                    FirstRunAction::SetLang(next_lang) => {
                        self.config.language = next_lang;
                    }
                    FirstRunAction::StartWorkspace | FirstRunAction::StartAndConfigureSync => {
                        let target = self.settings_ui.vault_draft.trim().to_string();
                        if !target.is_empty() {
                            let target_path = std::path::PathBuf::from(&target);
                            let prep_res = if self.modals.first_run_seed_examples {
                                ensure_starter_vault(&target_path, self.config.language)
                            } else {
                                std::fs::create_dir_all(&target_path).map_err(|e| e.to_string())
                            };
                            match prep_res {
                                Ok(()) => {
                                    self.modals.first_run_open = false;
                                    self.switch_vault(&target);
                                    let _ = self.config.save();
                                    if act == FirstRunAction::StartAndConfigureSync {
                                        self.view_mode = ViewMode::Settings;
                                        self.settings_ui.tab = SettingsTab::GitHub;
                                    }
                                }
                                Err(err) => {
                                    self.push_toast(err, ToastKind::Error);
                                }
                            }
                        }
                    }
                }
            }
            return;
        }

        // Smooth 60fps cross-fade between themes and accent presets
        if let Some(at) = self.input.palette_anim_at {
            let raw = (at.elapsed().as_secs_f32() / 0.24).clamp(0.0, 1.0);
            let t = ease_in_out_cubic(raw);
            self.palette =
                ThemePalette::lerp(&self.input.palette_from, &self.input.palette_target, t);
            apply_palette(ctx, &self.palette);
            if raw >= 0.999 {
                self.palette = self.input.palette_target;
                apply_palette(ctx, &self.palette);
                self.input.palette_anim_at = None;
            } else {
                ctx.request_repaint();
            }
        }

        // Debounced auto-save (~1.4s after last keystroke)
        self.tick_task_notifications();
        let mut debounce_remaining = None;
        if self.should_auto_save_note() {
            if let Some(t) = self.note.last_edit_at {
                match compute_debounce_remaining(t.elapsed(), Duration::from_millis(1400)) {
                    None => self.save_current_note(),
                    rem => debounce_remaining = min_some_duration(debounce_remaining, rem),
                }
            }
        }
        if self.active_collection.dirty && !self.active_collection.external_conflict {
            if let Some(t) = self.active_collection.last_edit_at {
                match compute_debounce_remaining(t.elapsed(), Duration::from_millis(1200)) {
                    None => self.save_current_collection(),
                    rem => debounce_remaining = min_some_duration(debounce_remaining, rem),
                }
            }
        }
        if self.active_canvas.dirty && !self.active_canvas.external_conflict {
            if let Some(t) = self.active_canvas.last_edit_at {
                match compute_debounce_remaining(t.elapsed(), Duration::from_millis(1200)) {
                    None => self.save_current_canvas(),
                    rem => debounce_remaining = min_some_duration(debounce_remaining, rem),
                }
            }
        }
        if self.active_storyboard.dirty && !self.active_storyboard.external_conflict {
            if let Some(t) = self.active_storyboard.last_edit_at {
                match compute_debounce_remaining(t.elapsed(), Duration::from_millis(1200)) {
                    None => self.save_current_storyboard(),
                    rem => debounce_remaining = min_some_duration(debounce_remaining, rem),
                }
            }
        }
        if self
            .split
            .right
            .as_ref()
            .is_some_and(|r| r.is_dirty() && !r.has_external_conflict())
        {
            if let Some(t) = self.split.right.as_ref().and_then(|r| r.last_edit_at()) {
                match compute_debounce_remaining(t.elapsed(), Duration::from_millis(1200)) {
                    None => self.save_split_pane(),
                    rem => debounce_remaining = min_some_duration(debounce_remaining, rem),
                }
            }
        }
        if let Some(remaining) = debounce_remaining {
            ctx.request_repaint_after(remaining);
        }

        // Optional background auto-sync
        #[cfg(debug_assertions)]
        let running_shots = self.shot_runner.is_some();
        #[cfg(not(debug_assertions))]
        let running_shots = false;

        if !running_shots {
            self.schedule_auto_sync(ctx);
        }

        // 启动 10 秒后再做自动更新检查：让首屏渲染与索引/词典加载先完成，
        // 避免 GitHub 请求的线程与启动期磁盘 I/O 竞争（体感启动更快）。
        if !running_shots {
            if let Some(at) = self.startup_update_check_at {
                if Instant::now() >= at {
                    self.startup_update_check_at = None;
                    self.update_worker.start_check(
                        self.config.include_prerelease_updates,
                        true,
                        self.config.language,
                        ctx.clone(),
                    );
                } else {
                    ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
                }
            }
        }

        if let Some(at) = self.note.copied_code_at {
            let elapsed = at.elapsed();
            if elapsed >= Duration::from_secs(2) {
                self.note.copied_code_hash = None;
                self.note.copied_code_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_secs(2).saturating_sub(elapsed));
            }
        }

        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if self.sync_worker.is_busy() {
            if !minimized {
                let dt = ctx.input(|i| i.stable_dt.min(0.1));
                self.sync_ui.sync_angle =
                    (self.sync_ui.sync_angle + dt * 5.2) % std::f32::consts::TAU;
                ctx.request_repaint_after(Duration::from_millis(42));
            }
        } else {
            self.sync_ui.sync_angle = 0.0;
        }

        // 图片纹理缓存上限按窗口分辨率折算：全高分辨率纹理数量与
        // 视口面积正相关，1080p 以下窗口收紧到 64MB，避免低端机
        // 固定 192MB 上限偏高。窗口尺寸变化时自动跟随调整。
        let vp_rect = ctx.viewport_rect();
        let vp_pixels = (vp_rect.width() * vp_rect.height()) as usize;
        let base_budget = crate::ui::image_cache::MAX_IMAGE_VRAM_BYTES;
        let min_budget = base_budget / 3;
        let scale = (vp_pixels as f32 / (1920.0 * 1080.0))
            .sqrt()
            .clamp(0.334, 1.5);
        let vram_budget = (base_budget as f32 * scale)
            .round()
            .clamp(min_budget as f32, base_budget as f32) as usize;
        self.image_cache.set_vram_budget(vram_budget);

        self.render_workspace_frame(ui);

        self.input.fps_last_cpu_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        if self.config.show_fps_overlay {
            let fps = if self.input.fps_ema_ms > 0.01 {
                1000.0 / self.input.fps_ema_ms
            } else {
                0.0
            };
            let label = format!("{fps:.0} FPS · {:.1} ms", self.input.fps_last_cpu_ms);
            egui::Area::new(egui::Id::unique("krono_fps_overlay"))
                .order(egui::Order::Foreground)
                .interactable(false)
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-10.0, -8.0))
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(crate::ui::motion::with_alpha(
                            self.palette.bg_elevated,
                            0.86,
                        ))
                        .stroke(egui::Stroke::new(1.0, self.palette.border_subtle))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(label)
                                    .font(crate::ui::theme::font_mono(11.0))
                                    .color(self.palette.text_secondary),
                            );
                        });
                });
        }

        if ctx.has_requested_repaint() {
            if let Some(remaining) =
                compute_frame_pace_sleep(self.config.frame_rate_mode, frame_start.elapsed())
            {
                std::thread::sleep(remaining);
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_window_geometry();
        let _ = self.flush_unsaved_documents();
        self.persist_scratchpad_draft();
        #[cfg(debug_assertions)]
        if self.shot_runner.is_some() {
            return;
        }
        if !self.modals.first_run_open {
            let _ = self.config.save();
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DirtyCaches(u8);

/// Post-commit bookkeeping for any successful local write, rename, or delete on disk.
pub(in crate::app) struct LocalCommit<'a> {
    pub baseline: Option<(&'a str, String)>,
    pub dirty_caches: DirtyCaches,
}

impl<'a> LocalCommit<'a> {
    pub fn with_baseline(rel_path: &'a str, blob_sha: String, dirty_caches: DirtyCaches) -> Self {
        Self {
            dirty_caches,
            ..Self::baseline_only(rel_path, blob_sha)
        }
    }

    pub const fn caches(dirty_caches: DirtyCaches) -> Self {
        Self {
            baseline: None,
            dirty_caches,
        }
    }

    pub fn baseline_only(rel_path: &'a str, blob_sha: String) -> Self {
        Self {
            baseline: Some((rel_path, blob_sha)),
            dirty_caches: DirtyCaches::NONE,
        }
    }
}

impl DirtyCaches {
    pub const NONE: Self = Self(0);

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const NOTES: Self = Self(1 << 0);
    pub const COLLECTIONS: Self = Self(1 << 1);
    pub const TASKS: Self = Self(1 << 2);
    pub const FOLDERS: Self = Self(1 << 3);
    pub const LINKS: Self = Self(1 << 4);
    pub const TAGS: Self = Self(1 << 5);
    pub const SYNC: Self = Self(1 << 6);
    pub const ALL: Self = Self(0b0111_1111);

    pub const NOTE_CONTENT_SAVE: Self =
        Self(Self::NOTES.0 | Self::TASKS.0 | Self::LINKS.0 | Self::TAGS.0 | Self::SYNC.0);
    pub const COLLECTION_SAVE: Self = Self(Self::COLLECTIONS.0 | Self::SYNC.0);
    pub const CANVAS_SAVE: Self = Self(Self::COLLECTIONS.0 | Self::LINKS.0 | Self::SYNC.0);
    pub const TASK_TOGGLE: Self = Self(Self::NOTES.0 | Self::TASKS.0 | Self::SYNC.0);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__app__mod__tests.rs"]
mod tests;

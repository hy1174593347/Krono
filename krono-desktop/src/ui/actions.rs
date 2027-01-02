//! Domain-scoped UI actions.
//!
//! Widgets still push `Vec<UiAction>`; each domain enum converts with `.into()`
//! so the dispatcher can delegate to one handler per feature area.

//! 动作注册：菜单与命令面板的动作定义。（AI 补充的中文注释）
use krono_core::collection::CollectionViewKind;
use krono_core::daily::SimpleDate;
use krono_core::english::ReviewRating;
use krono_core::note::NoteStatus;

use super::english::state::EnglishTab;
use super::{
    CreateItemKind, EditorMode, NavTarget, SettingsTab, SidebarModule, TagFilterMode, ViewMode,
};

#[derive(Clone, Debug)]
/// 枚举：笔记 Action。
pub enum NoteAction {
    OpenNote(String),
    /// Opens a read-only preview in the floating window above any view.
    OpenFloatingNote(String),
    CreateNote {
        title: String,
        status: Option<NoteStatus>,
        tags: Vec<String>,
    },
    OpenOrCreateWikilink(String),
    SaveCurrentNote,
    CommitCurrentNoteTitle,
    UpdateNoteStatus {
        path: String,
        status: Option<NoteStatus>,
    },
    MoveNoteInBoard {
        path: String,
        status: NoteStatus,
        insert_before: Option<String>,
    },
    ShiftNoteInBoard {
        path: String,
        delta: isize,
    },
    OpenOrCreateDailyNote(SimpleDate),
    /// Right-click on a calendar day: delete the daily note for that date.
    DeleteDailyNote(SimpleDate),
    OpenTodayNote,
    ToggleCalendar,
    SetTagFilter(Option<String>),
    ToggleTagFilter(String),
    SetTagFilterMode(TagFilterMode),
    ClearTagFilters,
    CreateNextEnglishLesson {
        open_note: bool,
    },
    OpenEnglishVocabulary,
    PickImageForEditor,
    ExtractSelectionToNote {
        start_char: usize,
        end_char: usize,
    },
    JumpToHeading {
        path: Option<String>,
        line: usize,
        text: String,
    },
}

#[derive(Clone, Debug)]
/// 枚举：任务 Action。
pub enum TaskAction {
    SendTaskToBoard {
        task_idx: usize,
        board_path: String,
        move_task: bool,
    },
    ToggleTask(usize),
    ToggleVaultTask {
        path: String,
        task_idx: usize,
    },
    CarryOverDailyTasks,
    GenerateWeeklyReview,
    ConvertTaskToNote {
        source_path: String,
        task_idx: usize,
    },
    QuickAddDailyTask(String),
}

#[derive(Clone, Debug)]
/// 枚举：集合 Action。
pub enum CollectionAction {
    ConvertRecordToNote {
        record_id: String,
    },
    CreateMediaReviewNote(String),
    OpenTmdbSearch,
    RequestTmdbRecommendations,
    RequestTmdbSimilar {
        kind: crate::sync::tmdb::TmdbMediaKind,
        tmdb_id: String,
    },
    RequestTmdbByGenres {
        kind: crate::sync::tmdb::TmdbMediaKind,
        genre_keys: Vec<u32>,
    },
    TmdbSearch(String),
    TmdbAddMedia {
        item: crate::sync::tmdb::TmdbSearchItem,
        status_opt: String,
    },
    BookSearch(String),
    AddBookMedia {
        item: crate::sync::tmdb::BookSearchItem,
        status_opt: String,
    },
    OpenCollection(String),
    CreateCollection {
        title: String,
        kind: CollectionViewKind,
    },
    SetCollectionView(CollectionViewKind),
    SaveCurrentCollection,
    MarkCollectionDirty,
    CollectionExternalReload,
    CollectionExternalKeepMine,
    CollectionExternalSaveConflictCopy,
    CreateLinkedBoardForCurrentNote,
    EmbeddedBoard(super::embedded_board::EmbeddedBoardAction),
}

#[derive(Clone, Debug)]
/// 枚举：画布 Action。
pub enum CanvasAction {
    OpenCanvas(String),
    SaveCurrentCanvas,
    MarkCanvasDirty,
    CanvasExternalReload,
    CanvasExternalKeepMine,
    CanvasExternalSaveConflictCopy,
    ExportCanvasToMarkdown,
    ConvertCanvasCardToNote {
        node_id: String,
        custom_title: String,
    },
    PickImageForCanvas,
    PasteClipboardImage,
}

#[derive(Clone, Debug)]
/// 枚举：分镜 Action。
pub enum StoryboardAction {
    CreateStoryboardFromTemplate(krono_core::storyboard::StoryboardTemplate),
    SyncOrOpenLinkedMarkdown,
    OpenLinkedMarkdownInSplit,
    PullLinkedMarkdown,
    PickShotImage { scene_idx: usize, shot_idx: usize },
    ClearShotImage { scene_idx: usize, shot_idx: usize },
    OpenStoryboard(String),
    CreateStoryboard,
    BackToLibrary,
    DuplicateStoryboard(String),
    DeleteStoryboard(String),
    MarkStoryboardDirty,
    ExportStoryboardToMarkdown,
}

#[derive(Clone, Debug)]
/// 枚举：库 Action。
pub enum VaultAction {
    OpenCreateModalInFolder(String),
    CreateInFolder {
        folder: String,
        kind: CreateItemKind,
    },
    StartCreateSubfolder(String),
    DeleteFolder(String),
    RefreshAssetAudit,
    DeleteUnusedAssets,
    DeleteSingleAsset(String),
    StartRename(String),
    DuplicateNote(String),
    RequestDelete(String),
    /// Restore a `.trash` entry back into the vault.
    TrashRestore(String),
    /// Restore every top-level `.trash` entry back into the vault.
    TrashRestoreAll,
    /// Permanently delete a `.trash` entry.
    TrashPurge(String),
    /// Empty the whole `.trash` directory.
    TrashEmptyAll,
    TogglePin(String),
    ToggleFolder(String),
    ApplyVaultDir(String),
    OpenVaultFolder,
    RebuildIndex,
    ExternalReloadFromDisk,
    ExternalKeepMine,
    ExternalSaveConflictCopy,
    OpenGlobalReplace,
    OpenTagRename(Option<String>),
    TogglePinFolder(String),
    CollapseAllFolders,
    ReorderFolderRelative {
        parent_prefix: String,
        folder_path: String,
        target_folder: String,
        place_after: bool,
    },
    MoveFolderToFolder {
        src_folder: String,
        dest_parent: String,
    },
    MoveItemToFolder {
        path: String,
        target_folder: String,
    },
    ExportNoteHtml,
    ExportNotePdf,
    ExportNoteAsPdf(String),
    ExportNoteAsMarkdown(String),
    SaveVaultMapLayout,
}

#[derive(Clone, Debug)]
/// 枚举：同步 Action。
pub enum SyncAction {
    SyncNow,
    GitCommit {
        push: bool,
    },
    GitRefresh,
    GitPull,
    GitPush,
    GitFetch,
    GitStash,
    GitStashesLoad,
    GitStashApply {
        index: usize,
        pop: bool,
    },
    GitStashDrop {
        index: usize,
    },
    GitBranchesLoad,
    GitCheckout {
        branch: String,
    },
    GitDeleteBranch {
        branch: String,
    },
    GitCreateBranch,
    GitTagsLoad,
    GitRemotesLoad,
    GitWorktreesLoad,
    GitLogLoad,
    /// winc parity: pull from a chosen remote/branch.
    GitPullFrom {
        remote: String,
        branch: String,
    },
    /// winc parity: push the current branch to a chosen remote.
    GitPushTo {
        remote: String,
        branch: String,
    },
    /// winc parity: fetch from one remote.
    GitFetchRemote {
        remote: String,
    },
    /// winc parity: add a remote (name + url).
    GitRemoteAdd {
        name: String,
        url: String,
    },
    /// winc parity: remove a remote by name.
    GitRemoteRemove {
        name: String,
    },
    /// winc parity: discard checked (or all) changes.
    GitDiscard {
        all: bool,
    },
    GitRevertFiles {
        paths: Vec<String>,
    },
    TestGitHubConnection,
    SaveGitHubToken,
    DeleteGitHubToken,
    SaveTmdbToken,
    DeleteTmdbToken,
    CheckForUpdates,
    InstallUpdate,
    LoadNoteHistory(String),
    SelectHistoryVersion {
        path: String,
        sha: String,
    },
    RestoreHistoryVersion {
        path: String,
        content: String,
    },
}

#[derive(Clone, Debug)]
/// 枚举：Crypto Action。
pub enum CryptoAction {
    OpenCreateEncryptedNote,
    OpenEncryptCurrentNote,
    OpenUnlockModal(String),
    LockVaultNow,
    CopySecretToClipboard(String),
}

#[derive(Clone, Debug)]
/// 枚举：外壳 Action。
pub enum ShellAction {
    NavBack,
    NavForward,
    OpenNavTarget(NavTarget),
    CloseRecentTab(NavTarget),
    /// 关闭除指定标签页外的所有其他标签页（右键菜单"关闭其他标签页"）。
    CloseOtherRecentTabs(NavTarget),
    /// 关闭所有标签页（右键菜单"关闭所有标签页"）。
    CloseAllRecentTabs,
    SetViewMode(ViewMode),
    ReturnToNotesTab,
    SetEditorMode(EditorMode),
    MobileShowNotesList,
    OpenCreateModal(Option<CreateItemKind>),
    CreateFromModal {
        kind: CreateItemKind,
        title: String,
        folder: String,
        preset_id: String,
    },
    ToggleSidebar,
    ToggleInspector,
    ToggleTheme,
    ToggleLang,
    OpenPalette,
    OpenScratchpad,
    OpenSettings(SettingsTab),
    OpenMarkdownHelp,
    CloseSettings,
    MarkDirty,
    ToastInfo(String),
    OpenSidebarModule(SidebarModule),
    ToggleSidebarModules,
    /// Collapse/expand the SPACES section of the sidebar.
    ToggleSpacesCollapse,
    CopyText(String),
    /// Open a directory in the system file manager (winc "Open folder").
    OpenInFolder(String),
    ConfigChanged,
    OpenGraphForNode(String),
    OpenImageLightbox(String),
    AddWordToDictionary(String),
    AdjustUiZoom(f32),
    ResetUiZoom,
    ToggleZenMode,
    TogglePinTab(NavTarget),
    ReorderRecentTab {
        target: NavTarget,
        to_index: usize,
    },
    OpenInSplit(NavTarget),
    ToggleSplitRight,
    CloseSplit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 枚举：Action Pane。
pub enum ActionPane {
    Main,
    SplitRight,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 结构体：Document Action Target。
pub struct DocumentActionTarget {
    pub pane: ActionPane,
    pub path: String,
}

/// Transport wrapper kept by every widget signature (`Vec<UiAction>`).
#[derive(Clone, Debug)]
pub enum UiAction {
    Bound {
        target: DocumentActionTarget,
        action: Box<UiAction>,
    },
    Note(NoteAction),
    Task(TaskAction),
    Collection(CollectionAction),
    Canvas(CanvasAction),
    Storyboard(StoryboardAction),
    Vault(VaultAction),
    Sync(SyncAction),
    Crypto(CryptoAction),
    Shell(ShellAction),
    English(EnglishAction),
    Mindmap(MindmapAction),
}

#[derive(Clone, Debug, PartialEq)]
/// 枚举：思维导图 Action。
pub enum MindmapAction {
    SaveCurrentMindmap,
}

impl From<MindmapAction> for UiAction {
    fn from(action: MindmapAction) -> Self {
        Self::Mindmap(action)
    }
}

#[derive(Clone, Debug)]
/// 枚举：English Action。
pub enum EnglishAction {
    SelectTab(EnglishTab),
    AddWord {
        en: String,
        ru: String,
        example_en: String,
        example_ru: String,
        tag: String,
    },
    UpdateWord {
        id: String,
        en: String,
        ru: String,
        example_en: String,
        example_ru: String,
        tag: String,
    },
    DeleteWord(String),
    UndoDeleteWord,
    RateWord {
        id: String,
        rating: ReviewRating,
    },
    UndoLastReview,
    SetDailyGoal(u32),
    BulkImport(String),
    TakeFromPack {
        pack_id: String,
        count: usize,
    },
    TakeNextNewWords(usize),
    ImportLessonVocab {
        lesson_path: String,
        lesson_title: String,
    },
    OpenLesson(String),
    CreateLesson,
    TogglePinLesson(String),
}

impl UiAction {
    /// 判断是否 document scoped。
    pub fn is_document_scoped(&self) -> bool {
        matches!(
            self,
            Self::Bound { .. }
                | Self::Shell(ShellAction::MarkDirty)
                | Self::Note(
                    NoteAction::SaveCurrentNote
                        | NoteAction::CommitCurrentNoteTitle
                        | NoteAction::ExtractSelectionToNote { .. }
                        | NoteAction::PickImageForEditor
                )
                | Self::Task(TaskAction::ToggleTask(_))
                | Self::Vault(
                    VaultAction::ExternalReloadFromDisk
                        | VaultAction::ExternalKeepMine
                        | VaultAction::ExternalSaveConflictCopy
                )
                | Self::Collection(
                    CollectionAction::SaveCurrentCollection
                        | CollectionAction::MarkCollectionDirty
                        | CollectionAction::CollectionExternalReload
                        | CollectionAction::CollectionExternalKeepMine
                        | CollectionAction::CollectionExternalSaveConflictCopy
                        | CollectionAction::SetCollectionView(_)
                        | CollectionAction::CreateLinkedBoardForCurrentNote
                        | CollectionAction::ConvertRecordToNote { .. }
                        | CollectionAction::CreateMediaReviewNote(_)
                        | CollectionAction::TmdbAddMedia { .. }
                        | CollectionAction::AddBookMedia { .. }
                )
                | Self::Canvas(
                    CanvasAction::SaveCurrentCanvas
                        | CanvasAction::MarkCanvasDirty
                        | CanvasAction::CanvasExternalReload
                        | CanvasAction::CanvasExternalKeepMine
                        | CanvasAction::CanvasExternalSaveConflictCopy
                        | CanvasAction::ExportCanvasToMarkdown
                        | CanvasAction::ConvertCanvasCardToNote { .. }
                        | CanvasAction::PickImageForCanvas
                        | CanvasAction::PasteClipboardImage
                )
                | Self::Storyboard(
                    StoryboardAction::MarkStoryboardDirty
                        | StoryboardAction::ExportStoryboardToMarkdown
                        | StoryboardAction::SyncOrOpenLinkedMarkdown
                        | StoryboardAction::OpenLinkedMarkdownInSplit
                        | StoryboardAction::PullLinkedMarkdown
                        | StoryboardAction::PickShotImage { .. }
                        | StoryboardAction::ClearShotImage { .. }
                )
        )
    }

    /// bind 转换到 document。
    pub fn bind_to_document(self, pane: ActionPane, path: impl Into<String>) -> Self {
        if matches!(self, Self::Bound { .. }) || !self.is_document_scoped() {
            return self;
        }
        Self::Bound {
            target: DocumentActionTarget {
                pane,
                path: path.into(),
            },
            action: Box::new(self),
        }
    }

    /// bind 全部转换到 document。
    pub fn bind_all_to_document(
        actions: Vec<Self>,
        pane: ActionPane,
        path: Option<&str>,
    ) -> Vec<Self> {
        let Some(path) = path else {
            return actions;
        };
        actions
            .into_iter()
            .map(|a| a.bind_to_document(pane, path))
            .collect()
    }
}

impl From<EnglishAction> for UiAction {
    fn from(action: EnglishAction) -> Self {
        Self::English(action)
    }
}

impl From<NoteAction> for UiAction {
    fn from(action: NoteAction) -> Self {
        Self::Note(action)
    }
}

impl From<TaskAction> for UiAction {
    fn from(action: TaskAction) -> Self {
        Self::Task(action)
    }
}

impl From<CollectionAction> for UiAction {
    fn from(action: CollectionAction) -> Self {
        Self::Collection(action)
    }
}

impl From<CanvasAction> for UiAction {
    fn from(action: CanvasAction) -> Self {
        Self::Canvas(action)
    }
}

impl From<StoryboardAction> for UiAction {
    fn from(action: StoryboardAction) -> Self {
        Self::Storyboard(action)
    }
}

impl From<VaultAction> for UiAction {
    fn from(action: VaultAction) -> Self {
        Self::Vault(action)
    }
}

impl From<SyncAction> for UiAction {
    fn from(action: SyncAction) -> Self {
        Self::Sync(action)
    }
}

impl From<CryptoAction> for UiAction {
    fn from(action: CryptoAction) -> Self {
        Self::Crypto(action)
    }
}

impl From<ShellAction> for UiAction {
    fn from(action: ShellAction) -> Self {
        Self::Shell(action)
    }
}

//! 界面模块入口：视图枚举与公共类型。（AI 补充的中文注释）
use crate::config::SlashTrigger;
pub use actions::*;
pub use canvas as canvas_view;
pub use collection as collection_view;
use krono_core::collection::CollectionViewKind;
use krono_core::daily::SimpleDate;
use krono_core::note::NoteStatus;
use serde::Deserialize;
use serde::Serialize;
use std::collections::HashSet;

/// 模块：actions。
pub mod actions;
/// 模块：bg art。
pub mod bg_art;
/// 模块：看板 dnd。
pub mod board_dnd;
/// 模块：看板 view。
pub mod board_view;
/// 模块：批量 modals。
pub mod bulk_modals;
/// 模块：日历 widget。
pub mod calendar_widget;
/// 模块：画布。
pub mod canvas;
/// 模块：code 高亮。
pub mod code_highlight;
/// 模块：集合。
pub mod collection;
/// 模块：集合看板。
pub mod collection_board;
/// 模块：集合画廊。
pub mod collection_gallery;
/// 模块：command 调色板。
pub mod command_palette;
/// 模块：components。
pub mod components;
/// 模块：dialogs。
pub mod dialogs;
/// 模块：editor view。
pub mod editor_view;
/// 模块：embedded 看板。
pub mod embedded_board;
/// 模块：空 state。
pub mod empty_state;
/// 模块：english。
pub mod english;
/// 模块：floating 笔记。
pub mod floating_note;
/// 模块：Git 面板。
pub mod git_panel;
/// 模块：关系图 view。
pub mod graph_view;
/// 模块：历史 view。
pub mod history_view;
/// 模块：icons。
pub mod icons;
/// 模块：图片缓存。
pub mod image_cache;
/// 模块：inspector。
pub mod inspector;
/// 模块：live 表格。
pub mod live_table;
/// 模块：markdown assist。
pub mod markdown_assist;
/// 模块：markdown editor。
pub mod markdown_editor;
/// 模块：markdown 预览。
pub mod markdown_preview;
/// 模块：思维导图。
pub mod mindmap;
/// 模块：mobile nav。
pub mod mobile_nav;
/// 模块：motion。
pub mod motion;
/// 模块：scratchpad。
pub mod scratchpad;
/// 模块：设置。
pub mod settings;
/// 模块：侧边栏。
pub mod sidebar;
/// 模块：分镜。
pub mod storyboard;
/// 模块：标签页 switcher。
pub mod tab_switcher;
/// 模块：表格 view。
pub mod table_view;
/// 模块：tasks view。
pub mod tasks_view;
/// 模块：主题。
pub mod theme;
/// 模块：标题栏。
pub mod titlebar;
/// 模块：topbar。
pub mod topbar;
/// 模块：trash view。
pub mod trash_view;
/// 模块：库 map view。
pub mod vault_map_view;
/// 模块：库 modals。
pub mod vault_modals;
/// 模块：视口 2d。
pub mod viewport_2d;
/// 模块：双向链接 peek。
pub mod wikilink_peek;

/// 设置帧对话框打开。
pub fn set_frame_modal_open(ctx: &eframe::egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(eframe::egui::Id::unique("krono_frame_modal_open"), open));
}

/// One-frame shield: modal backdrops ignore pointer clicks on this frame.
/// A menu item that opens a modal is clicked while the pointer is over the
/// popup; without the shield that same click lands on the full-screen backdrop
/// that appears in the very next frame and instantly dismisses the dialog.
pub fn skip_modal_backdrop_clicks(ctx: &eframe::egui::Context) {
    ctx.data_mut(|d| d.insert_temp(eframe::egui::Id::unique("krono_skip_backdrop_click"), true));
}

/// take skip backdrop clicks。
pub fn take_skip_backdrop_clicks(ctx: &eframe::egui::Context) -> bool {
    let id = eframe::egui::Id::unique("krono_skip_backdrop_click");
    let active = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if active {
        ctx.data_mut(|d| {
            d.insert_temp(id, false);
        });
    }
    active
}

/// 判断是否帧对话框打开。
pub fn is_frame_modal_open(ctx: &eframe::egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(eframe::egui::Id::unique("krono_frame_modal_open")))
        .unwrap_or(false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 枚举：布局 Class。
pub enum LayoutClass {
    Desktop, // >= 900.0
    Compact, // 600.0 .. 900.0
    Mobile,  // < 600.0
}

impl LayoutClass {
    /// 转换自宽度。
    pub fn from_width(w: f32) -> Self {
        if w >= 900.0 {
            Self::Desktop
        } else if w >= 600.0 {
            Self::Compact
        } else {
            Self::Mobile
        }
    }

    /// 判断是否 mobile。
    pub fn is_mobile(self) -> bool {
        self == Self::Mobile
    }

    /// 判断是否 desktop。
    pub fn is_desktop(self) -> bool {
        self == Self::Desktop
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 枚举：View Mode。
pub enum ViewMode {
    Editor,
    Tasks,
    Table,
    Board,
    Graph,
    Overview,
    Mindmap,
    Collection,
    Canvas,
    Storyboard,
    English,
    Git,
    /// Trash viewer: lists the contents of the vault `.trash` directory.
    Trash,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 枚举：Nav Target。
pub enum NavTarget {
    Note(String),
    Collection(String),
    Canvas(String),
    Storyboard(String),
    View(ViewMode),
}

#[derive(Clone, Debug)]
/// 结构体：最近标签页 Item。
pub struct RecentTabItem {
    pub target: NavTarget,
    pub title: String,
    pub kind: krono_core::path::VaultFileKind,
    pub active: bool,
    pub pinned: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// 枚举：创建 Item 类别。
pub enum CreateItemKind {
    #[default]
    Note,
    Board,
    Table,
    Canvas,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
/// 枚举：Pages 类别筛选。
pub enum PagesKindFilter {
    #[default]
    All,
    Notes,
    Boards,
    Tables,
    Canvases,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
/// 枚举：Pages 排序 Order。
pub enum PagesSortOrder {
    #[default]
    NameAsc,
    ModifiedDesc,
    NameDesc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
/// 枚举：侧边栏树标签页。
pub enum SidebarTreeTab {
    #[default]
    Files,
    Tags,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
/// 枚举：标签筛选 Mode。
pub enum TagFilterMode {
    #[default]
    Any,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
/// 枚举：Focus Zone。
pub enum FocusZone {
    #[default]
    Editor,
    Sidebar,
    Inspector,
}

#[derive(Clone, Debug, Default)]
/// 结构体：Keyboard Nav State。
pub struct KeyboardNavState {
    pub focus_zone: FocusZone,
    pub sidebar_selected_key: Option<String>,
}

/// 笔记 matches 标签 filters。
pub fn note_matches_tag_filters(
    note_tags: &[String],
    active_tags: &[String],
    mode: TagFilterMode,
) -> bool {
    if active_tags.is_empty() {
        return true;
    }
    let has_tag = |target: &str| {
        let t_low = target.to_lowercase();
        note_tags.iter().any(|nt| nt.to_lowercase() == t_low)
    };
    match mode {
        TagFilterMode::Any => active_tags.iter().any(|t| has_tag(t)),
        TagFilterMode::All => active_tags.iter().all(|t| has_tag(t)),
    }
}

/// 结构体：Pages 树 Ui State。
pub struct PagesTreeUiState<'a> {
    pub vault_revision: u64,
    pub filter: &'a mut PagesKindFilter,
    pub sort: &'a mut PagesSortOrder,
    pub filter_open: &'a mut bool,
    pub tree_tab: &'a mut SidebarTreeTab,
    pub show_system_folders: &'a mut bool,
    pub tag_query: &'a mut String,
    pub tag_mode: &'a mut TagFilterMode,
    pub active_tags: &'a [String],
    pub kb_nav: &'a mut KeyboardNavState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 枚举：Editor Mode。
pub enum EditorMode {
    Edit,
    Split,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
/// 枚举：表格排序。
pub enum TableSort {
    ModifiedDesc,
    ModifiedAsc,
    TitleAsc,
    TitleDesc,
    StatusAsc,
    StatusDesc,
    TagsAsc,
    TagsDesc,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
/// 枚举：看板排序。
pub enum BoardSort {
    #[default]
    Manual,
    ModifiedDesc,
    ModifiedAsc,
    TitleAsc,
    TitleDesc,
}

#[derive(Clone, Copy, Debug)]
/// 结构体：表格 Column Widths。
pub struct TableColumnWidths {
    pub name: f32,
    pub status: f32,
    pub tags: f32,
    pub path: f32,
    pub modified: f32,
}

impl Default for TableColumnWidths {
    fn default() -> Self {
        Self {
            name: 260.0,
            status: 140.0,
            tags: 180.0,
            path: 180.0,
            modified: 110.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 枚举：侧边栏 Module。
pub enum SidebarModule {
    MediaLibrary,
    English,
    Storyboard,
    Git,
    Trash,
}

#[derive(Clone, Debug)]
/// 结构体：侧边栏 Modules State。
pub struct SidebarModulesState {
    pub show_block: bool,
    /// SPACES section is collapsed (calendar + module rows hidden).
    pub spaces_collapsed: bool,
    pub show_media_library: bool,
    pub show_english: bool,
    pub show_storyboard: bool,
    pub study_language: String,
    pub nav_tasks: bool,
    pub nav_graph: bool,
    pub nav_overview: bool,
    pub custom_titlebar: bool,
    pub git_repo_present: bool,
    pub show_git: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 枚举：设置标签页。
pub enum SettingsTab {
    General,
    Appearance,
    Editor,
    Shortcuts,
    Storage,
    GitHub,
    About,
    MarkdownHelp,
}

#[derive(Clone, Copy, Debug)]
/// 结构体：Editor Prefs。
pub struct EditorPrefs {
    pub font_size: f32,
    pub heading_serif: bool,
    pub max_width: f32,
    pub show_footer: bool,
    pub md_slash_menu: bool,
    pub md_wikilink_autocomplete: bool,
    pub md_auto_lists: bool,
    pub md_auto_pairs: bool,
    /// True when this pane renders the WYSIWYG reading view: every markdown
    /// syntax marker is hidden regardless of caret position. Set by
    /// render_editor_view from the editor mode; false in Source/Split.
    pub md_wysiwyg: bool,
    pub spellcheck: bool,
    pub md_show_toolbar: bool,
    #[allow(dead_code)] // Consumed by the selection toolbar in Track 4C.
    pub editor_toolbar_mode: crate::config::EditorToolbarMode,
    pub md_show_minimap: bool,
    pub md_slash_trigger: SlashTrigger,
    pub zen_mode: bool,
    pub pane_salt: &'static str,
}

/// 结构体：日历 Ui State。
pub struct CalendarUiState<'a> {
    pub open: bool,
    pub year: &'a mut i32,
    pub month: &'a mut u32,
    pub today: SimpleDate,
    pub daily_dates: &'a HashSet<SimpleDate>,
}

#[derive(Clone, Copy)]
/// 结构体：同步 Ui State。
pub struct SyncUiState<'a> {
    pub busy: bool,
    pub angle: f32,
    pub configured: bool,
    pub status_text: &'a str,
    pub pending_changes: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// 结构体：库 Counts。
pub struct VaultCounts {
    pub notes: usize,
    pub boards: usize,
    pub tables: usize,
    pub canvases: usize,
    pub tags: usize,
    pub links: usize,
}

impl VaultCounts {
    #[allow(dead_code)]
    /// 总计 items。
    pub fn total_items(&self) -> usize {
        self.notes + self.boards + self.tables + self.canvases
    }
}

/// 结构体：Editor Doc State。
pub struct EditorDocState<'a> {
    pub selected_path: Option<&'a str>,
    pub title: &'a mut String,
    pub status: &'a mut Option<NoteStatus>,
    pub tags: &'a mut Vec<String>,
    pub pinned: &'a mut bool,
    pub extra_lines: &'a mut Vec<(String, String)>,
    pub body: &'a mut String,
    pub modified: i64,
    pub external_conflict: bool,
}

#[derive(Clone, Copy)]
/// 结构体：Topbar Doc Context。
pub struct TopbarDocContext<'a> {
    #[allow(dead_code)] // Consumed by the new topbar in Track 4A.
    pub mode_switcher_style: crate::config::EditorModeSwitcherStyle,
    pub selected_note_path: Option<&'a str>,
    pub note_title: &'a str,
    pub active_collection_path: Option<&'a str>,
    pub collection_title: &'a str,
    pub collection_view: CollectionViewKind,
    pub active_canvas_path: Option<&'a str>,
    pub canvas_title: &'a str,
    pub mindmap_title: &'a str,
    pub notes: &'a [krono_core::note::NoteMeta],
    pub collections: &'a [crate::storage::index::CollectionMeta],
}

#[derive(Clone, Debug)]
/// 结构体：Workspace 拖拽负载。
pub struct WorkspaceDragPayload {
    pub path: String,
    pub kind: krono_core::path::VaultFileKind,
}

#[derive(Clone, Debug)]
/// 结构体：待处理 Workspace 放下。
pub struct PendingWorkspaceDrop {
    pub payload: WorkspaceDragPayload,
    pub pos: eframe::egui::Pos2,
}

fn workspace_drag_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("krono_workspace_drag_payload")
}

fn workspace_drop_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("krono_workspace_pending_drop")
}

/// 设置活动 workspace 拖拽。
pub fn set_active_workspace_drag(ctx: &eframe::egui::Context, payload: WorkspaceDragPayload) {
    ctx.data_mut(|d| d.insert_temp(workspace_drag_id(), payload));
}

/// 活动 workspace 拖拽。
pub fn active_workspace_drag(ctx: &eframe::egui::Context) -> Option<WorkspaceDragPayload> {
    ctx.data(|d| d.get_temp::<WorkspaceDragPayload>(workspace_drag_id()))
}

/// publish workspace 放下。
pub fn publish_workspace_drop(
    ctx: &eframe::egui::Context,
    payload: WorkspaceDragPayload,
    pos: eframe::egui::Pos2,
) {
    ctx.data_mut(|d| {
        d.remove::<WorkspaceDragPayload>(workspace_drag_id());
        d.insert_temp(workspace_drop_id(), PendingWorkspaceDrop { payload, pos });
    });
}

/// take workspace 放下 in。
pub fn take_workspace_drop_in(
    ctx: &eframe::egui::Context,
    rect: eframe::egui::Rect,
) -> Option<PendingWorkspaceDrop> {
    let pending = ctx.data(|d| d.get_temp::<PendingWorkspaceDrop>(workspace_drop_id()))?;
    if rect.contains(pending.pos) {
        ctx.data_mut(|d| d.remove::<PendingWorkspaceDrop>(workspace_drop_id()));
        Some(pending)
    } else {
        None
    }
}

/// 清空 workspace 拖拽帧。
pub fn clear_workspace_drag_frame(ctx: &eframe::egui::Context) {
    if !ctx.input(|i| i.pointer.primary_down()) {
        ctx.data_mut(|d| {
            d.remove::<WorkspaceDragPayload>(workspace_drag_id());
            d.remove::<PendingWorkspaceDrop>(workspace_drop_id());
        });
    }
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__ui__mod__tests.rs"]
mod tests;

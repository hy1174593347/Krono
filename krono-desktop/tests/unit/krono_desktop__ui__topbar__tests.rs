// krono_desktop 的 ui__topbar 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/topbar.rs (mod tests)

use super::*;
use crate::storage::index::CollectionMeta;
use krono_core::note::NoteMeta;

#[test]
fn drag_targets_use_post_removal_slots() {
    let group = [0, 1, 2].map(|i| {
        (
            i,
            Rect::from_min_size(pos2(i as f32 * 100.0, 0.0), vec2(100.0, 24.0)),
        )
    });
    let target = |src, cur, x| compute_tab_drag_target(&group, src, cur, x);
    assert_eq!(target(0, 0, 60.0), 0);
    assert_eq!(target(0, 0, 159.0), 1);
    assert_eq!(target(0, 1, 259.0), 2);
    assert_eq!(target(2, 2, 141.0), 1);
    assert_eq!(target(2, 1, 41.0), 0);
}

struct Bar {
    ctx: egui::Context,
    lang: Lang,
    style: EditorModeSwitcherStyle,
    mode: EditorMode,
    sidebar: bool,
    width: f32,
    tabs: Vec<RecentTabItem>,
}

impl Bar {
    fn new() -> Self {
        let ctx = egui::Context::default();
        crate::ui::theme::setup_fonts(&ctx);
        Self {
            ctx,
            lang: Lang::En,
            style: EditorModeSwitcherStyle::CompactDropdown,
            mode: EditorMode::Edit,
            sidebar: true,
            width: 1200.0,
            tabs: vec![],
        }
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> (Vec<UiAction>, egui::FullOutput) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(self.width, 640.0),
            )),
            events,
            ..Default::default()
        };
        let doc = TopbarDocContext {
            mode_switcher_style: self.style,
            selected_note_path: Some("current.md"),
            note_title: "Current",
            active_collection_path: None,
            collection_title: "",
            collection_view: CollectionViewKind::Board,
            active_canvas_path: None,
            canvas_title: "",
            mindmap_title: "",
            notes: &[],
            collections: &[],
        };
        let sync = SyncUiState {
            busy: false,
            angle: 0.0,
            configured: true,
            status_text: "Ready",
            pending_changes: 2,
        };
        let mut actions = vec![];
        let mut output = self.ctx.run_ui(raw, |ui| {
            actions = render_topbar(
                ui,
                &ThemePalette::graphite(),
                self.lang,
                LayoutClass::from_width(self.width),
                false,
                self.sidebar,
                false,
                ViewMode::Editor,
                &mut self.mode,
                doc,
                sync,
                true,
                true,
                &self.tabs,
                false,
            );
            assert!(ui.available_rect_before_wrap().top() <= 43.0);
        });
        output.textures_delta.clear();
        (actions, output)
    }

    fn click(&mut self, pos: egui::Pos2) -> Vec<UiAction> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]).0
    }
}

#[test]
fn switcher_styles_render_in_both_languages_and_layouts() {
    let mut bar = Bar::new();
    for lang in [Lang::Ru, Lang::En] {
        for width in [640.0, 1200.0] {
            for style in [
                EditorModeSwitcherStyle::CompactDropdown,
                EditorModeSwitcherStyle::IconOnly,
                EditorModeSwitcherStyle::FullLabels,
            ] {
                bar.lang = lang;
                bar.width = width;
                bar.style = style;
                let (actions, output) = bar.frame(vec![]);
                assert!(actions.is_empty() && !output.shapes.is_empty());
            }
        }
    }
}

#[test]
fn primary_mode_toggles_read_and_edit() {
    let mut bar = Bar::new();
    bar.frame(vec![]);
    let pos = bar
        .ctx
        .read_response(egui::Id::unique("topbar_mode_dropdown").with("main"))
        .unwrap()
        .rect
        .center();
    for expected in [EditorMode::Read, EditorMode::Edit] {
        assert!(
            matches!(bar.click(pos).as_slice(),[UiAction::Shell(ShellAction::SetEditorMode(mode))] if *mode==expected)
        );
    }
}

#[test]
fn dropdown_selects_split_and_dismisses() {
    let mut bar = Bar::new();
    let id = egui::Id::unique("topbar_mode_dropdown");
    bar.frame(vec![]);
    let arrow = bar
        .ctx
        .read_response(id.with("arrow"))
        .unwrap()
        .rect
        .center();
    assert!(bar.click(arrow).is_empty());
    bar.frame(vec![]);
    let (_, output) = bar.frame(vec![]);
    let split = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == strings(bar.lang).mode_split => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap();
    assert!(matches!(
        bar.click(split).as_slice(),
        [UiAction::Shell(ShellAction::SetEditorMode(
            EditorMode::Split
        ))]
    ));
    assert_eq!(bar.ctx.data(|d| d.get_temp::<bool>(id)), Some(false));
    bar.click(arrow);
    bar.click(pos2(400.0, 200.0));
    assert_eq!(bar.ctx.data(|d| d.get_temp::<bool>(id)), Some(false));
}

#[test]
fn sync_is_only_available_with_sidebar_closed() {
    for sidebar in [true, false] {
        let mut bar = Bar::new();
        bar.sidebar = sidebar;
        let (_, out) = bar.frame(vec![]);
        let warning = ThemePalette::graphite().warning;
        assert_eq!(
            out.shapes
                .iter()
                .any(|shape| matches!(&shape.shape,egui::Shape::Circle(c) if c.fill==warning)),
            !sidebar
        );
        let actions = bar.click(pos2(bar.width - 16.0 - 3.0 * 34.0 - 14.0, 21.0));
        assert_eq!(
            actions
                .iter()
                .any(|a| matches!(a, UiAction::Sync(SyncAction::SyncNow))),
            !sidebar
        );
    }
}

#[test]
fn inline_tab_opens_target_without_repeating_title() {
    let mut bar = Bar::new();
    for (title, active) in [("Other", false), ("Current", true)] {
        bar.tabs.push(RecentTabItem {
            title: title.into(),
            target: NavTarget::Note(format!("{title}.md")),
            kind: VaultFileKind::Markdown,
            active,
            pinned: false,
        });
    }
    let (_, output) = bar.frame(vec![]);
    let text_positions = |label: &str| {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(text_positions("Current").len(), 1);
    let pos = text_positions("Other")[0];
    assert!(pos.y < 42.0);
    assert!(
        matches!(bar.click(pos).as_slice(),[UiAction::Shell(ShellAction::OpenNavTarget(NavTarget::Note(path)))] if path=="Other.md")
    );
}

fn note_meta(path: &str, title: &str) -> NoteMeta {
    NoteMeta {
        path: path.to_string(),
        title: title.to_string(),
        status: None,
        tags: Vec::new(),
        excerpt: String::new(),
        modified: 0,
        word_count: 0,
        pinned: false,
        board_order: 0,
    }
}

#[test]
fn list_folder_siblings_filters_direct_children_and_sorts_case_insensitively() {
    let notes = vec![
        note_meta("root.md", "Root Note"),
        note_meta("work/specs/beta.md", "Beta Spec"),
        note_meta("work/specs/alpha.md", "alpha spec"),
        note_meta("work/specs/archive/old.md", "Old Nested"),
    ];
    let cols = vec![CollectionMeta {
        path: "work/specs/tasks.board.json".into(),
        kind: VaultFileKind::Board,
        title: "Board Tasks".into(),
        item_count: 2,
        column_count: 3,
        excerpt: String::new(),
        modified: 0,
        pinned: false,
    }];

    let nested = list_folder_siblings("work/specs", &notes, &cols);
    assert_eq!(
        nested.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(),
        vec!["alpha spec", "Beta Spec", "Board Tasks"]
    );

    let root = list_folder_siblings("", &notes, &cols);
    assert_eq!(root.len(), 1);
    assert_eq!(root[0].path, "root.md");
}

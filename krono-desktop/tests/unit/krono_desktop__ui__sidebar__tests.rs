// krono_desktop 的 ui__sidebar 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/sidebar/tests.rs
use krono_core::note::{NoteMeta, NoteStatus};
use std::collections::HashSet;

#[test]
fn space_roots_follow_modules_and_folder_preference() {
    use super::{
        search::classify_space_root,
        tree::{build_flat_sidebar_tree, FlatSidebarRow},
    };
    let is_system_root_folder =
        |name: &str, m: &SidebarModulesState| classify_space_root(name, m).unwrap_or(false);
    use crate::ui::{PagesKindFilter, PagesSortOrder, SidebarModulesState, TagFilterMode};
    let mut modules = SidebarModulesState {
        show_block: true,
        show_media_library: true,
        show_english: true,
        show_storyboard: true,
        study_language: "Spanish".into(),
        nav_tasks: true,
        nav_graph: true,
        nav_overview: true,
        custom_titlebar: true,
        git_repo_present: false,
        show_git: true,
        spaces_collapsed: false,
    };
    let roots = [
        "daily",
        "КИНОТЕКА",
        "сценарии",
        "Испанский",
        "Spanish",
        "English",
        "Английский",
        "youtube",
        "krono",
        "weekly",
    ];
    for name in &roots[..5] {
        assert!(is_system_root_folder(name, &modules), "{name}");
    }
    for name in [
        " ДНЕВНИК ",
        "Сценарии\u{306}",
        "MEDIA LIBRARY",
        "испанский",
        "scripts",
    ] {
        assert!(is_system_root_folder(name, &modules), "{name}");
    }
    let notes = roots.map(|root| dummy_note(&format!("{root}/a.md")));
    let folders = roots.map(String::from);
    let visible = |show, m: &SidebarModulesState| {
        let tree = build_flat_sidebar_tree(
            1,
            &notes,
            &[],
            &folders,
            &[],
            &HashSet::new(),
            &[],
            &[],
            PagesKindFilter::All,
            PagesSortOrder::NameAsc,
            TagFilterMode::Any,
            show,
            crate::i18n::Lang::En,
            Some(m),
        );
        tree.rows
            .into_iter()
            .filter_map(|row| match row {
                FlatSidebarRow::Folder { folder_path, .. } => Some(folder_path),
                _ => None,
            })
            .collect::<HashSet<_>>()
    };
    assert_eq!(
        visible(false, &modules),
        HashSet::from([
            "English".into(),
            "Английский".into(),
            "youtube".into(),
            "krono".into(),
            "weekly".into()
        ])
    );
    assert_eq!(visible(true, &modules), folders.iter().cloned().collect());
    modules.show_storyboard = false;
    // Module switch off: the space folder leaves the Files tree regardless
    // of the "show space folders" preference.
    assert!(!visible(false, &modules).contains("сценарии"));
    assert!(!visible(true, &modules).contains("сценарии"));
    modules.study_language = "ИСПАНСКИЙ".into();
    assert!(is_system_root_folder("Spanish", &modules));
    modules.study_language.clear();
    assert!(is_system_root_folder("Англии\u{306}скии\u{306}", &modules));
    modules.show_block = false;
    // With the module block off, every space root hides from the tree even
    // when the preference is on: only the three regular folders remain.
    modules.show_storyboard = true;
    // Diary has no module switch, so it stays visible whenever the
    // preference is on; media/storyboard/language roots hide with the block
    // off. Испанский/Spanish are no longer study languages (cleared above),
    // so they are regular folders.
    assert_eq!(visible(true, &modules).len(), 6);
    assert_eq!(visible(false, &modules).len(), 5);
}

fn dummy_note(path: &str) -> NoteMeta {
    NoteMeta {
        path: path.into(),
        title: path.into(),
        status: Some(NoteStatus::Todo),
        tags: Vec::new(),
        excerpt: String::new(),
        modified: 0,
        word_count: 0,
        pinned: false,
        board_order: 0,
    }
}

#[test]
fn build_flat_sidebar_tree_sorts_pins_folders_and_respects_expanded() {
    use super::tree::{build_flat_sidebar_tree, FlatSidebarRow};
    use crate::i18n::Lang;
    use crate::ui::{PagesKindFilter, PagesSortOrder, TagFilterMode};

    let mut pinned_note = dummy_note("beta/pinned.md");
    pinned_note.title = "Pinned Z".into();
    pinned_note.pinned = true;

    let mut alpha_note = dummy_note("alpha/a.md");
    alpha_note.title = "A Note".into();

    let mut hidden_child = dummy_note("beta/child.md");
    hidden_child.title = "Hidden Child".into();

    let notes = vec![pinned_note, alpha_note, hidden_child];
    let mut expanded = HashSet::new();
    expanded.insert("alpha".to_string());

    let cached = build_flat_sidebar_tree(
        1,
        &notes,
        &[],
        &[],
        &[],
        &expanded,
        &["beta".to_string()],
        &[],
        PagesKindFilter::All,
        PagesSortOrder::NameAsc,
        TagFilterMode::Any,
        false,
        Lang::En,
        None,
    );

    assert_eq!(cached.pinned.len(), 1);
    assert_eq!(cached.filtered_count, 3);
    // "beta" is pinned so it comes before "alpha", but "beta" is collapsed so its children are omitted.
    let labels: Vec<&str> = cached
        .rows
        .iter()
        .map(|r| match r {
            FlatSidebarRow::Folder { folder_path, .. } => folder_path.as_str(),
            FlatSidebarRow::Entry { entry, .. } => entry.resolve(&notes, &[]).path(),
        })
        .collect();
    assert_eq!(labels, vec!["beta", "alpha", "alpha/a.md"]);
}

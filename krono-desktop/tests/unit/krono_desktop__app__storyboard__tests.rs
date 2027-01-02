// krono_desktop 的 app__storyboard 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/storyboard.rs (mod tests)

use super::*;
fn test_board() -> (KronoApp, std::path::PathBuf, String) {
    let dir = std::env::temp_dir().join(format!(
        "krono_storyboard_{:?}_{}_{}",
        std::thread::current().id(),
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = KronoApp::new_for_test(dir.clone());
    app.handle_storyboard_action(StoryboardAction::CreateStoryboardFromTemplate(
        StoryboardTemplate::YouTubeEssay,
    ));
    let sb = app.active_storyboard.path.clone().unwrap();
    (app, dir, sb)
}

#[test]
fn reopening_preserves_unsaved_document_and_draft() {
    let (mut app, dir, sb) = test_board();
    let other = "Scripts/other.storyboard.json".to_string();
    save_storyboard(&dir, &other, &StoryboardDoc::new("Other Board", false)).unwrap();
    app.active_storyboard.doc.title = "Unsaved".into();
    app.active_storyboard.dirty = true;
    app.active_storyboard.md_draft = "## Broken\n- **[A".into();
    app.active_storyboard.md_draft_dirty = true;
    app.open_storyboard(&sb);
    assert!(app.active_storyboard.dirty);
    assert_eq!(app.active_storyboard.doc.title, "Unsaved");
    // Switching to a real existing second storyboard must also be blocked while md_draft_dirty.
    app.open_storyboard(&other);
    assert!(app.active_storyboard.md_draft_dirty);
    assert_eq!(app.active_storyboard.md_draft, "## Broken\n- **[A");
    assert_eq!(app.active_storyboard.path, Some(sb));
    drop(app);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn rejected_push_blocks_stale_save_until_explicit_pull() {
    let (mut app, dir, sb) = test_board();
    app.open_linked(false).unwrap();
    let stamp = app
        .active_storyboard
        .doc
        .linked_sb_content_sha
        .clone()
        .unwrap();
    app.note.current_doc.body.push_str("\nStale edit");
    app.note.dirty = true;
    app.active_storyboard.doc.title = "New board".into();
    app.active_storyboard.dirty = true;
    app.save_current_storyboard_guarded(false).unwrap();
    let newer = read_storyboard(&dir, &sb).unwrap().0;
    assert_eq!(newer.title, "New board");
    assert_ne!(
        compute_text_blob_sha(&storyboard_content_json(&newer).unwrap()),
        stamp
    );
    assert_eq!(newer.linked_sb_content_sha, Some(stamp));
    app.save_current_note_guarded(false, false).unwrap();
    assert_eq!(read_storyboard(&dir, &sb).unwrap().0, newer);
    app.pull_linked().unwrap();
    assert!(app
        .active_storyboard
        .doc
        .search_text()
        .contains("Stale edit"));
    app.note.current_doc.body.push_str("\nFresh edit");
    app.note.dirty = true;
    app.save_current_note_guarded(false, false).unwrap();
    assert!(read_storyboard(&dir, &sb)
        .unwrap()
        .0
        .search_text()
        .contains("Fresh edit"));
    drop(app);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn external_edit_of_closed_board_is_never_adopted() {
    let (mut app, dir, sb) = test_board();
    app.open_linked(false).unwrap();
    app.active_storyboard.path = None;
    app.vault.open_doc_saved_shas.remove(&sb);
    let mut external = read_storyboard(&dir, &sb).unwrap().0;
    external.title = "External".into();
    save_storyboard(&dir, &sb, &external).unwrap();
    app.note.current_doc.body.push_str("\nStale edit");
    app.note.dirty = true;
    app.save_current_note_guarded(false, false).unwrap();
    assert_eq!(read_storyboard(&dir, &sb).unwrap().0, external);
    assert!(!app.vault.open_doc_saved_shas.contains_key(&sb));
    drop(app);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn failed_upsert_schedules_post_commit_recovery() {
    let (mut app, dir, sb) = test_board();
    app.index.exec_test_sql("CREATE TRIGGER fail_storyboard BEFORE INSERT ON collections BEGIN SELECT RAISE(ABORT, 'forced failure'); END;").unwrap();
    app.active_storyboard.doc.title = "Saved despite index failure".into();
    app.active_storyboard.dirty = true;
    app.save_current_storyboard_guarded(false).unwrap();
    let start = Instant::now();
    let result = loop {
        if let Some(result) = app
            .index_refresh_worker
            .poll()
            .into_iter()
            .find(|r| r.hinted_paths.contains(&sb))
        {
            break result;
        }
        assert!(start.elapsed().as_secs() < 5, "missing recovery job");
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    assert!(result.force_full_hash_check && !result.reload_active_docs);
    assert_eq!(result.base_mutation_seq, app.index.mutation_seq());
    assert!(result.result.is_ok());
    drop(app);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn linked_markdown_roundtrip() {
    let (mut app, dir, sb) = test_board();
    let sc = &mut app.active_storyboard.doc.scenes[0];
    sc.shots[0].image_path = Some("assets/test.png".into());
    sc.speech = "Before".into();
    app.active_storyboard.dirty = true;
    app.handle_storyboard_action(StoryboardAction::SyncOrOpenLinkedMarkdown);
    let md = app.active_storyboard.doc.linked_md_path.clone().unwrap();
    assert_eq!(app.note.selected_path.as_ref(), Some(&md));
    let note = &mut app.note.current_doc;
    assert_eq!(backlink(note), Some(sb.as_str()));
    note.frontmatter.tags = vec!["video".into()];
    note.frontmatter.status = Some(krono_core::note::NoteStatus::Done);
    note.frontmatter.pinned = true;
    note.frontmatter
        .extra_lines
        .push(("creator".into(), "Test".into()));
    let preamble = "First [[Topic]]\n\nSecond\n\n- one\n- two";
    note.body = note
        .body
        .replacen("## ", &format!("{preamble}\n\n## "), 1)
        .replacen("[ ]", "[x]", 1)
        .replace("Before", "- **[B-roll]** New shot\n\nAfter");
    app.note.dirty = true;
    app.save_current_note_guarded(false, false).unwrap();
    let (d, _, _) = read_storyboard(&dir, &sb).unwrap();
    assert_eq!(d, app.active_storyboard.doc);
    assert_eq!(d.scenes[0].speech, "After");
    assert!(d.scenes[0].shots[0].done);
    assert_eq!(d.scenes[0].shots.len(), 2);
    assert_eq!(
        d.scenes[0].shots[0].image_path.as_deref(),
        Some("assets/test.png")
    );
    app.active_storyboard.doc.scenes[0].speech = "Updated".into();
    app.active_storyboard.dirty = true;
    app.save_current_storyboard_guarded(false).unwrap();
    let (note, _, _, sha) = read_note_with_sha(&dir, &md).unwrap();
    assert!(note.body.contains("Updated"));
    assert_eq!(d.md_preamble, preamble);
    assert!(note.body.contains(preamble));
    assert_eq!(note.frontmatter.tags, ["video"]);
    assert!(note.frontmatter.pinned);
    assert_eq!(
        note.frontmatter.status,
        Some(krono_core::note::NoteStatus::Done)
    );
    assert!(note
        .frontmatter
        .extra_lines
        .contains(&("creator".into(), "Test".into())));
    let rev = app.input.save_revision;
    app.save_current_storyboard_guarded(false).unwrap();
    assert_eq!(rev, app.input.save_revision);
    assert_eq!(read_note_with_sha(&dir, &md).unwrap().3, sha);
    app.active_storyboard.dirty = true;
    app.active_storyboard.doc.title = "Board change".into();
    app.note.current_doc.body = app.note.current_doc.body.replace("Updated", "Note change");
    app.note.dirty = true;
    app.save_current_note_guarded(false, false).unwrap();
    app.save_current_storyboard_guarded(false).unwrap();
    assert!(read_note_with_sha(&dir, &md)
        .unwrap()
        .0
        .body
        .contains("Note change"));
    app.pull_linked().unwrap();
    assert_eq!(app.active_storyboard.doc.scenes[0].speech, "Note change");
    app.open_storyboard(&sb);
    assert!(app.active_storyboard.linked_md_sha.is_some());
    app.note.selected_path = None;
    app.open_in_split(NavTarget::Note(md.clone()));
    let Some(SplitContent::Note(right)) = &mut app.split.right else {
        panic!("expected split note")
    };
    right.doc.body = right.doc.body.replace("Note change", "Split change");
    right.dirty = true;
    app.save_split_pane_guarded(false).unwrap();
    assert_eq!(app.active_storyboard.doc.scenes[0].speech, "Split change");
    assert_eq!(
        read_storyboard(&dir, &sb).unwrap().0,
        app.active_storyboard.doc
    );
    assert!(app
        .linked_path("../script.md", VaultFileKind::Markdown)
        .is_err());
    assert!(app
        .linked_path("script.md.enc", VaultFileKind::Markdown)
        .is_err());
    // Close the linked MD note and externally edit it while keeping a valid backlink.
    app.note.selected_path = None;
    app.split.right = None;
    app.vault.open_doc_saved_shas.remove(&md);
    let (mut ext_note, _, _, _) = read_note_with_sha(&dir, &md).unwrap();
    ext_note.frontmatter.title = "External Frontmatter Title".into();
    ext_note.body.push_str("\nExternal note edit");
    save_note(&dir, &md, &ext_note).unwrap();
    let ext_raw = std::fs::read_to_string(dir.join(&md)).unwrap();
    app.active_storyboard.doc.title = "Change".into();
    app.active_storyboard.dirty = true;
    app.save_current_storyboard_guarded(false).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join(&md)).unwrap(), ext_raw);

    // Legacy board missing linked_md_sha must also fail closed even when MD body matches the exact saved doc (only frontmatter changed).
    app.active_storyboard.doc.linked_md_sha = None;
    app.active_storyboard.linked_md_sha = None;
    app.active_storyboard.doc.title = "Push Attempt".into();
    let (mut legacy_note, _, _, _) = read_note_with_sha(&dir, &md).unwrap();
    legacy_note.body = to_editable_markdown(&app.active_storyboard.doc);
    legacy_note.frontmatter.title = "External Legacy Title".into();
    save_note(&dir, &md, &legacy_note).unwrap();
    let legacy_raw = std::fs::read_to_string(dir.join(&md)).unwrap();
    app.active_storyboard.dirty = true;
    app.save_current_storyboard_guarded(false).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join(&md)).unwrap(), legacy_raw);

    drop(app);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn external_reload_updates_md_base_doc_when_clean_and_conflicts_when_md_draft_dirty() {
    let (mut app, dir, sb) = test_board();
    let mut external = read_storyboard(&dir, &sb).unwrap().0;
    external.title = "External Reload Title".into();
    external.scenes[0].speech = "From disk".into();
    save_storyboard(&dir, &sb, &external).unwrap();

    // Clean reload must refresh doc, md_draft, AND md_base_doc together.
    app.reload_active_documents_from_disk(|p| p == sb);
    assert_eq!(app.active_storyboard.doc.title, "External Reload Title");
    assert!(app.active_storyboard.md_draft.contains("From disk"));
    assert_eq!(
        app.active_storyboard
            .md_base_doc
            .as_ref()
            .map(|d| d.title.as_str()),
        Some("External Reload Title")
    );

    // Dirty Live MD draft must NOT be overwritten by external reload; external_conflict must be set.
    app.active_storyboard.md_draft = "## Broken\n- **[A".into();
    app.active_storyboard.md_draft_dirty = true;
    external.title = "Second External Change".into();
    save_storyboard(&dir, &sb, &external).unwrap();
    app.reload_active_documents_from_disk(|p| p == sb);
    assert!(app.active_storyboard.external_conflict);
    assert!(app.active_storyboard.md_draft_dirty);
    assert_eq!(app.active_storyboard.doc.title, "External Reload Title");
    assert_eq!(app.active_storyboard.md_draft, "## Broken\n- **[A");

    drop(app);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn create_duplicate_and_export_schedule_index_recovery_on_upsert_failure() {
    let (mut app, dir, sb) = test_board();
    let wait_recovery = |app: &mut KronoApp, expected: &str| {
        let start = Instant::now();
        loop {
            if let Some(res) = app
                .index_refresh_worker
                .poll()
                .into_iter()
                .find(|r| r.hinted_paths.iter().any(|p| p == expected))
            {
                assert!(res.force_full_hash_check && !res.reload_active_docs);
                assert_eq!(res.base_mutation_seq, app.index.mutation_seq());
                return;
            }
            assert!(
                start.elapsed().as_secs() < 5,
                "missing recovery for {expected}; sb={sb}; toasts={:?}",
                app.modals
                    .toasts
                    .iter()
                    .map(|t| &t.message)
                    .collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };

    // Fail collections upsert -> duplicate_storyboard + create_from_template must schedule recovery.
    app.index
            .exec_test_sql("CREATE TRIGGER fail_col BEFORE INSERT ON collections BEGIN SELECT RAISE(ABORT, 'forced'); END;")
            .unwrap();
    app.duplicate_storyboard(&sb);
    let folder = sb.rsplit_once('/').map(|(d, _)| d).unwrap();
    let dup_path = dir
        .join(folder)
        .read_dir()
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| format!("{folder}/{}", e.file_name().to_string_lossy()))
        .find(|p| p.ends_with(".storyboard.json") && p != &sb)
        .unwrap();
    wait_recovery(&mut app, &dup_path);

    app.create_from_template(StoryboardTemplate::Blank);
    let created_path = app.active_storyboard.path.clone().unwrap();
    assert_ne!(created_path, sb);
    wait_recovery(&mut app, &created_path);

    // Fail notes upsert -> export_active_storyboard_to_markdown must schedule recovery.
    app.index
            .exec_test_sql("CREATE TRIGGER fail_notes BEFORE INSERT ON notes BEGIN SELECT RAISE(ABORT, 'forced'); END;")
            .unwrap();
    app.export_active_storyboard_to_markdown();
    let exported_path = app.note.selected_path.clone().unwrap();
    wait_recovery(&mut app, &exported_path);

    drop(app);
    let _ = std::fs::remove_dir_all(dir);
}

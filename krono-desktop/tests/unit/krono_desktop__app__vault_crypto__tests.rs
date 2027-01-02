// krono_desktop 的 app__vault_crypto 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/vault_crypto.rs (mod tests)

use super::*;
use crate::app::split::SplitNoteState;
use crate::app::FlushFailureReason;
use crate::storage::vault::save_note;
use crate::ui::markdown_preview::EmbeddedNoteData;
use krono_core::crypto::{encrypt_note_str, EncryptedEnvelope};
use std::path::PathBuf;

const PASSWORD: &str = "test vault password";
const MAIN: &str = "main.md.enc";
const SPLIT: &str = "split.md.enc";
const SECRET_TITLE: &str = "SECRET_TITLE_992";
const SECRET_BODY: &str =
    "SECRET_BODY_TOKEN_991 #secrettag993 [[SecretTarget994]]\n\n- [ ] SecretTask995\n";

struct TestVault(PathBuf);

impl TestVault {
    fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("krono_vault_crypto_{}_{seq}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn app(&self) -> KronoApp {
        KronoApp::new_for_test(self.0.clone())
    }
}

impl Drop for TestVault {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn secret_note() -> NoteDocument {
    let mut doc = NoteDocument::parse(SECRET_BODY, SECRET_TITLE);
    doc.frontmatter.tags.push("secrettag993".into());
    doc.frontmatter
        .extra_lines
        .push(("account".into(), "sensitive".into()));
    doc.frontmatter
        .raw_yaml_extra
        .push("# secret comment".into());
    doc
}

fn unlock(app: &mut KronoApp, path: &str, password: &str) {
    app.open_unlock_modal(path);
    app.vault_crypto.password_draft.push_str(password);
    app.submit_crypto_modal();
}

fn open_two_encrypted_notes(app: &mut KronoApp) {
    app.vault_crypto.master_password = Some(Zeroizing::new(PASSWORD.into()));
    for path in [MAIN, SPLIT] {
        app.save_encrypted_note_doc_with_sha(path, &secret_note(), PASSWORD)
            .unwrap();
    }
    app.open_note(MAIN);
    app.open_in_split(NavTarget::Note(SPLIT.into()));
}

fn split_note(app: &mut KronoApp) -> &mut SplitNoteState {
    let Some(SplitContent::Note(note)) = app.split.right.as_mut() else {
        panic!("expected an open split note");
    };
    note
}

fn edit_both_panes(app: &mut KronoApp) {
    app.note.current_doc.body = "Updated main\n".into();
    app.note.dirty = true;
    app.note.last_edit_at = Some(Instant::now());
    let split = split_note(app);
    split.doc.body = "Updated split\n".into();
    split.dirty = true;
    split.last_edit_at = Some(Instant::now());
}

fn ciphertext(app: &KronoApp, path: &str) -> Vec<u8> {
    fs::read(app.config.vault_dir.join(path)).unwrap()
}

fn assert_ciphertext_baseline(app: &KronoApp, path: &str) {
    let raw = ciphertext(app, path);
    let sha = git_blob_sha1(&normalize_lf_bytes(&raw));
    assert_eq!(app.vault.open_doc_saved_shas.get(path), Some(&sha));
    assert!(!app.vault.conflict_disk_shas.contains_key(path));
}

fn reencrypt_on_disk(app: &KronoApp, path: &str, doc: &NoteDocument) -> Vec<u8> {
    let before = ciphertext(app, path);
    let envelope = encrypt_note_str(&doc.serialize(), PASSWORD).unwrap();
    let bytes = envelope.into_bytes();
    assert_ne!(bytes, before);
    write_note_bytes_atomic(&app.config.vault_dir, path, &bytes).unwrap();
    bytes
}

#[test]
fn lock_and_unlock_restore_decrypted_note_and_ciphertext_baseline() {
    let vault = TestVault::new();
    let mut app = vault.app();
    open_two_encrypted_notes(&mut app);
    assert_eq!(app.note.current_doc.body, SECRET_BODY);
    assert_eq!(app.note.current_doc.frontmatter.title, SECRET_TITLE);
    assert_ciphertext_baseline(&app, MAIN);
    app.vault.embedded_notes_cache.insert(
        MAIN.into(),
        (
            app.note.current_modified,
            EmbeddedNoteData {
                path: MAIN.into(),
                title: SECRET_TITLE.into(),
                body: SECRET_BODY.into(),
            },
        ),
    );
    app.note.last_edit_at = Some(Instant::now());

    app.lock_vault();

    assert!(!app.vault_crypto.is_unlocked());
    assert!(app.vault_crypto.cached_note_keys.is_empty());
    assert_eq!(app.note.current_doc, NoteDocument::default());
    assert_eq!(app.vault_crypto.locked_note_path.as_deref(), Some(MAIN));
    assert!(app.note.last_edit_at.is_none());
    assert!(!app.note.external_conflict);
    assert!(app.split.right.is_none());
    assert!(app.vault.embedded_notes_cache.is_empty());
    app.vault.open_doc_saved_shas.remove(MAIN);

    unlock(&mut app, MAIN, "incorrect password");
    assert!(!app.vault_crypto.is_unlocked());
    assert!(app.vault_crypto.modal_error.is_some());
    assert!(app.note.current_doc.body.is_empty());

    app.vault_crypto.password_draft.zeroize();
    app.vault_crypto.password_draft.push_str(PASSWORD);
    app.submit_crypto_modal();
    assert!(app.vault_crypto.is_unlocked());
    assert_eq!(app.note.current_doc.body, SECRET_BODY);
    assert_eq!(app.note.current_doc.frontmatter.title, SECRET_TITLE);
    assert!(app.vault_crypto.locked_note_path.is_none());
    assert!(app.vault_crypto.modal_error.is_none());
    assert_ciphertext_baseline(&app, MAIN);
}

#[test]
fn lock_flushes_dirty_encrypted_main_and_split_notes() {
    let vault = TestVault::new();
    let mut app = vault.app();
    open_two_encrypted_notes(&mut app);
    edit_both_panes(&mut app);
    let revision = app.input.save_revision;

    app.lock_vault();

    assert!(!app.vault_crypto.is_unlocked());
    assert_eq!(app.note.current_doc, NoteDocument::default());
    assert!(!app.note.dirty);
    assert!(app.split.right.is_none());
    assert_eq!(app.input.save_revision, revision + 2);
    assert_ciphertext_baseline(&app, MAIN);
    assert_ciphertext_baseline(&app, SPLIT);

    unlock(&mut app, MAIN, PASSWORD);
    assert_eq!(app.note.current_doc.body, "Updated main\n");
    app.open_in_split(NavTarget::Note(SPLIT.into()));
    assert_eq!(split_note(&mut app).doc.body, "Updated split\n");
}

#[test]
fn lock_preserves_dirty_split_note_when_ciphertext_conflicts() {
    let vault = TestVault::new();
    let mut app = vault.app();
    open_two_encrypted_notes(&mut app);
    edit_both_panes(&mut app);
    let external = reencrypt_on_disk(&app, SPLIT, &secret_note());

    app.lock_vault();

    assert!(app.vault_crypto.is_unlocked());
    assert!(app.vault_crypto.cached_note_keys.contains_key(SPLIT));
    assert_eq!(ciphertext(&app, SPLIT), external);
    let split = split_note(&mut app);
    assert_eq!(split.doc.body, "Updated split\n");
    assert!(split.dirty && split.external_conflict);
    assert!(app.modals.toasts.iter().any(|toast| {
        matches!(toast.kind, ToastKind::Error) && toast.message.contains("vault lock cancelled")
    }));
}

#[test]
fn encrypted_save_commits_ciphertext_despite_index_upsert_failure() {
    let vault = TestVault::new();
    let mut app = vault.app();
    open_two_encrypted_notes(&mut app);
    let conn = rusqlite::Connection::open(vault.0.join(".krono/index.db")).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER fail_encrypted_insert BEFORE INSERT ON notes
             WHEN NEW.encrypted = 1 BEGIN
                 SELECT RAISE(ABORT, 'injected encrypted index failure');
             END;",
    )
    .unwrap();
    let (modified, size, sha) = app
        .save_encrypted_note_doc_with_sha("unindexed.md.enc", &secret_note(), PASSWORD)
        .unwrap();
    let raw = ciphertext(&app, "unindexed.md.enc");
    assert_eq!(size, raw.len() as u64);
    assert_eq!(sha, git_blob_sha1(&normalize_lf_bytes(&raw)));
    let (doc, read_modified, read_sha) = app
        .read_encrypted_note_with_sha("unindexed.md.enc")
        .unwrap();
    assert_eq!(doc.body, SECRET_BODY);
    assert_eq!(modified, read_modified);
    assert_eq!(sha, read_sha);
    assert!(!app
        .index
        .list_notes()
        .unwrap()
        .iter()
        .any(|note| note.path == "unindexed.md.enc"));

    let before = ciphertext(&app, MAIN);
    app.modals.toasts.clear();
    edit_both_panes(&mut app);
    assert_eq!(app.save_current_note_guarded(false, false), Ok(()));
    assert!(!app.note.dirty);
    assert_ne!(ciphertext(&app, MAIN), before);
    assert_ciphertext_baseline(&app, MAIN);
    assert_eq!(
        app.read_encrypted_note_with_sha(MAIN).unwrap().0.body,
        "Updated main\n"
    );
    assert!(app.modals.toasts.iter().any(|toast| {
        matches!(toast.kind, ToastKind::Error)
            && toast.message.contains("injected encrypted index failure")
    }));
}

#[test]
fn encrypted_keep_mine_requires_shown_ciphertext_version_in_both_panes() {
    let vault = TestVault::new();
    let mut app = vault.app();
    open_two_encrypted_notes(&mut app);
    edit_both_panes(&mut app);
    for (path, save, updated_body) in [
        (
            MAIN,
            (|app: &mut KronoApp, force| app.save_current_note_guarded(false, force))
                as fn(&mut KronoApp, bool) -> _,
            "Updated main\n",
        ),
        (SPLIT, KronoApp::save_split_pane_guarded, "Updated split\n"),
    ] {
        let original = app.read_encrypted_note_with_sha(path).unwrap().0;
        let external = reencrypt_on_disk(&app, path, &original);
        assert_eq!(save(&mut app, false), Err(FlushFailureReason::Conflict));
        let conflicted = if path == MAIN {
            app.note.external_conflict
        } else {
            split_note(&mut app).external_conflict
        };
        assert!(conflicted);
        assert_eq!(ciphertext(&app, path), external);

        let updated_external = reencrypt_on_disk(&app, path, &original);
        assert_eq!(save(&mut app, true), Err(FlushFailureReason::Conflict));
        assert_eq!(ciphertext(&app, path), updated_external);
        assert_eq!(save(&mut app, true), Ok(()));
        assert_ciphertext_baseline(&app, path);
        assert_eq!(
            app.read_encrypted_note_with_sha(path).unwrap().0.body,
            updated_body
        );
    }
}

#[test]
fn encrypted_split_reload_establishes_new_ciphertext_baseline() {
    let vault = TestVault::new();
    let mut app = vault.app();
    open_two_encrypted_notes(&mut app);
    let changed = NoteDocument::parse("External split edit\n", "Split");
    reencrypt_on_disk(&app, SPLIT, &changed);
    app.reload_split_pane_from_disk();
    assert_eq!(split_note(&mut app).doc.body, "External split edit\n");
    assert_ciphertext_baseline(&app, SPLIT);
    edit_both_panes(&mut app);
    assert_eq!(app.save_split_pane_guarded(false), Ok(()));
}

fn assert_no_indexed_secrets(app: &KronoApp, path: &str) {
    assert!(app
        .index
        .search("SECRET_BODY_TOKEN_991")
        .unwrap()
        .is_empty());
    assert!(app.index.search(SECRET_TITLE).unwrap().is_empty());
    assert!(!app
        .index
        .list_all_links()
        .unwrap()
        .iter()
        .any(|edge| edge.source_path == path));
    assert!(!app
        .index
        .list_tasks()
        .unwrap()
        .iter()
        .any(|task| task.path == path));
    assert!(!app
        .index
        .tag_counts()
        .unwrap()
        .iter()
        .any(|(tag, _)| tag == "secrettag993"));
    let note = app
        .index
        .list_notes()
        .unwrap()
        .into_iter()
        .find(|note| note.path == path)
        .unwrap();
    assert!(note.is_encrypted());
    assert_eq!(note.title, vault_file_stem(path));
    assert!(note.excerpt.is_empty());
    assert!(note.tags.is_empty());
    let conn = rusqlite::Connection::open(app.config.vault_dir.join(".krono/index.db")).unwrap();
    assert!(conn
        .query_row(
            "SELECT encrypted FROM notes WHERE path = ?1",
            [path],
            |row| row.get::<_, bool>(0)
        )
        .unwrap());
}

#[test]
fn create_encrypted_records_baseline_and_never_indexes_private_content() {
    let vault = TestVault::new();
    let mut app = vault.app();
    app.open_create_encrypted_modal();
    app.vault_crypto.title_draft = "Private Note".into();
    app.vault_crypto.password_draft.push_str(PASSWORD);
    app.vault_crypto.confirm_draft.push_str(PASSWORD);
    let revision = app.input.save_revision;
    app.submit_crypto_modal();
    let path = app.note.selected_path.clone().unwrap();
    assert_eq!(app.input.save_revision, revision + 1);
    assert_ciphertext_baseline(&app, &path);
    let created = app.read_encrypted_note_with_sha(&path).unwrap().0;
    assert_eq!(created.frontmatter.title, "Private Note");
    assert!(created.body.contains("change-me"));
    assert!(app.index.search("change-me").unwrap().is_empty());

    app.note.current_doc = secret_note();
    app.note.dirty = true;
    assert_eq!(app.save_current_note_guarded(false, false), Ok(()));
    assert_no_indexed_secrets(&app, &path);
    assert!(app.collect_embedded_notes_for_paths(&[path]).is_empty());
    assert!(app.vault.embedded_notes_cache.is_empty());
}

#[test]
fn encrypt_existing_blocks_dirty_conflicts_with_or_without_master_password() {
    let vault = TestVault::new();
    save_note(&vault.0, "plain.md", &secret_note()).unwrap();
    let mut app = vault.app();
    app.open_note("plain.md");
    app.note.current_doc.body = "Uncommitted local text\n".into();
    app.note.dirty = true;
    let external = NoteDocument::parse("External text\n", "Plain");
    save_note(&vault.0, "plain.md", &external).unwrap();

    app.open_encrypt_existing_modal("plain.md");
    app.vault_crypto.password_draft.push_str(PASSWORD);
    app.vault_crypto.confirm_draft.push_str(PASSWORD);
    app.submit_crypto_modal();
    assert!(!app.vault_crypto.is_unlocked());
    assert!(app.note.dirty && app.note.external_conflict);
    assert!(!vault.0.join("plain.md.enc").exists());

    app.vault_crypto.master_password = Some(Zeroizing::new(PASSWORD.into()));
    app.open_encrypt_existing_modal("plain.md");
    assert!(app.note.dirty && app.note.external_conflict);
    assert_eq!(app.note.current_doc.body, "Uncommitted local text\n");
    assert_eq!(
        fs::read_to_string(vault.0.join("plain.md")).unwrap(),
        external.serialize()
    );
    assert!(!vault.0.join("plain.md.enc").exists());
}

#[test]
fn encrypt_existing_refuses_to_overwrite_existing_encrypted_file() {
    let vault = TestVault::new();
    let mut app = vault.app();
    let source = secret_note().serialize();
    fs::write(vault.0.join("doc.md"), source.as_bytes()).unwrap();
    let sentinel = b"existing ciphertext";
    fs::write(vault.0.join("doc.md.enc"), sentinel).unwrap();
    app.open_encrypt_existing_modal("doc.md");
    app.vault_crypto.password_draft.push_str(PASSWORD);
    app.vault_crypto.confirm_draft.push_str(PASSWORD);
    app.submit_crypto_modal();

    assert_eq!(
        app.vault_crypto.modal_error.as_deref(),
        Some("Encrypted file already exists — original .md kept")
    );
    assert_eq!(ciphertext(&app, "doc.md"), source.as_bytes());
    assert_eq!(ciphertext(&app, "doc.md.enc"), sentinel);
}

#[test]
fn encrypt_existing_keeps_source_md_if_modified_externally() {
    let vault = TestVault::new();
    save_note(&vault.0, "doc.md", &secret_note()).unwrap();
    let mut app = vault.app();
    app.open_note("doc.md");
    let source_sha = app.vault.open_doc_saved_shas["doc.md"].clone();
    let external = b"External edit to the clean note\n";
    fs::write(vault.0.join("doc.md"), external).unwrap();
    app.open_encrypt_existing_modal("doc.md");
    app.vault_crypto.password_draft.push_str(PASSWORD);
    app.vault_crypto.confirm_draft.push_str(PASSWORD);
    app.submit_crypto_modal();

    assert_eq!(
        app.vault_crypto.modal_error.as_deref(),
        Some("Original .md changed on disk — encryption cancelled")
    );
    assert_eq!(ciphertext(&app, "doc.md"), external);
    assert!(!vault.0.join("doc.md.enc").exists());

    // Model an edit between reading the source and attempting to purge it.
    let sentinel = b"new ciphertext";
    fs::write(vault.0.join("doc.md.enc"), sentinel).unwrap();
    assert_eq!(
        purge_source_md_if_sha_matches(&vault.0, "doc.md", &source_sha, Lang::En),
        Err("Original .md changed during encryption — both files kept".into())
    );
    assert_eq!(ciphertext(&app, "doc.md"), external);
    assert_eq!(ciphertext(&app, "doc.md.enc"), sentinel);
    assert!(app
        .index
        .list_notes()
        .unwrap()
        .iter()
        .any(|n| n.path == "doc.md"));
}

#[test]
fn create_encrypted_skips_unindexed_existing_file_on_disk() {
    let vault = TestVault::new();
    let mut app = vault.app();
    let sentinel = b"unindexed ciphertext";
    fs::write(vault.0.join("secret.md.enc"), sentinel).unwrap();
    assert!(!app.existing_paths_set().contains("secret.md.enc"));
    app.open_create_encrypted_modal();
    app.vault_crypto.title_draft = "Secret".into();
    app.vault_crypto.password_draft.push_str(PASSWORD);
    app.vault_crypto.confirm_draft.push_str(PASSWORD);
    app.submit_crypto_modal();

    assert!(app.vault_crypto.modal_error.is_none());
    assert_eq!(app.note.selected_path.as_deref(), Some("secret-2.md.enc"));
    assert_eq!(ciphertext(&app, "secret.md.enc"), sentinel);
    assert_ciphertext_baseline(&app, "secret-2.md.enc");
}

#[test]
fn new_encrypted_file_derives_fresh_salt_for_cached_path() {
    let vault = TestVault::new();
    let mut app = vault.app();
    let path = "secret.md.enc";
    let doc = secret_note();
    app.set_unlocked_password(Zeroizing::new(PASSWORD.into()));
    app.save_encrypted_note_doc_with_sha(path, &doc, PASSWORD)
        .unwrap();
    let old: EncryptedEnvelope = serde_json::from_slice(&ciphertext(&app, path)).unwrap();
    fs::remove_file(vault.0.join(path)).unwrap();
    assert!(app.vault_crypto.cached_note_keys.contains_key(path));

    assert!(app
        .save_new_encrypted_note_doc_with_sha(path, &doc, PASSWORD)
        .is_ok());

    let new: EncryptedEnvelope = serde_json::from_slice(&ciphertext(&app, path)).unwrap();
    assert_ne!(new.salt, old.salt);
    assert_eq!(app.read_encrypted_note_with_sha(path).unwrap().0, doc);
    app.save_encrypted_note_doc_with_sha(path, &doc, PASSWORD)
        .unwrap();
    let saved: EncryptedEnvelope = serde_json::from_slice(&ciphertext(&app, path)).unwrap();
    assert_eq!(saved.salt, new.salt);
}

#[test]
fn switch_vault_clears_cached_note_keys() {
    let vault_a = TestVault::new();
    let vault_b = TestVault::new();
    let mut app = vault_a.app();
    let path = "secret.md.enc";
    let doc = secret_note();
    app.save_encrypted_note_doc_with_sha(path, &doc, PASSWORD)
        .unwrap();
    unlock(&mut app, path, PASSWORD);
    app.save_encrypted_note_doc_with_sha(path, &doc, PASSWORD)
        .unwrap();
    assert!(app.vault_crypto.cached_note_keys.contains_key(path));

    app.switch_vault(vault_b.0.to_str().unwrap());

    assert_eq!(app.config.vault_dir, vault_b.0);
    assert!(app.vault_crypto.cached_note_keys.is_empty());
    assert!(app.vault_crypto.master_password().is_none());
}

#[test]
fn unlock_with_different_password_closes_encrypted_split_pane_and_clears_keys() {
    const OTHER_PASSWORD: &str = "another test vault password";
    const TARGET: &str = "other.md.enc";
    let vault = TestVault::new();
    let mut app = vault.app();
    open_two_encrypted_notes(&mut app);
    app.save_encrypted_note_doc_with_sha(TARGET, &secret_note(), OTHER_PASSWORD)
        .unwrap();
    let split = split_note(&mut app);
    split.doc.body = "Save with the original password\n".into();
    split.dirty = true;
    assert!(app.vault_crypto.cached_note_keys.contains_key(SPLIT));

    unlock(&mut app, TARGET, OTHER_PASSWORD);

    assert!(app.vault_crypto.modal_error.is_none());
    assert!(app.split.right.is_none());
    assert_eq!(app.split.active_pane, SplitPane::Left);
    assert!(app.vault_crypto.cached_note_keys.is_empty());
    assert_eq!(app.vault_crypto.master_password(), Some(OTHER_PASSWORD));
    assert_eq!(app.note.selected_path.as_deref(), Some(TARGET));
    assert_eq!(app.note.current_doc.body, SECRET_BODY);
    assert_eq!(
        app.read_encrypted_note_with_sha_and_password(SPLIT, PASSWORD)
            .unwrap()
            .0
            .body,
        "Save with the original password\n"
    );
}

#[test]
fn encrypt_existing_removes_plaintext_file_index_rows_and_embedded_cache() {
    let vault = TestVault::new();
    save_note(&vault.0, "plain.md", &secret_note()).unwrap();
    let mut app = vault.app();
    app.open_note("plain.md");
    assert!(!app
        .index
        .search("SECRET_BODY_TOKEN_991")
        .unwrap()
        .is_empty());
    assert!(!app.index.list_all_links().unwrap().is_empty());
    assert!(!app.index.list_tasks().unwrap().is_empty());
    assert!(!app
        .collect_embedded_notes_for_paths(&["plain.md".into()])
        .is_empty());
    let revision = app.input.save_revision;

    app.open_encrypt_existing_modal("plain.md");
    app.vault_crypto.password_draft.push_str(PASSWORD);
    app.vault_crypto.confirm_draft.push_str(PASSWORD);
    app.submit_crypto_modal();

    let path = "plain.md.enc";
    assert_eq!(app.input.save_revision, revision + 1);
    assert_eq!(app.note.selected_path.as_deref(), Some(path));
    assert!(!vault.0.join("plain.md").exists());
    assert!(!app.vault.open_doc_saved_shas.contains_key("plain.md"));
    assert_ciphertext_baseline(&app, path);
    assert_eq!(
        app.read_encrypted_note_with_sha(path).unwrap().0.body,
        SECRET_BODY
    );
    assert_no_indexed_secrets(&app, path);
    assert!(app.index.list_all_links().unwrap().is_empty());
    assert!(app.index.list_tasks().unwrap().is_empty());
    assert!(app.vault.embedded_notes_cache.is_empty());
}

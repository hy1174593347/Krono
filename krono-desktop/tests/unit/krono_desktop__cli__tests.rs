// Auto-moved from krono-desktop/src/cli.rs (mod tests)

use super::*;

#[test]
fn run_add_refuses_to_create_plaintext_when_encrypted_daily_exists() {
    let dir = std::env::temp_dir().join(format!("krono_cli_enc_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let today = krono_core::daily::SimpleDate::from_ymd(2026, 12, 6).unwrap();
    let enc_rel = format!("{}.enc", daily_note_rel_path(today));
    let enc_full = dir.join(&enc_rel);
    std::fs::create_dir_all(enc_full.parent().unwrap()).unwrap();
    std::fs::write(&enc_full, b"KRN1...").unwrap();

    let err = run_add_in_vault(&dir, today, crate::i18n::Lang::En, "", "hello").unwrap_err();
    assert!(err.contains(".md.enc"), "{err}");
    assert!(!dir.join(daily_note_rel_path(today)).exists());

    let _ = std::fs::remove_dir_all(&dir);
}

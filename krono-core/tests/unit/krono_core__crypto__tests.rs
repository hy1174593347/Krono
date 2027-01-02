// krono_core 的 crypto 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/crypto.rs (mod tests)

use super::*;

#[test]
fn round_trip_encrypt_decrypt_cyrillic() {
    let text = "# Секреты\nСервис: GitHub\nПароль: супер-секретный-пароль-123";
    let enc = encrypt_note_str(text, "master-pass").expect("encrypt");
    let dec = decrypt_note_str(&enc, "master-pass").expect("decrypt");
    assert_eq!(&*dec, text);
}

#[test]
fn wrong_password_returns_error_without_panic() {
    let enc = encrypt_note_bytes(b"secret payload", "correct-pass").unwrap();
    let err = decrypt_note_bytes(&enc, "wrong-pass").unwrap_err();
    assert!(err.contains("Decryption failed"));
}

#[test]
fn tampered_ciphertext_fails_aead_check() {
    let enc = encrypt_note_str("hello vault", "pw123").unwrap();
    let mut env: EncryptedEnvelope = serde_json::from_str(&enc).unwrap();
    let mut raw = BASE64.decode(&env.ciphertext).unwrap();
    raw[0] ^= 0xFF;
    env.ciphertext = BASE64.encode(raw);
    let tampered = serde_json::to_string(&env).unwrap();
    assert!(decrypt_note_str(&tampered, "pw123").is_err());
}

#[test]
fn empty_password_is_rejected() {
    assert!(encrypt_note_bytes(b"abc", "").is_err());
}

#[test]
fn each_encryption_uses_unique_salt_and_nonce() {
    let e1: EncryptedEnvelope =
        serde_json::from_str(&encrypt_note_str("same", "pw").unwrap()).unwrap();
    let e2: EncryptedEnvelope =
        serde_json::from_str(&encrypt_note_str("same", "pw").unwrap()).unwrap();
    assert_ne!(e1.salt, e2.salt);
    assert_ne!(e1.nonce, e2.nonce);
    assert_ne!(e1.ciphertext, e2.ciphertext);
}

#[test]
fn parses_secret_block_entries() {
    let body =
        "# Банк\nСервис: Tinkoff\nЛогин: user@mail.ru\nПароль: S3cr3t!\nAPI-ключ: tok_abc123";
    let parsed = parse_secret_block(body);
    assert_eq!(parsed.title.as_deref(), Some("Банк"));
    assert_eq!(parsed.entries.len(), 4);
    assert!(!parsed.entries[0].sensitive);
    assert!(!parsed.entries[1].sensitive);
    assert!(parsed.entries[2].sensitive);
    assert!(parsed.entries[3].sensitive);
    assert_eq!(parsed.entries[2].value, "S3cr3t!");
}

#[test]
fn derived_note_key_roundtrips_with_standard_decrypt_and_rotates_nonce() {
    let derived = DerivedNoteKey::derive_new("session-pass").expect("derive key");
    let b1 = derived.encrypt_bytes(b"first draft").expect("encrypt 1");
    let b2 = derived.encrypt_bytes(b"second draft").expect("encrypt 2");

    let e1: EncryptedEnvelope = serde_json::from_slice(&b1).unwrap();
    let e2: EncryptedEnvelope = serde_json::from_slice(&b2).unwrap();
    assert_eq!(e1.salt, e2.salt);
    assert_ne!(e1.nonce, e2.nonce);

    let d1 = decrypt_note_bytes(&b1, "session-pass").unwrap();
    let d2 = decrypt_note_bytes(&b2, "session-pass").unwrap();
    assert_eq!(&*d1, b"first draft");
    assert_eq!(&*d2, b"second draft");
}

#[test]
fn decrypt_note_str_rejects_invalid_utf8() {
    let enc = encrypt_note_bytes(&[0xFF, 0xFE, 0xFD], "pw").unwrap();
    let enc_str = String::from_utf8(enc).unwrap();
    assert!(decrypt_note_str(&enc_str, "pw").is_err());
}

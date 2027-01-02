// krono_desktop 的 sync__secrets 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/secrets.rs (mod tests)

use super::*;
use std::cell::RefCell;

struct MockBackend {
    stored: RefCell<Option<String>>,
    fail_set: bool,
}

impl SecretBackend for MockBackend {
    fn get(&self) -> Result<Option<Zeroizing<String>>, String> {
        Ok(self.stored.borrow().clone().map(Zeroizing::new))
    }

    fn set(&self, secret: &str) -> Result<(), String> {
        if self.fail_set {
            return Err("mock keyring unavailable".to_string());
        }
        *self.stored.borrow_mut() = Some(secret.to_string());
        Ok(())
    }

    fn delete(&self) -> Result<(), String> {
        *self.stored.borrow_mut() = None;
        Ok(())
    }
}

#[test]
fn migration_wipes_legacy_token_only_on_success() {
    let backend = MockBackend {
        stored: RefCell::new(None),
        fail_set: false,
    };
    let mut legacy = "  ghp_secret_123  ".to_string();
    let migrated = migrate_legacy_token_with(&mut legacy, &backend).unwrap();
    assert!(migrated);
    assert!(legacy.is_empty());
    assert_eq!(
        backend.get().unwrap().as_deref().map(String::as_str),
        Some("ghp_secret_123")
    );
}

#[test]
fn migration_preserves_legacy_token_when_keyring_fails() {
    let backend = MockBackend {
        stored: RefCell::new(None),
        fail_set: true,
    };
    let mut legacy = "ghp_secret_123".to_string();
    let res = migrate_legacy_token_with(&mut legacy, &backend);
    assert!(res.is_err());
    assert_eq!(legacy, "ghp_secret_123");
    assert!(backend.get().unwrap().is_none());
}

#[test]
fn migration_skips_empty_token_without_writing() {
    let backend = MockBackend {
        stored: RefCell::new(None),
        fail_set: true,
    };
    let mut legacy = "   ".to_string();
    let migrated = migrate_legacy_token_with(&mut legacy, &backend).unwrap();
    assert!(!migrated);
    assert!(legacy.is_empty());
}

#[test]
fn tmdb_token_save_load_delete_via_backend() {
    let backend = MockBackend {
        stored: RefCell::new(None),
        fail_set: false,
    };
    backend.set("tmdb_v4_key").unwrap();
    assert_eq!(
        backend.get().unwrap().as_deref().map(String::as_str),
        Some("tmdb_v4_key")
    );
    backend.delete().unwrap();
    assert!(backend.get().unwrap().is_none());
}

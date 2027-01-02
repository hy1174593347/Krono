//! 同步密钥管理：令牌与凭据的安全存取。（AI 补充的中文注释）
use zeroize::{Zeroize, Zeroizing};

/// 常量：KEYRING SERVICE。
pub const KEYRING_SERVICE: &str = "io.krono.Krono";
/// 常量：KEYRING USER。
pub const KEYRING_USER: &str = "github_token";
/// 常量：KEYRING TMDB USER。
pub const KEYRING_TMDB_USER: &str = "tmdb_api_key";

/// 特征：密钥 Backend。
pub trait SecretBackend {
    fn get(&self) -> Result<Option<Zeroizing<String>>, String>;
    fn set(&self, secret: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

/// 结构体：Keyring Slot。
pub struct KeyringSlot(pub &'static str);

/// 常量：GITHUB KEYRING。
pub const GITHUB_KEYRING: KeyringSlot = KeyringSlot(KEYRING_USER);
/// 常量：TMDB KEYRING。
pub const TMDB_KEYRING: KeyringSlot = KeyringSlot(KEYRING_TMDB_USER);

impl KeyringSlot {
    fn entry(&self) -> Result<keyring::Entry, String> {
        keyring::Entry::new(KEYRING_SERVICE, self.0).map_err(|e| format!("keyring init error: {e}"))
    }
}

impl SecretBackend for KeyringSlot {
    fn get(&self) -> Result<Option<Zeroizing<String>>, String> {
        let entry = self.entry()?;
        match entry.get_password() {
            Ok(secret) => {
                if secret.trim().is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(Zeroizing::new(secret)))
                }
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("keyring read error: {e}")),
        }
    }

    fn set(&self, secret: &str) -> Result<(), String> {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return Err("token cannot be empty".to_string());
        }
        let entry = self.entry()?;
        entry
            .set_password(trimmed)
            .map_err(|e| format!("keyring write error: {e}"))
    }

    fn delete(&self) -> Result<(), String> {
        let entry = self.entry()?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("keyring delete error: {e}")),
        }
    }
}

/// 加载 github 令牌。
pub fn load_github_token() -> Result<Option<Zeroizing<String>>, String> {
    GITHUB_KEYRING.get()
}

/// 保存 github 令牌。
pub fn save_github_token(token: &str) -> Result<(), String> {
    GITHUB_KEYRING.set(token)
}

/// 删除 github 令牌。
pub fn delete_github_token() -> Result<(), String> {
    GITHUB_KEYRING.delete()
}

/// 判断是否含有 github 令牌。
pub fn has_github_token() -> bool {
    matches!(load_github_token(), Ok(Some(_)))
}

/// 加载 TMDB 令牌。
pub fn load_tmdb_token() -> Result<Option<Zeroizing<String>>, String> {
    TMDB_KEYRING.get()
}

/// 保存 TMDB 令牌。
pub fn save_tmdb_token(token: &str) -> Result<(), String> {
    TMDB_KEYRING.set(token)
}

/// 删除 TMDB 令牌。
pub fn delete_tmdb_token() -> Result<(), String> {
    TMDB_KEYRING.delete()
}

/// 判断是否含有 TMDB 令牌。
pub fn has_tmdb_token() -> bool {
    matches!(load_tmdb_token(), Ok(Some(_)))
}

/// Moves a non-empty legacy plaintext token into `backend` and wipes `legacy_token`
/// ONLY after `backend.set` returns `Ok(())`.
pub fn migrate_legacy_token_with<B: SecretBackend>(
    legacy_token: &mut String,
    backend: &B,
) -> Result<bool, String> {
    let trimmed = legacy_token.trim().to_string();
    if trimmed.is_empty() {
        legacy_token.zeroize();
        legacy_token.clear();
        return Ok(false);
    }
    let wrapped = Zeroizing::new(trimmed);
    backend.set(wrapped.as_str())?;
    legacy_token.zeroize();
    legacy_token.clear();
    Ok(true)
}

/// migrate legacy 令牌。
pub fn migrate_legacy_token(legacy_token: &mut String) -> Result<bool, String> {
    migrate_legacy_token_with(legacy_token, &GITHUB_KEYRING)
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__sync__secrets__tests.rs"]
mod tests;

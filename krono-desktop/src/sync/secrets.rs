use zeroize::{Zeroize, Zeroizing};

pub const KEYRING_SERVICE: &str = "io.krono.Krono";
pub const KEYRING_USER: &str = "github_token";
pub const KEYRING_TMDB_USER: &str = "tmdb_api_key";

pub trait SecretBackend {
    fn get(&self) -> Result<Option<Zeroizing<String>>, String>;
    fn set(&self, secret: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

pub struct KeyringSlot(pub &'static str);

pub const GITHUB_KEYRING: KeyringSlot = KeyringSlot(KEYRING_USER);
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

pub fn load_github_token() -> Result<Option<Zeroizing<String>>, String> {
    GITHUB_KEYRING.get()
}

pub fn save_github_token(token: &str) -> Result<(), String> {
    GITHUB_KEYRING.set(token)
}

pub fn delete_github_token() -> Result<(), String> {
    GITHUB_KEYRING.delete()
}

pub fn has_github_token() -> bool {
    matches!(load_github_token(), Ok(Some(_)))
}

pub fn load_tmdb_token() -> Result<Option<Zeroizing<String>>, String> {
    TMDB_KEYRING.get()
}

pub fn save_tmdb_token(token: &str) -> Result<(), String> {
    TMDB_KEYRING.set(token)
}

pub fn delete_tmdb_token() -> Result<(), String> {
    TMDB_KEYRING.delete()
}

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

pub fn migrate_legacy_token(legacy_token: &mut String) -> Result<bool, String> {
    migrate_legacy_token_with(legacy_token, &GITHUB_KEYRING)
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__sync__secrets__tests.rs"]
mod tests;

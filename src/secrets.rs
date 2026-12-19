use anyhow::{anyhow, Context, Result};
use keyring::{Entry, Error as KeyringError};

pub const SERVICE_NAME: &str = "xui";
pub const KEY_ACCESS_TOKEN: &str = "access_token";
pub const KEY_USER_ID: &str = "user_id";
pub const KEY_BEARER_TOKEN: &str = "bearer_token";

/// Formats a namespaced OS Keychain account identifier: `xui:<profile>:<key>`.
pub fn format_key(profile: &str, key: &str) -> String {
    format!("{SERVICE_NAME}:{profile}:{key}")
}

/// Stored credentials loaded from the OS Keychain for a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    pub access_token: String,
    pub user_id: String,
    pub bearer_token: Option<String>,
}

/// Thin wrapper around `keyring` v3 ensuring secrets are only stored in the OS Keychain.
pub struct SecretStore;

impl SecretStore {
    fn entry(profile: &str, key: &str) -> Result<Entry> {
        let namespaced = format_key(profile, key);
        Entry::new(SERVICE_NAME, &namespaced)
            .with_context(|| format!("Failed to initialize OS Keychain entry for {namespaced}"))
    }

    pub fn set(profile: &str, key: &str, value: &str) -> Result<()> {
        let entry = Self::entry(profile, key)?;
        entry.set_password(value).with_context(|| {
            format!(
                "Failed to store secret {} in OS Keychain",
                format_key(profile, key)
            )
        })
    }

    pub fn get(profile: &str, key: &str) -> Result<Option<String>> {
        let entry = Self::entry(profile, key)?;
        match entry.get_password() {
            Ok(val) => Ok(Some(val)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(err) => Err(err).with_context(|| {
                format!(
                    "Failed to read secret {} from OS Keychain",
                    format_key(profile, key)
                )
            }),
        }
    }

    pub fn delete(profile: &str, key: &str) -> Result<bool> {
        let entry = Self::entry(profile, key)?;
        match entry.delete_credential() {
            Ok(()) => Ok(true),
            Err(KeyringError::NoEntry) => Ok(false),
            Err(err) => Err(err).with_context(|| {
                format!(
                    "Failed to delete secret {} from OS Keychain",
                    format_key(profile, key)
                )
            }),
        }
    }

    pub fn load_credentials(profile: &str) -> Result<Credentials> {
        let access_token = Self::get(profile, KEY_ACCESS_TOKEN)?.ok_or_else(|| {
            anyhow!(
                "No access token found for profile '{profile}'. Run `xui auth login` first."
            )
        })?;
        let user_id = Self::get(profile, KEY_USER_ID)?.ok_or_else(|| {
            anyhow!(
                "No user ID found for profile '{profile}'. Run `xui auth login` first."
            )
        })?;
        let bearer_token = Self::get(profile, KEY_BEARER_TOKEN)?;
        Ok(Credentials {
            access_token,
            user_id,
            bearer_token,
        })
    }

    pub fn save_credentials(
        profile: &str,
        access_token: &str,
        user_id: &str,
        bearer_token: Option<&str>,
    ) -> Result<()> {
        Self::set(profile, KEY_ACCESS_TOKEN, access_token)?;
        Self::set(profile, KEY_USER_ID, user_id)?;
        if let Some(bearer) = bearer_token {
            if !bearer.trim().is_empty() {
                Self::set(profile, KEY_BEARER_TOKEN, bearer.trim())?;
            }
        }
        Ok(())
    }

    pub fn clear_credentials(profile: &str) -> Result<usize> {
        let mut removed = 0;
        for key in [KEY_ACCESS_TOKEN, KEY_USER_ID, KEY_BEARER_TOKEN] {
            if Self::delete(profile, key)? {
                removed += 1;
            }
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_keychain_namespaced_keys() {
        assert_eq!(
            format_key("default", KEY_ACCESS_TOKEN),
            "xui:default:access_token"
        );
        assert_eq!(format_key("work", KEY_USER_ID), "xui:work:user_id");
        assert_eq!(
            format_key("personal", KEY_BEARER_TOKEN),
            "xui:personal:bearer_token"
        );
    }
}

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Non-secret local configuration stored in `config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    #[serde(default = "default_profile")]
    pub active_profile: String,
    #[serde(default = "default_feed_limit")]
    pub default_limit: usize,
    #[serde(default = "default_bidi")]
    pub bidi: bool,
    #[serde(default = "default_inline_images")]
    pub inline_images: bool,
}

fn default_profile() -> String {
    "default".to_string()
}

fn default_feed_limit() -> usize {
    20
}

fn default_bidi() -> bool {
    true
}

fn default_inline_images() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            active_profile: default_profile(),
            default_limit: default_feed_limit(),
            bidi: default_bidi(),
            inline_images: default_inline_images(),
        }
    }
}

impl Config {
    /// Returns the OS-appropriate path to `config.toml`.
    pub fn config_path() -> Result<PathBuf> {
        let proj_dirs = ProjectDirs::from("", "", "xui")
            .context("Could not determine OS configuration directory for xui")?;
        Ok(proj_dirs.config_dir().join("config.toml"))
    }

    /// Loads config from the default OS path, returning defaults if the file does not exist.
    pub fn load() -> Result<Self> {
        let path = Self::config_path()?;
        Self::load_from(&path)
    }

    /// Loads config from a specific path, returning defaults if the file does not exist.
    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file at {}", path.display()))?;
        let cfg: Self = toml::from_str(&raw)
            .with_context(|| format!("Failed to parse TOML config at {}", path.display()))?;
        Ok(cfg)
    }

    /// Saves config to the default OS path.
    #[allow(dead_code)]
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path()?;
        self.save_to(&path)
    }

    /// Saves config to a specific path, creating parent directories if needed.
    #[allow(dead_code)]
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create config directory {}", parent.display())
            })?;
        }
        let serialized =
            toml::to_string_pretty(self).context("Failed to serialize config to TOML")?;
        fs::write(path, serialized)
            .with_context(|| format!("Failed to write config file at {}", path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn config_roundtrip_toml() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("xui-config-test-{unique}"));
        let path = temp_dir.join("config.toml");

        let original = Config {
            active_profile: "work".to_string(),
            default_limit: 42,
            bidi: false,
            inline_images: false,
        };
        original.save_to(&path).expect("save config");

        let loaded = Config::load_from(&path).expect("load config");
        assert_eq!(loaded, original);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn config_defaults_when_missing() {
        let missing = std::env::temp_dir().join("xui-nonexistent-config-xyz.toml");
        let cfg = Config::load_from(&missing).expect("load default config");
        assert_eq!(cfg.active_profile, "default");
        assert_eq!(cfg.default_limit, 20);
    }
}

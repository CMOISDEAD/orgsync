use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub const DEFAULT_ROOT: &str = "~/org";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server: String,
    pub token: String,
    #[serde(default = "default_root")]
    pub root: String,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).with_context(|| {
            format!(
                "reading {}; run `orgsync init --server <url> --token <token>` first",
                path.display()
            )
        })?;
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, toml::to_string_pretty(self)?)?;
        restrict_permissions(path)?;
        Ok(())
    }

    pub fn root_dir(&self) -> PathBuf {
        expand_home(&self.root)
    }
}

pub fn config_path() -> PathBuf {
    std::env::var_os("ORGSYNC_CONFIG").map_or_else(
        || app_dir(dirs::config_dir()).join("config.toml"),
        PathBuf::from,
    )
}

pub fn state_path() -> PathBuf {
    std::env::var_os("ORGSYNC_STATE").map_or_else(
        || app_dir(dirs::state_dir().or_else(dirs::data_local_dir)).join("state.json"),
        PathBuf::from,
    )
}

pub fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ if path == "~" => dirs::home_dir().unwrap_or_else(|| PathBuf::from(path)),
        _ => PathBuf::from(path),
    }
}

fn default_root() -> String {
    DEFAULT_ROOT.to_string()
}

fn app_dir(base: Option<PathBuf>) -> PathBuf {
    base.unwrap_or_else(|| PathBuf::from(".")).join("orgsync")
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> Result<()> {
    Ok(())
}

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use serde::Deserialize;

use crate::Cli;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ConfigFile {
    pub poll_interval_ms: Option<u64>,
    pub ascii: Option<bool>,
    pub theme: Option<String>,
    pub show_unknown: Option<bool>,
    pub worktree_section: Option<String>, // auto|always|never
}

#[derive(Debug, Clone)]
pub struct Config {
    pub poll_interval_ms: u64,
    pub ascii: bool,
    pub theme: String,
    pub worktree_section: WorktreeSectionMode,
}

#[derive(Debug, Clone, Copy)]
pub enum WorktreeSectionMode {
    Auto,
    Always,
    Never,
}

impl Config {
    pub fn load_with_overrides(cli: &Cli) -> Result<Self> {
        let file = load_file().unwrap_or_default();
        let theme = cli
            .theme
            .clone()
            .or(file.theme)
            .unwrap_or_else(|| "default".into());
        let mode = match file.worktree_section.as_deref().unwrap_or("auto") {
            "always" => WorktreeSectionMode::Always,
            "never" => WorktreeSectionMode::Never,
            _ => WorktreeSectionMode::Auto,
        };
        Ok(Self {
            poll_interval_ms: cli
                .poll_ms
                .or(file.poll_interval_ms)
                .unwrap_or(2000),
            ascii: cli.ascii || file.ascii.unwrap_or(false),
            theme,
            worktree_section: mode,
        })
    }

    pub fn poll_interval(&self) -> Duration {
        Duration::from_millis(self.poll_interval_ms)
    }
}

fn load_file() -> Option<ConfigFile> {
    let path = config_path()?;
    let s = std::fs::read_to_string(path).ok()?;
    toml::from_str::<ConfigFile>(&s).ok()
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("ccmonitor").join("config.toml"))
}

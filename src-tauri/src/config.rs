use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub const APP_ID: &str = "de.laserbib.app";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub width_mm: f64,
    pub height_mm: f64,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            id: "standard".into(),
            name: "Standardbett".into(),
            width_mm: 400.0,
            height_mm: 400.0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Collection {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FileOverride {
    pub material: Option<String>,
    pub thickness_mm: Option<f64>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryEntry {
    pub path: String,
    pub at: u64,
    pub material: Option<String>,
    pub seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub folders: Vec<String>,
    pub excluded: Vec<String>,
    pub machines: Vec<Machine>,
    pub active_machine: Option<String>,
    pub collections: Vec<Collection>,
    pub favorites: Vec<String>,
    pub notes: HashMap<String, String>,
    pub file_collections: HashMap<String, Vec<String>>,
    pub overrides: HashMap<String, FileOverride>,
    pub history: Vec<HistoryEntry>,
    pub language: String,
    pub theme: String,
    pub font_size: u32,
    pub view: String,
    pub sort: String,
    pub tray: bool,
    pub autostart: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            excluded: Vec::new(),
            machines: vec![Machine::default()],
            active_machine: Some("standard".into()),
            collections: Vec::new(),
            favorites: Vec::new(),
            notes: HashMap::new(),
            file_collections: HashMap::new(),
            overrides: HashMap::new(),
            history: Vec::new(),
            language: "de".into(),
            theme: "light".into(),
            font_size: 100,
            view: "grid".into(),
            sort: "name".into(),
            tray: true,
            autostart: false,
        }
    }
}

pub fn normalize_key(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

pub fn portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .map(|s| s.contains("portable"))
        .unwrap_or(false)
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

pub fn config_path() -> PathBuf {
    if portable() {
        return exe_dir().join("config.json");
    }
    env_dir("APPDATA")
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_ID)
        .join("config.json")
}

pub fn cache_dir() -> PathBuf {
    if portable() {
        return exe_dir().join("cache");
    }
    env_dir("LOCALAPPDATA")
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_ID)
        .join("cache")
}

pub fn load() -> Config {
    let path = config_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Config::default(),
    }
}

pub fn save(config: &Config) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

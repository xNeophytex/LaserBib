use crate::config::{normalize_key, Config};
use crate::preview::LayerInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const MAX_FILES: usize = 40_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub path: String,
    pub name: String,
    pub ext: String,
    pub kind: String,
    pub size: u64,
    pub modified: u64,
    pub folder: String,
    pub material: Option<String>,
    pub thickness_mm: Option<f64>,
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    pub layers: Vec<LayerInfo>,
    pub note: Option<String>,
    pub favorite: bool,
    pub collections: Vec<String>,
    pub tags: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CachedDims {
    size: u64,
    modified: u64,
    width_mm: Option<f64>,
    height_mm: Option<f64>,
    layers: Vec<LayerInfo>,
    error: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    entries: HashMap<String, CachedDims>,
}

fn index_path() -> PathBuf {
    crate::config::cache_dir().join("index.json")
}

fn read_index() -> HashMap<String, CachedDims> {
    std::fs::read_to_string(index_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Index>(&text).ok())
        .map(|index| index.entries)
        .unwrap_or_default()
}

pub fn remember_dims(
    path: &Path,
    width_mm: Option<f64>,
    height_mm: Option<f64>,
    layers: &[LayerInfo],
    error: Option<String>,
) {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(_) => return,
    };
    let mut index = Index {
        entries: read_index(),
    };
    let entry = CachedDims {
        size: meta.len(),
        modified: modified_secs(&meta),
        width_mm,
        height_mm,
        layers: layers.to_vec(),
        error,
    };
    index
        .entries
        .insert(normalize_key(&path.to_string_lossy()), entry);
    if let Some(parent) = index_path().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(&index) {
        let _ = std::fs::write(index_path(), text);
    }
}

fn modified_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn kind_for(ext: &str) -> &'static str {
    match ext {
        "svg" => "svg",
        "dxf" => "dxf",
        "lbrn2" | "lbrn" => "lbrn",
        "pdf" | "ai" => "pdf",
        "plt" | "hpgl" => "plt",
        "nc" | "gcode" | "tap" | "ngc" => "gcode",
        "png" | "jpg" | "jpeg" | "bmp" | "webp" => "raster",
        "eps" | "cdr" | "rd" | "rld" => "other",
        _ => "other",
    }
}

pub fn is_supported(ext: &str) -> bool {
    matches!(
        kind_for(ext),
        "svg" | "dxf" | "lbrn" | "pdf" | "plt" | "gcode" | "raster"
    )
}

fn skip_dir(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower == "$recycle.bin"
        || lower == "system volume information"
        || lower == "node_modules"
        || lower == ".git"
        || lower == ".freebuff"
        || lower.starts_with('.')
}

fn excluded(path: &Path, excluded: &[String]) -> bool {
    let key = normalize_key(&path.to_string_lossy());
    excluded.iter().any(|e| {
        let e = normalize_key(e);
        key == e || key.starts_with(&format!("{e}\\"))
    })
}

fn guess_material(path: &Path, root: &Path) -> (Option<String>, Option<f64>) {
    let mut parts: Vec<String> = path
        .parent()
        .map(|p| {
            p.strip_prefix(root)
                .unwrap_or(p)
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    if parts.is_empty() {
        if let Some(name) = root.file_name() {
            parts.push(name.to_string_lossy().to_string());
        }
    }
    parts.reverse();
    for part in parts.iter().take(3) {
        if let Some(found) = parse_material(part) {
            return found;
        }
    }
    (None, None)
}

fn parse_material(text: &str) -> Option<(Option<String>, Option<f64>)> {
    let lower = text.to_lowercase().replace('_', " ");
    let chars: Vec<char> = lower.chars().collect();
    let mut thickness = None;
    let mut material_words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ',' || chars[i] == '.') {
                i += 1;
            }
            let mut end = i;
            while end < chars.len() && chars[end].is_whitespace() {
                end += 1;
            }
            let unit_end = (end + 2).min(chars.len());
            let unit: String = chars[end..unit_end].iter().collect();
            if unit.eq_ignore_ascii_case("mm") {
                let number: String = chars[start..i].iter().collect();
                thickness = number.replace(',', ".").parse::<f64>().ok();
                i = unit_end;
            }
            if !word.trim().is_empty() {
                material_words.push(word.trim().to_string());
                word.clear();
            }
            continue;
        }
        if c.is_alphabetic() || c == 'ä' || c == 'ö' || c == 'ü' || c == 'ß' {
            word.push(c);
        } else if !word.trim().is_empty() {
            material_words.push(word.trim().to_string());
            word.clear();
        }
        i += 1;
    }
    if !word.trim().is_empty() {
        material_words.push(word.trim().to_string());
    }
    let known = [
        "pappel", "sperrholz", "mdf", "acryl", "plexiglas", "buche", "eiche", "birke",
        "papier", "karton", "filz", "leder", "stahl", "aluminium", "glas", "schiefer",
        "bambus", "holz", "kunststoff", "plywood", "acrylic",
    ];
    let material = material_words
        .iter()
        .find(|w| known.contains(&w.as_str()))
        .map(|w| match w.as_str() {
            "acrylic" => "Acryl".to_string(),
            "plywood" => "Sperrholz".to_string(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => other.to_string(),
                }
            }
        });
    if material.is_none() && thickness.is_none() {
        return None;
    }
    Some((material, thickness))
}

pub fn scan(config: &Config) -> Result<Vec<Item>, String> {
    let cached = read_index();
    let mut items: Vec<Item> = Vec::new();

    for folder in &config.folders {
        let root = PathBuf::from(folder);
        if !root.is_dir() {
            continue;
        }
        let walker = WalkDir::new(&root)
            .follow_links(false)
            .max_depth(12)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() == 0 {
                    return true;
                }
                if entry.file_type().is_dir() {
                    return !skip_dir(&entry.file_name().to_string_lossy());
                }
                !excluded(entry.path(), &config.excluded)
            });

        for entry in walker.flatten() {
            if items.len() >= MAX_FILES {
                break;
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !is_supported(&ext) {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            let path_text = path.to_string_lossy().to_string();
            let key = normalize_key(&path_text);
            let dims = cached.get(&key);
            let (material, thickness) = guess_material(path, &root);
            let override_ = config.overrides.get(&key);
            let item = Item {
                path: path_text.clone(),
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                ext: ext.clone(),
                kind: kind_for(&ext).to_string(),
                size: meta.len(),
                modified: modified_secs(&meta),
                folder: path
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default(),
                material: override_
                    .and_then(|o| o.material.clone())
                    .or(material),
                thickness_mm: override_
                    .and_then(|o| o.thickness_mm)
                    .or(thickness),
                width_mm: dims.and_then(|d| d.width_mm),
                height_mm: dims.and_then(|d| d.height_mm),
                layers: dims.map(|d| d.layers.clone()).unwrap_or_default(),
                note: config.notes.get(&key).cloned(),
                favorite: config.favorites.iter().any(|f| normalize_key(f) == key),
                collections: config
                    .file_collections
                    .get(&key)
                    .cloned()
                    .unwrap_or_default(),
                tags: override_.map(|o| o.tags.clone()).unwrap_or_default(),
                error: dims.and_then(|d| d.error.clone()),
            };
            items.push(item);
        }
    }

    items.sort_by_key(|item| item.name.to_lowercase());
    Ok(items)
}

pub fn metadata_item(path: &Path, config: &Config) -> Option<Item> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let kind = kind_for(&ext);
    let meta = std::fs::metadata(path).ok()?;
    let path_text = path.to_string_lossy().to_string();
    let key = normalize_key(&path_text);
    let override_ = config.overrides.get(&key);
    Some(Item {
        path: path_text,
        name: path.file_name()?.to_string_lossy().to_string(),
        ext,
        kind: kind.to_string(),
        size: meta.len(),
        modified: modified_secs(&meta),
        folder: path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        material: override_.and_then(|o| o.material.clone()),
        thickness_mm: override_.and_then(|o| o.thickness_mm),
        width_mm: None,
        height_mm: None,
        layers: Vec::new(),
        note: config.notes.get(&key).cloned(),
        favorite: config.favorites.iter().any(|f| normalize_key(f) == key),
        collections: config
            .file_collections
            .get(&key)
            .cloned()
            .unwrap_or_default(),
        tags: override_.map(|o| o.tags.clone()).unwrap_or_default(),
        error: None,
    })
}

pub fn preview_cache_dir() -> PathBuf {
    crate::config::cache_dir().join("previews")
}

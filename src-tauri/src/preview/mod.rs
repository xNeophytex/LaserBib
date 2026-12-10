pub mod dxf;
pub mod gcode;
pub mod lbrn;
pub mod plt;
pub mod raster;
pub mod svg;

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_SVG: u64 = 20 * 1024 * 1024;
pub const MAX_DXF: u64 = 60 * 1024 * 1024;
pub const MAX_GCODE: u64 = 40 * 1024 * 1024;
pub const MAX_OTHER: u64 = 40 * 1024 * 1024;
pub const MAX_POINTS: usize = 500_000;

const CACHE_VERSION: &[u8] = b"laserbib-preview-v1";

const PALETTE: [&str; 8] = [
    "#1b1a17", "#1d4ed8", "#d92c3c", "#15803d", "#c9930a", "#7c3aed", "#0e7490", "#c2410c",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LayerInfo {
    pub index: i32,
    pub name: String,
    pub speed: Option<f64>,
    pub power: Option<f64>,
    pub passes: Option<u32>,
    pub interval: Option<f64>,
    pub color: String,
    pub length_mm: Option<f64>,
}

impl LayerInfo {
    pub fn new(index: i32, name: &str) -> Self {
        Self {
            index,
            name: name.to_string(),
            speed: None,
            power: None,
            passes: None,
            interval: None,
            color: layer_color(index),
            length_mm: None,
        }
    }
}

pub fn layer_color(index: i32) -> String {
    let index = index.max(0) as usize % PALETTE.len();
    PALETTE[index].to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preview {
    pub kind: String,
    pub svg: Option<String>,
    pub image: Option<String>,
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    pub length_mm: Option<f64>,
    pub layers: Vec<LayerInfo>,
    pub note: Option<String>,
    pub error: Option<String>,
    pub cached: bool,
}

impl Preview {
    pub fn none(message: &str) -> Self {
        Self {
            kind: "none".into(),
            error: Some(message.to_string()),
            ..Default::default()
        }
    }

    pub fn pdf() -> Self {
        Self {
            kind: "pdf".into(),
            note: Some("PDF-Vorschau".into()),
            ..Default::default()
        }
    }
}

#[derive(Debug, Default)]
pub struct Scene {
    pub layers: Vec<LayerInfo>,
    pub paths: Vec<(usize, Vec<(f64, f64)>)>,
    pub total_length: f64,
    pub truncated: bool,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn layer(&mut self, index: i32, name: &str) -> usize {
        if let Some(pos) = self.layers.iter().position(|l| l.index == index) {
            return pos;
        }
        self.layers.push(LayerInfo::new(index, name));
        self.layers.len() - 1
    }

    pub fn add(&mut self, layer: usize, points: Vec<(f64, f64)>) {
        if points.len() < 2{
            return;
        }
        if self.paths.len() >= MAX_POINTS {
            self.truncated = true;
            return;
        }
        let mut length = 0.0;
        for pair in points.windows(2) {
            length += ((pair[1].0 - pair[0].0).powi(2) + (pair[1].1 - pair[0].1).powi(2)).sqrt();
        }
        self.total_length += length;
        if let Some(layer) = self.layers.get_mut(layer) {
            layer.length_mm = Some(layer.length_mm.unwrap_or(0.0) + length);
        }
        self.paths.push((layer, points));
    }

    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let mut bounds: Option<(f64, f64, f64, f64)> = None;
        for (_, points) in &self.paths {
            for (x, y) in points {
                match bounds {
                    None => bounds = Some((*x, *y, *x, *y)),
                    Some((min_x, min_y, max_x, max_y)) => {
                        bounds = Some((
                            min_x.min(*x),
                            min_y.min(*y),
                            max_x.max(*x),
                            max_y.max(*y),
                        ));
                    }
                }
            }
        }
        bounds
    }

    pub fn into_preview(self) -> Preview {
        let bounds = self.bounds();
        let mut preview = Preview {
            kind: "svg".into(),
            length_mm: Some(self.total_length),
            note: self.truncated.then(|| "Vorschau gekürzt (zu viele Elemente)".to_string()),
            ..Default::default()
        };
        let Some((min_x, min_y, max_x, max_y)) = bounds else {
            preview.error = Some("Keine Zeichenelemente gefunden".into());
            return preview;
        };
        let width = (max_x - min_x).max(0.1);
        let height = (max_y - min_y).max(0.1);
        let stroke = (width.max(height) / 420.0).clamp(0.08, 1.2);
        let mut svg = String::with_capacity(self.paths.len() * 80);
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width:.3} {height:.3}\" preserveAspectRatio=\"xMidYMid meet\">"
        ));
        let mut current_layer: Option<usize> = None;
        for (layer, points) in &self.paths {
            if current_layer != Some(*layer) {
                if current_layer.is_some() {
                    svg.push_str("</g>");
                }
                let color = self
                    .layers
                    .get(*layer)
                    .map(|l| l.color.clone())
                    .unwrap_or_else(|| "#1b1a17".into());
                let index = self.layers.get(*layer).map(|l| l.index).unwrap_or(0);
                svg.push_str(&format!(
                    "<g data-layer=\"{index}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{stroke:.3}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">"
                ));
                current_layer = Some(*layer);
            }
            svg.push_str("<path d=\"M");
            for (i, (x, y)) in points.iter().enumerate() {
                if i > 0 {
                    svg.push_str(" L");
                }
                svg.push_str(&format!(" {:.3} {:.3}", x - min_x, max_y - y));
            }
            svg.push_str("\"/>");
        }
        if current_layer.is_some() {
            svg.push_str("</g>");
        }
        svg.push_str("</svg>");
        preview.svg = Some(svg);
        preview.width_mm = Some(width);
        preview.height_mm = Some(height);
        preview.layers = self.layers;
        preview
    }
}

pub fn load(path: &Path, cache_dir: &Path) -> Preview {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(err) => return Preview::none(&format!("Datei nicht lesbar: {err}")),
    };
    let hash = cache_key(path, meta.len(), &meta);
    let cache_file = cache_dir.join(format!("{hash}.json"));
    if let Ok(text) = std::fs::read_to_string(&cache_file) {
        if let Ok(mut cached) = serde_json::from_str::<Preview>(&text) {
            cached.cached = true;
            return cached;
        }
    }

    let mut preview = build(path, &meta);
    preview.cached = false;
    if preview.error.is_none() {
        if let Some(parent) = cache_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string(&preview) {
            let _ = std::fs::write(&cache_file, text);
        }
    }
    preview
}

fn cache_key(path: &Path, size: u64, meta: &std::fs::Metadata) -> String {
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut hasher = sha1_smol::Sha1::new();
    hasher.update(CACHE_VERSION);
    hasher.update(path.to_string_lossy().to_lowercase().as_bytes());
    hasher.update(&size.to_le_bytes());
    hasher.update(&modified.to_le_bytes());
    hasher.digest().to_string()
}

fn read_limited(path: &Path, size: u64, limit: u64) -> Result<String, String> {
    if size > limit {
        return Err(format!(
            "Datei zu groß für die Vorschau ({} MB)",
            size / (1024 * 1024)
        ));
    }
    std::fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
        .map_err(|err| format!("Datei nicht lesbar: {err}"))
}

pub fn build(path: &Path, meta: &std::fs::Metadata) -> Preview {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let size = meta.len();
    let result = match ext.as_str() {
        "svg" => read_limited(path, size, MAX_SVG).and_then(|text| svg::render(&text)),
        "dxf" => {
            if size > MAX_DXF {
                Err("DXF zu groß für die Vorschau (mehr als 60 MB)".into())
            } else {
                dxf::render(path)
            }
        }
        "lbrn2" | "lbrn" => {
            if size > MAX_OTHER {
                Err("LightBurn-Datei zu groß für die Vorschau".into())
            } else {
                lbrn::render(path)
            }
        }
        "pdf" | "ai" => Ok(Preview::pdf()),
        "plt" | "hpgl" => {
            if size > MAX_OTHER {
                Err("PLT-Datei zu groß für die Vorschau".into())
            } else {
                plt::render(path)
            }
        }
        "nc" | "gcode" | "tap" | "ngc" => {
            if size > MAX_GCODE {
                Err("G-Code zu groß für die Vorschau (mehr als 40 MB)".into())
            } else {
                gcode::render(path)
            }
        }
        "png" | "jpg" | "jpeg" | "bmp" | "webp" => raster::render(path),
        _ => Err("Für dieses Format gibt es keine Vorschau".into()),
    };
    match result {
        Ok(preview) => preview,
        Err(message) => Preview::none(&message),
    }
}

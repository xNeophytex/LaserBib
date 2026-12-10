use super::{Preview, Scene};
use std::path::Path;

const UNITS_PER_MM: f64 = 40.0;

fn numbers(text: &str) -> Vec<f64> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<f64>().ok())
        .collect()
}

pub fn render(path: &Path) -> Result<Preview, String> {
    let text = std::fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
        .map_err(|e| format!("Datei nicht lesbar: {e}"))?;

    let mut scene = Scene::new();
    let mut layer = scene.layer(0, "Stift 0");
    let mut x = 0.0f64;
    let mut y = 0.0f64;
    let mut absolute = true;
    let mut current: Vec<(f64, f64)> = Vec::new();

    let flush = |current: &mut Vec<(f64, f64)>, scene: &mut Scene, layer: usize| {
        if current.len() >= 2 {
            scene.add(layer, std::mem::take(current));
        } else {
            current.clear();
        }
    };

    for command in text.split(';') {
        let command = command.trim();
        if command.len() < 2 {
            continue;
        }
        let name: String = command.chars().take(2).collect::<String>().to_uppercase();
        let rest = command[2..].trim();
        match name.as_str() {
            "IN" => {
                flush(&mut current, &mut scene, layer);
                absolute = true;
                x = 0.0;
                y = 0.0;
            }
            "SP" => {
                flush(&mut current, &mut scene, layer);
                let pen = rest.trim().parse::<i32>().unwrap_or(0);
                layer = scene.layer(pen, &format!("Stift {pen}"));
            }
            "PA" => absolute = true,
            "PR" => absolute = false,
            "PU" | "PD" => {
                let values = numbers(rest);
                if let Some(fx) = values.first() {
                    let nx = if absolute { *fx / UNITS_PER_MM } else { x + *fx / UNITS_PER_MM };
                    let ny = if absolute {
                        values.get(1).copied().unwrap_or(y * UNITS_PER_MM) / UNITS_PER_MM
                    } else {
                        y + values.get(1).copied().unwrap_or(0.0) / UNITS_PER_MM
                    };
                    if name == "PU" {
                        flush(&mut current, &mut scene, layer);
                    }
                    current.push((x, y));
                    current.push((nx, ny));
                    x = nx;
                    y = ny;
                }
            }
            "CI" => {
                if let Some(radius) = numbers(rest).first() {
                    let r = radius / UNITS_PER_MM;
                    let steps = 64;
                    let points = (0..=steps)
                        .map(|i| {
                            let a = i as f64 / steps as f64 * std::f64::consts::TAU;
                            (x + r * a.cos(), y + r * a.sin())
                        })
                        .collect();
                    scene.add(layer, points);
                }
            }
            _ => {}
        }
    }
    flush(&mut current, &mut scene, layer);

    if scene.paths.is_empty() {
        return Err("In der PLT-Datei wurden keine Zeichenbefehle gefunden".into());
    }
    Ok(scene.into_preview())
}

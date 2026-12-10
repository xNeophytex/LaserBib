use super::{Preview, Scene};
use std::path::Path;

fn words(line: &str) -> Vec<(char, Option<f64>)> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() {
            let letter = c.to_ascii_uppercase();
            i += 1;
            let mut number = String::new();
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || chars[i] == '.'
                    || chars[i] == '-'
                    || chars[i] == '+')
            {
                number.push(chars[i]);
                i += 1;
            }
            out.push((letter, number.parse::<f64>().ok()));
        } else {
            i += 1;
        }
    }
    out
}

fn strip_comments(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut depth = 0;
    for c in line.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            ';' if depth == 0 => break,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn arc(
    start: (f64, f64),
    end: (f64, f64),
    center: (f64, f64),
    clockwise: bool,
) -> Vec<(f64, f64)> {
    let radius = ((start.0 - center.0).powi(2) + (start.1 - center.1).powi(2)).sqrt();
    if radius < 1e-9 {
        return vec![end];
    }
    let start_angle = (start.1 - center.1).atan2(start.0 - center.0);
    let end_angle = (end.1 - center.1).atan2(end.0 - center.0);
    let mut sweep = end_angle - start_angle;
    if clockwise && sweep > 0.0 {
        sweep -= std::f64::consts::TAU;
    }
    if !clockwise && sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    }
    let steps = ((sweep.abs() / 0.08).ceil() as usize).clamp(6, 240);
    (1..=steps)
        .map(|i| {
            let a = start_angle + sweep * i as f64 / steps as f64;
            (center.0 + radius * a.cos(), center.1 + radius * a.sin())
        })
        .collect()
}

pub fn render(path: &Path) -> Result<Preview, String> {
    let text = std::fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
        .map_err(|e| format!("Datei nicht lesbar: {e}"))?;

    let mut scene = Scene::new();
    let layer = scene.layer(0, "Werkzeugweg");

    let mut x = 0.0f64;
    let mut y = 0.0f64;
    let mut absolute = true;
    let mut unit = 1.0f64;
    let mut motion = 0u8;
    let mut current: Vec<(f64, f64)> = Vec::new();

    let flush = |current: &mut Vec<(f64, f64)>, scene: &mut Scene| {
        if current.len() >= 2 {
            scene.add(layer, std::mem::take(current));
        } else {
            current.clear();
        }
    };

    for raw in text.lines().take(1_500_000) {
        let line = strip_comments(raw);
        let line = line.trim();
        if line.is_empty() || line.starts_with('%') {
            continue;
        }
        let items = words(line);
        let mut target = (x, y);
        let mut target_set = false;
        let mut i_offset = 0.0;
        let mut j_offset = 0.0;
        let mut radius_hint: Option<f64> = None;

        for (letter, value) in &items {
            match letter {
                'G' => match *value {
                    Some(v) if (v - 0.0).abs() < 0.01 => motion = 0,
                    Some(v) if (v - 1.0).abs() < 0.01 => motion = 1,
                    Some(v) if (v - 2.0).abs() < 0.01 || (v - 3.0).abs() < 0.01 => {
                        motion = if (v - 2.0).abs() < 0.01 { 2 } else { 3 }
                    }
                    Some(v) if (v - 20.0).abs() < 0.01 => unit = 25.4,
                    Some(v) if (v - 21.0).abs() < 0.01 => unit = 1.0,
                    Some(v) if (v - 90.0).abs() < 0.01 => absolute = true,
                    Some(v) if (v - 91.0).abs() < 0.01 => absolute = false,
                    Some(v) if (v - 92.0).abs() < 0.01 => {}
                    _ => {}
                },
                'X' => {
                    if let Some(v) = value {
                        target.0 = if absolute { v * unit } else { x + v * unit };
                        target_set = true;
                    }
                }
                'Y' => {
                    if let Some(v) = value {
                        target.1 = if absolute { v * unit } else { y + v * unit };
                        target_set = true;
                    }
                }
                'I' => {
                    if let Some(v) = value {
                        i_offset = v * unit;
                    }
                }
                'J' => {
                    if let Some(v) = value {
                        j_offset = v * unit;
                    }
                }
                'R' => {
                    if let Some(v) = value {
                        radius_hint = Some(v * unit);
                    }
                }
                _ => {}
            }
        }

        if !target_set {
            continue;
        }

        match motion {
            0 | 1 => {
                if current.is_empty() {
                    current.push((x, y));
                }
                current.push(target);
                if motion == 0 {
                    flush(&mut current, &mut scene);
                }
            }
            2 | 3 => {
                if current.is_empty() {
                    current.push((x, y));
                }
                let center = if i_offset != 0.0 || j_offset != 0.0 {
                    (x + i_offset, y + j_offset)
                } else if let Some(r) = radius_hint {
                    let dx = target.0 - x;
                    let dy = target.1 - y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist < 1e-9 {
                        target
                    } else {
                        let h = (r * r - (dist / 2.0).powi(2)).max(0.0).sqrt();
                        let sign = if motion == 2 { -1.0 } else { 1.0 };
                        (
                            (x + target.0) / 2.0 - dy / dist * h * sign,
                            (y + target.1) / 2.0 + dx / dist * h * sign,
                        )
                    }
                } else {
                    target
                };
                current.extend(arc((x, y), target, center, motion == 2));
            }
            _ => {
                if current.is_empty() {
                    current.push((x, y));
                }
                current.push(target);
            }
        }
        x = target.0;
        y = target.1;
    }
    if current.len() >= 2 {
        scene.add(layer, current);
    }

    if scene.paths.is_empty() {
        return Err("Im G-Code wurden keine Werkzeugwege gefunden".into());
    }
    Ok(scene.into_preview())
}

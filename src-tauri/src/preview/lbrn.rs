use super::{Preview, Scene};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::path::Path;

type Xf = [f64; 6];

#[derive(Debug, Default)]
struct Shape {
    cut: i32,
    xform: Xf,
    verts: Vec<(f64, f64)>,
    prims: Option<String>,
    width: Option<f64>,
    height: Option<f64>,
}

fn identity() -> Xf {
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
}

fn attr(event: &quick_xml::events::BytesStart, name: &str) -> Option<String> {
    event
        .attributes()
        .flatten()
        .find(|a| a.key.as_ref().eq_ignore_ascii_case(name.as_bytes()))
        .and_then(|a| a.unescape_value().ok().map(|v| v.to_string()))
}

fn number(text: &str) -> Option<f64> {
    text.trim().trim_end_matches("mm").trim().parse().ok()
}

fn attr_number(event: &quick_xml::events::BytesStart, name: &str) -> Option<f64> {
    attr(event, name).and_then(|v| number(&v))
}

fn apply_cut_child(info: &mut super::LayerInfo, name: &[u8], value: Option<String>) {
    let number_value = value.as_deref().and_then(number);
    match name {
        b"index" => {
            if let Some(index) = number_value {
                info.index = index as i32;
            }
        }
        b"name" => {
            if let Some(label) = value {
                if !label.trim().is_empty() {
                    info.name = label;
                }
            }
        }
        b"speed" => info.speed = number_value,
        b"maxPower" => info.power = number_value,
        b"minPower" => {
            if info.power.is_none() {
                info.power = number_value;
            }
        }
        b"numPasses" => info.passes = number_value.map(|passes| passes as u32),
        b"interval" => info.interval = number_value,
        _ => {}
    }
}

fn parse_xform(text: &str) -> Option<Xf> {
    let parts: Vec<f64> = text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<f64>().ok())
        .collect();
    match parts.len() {
        6 => Some([parts[0], parts[1], parts[2], parts[3], parts[4], parts[5]]),
        4 => Some([parts[0], parts[1], parts[2], parts[3], 0.0, 0.0]),
        _ => None,
    }
}

fn transform(matrix: &Xf, p: (f64, f64)) -> (f64, f64) {
    (
        matrix[0] * p.0 + matrix[2] * p.1 + matrix[4],
        matrix[1] * p.0 + matrix[3] * p.1 + matrix[5],
    )
}

fn cubic(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), p3: (f64, f64)) -> Vec<(f64, f64)> {
    let steps = 12;
    (1..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let u = 1.0 - t;
            (
                u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0,
                u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1,
            )
        })
        .collect()
}

fn prim_points(prims: &str, verts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if verts.is_empty() {
        return Vec::new();
    }
    let tokens: Vec<&str> = prims.split_whitespace().collect();
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut current: Option<(f64, f64)> = None;
    let mut i = 0;
    while i < tokens.len() {
        let command = tokens[i].to_uppercase();
        i += 1;
        let count = match command.as_str() {
            "L" | "A" => 2,
            "Q" => 3,
            "C" | "B" => 4,
            _ => 0,
        };
        if count == 0 {
            continue;
        }
        if i + count > tokens.len() {
            break;
        }
        let indices: Vec<usize> = tokens[i..i + count]
            .iter()
            .filter_map(|t| t.parse::<usize>().ok())
            .collect();
        i += count;
        if indices.len() < count {
            continue;
        }
        let get = |index: usize| verts.get(index).copied();
        let start = get(indices[0]);
        let Some(start_point) = start else { continue };

        match command.as_str() {
            "L" => {
                if current != Some(start_point) {
                    points.push(start_point);
                }
                let end = get(indices[1]).unwrap_or(start_point);
                points.push(end);
                current = Some(end);
            }
            "Q" => {
                if current != Some(start_point) {
                    points.push(start_point);
                }
                let cp = get(indices[1]).unwrap_or(start_point);
                let end = get(indices[2]).unwrap_or(start_point);
                for step in 1..=10 {
                    let t = step as f64 / 10.0;
                    let u = 1.0 - t;
                    points.push((
                        u * u * start_point.0 + 2.0 * u * t * cp.0 + t * t * end.0,
                        u * u * start_point.1 + 2.0 * u * t * cp.1 + t * t * end.1,
                    ));
                }
                current = Some(end);
            }
            "C" | "B" => {
                if current != Some(start_point) {
                    points.push(start_point);
                }
                let p1 = get(indices[1]).unwrap_or(start_point);
                let p2 = get(indices[2]).unwrap_or(start_point);
                let end = get(indices[3]).unwrap_or(start_point);
                points.extend(cubic(start_point, p1, p2, end));
                current = Some(end);
            }
            _ => {
                if current != Some(start_point) {
                    points.push(start_point);
                }
                let end = get(indices[1]).unwrap_or(start_point);
                points.push(end);
                current = Some(end);
            }
        }
    }
    points
}

fn shape_points(shape: &Shape) -> Vec<(f64, f64)> {
    let from_prims = shape
        .prims
        .as_deref()
        .map(|prims| prim_points(prims, &shape.verts))
        .unwrap_or_default();
    let raw = if from_prims.len() >= 2 {
        from_prims
    } else if !shape.verts.is_empty() {
        shape.verts.clone()
    } else if let (Some(w), Some(h)) = (shape.width, shape.height) {
        vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h), (0.0, 0.0)]
    } else {
        Vec::new()
    };
    raw.into_iter()
        .map(|p| transform(&shape.xform, p))
        .collect()
}

pub fn render(path: &Path) -> Result<Preview, String> {
    let text = std::fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
        .map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    if !text.trim_start().starts_with('<') {
        return Err("Die Datei ist kein lesbares LightBurn-XML".into());
    }

    let mut reader = Reader::from_str(&text);
    reader.config_mut().trim_text(true);
    let mut buffer = String::new();

    let mut settings: Vec<super::LayerInfo> = Vec::new();
    let mut current_cut: Option<super::LayerInfo> = None;
    let mut shapes: Vec<(usize, Vec<(f64, f64)>)> = Vec::new();
    let mut current: Option<Shape> = None;
    let mut notes = String::new();
    let mut thumbnail: Option<String> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(event)) => {
                let name = event.local_name().as_ref().to_vec();
                buffer.clear();
                match name.as_slice() {
                    b"CutSetting" => {
                        let index = attr_number(&event, "index").unwrap_or(0.0) as i32;
                        let label = attr(&event, "name").unwrap_or_else(|| format!("Lage {index}"));
                        let mut info = super::LayerInfo::new(index, &label);
                        info.speed = attr_number(&event, "speed");
                        info.power = attr_number(&event, "maxPower");
                        info.interval = attr_number(&event, "interval");
                        info.passes = attr_number(&event, "numPasses").map(|p| p as u32);
                        current_cut = Some(info);
                    }
                    b"index" | b"name" | b"speed" | b"maxPower" | b"minPower"
                    | b"numPasses" | b"interval" => {
                        if let Some(info) = current_cut.as_mut() {
                            apply_cut_child(info, &name, attr(&event, "Value"));
                        }
                    }
                    b"Shape" => {
                        let cut = attr_number(&event, "CutIndex")
                            .or_else(|| attr_number(&event, "cutIndex"))
                            .unwrap_or(0.0) as i32;
                        let mut xform = identity();
                        if let Some(parsed) = attr(&event, "XForm").and_then(|v| parse_xform(&v)) {
                            xform = parsed;
                        }
                        current = Some(Shape {
                            cut,
                            xform,
                            verts: Vec::new(),
                            prims: None,
                            width: attr_number(&event, "W")
                                .or_else(|| attr_number(&event, "Width")),
                            height: attr_number(&event, "H")
                                .or_else(|| attr_number(&event, "Height")),
                        });
                    }
                    b"Vert" => {
                        if let Some(shape) = current.as_mut() {
                            let x = attr_number(&event, "x").unwrap_or(0.0);
                            let y = attr_number(&event, "y").unwrap_or(0.0);
                            shape.verts.push((x, y));
                        }
                    }
                    b"XForm" => {
                        if let Some(shape) = current.as_mut() {
                            let mut matrix = shape.xform;
                            let mut any = false;
                            for (key, index) in [("a", 0), ("b", 1), ("c", 2), ("d", 3), ("e", 4), ("f", 5)] {
                                if let Some(value) = attr_number(&event, key) {
                                    matrix[index] = value;
                                    any = true;
                                }
                            }
                            if any {
                                shape.xform = matrix;
                            }
                        }
                    }
                    b"Thumbnail" => {
                        if let Some(data) = attr(&event, "Data") {
                            thumbnail = Some(data);
                        }
                    }
                    _ => {}
                }

            }
            Ok(Event::Empty(event)) => {
                let name = event.local_name();
                match name.as_ref() {
                    b"CutSetting" => {
                        let index = attr_number(&event, "index").unwrap_or(0.0) as i32;
                        let label = attr(&event, "name").unwrap_or_else(|| format!("Lage {index}"));
                        let mut info = super::LayerInfo::new(index, &label);
                        info.speed = attr_number(&event, "speed");
                        info.power = attr_number(&event, "maxPower");
                        info.interval = attr_number(&event, "interval");
                        info.passes = attr_number(&event, "numPasses").map(|p| p as u32);
                        settings.push(info);
                    }
                    b"Vert" => {
                        if let Some(shape) = current.as_mut() {
                            let x = attr_number(&event, "x").unwrap_or(0.0);
                            let y = attr_number(&event, "y").unwrap_or(0.0);
                            shape.verts.push((x, y));
                        }
                    }
                    b"Thumbnail" => {
                        if let Some(data) = attr(&event, "Data") {
                            thumbnail = Some(data);
                        }
                    }
                    b"index" | b"name" | b"speed" | b"maxPower" | b"minPower"
                    | b"numPasses" | b"interval" => {
                        if let Some(info) = current_cut.as_mut() {
                            apply_cut_child(info, name.as_ref(), attr(&event, "Value"));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(event)) => {
                if let Ok(text) = event.unescape() {
                    buffer.push_str(&text);
                }
            }
            Ok(Event::CData(event)) => {
                buffer.push_str(&String::from_utf8_lossy(&event));
            }
            Ok(Event::End(event)) => {
                let name = event.local_name().as_ref().to_vec();
                match name.as_slice() {
                    b"XForm" => {
                        if let Some(shape) = current.as_mut() {
                            if let Some(matrix) = parse_xform(&buffer) {
                                shape.xform = matrix;
                            }
                        }
                    }
                    b"PrimList" => {
                        if let Some(shape) = current.as_mut() {
                            if !buffer.trim().is_empty() {
                                shape.prims = Some(buffer.clone());
                            }
                        }
                    }
                    b"Notes" => {
                        if notes.len() < 4000 {
                            notes.push_str(buffer.trim());
                            notes.push('\n');
                        }
                    }
                    b"CutSetting" => {
                        if let Some(info) = current_cut.take() {
                            settings.push(info);
                        }
                    }
                    b"Thumbnail" => {
                        if thumbnail.is_none() && !buffer.trim().is_empty() {
                            thumbnail = Some(buffer.trim().to_string());
                        }
                    }
                    b"Shape" => {
                        if let Some(shape) = current.take() {
                            let points = shape_points(&shape);
                            if points.len() >= 2 {
                                shapes.push((shape.cut.max(0) as usize, points));
                            }
                        }
                    }
                    _ => {}
                }
                buffer.clear();
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }

    let mut scene = Scene::new();
    for info in &settings {
        let layer = scene.layer(info.index, &info.name);
        scene.layers[layer].speed = info.speed;
        scene.layers[layer].power = info.power;
        scene.layers[layer].passes = info.passes;
        scene.layers[layer].interval = info.interval;
    }
    for (cut, points) in shapes {
        let index = cut as i32;
        if !scene.layers.iter().any(|l| l.index == index) {
            scene.layer(index, &format!("Lage {index}"));
        }
        let layer = scene.layer(index, &format!("Lage {index}"));
        scene.add(layer, points);
    }

    if scene.paths.is_empty() {
        if let Some(data) = thumbnail {
            let trimmed = data.trim();
            if trimmed.len() > 32 {
                let mime = if trimmed.starts_with("/9j") {
                    "image/jpeg"
                } else if trimmed.starts_with("UklG") {
                    "image/webp"
                } else {
                    "image/png"
                };
                return Ok(Preview {
                    kind: "image".into(),
                    image: Some(format!("data:{mime};base64,{trimmed}")),
                    note: Some("Eingebettete LightBurn-Vorschau".into()),
                    ..Default::default()
                });
            }
        }
        return Err("Keine Zeichenelemente in der LightBurn-Datei gefunden".into());
    }

    let mut preview = scene.into_preview();
    let trimmed = notes.trim();
    if !trimmed.is_empty() {
        preview.note = Some(trimmed.chars().take(600).collect());
    }
    Ok(preview)
}

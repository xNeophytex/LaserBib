use super::{Preview, Scene};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::HashMap;
use std::path::Path;

type Xf = [f64; 6];

#[derive(Debug, Clone, Copy, Default)]
struct Vert {
    p: (f64, f64),
    c0: Option<(f64, f64)>,
    c1: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Copy)]
struct Prim {
    kind: char,
    from: usize,
    to: usize,
}

#[derive(Debug, Default)]
struct Shape {
    cut: i32,
    kind: String,
    base: Xf,
    xform: Xf,
    verts: Vec<Vert>,
    prims: Vec<Prim>,
    closed: Option<bool>,
    width: Option<f64>,
    height: Option<f64>,
    vert_id: Option<i32>,
    prim_id: Option<i32>,
}

fn identity() -> Xf {
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
}

fn attr(event: &BytesStart, name: &str) -> Option<String> {
    event
        .attributes()
        .flatten()
        .find(|a| a.key.as_ref().eq_ignore_ascii_case(name.as_bytes()))
        .and_then(|a| a.unescape_value().ok().map(|v| v.to_string()))
}

fn number(text: &str) -> Option<f64> {
    text.trim().trim_end_matches("mm").trim().parse().ok()
}

fn attr_number(event: &BytesStart, name: &str) -> Option<f64> {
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

fn compose(parent: &Xf, child: &Xf) -> Xf {
    [
        parent[0] * child[0] + parent[2] * child[1],
        parent[1] * child[0] + parent[3] * child[1],
        parent[0] * child[2] + parent[2] * child[3],
        parent[1] * child[2] + parent[3] * child[3],
        parent[0] * child[4] + parent[2] * child[5] + parent[4],
        parent[1] * child[4] + parent[3] * child[5] + parent[5],
    ]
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

fn read_number(text: &str, start: usize) -> Option<(f64, usize)> {
    let bytes = text.as_bytes();
    let mut i = start;
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    let begin = i;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        i += 1;
    }
    let mut seen_digit = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        seen_digit = true;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            seen_digit = true;
        }
    }
    if !seen_digit {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'-' || bytes[j] == b'+') {
            j += 1;
        }
        let digits = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > digits {
            i = j;
        }
    }
    text[begin..i].parse::<f64>().ok().map(|value| (value, i))
}

fn parse_vertlist(text: &str) -> Vec<Vert> {
    let bytes = text.as_bytes();
    let mut verts = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'V' {
            i += 1;
            continue;
        }
        i += 1;
        let Some((x, next)) = read_number(text, i) else {
            break;
        };
        i = next;
        let Some((y, next)) = read_number(text, i) else {
            break;
        };
        i = next;
        let mut vert = Vert {
            p: (x, y),
            ..Default::default()
        };
        let (mut c0x, mut c0y, mut c1x, mut c1y) = (None, None, None, None);
        loop {
            while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let rest = &text[i..];
            let target = if rest.starts_with("c0x") {
                i += 3;
                &mut c0x
            } else if rest.starts_with("c0y") {
                i += 3;
                &mut c0y
            } else if rest.starts_with("c1x") {
                i += 3;
                &mut c1x
            } else if rest.starts_with("c1y") {
                i += 3;
                &mut c1y
            } else {
                break;
            };
            let Some((value, next)) = read_number(text, i) else {
                break;
            };
            i = next;
            *target = Some(value);
        }
        if let (Some(x0), Some(y0)) = (c0x, c0y) {
            vert.c0 = Some((x0, y0));
        }
        if let (Some(x1), Some(y1)) = (c1x, c1y) {
            vert.c1 = Some((x1, y1));
        }
        verts.push(vert);
    }
    verts
}

fn parse_primlist(text: &str, closed: &mut Option<bool>) -> Vec<Prim> {
    let bytes = text.as_bytes();
    let mut prims = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let current = bytes[i];
        if !current.is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let rest = &text[i..];
        if rest.starts_with("LineClosed") {
            *closed = Some(true);
            i += "LineClosed".len();
            continue;
        }
        if rest.starts_with("LineOpen") {
            *closed = Some(false);
            i += "LineOpen".len();
            continue;
        }
        let kind = current.to_ascii_uppercase() as char;
        i += 1;
        if !matches!(kind, 'L' | 'B' | 'Q' | 'A') {
            continue;
        }
        let Some((from, next)) = read_number(text, i) else {
            continue;
        };
        i = next;
        let Some((to, next)) = read_number(text, i) else {
            continue;
        };
        i = next;
        if from < 0.0 || to < 0.0 {
            continue;
        }
        prims.push(Prim {
            kind,
            from: from as usize,
            to: to as usize,
        });
    }
    prims
}

fn vert_from(event: &BytesStart) -> Option<Vert> {
    let x = attr_number(event, "vx").or_else(|| attr_number(event, "x"))?;
    let y = attr_number(event, "vy").or_else(|| attr_number(event, "y"))?;
    let mut vert = Vert {
        p: (x, y),
        ..Default::default()
    };
    if let (Some(x0), Some(y0)) = (attr_number(event, "c0x"), attr_number(event, "c0y")) {
        vert.c0 = Some((x0, y0));
    }
    if let (Some(x1), Some(y1)) = (attr_number(event, "c1x"), attr_number(event, "c1y")) {
        vert.c1 = Some((x1, y1));
    }
    Some(vert)
}

fn prim_from(event: &BytesStart) -> Option<Prim> {
    let kind = attr(event, "T")
        .or_else(|| attr(event, "type"))
        .and_then(|value| value.trim().chars().next())
        .map(|c| c.to_ascii_uppercase())?;
    let from = attr_number(event, "p0").or_else(|| attr_number(event, "v0"))?;
    let to = attr_number(event, "p1").or_else(|| attr_number(event, "v1"))?;
    if from < 0.0 || to < 0.0 {
        return None;
    }
    Some(Prim {
        kind,
        from: from as usize,
        to: to as usize,
    })
}

fn start_shape(event: &BytesStart, parent: Option<&Xf>) -> Shape {
    let own = attr(event, "XForm").and_then(|v| parse_xform(&v));
    let base = parent.copied().unwrap_or_else(identity);
    let xform = own.as_ref().map(|m| compose(&base, m)).unwrap_or(base);
    let width = attr_number(event, "W").or_else(|| {
        attr_number(event, "Rx").map(|rx| rx * 2.0)
    });
    let height = attr_number(event, "H").or_else(|| {
        attr_number(event, "Ry").map(|ry| ry * 2.0)
    });
    Shape {
        cut: attr_number(event, "CutIndex")
            .or_else(|| attr_number(event, "cutIndex"))
            .unwrap_or(0.0) as i32,
        kind: attr(event, "Type").or_else(|| attr(event, "type")).unwrap_or_default(),
        base,
        xform,
        verts: Vec::new(),
        prims: Vec::new(),
        closed: None,
        width,
        height,
        vert_id: attr_number(event, "VertID").map(|v| v as i32),
        prim_id: attr_number(event, "PrimID").map(|v| v as i32),
    }
}

fn shape_segments(shape: &Shape) -> Vec<Vec<(f64, f64)>> {
    let mut segments: Vec<Vec<(f64, f64)>> = Vec::new();

    if !shape.prims.is_empty() {
        let mut current: Vec<(f64, f64)> = Vec::new();
        let mut last: Option<usize> = None;
        for prim in &shape.prims {
            let (Some(a), Some(b)) = (shape.verts.get(prim.from), shape.verts.get(prim.to)) else {
                continue;
            };
            if last != Some(prim.from) {
                if current.len() >= 2 {
                    segments.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                current.push(a.p);
            }
            match prim.kind {
                'B' => {
                    let c0 = a.c0.unwrap_or(a.p);
                    let c1 = b.c1.unwrap_or(b.p);
                    current.extend(cubic(a.p, c0, c1, b.p));
                }
                _ => current.push(b.p),
            }
            last = Some(prim.to);
        }
        if current.len() >= 2 {
            segments.push(current);
        }
    }

    if segments.is_empty() && !shape.verts.is_empty() {
        let mut points: Vec<(f64, f64)> = shape.verts.iter().map(|vert| vert.p).collect();
        if shape.closed == Some(true) && points.len() > 2 {
            points.push(points[0]);
        }
        segments.push(points);
    }

    if segments.is_empty() {
        if let (Some(w), Some(h)) = (shape.width, shape.height) {
            if shape.kind.eq_ignore_ascii_case("ellipse") {
                let steps = 64;
                let points = (0..=steps)
                    .map(|i| {
                        let angle = i as f64 / steps as f64 * std::f64::consts::TAU;
                        (w / 2.0 * angle.cos(), h / 2.0 * angle.sin())
                    })
                    .collect();
                segments.push(points);
            } else if shape.kind.eq_ignore_ascii_case("rect") || shape.kind.is_empty() {
                segments.push(vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h), (0.0, 0.0)]);
            }
        }
    }

    segments
        .into_iter()
        .map(|points| {
            points
                .into_iter()
                .map(|p| transform(&shape.xform, p))
                .collect()
        })
        .filter(|points: &Vec<(f64, f64)>| points.len() >= 2)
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
    let mut stack: Vec<Shape> = Vec::new();
    let mut paths: Vec<(i32, Vec<(f64, f64)>)> = Vec::new();
    let mut vert_library: HashMap<i32, Vec<Vert>> = HashMap::new();
    let mut prim_library: HashMap<i32, Vec<Prim>> = HashMap::new();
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
                    b"Shape" | b"BackupPath" => {
                        let parent = stack.last().map(|shape| shape.xform);
                        stack.push(start_shape(&event, parent.as_ref()));
                    }
                    b"Vert" | b"V" => {
                        if let Some(shape) = stack.last_mut() {
                            if let Some(vert) = vert_from(&event) {
                                shape.verts.push(vert);
                            }
                        }
                    }
                    b"P" => {
                        if let Some(shape) = stack.last_mut() {
                            if let Some(prim) = prim_from(&event) {
                                shape.prims.push(prim);
                            }
                        }
                    }
                    b"XForm" => {
                        if let Some(shape) = stack.last_mut() {
                            let mut matrix = identity();
                            let mut any = false;
                            for (key, index) in
                                [("a", 0), ("b", 1), ("c", 2), ("d", 3), ("e", 4), ("f", 5)]
                            {
                                if let Some(value) = attr_number(&event, key) {
                                    matrix[index] = value;
                                    any = true;
                                }
                            }
                            if any {
                                shape.xform = compose(&shape.base, &matrix);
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
                    b"Vert" | b"V" => {
                        if let Some(shape) = stack.last_mut() {
                            if let Some(vert) = vert_from(&event) {
                                shape.verts.push(vert);
                            }
                        }
                    }
                    b"P" => {
                        if let Some(shape) = stack.last_mut() {
                            if let Some(prim) = prim_from(&event) {
                                shape.prims.push(prim);
                            }
                        }
                    }
                    b"Thumbnail" => {
                        if let Some(data) = attr(&event, "Data") {
                            thumbnail = Some(data);
                        }
                    }
                    b"Notes" => {
                        if let Some(text) = attr(&event, "Value") {
                            if notes.len() < 4000 {
                                notes.push_str(text.trim());
                                notes.push('\n');
                            }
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
                        if let Some(shape) = stack.last_mut() {
                            if let Some(matrix) = parse_xform(&buffer) {
                                shape.xform = compose(&shape.base, &matrix);
                            }
                        }
                    }
                    b"VertList" => {
                        if let Some(shape) = stack.last_mut() {
                            shape.verts.extend(parse_vertlist(&buffer));
                        }
                    }
                    b"PrimList" => {
                        if let Some(shape) = stack.last_mut() {
                            let mut closed = shape.closed;
                            let prims = parse_primlist(&buffer, &mut closed);
                            shape.closed = closed;
                            shape.prims.extend(prims);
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
                    b"Shape" | b"BackupPath" => {
                        if let Some(mut shape) = stack.pop() {
                            if shape.verts.is_empty() {
                                if let Some(id) = shape.vert_id {
                                    if let Some(stored) = vert_library.get(&id) {
                                        shape.verts = stored.clone();
                                    }
                                }
                            }
                            if shape.prims.is_empty() {
                                if let Some(id) = shape.prim_id {
                                    if let Some(stored) = prim_library.get(&id) {
                                        shape.prims = stored.clone();
                                    }
                                }
                            }
                            if let (Some(id), false) = (shape.vert_id, shape.verts.is_empty()) {
                                vert_library.entry(id).or_insert_with(|| shape.verts.clone());
                            }
                            if let (Some(id), false) = (shape.prim_id, shape.prims.is_empty()) {
                                prim_library.entry(id).or_insert_with(|| shape.prims.clone());
                            }
                            for points in shape_segments(&shape) {
                                paths.push((shape.cut.max(0), points));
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
    for (cut, points) in paths {
        if !scene.layers.iter().any(|l| l.index == cut) {
            scene.layer(cut, &format!("Lage {cut}"));
        }
        let layer = scene.layer(cut, &format!("Lage {cut}"));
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

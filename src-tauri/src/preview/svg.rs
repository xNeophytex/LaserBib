use super::Preview;
use quick_xml::events::Event;
use quick_xml::Reader;

fn to_mm(value: &str) -> Option<f64> {
    let text = value.trim();
    let split = text
        .find(|c: char| c.is_alphabetic() || c == '%')
        .unwrap_or(text.len());
    let number: f64 = text[..split].trim().parse().ok()?;
    let unit = text[split..].trim().to_lowercase();
    let factor = match unit.as_str() {
        "" | "px" => 25.4 / 96.0,
        "mm" => 1.0,
        "cm" => 10.0,
        "in" => 25.4,
        "pt" => 25.4 / 72.0,
        "pc" => 25.4 / 6.0,
        _ => return None,
    };
    Some(number * factor)
}

fn attr(attrs: &[(String, String)], name: &str) -> Option<String> {
    attrs
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}

fn read_root(text: &str) -> Option<Vec<(String, String)>> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    loop {
        match reader.read_event() {
            Ok(Event::Start(event)) | Ok(Event::Empty(event)) => {
                if event.local_name().as_ref().eq_ignore_ascii_case(b"svg") {
                    let mut out = Vec::new();
                    for attr in event.attributes().flatten() {
                        let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                        let value = attr
                            .unescape_value()
                            .map(|v| v.to_string())
                            .unwrap_or_default();
                        out.push((key, value));
                    }
                    return Some(out);
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

fn strip_block(text: &str, tag: &str) -> String {
    let lower = text.to_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if lower[i..].starts_with(&open) {
            if let Some(end) = lower[i..].find(&close) {
                i += end + close.len();
                continue;
            }
            return out;
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn strip_handlers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let is_handler = i + 3 < chars.len()
            && chars[i].is_whitespace()
            && (chars[i + 1] == 'o' || chars[i + 1] == 'O')
            && (chars[i + 2] == 'n' || chars[i + 2] == 'N')
            && chars[i + 3].is_alphabetic();
        if is_handler {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_' || chars[j] == '-') {
                j += 1;
            }
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && chars[j] == '=' {
                j += 1;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && (chars[j] == '"' || chars[j] == '\'') {
                    let quote = chars[j];
                    j += 1;
                    while j < chars.len() && chars[j] != quote {
                        j += 1;
                    }
                    j += 1;
                    i = j;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn sanitize(text: &str) -> String {
    let text = strip_block(text, "script");
    let text = strip_block(&text, "foreignobject");
    let text = strip_handlers(&text);
    text.replace("javascript:", "")
}

pub fn render(text: &str) -> Result<Preview, String> {
    if text.trim().is_empty() {
        return Err("Die SVG-Datei ist leer".into());
    }
    let root = read_root(text).ok_or("Kein SVG-Wurzelelement gefunden")?;
    let width_attr = attr(&root, "width");
    let height_attr = attr(&root, "height");
    let view_box = attr(&root, "viewBox");

    let parsed_box = view_box.as_ref().and_then(|vb| {
        let parts: Vec<f64> = vb
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse::<f64>().ok())
            .collect();
        if parts.len() == 4 && parts[2] > 0.0 && parts[3] > 0.0 {
            Some((parts[0], parts[1], parts[2], parts[3]))
        } else {
            None
        }
    });

    let width_mm = width_attr.as_deref().and_then(to_mm);
    let height_mm = height_attr.as_deref().and_then(to_mm);

    let (w, h) = match (parsed_box, width_mm, height_mm) {
        (Some((_, _, vw, vh)), Some(wm), _) => {
            let unit = wm / vw;
            (wm, height_mm.unwrap_or(vh * unit))
        }
        (Some((_, _, vw, vh)), None, Some(hm)) => {
            let unit = hm / vh;
            (vw * unit, hm)
        }
        (Some((_, _, vw, vh)), None, None) => {
            let unit = 25.4 / 96.0;
            (vw * unit, vh * unit)
        }
        (None, Some(wm), Some(hm)) => (wm, hm),
        (None, Some(wm), None) => (wm, wm),
        (None, None, Some(hm)) => (hm, hm),
        (None, None, None) => return Err("Das SVG hat keine Größenangabe".into()),
    };

    let mut cleaned = sanitize(text);
    if parsed_box.is_none() && view_box.is_none() {
        let vb_w = width_attr
            .as_deref()
            .and_then(|v| v.trim().trim_end_matches(|c: char| c.is_alphabetic()).parse::<f64>().ok())
            .unwrap_or(1000.0);
        let vb_h = height_attr
            .as_deref()
            .and_then(|v| v.trim().trim_end_matches(|c: char| c.is_alphabetic()).parse::<f64>().ok())
            .unwrap_or(1000.0);
        if let Some(pos) = cleaned.find('>') {
            cleaned.insert_str(pos, &format!(" viewBox=\"0 0 {vb_w} {vb_h}\""));
        }
    }

    Ok(Preview {
        kind: "svg".into(),
        svg: Some(cleaned),
        width_mm: Some(round(w)),
        height_mm: Some(round(h)),
        ..Default::default()
    })
}

fn round(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

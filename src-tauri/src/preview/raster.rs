use super::Preview;
use base64::Engine;
use std::path::Path;

fn read_dpi(bytes: &[u8]) -> Option<f64> {
    if bytes.len() > 24 && bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        if let Some(pos) = bytes.windows(4).position(|w| w == b"pHYs") {
            if pos + 13 <= bytes.len() {
                let ppu_x = u32::from_be_bytes([
                    bytes[pos + 4],
                    bytes[pos + 5],
                    bytes[pos + 6],
                    bytes[pos + 7],
                ]);
                let unit = bytes[pos + 12];
                if unit == 1 && ppu_x > 0 {
                    return Some(ppu_x as f64 * 0.0254);
                }
            }
        }
        return None;
    }
    if bytes.len() > 20 && bytes.starts_with(&[0xFF, 0xD8]) {
        if let Some(pos) = bytes.windows(5).position(|w| w == b"JFIF\0") {
            let offset = pos + 7;
            if offset + 5 <= bytes.len() {
                let units = bytes[offset];
                let density = u16::from_be_bytes([bytes[offset + 1], bytes[offset + 2]]);
                if density > 0 {
                    return match units {
                        1 => Some(density as f64),
                        2 => Some(density as f64 * 2.54),
                        _ => None,
                    };
                }
            }
        }
    }
    None
}

pub fn render(path: &Path) -> Result<Preview, String> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| format!("Bild nicht lesbar: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Bildformat nicht erkannt: {e}"))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|e| format!("Bildgröße nicht lesbar: {e}"))?;

    let header = std::fs::read(path)
        .map(|bytes| bytes[..bytes.len().min(4096)].to_vec())
        .unwrap_or_default();
    let dpi = read_dpi(&header);
    let width_mm = dpi.map(|dpi| width as f64 / dpi * 25.4);
    let height_mm = dpi.map(|dpi| height as f64 / dpi * 25.4);

    let mut image_data = None;
    if (width as u64) * (height as u64) <= 80_000_000 {
        if let Ok(reader) = image::ImageReader::open(path).and_then(|r| r.with_guessed_format()) {
            if let Ok(img) = reader.decode() {
                let thumb = img.thumbnail(1100, 1100);
                let mut buffer = std::io::Cursor::new(Vec::new());
                if thumb.write_to(&mut buffer, image::ImageFormat::Png).is_ok() {
                    let encoded =
                        base64::engine::general_purpose::STANDARD.encode(buffer.into_inner());
                    image_data = Some(format!("data:image/png;base64,{encoded}"));
                }
            }
        }
    }

    Ok(Preview {
        kind: "image".into(),
        image: image_data,
        width_mm,
        height_mm,
        note: match dpi {
            Some(dpi) => Some(format!("{width} × {height} px · {dpi:.0} dpi")),
            None => Some(format!("{width} × {height} px · keine DPI-Angabe")),
        },
        ..Default::default()
    })
}

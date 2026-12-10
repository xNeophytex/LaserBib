use super::{Preview, Scene};
use dxf::entities::{Entity, EntityType};
use std::path::Path;

type Xf = [f64; 6];

const IDENTITY: Xf = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mul(a: &Xf, b: &Xf) -> Xf {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn translate(x: f64, y: f64) -> Xf {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

fn rotate(degrees: f64) -> Xf {
    let r = degrees.to_radians();
    [r.cos(), r.sin(), -r.sin(), r.cos(), 0.0, 0.0]
}

fn scale(x: f64, y: f64) -> Xf {
    [x, 0.0, 0.0, y, 0.0, 0.0]
}

fn apply(m: &Xf, p: (f64, f64)) -> (f64, f64) {
    (
        m[0] * p.0 + m[2] * p.1 + m[4],
        m[1] * p.0 + m[3] * p.1 + m[5],
    )
}

fn unit_from_file(path: &Path) -> f64 {
    let text = match std::fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes[..bytes.len().min(8192)]).to_string(),
        Err(_) => return 1.0,
    };
    let lines: Vec<&str> = text.lines().map(|l| l.trim()).collect();
    if let Some(pos) = lines.iter().position(|l| *l == "$INSUNITS") {
        if let Some(value) = lines.get(pos + 2).and_then(|v| v.parse::<i32>().ok()) {
            return match value {
                1 => 25.4,
                2 => 304.8,
                5 => 10.0,
                6 => 1000.0,
                _ => 1.0,
            };
        }
    }
    1.0
}

fn arc_points(cx: f64, cy: f64, r: f64, start_deg: f64, end_deg: f64) -> Vec<(f64, f64)> {
    let start = start_deg;
    let mut end = end_deg;
    if end <= start {
        end += 360.0;
    }
    let steps = (((end - start) / 6.0).ceil() as usize).clamp(6, 200);
    (0..=steps)
        .map(|i| {
            let a = (start + (end - start) * i as f64 / steps as f64).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

fn bulge_points(p1: (f64, f64), p2: (f64, f64), bulge: f64) -> Vec<(f64, f64)> {
    let dx = p2.0 - p1.0;
    let dy = p2.1 - p1.1;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 1e-9 || bulge.abs() < 1e-9 {
        return vec![p2];
    }
    let theta = 4.0 * bulge.atan();
    let radius = dist / (2.0 * (theta / 2.0).sin().abs());
    let mid = ((p1.0 + p2.0) / 2.0, (p1.1 + p2.1) / 2.0);
    let h = (radius * radius - (dist / 2.0).powi(2)).max(0.0).sqrt();
    let sign = if bulge > 0.0 { 1.0 } else { -1.0 };
    let nx = -dy / dist;
    let ny = dx / dist;
    let center = (mid.0 + nx * h * sign, mid.1 + ny * h * sign);
    let start = (p1.1 - center.1).atan2(p1.0 - center.0);
    let steps = ((theta.abs().to_degrees() / 6.0).ceil() as usize).clamp(4, 160);
    (1..=steps)
        .map(|i| {
            let a = start + theta * i as f64 / steps as f64;
            (center.0 + radius * a.cos(), center.1 + radius * a.sin())
        })
        .collect()
}

fn polyline_from_vertices(vertices: &[(f64, f64, f64)], closed: bool) -> Vec<(f64, f64)> {
    let mut points: Vec<(f64, f64)> = Vec::new();
    if vertices.is_empty() {
        return points;
    }
    points.push((vertices[0].0, vertices[0].1));
    for i in 0..vertices.len().saturating_sub(1) {
        let a = (vertices[i].0, vertices[i].1);
        let b = (vertices[i + 1].0, vertices[i + 1].1);
        points.extend(bulge_points(a, b, vertices[i].2));
    }
    if closed && vertices.len() > 2 {
        let a = (vertices[vertices.len() - 1].0, vertices[vertices.len() - 1].1);
        let b = (vertices[0].0, vertices[0].1);
        points.extend(bulge_points(a, b, vertices[vertices.len() - 1].2));
    }
    points
}

fn catmull(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = Vec::new();
    for i in 0..points.len() - 1 {
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < points.len() { points[i + 2] } else { p2 };
        for step in 0..10 {
            let t = step as f64 / 10.0;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1.0)
                    + (-p0.0 + p2.0) * t
                    + (2.0 * p0.0 - 5.0 * p1.0 + 4.0 * p2.0 - p3.0) * t2
                    + (-p0.0 + 3.0 * p1.0 - 3.0 * p2.0 + p3.0) * t3);
            let y = 0.5
                * ((2.0 * p1.1)
                    + (-p0.1 + p2.1) * t
                    + (2.0 * p0.1 - 5.0 * p1.1 + 4.0 * p2.1 - p3.1) * t2
                    + (-p0.1 + 3.0 * p1.1 - 3.0 * p2.1 + p3.1) * t3);
            out.push((x, y));
        }
    }
    if let Some(last) = points.last() {
        out.push(*last);
    }
    out
}

fn de_boor(knots: &[f64], controls: &[(f64, f64)], degree: usize, t: f64) -> (f64, f64) {
    let count = controls.len();
    let mut k = degree;
    while k + 1 < count && k + 1 < knots.len() && t >= knots[k + 1] {
        k += 1;
    }
    let mut points: Vec<(f64, f64)> = (0..=degree)
        .map(|j| controls[(k - degree + j).min(count - 1)])
        .collect();
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let i = k - degree + j;
            let denom = knots.get(i + degree + 1 - r).copied().unwrap_or(0.0)
                - knots.get(i).copied().unwrap_or(0.0);
            let alpha = if denom.abs() < 1e-12 {
                0.0
            } else {
                (t - knots[i]) / denom
            };
            points[j] = (
                points[j - 1].0 + alpha * (points[j].0 - points[j - 1].0),
                points[j - 1].1 + alpha * (points[j].1 - points[j - 1].1),
            );
        }
    }
    points[degree]
}

fn spline_points(spline: &dxf::entities::Spline) -> Vec<(f64, f64)> {
    let controls: Vec<(f64, f64)> = spline
        .control_points
        .iter()
        .map(|p| (p.x, p.y))
        .collect();
    let fits: Vec<(f64, f64)> = spline.fit_points.iter().map(|p| (p.x, p.y)).collect();
    if controls.len() < 2 {
        return catmull(&fits);
    }
    let degree = spline.degree_of_curve.max(1) as usize;
    let knots = &spline.knot_values;
    if knots.len() < controls.len() + degree + 1 {
        if fits.len() > 1 {
            return catmull(&fits);
        }
        return catmull(&controls);
    }
    let first = knots[degree];
    let last = knots[controls.len()];
    if last <= first {
        return catmull(&controls);
    }
    let steps = (controls.len() * 16).clamp(32, 4000);
    (0..=steps)
        .map(|i| {
            let t = first + (last - first) * i as f64 / steps as f64;
            de_boor(knots, &controls, degree, t)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn add_entity(
    entity: &Entity,
    drawing: &dxf::Drawing,
    layer: usize,
    scene: &mut Scene,
    xf: Xf,
    unit: f64,
    depth: u8,
) {
    if depth > 4 || scene.paths.len() > 400_000 {
        return;
    }
    let add = |mut points: Vec<(f64, f64)>, scene: &mut Scene| {
        if points.len() < 2 {
            return;
        }
        for p in points.iter_mut() {
            let t = apply(&xf, *p);
            *p = (t.0 * unit, t.1 * unit);
        }
        scene.add(layer, points);
    };
    match &entity.specific {
        EntityType::Line(line) => {
            add(vec![(line.p1.x, line.p1.y), (line.p2.x, line.p2.y)], scene);
        }
        EntityType::Circle(circle) => {
            let steps = 72;
            let points = (0..=steps)
                .map(|i| {
                    let a = i as f64 / steps as f64 * std::f64::consts::TAU;
                    (
                        circle.center.x + circle.radius * a.cos(),
                        circle.center.y + circle.radius * a.sin(),
                    )
                })
                .collect();
            add(points, scene);
        }
        EntityType::Arc(arc) => {
            let points = arc_points(
                arc.center.x,
                arc.center.y,
                arc.radius,
                arc.start_angle,
                arc.end_angle,
            );
            add(points, scene);
        }
        EntityType::Ellipse(ellipse) => {
            let steps = 96;
            let major = (ellipse.major_axis.x, ellipse.major_axis.y);
            let minor = (
                -ellipse.major_axis.y * ellipse.minor_axis_ratio,
                ellipse.major_axis.x * ellipse.minor_axis_ratio,
            );
            let start = ellipse.start_parameter;
            let mut end = ellipse.end_parameter;
            if (end - start).abs() < 1e-9 {
                end = start + std::f64::consts::TAU;
            }
            while end < start {
                end += std::f64::consts::TAU;
            }
            let points = (0..=steps)
                .map(|i| {
                    let a = start + (end - start) * i as f64 / steps as f64;
                    (
                        ellipse.center.x + major.0 * a.cos() + minor.0 * a.sin(),
                        ellipse.center.y + major.1 * a.cos() + minor.1 * a.sin(),
                    )
                })
                .collect();
            add(points, scene);
        }
        EntityType::LwPolyline(poly) => {
            let vertices: Vec<(f64, f64, f64)> = poly
                .vertices
                .iter()
                .map(|v| (v.x, v.y, v.bulge))
                .collect();
            add(
                polyline_from_vertices(&vertices, poly.flags & 1 != 0),
                scene,
            );
        }
        EntityType::Polyline(poly) => {
            let vertices: Vec<(f64, f64, f64)> = poly
                .vertices()
                .map(|v| (v.location.x, v.location.y, v.bulge))
                .collect();
            add(
                polyline_from_vertices(&vertices, poly.flags & 1 != 0),
                scene,
            );
        }
        EntityType::Spline(spline) => {
            add(spline_points(spline), scene);
        }
        EntityType::Insert(insert) => {
            if let Some(block) = drawing.blocks().find(|b| b.name == insert.name) {
                let base = (block.base_point.x, block.base_point.y);
                let columns = insert.column_count.max(1);
                let rows = insert.row_count.max(1);
                for column in 0..columns {
                    for row in 0..rows {
                        let offset = translate(
                            column as f64 * insert.column_spacing,
                            row as f64 * insert.row_spacing,
                        );
                        let local = mul(
                            &translate(insert.location.x, insert.location.y),
                            &mul(
                                &rotate(insert.rotation),
                                &mul(
                                    &offset,
                                    &mul(
                                        &scale(insert.x_scale_factor, insert.y_scale_factor),
                                        &translate(-base.0, -base.1),
                                    ),
                                ),
                            ),
                        );
                        let combined = mul(&xf, &local);
                        for child in &block.entities {
                            add_entity(child, drawing, layer, scene, combined, unit, depth + 1);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

pub fn render(path: &Path) -> Result<Preview, String> {
    let drawing = dxf::Drawing::load_file(path).map_err(|e| format!("DXF nicht lesbar: {e}"))?;
    let unit = unit_from_file(path);
    let layer_names: Vec<String> = drawing.layers().map(|l| l.name.clone()).collect();
    let mut scene = Scene::new();
    let mut layer_index: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
    for (index, name) in layer_names.iter().enumerate() {
        layer_index.insert(name.clone(), index as i32);
    }
    for entity in drawing.entities() {
        let name = if entity.common.layer.is_empty() {
            "0".to_string()
        } else {
            entity.common.layer.clone()
        };
        let index = match layer_index.get(&name) {
            Some(index) => *index,
            None => {
                let next = layer_index.len() as i32;
                layer_index.insert(name.clone(), next);
                next
            }
        };
        let layer = scene.layer(index, &name);
        add_entity(entity, &drawing, layer, &mut scene, IDENTITY, unit, 0);
    }
    if scene.paths.is_empty() {
        return Err("Im DXF wurden keine Zeichenelemente gefunden".into());
    }
    Ok(scene.into_preview())
}

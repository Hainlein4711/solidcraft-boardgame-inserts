use serde_json::Value;

pub const PANEL: &str = "box-layout";

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Number(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub data: Vec<(String, Cell)>,
    pub parts: usize,
}

fn vec3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    let x = a.first()?.as_f64()?;
    let y = a.get(1)?.as_f64()?;
    let z = a.get(2)?.as_f64()?;
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some([x, y, z])
}

fn classify(name: &str) -> &'static str {
    let low = name.to_lowercase();
    if low.contains("lid") {
        "Lid"
    } else if low.contains("card") {
        "Card Tray"
    } else if low.contains("token") {
        "Token Tray"
    } else if low.contains("tray") {
        "Box Tray"
    } else {
        "Insert"
    }
}

fn fits_box(w: f64, d: f64, bw: f64, bd: f64) -> bool {
    (w <= bw + 0.05 && d <= bd + 0.05) || (d <= bw + 0.05 && w <= bd + 0.05)
}

fn box_fit_label(w: f64, d: f64) -> String {
    if w <= 0.0 || d <= 0.0 {
        return "Add a tray to check box fit".into();
    }
    let mut fits = Vec::new();
    if fits_box(w, d, 190.0, 130.0) {
        fits.push("Small (190x130)");
    }
    if fits_box(w, d, 285.0, 225.0) {
        fits.push("Catan (285x225)");
    }
    if fits_box(w, d, 285.0, 285.0) {
        fits.push("Kallax (285x285)");
    }
    if fits.is_empty() {
        format!("Exceeds 285x285 mm ({w:.0}x{d:.0})")
    } else {
        format!("Fits {}", fits.join(", "))
    }
}

pub fn build_data(measure: &Value) -> Summary {
    let mut data = Vec::new();
    let mut count = 0usize;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut max_h = 0.0_f64;
    let mut total_g = 0.0_f64;

    if let Some(bodies) = measure.get("bodies").and_then(Value::as_array) {
        for b in bodies {
            let Some(name) = b.get("name").and_then(Value::as_str) else {
                continue;
            };
            let Some(bb) = b.get("bbox") else {
                continue;
            };
            let (Some(min), Some(max)) = (vec3(bb.get("min")), vec3(bb.get("max"))) else {
                continue;
            };
            let w = (max[0] - min[0]).max(0.0);
            let d = (max[1] - min[1]).max(0.0);
            let h = (max[2] - min[2]).max(0.0);
            let vol_cm3 = b.get("volume_mm3").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) / 1000.0;
            let weight_g = vol_cm3 * 1.24 * 0.35;

            min_x = min_x.min(min[0]);
            min_y = min_y.min(min[1]);
            max_x = max_x.max(max[0]);
            max_y = max_y.max(max[1]);
            max_h = max_h.max(h);
            total_g += weight_g;

            let prefix = format!("/parts/{count}");
            data.push((format!("{prefix}/id"), Cell::Text(format!("b:{count}:{name}"))));
            data.push((format!("{prefix}/part"), Cell::Text(name.to_string())));
            data.push((format!("{prefix}/kind"), Cell::Text(classify(name).into())));
            data.push((format!("{prefix}/w"), Cell::Number(w)));
            data.push((format!("{prefix}/d"), Cell::Number(d)));
            data.push((format!("{prefix}/h"), Cell::Number(h)));
            data.push((
                format!("{prefix}/pla"),
                Cell::Text(format!("{weight_g:.1} g")),
            ));
            count += 1;
        }
    }

    let (total_w, total_d) = if count > 0 {
        ((max_x - min_x).max(0.0), (max_y - min_y).max(0.0))
    } else {
        (0.0, 0.0)
    };

    data.push((
        "/summary/state".into(),
        Cell::Text(if count == 0 {
            "No trays in design yet".into()
        } else {
            "Up to date".into()
        }),
    ));
    data.push((
        "/summary/box_fit".into(),
        Cell::Text(box_fit_label(total_w, total_d)),
    ));
    data.push((
        "/summary/totals".into(),
        Cell::Text(if count == 0 {
            "0 trays".into()
        } else {
            format!(
                "{count} part(s) | {total_w:.0}x{total_d:.0}x{max_h:.0} mm | ~{total_g:.0} g PLA"
            )
        }),
    ));
    Summary { data, parts: count }
}

pub fn stale_data() -> Vec<(String, Cell)> {
    vec![(
        "/summary/state".into(),
        Cell::Text("Design changed - click Refresh".into()),
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_box_layout_panel_data() {
        let measure = json!({
            "bodies": [
                {
                    "name": "Card Tray",
                    "bbox": {"min": [0.0, 0.0, 0.0], "max": [70.0, 95.0, 42.0]},
                    "volume_mm3": 32000.0
                },
                {
                    "name": "Token Tray Lid",
                    "bbox": {"min": [80.0, 0.0, 0.0], "max": [180.0, 90.0, 3.0]},
                    "volume_mm3": 12000.0
                }
            ]
        });
        let s = build_data(&measure);
        assert_eq!(s.parts, 2);
        assert!(s.data.contains(&("/parts/0/kind".into(), Cell::Text("Card Tray".into()))));
        assert!(s.data.contains(&("/parts/1/kind".into(), Cell::Text("Lid".into()))));
        assert!(s.data.contains(&(
            "/summary/box_fit".into(),
            Cell::Text("Fits Small (190x130), Catan (285x225), Kallax (285x285)".into())
        )));
        assert_eq!(stale_data().len(), 1);
    }

    #[test]
    fn empty_design_reports_zero_trays() {
        let s = build_data(&json!({"bodies": []}));
        assert_eq!(s.parts, 0);
        assert!(s.data.contains(&("/summary/state".into(), Cell::Text("No trays in design yet".into()))));
    }
}

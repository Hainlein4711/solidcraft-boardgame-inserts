//! Box planner: splits the inside of a game box into open trays that fill it, with a clearance
//! between neighbours and to the box walls, and room left under the lid.

use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, field, integer, number, number_list, round,
};
use crate::tray::{SCOOP_RANGE, Scoop, cove_steps, scoop_radius};

const BOX_RANGE: (f64, f64) = (30.0, 600.0);
const BOX_HEIGHT_RANGE: (f64, f64) = (10.0, 300.0);
const COUNT_RANGE: (u32, u32) = (1, 6);
/// At most this many trays along one side: 6 × 6 trays × 4 host calls stay inside the budget.
const MAX_SPLITS: usize = 6;
const FRACTION_RANGE: (f64, f64) = (0.1, 100.0);
const WALL_RANGE: (f64, f64) = (1.2, 6.0);
const FLOOR_RANGE: (f64, f64) = (0.8, 6.0);
const CLEARANCE_RANGE: (f64, f64) = (0.0, 10.0);
const LID_GAP_RANGE: (f64, f64) = (0.0, 100.0);
/// The smallest inside of a tray along each side (mm).
const MIN_INSIDE: f64 = 10.0;
/// The smallest inside depth of a tray (mm).
const MIN_DEPTH: f64 = 5.0;
const OVERRUN: f64 = 1.0;
const ROW_LETTERS: &[char] = &['A', 'B', 'C', 'D', 'E', 'F'];

#[derive(Debug, Clone, PartialEq)]
pub struct Tray {
    pub name: String,
    /// Front-left corner inside the box (x, y).
    pub position: [f64; 2],
    pub outer: [f64; 3],
    pub scoop_radius: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub inner: [f64; 3],
    pub widths: Vec<f64>,
    pub depths: Vec<f64>,
    pub wall: f64,
    pub floor: f64,
    pub clearance: f64,
    pub lid_gap: f64,
    pub scoop: bool,
    pub trays: Vec<Tray>,
}

/// Splits `length` into parts in proportion to `fractions`, leaving `gap` before, between and
/// after them. Returns each part's start and size.
pub fn split(length: f64, fractions: &[f64], gap: f64) -> Vec<(f64, f64)> {
    let n = fractions.len() as f64;
    let total: f64 = fractions.iter().sum();
    let room = length - (n + 1.0) * gap;
    let mut start = gap;
    let mut out = Vec::new();
    for f in fractions {
        let size = if total > 0.0 { room * f / total } else { 0.0 };
        out.push((round(start), round(size)));
        start += size + gap;
    }
    out
}

/// How many equal trays at least `min` wide fit along `length` with `gap` around each.
pub fn max_trays(length: f64, min: f64, gap: f64) -> u32 {
    let n = ((length - gap) / (min + gap) + 1e-9).floor();
    if n <= 0.0 {
        0
    } else {
        n.min(f64::from(u32::MAX)) as u32
    }
}

/// Reads one side's split: a fraction list, or else a count of equal trays.
fn fractions(
    params: &Value,
    list_key: &'static str,
    count_key: &'static str,
) -> Result<(Vec<f64>, &'static str), PlanError> {
    match number_list(params, list_key, FRACTION_RANGE, MAX_SPLITS)? {
        Some(list) => Ok((list, list_key)),
        None => {
            let n = integer(params, count_key, 2, COUNT_RANGE)?;
            Ok((vec![1.0; n as usize], count_key))
        }
    }
}

/// Checks that every part of a split is wide enough, with an error that says what fits.
fn check_split(
    parts: &[(f64, f64)],
    fractions: &[f64],
    key: &'static str,
    side: &str,
    length: f64,
    wall: f64,
    gap: f64,
) -> Result<(), PlanError> {
    let min = 2.0 * wall + MIN_INSIDE;
    let narrowest = parts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    if narrowest >= min - 1e-9 {
        return Ok(());
    }
    let n = parts.len();
    let equal = fractions.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-12);
    let reason = if equal {
        format!(
            "{n} trays {side} would each be {} mm; a tray needs at least {min} mm (two walls and {MIN_INSIDE} mm inside), so at most {} fit in the {length} mm box",
            round(narrowest.max(0.0)),
            max_trays(length, min, gap)
        )
    } else {
        format!(
            "the narrowest tray {side} would be {} mm; a tray needs at least {min} mm (two walls and {MIN_INSIDE} mm inside)",
            round(narrowest.max(0.0))
        )
    };
    Err(field(key, reason))
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let bw = number(params, "box_width", 290.0, BOX_RANGE)?;
    let bd = number(params, "box_depth", 290.0, BOX_RANGE)?;
    let bh = number(params, "box_height", 70.0, BOX_HEIGHT_RANGE)?;
    let (widths, w_key) = fractions(params, "widths", "across")?;
    let (depths, d_key) = fractions(params, "depths", "along")?;
    let wall = number(params, "wall", 1.6, WALL_RANGE)?;
    let floor = number(params, "floor", 1.2, FLOOR_RANGE)?;
    let clearance = number(params, "clearance", 1.0, CLEARANCE_RANGE)?;
    let lid_gap = number(params, "lid_gap", 3.0, LID_GAP_RANGE)?;
    let scoop = boolean(params, "scoop", false)?;
    let asked_r = number(params, "scoop_radius", 0.0, SCOOP_RANGE)?;

    let xs = split(bw, &widths, clearance);
    let ys = split(bd, &depths, clearance);
    check_split(&xs, &widths, w_key, "across", bw, wall, clearance)?;
    check_split(&ys, &depths, d_key, "along", bd, wall, clearance)?;

    let height = round(bh - lid_gap);
    let depth_in = round(height - floor);
    if depth_in < MIN_DEPTH - 1e-9 {
        return Err(field(
            "lid_gap",
            format!(
                "leaves {height} mm of the {bh} mm box for the trays; they need at least {} mm",
                round(floor + MIN_DEPTH)
            ),
        ));
    }

    let mut trays = Vec::new();
    for (row, (y, d)) in ys.iter().enumerate() {
        let letter = ROW_LETTERS.get(row).copied().unwrap_or('Z');
        for (col, (x, w)) in xs.iter().enumerate() {
            let r = if scoop {
                scoop_radius("scoop_radius", asked_r, depth_in, round(d - 2.0 * wall))?
            } else {
                0.0
            };
            trays.push(Tray {
                name: format!("Tray {letter}{}", col + 1),
                position: [*x, *y],
                outer: [*w, *d, height],
                scoop_radius: r,
            });
        }
    }

    Ok(Request {
        inner: [bw, bd, bh],
        widths,
        depths,
        wall,
        floor,
        clearance,
        lid_gap,
        scoop,
        trays,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let mut out = Vec::new();
    let wall = r.wall;
    for (i, t) in r.trays.iter().enumerate() {
        let [w, d, h] = t.outer;
        let x = round(origin_x + t.position[0]);
        let y = t.position[1];
        out.push(box_step(
            i,
            true,
            Some(&t.name),
            [x, y, 0.0],
            [w, d, h],
            None,
        ));
        let x_in = (round(x + wall), round(x + w - wall));
        let y_in = (round(y + wall), round(y + d - wall));
        out.push(box_step(
            i,
            false,
            None,
            [x_in.0, y_in.0, r.floor],
            [
                round(w - 2.0 * wall),
                round(d - 2.0 * wall),
                round(h - r.floor + OVERRUN),
            ],
            Some("cut"),
        ));
        if r.scoop {
            out.extend(cove_steps(
                i,
                x_in,
                y_in,
                r.floor,
                t.scoop_radius,
                Scoop::Front,
            ));
        }
    }
    out
}

pub fn reply(r: &Request, names: &[String]) -> Value {
    let trays: Vec<Value> = r
        .trays
        .iter()
        .enumerate()
        .map(|(i, t)| {
            json!({
                "name": t.name,
                "body": names.get(i).cloned().unwrap_or_else(|| t.name.clone()),
                "position": t.position,
                "outer": t.outer,
                "inner": [
                    round(t.outer[0] - 2.0 * r.wall),
                    round(t.outer[1] - 2.0 * r.wall),
                    round(t.outer[2] - r.floor),
                ],
                "scoop_radius": t.scoop_radius,
            })
        })
        .collect();
    json!({
        "box": r.inner,
        "count": r.trays.len(),
        "across": r.widths.len(),
        "along": r.depths.len(),
        "tray_height": r.trays.first().map(|t| t.outer[2]),
        "trays": trays,
        "notes": [
            "The trays are placed as they sit in the box; print each open side up on Z = 0.",
            "Measure the box inside at the bottom: many boxes are a little narrower there than at the rim.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(p: Value) -> Request {
        request(&p).unwrap()
    }

    fn err(p: Value) -> (&'static str, String) {
        match request(&p).unwrap_err() {
            PlanError::Field { field, reason } => (field, reason),
        }
    }

    #[test]
    fn split_shares_the_room_by_fraction() {
        assert_eq!(
            split(290.0, &[1.0, 1.0], 1.0),
            vec![(1.0, 143.5), (145.5, 143.5)]
        );
        assert_eq!(
            split(204.0, &[1.0, 1.0, 2.0], 1.0),
            vec![(1.0, 50.0), (52.0, 50.0), (103.0, 100.0)]
        );
        assert_eq!(split(100.0, &[1.0], 0.0), vec![(0.0, 100.0)]);
    }

    #[test]
    fn max_trays_counts_what_fits() {
        assert_eq!(max_trays(100.0, 13.2, 1.0), 6);
        assert_eq!(max_trays(14.0, 13.2, 1.0), 0);
        assert_eq!(max_trays(15.2, 13.2, 1.0), 1);
    }

    #[test]
    fn defaults_fill_the_box_with_four_trays() {
        let r = req(json!({}));
        assert_eq!(r.trays.len(), 4);
        let names: Vec<&str> = r.trays.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Tray A1", "Tray A2", "Tray B1", "Tray B2"]);
        assert_eq!(r.trays[0].outer, [143.5, 143.5, 67.0]);
        assert_eq!(r.trays[3].position, [145.5, 145.5]);
        // Trays and gaps add up to the box.
        let t = &r.trays[3];
        assert_eq!(round(t.position[0] + t.outer[0] + r.clearance), 290.0);
        assert_eq!(steps(&r, 0.0).len(), 8);
    }

    #[test]
    fn fraction_lists_override_counts() {
        let r = req(
            json!({"box_width": 204, "box_depth": 100, "widths": "1,1,2", "across": 5, "along": 1}),
        );
        assert_eq!(r.trays.len(), 3);
        let w: Vec<f64> = r.trays.iter().map(|t| t.outer[0]).collect();
        assert_eq!(w, [50.0, 50.0, 100.0]);
        assert_eq!(r.trays[0].outer[1], 98.0);
    }

    #[test]
    fn scoop_is_sized_per_tray() {
        let r = req(
            json!({"scoop": true, "depths": "1,3", "across": 1, "box_depth": 120, "box_height": 40}),
        );
        assert_eq!(r.trays.len(), 2);
        // First tray: 29.25 deep outside, 26.05 inside, so half of that.
        assert_eq!(r.trays[0].scoop_radius, 13.025);
        // Second tray is long: the radius is the cap.
        assert_eq!(r.trays[1].scoop_radius, 25.0);
        assert_eq!(steps(&r, 0.0).len(), 2 * 4);
    }

    #[test]
    fn explicit_scoop_must_fit_every_tray() {
        assert_eq!(
            err(json!({"scoop": true, "box_height": 40, "scoop_radius": 50})).0,
            "scoop_radius"
        );
        assert!(request(&json!({"scoop": false, "scoop_radius": 50})).is_ok());
    }

    #[test]
    fn steps_place_trays_in_the_box() {
        let r = req(json!({}));
        let s = steps(&r, 10.0);
        assert!(s[0].creates);
        assert_eq!(s[0].params["corner"], json!([11.0, 1.0, 0.0]));
        assert_eq!(s[0].params["body_name"], json!("Tray A1"));
        assert_eq!(s[1].params["corner"], json!([12.6, 2.6, 1.2]));
        assert_eq!(s[1].params["length"], json!(140.3));
        assert_eq!(s[6].part, 3);
    }

    #[test]
    fn too_many_trays_are_refused() {
        let (f, why) = err(json!({"box_width": 60, "across": 6}));
        assert_eq!(f, "across");
        assert!(why.contains("at most 4 fit"), "{why}");
        let (f, why) = err(json!({"box_depth": 40, "depths": "1,8"}));
        assert_eq!(f, "depths");
        assert!(why.contains("narrowest"), "{why}");
    }

    #[test]
    fn a_box_too_low_is_refused() {
        let (f, why) = err(json!({"box_height": 10, "lid_gap": 5}));
        assert_eq!(f, "lid_gap");
        assert!(why.contains("at least 6.2"), "{why}");
    }

    #[test]
    fn hostile_values_are_field_errors() {
        for (p, f) in [
            (json!({"box_width": 10}), "box_width"),
            (json!({"box_depth": "a"}), "box_depth"),
            (json!({"box_height": 400}), "box_height"),
            (json!({"across": 7}), "across"),
            (json!({"along": 0}), "along"),
            (json!({"widths": "1,x"}), "widths"),
            (json!({"widths": "1,1,1,1,1,1,1"}), "widths"),
            (json!({"depths": 3}), "depths"),
            (json!({"wall": 0.5}), "wall"),
            (json!({"floor": 9}), "floor"),
            (json!({"clearance": -1}), "clearance"),
            (json!({"lid_gap": 101}), "lid_gap"),
            (json!({"scoop": "no"}), "scoop"),
            (json!({"scoop_radius": 61}), "scoop_radius"),
            (json!("box"), "params"),
        ] {
            assert_eq!(err(p).0, f);
        }
    }

    #[test]
    fn reply_lists_every_tray() {
        let r = req(json!({}));
        let names: Vec<String> = r.trays.iter().map(|t| t.name.clone()).collect();
        let v = reply(&r, &names);
        assert_eq!(v["count"], json!(4));
        assert_eq!(v["tray_height"], json!(67.0));
        assert_eq!(v["trays"][1]["outer"], json!([143.5, 143.5, 67.0]));
        assert_eq!(v["trays"][1]["inner"], json!([140.3, 140.3, 65.8]));
        assert_eq!(v["trays"][2]["name"], json!("Tray B1"));
    }
}

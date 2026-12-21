//! Pieces shared by the trays: the scooped floor (a concave quarter-round cove made from a box and
//! a cylinder, so it stays exact geometry) and the scoop radius rules.

use crate::common::{PlanError, Step, box_step, cylinder_axis_step, field, round};

/// The largest scoop the automatic choice makes (mm). A larger one eats most of a big tray.
pub const AUTO_SCOOP_CAP: f64 = 25.0;
/// The smallest scoop worth building (mm).
pub const MIN_SCOOP: f64 = 2.0;
/// Range of an explicit scoop radius; 0 means automatic.
pub const SCOOP_RANGE: (f64, f64) = (0.0, 60.0);

/// Which floor edges of a compartment are scooped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scoop {
    None,
    Front,
    Both,
}

impl Scoop {
    pub fn parse(s: &str) -> Scoop {
        match s {
            "front" => Scoop::Front,
            "both" => Scoop::Both,
            _ => Scoop::None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Scoop::None => "none",
            Scoop::Front => "front",
            Scoop::Both => "both",
        }
    }
}

pub const SCOOP_CHOICES: &[&str] = &["front", "both", "none"];

/// The largest scoop a compartment `depth` deep and `length` long (along the scoop) can take:
/// the cove may reach the rim, and its cylinder (twice the radius) must stay inside the
/// compartment so it never cuts the opposite wall.
pub fn max_scoop(depth: f64, length: f64) -> f64 {
    round(depth.min(length / 2.0))
}

/// The scoop radius to build: `asked` (0 = automatic) checked against what fits.
pub fn scoop_radius(
    key: &'static str,
    asked: f64,
    depth: f64,
    length: f64,
) -> Result<f64, PlanError> {
    let max = max_scoop(depth, length);
    if asked == 0.0 {
        let auto = round(max.min(AUTO_SCOOP_CAP));
        if auto < MIN_SCOOP {
            return Err(field(
                key,
                format!(
                    "the compartments are too small for a scoop (at most {auto} mm); turn the scoop off"
                ),
            ));
        }
        return Ok(auto);
    }
    if asked < MIN_SCOOP {
        return Err(field(
            key,
            format!("must be 0 (automatic) or at least {MIN_SCOOP} mm"),
        ));
    }
    if asked > max + 1e-9 {
        return Err(field(
            key,
            format!(
                "{asked} mm does not fit: at most {max} mm (the compartment depth, and half its length)"
            ),
        ));
    }
    Ok(asked)
}

/// Steps that scoop the floor of an open compartment spanning `x` (x0..x1) and `y` (y0..y1)
/// whose floor is at `z`. A front scoop rounds the edge at y0, a back scoop the edge at y1.
/// Each scoop adds an `r` × `r` filler along the edge and cuts a cylinder of radius `r` out of it,
/// leaving a cove tangent to both the wall and the floor.
pub fn cove_steps(
    part: usize,
    x: (f64, f64),
    y: (f64, f64),
    z: f64,
    r: f64,
    scoop: Scoop,
) -> Vec<Step> {
    let mut out = Vec::new();
    let len = round(x.1 - x.0);
    if scoop == Scoop::None || r <= 0.0 || len <= 0.0 {
        return out;
    }
    let mut edges = vec![(y.0, y.0 + r)];
    if scoop == Scoop::Both {
        edges.push((y.1 - r, y.1 - r));
    }
    for (box_y, axis_y) in edges {
        out.push(box_step(
            part,
            false,
            None,
            [x.0, round(box_y), z],
            [len, r, r],
            Some("join"),
        ));
        out.push(cylinder_axis_step(
            part,
            [x.0, round(axis_y), round(z + r)],
            round(2.0 * r),
            len,
            [1.0, 0.0, 0.0],
            "cut",
        ));
    }
    out
}

#[cfg(test)]
/// Volume (mm³) a cove of radius `r` and length `len` adds to the tray: the filler square less a
/// quarter of the circle.
pub fn cove_volume(r: f64, len: f64) -> f64 {
    r * r * (1.0 - std::f64::consts::FRAC_PI_4) * len
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scoop_parses_its_choices() {
        assert_eq!(Scoop::parse("front"), Scoop::Front);
        assert_eq!(Scoop::parse("both"), Scoop::Both);
        assert_eq!(Scoop::parse("none"), Scoop::None);
        assert_eq!(Scoop::parse("other"), Scoop::None);
        for c in SCOOP_CHOICES {
            assert_eq!(Scoop::parse(c).as_str(), *c);
        }
    }

    #[test]
    fn max_scoop_is_the_depth_or_half_the_length() {
        assert_eq!(max_scoop(20.0, 60.0), 20.0);
        assert_eq!(max_scoop(20.0, 30.0), 15.0);
        assert_eq!(max_scoop(5.0, 10.0), 5.0);
    }

    #[test]
    fn automatic_scoop_is_capped() {
        assert_eq!(scoop_radius("r", 0.0, 60.0, 200.0), Ok(AUTO_SCOOP_CAP));
        assert_eq!(scoop_radius("r", 0.0, 12.0, 200.0), Ok(12.0));
        assert_eq!(scoop_radius("r", 0.0, 30.0, 18.0), Ok(9.0));
    }

    #[test]
    fn explicit_scoop_must_fit() {
        assert_eq!(scoop_radius("r", 10.0, 20.0, 40.0), Ok(10.0));
        assert_eq!(scoop_radius("r", 20.0, 20.0, 40.0), Ok(20.0));
        assert!(scoop_radius("r", 20.5, 20.0, 40.0).is_err());
        assert!(scoop_radius("r", 15.0, 20.0, 28.0).is_err());
        assert!(scoop_radius("r", 1.0, 20.0, 40.0).is_err());
    }

    #[test]
    fn a_tiny_compartment_has_no_room_for_a_scoop() {
        let err = scoop_radius("r", 0.0, 1.5, 40.0).unwrap_err();
        assert!(matches!(err, PlanError::Field { field: "r", .. }));
    }

    #[test]
    fn front_cove_is_a_filler_and_a_cylinder_along_x() {
        let s = cove_steps(0, (2.0, 48.0), (2.0, 38.0), 2.0, 10.0, Scoop::Front);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].command, "solid.box");
        assert_eq!(s[0].params["corner"], json!([2.0, 2.0, 2.0]));
        assert_eq!(s[0].params["length"], json!(46.0));
        assert_eq!(s[0].params["width"], json!(10.0));
        assert_eq!(s[0].params["height"], json!(10.0));
        assert_eq!(s[0].params["operation"], json!("join"));
        assert_eq!(s[1].command, "solid.cylinder");
        assert_eq!(s[1].params["base"], json!([2.0, 12.0, 12.0]));
        assert_eq!(s[1].params["diameter"], json!(20.0));
        assert_eq!(s[1].params["height"], json!(46.0));
        assert_eq!(s[1].params["axis"], json!([1.0, 0.0, 0.0]));
        assert_eq!(s[1].params["operation"], json!("cut"));
    }

    #[test]
    fn both_coves_mirror_each_other() {
        let s = cove_steps(0, (2.0, 48.0), (2.0, 38.0), 2.0, 10.0, Scoop::Both);
        assert_eq!(s.len(), 4);
        assert_eq!(s[2].params["corner"], json!([2.0, 28.0, 2.0]));
        assert_eq!(s[3].params["base"], json!([2.0, 28.0, 12.0]));
    }

    #[test]
    fn no_scoop_no_steps() {
        assert!(cove_steps(0, (2.0, 48.0), (2.0, 38.0), 2.0, 10.0, Scoop::None).is_empty());
        assert!(cove_steps(0, (2.0, 48.0), (2.0, 38.0), 2.0, 0.0, Scoop::Front).is_empty());
        assert!(cove_steps(0, (2.0, 2.0), (2.0, 38.0), 2.0, 5.0, Scoop::Front).is_empty());
    }

    #[test]
    fn cove_volume_matches_the_measured_prototype() {
        // 46 mm long, r = 10: measured 987.17 mm³ added (11179.17 - 10192).
        assert!((cove_volume(10.0, 46.0) - 987.168_448).abs() < 1e-3);
    }
}

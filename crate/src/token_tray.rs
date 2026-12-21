//! Token tray: rows × columns of compartments whose floors are scooped so small pieces slide out,
//! with an optional stacking lip or an optional slide-in lid (a second body).

use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, choice, field, integer, number, round};
#[cfg(test)]
use crate::tray::cove_volume;
use crate::tray::{SCOOP_CHOICES, SCOOP_RANGE, Scoop, cove_steps, scoop_radius};

pub const BODY: &str = "Token tray";
pub const LID: &str = "Token tray lid";

const SIZE_RANGE: (f64, f64) = (30.0, 400.0);
const HEIGHT_RANGE: (f64, f64) = (8.0, 150.0);
const COUNT_RANGE: (u32, u32) = (1, 10);
const WALL_RANGE: (f64, f64) = (1.2, 6.0);
const FLOOR_RANGE: (f64, f64) = (0.8, 6.0);
const LIP_RANGE: (f64, f64) = (1.0, 5.0);
const LID_RANGE: (f64, f64) = (1.2, 5.0);
const CLEARANCE_RANGE: (f64, f64) = (0.1, 1.0);
/// The smallest compartment side (mm).
const MIN_CELL: f64 = 6.0;
/// The smallest compartment depth (mm).
const MIN_DEPTH: f64 = 3.0;
/// Height of the rim above the lid's groove that holds the lid down (mm).
pub const RIM: f64 = 1.2;
/// What a groove must leave of the side wall's overlap with the lid edge (mm).
const LID_OVERLAP: f64 = 0.4;
/// What the stacking recess must leave of the wall (mm).
const LIP_WALL_LEFT: f64 = 0.6;
/// Gap between the tray and its lid on the print bed (mm).
const BED_GAP: f64 = 10.0;
const OVERRUN: f64 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub size: [f64; 3],
    pub columns: u32,
    pub rows: u32,
    pub wall: f64,
    pub floor: f64,
    pub scoop: Scoop,
    pub scoop_radius: f64,
    pub stack_lip: bool,
    pub lip_height: f64,
    pub lid: bool,
    pub lid_thickness: f64,
    pub clearance: f64,
}

/// Size of one compartment along a side `outer` long split into `count` compartments.
pub fn cell(outer: f64, count: u32, wall: f64) -> f64 {
    let n = f64::from(count.max(1));
    round((outer - (n + 1.0) * wall) / n)
}

/// How many compartments of at least [`MIN_CELL`] fit along a side `outer` long.
pub fn max_cells(outer: f64, wall: f64) -> u32 {
    let n = ((outer - wall) / (MIN_CELL + wall) + 1e-9).floor();
    if n <= 0.0 {
        0
    } else {
        n.min(f64::from(u32::MAX)) as u32
    }
}

impl Request {
    pub fn cell_size(&self) -> [f64; 2] {
        [
            cell(self.size[0], self.columns, self.wall),
            cell(self.size[1], self.rows, self.wall),
        ]
    }

    /// Height of the groove the lid slides in: the lid and the clearance.
    pub fn slot_height(&self) -> f64 {
        round(self.lid_thickness + self.clearance)
    }

    /// Height of the divider tops: below the lid's groove when there is a lid.
    pub fn divider_top(&self) -> f64 {
        if self.lid {
            round(self.size[2] - RIM - self.slot_height())
        } else {
            self.size[2]
        }
    }

    pub fn depth_inside(&self) -> f64 {
        round(self.divider_top() - self.floor)
    }

    /// How deep each lid groove reaches into its side wall.
    pub fn groove_depth(&self) -> f64 {
        round(self.wall / 2.0)
    }

    /// The lid plate: width, length and thickness.
    pub fn lid_size(&self) -> [f64; 3] {
        let g = self.groove_depth();
        [
            round(self.size[0] - 2.0 * g - 2.0 * self.clearance),
            round(self.size[1] - g - self.clearance),
            self.lid_thickness,
        ]
    }

    pub fn total_height(&self) -> f64 {
        if self.stack_lip {
            round(self.size[2] + self.lip_height)
        } else {
            self.size[2]
        }
    }

    #[cfg(test)]
    /// The tray's volume without lid or lip (mm³), used to check the built body.
    pub fn open_volume(&self) -> f64 {
        let [w, d, h] = self.size;
        let [cw, cl] = self.cell_size();
        let sides = match self.scoop {
            Scoop::None => 0.0,
            Scoop::Front => 1.0,
            Scoop::Both => 2.0,
        };
        let cove = cove_volume(self.scoop_radius, 1.0);
        let n = f64::from(self.columns * self.rows);
        w * d * h - n * cw * (cl * (h - self.floor) - sides * cove)
    }
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let width = number(params, "width", 120.0, SIZE_RANGE)?;
    let depth = number(params, "depth", 90.0, SIZE_RANGE)?;
    let height = number(params, "height", 25.0, HEIGHT_RANGE)?;
    let columns = integer(params, "columns", 4, COUNT_RANGE)?;
    let rows = integer(params, "rows", 3, COUNT_RANGE)?;
    let wall = number(params, "wall", 2.0, WALL_RANGE)?;
    let floor = number(params, "floor", 1.2, FLOOR_RANGE)?;
    let scoop = Scoop::parse(&choice(params, "scoop", "front", SCOOP_CHOICES)?);
    let asked_r = number(params, "scoop_radius", 0.0, SCOOP_RANGE)?;
    let stack_lip = boolean(params, "stack_lip", false)?;
    let lip_height = number(params, "lip_height", 2.0, LIP_RANGE)?;
    let lid = boolean(params, "lid", false)?;
    let lid_thickness = number(params, "lid_thickness", 2.0, LID_RANGE)?;
    let clearance = number(params, "fit_clearance", 0.3, CLEARANCE_RANGE)?;

    let mut r = Request {
        size: [width, depth, height],
        columns,
        rows,
        wall,
        floor,
        scoop,
        scoop_radius: 0.0,
        stack_lip,
        lip_height,
        lid,
        lid_thickness,
        clearance,
    };

    let [cw, cl] = r.cell_size();
    if cw < MIN_CELL - 1e-9 {
        return Err(field(
            "columns",
            format!(
                "{columns} columns leave {cw} mm per compartment; each needs at least {MIN_CELL} mm, so at most {} fit in {width} mm",
                max_cells(width, wall)
            ),
        ));
    }
    if cl < MIN_CELL - 1e-9 {
        return Err(field(
            "rows",
            format!(
                "{rows} rows leave {cl} mm per compartment; each needs at least {MIN_CELL} mm, so at most {} fit in {depth} mm",
                max_cells(depth, wall)
            ),
        ));
    }
    if lid && stack_lip {
        return Err(field(
            "stack_lip",
            "a tray with a slide-in lid has no stacking lip; turn one of them off",
        ));
    }
    if lid && wall / 2.0 - clearance < LID_OVERLAP - 1e-9 {
        return Err(field(
            "wall",
            format!(
                "must be at least {} mm for a lid with {clearance} mm clearance",
                round(2.0 * (clearance + LID_OVERLAP))
            ),
        ));
    }
    if stack_lip && wall / 2.0 - clearance < LIP_WALL_LEFT - 1e-9 {
        return Err(field(
            "wall",
            format!(
                "must be at least {} mm for a stacking lip with {clearance} mm clearance",
                round(2.0 * (clearance + LIP_WALL_LEFT))
            ),
        ));
    }
    if r.depth_inside() < MIN_DEPTH - 1e-9 {
        let needed = round(height - r.depth_inside() + MIN_DEPTH);
        return Err(field(
            "height",
            if lid {
                format!("is too low for a lid: the compartments need at least {needed} mm")
            } else {
                format!("leaves compartments under {MIN_DEPTH} mm deep: at least {needed} mm")
            },
        ));
    }
    if scoop != Scoop::None {
        r.scoop_radius = scoop_radius("scoop_radius", asked_r, r.depth_inside(), cl)?;
    }
    Ok(r)
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let [w, d, h] = r.size;
    let [cw, cl] = r.cell_size();
    let wall = r.wall;
    let x_in = (round(origin_x + wall), round(origin_x + w - wall));
    let mut out = vec![box_step(
        0,
        true,
        Some(BODY),
        [origin_x, 0.0, 0.0],
        [w, d, h],
        None,
    )];

    for i in 0..r.rows {
        let y0 = round(wall + f64::from(i) * (cl + wall));
        out.push(box_step(
            0,
            false,
            None,
            [x_in.0, y0, r.floor],
            [round(w - 2.0 * wall), cl, round(h - r.floor + OVERRUN)],
            Some("cut"),
        ));
        out.extend(cove_steps(
            0,
            x_in,
            (y0, round(y0 + cl)),
            r.floor,
            r.scoop_radius,
            r.scoop,
        ));
    }
    for j in 1..r.columns {
        let x = origin_x + wall + f64::from(j) * cw + f64::from(j - 1) * wall;
        out.push(box_step(
            0,
            false,
            None,
            [round(x), round(wall / 2.0), round(r.floor / 2.0)],
            [wall, round(d - wall), round(h - r.floor / 2.0)],
            Some("join"),
        ));
    }

    if r.lid {
        let bottom = r.divider_top();
        let g = r.groove_depth();
        // Open the interior and the front above the dividers, so the lid slides over them.
        out.push(box_step(
            0,
            false,
            None,
            [x_in.0, -OVERRUN, bottom],
            [
                round(w - 2.0 * wall),
                round(d - wall + OVERRUN),
                round(h - bottom + OVERRUN),
            ],
            Some("cut"),
        ));
        // The groove: into both side walls and the back wall, open at the front.
        out.push(box_step(
            0,
            false,
            None,
            [round(origin_x + g), -OVERRUN, bottom],
            [round(w - 2.0 * g), round(d - g + OVERRUN), r.slot_height()],
            Some("cut"),
        ));
        let [lw, ll, lt] = r.lid_size();
        let lx = round(origin_x + w + BED_GAP);
        out.push(box_step(
            1,
            true,
            Some(LID),
            [lx, 0.0, 0.0],
            [lw, ll, lt],
            None,
        ));
        // A grip ridge at the front edge, inside the opening between the side walls.
        out.push(box_step(
            1,
            false,
            None,
            [round(lx + wall - g + 1.0), 2.0, lt],
            [round(w - 2.0 * wall - 2.0 * r.clearance - 2.0), 2.0, RIM],
            Some("join"),
        ));
    }

    if r.stack_lip {
        let lw = round(wall / 2.0);
        let lh = r.lip_height;
        // The lip: the outer half of the wall, raised.
        for (corner, size) in [
            ([origin_x, 0.0, h], [w, lw, lh]),
            ([origin_x, round(d - lw), h], [w, lw, lh]),
            ([origin_x, 0.0, h], [lw, d, lh]),
            ([round(origin_x + w - lw), 0.0, h], [lw, d, lh]),
        ] {
            out.push(box_step(0, false, None, corner, size, Some("join")));
        }
        // The recess at the bottom that fits inside the lip of the tray below.
        let rw = round(lw + r.clearance);
        let rh = round(lh + r.clearance + OVERRUN);
        let o = OVERRUN;
        for (corner, size) in [
            ([origin_x - o, -o, -o], [rw + o, d + 2.0 * o, rh]),
            (
                [round(origin_x + w - rw), -o, -o],
                [rw + o, d + 2.0 * o, rh],
            ),
            ([origin_x - o, -o, -o], [w + 2.0 * o, rw + o, rh]),
            ([origin_x - o, round(d - rw), -o], [w + 2.0 * o, rw + o, rh]),
        ] {
            out.push(box_step(
                0,
                false,
                None,
                corner.map(round),
                size.map(round),
                Some("cut"),
            ));
        }
    }
    out
}

pub fn reply(r: &Request, body: &str, lid: Option<&str>) -> Value {
    let [cw, cl] = r.cell_size();
    let mut notes = vec!["Print open side up on Z = 0; the scooped floors need no supports."];
    if r.lid {
        notes.push("Print the lid flat with its grip ridge up; it slides in from the open front.");
    }
    if r.stack_lip {
        notes.push("Trays of the same size stack: the bottom recess sits inside the lip below.");
    }
    json!({
        "body": body,
        "lid_body": lid,
        "outer": [r.size[0], r.size[1], r.total_height()],
        "columns": r.columns,
        "rows": r.rows,
        "compartments": r.columns * r.rows,
        "compartment": [cw, cl, r.depth_inside()],
        "scoop": r.scoop.as_str(),
        "scoop_radius": r.scoop_radius,
        "stack_lip": r.stack_lip,
        "lid": if r.lid {
            json!({"size": r.lid_size(), "slot_height": r.slot_height(), "groove_depth": r.groove_depth()})
        } else {
            Value::Null
        },
        "notes": notes,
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
    fn cell_sizes_share_the_walls() {
        assert_eq!(cell(120.0, 4, 2.0), 27.5);
        assert_eq!(cell(90.0, 3, 2.0), 27.333333333);
        assert_eq!(cell(50.0, 1, 2.0), 46.0);
        assert_eq!(max_cells(120.0, 2.0), 14);
        assert_eq!(max_cells(30.0, 6.0), 2);
        assert_eq!(max_cells(5.0, 6.0), 0);
    }

    #[test]
    fn defaults_make_a_scooped_3_by_4_tray() {
        let r = req(json!({}));
        assert_eq!(r.cell_size(), [27.5, 27.333333333]);
        assert_eq!(r.depth_inside(), 23.8);
        // Half the compartment length is the limit here.
        assert_eq!(r.scoop_radius, 13.666666667);
        let s = steps(&r, 0.0);
        // block + 3 × (pocket + filler + cylinder) + 3 dividers
        assert_eq!(s.len(), 1 + 3 * 3 + 3);
        assert_eq!(s[1].params["corner"], json!([2.0, 2.0, 1.2]));
        assert_eq!(s[4].params["corner"], json!([2.0, 31.333333333, 1.2]));
        assert_eq!(s[10].params["corner"], json!([29.5, 1.0, 0.6]));
    }

    #[test]
    fn open_volume_counts_the_coves() {
        let r = req(
            json!({"columns": 1, "rows": 1, "width": 50, "depth": 40, "height": 20, "floor": 2, "scoop_radius": 10}),
        );
        // The measured prototype: 11179.168 mm³.
        assert!((r.open_volume() - 11_179.168_448).abs() < 1e-3);
    }

    #[test]
    fn both_sides_scoop_halves_the_radius_room() {
        let r = req(json!({"scoop": "both"}));
        assert_eq!(steps(&r, 0.0).len(), 1 + 3 * 5 + 3);
        let r = req(json!({"scoop": "none"}));
        assert_eq!(r.scoop_radius, 0.0);
        assert_eq!(steps(&r, 0.0).len(), 1 + 3 + 3);
    }

    #[test]
    fn explicit_scoop_radius_is_checked() {
        assert_eq!(req(json!({"scoop_radius": 8})).scoop_radius, 8.0);
        assert_eq!(err(json!({"scoop_radius": 14})).0, "scoop_radius");
        assert_eq!(err(json!({"scoop_radius": 1})).0, "scoop_radius");
        // No scoop: the radius is not checked against the compartment.
        assert!(request(&json!({"scoop": "none", "scoop_radius": 50})).is_ok());
    }

    #[test]
    fn lid_lowers_the_dividers_and_adds_a_body() {
        let r = req(json!({"lid": true}));
        assert_eq!(r.slot_height(), 2.3);
        assert_eq!(r.divider_top(), 21.5);
        assert_eq!(r.depth_inside(), 20.3);
        assert_eq!(r.lid_size(), [117.4, 88.7, 2.0]);
        let s = steps(&r, 0.0);
        let lid: Vec<&Step> = s.iter().filter(|s| s.part == 1).collect();
        assert_eq!(lid.len(), 2);
        assert!(lid[0].creates);
        assert_eq!(lid[0].params["corner"], json!([130.0, 0.0, 0.0]));
        assert_eq!(lid[1].params["corner"], json!([132.0, 2.0, 2.0]));
        assert_eq!(lid[1].params["length"], json!(113.4));
        let groove = &s[s.len() - 3];
        assert_eq!(groove.params["corner"], json!([1.0, -1.0, 21.5]));
        assert_eq!(groove.params["length"], json!(118.0));
        assert_eq!(groove.params["width"], json!(90.0));
        assert_eq!(groove.params["height"], json!(2.3));
    }

    #[test]
    fn lid_edge_overlaps_the_rim() {
        let r = req(json!({"lid": true}));
        let g = r.groove_depth();
        let edge = (r.size[0] - r.lid_size()[0]) / 2.0;
        // The lid edge lies inside the groove, under the rim.
        assert!(edge > g && edge < r.wall);
        assert!(r.lid_size()[1] < r.size[1] - g);
    }

    #[test]
    fn stacking_lip_adds_height_and_recess() {
        let r = req(json!({"stack_lip": true}));
        assert_eq!(r.total_height(), 27.0);
        let s = steps(&r, 0.0);
        assert_eq!(s.len(), 1 + 9 + 3 + 4 + 4);
        let recess = &s[s.len() - 4];
        assert_eq!(recess.params["corner"], json!([-1.0, -1.0, -1.0]));
        assert_eq!(recess.params["length"], json!(2.3));
        assert_eq!(recess.params["height"], json!(3.3));
    }

    #[test]
    fn too_many_compartments_are_refused() {
        let (f, why) = err(json!({"columns": 10, "width": 60}));
        assert_eq!(f, "columns");
        assert!(why.contains("at most 7"), "{why}");
        assert_eq!(err(json!({"rows": 10, "depth": 50})).0, "rows");
    }

    #[test]
    fn lid_and_lip_together_are_refused() {
        assert_eq!(err(json!({"lid": true, "stack_lip": true})).0, "stack_lip");
    }

    #[test]
    fn thin_walls_are_refused_for_lid_and_lip() {
        assert_eq!(
            err(json!({"lid": true, "wall": 1.2, "fit_clearance": 0.3})).0,
            "wall"
        );
        assert!(request(&json!({"lid": true, "wall": 1.4})).is_ok());
        assert_eq!(err(json!({"stack_lip": true, "wall": 1.6})).0, "wall");
        assert!(request(&json!({"stack_lip": true, "wall": 1.8})).is_ok());
    }

    #[test]
    fn low_tray_with_lid_is_refused() {
        let (f, why) = err(json!({"lid": true, "height": 8, "floor": 2}));
        assert_eq!(f, "height");
        assert!(why.contains("lid"), "{why}");
        assert_eq!(err(json!({"height": 8, "floor": 6})).0, "height");
    }

    #[test]
    fn hostile_values_are_field_errors() {
        for (p, f) in [
            (json!({"width": 10}), "width"),
            (json!({"depth": "90"}), "depth"),
            (json!({"height": 200}), "height"),
            (json!({"columns": 0}), "columns"),
            (json!({"rows": 1.5}), "rows"),
            (json!({"wall": 7}), "wall"),
            (json!({"floor": 0}), "floor"),
            (json!({"scoop": "left"}), "scoop"),
            (json!({"scoop_radius": -2}), "scoop_radius"),
            (json!({"stack_lip": 1}), "stack_lip"),
            (json!({"lip_height": 9}), "lip_height"),
            (json!({"lid": "yes"}), "lid"),
            (json!({"lid_thickness": 0.5}), "lid_thickness"),
            (json!({"fit_clearance": 2}), "fit_clearance"),
            (json!(null), "params"),
        ] {
            assert_eq!(err(p).0, f);
        }
    }

    #[test]
    fn reply_reports_sizes() {
        let r = req(json!({"lid": true}));
        let v = reply(&r, BODY, Some(LID));
        assert_eq!(v["outer"], json!([120.0, 90.0, 25.0]));
        assert_eq!(v["compartments"], json!(12));
        assert_eq!(v["lid"]["size"], json!([117.4, 88.7, 2.0]));
        assert_eq!(v["lid_body"], json!(LID));
        let v = reply(&req(json!({})), BODY, None);
        assert_eq!(v["lid"], Value::Null);
        assert_eq!(v["lid_body"], Value::Null);
    }
}

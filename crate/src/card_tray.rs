//! Card tray: one or more open wells sized to a card size, with or without sleeves, deep enough
//! for a given number of cards, and an optional finger cut-out through the long walls.

use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, box_step, choice, cylinder_axis_step, field, integer, number, round,
};

pub const BODY: &str = "Card tray";

/// Card size presets: (value, width, length) in mm.
pub const CARD_SIZES: &[(&str, f64, f64)] = &[
    ("standard", 63.5, 88.0),
    ("bridge", 57.0, 89.0),
    ("mini-american", 41.0, 63.0),
    ("mini-euro", 44.0, 68.0),
    ("euro", 59.0, 92.0),
    ("square", 70.0, 70.0),
    ("tarot", 70.0, 120.0),
];

const CARD_CHOICES: &[&str] = &[
    "standard",
    "bridge",
    "mini-american",
    "mini-euro",
    "euro",
    "square",
    "tarot",
    "custom",
];
const FINGER_CHOICES: &[&str] = &["both", "one", "none"];

/// Thickness of one card (mm) when the field is left at 0.
pub const THICKNESS_UNSLEEVED: f64 = 0.32;
pub const THICKNESS_SLEEVED: f64 = 0.6;

const CARD_RANGE: (f64, f64) = (20.0, 200.0);
const ALLOWANCE_RANGE: (f64, f64) = (0.0, 10.0);
const THICKNESS_RANGE: (f64, f64) = (0.0, 3.0);
const MIN_THICKNESS: f64 = 0.1;
const CARDS_RANGE: (u32, u32) = (1, 1000);
const CLEARANCE_RANGE: (f64, f64) = (0.0, 5.0);
const WALL_RANGE: (f64, f64) = (1.2, 10.0);
const FLOOR_RANGE: (f64, f64) = (0.8, 10.0);
const DECKS_RANGE: (u32, u32) = (1, 8);
const FINGER_RANGE: (f64, f64) = (10.0, 80.0);
const MAX_HEIGHT_RANGE: (f64, f64) = (0.0, 300.0);
/// The tallest tray this tool builds (mm).
const TALLEST: f64 = 300.0;
/// How much of each long wall a finger cut-out must leave (mm, sum of both ends).
const FINGER_LEFT: f64 = 10.0;
const OVERRUN: f64 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub size: String,
    /// The card as the well holds it: width (x) and length (y), sleeve allowance included.
    pub card: [f64; 2],
    pub sleeved: bool,
    pub thickness: f64,
    pub cards: u32,
    pub clearance: f64,
    pub wall: f64,
    pub floor: f64,
    pub decks: u32,
    pub finger: String,
    pub finger_width: f64,
    pub max_height: f64,
}

/// Width and length of a preset, or `None` for `custom` and unknown values.
pub fn preset_size(name: &str) -> Option<[f64; 2]> {
    CARD_SIZES
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, w, l)| [*w, *l])
}

/// The card as the well must hold it: the bare card plus the sleeve allowance on each dimension.
pub fn held_card(bare: [f64; 2], sleeved: bool, allowance: f64) -> [f64; 2] {
    if sleeved {
        [round(bare[0] + allowance), round(bare[1] + allowance)]
    } else {
        bare
    }
}

/// One card's thickness: the given one, or the default for sleeved or bare cards when 0.
pub fn card_thickness(asked: f64, sleeved: bool) -> f64 {
    if asked > 0.0 {
        asked
    } else if sleeved {
        THICKNESS_SLEEVED
    } else {
        THICKNESS_UNSLEEVED
    }
}

/// Height of a stack of `cards` cards, each `thickness` thick: the well depth.
pub fn stack_height(cards: u32, thickness: f64) -> f64 {
    round(f64::from(cards) * thickness)
}

/// How many cards fit in a tray no taller than `max_height` with a `floor` thick floor.
pub fn max_cards(max_height: f64, floor: f64, thickness: f64) -> u32 {
    if thickness <= 0.0 || max_height <= floor {
        return 0;
    }
    // A small tolerance so 30 cards of 0.6 mm in 18 mm count as fitting.
    let n = ((max_height - floor) / thickness + 1e-9).floor();
    if n >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        n.max(0.0) as u32
    }
}

impl Request {
    pub fn well(&self) -> [f64; 3] {
        [
            round(self.card[0] + 2.0 * self.clearance),
            round(self.card[1] + 2.0 * self.clearance),
            stack_height(self.cards, self.thickness),
        ]
    }

    pub fn outer(&self) -> [f64; 3] {
        let [w, l, depth] = self.well();
        let decks = f64::from(self.decks);
        [
            round(decks * w + (decks + 1.0) * self.wall),
            round(l + 2.0 * self.wall),
            round(self.floor + depth),
        ]
    }
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let size = choice(params, "card_size", "standard", CARD_CHOICES)?;
    let custom_w = number(params, "card_width", 63.5, CARD_RANGE)?;
    let custom_l = number(params, "card_length", 88.0, CARD_RANGE)?;
    let bare = preset_size(&size).unwrap_or([custom_w, custom_l]);
    let sleeved = crate::common::boolean(params, "sleeved", true)?;
    let allowance = number(params, "sleeve_allowance", 3.0, ALLOWANCE_RANGE)?;
    let asked_t = number(params, "card_thickness", 0.0, THICKNESS_RANGE)?;
    if asked_t > 0.0 && asked_t < MIN_THICKNESS {
        return Err(field(
            "card_thickness",
            format!("must be 0 (automatic) or at least {MIN_THICKNESS} mm"),
        ));
    }
    let thickness = card_thickness(asked_t, sleeved);
    let cards = integer(params, "cards", 60, CARDS_RANGE)?;
    let clearance = number(params, "clearance", 1.0, CLEARANCE_RANGE)?;
    let wall = number(params, "wall", 2.0, WALL_RANGE)?;
    let floor = number(params, "floor", 1.6, FLOOR_RANGE)?;
    let decks = integer(params, "decks", 1, DECKS_RANGE)?;
    let finger = choice(params, "finger_cut", "both", FINGER_CHOICES)?;
    let finger_width = number(params, "finger_width", 25.0, FINGER_RANGE)?;
    let max_height = number(params, "max_height", 0.0, MAX_HEIGHT_RANGE)?;

    let r = Request {
        size,
        card: held_card(bare, sleeved, allowance),
        sleeved,
        thickness,
        cards,
        clearance,
        wall,
        floor,
        decks,
        finger,
        finger_width,
        max_height,
    };

    let [_, well_l, depth] = r.well();
    let height = r.outer()[2];
    if max_height > 0.0 && height > max_height + 1e-9 {
        let fit = max_cards(max_height, floor, thickness);
        let why = if fit == 0 {
            format!(
                "a {floor} mm floor leaves no room for cards under the {max_height} mm max height"
            )
        } else {
            format!(
                "{cards} cards ({depth} mm stack) need a {height} mm tall tray; the max height of {max_height} mm holds at most {fit} cards"
            )
        };
        return Err(field("cards", why));
    }
    if height > TALLEST {
        return Err(field(
            "cards",
            format!(
                "{cards} cards make a {height} mm tall tray; at most {TALLEST} mm (at most {} cards)",
                max_cards(TALLEST, floor, thickness)
            ),
        ));
    }
    if r.finger != "none" && finger_width > well_l - FINGER_LEFT + 1e-9 {
        return Err(field(
            "finger_width",
            format!(
                "must be at most {} mm for this card size, so the long walls keep their ends",
                round(well_l - FINGER_LEFT)
            ),
        ));
    }
    Ok(r)
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let [well_w, well_l, depth] = r.well();
    let [outer_w, outer_d, outer_h] = r.outer();
    let mut out = vec![box_step(
        0,
        true,
        Some(BODY),
        [origin_x, 0.0, 0.0],
        [outer_w, outer_d, outer_h],
        None,
    )];
    for i in 0..r.decks {
        let x = origin_x + r.wall + f64::from(i) * (well_w + r.wall);
        out.push(box_step(
            0,
            false,
            None,
            [round(x), r.wall, r.floor],
            [well_w, well_l, round(depth + OVERRUN)],
            Some("cut"),
        ));
    }
    if r.finger != "none" {
        let radius = r.finger_width / 2.0;
        let x0 = origin_x - OVERRUN;
        let x1 = if r.finger == "both" {
            origin_x + outer_w + OVERRUN
        } else {
            origin_x + outer_w - r.wall
        };
        let len = round(x1 - x0);
        let yc = round(outer_d / 2.0);
        let zc = round(r.floor + radius);
        out.push(cylinder_axis_step(
            0,
            [round(x0), yc, zc],
            r.finger_width,
            len,
            [1.0, 0.0, 0.0],
            "cut",
        ));
        if zc < outer_h {
            out.push(box_step(
                0,
                false,
                None,
                [round(x0), round(yc - radius), zc],
                [len, r.finger_width, round(outer_h + OVERRUN - zc)],
                Some("cut"),
            ));
        }
    }
    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    let max = if r.max_height > 0.0 {
        json!(max_cards(r.max_height, r.floor, r.thickness))
    } else {
        Value::Null
    };
    json!({
        "body": body,
        "card_size": r.size,
        "card": r.card,
        "sleeved": r.sleeved,
        "card_thickness": r.thickness,
        "cards": r.cards,
        "decks": r.decks,
        "well": r.well(),
        "outer": r.outer(),
        "finger_cut": r.finger,
        "max_cards": max,
        "notes": [
            "Print open side up on Z = 0; no supports needed.",
            "Card thickness varies by game and sleeve: check one deck with calipers and set card_thickness if it is thicker.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(p: Value) -> Request {
        request(&p).unwrap()
    }

    fn err_field(p: Value) -> &'static str {
        match request(&p).unwrap_err() {
            PlanError::Field { field, .. } => field,
        }
    }

    #[test]
    fn every_preset_has_its_size() {
        assert_eq!(preset_size("standard"), Some([63.5, 88.0]));
        assert_eq!(preset_size("bridge"), Some([57.0, 89.0]));
        assert_eq!(preset_size("mini-american"), Some([41.0, 63.0]));
        assert_eq!(preset_size("mini-euro"), Some([44.0, 68.0]));
        assert_eq!(preset_size("euro"), Some([59.0, 92.0]));
        assert_eq!(preset_size("square"), Some([70.0, 70.0]));
        assert_eq!(preset_size("tarot"), Some([70.0, 120.0]));
        assert_eq!(preset_size("custom"), None);
        for (name, _, _) in CARD_SIZES {
            assert!(CARD_CHOICES.contains(name));
        }
    }

    #[test]
    fn sleeves_add_the_allowance_to_each_side() {
        assert_eq!(held_card([63.5, 88.0], true, 3.0), [66.5, 91.0]);
        assert_eq!(held_card([63.5, 88.0], false, 3.0), [63.5, 88.0]);
        assert_eq!(held_card([41.0, 63.0], true, 0.0), [41.0, 63.0]);
    }

    #[test]
    fn thickness_defaults_follow_sleeves() {
        assert_eq!(card_thickness(0.0, false), 0.32);
        assert_eq!(card_thickness(0.0, true), 0.6);
        assert_eq!(card_thickness(0.45, true), 0.45);
    }

    #[test]
    fn stack_height_and_max_cards() {
        assert_eq!(stack_height(60, 0.6), 36.0);
        assert_eq!(stack_height(60, 0.32), 19.2);
        assert_eq!(max_cards(37.6, 1.6, 0.6), 60);
        assert_eq!(max_cards(37.5, 1.6, 0.6), 59);
        assert_eq!(max_cards(1.6, 1.6, 0.6), 0);
        assert_eq!(max_cards(10.0, 1.6, 0.0), 0);
    }

    #[test]
    fn defaults_make_a_sleeved_standard_tray() {
        let r = req(json!({}));
        assert_eq!(r.card, [66.5, 91.0]);
        assert_eq!(r.thickness, 0.6);
        assert_eq!(r.well(), [68.5, 93.0, 36.0]);
        assert_eq!(r.outer(), [72.5, 97.0, 37.6]);
    }

    #[test]
    fn unsleeved_well_is_shallower() {
        let r = req(json!({"sleeved": false}));
        assert_eq!(r.card, [63.5, 88.0]);
        assert_eq!(r.well(), [65.5, 90.0, 19.2]);
        assert_eq!(r.outer(), [69.5, 94.0, 20.8]);
    }

    #[test]
    fn decks_sit_side_by_side_with_shared_walls() {
        let r = req(json!({"decks": 2, "cards": 50}));
        assert_eq!(r.well(), [68.5, 93.0, 30.0]);
        assert_eq!(r.outer(), [143.0, 97.0, 31.6]);
        let s = steps(&r, 0.0);
        assert_eq!(s[1].params["corner"], json!([2.0, 2.0, 1.6]));
        assert_eq!(s[2].params["corner"], json!([72.5, 2.0, 1.6]));
    }

    #[test]
    fn custom_size_uses_the_given_card() {
        let r = req(
            json!({"card_size": "custom", "card_width": 50, "card_length": 75, "sleeved": false, "clearance": 0.5}),
        );
        assert_eq!(r.well()[0..2], [51.0, 76.0]);
        // A preset ignores the custom fields.
        let r = req(json!({"card_size": "tarot", "card_width": 50, "sleeved": false}));
        assert_eq!(r.card, [70.0, 120.0]);
    }

    #[test]
    fn steps_build_block_wells_and_finger_cut() {
        let r = req(json!({"decks": 2}));
        let s = steps(&r, 10.0);
        assert!(s[0].creates);
        assert_eq!(s[0].params["corner"], json!([10.0, 0.0, 0.0]));
        assert_eq!(s.len(), 1 + 2 + 2);
        let cyl = &s[3];
        assert_eq!(cyl.command, "solid.cylinder");
        assert_eq!(cyl.params["base"], json!([9.0, 48.5, 14.1]));
        assert_eq!(cyl.params["height"], json!(145.0));
        let notch = &s[4];
        assert_eq!(notch.params["corner"], json!([9.0, 36.0, 14.1]));
    }

    #[test]
    fn one_sided_cut_stops_at_the_far_wall() {
        let r = req(json!({"finger_cut": "one"}));
        let s = steps(&r, 0.0);
        assert_eq!(s[2].params["base"], json!([-1.0, 48.5, 14.1]));
        assert_eq!(s[2].params["height"], json!(71.5));
    }

    #[test]
    fn shallow_tray_gets_only_the_round_part_of_the_cut() {
        let r = req(json!({"cards": 10, "sleeved": false}));
        let s = steps(&r, 0.0);
        assert_eq!(s.len(), 3);
        assert_eq!(s[2].command, "solid.cylinder");
    }

    #[test]
    fn no_finger_cut_no_steps_for_it() {
        let r = req(json!({"finger_cut": "none", "decks": 3}));
        assert_eq!(steps(&r, 0.0).len(), 4);
    }

    #[test]
    fn cards_that_do_not_fit_the_height_are_refused() {
        let e = request(&json!({"cards": 60, "max_height": 30})).unwrap_err();
        let PlanError::Field { field, reason } = e;
        assert_eq!(field, "cards");
        assert!(reason.contains("at most 47 cards"), "{reason}");
        assert_eq!(req(json!({"cards": 47, "max_height": 30})).outer()[2], 29.8);
        assert_eq!(err_field(json!({"max_height": 1.0})), "cards");
    }

    #[test]
    fn too_tall_a_stack_is_refused() {
        assert_eq!(err_field(json!({"cards": 1000})), "cards");
        assert!(request(&json!({"cards": 1000, "sleeved": false})).is_err());
        assert!(request(&json!({"cards": 900, "sleeved": false})).is_ok());
    }

    #[test]
    fn finger_cut_wider_than_the_wall_is_refused() {
        assert_eq!(
            err_field(json!({"card_size": "mini-american", "sleeved": false, "finger_width": 60})),
            "finger_width"
        );
        assert!(
            request(&json!({"card_size": "mini-american", "sleeved": false, "finger_width": 55}))
                .is_ok()
        );
        assert!(request(&json!({"card_size": "mini-american", "sleeved": false, "finger_width": 60, "finger_cut": "none"})).is_ok());
    }

    #[test]
    fn hostile_values_are_field_errors() {
        assert_eq!(err_field(json!({"card_size": "huge"})), "card_size");
        assert_eq!(err_field(json!({"card_width": -5})), "card_width");
        assert_eq!(err_field(json!({"card_length": "88"})), "card_length");
        assert_eq!(err_field(json!({"sleeved": "yes"})), "sleeved");
        assert_eq!(
            err_field(json!({"sleeve_allowance": 11})),
            "sleeve_allowance"
        );
        assert_eq!(err_field(json!({"card_thickness": 0.05})), "card_thickness");
        assert_eq!(err_field(json!({"card_thickness": 4})), "card_thickness");
        assert_eq!(err_field(json!({"cards": 0})), "cards");
        assert_eq!(err_field(json!({"cards": 10.5})), "cards");
        assert_eq!(err_field(json!({"clearance": -1})), "clearance");
        assert_eq!(err_field(json!({"wall": 1.0})), "wall");
        assert_eq!(err_field(json!({"floor": 0.5})), "floor");
        assert_eq!(err_field(json!({"decks": 9})), "decks");
        assert_eq!(err_field(json!({"finger_cut": "left"})), "finger_cut");
        assert_eq!(err_field(json!({"finger_width": 5})), "finger_width");
        assert_eq!(err_field(json!({"max_height": -1})), "max_height");
        assert_eq!(err_field(json!([])), "params");
    }

    #[test]
    fn reply_reports_sizes() {
        let r = req(json!({"decks": 2, "max_height": 40}));
        let v = reply(&r, "Card tray");
        assert_eq!(v["outer"], json!([143.0, 97.0, 37.6]));
        assert_eq!(v["well"], json!([68.5, 93.0, 36.0]));
        assert_eq!(v["max_cards"], json!(64));
        assert_eq!(reply(&req(json!({})), "x")["max_cards"], Value::Null);
    }
}

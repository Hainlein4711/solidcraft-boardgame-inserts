//! The user's saved defaults: what `save-defaults` stores and which dialog fields start with it.

use serde_json::{Map, Value, json};

use crate::common::{PlanError, field};

include!(concat!(env!("OUT_DIR"), "/fields.rs"));

/// The entry that saves the defaults.
pub const ENTRY: &str = "save-defaults";
/// Where they are stored. Versions that never read them back used the key `defaults`.
pub const KEY: &str = "tool-defaults";

/// A saved default, and the entry and field that start with it.
const USES: &[(&str, &str, &str)] = &[
    ("wall", "card-tray", "wall"),
    ("wall", "token-tray", "wall"),
    ("wall", "box-planner", "wall"),
    ("clearance", "token-tray", "fit_clearance"),
];

fn range(entry: &str, key: &str) -> Option<(f64, f64)> {
    RANGES
        .iter()
        .find(|(e, k, ..)| *e == entry && *k == key)
        .map(|(_, _, min, max)| (*min, *max))
}

/// Whether the dialog of `entry` takes `value` in its field `key`.
fn accepts(entry: &str, key: &str, value: &Value) -> bool {
    match value {
        Value::Number(n) => range(entry, key)
            .zip(n.as_f64())
            .is_some_and(|((min, max), n)| n >= min && n <= max),
        Value::String(s) => CHOICES
            .iter()
            .any(|(e, k, choice)| *e == entry && *k == key && choice == s),
        _ => false,
    }
}

/// The settings to store. A number of 0 leaves every tool its own default.
pub fn to_store(params: &Value) -> Result<Value, PlanError> {
    let params = params
        .as_object()
        .ok_or_else(|| field("params", "must be an object"))?;
    let mut out = Map::new();
    for (entry, key, _) in TITLES.iter().filter(|(entry, ..)| *entry == ENTRY) {
        let Some(value) = params.get(*key).filter(|v| !v.is_null()) else {
            continue;
        };
        if !accepts(entry, key, value) {
            return Err(field(key, "is outside the range of this setting"));
        }
        let n = value.as_f64().unwrap_or_default();
        if *key == "wall" && n != 0.0 && n < 1.2 {
            return Err(field(key, "must be 0 or at least 1.2 mm"));
        }
        out.insert((*key).to_string(), value.clone());
    }
    Ok(Value::Object(out))
}

/// What the dialog of `entry` starts with instead of its own defaults.
pub fn patches(entry: &str, saved: &Value) -> Value {
    let mut out = Map::new();
    if entry == ENTRY {
        for (key, value) in saved.as_object().into_iter().flatten() {
            if accepts(entry, key, value) {
                out.insert(key.clone(), json!({ "default": value }));
            }
        }
        return Value::Object(out);
    }
    for (key, _, target) in USES.iter().filter(|(_, e, _)| *e == entry) {
        let Some(value) = saved.get(*key).filter(|v| v.as_f64() != Some(0.0)) else {
            continue;
        };
        let patch = if accepts(entry, target, value) {
            json!({ "default": value, "hint": "From your saved defaults." })
        } else {
            json!({ "hint": "Your saved default is outside this tool's range." })
        };
        out.insert((*target).to_string(), patch);
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_use_names_a_saved_setting_and_a_field_of_the_same_kind() {
        for (key, entry, target) in USES {
            let numbers = range(ENTRY, key).is_some() && range(entry, target).is_some();
            let choices = |e: &str, k: &str| -> Vec<&str> {
                CHOICES.iter().filter(|c| c.0 == e && c.1 == k).map(|c| c.2).collect()
            };
            let same_choices =
                !choices(ENTRY, key).is_empty() && choices(ENTRY, key) == choices(entry, target);
            assert!(numbers || same_choices, "{key} -> {entry}.{target}");
        }
    }

    #[test]
    fn every_saved_setting_is_used() {
        for (_, key, _) in TITLES.iter().filter(|(entry, ..)| *entry == ENTRY) {
            assert!(USES.iter().any(|(k, ..)| k == key), "{key}");
        }
    }

    #[test]
    fn nothing_saved_changes_nothing() {
        for (_, entry, _) in USES {
            assert_eq!(patches(entry, &Value::Null), json!({}));
        }
    }

    #[test]
    fn saved_values_reach_the_tools() {
        let saved = to_store(&json!({"wall": 2.4, "clearance": 0.4})).unwrap();
        for entry in ["card-tray", "token-tray", "box-planner"] {
            assert_eq!(patches(entry, &saved)["wall"]["default"], 2.4);
        }
        assert_eq!(patches("token-tray", &saved)["fit_clearance"]["default"], 0.4);
        // The planner's own clearance is the room around the trays, not a lid's.
        assert!(patches("box-planner", &saved).get("clearance").is_none());
        assert_eq!(patches(ENTRY, &saved)["wall"]["default"], 2.4);
    }

    #[test]
    fn zero_keeps_the_tools_own_default() {
        let saved = to_store(&json!({"wall": 0})).unwrap();
        assert_eq!(patches("card-tray", &saved), json!({}));
    }

    #[test]
    fn bad_settings_are_refused() {
        for bad in [json!({"wall": 0.8}), json!({"wall": 7}), json!({"clearance": 0}), json!([])] {
            assert!(to_store(&bad).is_err(), "{bad}");
        }
    }
}

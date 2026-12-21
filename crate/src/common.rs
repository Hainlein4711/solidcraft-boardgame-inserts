use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    Field { field: &'static str, reason: String },
}

pub fn field(field: &'static str, reason: impl Into<String>) -> PlanError {
    PlanError::Field {
        field,
        reason: reason.into(),
    }
}

pub fn round(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

pub fn number(
    params: &Value,
    key: &'static str,
    default: f64,
    range: (f64, f64),
) -> Result<f64, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let n = v.as_f64().ok_or_else(|| field(key, "must be a number"))?;
            if n.is_finite() && n >= range.0 && n <= range.1 {
                Ok(n)
            } else {
                Err(field(
                    key,
                    format!("must be between {} and {}", range.0, range.1),
                ))
            }
        }
    }
}

pub fn boolean(params: &Value, key: &'static str, default: bool) -> Result<bool, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| field(key, "must be true or false")),
    }
}

pub fn choice(
    params: &Value,
    key: &'static str,
    default: &str,
    allowed: &[&str],
) -> Result<String, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default.to_string()),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| field(key, "must be a string"))?;
            if allowed.contains(&s) {
                Ok(s.to_string())
            } else {
                Err(field(
                    key,
                    format!("must be one of: {}", allowed.join(", ")),
                ))
            }
        }
    }
}

/// A whole number in `range`. A JSON number with a fraction (`2.5`) is refused; `3.0` is 3.
pub fn integer(
    params: &Value,
    key: &'static str,
    default: u32,
    range: (u32, u32),
) -> Result<u32, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let n = v
                .as_f64()
                .ok_or_else(|| field(key, "must be a whole number"))?;
            if !n.is_finite() || n.fract() != 0.0 {
                return Err(field(key, "must be a whole number"));
            }
            if n >= f64::from(range.0) && n <= f64::from(range.1) {
                // In range of u32 by the check above.
                Ok(n as u32)
            } else {
                Err(field(
                    key,
                    format!("must be between {} and {}", range.0, range.1),
                ))
            }
        }
    }
}

/// A list of positive numbers written as text, such as `"1, 1, 2"`. Empty text gives `None`.
/// Each number must lie in `range`; the list holds 1 to `max_len` numbers.
pub fn number_list(
    params: &Value,
    key: &'static str,
    range: (f64, f64),
    max_len: usize,
) -> Result<Option<Vec<f64>>, PlanError> {
    let text = match params.get(key) {
        None | Some(Value::Null) => return Ok(None),
        Some(v) => v
            .as_str()
            .ok_or_else(|| field(key, "must be text such as 1,1,2"))?,
    };
    if text.trim().is_empty() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for part in text.split([',', ';']) {
        let n: f64 = part
            .trim()
            .parse()
            .map_err(|_| field(key, "must be numbers separated by commas, such as 1,1,2"))?;
        if !n.is_finite() || n < range.0 || n > range.1 {
            return Err(field(
                key,
                format!("each number must be between {} and {}", range.0, range.1),
            ));
        }
        out.push(n);
    }
    if out.len() > max_len {
        return Err(field(
            key,
            format!("holds {} numbers; at most {max_len}", out.len()),
        ));
    }
    Ok(Some(out))
}

pub fn max_x(measure: &Value) -> Option<f64> {
    measure
        .get("bodies")?
        .as_array()?
        .iter()
        .filter_map(|b| b.get("bbox")?.get("max")?.get(0)?.as_f64())
        .reduce(f64::max)
}

pub fn origin_x(measure: &Value) -> f64 {
    round(max_x(measure).map(|x| x + 10.0).unwrap_or(0.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub command: &'static str,
    pub params: Value,
    pub part: usize,
    pub creates: bool,
}

pub fn box_step(
    part: usize,
    creates: bool,
    body_name: Option<&str>,
    corner: [f64; 3],
    size: [f64; 3],
    op: Option<&str>,
) -> Step {
    let mut params = json!({
        "length": round(size[0]),
        "width": round(size[1]),
        "height": round(size[2]),
        "corner": corner.map(round),
    });
    if let Some(name) = body_name.filter(|_| creates) {
        params["body_name"] = json!(name);
    }
    if let Some(op) = op {
        params["operation"] = json!(op);
    }
    Step {
        command: "solid.box",
        params,
        part,
        creates,
    }
}

pub fn cylinder_axis_step(
    part: usize,
    base: [f64; 3],
    diameter: f64,
    height: f64,
    axis: [f64; 3],
    op: &str,
) -> Step {
    Step {
        command: "solid.cylinder",
        params: json!({
            "base": base.map(round),
            "diameter": round(diameter),
            "height": round(height),
            "axis": axis.map(round),
            "operation": op,
        }),
        part,
        creates: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_takes_whole_numbers_in_range() {
        assert_eq!(integer(&json!({}), "n", 3, (1, 8)), Ok(3));
        assert_eq!(integer(&json!({"n": null}), "n", 3, (1, 8)), Ok(3));
        assert_eq!(integer(&json!({"n": 1}), "n", 3, (1, 8)), Ok(1));
        assert_eq!(integer(&json!({"n": 8.0}), "n", 3, (1, 8)), Ok(8));
        assert!(integer(&json!({"n": 0}), "n", 3, (1, 8)).is_err());
        assert!(integer(&json!({"n": 9}), "n", 3, (1, 8)).is_err());
        assert!(integer(&json!({"n": 2.5}), "n", 3, (1, 8)).is_err());
        assert!(integer(&json!({"n": -1}), "n", 3, (1, 8)).is_err());
        assert!(integer(&json!({"n": "4"}), "n", 3, (1, 8)).is_err());
        assert!(integer(&json!({"n": 1e300}), "n", 3, (1, 8)).is_err());
    }

    #[test]
    fn number_list_reads_comma_separated_numbers() {
        let p = json!({"w": " 1, 1 ,2.5"});
        assert_eq!(
            number_list(&p, "w", (0.1, 100.0), 6),
            Ok(Some(vec![1.0, 1.0, 2.5]))
        );
        assert_eq!(
            number_list(&json!({"w": "3;1"}), "w", (0.1, 100.0), 6),
            Ok(Some(vec![3.0, 1.0]))
        );
        assert_eq!(
            number_list(&json!({"w": ""}), "w", (0.1, 100.0), 6),
            Ok(None)
        );
        assert_eq!(
            number_list(&json!({"w": "  "}), "w", (0.1, 100.0), 6),
            Ok(None)
        );
        assert_eq!(number_list(&json!({}), "w", (0.1, 100.0), 6), Ok(None));
        assert!(number_list(&json!({"w": "1,,2"}), "w", (0.1, 100.0), 6).is_err());
        assert!(number_list(&json!({"w": "1,a"}), "w", (0.1, 100.0), 6).is_err());
        assert!(number_list(&json!({"w": "1,0"}), "w", (0.1, 100.0), 6).is_err());
        assert!(number_list(&json!({"w": "1,-2"}), "w", (0.1, 100.0), 6).is_err());
        assert!(number_list(&json!({"w": "1,NaN"}), "w", (0.1, 100.0), 6).is_err());
        assert!(number_list(&json!({"w": "inf"}), "w", (0.1, 100.0), 6).is_err());
        assert!(number_list(&json!({"w": "1,1,1,1,1,1,1"}), "w", (0.1, 100.0), 6).is_err());
        assert!(number_list(&json!({"w": 12}), "w", (0.1, 100.0), 6).is_err());
    }

    #[test]
    fn number_checks_type_and_range() {
        assert_eq!(number(&json!({}), "x", 2.0, (1.0, 3.0)), Ok(2.0));
        assert_eq!(number(&json!({"x": 1.0}), "x", 2.0, (1.0, 3.0)), Ok(1.0));
        assert_eq!(number(&json!({"x": 3}), "x", 2.0, (1.0, 3.0)), Ok(3.0));
        assert!(number(&json!({"x": 0.99}), "x", 2.0, (1.0, 3.0)).is_err());
        assert!(number(&json!({"x": "2"}), "x", 2.0, (1.0, 3.0)).is_err());
        assert!(number(&json!({"x": true}), "x", 2.0, (1.0, 3.0)).is_err());
    }

    #[test]
    fn boolean_and_choice_check_their_type() {
        assert_eq!(boolean(&json!({}), "b", true), Ok(true));
        assert_eq!(boolean(&json!({"b": false}), "b", true), Ok(false));
        assert!(boolean(&json!({"b": 1}), "b", true).is_err());
        assert_eq!(
            choice(&json!({}), "c", "a", &["a", "b"]),
            Ok("a".to_string())
        );
        assert_eq!(
            choice(&json!({"c": "b"}), "c", "a", &["a", "b"]),
            Ok("b".to_string())
        );
        assert!(choice(&json!({"c": "z"}), "c", "a", &["a", "b"]).is_err());
        assert!(choice(&json!({"c": 3}), "c", "a", &["a", "b"]).is_err());
    }

    #[test]
    fn origin_is_right_of_existing_bodies() {
        assert_eq!(origin_x(&json!({"bodies": []})), 0.0);
        let m = json!({"bodies": [{"bbox": {"max": [12.0, 0.0, 0.0]}}, {"bbox": {"max": [40.5, 1.0, 1.0]}}]});
        assert_eq!(origin_x(&m), 50.5);
        assert_eq!(origin_x(&json!({})), 0.0);
    }
}

//! analysis.js — structural frame analysis adapter (0.6 LC.4). This slice ports `analysedLength` and `sectionsOf`;
//! `frameOf`/`analyse` (generic frame model, splitting, loads, solve) follow.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]

use crate::frame_model;
use crate::profiles::get_profile_str;
use serde_json::{Value, json};

const MEMBER_KINDS: [&str; 3] = ["beam", "column", "brace"];
fn arr3(v: Option<&Value>) -> [f64; 3] {
    let a = v.and_then(Value::as_array);
    [
        a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
        a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
    ]
}
fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
}
/// `analysedLength(state, id)`: the member's length in the analysis, or null when it is not part of it.
pub fn analysed_length(state: &Value, id: &str) -> Option<f64> {
    let m = state.get("members")?.as_array()?.iter().find(|m| m.get("id").and_then(Value::as_str) == Some(id))?;
    let ty = m.get("type").and_then(Value::as_str).unwrap_or("");
    if !MEMBER_KINDS.contains(&ty) || m.get("panel").is_some_and(|v| crate::js::truthy(Some(v))) {
        return None;
    }
    let d = dist(arr3(m.get("start")), arr3(m.get("end")));
    if d < 1.0 {
        return None;
    }
    let custom: Vec<Value> = state.get("profiles").and_then(Value::as_array).cloned().unwrap_or_default();
    let name = m.get("profile").and_then(Value::as_str).unwrap_or("");
    let p = get_profile_str(name, &custom)?;
    let _ = p.loops.len();
    Some(d)
}
/// `sectionsOf(state)`: the drawn sections' name/A/Iy/Iz (first per profile, uppercase key).
pub fn sections_of(state: &Value) -> Vec<Value> {
    let custom: Vec<Value> = state.get("profiles").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for m in state.get("members").and_then(Value::as_array).into_iter().flatten() {
        let ty = m.get("type").and_then(Value::as_str).unwrap_or("");
        if !MEMBER_KINDS.contains(&ty) || m.get("panel").is_some_and(|v| crate::js::truthy(Some(v))) {
            continue;
        }
        let name = m.get("profile").and_then(Value::as_str).unwrap_or("");
        let key = name.to_uppercase();
        if seen.contains(&key) {
            continue;
        }
        let Some(p) = get_profile_str(name, &custom) else { continue };
        let s = frame_model::section_of(&p, None);
        seen.push(key);
        out.push(json!({ "name": s["name"], "A": s["A"], "Iy": s["Iy"], "Iz": s["Iz"] }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn analysis_length_and_sections() {
        let state = json!({
            "members": [{ "id": "m1", "type": "beam", "profile": "W16x26", "material": "A992", "start": [0.0, 0.0, 0.0], "end": [4000.0, 0.0, 0.0] }],
            "profiles": []
        });
        assert_eq!(analysed_length(&state, "m1"), Some(4000.0));
        assert_eq!(analysed_length(&state, "x"), None);
        let secs = sections_of(&state);
        assert_eq!(secs.len(), 1);
        assert_eq!(secs[0]["name"], json!("W16x26"));
        assert!((secs[0]["A"].as_f64().unwrap_or(0.0) - 4958.843024751711).abs() < 1e-3);
        assert!((secs[0]["Iy"].as_f64().unwrap_or(0.0) - 125641944.51380448).abs() < 1e-2);
        assert!((secs[0]["Iz"].as_f64().unwrap_or(0.0) - 3993061.024293942).abs() < 1e-2);
    }
}

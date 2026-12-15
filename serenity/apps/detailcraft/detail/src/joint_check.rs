//! joint-check.js — DetailCraft's EN 1993-1-8 connection-check adapter. This first slice ports the design settings,
//! the typed forces and the "Use EN values" params; the engine (frame-joint-en.js) and connection descriptions follow.

use crate::frame_design::clean_design;
use crate::js::num;
use serde_json::{Value, json};

pub const EN_BOLT: &str = "8.8";
pub const EN_PLATE: &str = "S355";
fn is_en(g: &str) -> bool {
    matches!(g, "S235" | "S275" | "355" | "S355" | "S450")
}
/// `designOf(state)`: the cleaned design settings of the model's analysis.
pub fn design_of(state: &Value) -> Value {
    clean_design(state.pointer("/analysis/design"))
}
/// `typedForces(conn)`: the person's typed forces VEd/NEd/MEd (kN, kN, kN·m).
pub fn typed_forces(conn: &Value) -> Value {
    let p = conn.get("params").unwrap_or(&Value::Null);
    let v = num(p.get("forceV"));
    let n = num(p.get("forceN"));
    let nc = num(p.get("forceNc"));
    let m = num(p.get("forceM"));
    json!({ "VEd": if v == 0.0 || v.is_nan() { 0.0 } else { v }, "NEd": (if nc != 0.0 && !nc.is_nan() { -1.0 } else { 1.0 }) * if n == 0.0 || n.is_nan() { 0.0 } else { n }, "MEd": if m == 0.0 || m.is_nan() { 0.0 } else { m } })
}
/// `enValues(state)`: params that turn a connection into an EN one.
pub fn en_values(state: &Value) -> Value {
    let d = design_of(state);
    let code = d.get("code").and_then(Value::as_str).unwrap_or("none");
    let grade = d.get("grade").and_then(Value::as_str).unwrap_or("");
    let plate = if code == "en" && is_en(grade) { grade } else { EN_PLATE };
    json!({ "boltClass": EN_BOLT, "grade": EN_BOLT, "plateGrade": plate })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn joint_check_helpers() {
        let f = typed_forces(&json!({ "params": { "forceV": "10", "forceN": "5", "forceNc": 0, "forceM": "2" } }));
        assert_eq!(f["VEd"].as_f64(), Some(10.0));
        assert_eq!(f["NEd"].as_f64(), Some(5.0));
        assert_eq!(f["MEd"].as_f64(), Some(2.0));
        let f = typed_forces(&json!({ "params": { "forceV": 10, "forceN": 5, "forceNc": 1, "forceM": 2 } }));
        assert_eq!(f["NEd"].as_f64(), Some(-5.0));
        let ev = en_values(&json!({ "analysis": { "design": { "code": "en", "grade": "S355" } } }));
        assert_eq!(ev["boltClass"], json!("8.8"));
        assert_eq!(ev["grade"], json!("8.8"));
        assert_eq!(ev["plateGrade"], json!("S355"));
        let ev = en_values(&json!({}));
        assert_eq!(ev["plateGrade"], json!("S355"));
        let d = design_of(&json!({ "analysis": { "design": { "code": "asce-aisc", "grade": "A992" } } }));
        assert_eq!(d["code"], json!("asce-aisc"));
        assert_eq!(d["grade"], json!("A992"));
        assert_eq!(d["ky"].as_f64(), Some(1.0));
        assert_eq!(d["deflLimit"].as_f64(), Some(360.0));
        assert_eq!(d["torsionFree"], json!(true));
        assert_eq!(d["na"]["steel"]["gammaM2"].as_f64(), Some(1.25));
    }
}

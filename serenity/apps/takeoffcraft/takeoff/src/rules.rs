//! `quantities/rules.js` — the measuring rules for quantities, written down ONCE (booklet rows BK.11 and BK.84). Host-free:
//! no imports, no DOM, no units of its own (give it one unit, get the same unit back). BimCraft's schedules, the IFC Qto
//! values BimCraft writes and TakeoffCraft's wall areas and area marks all call these functions, so a quantity is
//! measured one way everywhere. Canonical copy: lib/quantities/.
//!
//! Every measured quantity is three numbers that always add up:  gross − deductions = net.
//!
//!   RULES                       the stated rule per quantity: { id, gross, deductions, net, text }
//!   rule_text(id)               one rule as one sentence, '' for an unknown id
//!   measure(gross, deductions)  → { gross, deductions, net }   deductions: a number or a list of numbers
//!   wall_side({ length, height, gross, openings, rule, cut })   one face of a wall
//!   outline_area(outer, holes)  an area inside an outline with cut-outs: areas in, measure out
//!   finish_faces(layers)        the faces of a wall type that carry a finish: [{ index, mat, materialId, side }]
//!   add_measures(list)          the sum of several measures (still gross − deductions = net)
//!
//! BK.42: the rules above are the DEFAULT method. A project may pick another measurement method (methods.js); a method
//! reaches these functions as a resolved `rule`: { minArea, inclusive } in the caller's own area unit. No rule = the
//! default. RULE_VERSION stays 1: the default did not change.
//!
//!   wall_side({ ..., rule, cut })   rule: openings not above the method's minimum size stay in (not deducted); cut: an
//!                                   area taken off the gross where the wall meets other walls, for methods that
//!                                   measure to the face
//!   outline_area(outer, holes, rule)   the same minimum size for cut-outs
//!   deducts(area, rule)            does the method deduct an opening of this area?

use crate::jv;
use serde_json::{Map, Value, json};

pub const RULE_VERSION: f64 = 1.0;
const NET: &str = "gross less deductions, never below zero.";

fn num(v: Option<&Value>) -> f64 {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x > 0.0 => x,
        _ => 0.0,
    }
}

fn num_f64(x: f64) -> f64 {
    if x.is_finite() && x > 0.0 { x } else { 0.0 }
}

fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

fn rule(id: &str, gross: &str, deductions: &str, net: &str) -> Value {
    json!({
        "id": id,
        "gross": gross,
        "deductions": deductions,
        "net": net,
        "text": format!("Gross: {gross} Deductions: {deductions} Net: {net}"),
    })
}

/// `RULES`: the stated rule per quantity.
pub fn rules() -> Value {
    let mut m = Map::new();
    m.insert(
        "wall.side".into(),
        rule(
            "wall.side",
            "the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base).",
            "every door, window and other opening in the wall, its width times its height, each opening once.",
            NET,
        ),
    );
    m.insert(
        "floor".into(),
        rule("floor", "the area inside the outline of the floor.", "every opening and cut-out inside that outline, each once.", NET),
    );
    m.insert(
        "finish.wall".into(),
        rule(
            "finish.wall",
            "for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area.",
            "the same openings as the wall, each once per face.",
            NET,
        ),
    );
    m.insert(
        "finish.ceiling".into(),
        rule("finish.ceiling", "the area inside the outline of the ceiling.", "every cut-out inside that outline, each once.", NET),
    );
    Value::Object(m)
}

/// `ruleText(id)`: one rule as one sentence, '' for an unknown id.
pub fn rule_text(id: &str) -> String {
    rules().get(id).and_then(|r| r.get("text")).and_then(Value::as_str).unwrap_or("").to_string()
}

fn sum_deductions(deductions: &Value) -> f64 {
    match deductions.as_array() {
        Some(a) => a.iter().map(|v| num(Some(v))).sum(),
        None => num(Some(deductions)),
    }
}

fn measure_parts(g: f64, deductions: &Value) -> (f64, f64, f64) {
    let g = num_f64(g);
    let d = sum_deductions(deductions);
    let net = (g - d).max(0.0);
    (g, g - net, net)
}

/// `measure(gross, deductions)` → { gross, deductions, net }.
pub fn measure(gross: &Value, deductions: &Value) -> Value {
    let g = num(Some(gross));
    let (gg, dd, net) = measure_parts(g, deductions);
    json!({ "gross": gg, "deductions": dd, "net": net })
}

/// BK.42: does the method deduct an opening of this area? rule { minArea, inclusive }; an area within 2 parts in 10 000 of
/// the minimum counts as exactly the minimum.
pub fn deducts(area: f64, rule: &Value) -> bool {
    let min = match rule.get("minArea").and_then(Value::as_f64) {
        Some(m) if m > 0.0 => m,
        _ => 0.0,
    };
    if !(min > 0.0) {
        return true;
    }
    let eps = min * 2e-4;
    if (area - min).abs() <= eps {
        return rule.get("inclusive") == Some(&Value::Bool(false));
    }
    area > min
}

fn id_key(v: &Value) -> String {
    match v {
        Value::Number(n) => format!("n:{}", n.as_f64().unwrap_or(f64::NAN)),
        _ => format!("v:{}", jv::to_string(Some(v))),
    }
}

/// `wallSide({ length, height, gross, openings, rule, cut })`: one face of a wall.
pub fn wall_side(opts: &Value) -> Value {
    let openings: Vec<Value> = opts.get("openings").and_then(Value::as_array).cloned().unwrap_or_default();
    let rule = opts.get("rule").cloned().unwrap_or(Value::Null);
    let has_rule = truthy(Some(&rule));
    let cut = num(opts.get("cut"));
    let mut seen: Vec<String> = Vec::new();
    let mut cuts: Vec<f64> = Vec::new();
    let mut kept = 0.0f64;
    let mut kept_area = 0.0f64;
    for o in openings {
        if !o.is_object() {
            continue;
        }
        if let Some(id) = o.get("id").filter(|v| !v.is_null()) {
            let k = id_key(id);
            if seen.iter().any(|s| *s == k) {
                continue;
            }
            seen.push(k);
        }
        let a = match o.get("area") {
            Some(v) if !v.is_null() => num(Some(v)),
            _ => num(o.get("width")) * num(o.get("height")),
        };
        if has_rule && a > 0.0 && !deducts(a, &rule) {
            kept += 1.0;
            kept_area += a;
            continue;
        }
        cuts.push(a);
    }
    let g = match opts.get("gross") {
        Some(v) if !v.is_null() => num(Some(v)),
        _ => num(opts.get("length")) * num(opts.get("height")),
    };
    let base = (g - cut).max(0.0);
    let cut_v = Value::Array(cuts.iter().map(|c| Value::from(*c)).collect());
    let (gg, dd, net) = measure_parts(base, &cut_v);
    if !has_rule && !(cut > 0.0) {
        return json!({ "gross": gg, "deductions": dd, "net": net });
    }
    json!({
        "gross": gg,
        "deductions": dd,
        "net": net,
        "junctions": g.min(cut),
        "deducted": cuts.len(),
        "notDeducted": kept,
        "notDeductedArea": kept_area,
    })
}

/// `outlineArea(outer, holes, rule)`: an outline with cut-outs.
pub fn outline_area(outer: &Value, holes: &Value, rule: &Value) -> Value {
    let list: Vec<Value> = match holes.as_array() {
        Some(a) => a.clone(),
        None => vec![holes.clone()],
    };
    let filtered: Vec<Value> = if truthy(Some(rule)) { list.into_iter().filter(|a| deducts(num(Some(a)), rule)).collect() } else { list };
    measure(outer, &Value::Array(filtered))
}

/// `finishFaces(layers)`: the faces of a wall type that carry a finish, from its layers (exterior side first).
pub fn finish_faces(layers: &Value) -> Vec<Value> {
    let list: Vec<Value> = layers.as_array().cloned().unwrap_or_default();
    let cores: Vec<usize> = list.iter().enumerate().filter(|(_, l)| truthy(l.get("core"))).map(|(i, _)| i).collect();
    let first: i64 = cores.first().map(|i| *i as i64).unwrap_or(-1);
    let last: i64 = cores.last().map(|i| *i as i64).unwrap_or(-1);
    let mut out: Vec<Value> = Vec::new();
    for (index, l) in list.iter().enumerate() {
        if !l.is_object()
            || l.get("function").and_then(Value::as_str) != Some("finish")
            || l.get("kind").and_then(Value::as_str) == Some("cavity")
        {
            continue;
        }
        if !matches!(l.get("t").and_then(Value::as_f64), Some(t) if t > 0.0) {
            continue;
        }
        let idx = index as i64;
        if idx >= first && idx <= last && first >= 0 {
            continue;
        }
        let mat = match l.get("mat") {
            None | Some(Value::Null) => String::new(),
            Some(v) => jv::to_string(Some(v)),
        };
        let material_id = match l.get("materialId") {
            Some(v) if !v.is_null() => v.clone(),
            _ => Value::Null,
        };
        let side = if first < 0 || idx < first { "exterior" } else { "interior" };
        out.push(json!({ "index": index, "mat": mat, "materialId": material_id, "side": side }));
    }
    out
}

/// `addMeasures(list)`: several measures added up.
pub fn add_measures(list: &Value) -> Value {
    let mut gross = 0.0f64;
    let mut deductions = 0.0f64;
    let mut net = 0.0f64;
    for m in list.as_array().cloned().unwrap_or_default() {
        if !m.is_object() {
            continue;
        }
        gross += num(m.get("gross"));
        deductions += num(m.get("deductions"));
        net += num(m.get("net"));
    }
    json!({ "gross": gross, "deductions": deductions, "net": net })
}

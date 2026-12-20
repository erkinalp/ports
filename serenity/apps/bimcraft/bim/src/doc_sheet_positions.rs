//! sheet-positions.js (MW.298) — saved places for the views on a sheet: clean positions, the anchor point of a view's
//! drawing box, a position made from the current views, and the moves that put views on its slots. No DOM, no imports
//! (the JavaScript 0.14.0 `app/sheet-positions.js`).

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]

use serde_json::{Map, Value as J};

use crate::js::{self, num_str};

pub const ANCHORS: [&str; 3] = ["center", "top-left", "bottom-left"];
pub const MAX_POSITIONS: usize = 40;
pub const MAX_SLOTS: usize = 200;

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn r2(v: f64) -> f64 {
    js::round(v * 100.0) / 100.0
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn clean_name(v: &str) -> String {
    let mut out = String::new();
    for c in v.chars() {
        let u = c as u32;
        if u <= 0x1f || u == 0x7f {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect()
}
/// `num(v)`: Number(v) when finite, else 0.
fn num(v: Option<&J>) -> f64 {
    match v {
        None | Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(0.0),
        Some(J::String(s)) => {
            let x = js::str_num(s);
            if x.is_finite() { x } else { 0.0 }
        }
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => 0.0,
    }
}

fn valid_id(id: &str) -> bool {
    let rest = match id.strip_prefix("pos-") {
        Some(r) => r,
        None => return false,
    };
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

/// `cleanPositions(list)`: positions with a pos-<n> id, a name and a known anchor, at most 40; slots cut to 200.
pub fn clean_positions(list: &J) -> Vec<J> {
    let arr = match list.as_array() {
        Some(a) => a,
        None => return Vec::new(),
    };
    let mut out: Vec<J> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for p in arr.iter().take(MAX_POSITIONS * 2) {
        let name = clean_name(&sval(p.get("name")));
        let raw_id = sval(p.get("id"));
        let id: String = if raw_id.is_empty() { String::new() } else { raw_id.chars().take(30).collect() };
        if name.is_empty() || !valid_id(&id) || seen.contains(&id) {
            continue;
        }
        seen.insert(id.clone());
        let anchor = sval(p.get("anchor"));
        let anchor = if ANCHORS.contains(&anchor.as_str()) { anchor } else { "center".to_string() };
        let slots_src = p.get("slots").and_then(J::as_array).map(Vec::as_slice).unwrap_or(&[]);
        let slots: Vec<J> = slots_src
            .iter()
            .take(MAX_SLOTS)
            .map(|s| {
                let mut m = Map::new();
                m.insert("x".into(), jnum(r2(num(s.get("x")))));
                m.insert("y".into(), jnum(r2(num(s.get("y")))));
                J::Object(m)
            })
            .collect();
        let mut m = Map::new();
        m.insert("id".into(), jstr(&id));
        m.insert("name".into(), jstr(&name));
        m.insert("anchor".into(), jstr(&anchor));
        m.insert("slots".into(), J::Array(slots));
        out.push(J::Object(m));
        if out.len() >= MAX_POSITIONS {
            break;
        }
    }
    out
}

/// `areaOf([w, h], margin)`: the border's inside.
pub fn area_of(paper: [f64; 2], margin: f64) -> [f64; 4] {
    [margin, margin, paper[0] - margin, paper[1] - margin]
}

/// `anchorPoint(box, anchor)`: the point of a view's drawing box the anchor names.
pub fn anchor_point(box4: [f64; 4], anchor: &str) -> [f64; 2] {
    let [x0, y0, x1, y1] = box4;
    if anchor == "top-left" {
        [x0, y1]
    } else if anchor == "bottom-left" {
        [x0, y0]
    } else {
        [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
    }
}

#[derive(Clone)]
struct View {
    i: f64,
    box4: [f64; 4],
    locked: bool,
    raw: J,
}

fn placed(views: &[J]) -> Vec<View> {
    let mut list: Vec<View> = Vec::new();
    for v in views {
        let Some(arr) = v.get("box").and_then(J::as_array) else { continue };
        if arr.len() < 4 {
            continue;
        }
        let g = |k: usize| arr.get(k).and_then(J::as_f64).unwrap_or(0.0);
        let i = v.get("i").and_then(J::as_f64).unwrap_or(0.0);
        let locked = match v.get("locked") {
            Some(J::Bool(b)) => *b,
            Some(J::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
            Some(J::String(s)) => !s.is_empty(),
            _ => false,
        };
        list.push(View { i, box4: [g(0), g(1), g(2), g(3)], locked, raw: v.clone() });
    }
    list.sort_by(|a, b| js::num_cmp(a.i, b.i));
    list
}

fn slots_nums(slot: &J) -> (f64, f64) {
    (num(slot.get("x")), num(slot.get("y")))
}

/// `makePosition({ name, anchor, views, area, id })`: slots in drawing-area mm from the anchor of each view's box.
pub fn make_position(name: &str, anchor: &str, views: &[J], area: [f64; 4], id: Option<&str>) -> J {
    let a = if ANCHORS.contains(&anchor) { anchor } else { "center" };
    let list = placed(views);
    let slots: Vec<J> = list
        .iter()
        .take(MAX_SLOTS)
        .map(|v| {
            let [x, y] = anchor_point(v.box4, a);
            let mut m = Map::new();
            m.insert("x".into(), jnum(r2(x - area[0])));
            m.insert("y".into(), jnum(r2(y - area[1])));
            J::Object(m)
        })
        .collect();
    let mut m = Map::new();
    m.insert("id".into(), jstr(id.unwrap_or("")));
    m.insert("name".into(), jstr(&clean_name(name)));
    m.insert("anchor".into(), jstr(a));
    m.insert("slots".into(), J::Array(slots));
    J::Object(m)
}

/// `applyPosition(position, views, area)`: { moves: [{ i, dx, dy }], skipped, off: [i], kept }.
pub fn apply_position(position: &J, views: &[J], area: [f64; 4]) -> J {
    let list = placed(views);
    let eps = 0.01;
    let slots = position.get("slots").and_then(J::as_array).cloned().unwrap_or_default();
    let anchor = sval(position.get("anchor"));
    let mut moves: Vec<J> = Vec::new();
    let mut skipped = 0usize;
    let mut off: Vec<J> = Vec::new();
    let mut kept = 0usize;
    for (n, v) in list.iter().enumerate() {
        let Some(slot) = slots.get(n) else {
            kept += 1;
            continue;
        };
        if v.locked {
            skipped += 1;
            continue;
        }
        let (sx, sy) = slots_nums(slot);
        let [ax, ay] = anchor_point(v.box4, &anchor);
        let dx = area[0] + sx - ax;
        let dy = area[1] + sy - ay;
        let _ = &v.raw;
        let mut m = Map::new();
        m.insert("i".into(), jnum(v.i));
        m.insert("dx".into(), jnum(r2(dx)));
        m.insert("dy".into(), jnum(r2(dy)));
        moves.push(J::Object(m));
        let b = [v.box4[0] + dx, v.box4[1] + dy, v.box4[2] + dx, v.box4[3] + dy];
        if b[0] < area[0] - eps || b[1] < area[1] - eps || b[2] > area[2] + eps || b[3] > area[3] + eps {
            off.push(jnum(v.i));
        }
    }
    let mut m = Map::new();
    m.insert("moves".into(), J::Array(moves));
    m.insert("skipped".into(), jnum(skipped as f64));
    m.insert("off".into(), J::Array(off));
    m.insert("kept".into(), jnum(kept as f64));
    J::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }

    #[test]
    fn sheet_positions_clean_make_and_apply_match_the_js_oracle() {
        let o = j(include_str!("doc_sheet_notes_oracle.json"));
        assert_eq!(json!([MAX_POSITIONS, ANCHORS, MAX_POSITIONS, MAX_SLOTS]), o["limits"]);
        let mut pos_in = j(
            r##"[{"id":"pos-1","name":" Plan  left ","anchor":"top-left","slots":[{"x":10.123,"y":20.456},{"x":30,"y":40}]},{"id":"pos-2","name":"Center","anchor":"evil","slots":[{"x":1,"y":2}]},{"id":"bad","name":"Bad id","slots":[]},{"id":"pos-1","name":"Dup","slots":[]},{"id":"pos-3","name":"","slots":[]}]"##,
        );
        if let Some(arr) = pos_in.as_array_mut() {
            arr.push(json!({"id": "pos-4", "name": "Bottom", "anchor": "bottom-left", "slots": (0..205).map(|i| json!({"x": i, "y": -i})).collect::<Vec<_>>()}));
        }
        assert_eq!(J::Array(clean_positions(&pos_in)), o["cleanPositions"]);
        let big = json!([{"id": "pos-4", "name": "Bottom", "anchor": "bottom-left", "slots": (0..205).map(|i| json!({"x": i, "y": -i})).collect::<Vec<_>>()}]);
        let cleaned_big = clean_positions(&big);
        let bottom = &cleaned_big[0];
        assert_eq!(bottom["slots"].as_array().map(Vec::len), Some(MAX_SLOTS));
        assert_eq!(bottom["slots"][0]["y"], json!(0));

        let a1 = area_of([420.0, 297.0], 10.0);
        let a2 = area_of([420.0, 297.0], 5.0);
        assert_eq!(json!([J::Array(a1.iter().map(|x| jnum(*x)).collect()), J::Array(a2.iter().map(|x| jnum(*x)).collect())]), o["area"]);
        let box4 = [10.0, 20.0, 110.0, 220.0];
        let anchors = ["center", "top-left", "bottom-left", "weird"].map(|a| {
            let p = anchor_point(box4, a);
            J::Array(vec![jnum(p[0]), jnum(p[1])])
        });
        assert_eq!(J::Array(anchors.to_vec()), o["anchor"]);

        let views = j(
            r#"[{"i":2,"box":[100,100,200,250]},{"i":0,"box":[10,10,60,60],"locked":true},{"i":1,"box":[300,200,400,300]},{"i":3},{"i":4,"box":[0,0,5,5]}]"#,
        );
        let va = views.as_array().cloned().unwrap_or_default();
        let made = make_position("My Pos", "top-left", &va, [5.0, 5.0, 415.0, 292.0], Some("pos-7"));
        assert_eq!(made, o["make"]);
        let auto = make_position("No Id", "center", &va, [0.0, 0.0, 420.0, 297.0], None);
        assert_eq!(auto, o["makeAuto"]);

        let pos = json!({"id": "pos-1", "name": "P", "anchor": "center", "slots": [{"x": 50, "y": 60}, {"x": 100, "y": 100}]});
        assert_eq!(apply_position(&pos, &va, [5.0, 5.0, 415.0, 292.0]), o["apply"]);
        let pos_top = json!({"id": "pos-2", "name": "P", "anchor": "top-left", "slots": [{"x": 10, "y": 10}, {"x": 20, "y": 20}, {"x": 30, "y": 30}, {"x": 40, "y": 40}]});
        assert_eq!(apply_position(&pos_top, &va, [5.0, 5.0, 415.0, 292.0]), o["applyTop"]);
        let empty = json!({"anchor": "center", "slots": []});
        assert_eq!(apply_position(&empty, &va, [0.0, 0.0, 100.0, 100.0]), o["applyEmpty"]);
    }
}

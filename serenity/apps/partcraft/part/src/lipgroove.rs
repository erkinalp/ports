//! lipgroove.js — 0.14 MW.148: the Lip and groove feature's data. The solids are built in `lipgroove-mesh.js`.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use crate::readers as rd;
use serde_json::Value;

pub const LIP_MODES: [&str; 2] = ["lip", "groove"];
pub const LIP_SIDES: [&str; 3] = ["inner", "outer", "middle"];
pub const MAX_TAPER: f64 = 10.0;
/// A groove leaves at least this much wall on each side that has wall (mm).
pub const MIN_WALL_LEFT: f64 = 0.4;
/// What Copy sizes carries from one half to the other.
pub const SIZE_KEYS: [&str; 6] = ["side", "width", "height", "gap", "taper", "chamfer"];
pub const LIPGROOVE_BASE: (&str, &str) = ("lipgroove", "LipGroove");
pub const LIPGROOVE_ICONS: (&str, &str) = ("lipgroove", "front");
/// `BOXLID_FITS` (boxlid.js) is the same fit table.
pub const LIP_FITS: [(&str, f64); 3] = [("tight", 0.1), ("normal", 0.2), ("loose", 0.4)];

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}
fn r4(v: f64) -> f64 {
    js::fixed_num(v, 4)
}
fn nv(f: &Value, k: &str) -> f64 {
    jv::as_num(f.get(k)).unwrap_or(f64::NAN)
}

/// `LIPGROOVE_DEFAULTS.lipgroove()`.
pub fn lipgroove_default_pairs() -> Vec<(&'static str, Value)> {
    vec![
        ("faces", Value::Array(vec![])),
        ("mode", "lip".into()),
        ("side", "inner".into()),
        ("width", jv::num(1.2)),
        ("height", jv::num(1.5)),
        ("gap", jv::num(0.2)),
        ("taper", jv::num(0.0)),
        ("chamfer", jv::num(0.0)),
    ]
}
pub fn lipgroove_defaults() -> Value {
    let mut o = jv::obj(vec![]);
    for (k, val) in lipgroove_default_pairs() {
        jv::set(&mut o, k, val);
    }
    o
}

/// `lipgrooveProblem(f)`: `[message key, values]` or None.
pub fn lipgroove_problem(f: &Value) -> Option<Value> {
    let arr = |k: &str| Value::Array(vec![Value::from(k)]);
    if !LIP_MODES.contains(&jv::s(f, "mode")) {
        return Some(arr("lipgroove.err.mode"));
    }
    if !LIP_SIDES.contains(&jv::s(f, "side")) {
        return Some(arr("lipgroove.err.side"));
    }
    if !(fin(f.get("width"), 1e-6, 1e5) && fin(f.get("height"), 1e-6, 1e5)) {
        return Some(arr("lipgroove.err.positive"));
    }
    if !fin(f.get("gap"), 0.0, 100.0) {
        return Some(arr("lipgroove.err.gap"));
    }
    if !fin(f.get("taper"), 0.0, MAX_TAPER) {
        return Some(Value::Array(vec![Value::from("lipgroove.err.taper"), jv::obj(vec![("max", jv::num(MAX_TAPER))])]));
    }
    if !fin(f.get("chamfer"), 0.0, 1e5) {
        return Some(arr("lipgroove.err.chamfer_neg"));
    }
    let w = nv(f, "width");
    let h = nv(f, "height");
    let gap = nv(f, "gap");
    let taper = nv(f, "taper");
    let chamfer = nv(f, "chamfer");
    let th = js::tan(taper * std::f64::consts::PI / 180.0);
    if jv::s(f, "mode") == "lip" {
        if chamfer >= h {
            return Some(Value::Array(vec![Value::from("lipgroove.err.chamfer"), jv::obj(vec![("max", jv::num(r4(h)))])]));
        }
        if !(w - 2.0 * (h * th + chamfer) > 1e-6) {
            return Some(arr("lipgroove.err.tip"));
        }
    } else {
        let d = h + gap;
        if !(w + 2.0 * gap - 2.0 * d * th > 1e-6) {
            return Some(arr("lipgroove.err.tip"));
        }
    }
    None
}

/// `cutSizes(f)`: `{ width, depth }` for a groove (a lip's are the typed ones).
pub fn cut_sizes(f: &Value) -> Value {
    let width = nv(f, "width");
    let height = nv(f, "height");
    let gap = nv(f, "gap");
    jv::obj(vec![("width", jv::num(width + 2.0 * gap)), ("depth", jv::num(height + gap))])
}

/// `wallBeside(f, rim)`: `{ inside, outside }` in mm (null = nothing left on that side).
pub fn wall_beside(f: &Value, rim_wall: f64) -> Value {
    let w = rim_wall;
    let width = nv(f, "width");
    let over = if jv::s(f, "mode") == "groove" { nv(f, "gap") } else { 0.0 };
    match jv::s(f, "side") {
        "inner" => jv::obj(vec![("inside", Value::Null), ("outside", jv::num(w - width - over))]),
        "outer" => jv::obj(vec![("inside", jv::num(w - width - over)), ("outside", Value::Null)]),
        _ => {
            let each = (w - width) / 2.0 - over;
            jv::obj(vec![("inside", jv::num(each)), ("outside", jv::num(each))])
        }
    }
}

/// `sizesOf(f)`: the six sizes Copy sizes carries, in `SIZE_KEYS` order.
pub fn sizes_of(f: &Value) -> Value {
    let mut o = jv::obj(vec![]);
    for k in SIZE_KEYS {
        if let Some(val) = f.get(k) {
            jv::set(&mut o, k, val.clone());
        }
    }
    o
}

/// `goodSizes(s)`: are these (untrusted) sizes usable?
pub fn good_sizes(s: Option<&Value>) -> bool {
    let Some(s) = s.filter(|v| jv::truthy(Some(v)) && v.is_object()) else { return false };
    LIP_SIDES.contains(&jv::s(s, "side"))
        && fin(s.get("width"), 1e-6, 1e5)
        && fin(s.get("height"), 1e-6, 1e5)
        && fin(s.get("gap"), 0.0, 100.0)
        && fin(s.get("taper"), 0.0, MAX_TAPER)
        && fin(s.get("chamfer"), 0.0, 1e5)
}

/// `readLipgroove(f, g, c)`: one Lip and groove from untrusted file data.
pub fn read_lipgroove(f: &Value, g: &mut Value, c: &rd::Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let need = |ok: bool, key: &str| if ok { Ok(()) } else { Err(t(key, &[("name", F::S(gname.clone()))])) };
    let faces = f.get("faces").and_then(Value::as_array);
    need(faces.is_some_and(|a| a.len() == 1), "lipgroove.file.bad.rim")?;
    let mut out: Vec<Value> = Vec::new();
    for r in jv::arr(f.get("faces")) {
        let ok_name = r.get("name").is_some_and(|n| rd::good_name(Some(n)))
            && re::name_features(jv::as_str(r.get("name")).unwrap_or("")).iter().all(|x| c.ids.contains(x));
        need(ok_name, "model.file.bad.a_face_reference")?;
        let at_ok = r.get("at").is_none()
            || r.get("at")
                .is_some_and(|a| jv::as_arr(Some(a)).is_some_and(|arr| arr.len() == 3 && arr.iter().all(|x| fin(Some(x), -1e9, 1e9))));
        need(at_ok, "model.file.bad.a_face_position")?;
        let mut o = jv::obj(vec![("name", r.get("name").cloned().unwrap_or(Value::Null))]);
        if let Some(at) = r.get("at").filter(|a| jv::truthy(Some(a))) {
            jv::set(&mut o, "at", Value::Array(jv::arr(Some(at)).to_vec()));
        }
        out.push(o);
    }
    jv::set(g, "faces", Value::Array(out));
    let sizes_ok = LIP_MODES.contains(&jv::s(f, "mode")) && good_sizes(Some(f));
    need(sizes_ok, "lipgroove.file.bad.size")?;
    jv::set(g, "mode", f.get("mode").cloned().unwrap_or(Value::Null));
    for k in SIZE_KEYS {
        if let Some(val) = f.get(k) {
            jv::set(g, k, val.clone());
        }
    }
    Ok(())
}

/// `usesLipgroove(part)`.
pub fn uses_lipgroove(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "lipgroove")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::{depends_on, feature_label, features, read_part};
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }
    fn check(bad: &mut Vec<String>, name: &str, v: &Value, want: &str) {
        let got = fnv(&jv::stringify(v));
        if got != want {
            bad.push(format!("{name}: {got} != {want}"));
        }
    }
    fn ld(extra: Value) -> Value {
        let mut o = lipgroove_defaults();
        if let Some(m) = extra.as_object() {
            for (k, val) in m {
                jv::set(&mut o, k, val.clone());
            }
        }
        o
    }
    fn merged(base: &Value, pairs: Vec<(&str, Value)>) -> Value {
        let mut o = base.clone();
        for (k, v) in pairs {
            jv::set(&mut o, k, v);
        }
        o
    }
    fn sk() -> Value {
        json!({"id": "f1", "type": "sketch", "name": "Sketch1", "plane": {"kind": "base", "name": "front"}, "sketch": crate::sketch::new_sketch()})
    }
    fn read_part_of(feat: Value) -> Value {
        let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk(), feat]});
        match read_part(&raw) {
            Ok(p) => p,
            Err(e) => json!({"error": e}),
        }
    }
    fn read_feat(feat: Value) -> Value {
        let r = read_part_of(feat);
        if r.get("error").is_some() { r } else { features(&r).get(1).cloned().unwrap_or(Value::Null) }
    }

    #[test]
    fn lipgroove_matches_the_js_under_node() {
        // the hashes of `node tests/asm_part_lipgroove_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let fits = jv::obj(LIP_FITS.iter().map(|(k, v)| (*k, jv::num(*v))).collect());
        check(
            &mut bad,
            "consts",
            &json!({
                "MODES": LIP_MODES, "SIDES": LIP_SIDES, "FITS": fits, "MAX_TAPER": MAX_TAPER, "MIN_WALL_LEFT": MIN_WALL_LEFT,
                "SIZE_KEYS": SIZE_KEYS, "BASE": {"lipgroove": LIPGROOVE_BASE.1}, "ICONS": {"lipgroove": LIPGROOVE_ICONS.1},
                "DEFAULTS": lipgroove_defaults(), "LABEL": feature_label("lipgroove")
            }),
            "17c5e82377ea3b2f",
        );
        let probs: Vec<Value> = [
            ld(json!({})),
            ld(json!({"mode": "x"})),
            ld(json!({"side": "x"})),
            ld(json!({"width": 0})),
            ld(json!({"height": 0})),
            ld(json!({"width": 100001.0})),
            ld(json!({"gap": -1})),
            ld(json!({"gap": 100.1})),
            ld(json!({"taper": -1})),
            ld(json!({"taper": 10.1})),
            ld(json!({"chamfer": -0.1})),
            ld(json!({"chamfer": 1.5, "height": 1.5})),
            ld(json!({"chamfer": 2, "height": 1.5})),
            ld(json!({"width": 0.5, "height": 1.5, "taper": 10, "chamfer": 0.2})),
            ld(json!({"mode": "groove", "width": 0.5, "height": 1.5, "gap": 0.2, "taper": 10})),
            ld(json!({"mode": "groove", "width": 1, "height": 1, "gap": 0.5, "taper": 0})),
            ld(json!({"mode": "groove", "width": 2, "side": "middle", "height": 2, "gap": 0.2})),
            ld(json!({"mode": "lip", "width": 1.23456789, "height": 1.23456789, "chamfer": 1.23456789})),
            ld(json!({"mode": "groove", "width": 0.4, "height": 0.1, "gap": 0.1, "taper": 5})),
            ld(json!({"side": "outer", "mode": "groove", "taper": 10, "width": 1, "height": 3, "gap": 1})),
        ]
        .into_iter()
        .map(|f| lipgroove_problem(&f).unwrap_or(Value::Null))
        .collect();
        check(&mut bad, "problems", &Value::Array(probs), "6dd1e1f7555754bc");
        let cs = json!([
            cut_sizes(&ld(json!({}))),
            cut_sizes(&ld(json!({"width": 2, "height": 3, "gap": 0.5}))),
            cut_sizes(&ld(json!({"mode": "groove", "width": 1.2, "height": 1.5, "gap": 0.2})))
        ]);
        check(&mut bad, "cutSizes", &cs, "c3df77e39ab654b5");
        let walls = json!([
            wall_beside(&ld(json!({"side": "inner", "width": 1.2})), 3.0),
            wall_beside(&ld(json!({"side": "outer", "width": 1.2})), 3.0),
            wall_beside(&ld(json!({"side": "middle", "width": 1.2})), 3.0),
            wall_beside(&ld(json!({"side": "inner", "width": 1.2, "mode": "groove", "gap": 0.2})), 3.0),
            wall_beside(&ld(json!({"side": "inner", "width": 0.4, "mode": "groove", "gap": 0.2})), 2.0),
            wall_beside(&ld(json!({"side": "outer", "width": 0.4, "mode": "lip", "gap": 0.5})), 2.0),
            wall_beside(&ld(json!({"side": "middle", "width": 0.4, "mode": "groove", "gap": 0.2})), 2.0),
        ]);
        check(&mut bad, "wall", &walls, "1b09774390eebbdf");
        let sizes = json!([
            sizes_of(&ld(json!({}))),
            sizes_of(&ld(json!({"side": "outer", "width": 2, "height": 3, "gap": 0.3, "taper": 4, "chamfer": 0.1})))
        ]);
        check(&mut bad, "sizes", &sizes, "1e3654a080d2addc");
        let goods: Vec<Value> = [
            Value::Null,
            json!({}),
            ld(json!({})),
            ld(json!({"side": "x"})),
            ld(json!({"width": 0})),
            ld(json!({"gap": -1})),
            ld(json!({"taper": 11})),
            ld(json!({"chamfer": -1})),
            ld(json!({"side": "outer", "width": 2, "height": 3, "gap": 0.3, "taper": 4, "chamfer": 0.1})),
        ]
        .into_iter()
        .map(|s| good_sizes(Some(&s)).into())
        .collect();
        check(&mut bad, "good", &Value::Array(goods), "f6f6b4715152206a");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn lipgroove_reader_matches_the_js_under_node() {
        let mut bad: Vec<String> = Vec::new();
        let f = "f1.face:top";
        let lbase = json!({"id": "f2", "type": "lipgroove", "name": "LipGroove1", "faces": [{"name": f}]});
        let cases: Vec<Value> = vec![
            lbase.clone(),
            merged(
                &lbase,
                vec![
                    ("mode", "groove".into()),
                    ("side", "outer".into()),
                    ("width", jv::num(2.0)),
                    ("height", jv::num(3.0)),
                    ("gap", jv::num(0.3)),
                    ("taper", jv::num(4.0)),
                    ("chamfer", jv::num(0.1)),
                ],
            ),
            merged(
                &lbase,
                vec![
                    ("side", "middle".into()),
                    ("width", jv::num(0.5)),
                    ("height", jv::num(1.0)),
                    ("gap", jv::num(0.0)),
                    ("taper", jv::num(0.0)),
                    ("chamfer", jv::num(0.0)),
                ],
            ),
            merged(&lbase, vec![("faces", json!([{"name": f, "at": [1, 2, 3]}]))]),
            merged(&lbase, vec![("faces", json!([{"name": f, "at": [0, 0, 0]}]))]),
            merged(&lbase, vec![("faces", json!([]))]),
            merged(&lbase, vec![("faces", json!([{"name": f}, {"name": f}]))]),
            merged(&lbase, vec![("faces", json!([{"name": "x"}]))]),
            merged(&lbase, vec![("faces", json!([null]))]),
            merged(&lbase, vec![("faces", json!([{"name": f, "at": [1, 2]}]))]),
            merged(&lbase, vec![("faces", json!([{"name": f, "at": null}]))]),
            merged(&lbase, vec![("faces", json!([{"name": f, "at": [1000000001.0, 0, 0]}]))]),
            merged(&lbase, vec![("faces", "x".into())]),
            merged(&lbase, vec![("faces", json!([{"name": f, "at": [1, 2, 3], "extra": 1}]))]),
            merged(&lbase, vec![("mode", "x".into())]),
            merged(&lbase, vec![("side", "x".into())]),
            merged(&lbase, vec![("width", jv::num(0.0))]),
            merged(&lbase, vec![("height", jv::num(0.0))]),
            merged(&lbase, vec![("gap", jv::num(-1.0))]),
            merged(&lbase, vec![("taper", jv::num(11.0))]),
            merged(&lbase, vec![("chamfer", jv::num(-1.0))]),
            merged(&lbase, vec![("mode", "x".into()), ("width", jv::num(0.0))]),
            merged(&lbase, vec![("width", jv::num(0.0)), ("side", "x".into())]),
        ];
        let rr: Vec<Value> = cases.into_iter().map(read_feat).collect();
        check(&mut bad, "read", &Value::Array(rr), "24ef1189aba60dd0");
        check(
            &mut bad,
            "uses",
            &json!([uses_lipgroove(&json!({"features": [lbase]})), uses_lipgroove(&json!({"features": []}))]),
            "c5ebd42cb61edce8",
        );
        let lfull = merged(
            &lipgroove_defaults(),
            vec![("id", "f2".into()), ("type", "lipgroove".into()), ("name", "LipGroove1".into()), ("faces", json!([{"name": f}]))],
        );
        let p = read_part_of(lfull);
        check(&mut bad, "deps", &json!(depends_on(features(&p).get(1).unwrap_or(&Value::Null))), "6cc63ce74ebe036c");
        assert!(bad.is_empty(), "{bad:?}");
    }
}

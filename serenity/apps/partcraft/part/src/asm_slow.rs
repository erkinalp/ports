//! asm-slow.js — 0.13 MW.119: "What makes it slow?" for an assembly (DOM-free): a report over the numbers the app
//! already holds — the build time of each part, the triangles once the copies are counted, and the time the joints
//! took to place — the fixed advice rules, the plain text table and the CSV. Nothing in the assembly is changed.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::HashMap;

/// The thresholds of the advice rules (also in the help topic).
pub const TRIS_SHARE: f64 = 0.30;
pub const COPIES_MANY: usize = 10;
pub const BUILD_SHARE: f64 = 0.40;
pub const BUILD_MS: f64 = 200.0;
pub const LOOSE_COPIES: usize = 20;
pub const LIGHT_TRIS: f64 = 200000.0;
pub const HEAVY_ROWS: usize = 3;
pub const MAX_TABLE_ROWS: usize = 300;
/// Feature types that put detail into a part (read from `part.features[].type`).
pub const DETAIL_TYPES: [&str; 6] = ["fillet", "chamfer", "thread", "lpattern", "cpattern", "pathpattern"];

fn field<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    v.and_then(|x| x.get(k))
}

/// `p.part?.features || []`.
fn features_of<'a>(p: &'a Value) -> &'a [Value] {
    match field(field(Some(p), "part"), "features") {
        Some(Value::Array(a)) => a.as_slice(),
        _ => &[],
    }
}

/// Triangles of one build: the count the kernel recorded, else the mesh, else null.
pub fn tris_of(b: Option<&Value>) -> Option<f64> {
    let b = b.filter(|x| jv::truthy(Some(x)))?;
    if let Some(s) = jv::finite(field(field(Some(b), "stats"), "tris")) {
        return Some(s);
    }
    let idx = field(field(Some(b), "mesh"), "indices")?;
    let n = match idx {
        Value::Array(a) => a.len() as f64,
        Value::String(s) => js::len16(s) as f64,
        Value::Object(o) => match o.get("length").and_then(|v| jv::as_num(Some(v))) {
            Some(x) if x.is_finite() => x,
            _ => return None,
        },
        _ => return None,
    };
    if n.is_finite() { Some((n / 3.0).floor()) } else { None }
}

/// A share as a percent with one place (0.4321 → 43.2).
pub fn pct(s: f64) -> f64 {
    js::round(s * 1000.0) / 10.0
}

fn ms1(v: f64) -> f64 {
    js::round(v * 10.0) / 10.0
}

fn share(v: Option<f64>, total: Option<f64>) -> Option<f64> {
    let (Some(v), Some(t)) = (v, total) else { return None };
    if !(t > 0.0) {
        return None;
    }
    Some(v / t)
}

/// A JS Set key (`SameValueZero`): missing is distinct from null, numbers by value.
#[derive(Clone)]
enum Key {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Other,
}

fn key_of(v: Option<&Value>) -> Key {
    match v {
        None => Key::Undef,
        Some(Value::Null) => Key::Null,
        Some(Value::Bool(b)) => Key::Bool(*b),
        Some(Value::Number(n)) => Key::Num(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) => Key::Str(s.clone()),
        Some(_) => Key::Other,
    }
}

fn key_eq(a: &Key, b: &Key) -> bool {
    match (a, b) {
        (Key::Undef, Key::Undef) | (Key::Null, Key::Null) | (Key::Other, Key::Other) => true,
        (Key::Bool(x), Key::Bool(y)) => x == y,
        (Key::Num(x), Key::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
        (Key::Str(x), Key::Str(y)) => x == y,
        _ => false,
    }
}

/// The JS `localeCompare` of default-locale part names: base letters case-insensitively first, then lowercase
/// before uppercase ("a" < "A"); the remaining ICU weights are left in code-unit order.
fn locale_compare(a: &str, b: &str) -> Ordering {
    let la = a.to_lowercase();
    let lb = b.to_lowercase();
    la.cmp(&lb).then_with(|| a.cmp(b).reverse())
}

struct Row {
    id: String,
    name: Value,
    features: usize,
    build_ms: Option<f64>,
    tris_each: Option<f64>,
    copies: usize,
    tris_all: Option<f64>,
    imported: bool,
    share_build: Option<f64>,
    share_tris: Option<f64>,
    heavy: bool,
}

impl Row {
    /// The figure rows are sorted by and heavy is decided on.
    fn weight(&self) -> f64 {
        js::max(self.share_build.unwrap_or(0.0), self.share_tris.unwrap_or(0.0))
    }
    fn json(&self) -> Value {
        let o = |x: Option<f64>| x.map(jv::num).unwrap_or(Value::Null);
        jv::obj(vec![
            ("id", self.id.as_str().into()),
            ("name", self.name.clone()),
            ("features", jv::unum(self.features)),
            ("buildMs", o(self.build_ms)),
            ("trisEach", o(self.tris_each)),
            ("copies", jv::unum(self.copies)),
            ("trisAll", o(self.tris_all)),
            ("imported", self.imported.into()),
            ("shareBuild", o(self.share_build)),
            ("shareTris", o(self.share_tris)),
            ("heavy", self.heavy.into()),
        ])
    }
}

/// `slowReport(asm, builds, { placeMs, lightweight, problems })` → `{ rows, totals, advice }`.
pub fn slow_report(asm: &Value, builds: &HashMap<String, Value>, opts: Option<&Value>) -> Value {
    let parts = asm.get("parts").and_then(Value::as_object);
    let insts = jv::arr(asm.get("instances"));
    let pats = jv::arr(asm.get("patterns"));
    // an instance in a pattern: its source or one of its copies
    let mut held: Vec<Key> = Vec::new();
    for p in pats {
        held.push(key_of(p.get("source")));
        for c in jv::arr(p.get("copies")) {
            held.push(key_of(Some(c)));
        }
    }
    let is_held = |v: Option<&Value>| held.iter().any(|k| key_eq(k, &key_of(v)));
    let mut rows: Vec<Row> = Vec::new();
    let mut loose: HashMap<String, bool> = HashMap::new();
    if let Some(parts) = parts {
        for (id, p) in parts {
            let mine: Vec<&Value> = insts.iter().filter(|i| i.get("part").and_then(Value::as_str) == Some(id.as_str())).collect();
            let b = builds.get(id).filter(|x| jv::truthy(Some(x)));
            let feats = features_of(p);
            let each = tris_of(b);
            let ms = b.and_then(|x| jv::finite(x.get("ms")));
            let name = p.get("name").filter(|n| jv::truthy(Some(n))).cloned().unwrap_or_else(|| Value::String(id.clone()));
            let copies = mine.len();
            let loose_here = !mine.is_empty() && !mine.iter().any(|i| jv::truthy(i.get("pat")) || is_held(i.get("id")));
            loose.insert(id.clone(), loose_here);
            rows.push(Row {
                id: id.clone(),
                name,
                features: feats.len(),
                build_ms: ms,
                tris_each: each,
                copies,
                tris_all: each.map(|e| e * copies as f64),
                imported: feats.iter().any(|f| f.get("type").and_then(Value::as_str) == Some("import")),
                share_build: None,
                share_tris: None,
                heavy: false,
            });
        }
    }
    let total_tris =
        if rows.iter().any(|r| r.tris_all.is_some()) { Some(rows.iter().filter_map(|r| r.tris_all).fold(0.0, |s, v| s + v)) } else { None };
    let total_build =
        if rows.iter().any(|r| r.build_ms.is_some()) { Some(rows.iter().filter_map(|r| r.build_ms).fold(0.0, |s, v| s + v)) } else { None };
    for r in &mut rows {
        r.share_build = share(r.build_ms, total_build);
        r.share_tris = share(r.tris_all, total_tris);
    }
    rows.sort_by(|a, b| {
        let d = b.weight() - a.weight();
        if d > 0.0 {
            Ordering::Greater
        } else if d < 0.0 {
            Ordering::Less
        } else {
            locale_compare(&js::string_of(Some(&a.name)), &js::string_of(Some(&b.name)))
        }
    });
    for r in rows.iter_mut().take(HEAVY_ROWS) {
        r.heavy = true;
    }
    let place_ms = opts.and_then(|o| jv::finite(o.get("placeMs")));
    let totals = jv::obj(vec![
        ("parts", jv::unum(rows.len())),
        ("copies", jv::unum(insts.len())),
        ("triangles", total_tris.map(jv::num).unwrap_or(Value::Null)),
        ("buildMs", total_build.map(jv::num).unwrap_or(Value::Null)),
        ("placeMs", place_ms.map(jv::num).unwrap_or(Value::Null)),
    ]);

    let mut advice: Vec<Value> = Vec::new();
    for r in &rows {
        if let Some(st) = r.share_tris
            && st > TRIS_SHARE
            && r.copies > COPIES_MANY
        {
            advice.push(jv::obj(vec![
                ("code", "many-tris-many-copies".into()),
                ("part", r.id.as_str().into()),
                ("values", jv::obj(vec![("name", r.name.clone()), ("pct", jv::num(pct(st))), ("copies", jv::unum(r.copies))])),
            ]));
        }
        if let Some(sb) = r.share_build
            && sb > BUILD_SHARE
            && let Some(bm) = r.build_ms
            && bm > BUILD_MS
        {
            advice.push(jv::obj(vec![
                ("code", "slow-build".into()),
                ("part", r.id.as_str().into()),
                ("values", jv::obj(vec![("name", r.name.clone()), ("pct", jv::num(pct(sb))), ("ms", jv::num(js::round(bm)))])),
            ]));
        }
        if r.copies > COPIES_MANY {
            let feats = parts.and_then(|p| p.get(r.id.as_str())).map(features_of).unwrap_or(&[]);
            let mut kinds: Vec<&str> = Vec::new();
            for f in feats {
                if let Some(t) = f.get("type").and_then(Value::as_str)
                    && DETAIL_TYPES.contains(&t)
                    && !kinds.contains(&t)
                {
                    kinds.push(t);
                }
            }
            if !kinds.is_empty() {
                advice.push(jv::obj(vec![
                    ("code", "detail-in-copies".into()),
                    ("part", r.id.as_str().into()),
                    ("values", jv::obj(vec![("name", r.name.clone()), ("copies", jv::unum(r.copies)), ("kinds", kinds.join(", ").into())])),
                ]));
            }
        }
        if r.copies > LOOSE_COPIES && loose.get(r.id.as_str()).copied().unwrap_or(false) {
            advice.push(jv::obj(vec![
                ("code", "loose-copies".into()),
                ("part", r.id.as_str().into()),
                ("values", jv::obj(vec![("name", r.name.clone()), ("copies", jv::unum(r.copies))])),
            ]));
        }
    }
    let open = match opts.and_then(|o| o.get("problems")) {
        Some(Value::Array(a)) => a.iter().filter(|x| jv::truthy(Some(x)) && !jv::truthy(x.get("free"))).count(),
        _ => 0,
    };
    if open > 0 {
        advice.push(jv::obj(vec![("code", "joints-open".into()), ("values", jv::obj(vec![("n", jv::unum(open))]))]));
    }
    let lightweight = opts.and_then(|o| o.get("lightweight")).is_some_and(|v| jv::truthy(Some(v)));
    if let Some(t) = total_tris
        && t > LIGHT_TRIS
        && !lightweight
    {
        advice.push(jv::obj(vec![("code", "lightweight-off".into()), ("values", jv::obj(vec![("tris", jv::num(t))]))]));
    }
    if advice.is_empty() {
        advice.push(jv::obj(vec![("code", "nothing".into()), ("values", jv::obj(vec![]))]));
    }
    jv::obj(vec![("rows", Value::Array(rows.iter().map(Row::json).collect())), ("totals", totals), ("advice", Value::Array(advice))])
}

/// `table(report, words)`: the text of the table — the heading row, one row per part, the totals row. Numbers are
/// plain (no thousands marks) so Copy and CSV read back.
pub fn table(report: &Value, words: &Value) -> Vec<Vec<Value>> {
    let dash = match words.get("dash") {
        None | Some(Value::Null) => Value::String("-".into()),
        Some(v) => v.clone(),
    };
    let text = |v: Option<&Value>| match v {
        None | Some(Value::Null) => dash.clone(),
        Some(x) => Value::String(js::string_of(Some(x))),
    };
    let ms_text = |v: Option<&Value>| match v {
        None | Some(Value::Null) => dash.clone(),
        Some(x) => Value::String(js::num_str(ms1(jv::as_num(Some(x)).unwrap_or(f64::NAN)))),
    };
    let mut out: Vec<Vec<Value>> = Vec::new();
    out.push(jv::arr(words.get("head")).to_vec());
    for r in jv::arr(report.get("rows")) {
        let no_share = matches!(r.get("shareBuild"), Some(Value::Null)) && matches!(r.get("shareTris"), Some(Value::Null));
        let share_cell = if no_share {
            dash.clone()
        } else {
            let part = |k: &str| match r.get(k) {
                None | Some(Value::Null) => 0.0,
                Some(x) => jv::as_num(Some(x)).unwrap_or(f64::NAN),
            };
            Value::String(format!("{} %", js::num_str(pct(js::max(part("shareBuild"), part("shareTris"))))))
        };
        out.push(vec![
            r.get("name").cloned().unwrap_or(Value::Null),
            Value::String(js::string_of(r.get("features"))),
            ms_text(r.get("buildMs")),
            text(r.get("trisEach")),
            Value::String(js::string_of(r.get("copies"))),
            text(r.get("trisAll")),
            share_cell,
        ]);
    }
    let t = report.get("totals");
    let tf = |k: &str| t.and_then(|t| t.get(k));
    out.push(vec![
        words.get("total").cloned().unwrap_or(Value::Null),
        Value::String(String::new()),
        ms_text(tf("buildMs")),
        Value::String(String::new()),
        Value::String(js::string_of(tf("copies"))),
        text(tf("triangles")),
        Value::String(String::new()),
    ]);
    out
}

fn quote(s: &str) -> String {
    if s.chars().any(|c| matches!(c, '"' | ',' | '\n' | '\r')) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

/// `csv(report, words)`: the table quoted and joined by commas, each line ended with "\n".
pub fn csv(report: &Value, words: &Value) -> String {
    let rows: Vec<String> = table(report, words)
        .iter()
        .map(|r| {
            r.iter()
                .map(|c| {
                    // Array.prototype.join writes null / undefined cells as ""
                    let s = match c {
                        Value::Null => String::new(),
                        _ => js::string_of(Some(c)),
                    };
                    quote(&s)
                })
                .collect::<Vec<String>>()
                .join(",")
        })
        .collect();
    format!("{}\n", rows.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    fn feat(ty: &str, id: &str) -> Value {
        jv::obj(vec![("id", id.into()), ("type", ty.into()), ("name", ty.into())])
    }

    fn part(name: &str, features: Vec<Value>) -> Value {
        jv::obj(vec![("name", name.into()), ("part", jv::obj(vec![("name", name.into()), ("features", Value::Array(features))]))])
    }

    fn fixture() -> Value {
        let parts = jv::obj(vec![
            ("p1", part("Heavy Part", vec![feat("fillet", "f1"), feat("sketch", "f2")])),
            ("p2", part("a", vec![feat("import", "f3")])),
            ("p3", part("No build", vec![])),
            ("p4", part("A", vec![feat("thread", "f4")])),
            ("p5", part("B", vec![feat("cpattern", "f5"), feat("chamfer", "f6")])),
            ("p6", part("B", vec![])),
        ]);
        let mut insts: Vec<Value> = Vec::new();
        for n in 1..=12 {
            insts.push(jv::obj(vec![("id", format!("i{n}").into()), ("part", "p1".into())]));
        }
        insts.push(jv::obj(vec![("id", "i20".into()), ("part", "p2".into())]));
        insts.push(jv::obj(vec![("id", "i21".into()), ("part", "p2".into())]));
        for n in 30..=54 {
            insts.push(jv::obj(vec![("id", format!("i{n}").into()), ("part", "p4".into())]));
        }
        insts.push(jv::obj(vec![("id", "i100".into()), ("part", "p5".into())]));
        for n in 101..=124 {
            insts.push(jv::obj(vec![("id", format!("i{n}").into()), ("part", "p5".into()), ("pat", "a1".into())]));
        }
        for n in 200..=202 {
            insts.push(jv::obj(vec![("id", format!("i{n}").into()), ("part", "p6".into())]));
        }
        let copies: Vec<Value> = (101..=124).map(|n| Value::String(format!("i{n}"))).collect();
        let pattern = jv::obj(vec![("id", "a1".into()), ("source", "i100".into()), ("copies", Value::Array(copies))]);
        jv::obj(vec![("parts", parts), ("instances", Value::Array(insts)), ("patterns", Value::Array(vec![pattern]))])
    }

    fn builds() -> HashMap<String, Value> {
        let mut b: HashMap<String, Value> = HashMap::new();
        b.insert("p1".into(), json!({"ms": 250.04, "stats": {"tris": 120000}, "mesh": {"indices": []}}));
        b.insert("p2".into(), json!({"ms": 10, "mesh": {"indices": vec![0; 360]}}));
        b.insert("p4".into(), json!({"ms": 5, "stats": {"tris": 1000}}));
        b.insert("p5".into(), json!({"ms": 0.06, "mesh": {"indices": vec![0; 30]}}));
        b
    }

    #[test]
    fn slow_report_matches_the_js_under_node() {
        // the hashes of `node tests/asm_slow_oracle.mjs <js-apps>/partcraft/app/asm-slow.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, s: &str, want: &str| {
            let got = fnv(s);
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let asm = fixture();
        let bs = builds();
        let words = jv::obj(vec![
            ("head", json!(["Part", "Features", "Build ms", "Tris each", "Copies", "Tris all", "Share"])),
            ("total", json!("Total")),
        ]);
        let mut words_dash = words.clone();
        jv::set(&mut words_dash, "dash", json!(""));

        let r1 = slow_report(
            &asm,
            &bs,
            Some(&json!({"placeMs": 123.456, "lightweight": false, "problems": [{"free": true}, {}, {"free": false, "x": 1}]})),
        );
        check("report", &jv::stringify(&r1), "9943197e8d68ec59");
        let tab = table(&r1, &words);
        let tab_v = Value::Array(tab.into_iter().map(Value::Array).collect());
        check("table", &jv::stringify(&tab_v), "28d9f5f628dfadba");
        // the oracle hashes every case as JSON.stringify(v): for a string that is its quoted, escaped JSON form
        check("csv", &jv::stringify(&Value::String(csv(&r1, &words))), "00e12f75df725086");
        let tabd = table(&r1, &words_dash);
        let tabd_v = Value::Array(tabd.into_iter().map(Value::Array).collect());
        check("table_dash", &jv::stringify(&tabd_v), "791fd59386ed5952");
        let rl = slow_report(&asm, &bs, Some(&json!({"placeMs": null, "lightweight": true, "problems": []})));
        check("report_light", &jv::stringify(&rl), "aff63906e7b78eb4");
        let empty: HashMap<String, Value> = HashMap::new();
        let rn = slow_report(&asm, &empty, Some(&json!({})));
        check("report_nobuild", &jv::stringify(&rn), "d2a7ea523bffb139");
        let re = slow_report(&json!({}), &empty, Some(&json!({})));
        check("report_empty", &jv::stringify(&re), "1332113d23cfe9ed");
        let tri_cases = [
            tris_of(None),
            tris_of(Some(&json!({}))),
            tris_of(Some(&json!({"stats": {"tris": 0}}))),
            tris_of(Some(&json!({"mesh": {"indices": vec![0; 359]}}))),
            tris_of(Some(&json!({"stats": {}, "mesh": {"indices": vec![0; 9]}}))),
            tris_of(Some(&json!({"stats": {"tris": "5"}, "mesh": {"indices": [1, 2, 3]}}))),
        ];
        let tris_v = Value::Array(tri_cases.iter().map(|x| x.map(jv::num).unwrap_or(Value::Null)).collect());
        check("tris", &jv::stringify(&tris_v), "881ecd17b1d0528a");
        let pct_v = Value::Array(vec![pct(0.4321), pct(0.0004), pct(1.0), pct(0.05)].into_iter().map(jv::num).collect());
        check("pct", &jv::stringify(&pct_v), "cd724b5c8e236ece");
        let consts = jv::obj(vec![
            ("TRIS_SHARE", jv::num(TRIS_SHARE)),
            ("COPIES_MANY", jv::unum(COPIES_MANY)),
            ("BUILD_SHARE", jv::num(BUILD_SHARE)),
            ("BUILD_MS", jv::num(BUILD_MS)),
            ("LOOSE_COPIES", jv::unum(LOOSE_COPIES)),
            ("LIGHT_TRIS", jv::num(LIGHT_TRIS)),
            ("HEAVY_ROWS", jv::unum(HEAVY_ROWS)),
            ("DETAIL_TYPES", Value::Array(DETAIL_TYPES.iter().map(|s| Value::String((*s).into())).collect())),
        ]);
        check("consts", &jv::stringify(&consts), "65069e3452918aa1");
        assert!(bad.is_empty(), "{bad:?}");
    }
}

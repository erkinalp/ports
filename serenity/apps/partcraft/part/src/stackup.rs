//! stackup.js — tolerance stack-ups of an assembly (0.6 LC.18, 0.8 STACK-DIR; DOM-free).
//! Ported: `LIMITS`, `SOURCES`, `unit`, `isVector`, `readStackups(raw, instIds)`, the analysis (`normalTail`,
//! `analyze`, `fromPicks`, `directionsFor`, `projected`, `analyzeVector`, `fromPicks3`), `GDT_CHAR`, `fromGdt`,
//! `ISO2768`, `generalTol` and the CSV texts `csv` / `csvVector` — the whole of stackup.js.

use crate::js;
use crate::jv;
use crate::vec::V3;
use serde_json::Value;
use std::collections::HashSet;

pub const LIMITS_STACKS: usize = 50;
pub const LIMITS_LINKS: usize = 100;
pub const LIMITS_MM: f64 = 1e6;
pub const LIMITS_TOL: f64 = 1e4;
pub const LIMITS_LABEL: usize = 80;
pub const LIMITS_NAME: usize = 60;
pub const LIMITS_OUTPUTS: usize = 8;
pub const SOURCES: [&str; 5] = ["typed", "gdt", "general", "interface", "measured"];

/// `unit(v)`: the direction of a vector, or +X for a zero-length one.
pub fn unit(v: V3) -> V3 {
    let l = js::hypot3(v[0], v[1], v[2]);
    if l > 1e-12 { [v[0] / l, v[1] / l, v[2] / l] } else { [1.0, 0.0, 0.0] }
}

/// `isVector(stack)`: a stack-up with output directions (or links that carry one).
pub fn is_vector(stack: &Value) -> bool {
    !jv::arr(stack.get("outputs")).is_empty() || jv::arr(stack.get("links")).iter().any(|l| jv::truthy(l.get("dir")))
}

fn num(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    jv::finite(v).filter(|x| *x >= lo && *x <= hi)
}

fn text(v: Option<&Value>, max: usize) -> String {
    match v.and_then(Value::as_str) {
        Some(s) => js::slice16(&js::strip_ctrl(s), max),
        None => String::new(),
    }
}

fn vec3(v: Option<&Value>) -> Option<V3> {
    let a = v.and_then(Value::as_array)?;
    if a.len() != 3 || !a.iter().all(|q| num(Some(q), -LIMITS_MM, LIMITS_MM).is_some()) {
        return None;
    }
    let g = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let out = [g(0), g(1), g(2)];
    if js::hypot3(out[0], out[1], out[2]) >= 1e-9 { Some(out) } else { None }
}

fn id6(prefix: char, s: &str) -> bool {
    s.strip_prefix(prefix).is_some_and(|r| (1..=6).contains(&r.len()) && r.bytes().all(|c| c.is_ascii_digit()))
}

#[derive(Clone, Copy)]
struct Spec {
    min: Option<f64>,
    max: Option<f64>,
}

fn read_spec(raw: Option<&Value>) -> Option<Spec> {
    let v = raw.filter(|v| jv::truthy(Some(v)) && v.is_object())?;
    Some(Spec { min: num(v.get("min"), -LIMITS_MM, LIMITS_MM), max: num(v.get("max"), -LIMITS_MM, LIMITS_MM) })
}

fn spec_bad(sp: Option<Spec>) -> bool {
    sp.is_some_and(|s| match (s.min, s.max) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    })
}

fn spec_json(sp: Option<Spec>) -> Value {
    match sp {
        Some(s) if s.min.is_some() || s.max.is_some() => {
            let mut o = jv::Obj::new();
            if let Some(m) = s.min {
                o.insert("min".into(), jv::num(m));
            }
            if let Some(m) = s.max {
                o.insert("max".into(), jv::num(m));
            }
            Value::Object(o)
        }
        _ => Value::Null,
    }
}

/// `readStackups(raw, instIds)`: the stack-ups of an untrusted file; bad stacks and links are left out.
pub fn read_stackups(raw: Option<&Value>, inst_ids: &[String]) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let ids: HashSet<String> = inst_ids.iter().cloned().collect();
    let mut out: Vec<Value> = Vec::new();
    for s in arr.iter().take(LIMITS_STACKS) {
        if !s.is_object() {
            continue;
        }
        let outs_raw: Vec<&Value> =
            s.get("outputs").and_then(Value::as_array).map(|a| a.iter().take(LIMITS_OUTPUTS).collect()).unwrap_or_default();
        let sdir = vec3(s.get("dir"));
        if sdir.is_none() && outs_raw.is_empty() {
            continue;
        }
        let mut links: Vec<Value> = Vec::new();
        for l in jv::arr(s.get("links")).iter().take(LIMITS_LINKS) {
            if !l.is_object() {
                continue;
            }
            let (Some(nominal), Some(up), Some(lo)) = (
                num(l.get("nominal"), 0.0, LIMITS_MM),
                num(l.get("up"), -LIMITS_TOL, LIMITS_TOL),
                num(l.get("lo"), -LIMITS_TOL, LIMITS_TOL),
            ) else {
                continue;
            };
            if up < lo {
                continue;
            }
            let sens = match l.get("sens") {
                None => Some(1.0),
                Some(_) => num(l.get("sens"), -100.0, 100.0),
            };
            let Some(sens) = sens else { continue };
            let ang = l.get("ang").filter(|a| a.is_object()).and_then(|a| {
                let au = num(a.get("up"), -180.0, 180.0)?;
                let al = num(a.get("lo"), -180.0, 180.0)?;
                if au < al {
                    return None;
                }
                let axis = vec3(a.get("axis")).map(unit).unwrap_or([0.0, 0.0, 1.0]);
                Some(jv::obj(vec![("axis", jv::nums(&axis)), ("up", jv::num(au)), ("lo", jv::num(al))]))
            });
            let lid = match l.get("id").and_then(Value::as_str).filter(|s| id6('l', s)) {
                Some(_) => l.get("id").cloned().unwrap_or(Value::Null),
                None => format!("l{}", links.len() + 1).into(),
            };
            let inst = match l.get("inst").and_then(Value::as_str).filter(|s| ids.contains(*s)) {
                Some(_) => l.get("inst").cloned().unwrap_or(Value::Null),
                None => Value::Null,
            };
            let sign = if l.get("sign").and_then(Value::as_f64) == Some(-1.0) { -1.0 } else { 1.0 };
            let source = match l.get("source").and_then(Value::as_str).filter(|s| SOURCES.contains(s)) {
                Some(_) => l.get("source").cloned().unwrap_or(Value::Null),
                None => "typed".into(),
            };
            let mut link = jv::obj(vec![
                ("id", lid),
                ("label", text(l.get("label"), LIMITS_LABEL).into()),
                ("inst", inst),
                ("sign", jv::num(sign)),
                ("nominal", jv::num(nominal)),
                ("up", jv::num(up)),
                ("lo", jv::num(lo)),
                ("sens", jv::num(sens)),
                ("source", source),
            ]);
            if let Some(_r) = l.get("ref").and_then(Value::as_str) {
                jv::set(&mut link, "ref", text(l.get("ref"), 60).into());
            }
            if let Some(d) = vec3(l.get("dir")) {
                jv::set(&mut link, "dir", jv::nums(&unit(d)));
            }
            if let Some(a) = ang {
                jv::set(&mut link, "ang", a);
            }
            links.push(link);
        }
        let spec = read_spec(s.get("spec"));
        if spec_bad(spec) {
            continue;
        }
        let mut outputs: Vec<Value> = Vec::new();
        for o in &outs_raw {
            if !o.is_object() {
                continue;
            }
            let Some(odir) = vec3(o.get("dir")) else { continue };
            let sp = read_spec(o.get("spec"));
            if spec_bad(sp) {
                continue;
            }
            let oid = match o.get("id").and_then(Value::as_str) {
                Some(id) if id6('o', id) || id == "gap" => o.get("id").cloned().unwrap_or(Value::Null),
                _ => format!("o{}", outputs.len() + 1).into(),
            };
            let name = match text(o.get("name"), LIMITS_NAME) {
                n if n.is_empty() => format!("Direction {}", outputs.len() + 1),
                n => n,
            };
            outputs.push(jv::obj(vec![("id", oid), ("name", name.into()), ("dir", jv::nums(&unit(odir))), ("spec", spec_json(sp))]));
        }
        if sdir.is_none() && outputs.is_empty() {
            continue;
        }
        let sid = match s.get("id").and_then(Value::as_str).filter(|s| id6('s', s)) {
            Some(_) => s.get("id").cloned().unwrap_or(Value::Null),
            None => format!("s{}", out.len() + 1).into(),
        };
        let name = match text(s.get("name"), LIMITS_NAME) {
            n if n.is_empty() => format!("Stack-up {}", out.len() + 1),
            n => n,
        };
        let dir = match sdir {
            Some(d) => jv::nums(&unit(d)),
            None => outputs.first().and_then(|o| o.get("dir")).cloned().unwrap_or(Value::Null),
        };
        let mut stack = jv::obj(vec![("id", sid), ("name", name.into()), ("dir", dir)]);
        if !outputs.is_empty() {
            jv::set(&mut stack, "outputs", Value::Array(outputs));
        }
        jv::set(&mut stack, "spec", spec_json(spec));
        jv::set(&mut stack, "links", Value::Array(links));
        out.push(stack);
    }
    out
}

// ---------------------------------------------------------------- the analysis

/// `GDT_CHAR`: how each GD&T characteristic enters a one-direction stack.
pub const GDT_CHAR: [(&str, &str); 14] = [
    ("position", "location"),
    ("concentricity", "location"),
    ("symmetry", "location"),
    ("profileSurface", "profile"),
    ("profileLine", "profile"),
    ("circularRunout", "runout"),
    ("totalRunout", "runout"),
    ("perpendicularity", "orientation"),
    ("parallelism", "orientation"),
    ("angularity", "orientation"),
    ("flatness", "form"),
    ("straightness", "form"),
    ("circularity", "form"),
    ("cylindricity", "form"),
];

/// `GDT_CHAR` as one object (for checks).
pub fn gdt_char_json() -> Value {
    let mut o = jv::Obj::new();
    for (k, v) in GDT_CHAR {
        o.insert(k.into(), v.into());
    }
    Value::Object(o)
}

pub const ISO_RANGES: [f64; 8] = [3.0, 6.0, 30.0, 120.0, 400.0, 1000.0, 2000.0, 4000.0];
const ISO_F: [Option<f64>; 8] = [Some(0.05), Some(0.05), Some(0.1), Some(0.15), Some(0.2), Some(0.3), Some(0.5), None];
const ISO_M: [Option<f64>; 8] = [Some(0.1), Some(0.1), Some(0.2), Some(0.3), Some(0.5), Some(0.8), Some(1.2), Some(2.0)];
const ISO_C: [Option<f64>; 8] = [Some(0.2), Some(0.3), Some(0.5), Some(0.8), Some(1.2), Some(2.0), Some(3.0), Some(4.0)];
const ISO_V: [Option<f64>; 8] = [None, Some(0.5), Some(1.0), Some(1.5), Some(2.5), Some(4.0), Some(6.0), Some(8.0)];

fn opt_nums(a: &[Option<f64>]) -> Value {
    Value::Array(a.iter().map(|x| x.map_or(Value::Null, jv::num)).collect())
}

/// `ISO2768` as one object.
pub fn iso2768_json() -> Value {
    jv::obj(vec![
        ("ranges", jv::nums(&ISO_RANGES)),
        ("f", opt_nums(&ISO_F)),
        ("m", opt_nums(&ISO_M)),
        ("c", opt_nums(&ISO_C)),
        ("v", opt_nums(&ISO_V)),
    ])
}

fn unit_out(v: &[Value], d: V3) -> f64 {
    let g = |i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
    g(0) * d[0] + g(1) * d[1] + g(2) * d[2]
}

fn as_v3(v: Option<&Value>) -> V3 {
    let a = jv::arr(v);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}

fn input_vars() -> V3 {
    [1.0, 0.0, 0.0]
}

fn round9(v: f64) -> f64 {
    js::round(v * 1e9) / 1e9
}

fn js_number(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js::str_num(s),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}

fn js_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::Null), Some(Value::Null)) => true,
        (None, None) => true,
        _ => false,
    }
}

fn str_or_empty(v: Option<&Value>) -> String {
    if jv::truthy(v) { js::str_of(v) } else { String::new() }
}

/// `normalTail(z)`: P(Z > z) for a standard normal (erfc).
pub fn normal_tail(z: f64) -> f64 {
    let x = z / std::f64::consts::SQRT_2;
    let ax = x.abs();
    let k = 1.0 / (1.0 + 0.5 * ax);
    let r = k * js::exp(
        -ax * ax - 1.26551223
            + k * (1.00002368
                + k * (0.37409196
                    + k * (0.09678418
                        + k * (-0.18628806
                            + k * (0.27886807 + k * (-1.13520398 + k * (1.48851587 + k * (-0.82215223 + k * 0.17087277)))))))),
    );
    let erfc = if x >= 0.0 { r } else { 2.0 - r };
    erfc / 2.0
}

fn cmp_js(a: f64, b: f64) -> Option<std::cmp::Ordering> {
    let d = b - a;
    if d == 0.0 || d.is_nan() {
        None
    } else if d > 0.0 {
        Some(std::cmp::Ordering::Greater)
    } else {
        Some(std::cmp::Ordering::Less)
    }
}

/// `analyze(stack)`: the worst-case and RSS stack-up of the links, with rows, shares and ranks and (with a spec) the
/// conformance and the normal tail outside it.
pub fn analyze(stack: &Value) -> Value {
    struct Row {
        link: Value,
        a: f64,
        mean: f64,
        t: f64,
        wc: f64,
        rss2: f64,
        wc_share: f64,
        rss_share: f64,
        rank: usize,
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut nominal_sum = 0.0f64;
    let mut mean = 0.0f64;
    let mut wc = 0.0f64;
    let mut ss = 0.0f64;
    for l in jv::arr(stack.get("links")) {
        let sign_neg = jv::as_num(l.get("sign")).is_some_and(|x| x < 0.0);
        let sens = jv::finite(l.get("sens")).unwrap_or(1.0);
        let a = (if sign_neg { -1.0 } else { 1.0 }) * sens;
        let nominal = jv::as_num(l.get("nominal")).unwrap_or(f64::NAN);
        let up = jv::as_num(l.get("up")).unwrap_or(f64::NAN);
        let lo = jv::as_num(l.get("lo")).unwrap_or(f64::NAN);
        let m = nominal + (up + lo) / 2.0;
        let tt = (up - lo) / 2.0;
        nominal_sum += a * nominal;
        mean += a * m;
        wc += a.abs() * tt;
        ss += (a * tt).powi(2);
        rows.push(Row {
            link: l.clone(),
            a,
            mean: m,
            t: tt,
            wc: a.abs() * tt,
            rss2: (a * tt).powi(2),
            wc_share: 0.0,
            rss_share: 0.0,
            rank: 0,
        });
    }
    let rss = js::sqrt(ss);
    for r in rows.iter_mut() {
        r.wc_share = if wc > 0.0 { r.wc / wc } else { 0.0 };
        r.rss_share = if ss > 0.0 { r.rss2 / ss } else { 0.0 };
    }
    rows.sort_by(|x, y| cmp_js(x.rss_share, y.rss_share).or_else(|| cmp_js(x.wc_share, y.wc_share)).unwrap_or(std::cmp::Ordering::Equal));
    for (i, r) in rows.iter_mut().enumerate() {
        r.rank = i + 1;
    }
    let rows_json: Vec<Value> = rows
        .iter()
        .map(|r| {
            jv::obj(vec![
                ("link", r.link.clone()),
                ("a", jv::num(r.a)),
                ("mean", jv::num(r.mean)),
                ("t", jv::num(r.t)),
                ("wc", jv::num(r.wc)),
                ("rss2", jv::num(r.rss2)),
                ("wcShare", jv::num(r.wc_share)),
                ("rssShare", jv::num(r.rss_share)),
                ("rank", jv::unum(r.rank)),
            ])
        })
        .collect();
    let mut out = jv::obj(vec![
        ("nominal", jv::num(nominal_sum)),
        ("mean", jv::num(mean)),
        ("wc", jv::obj(vec![("tol", jv::num(wc)), ("min", jv::num(mean - wc)), ("max", jv::num(mean + wc))])),
        (
            "rss",
            jv::obj(vec![("tol", jv::num(rss)), ("sigma", jv::num(rss / 3.0)), ("min", jv::num(mean - rss)), ("max", jv::num(mean + rss))]),
        ),
        ("rows", Value::Array(rows_json)),
    ]);
    if let Some(sp) = stack.get("spec").filter(|s| jv::truthy(Some(s))) {
        let smin = jv::finite(sp.get("min"));
        let smax = jv::finite(sp.get("max"));
        if smin.is_some() || smax.is_some() {
            let lo = smin.unwrap_or(f64::NEG_INFINITY);
            let hi = smax.unwrap_or(f64::INFINITY);
            let sigma = rss / 3.0;
            let below = if smin.is_some() {
                if sigma > 0.0 {
                    normal_tail((mean - lo) / sigma)
                } else if mean < lo {
                    1.0
                } else {
                    0.0
                }
            } else {
                0.0
            };
            let above = if smax.is_some() {
                if sigma > 0.0 {
                    normal_tail((hi - mean) / sigma)
                } else if mean > hi {
                    1.0
                } else {
                    0.0
                }
            } else {
                0.0
            };
            jv::set(
                &mut out,
                "spec",
                jv::obj(vec![
                    ("min", jv::num(lo)),
                    ("max", jv::num(hi)),
                    ("wcOk", (mean - wc >= lo - 1e-12 && mean + wc <= hi + 1e-12).into()),
                    ("rssOk", (mean - rss >= lo - 1e-12 && mean + rss <= hi + 1e-12).into()),
                    ("below", jv::num(below)),
                    ("above", jv::num(above)),
                    ("ppm", jv::num((below + above) * 1e6)),
                ]),
            );
        }
    }
    out
}

/// `fromPicks(picks, dir, labels)`: picks in the order clicked → links along the direction.
pub fn from_picks(
    picks: &Value,
    dir: &Value,
    part_label: Option<&dyn Fn(&Value, &Value) -> String>,
    iface_label: Option<&dyn Fn(&Value, &Value) -> String>,
) -> Vec<Value> {
    let d = unit(as_v3(Some(dir)));
    let arr = jv::arr(Some(picks));
    let mut links: Vec<Value> = Vec::new();
    for i in 0..arr.len().saturating_sub(1) {
        let a = &arr[i];
        let b = &arr[i + 1];
        let ds = unit_out(&jv::arr(b.get("at")).to_vec(), d) - unit_out(&jv::arr(a.get("at")).to_vec(), d);
        let same = js_eq(a.get("inst"), b.get("inst"));
        let nominal = round9(ds.abs());
        let label = if same {
            match part_label {
                Some(f) => f(a, b),
                None => format!("{} → {}", str_or_empty(a.get("label")), str_or_empty(b.get("label"))),
            }
        } else {
            match iface_label {
                Some(f) => f(a, b),
                None => String::new(),
            }
        };
        let mut o = jv::obj(vec![("id", format!("l{}", i + 1).into()), ("label", label.into())]);
        if same {
            if let Some(v) = a.get("inst") {
                jv::set(&mut o, "inst", v.clone());
            }
        } else {
            jv::set(&mut o, "inst", Value::Null);
        }
        jv::set(&mut o, "sign", jv::num(if ds < 0.0 { -1.0 } else { 1.0 }));
        jv::set(&mut o, "nominal", jv::num(nominal));
        jv::set(&mut o, "up", jv::num(0.0));
        jv::set(&mut o, "lo", jv::num(0.0));
        jv::set(&mut o, "sens", jv::num(1.0));
        jv::set(&mut o, "source", if same { "measured".into() } else { "interface".into() });
        links.push(o);
    }
    links
}

/// `directionsFor(kind, names)`: the output directions of a kind ('x', 'xy', 'xyz', degrees, or an array).
pub fn directions_for(kind: &Value, names: Option<&Value>) -> Vec<Value> {
    let list: Vec<Value> = match kind {
        Value::Array(a) => a.clone(),
        Value::Number(_) => vec![kind.clone()],
        _ => js::str_of(Some(kind)).chars().map(|c| Value::String(c.to_string())).collect(),
    };
    let name_for = |key: &str| -> Option<Value> { names.and_then(|n| n.get(key)).filter(|v| jv::truthy(Some(v))).cloned() };
    let ax = |k: &str| -> Option<V3> {
        match k {
            "x" => Some([1.0, 0.0, 0.0]),
            "y" => Some([0.0, 1.0, 0.0]),
            "z" => Some([0.0, 0.0, 1.0]),
            _ => None,
        }
    };
    let mut out: Vec<Value> = Vec::new();
    for (i, k) in list.iter().enumerate() {
        let id = format!("o{}", i + 1);
        if let Some(n) = k.as_f64() {
            let key = js::string_of(Some(&jv::num(n)));
            let name = name_for(&key).unwrap_or_else(|| format!("{key}°").into());
            let rad = n * std::f64::consts::PI / 180.0;
            out.push(jv::obj(vec![
                ("id", id.into()),
                ("name", name),
                ("dir", jv::nums(&[js::cos(rad), js::sin(rad), 0.0])),
                ("spec", Value::Null),
            ]));
        } else {
            let ks = js::str_of(Some(k));
            let name = name_for(&ks).unwrap_or_else(|| ks.to_uppercase().into());
            let mut o = jv::obj(vec![("id", id.into()), ("name", name)]);
            if let Some(axis) = ax(&ks) {
                jv::set(&mut o, "dir", jv::nums(&axis));
            }
            jv::set(&mut o, "spec", Value::Null);
            out.push(o);
        }
    }
    out
}

/// `projected(stack, d)`: per output direction, the 1-D stack `analyze` takes (a swing is an extra link).
pub fn projected(stack: &Value, d: &Value) -> Value {
    let dv = as_v3(Some(d));
    let mut links: Vec<Value> = Vec::new();
    for l in jv::arr(stack.get("links")) {
        let u0 = if l.get("dir").is_some_and(|x| jv::truthy(Some(x))) { unit(as_v3(l.get("dir"))) } else { [1.0, 0.0, 0.0] };
        let g = if jv::as_num(l.get("sign")).is_some_and(|x| x < 0.0) { -1.0 } else { 1.0 };
        let u: V3 = [u0[0] * g, u0[1] * g, u0[2] * g];
        let sens_in = jv::finite(l.get("sens")).unwrap_or(1.0);
        let mut nl = l.clone();
        jv::set(&mut nl, "sign", jv::num(1.0));
        jv::set(&mut nl, "sens", jv::num((u[0] * dv[0] + u[1] * dv[1] + u[2] * dv[2]) * sens_in));
        links.push(nl);
        if let Some(ang) = l.get("ang").filter(|a| jv::truthy(Some(a))) {
            if jv::truthy(ang.get("up")) || jv::truthy(ang.get("lo")) {
                let axis =
                    if ang.get("axis").is_some_and(|x| jv::truthy(Some(x))) { unit(as_v3(ang.get("axis"))) } else { [0.0, 0.0, 1.0] };
                let w = v_cross(axis, u);
                let c = jv::as_num(l.get("nominal")).unwrap_or(f64::NAN) * (w[0] * dv[0] + w[1] * dv[1] + w[2] * dv[2]);
                let rad = std::f64::consts::PI / 180.0;
                let hi = c * jv::as_num(ang.get("up")).unwrap_or(f64::NAN) * rad;
                let lo_v = c * jv::as_num(ang.get("lo")).unwrap_or(f64::NAN) * rad;
                let mut sw = jv::obj(vec![
                    ("id", format!("{}a", js::str_of(l.get("id"))).into()),
                    ("label", format!("{} ∠", str_or_empty(l.get("label"))).into()),
                ]);
                if let Some(inst) = l.get("inst") {
                    jv::set(&mut sw, "inst", inst.clone());
                }
                jv::set(&mut sw, "sign", jv::num(1.0));
                jv::set(&mut sw, "nominal", jv::num(0.0));
                jv::set(&mut sw, "up", jv::num(js::max(hi, lo_v)));
                jv::set(&mut sw, "lo", jv::num(js::min(hi, lo_v)));
                jv::set(&mut sw, "sens", jv::num(1.0));
                jv::set(&mut sw, "source", "typed".into());
                jv::set(&mut sw, "swing", true.into());
                links.push(sw);
            }
        }
    }
    let mut res = stack.clone();
    jv::set(&mut res, "dir", d.clone());
    jv::set(&mut res, "links", Value::Array(links));
    res
}

fn v_cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `analyzeVector(stack)`: the gap vector and the 1-D stack at each output direction (and the resultant gap when it has
/// a length).
pub fn analyze_vector(stack: &Value) -> Value {
    let mut gap = [0.0f64; 3];
    for l in jv::arr(stack.get("links")) {
        let u = if l.get("dir").is_some_and(|x| jv::truthy(Some(x))) { unit(as_v3(l.get("dir"))) } else { [1.0, 0.0, 0.0] };
        let g = (if jv::as_num(l.get("sign")).is_some_and(|x| x < 0.0) { -1.0 } else { 1.0 })
            * jv::as_num(l.get("nominal")).unwrap_or(f64::NAN);
        for k in 0..3 {
            gap[k] += g * u[k];
        }
    }
    let mut outs: Vec<Value> = if stack.get("outputs").is_some_and(|o| jv::truthy(Some(o))) && !jv::arr(stack.get("outputs")).is_empty() {
        jv::arr(stack.get("outputs")).to_vec()
    } else {
        directions_for(&Value::String("xy".into()), None)
    };
    let lgap = js::hypot3(gap[0], gap[1], gap[2]);
    if lgap > 1e-9 && !outs.iter().any(|o| o.get("id").and_then(Value::as_str) == Some("gap")) {
        outs.push(jv::obj(vec![
            ("id", "gap".into()),
            ("name", "gap".into()),
            ("dir", jv::nums(&[gap[0] / lgap, gap[1] / lgap, gap[2] / lgap])),
            ("spec", Value::Null),
            ("resultant", true.into()),
        ]));
    }
    let outputs: Vec<Value> = outs
        .iter()
        .map(|o| {
            let d = unit(as_v3(o.get("dir")));
            let mut proj = projected(stack, &jv::nums(&d));
            jv::set(&mut proj, "spec", o.get("spec").filter(|s| jv::truthy(Some(s))).cloned().unwrap_or(Value::Null));
            let a = analyze(&proj);
            let mut row = jv::Obj::new();
            if let Some(v) = o.get("id") {
                row.insert("id".into(), v.clone());
            }
            if let Some(v) = o.get("name") {
                row.insert("name".into(), v.clone());
            }
            row.insert("dir".into(), jv::nums(&d));
            if let Some(ao) = a.as_object() {
                for (k, v) in ao {
                    row.insert(k.clone(), v.clone());
                }
            }
            Value::Object(row)
        })
        .collect();
    jv::obj(vec![("gap", jv::nums(&gap)), ("gapLength", jv::num(lgap)), ("outputs", Value::Array(outputs))])
}

/// `fromPicks3(picks, labels)`: picks straight to the next, as a 3-D vector link.
pub fn from_picks3(
    picks: &Value,
    part_label: Option<&dyn Fn(&Value, &Value) -> String>,
    iface_label: Option<&dyn Fn(&Value, &Value) -> String>,
) -> Vec<Value> {
    let arr = jv::arr(Some(picks));
    let mut links: Vec<Value> = Vec::new();
    for i in 0..arr.len().saturating_sub(1) {
        let a = &arr[i];
        let b = &arr[i + 1];
        let va = as_v3(a.get("at"));
        let vb = as_v3(b.get("at"));
        let v = [vb[0] - va[0], vb[1] - va[1], vb[2] - va[2]];
        let len = js::hypot3(v[0], v[1], v[2]);
        let same = js_eq(a.get("inst"), b.get("inst"));
        let label = if same {
            match part_label {
                Some(f) => f(a, b),
                None => format!("{} → {}", str_or_empty(a.get("label")), str_or_empty(b.get("label"))),
            }
        } else {
            match iface_label {
                Some(f) => f(a, b),
                None => String::new(),
            }
        };
        let mut o = jv::obj(vec![("id", format!("l{}", i + 1).into()), ("label", label.into())]);
        if same {
            if let Some(vv) = a.get("inst") {
                jv::set(&mut o, "inst", vv.clone());
            }
        } else {
            jv::set(&mut o, "inst", Value::Null);
        }
        jv::set(&mut o, "sign", jv::num(1.0));
        jv::set(&mut o, "nominal", jv::num(round9(len)));
        let dir = if len > 1e-12 { [round9(v[0] / len), round9(v[1] / len), round9(v[2] / len)] } else { [1.0, 0.0, 0.0] };
        jv::set(&mut o, "dir", jv::nums(&dir));
        jv::set(&mut o, "up", jv::num(0.0));
        jv::set(&mut o, "lo", jv::num(0.0));
        jv::set(&mut o, "sens", jv::num(1.0));
        jv::set(&mut o, "source", if same { "measured".into() } else { "interface".into() });
        links.push(o);
    }
    links
}

/// `fromGdt(note)`: the ± half tolerance of a GD&T feature control frame, the kind and the words (or null).
pub fn from_gdt(note: Option<&Value>) -> Value {
    let Some(note) = note.filter(|n| jv::truthy(Some(n))) else { return Value::Null };
    if note.get("kind").and_then(Value::as_str) != Some("fcf") {
        return Value::Null;
    }
    let tol = js_number(note.get("tol"));
    if !(tol > 0.0) {
        return Value::Null;
    }
    let Some(ch) = note.get("char").and_then(Value::as_str) else { return Value::Null };
    let Some(kind) = GDT_CHAR.iter().find(|(c, _)| *c == ch).map(|(_, k)| *k) else { return Value::Null };
    let h = tol / 2.0;
    let mut words: Vec<Value> = vec![crate::i18n::t(&format!("stack.gdt.{kind}"), &[]).into()];
    let md = note.get("mod").and_then(Value::as_str);
    if md == Some("M") || md == Some("L") {
        words.push(crate::i18n::t("stack.gdt.bonus", &[]).into());
    }
    jv::obj(vec![("up", jv::num(h)), ("lo", jv::num(-h)), ("kind", kind.into()), ("words", Value::Array(words))])
}

fn is_ws(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn skip_ws(ch: &[char], mut i: usize) -> usize {
    while i < ch.len() && is_ws(ch[i]) {
        i += 1;
    }
    i
}

fn parse_num_prefix(ch: &[char], i: usize) -> Option<(f64, usize)> {
    let mut j = i;
    while j < ch.len() && ch[j].is_ascii_digit() {
        j += 1;
    }
    let db = j - i;
    if db > 0 {
        if j < ch.len() && ch[j] == '.' {
            let k = j + 1;
            let mut da = 0usize;
            while k + da < ch.len() && ch[k + da].is_ascii_digit() {
                da += 1;
            }
            if da > 0 {
                let s: String = ch[i..k + da].iter().collect();
                return s.parse::<f64>().ok().map(|v| (v, k + da));
            }
        }
        let s: String = ch[i..j].iter().collect();
        return s.parse::<f64>().ok().map(|v| (v, j));
    }
    if j < ch.len() && ch[j] == '.' {
        let k = j + 1;
        let mut da = 0usize;
        while k + da < ch.len() && ch[k + da].is_ascii_digit() {
            da += 1;
        }
        if da > 0 {
            let s: String = ch[i..k + da].iter().collect();
            return s.parse::<f64>().ok().map(|v| (v, k + da));
        }
    }
    None
}

/// `generalTol(text, nominal)`: an ISO 2768 class or a ± tolerance from the title block → `{ up, lo, rule }` or null.
pub fn general_tol(text: &Value, nominal: f64) -> Value {
    let tv = if jv::truthy(Some(text)) { js::str_of(Some(text)) } else { String::new() };
    let replaced: String = tv
        .chars()
        .map(|c| match c {
            '\u{2212}' => '-',
            ',' => '.',
            other => other,
        })
        .collect();
    let s = js::trim(&replaced);
    if s.is_empty() {
        return Value::Null;
    }
    let ch: Vec<char> = s.chars().collect();
    let needle = ['2', '7', '6', '8'];
    let mut cand_a: Option<&'static str> = None;
    let mut cand_b: Option<&'static str> = None;
    let mut pos = 0usize;
    while pos + 4 <= ch.len() {
        if ch[pos..pos + 4] == needle {
            let mut i = skip_ws(&ch, pos + 4);
            if i < ch.len() && (ch[i] == '-' || ch[i] == '\u{2013}') {
                i += 1;
            }
            i = skip_ws(&ch, i);
            if i < ch.len() {
                let c = ch[i].to_ascii_lowercase();
                let cls = match c {
                    'f' => Some("f"),
                    'm' => Some("m"),
                    'c' => Some("c"),
                    'v' => Some("v"),
                    _ => None,
                };
                if let Some(cls) = cls {
                    let after = i + 1;
                    let boundary_a = after >= ch.len() || !is_word(ch[after]);
                    if boundary_a {
                        if cand_a.is_none() {
                            cand_a = Some(cls);
                            break;
                        }
                    } else if cand_b.is_none() && after < ch.len() {
                        let hkl = matches!(ch[after].to_ascii_lowercase(), 'h' | 'k' | 'l');
                        let boundary_b = after + 1 >= ch.len() || !is_word(ch[after + 1]);
                        if hkl && boundary_b {
                            cand_b = Some(cls);
                        }
                    }
                }
            }
        }
        pos += 1;
    }
    if let Some(cls) = cand_a.or(cand_b) {
        let n = nominal.abs();
        if n < 0.5 || n > 4000.0 {
            return Value::Null;
        }
        let Some(i) = ISO_RANGES.iter().position(|hi| n <= *hi) else { return Value::Null };
        let table: &[Option<f64>; 8] = match cls {
            "f" => &ISO_F,
            "m" => &ISO_M,
            "c" => &ISO_C,
            _ => &ISO_V,
        };
        return match table[i] {
            Some(dev) => jv::obj(vec![("up", jv::num(dev)), ("lo", jv::num(-dev)), ("rule", format!("ISO 2768-{cls}").into())]),
            None => Value::Null,
        };
    }
    // ± or +/- or +-
    for i in 0..ch.len() {
        let rest: String;
        let after: usize;
        if ch[i] == '±' {
            rest = String::new();
            after = i + 1;
        } else if ch[i] == '+' && ch.get(i + 1) == Some(&'/') && ch.get(i + 2) == Some(&'-') {
            rest = String::new();
            after = i + 3;
        } else if ch[i] == '+' && ch.get(i + 1) == Some(&'-') {
            rest = String::new();
            after = i + 2;
        } else {
            continue;
        }
        let _ = rest;
        let j = skip_ws(&ch, after);
        if let Some((v, _)) = parse_num_prefix(&ch, j) {
            if v >= 0.0 && v <= LIMITS_TOL {
                let vs = js::string_of(Some(&jv::num(v)));
                return jv::obj(vec![("up", jv::num(v)), ("lo", jv::num(-v)), ("rule", format!("±{vs}").into())]);
            }
            return Value::Null;
        }
    }
    // +u/-l
    for i in 0..ch.len() {
        if ch[i] != '+' {
            continue;
        }
        let j = skip_ws(&ch, i + 1);
        let Some((u, after1)) = parse_num_prefix(&ch, j) else { continue };
        let mut k = skip_ws(&ch, after1);
        if k < ch.len() && ch[k] == '/' {
            k += 1;
        }
        k = skip_ws(&ch, k);
        if k >= ch.len() || ch[k] != '-' {
            continue;
        }
        k = skip_ws(&ch, k + 1);
        let Some((l, _)) = parse_num_prefix(&ch, k) else { continue };
        if u <= LIMITS_TOL && l <= LIMITS_TOL {
            let us = js::string_of(Some(&jv::num(u)));
            let ls = js::string_of(Some(&jv::num(l)));
            return jv::obj(vec![("up", jv::num(u)), ("lo", jv::num(-l)), ("rule", format!("+{us}/-{ls}").into())]);
        }
        return Value::Null;
    }
    Value::Null
}

// ---------------------------------------------------------------- the CSV texts

fn js_concat_str(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(x) => js::str_of(Some(x)),
    }
}

/// util.js `csvCell`: one RFC 4180 cell; a cell starting = + - @ tab or CR gets a leading '.
fn csv_cell(s: &str) -> String {
    let mut out = s.to_string();
    if let Some(c) = out.chars().next()
        && matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')
    {
        out.insert(0, '\'');
    }
    if out.contains('"') || out.contains(',') || out.contains('\r') || out.contains('\n') {
        format!("\"{}\"", out.replace('"', "\"\""))
    } else {
        out
    }
}

fn csv_row(cells: &[String]) -> String {
    cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(",")
}

/// `f4(v)`: `Number.isFinite(v) ? String(+v.toFixed(4)) : ''`.
fn f4_num(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    let s = format!("{v:.4}");
    let n: f64 = s.parse().unwrap_or(f64::NAN);
    let n = if n == 0.0 { 0.0 } else { n };
    js::string_of(Some(&jv::num(n)))
}

fn f4_val(v: Option<&Value>) -> String {
    jv::finite(v).map_or_else(String::new, f4_num)
}

fn tt(key: &str) -> String {
    crate::i18n::t(key, &[])
}

fn inst_text(v: Option<&Value>, inst_name: Option<&dyn Fn(&Value) -> String>) -> String {
    match inst_name {
        Some(f) => f(&v.cloned().unwrap_or(Value::Null)),
        None => {
            if jv::truthy(v) {
                js::str_of(v)
            } else {
                String::new()
            }
        }
    }
}

/// `csv(stack, res, instName)`: the stack-up as CSV, one row per link (ranked), then the results.
pub fn csv(stack: &Value, res: &Value, inst_name: Option<&dyn Fn(&Value) -> String>) -> String {
    let head: Vec<String> = [
        "stack.csv.rank",
        "stack.csv.link",
        "stack.csv.part",
        "stack.csv.sign",
        "stack.csv.nominal",
        "stack.csv.up",
        "stack.csv.lo",
        "stack.csv.mean",
        "stack.csv.tol",
        "stack.csv.wc",
        "stack.csv.rss",
        "stack.csv.source",
    ]
    .iter()
    .map(|k| tt(k))
    .collect();
    let mut lines: Vec<String> = vec![csv_row(&head)];
    let _ = stack;
    for r in jv::arr(res.get("rows")) {
        let link = r.get("link").cloned().unwrap_or(Value::Null);
        let inst = inst_text(link.get("inst"), inst_name);
        let src = format!("stack.source.{}", js_concat_str(link.get("source")));
        let sign = if jv::as_num(r.get("a")).is_some_and(|a| a > 0.0) { "+" } else { "-" };
        let cells: Vec<String> = vec![
            js::str_of(r.get("rank")),
            js::str_of(link.get("label")),
            inst,
            sign.to_string(),
            f4_val(link.get("nominal")),
            f4_val(link.get("up")),
            f4_val(link.get("lo")),
            f4_val(r.get("mean")),
            f4_val(r.get("t")),
            f4_num(jv::as_num(r.get("wcShare")).unwrap_or(f64::NAN) * 100.0),
            f4_num(jv::as_num(r.get("rssShare")).unwrap_or(f64::NAN) * 100.0),
            tt(&src),
        ];
        lines.push(csv_row(&cells));
    }
    lines.push(String::new());
    lines.push(csv_row(
        &["stack.csv.result", "stack.csv.nominal", "stack.csv.mean", "stack.csv.tol", "stack.csv.min", "stack.csv.max"]
            .iter()
            .map(|k| tt(k))
            .collect::<Vec<_>>(),
    ));
    let wc = res.get("wc").cloned().unwrap_or(Value::Null);
    let rss = res.get("rss").cloned().unwrap_or(Value::Null);
    lines.push(csv_row(&[
        tt("stack.r.wc"),
        f4_val(res.get("nominal")),
        f4_val(res.get("mean")),
        f4_val(wc.get("tol")),
        f4_val(wc.get("min")),
        f4_val(wc.get("max")),
    ]));
    lines.push(csv_row(&[
        tt("stack.r.rss"),
        f4_val(res.get("nominal")),
        f4_val(res.get("mean")),
        f4_val(rss.get("tol")),
        f4_val(rss.get("min")),
        f4_val(rss.get("max")),
    ]));
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
}

/// `csvVector(stack, vres, instName)`: a vector stack-up as CSV, one row per link, then one result block per direction.
pub fn csv_vector(stack: &Value, vres: &Value, inst_name: Option<&dyn Fn(&Value) -> String>) -> String {
    let head: Vec<String> = vec![
        tt("stack.csv.link"),
        tt("stack.csv.part"),
        tt("stack.csv.sign"),
        "dx".into(),
        "dy".into(),
        "dz".into(),
        tt("stack.csv.nominal"),
        tt("stack.csv.up"),
        tt("stack.csv.lo"),
        tt("stack.col.swing"),
        tt("stack.csv.source"),
    ];
    let mut lines: Vec<String> = vec![csv_row(&head)];
    for l in jv::arr(stack.get("links")) {
        let u: Vec<Value> = if l.get("dir").is_some_and(|d| jv::truthy(Some(d))) {
            jv::arr(l.get("dir")).to_vec()
        } else {
            vec![jv::unum(1), jv::unum(0), jv::unum(0)]
        };
        let sign = if jv::as_num(l.get("sign")).is_some_and(|x| x < 0.0) { "-" } else { "+" };
        let swing = if let Some(ang) = l.get("ang").filter(|a| jv::truthy(Some(a))) {
            let up = jv::as_num(ang.get("up")).unwrap_or(f64::NAN);
            let lo = jv::as_num(ang.get("lo")).unwrap_or(f64::NAN);
            f4_num((up - lo) / 2.0)
        } else {
            String::new()
        };
        let src = format!("stack.source.{}", js_concat_str(l.get("source")));
        let cells: Vec<String> = vec![
            js::str_of(l.get("label")),
            inst_text(l.get("inst"), inst_name),
            sign.to_string(),
            f4_val(u.first()),
            f4_val(u.get(1)),
            f4_val(u.get(2)),
            f4_val(l.get("nominal")),
            f4_val(l.get("up")),
            f4_val(l.get("lo")),
            swing,
            tt(&src),
        ];
        lines.push(csv_row(&cells));
    }
    lines.push(String::new());
    lines.push(csv_row(
        &["stack.csv.dir", "stack.csv.result", "stack.csv.nominal", "stack.csv.mean", "stack.csv.tol", "stack.csv.min", "stack.csv.max"]
            .iter()
            .map(|k| tt(k))
            .collect::<Vec<_>>(),
    ));
    for o in jv::arr(vres.get("outputs")) {
        let name = if o.get("id").and_then(Value::as_str) == Some("gap") { tt("stack.out.gap") } else { js::str_of(o.get("name")) };
        let wc = o.get("wc").cloned().unwrap_or(Value::Null);
        let rss = o.get("rss").cloned().unwrap_or(Value::Null);
        lines.push(csv_row(&[
            name.clone(),
            tt("stack.r.wc"),
            f4_val(o.get("nominal")),
            f4_val(o.get("mean")),
            f4_val(wc.get("tol")),
            f4_val(wc.get("min")),
            f4_val(wc.get("max")),
        ]));
        lines.push(csv_row(&[
            name,
            tt("stack.r.rss"),
            f4_val(o.get("nominal")),
            f4_val(o.get("mean")),
            f4_val(rss.get("tol")),
            f4_val(rss.get("min")),
            f4_val(rss.get("max")),
        ]));
    }
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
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

    #[test]
    fn stackups_match_the_js_under_node() {
        // the hashes of `node tests/asm_stackups_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let limits = jv::obj(vec![
            ("stacks", jv::unum(LIMITS_STACKS)),
            ("links", jv::unum(LIMITS_LINKS)),
            ("mm", jv::unum(LIMITS_MM as usize)),
            ("tol", jv::unum(LIMITS_TOL as usize)),
            ("label", jv::unum(LIMITS_LABEL)),
            ("name", jv::unum(LIMITS_NAME)),
            ("outputs", jv::unum(LIMITS_OUTPUTS)),
        ]);
        check(
            "consts",
            &jv::obj(vec![("LIMITS", limits), ("SOURCES", Value::Array(SOURCES.iter().map(|s| (*s).into()).collect()))]),
            "06fe43514a5b1665",
        );
        check(
            "unit",
            &Value::Array(vec![
                jv::nums(&unit([1.0, 2.0, 2.0])),
                jv::nums(&unit([0.0, 0.0, 0.0])),
                jv::nums(&unit([1e-13, 0.0, 0.0])),
                jv::nums(&unit([-3.0, 0.0, 4.0])),
            ]),
            "93691fb7be6a9924",
        );
        check(
            "isVector",
            &Value::Array(vec![
                is_vector(&json!({"outputs": [{}]})).into(),
                is_vector(&json!({"links": [{"dir": [1, 0, 0]}]})).into(),
                is_vector(&json!({})).into(),
                is_vector(&json!({"outputs": []})).into(),
                is_vector(&json!({"links": [{}]})).into(),
                is_vector(&json!({"outputs": [], "links": [{"dir": null}]})).into(),
            ]),
            "bc3383ce15b2d815",
        );

        let inst = vec!["i1".to_string(), "i2".to_string()];
        let link1 = json!({"id": "l1", "label": "A\u{1}B", "inst": "i2", "sign": -1, "nominal": 10, "up": 0.1, "lo": -0.1, "sens": 2, "source": "gdt", "ref": "D1"});
        let link2 = json!({"id": "bad", "label": "x".repeat(100), "inst": "i9", "sign": 1, "nominal": 0, "up": 0, "lo": 0, "sens": 0, "source": "other", "dir": [3, 0, 4]});
        let link3 = json!({"id": "l3", "nominal": 5, "up": 1, "lo": -2, "sens": -2, "ang": {"axis": [0, 2, 0], "up": 45, "lo": -45}});
        let link4 = json!({"id": "l4", "nominal": 1, "up": 0, "lo": 0, "ang": {"up": 10, "lo": 20}});
        let links = json!([
            link1, link2, link3, link4,
            {"id": "l5", "nominal": -1}, {"id": "l6", "nominal": 1, "up": 0, "lo": 1}, {"id": "l7", "nominal": 1, "up": 2e4, "lo": 0},
            {"id": "l8", "nominal": 1, "up": 1, "lo": 0, "sens": 101}, {"id": "l9", "nominal": 1, "up": 1, "lo": 0, "sens": null},
            {"id": "l10", "nominal": 1, "up": 1, "lo": 0, "ang": {"up": 5, "lo": 6}}, null, "x"
        ]);
        let stack1 = json!({"id": "s1", "name": "Stack A", "dir": [1, 0, 0], "spec": {"min": 0, "max": 50}, "links": links, "outputs": [
            {"id": "o1", "name": "Gap", "dir": [0, 3, 4], "spec": {"min": 1}},
            {"id": "gap", "name": "", "dir": [0, 0, 2], "spec": {"max": 2}},
            {"id": "bad", "name": "x".repeat(100), "dir": [1, 1, 1], "spec": {"min": 3, "max": 2}},
            {"id": "o4", "dir": [0, 0, 0]},
            {"id": "o5", "name": "Y", "dir": [0, 1, 0], "spec": {"min": 1, "max": 4}},
            "notobj"
        ]});
        let many: Vec<Value> = (0..110).map(|n| json!({"id": format!("l{}", n + 1), "nominal": n, "up": 1, "lo": 0})).collect();
        let read = Value::Array(vec![
            Value::Array(read_stackups(None, &inst)),
            Value::Array(read_stackups(Some(&json!({})), &inst)),
            Value::Array(read_stackups(Some(&json!([])), &inst)),
            Value::Array(read_stackups(Some(&json!([stack1])), &inst)),
            Value::Array(read_stackups(Some(&json!([{"id": "s2", "name": "", "outputs": [{"id": "gap", "dir": [0, 0, 1]}]}])), &inst)),
            Value::Array(read_stackups(
                Some(&json!([
                    {"id": "s3", "name": "NoDir", "links": [link1]},
                    {"id": "s4", "name": "BadSpec", "dir": [1, 0, 0], "spec": {"min": 5, "max": 2}, "links": []},
                    {"id": "s5", "name": "SpecPartial", "dir": [1, 0, 0], "spec": {"min": 5}, "links": []},
                    {"id": "s6", "name": "SpecNull", "dir": [1, 0, 0], "spec": {}, "links": []},
                    null, "x", {"id": "s7", "name": "NoDirNoOut", "links": []},
                    {"id": "s8", "name": "OutOnlyBadDir", "outputs": [{"dir": [0, 0, 0]}], "dir": [0, 0, 1]}
                ])),
                &inst,
            )),
            Value::Array(read_stackups(Some(&json!([{"id": "s9", "dir": [0, 0, 1], "links": many}])), &inst)),
        ]);
        check("read", &read, "d8102df791e6781d");
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn stackup_analysis_matches_the_js_under_node() {
        // the hashes of `node tests/asm_stackup_analysis_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check("consts", &jv::obj(vec![("GDT_CHAR", gdt_char_json()), ("ISO2768", iso2768_json())]), "71bc49ebebf0c4c9");
        check(
            "normalTail",
            &Value::Array([0.0, 0.5, 1.0, 1.96, -1.5, 3.0, 10.0, -10.0].iter().map(|z| jv::num(normal_tail(*z))).collect()),
            "b46b4e6c7617ca39",
        );
        let lk = |id: &str, extra: Value| -> Value {
            let mut m = json!({"id": id, "label": id.to_uppercase(), "inst": "i1", "sign": 1, "nominal": 1, "up": 0.1, "lo": -0.1, "sens": 1, "source": "typed"})
                .as_object()
                .unwrap()
                .clone();
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    // the JS fixture's `undefined` value is an absent key once written as JSON
                    if v.is_null() {
                        m.remove(k);
                    } else {
                        m.insert(k.clone(), v.clone());
                    }
                }
            }
            Value::Object(m)
        };
        let analyze_out = Value::Array(vec![
            analyze(&json!({})),
            analyze(
                &json!({"links": [lk("l1", json!({"nominal": 10, "up": 0.1, "lo": -0.2})), lk("l2", json!({"sign": -1, "sens": 2, "nominal": 5, "up": 0.3, "lo": -0.1})), lk("l3", json!({"nominal": 1, "up": 0, "lo": 0}))]}),
            ),
            analyze(
                &json!({"links": [lk("a", json!({"nominal": 10, "up": 0.2, "lo": -0.1})), lk("b", json!({"nominal": 2, "up": 0.1, "lo": 0, "sens": 0.5})), lk("c", json!({"sign": -1, "nominal": 1, "up": 0.05, "lo": -0.05, "sens": 2}))], "spec": {"min": 9, "max": 12}}),
            ),
            analyze(&json!({"links": [lk("a", json!({"nominal": 5, "up": 0.1, "lo": -0.1}))], "spec": {"min": 6}})),
            analyze(&json!({"links": [lk("a", json!({"nominal": 5, "up": 0.1, "lo": -0.1}))], "spec": {"max": 3}})),
            analyze(
                &json!({"links": [lk("a", json!({"nominal": 0, "up": 0, "lo": 0})), lk("b", json!({"nominal": 0, "up": 0, "lo": 0}))], "spec": {"min": 0, "max": 0}}),
            ),
            analyze(&json!({"links": [lk("a", json!({"nominal": -1, "up": 0, "lo": 0}))], "spec": {"min": 0}})),
            analyze(&json!({"links": [lk("a", json!({"nominal": 2, "up": 0, "lo": 0}))], "spec": {"max": 1}})),
            analyze(
                &json!({"links": [lk("n1", json!({"sens": null, "up": 0.2, "lo": 0, "nominal": 3})), lk("n2", json!({"sens": 0.5, "up": 0.2, "lo": 0, "nominal": 3})), lk("n3", json!({"sens": 0.5, "up": 0.2, "lo": 0, "nominal": 3})), lk("n4", json!({"sens": 1, "up": 0.2, "lo": 0, "nominal": 3}))], "spec": {"min": 0, "max": 100}}),
            ),
        ]);
        check("analyze", &analyze_out, "3aa8d972582e6532");

        let pp = |label: Value, at: Value, inst: Option<Value>| -> Value {
            let mut o = jv::obj(vec![("label", label), ("at", at)]);
            if let Some(i) = inst {
                jv::set(&mut o, "inst", i);
            }
            o
        };
        let pts = json!([
            pp(json!("A"), json!([0, 0, 0]), Some(json!("i1"))),
            pp(json!("B"), json!([5, 0, 0]), Some(json!("i1"))),
            pp(json!("C"), json!([2, 0, 0]), Some(json!("i2")))
        ]);
        let pts2 = json!([pp(json!("A"), json!([0, 0, 0]), None), pp(json!("B"), json!([0, 0, 6]), None)]);
        let pts3 = json!([pp(json!(5), json!([0, 0, 0]), Some(json!("i1"))), pp(Value::Null, json!([1, 0, 0]), Some(json!("i1")))]);
        let pts4 = json!([pp(json!("A"), json!([0, 0, 0]), Some(json!("i1")))]);
        let fp_part = |a: &Value, b: &Value| format!("P:{}-{}", js::str_of(a.get("label")), js::str_of(b.get("label")));
        let fp_iface = |a: &Value, b: &Value| format!("I:{}{}", js::str_of(a.get("label")), js::str_of(b.get("label")));
        let fp_same = |_a: &Value, _b: &Value| "same".to_string();
        let from_picks = Value::Array(vec![
            Value::Array(from_picks(&pts, &json!([1, 0, 0]), None, None)),
            Value::Array(from_picks(&pts, &json!([0, 2, 0]), Some(&fp_part), Some(&fp_iface))),
            Value::Array(from_picks(&pts2, &json!([0, 0, 2]), Some(&fp_same), None)),
            Value::Array(from_picks(&pts3, &json!([1, 0, 0]), None, None)),
            Value::Array(from_picks(&pts4, &json!([1, 0, 0]), None, None)),
        ]);
        check("fromPicks", &from_picks, "c84d504821014ed9");

        let names = json!({"x": "Along X", "90": "Across"});
        let dirs = Value::Array(vec![
            Value::Array(directions_for(&json!("x"), None)),
            Value::Array(directions_for(&json!("xy"), None)),
            Value::Array(directions_for(&json!("xyz"), None)),
            Value::Array(directions_for(&json!("xq"), None)),
            Value::Array(directions_for(&json!(90), None)),
            Value::Array(directions_for(&json!(-45), None)),
            Value::Array(directions_for(&json!(["x", 90, "y"]), Some(&names))),
            Value::Array(directions_for(&json!("y"), Some(&json!({"y": ""})))),
        ]);
        check("directions", &dirs, "cd24b2d52b2951ec");

        let vstack = json!({"links": [
            {"id": "l1", "label": "A", "inst": "i1", "sign": 1, "nominal": 10, "up": 0.1, "lo": -0.1, "sens": 2, "source": "typed", "dir": [1, 0, 0]},
            {"id": "l2", "label": "B ρ", "inst": "i2", "sign": -1, "nominal": 5, "up": 0, "lo": 0, "sens": null, "source": "measured", "dir": [0, 1, 0], "ang": {"axis": [0, 0, 1], "up": 5, "lo": -3}},
            {"id": "l3", "label": "C", "sign": 1, "nominal": 2, "up": 0.2, "lo": -0.2, "sens": 0.5, "source": "typed", "dir": [1, 1, 0], "ang": {"up": 2, "lo": -1}},
            {"id": "l4", "label": "D", "sign": 1, "nominal": 1, "up": 0, "lo": 0, "sens": 1, "source": "typed", "ang": {"axis": [1, 0, 0], "up": 0, "lo": 0}}
        ]});
        let vstack2 = {
            let mut v = vstack.clone();
            jv::set(&mut v, "dir", json!([0, 0, 1]));
            jv::set(&mut v, "spec", json!({"min": 1, "max": 2}));
            v
        };
        let projected_out = Value::Array(vec![
            projected(&vstack, &json!([1, 0, 0])),
            projected(&vstack, &json!([0, 1, 0])),
            projected(&vstack, &json!([0, 0, 1])),
            projected(&json!({}), &json!([1, 0, 0])),
            projected(&vstack2, &json!([1, 0, 0])),
        ]);
        check("projected", &projected_out, "e42727190970af0f");
        let av = Value::Array(vec![
            analyze_vector(&vstack),
            analyze_vector(
                &json!({"links": [{"id": "a", "sign": 1, "nominal": 3, "up": 0.1, "lo": -0.1, "sens": 1, "source": "typed", "dir": [3, 4, 0]}], "outputs": [{"id": "o1", "name": "X", "dir": [1, 0, 0], "spec": {"min": 1, "max": 5}}, {"id": "gap", "name": "gap", "dir": [0, 1, 0], "spec": null}]}),
            ),
            analyze_vector(&json!({"links": []})),
            analyze_vector(&json!({"links": [], "outputs": []})),
        ]);
        check("analyzeVector", &av, "7b4f95ec3284ad61");

        let fp3a = json!([
            pp(json!("A"), json!([0, 0, 0]), Some(json!("i1"))),
            pp(json!("B"), json!([3, 4, 0]), Some(json!("i1"))),
            pp(json!("C"), json!([3, 4, 12]), Some(json!("i2")))
        ]);
        let fp3b = json!([pp(json!("A"), json!([0, 0, 0]), Some(json!("i1"))), pp(json!("B"), json!([1, 0, 0]), Some(json!("i1")))]);
        let fp3c = json!([pp(json!("A"), json!([2, 2, 2]), None), pp(json!("B"), json!([2, 2, 2]), None)]);
        let fp3d = json!([pp(json!("A"), json!([0, 0, 0]), None)]);
        let fp3_part = |a: &Value, b: &Value| format!("{}/{}", js::str_of(a.get("label")), js::str_of(b.get("label")));
        let fp3_zero = |_a: &Value, _b: &Value| "zero".to_string();
        let fp3 = Value::Array(vec![
            Value::Array(from_picks3(&fp3a, None, None)),
            Value::Array(from_picks3(&fp3b, Some(&fp3_part), None)),
            Value::Array(from_picks3(&fp3c, Some(&fp3_zero), None)),
            Value::Array(from_picks3(&fp3d, None, None)),
        ]);
        check("fromPicks3", &fp3, "c2fcd186c819b037");

        let mut gdt: Vec<Value> =
            GDT_CHAR.iter().map(|(ch, _)| from_gdt(Some(&json!({"kind": "fcf", "char": ch, "tol": 0.2, "mod": "none"})))).collect();
        gdt.extend(vec![
            from_gdt(None),
            from_gdt(Some(&json!({}))),
            from_gdt(Some(&json!({"kind": "fcf", "char": "position", "tol": 0}))),
            from_gdt(Some(&json!({"kind": "fcf", "char": "position", "tol": -1}))),
            from_gdt(Some(&json!({"kind": "fcf", "char": "position", "tol": "0.2"}))),
            from_gdt(Some(&json!({"kind": "fcf", "char": "bad", "tol": 0.2}))),
            from_gdt(Some(&json!({"kind": "other", "char": "position", "tol": 0.2}))),
            from_gdt(Some(&json!({"kind": "fcf", "char": "position", "tol": 0.2, "mod": "M"}))),
            from_gdt(Some(&json!({"kind": "fcf", "char": "flatness", "tol": 0.1, "mod": "L"}))),
            from_gdt(Some(&json!({"kind": "fcf", "char": "flatness", "tol": 0.1, "mod": "X"}))),
        ]);
        check("gdt", &Value::Array(gdt), "005f7bf6dfed91e8");

        let tol = |t: Value, n: f64| general_tol(&t, n);
        let gt = Value::Array(vec![
            tol(json!("ISO 2768-m"), 10.0),
            tol(json!("iso 2768–mK"), 10.0),
            tol(json!("2768-fH"), 10.0),
            tol(json!("2768-c"), 10.0),
            tol(json!("2768-v"), 10.0),
            tol(json!("2768-m"), 1000.0),
            tol(json!("2768-m"), 0.4),
            tol(json!("2768-m"), 0.5),
            tol(json!("2768-m"), 3.0),
            tol(json!("2768-m"), 3.0001),
            tol(json!("2768-m"), 30.0),
            tol(json!("2768-m"), 30.0001),
            tol(json!("2768-m"), 120.0),
            tol(json!("2768-m"), 400.0),
            tol(json!("2768-m"), 2000.0),
            tol(json!("2768-m"), 4000.0),
            tol(json!("2768-m"), 4000.1),
            tol(json!("2768-f"), 2500.0),
            tol(json!("2768-v"), 3.0),
            tol(json!("2768-v"), 3.1),
            tol(json!("2768-mK 2768-m"), 10.0),
            tol(json!("2768-m 2768-mK"), 10.0),
            tol(json!("±0.1"), 10.0),
            tol(json!("+/- 0.05"), 10.0),
            tol(json!("+-0.2"), 10.0),
            tol(json!("±0"), 10.0),
            tol(json!("±10001"), 10.0),
            tol(json!("x±0.1"), 10.0),
            tol(json!("±0,1"), 10.0),
            tol(json!("±−0.1"), 10.0),
            tol(json!("2768−m"), 10.0),
            tol(json!("+0.2/-0.1"), 10.0),
            tol(json!("+ 0.1 / - 0.05"), 10.0),
            tol(json!("+0.2/-0.1 x"), 10.0),
            tol(json!("+0.2"), 10.0),
            tol(json!("-0.1"), 10.0),
            tol(json!("+10001/-0.1"), 10.0),
            tol(json!("+0.1/-10001"), 10.0),
            tol(json!(""), 10.0),
            tol(Value::Null, 10.0),
            tol(json!(5), 10.0),
            tol(json!("  2768-m  "), 10.0),
            tol(json!("2768-m."), 10.0),
            tol(json!("Some ± tolerance"), 10.0),
        ]);
        check("generalTol", &gt, "cc128c9410ced49a");
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn stackup_csv_matches_the_js_under_node() {
        // the hashes of `node tests/asm_stackup_csv_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, text: &str, want: &str| {
            let got = fnv(text);
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let lk = |id: &str, extra: Value| -> Value {
            let mut m = json!({"id": id, "label": id.to_uppercase(), "inst": "i1", "sign": 1, "nominal": 1, "up": 0.1, "lo": -0.1, "sens": 1, "source": "typed"})
                .as_object()
                .unwrap()
                .clone();
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    if v.is_null() {
                        m.remove(k);
                    } else {
                        m.insert(k.clone(), v.clone());
                    }
                }
            }
            Value::Object(m)
        };
        let st = json!({"links": [
            lk("l1", json!({"nominal": 10.123456, "up": 0.1, "lo": -0.2, "sign": 1, "sens": 1, "source": "measured", "inst": "i1"})),
            lk("l2", json!({"label": "A, \"B\"", "inst": "i2", "sign": -1, "sens": 2, "nominal": 5.5, "up": 0.3, "lo": -0.1, "source": "gdt"})),
            lk("l3", json!({"label": "=sum(A1)", "inst": null, "sign": 1, "nominal": 0, "up": 0, "lo": 0, "sens": 0.5, "source": "general"})),
            lk("l4", json!({"label": "line\nbreak", "sign": 1, "nominal": -1, "up": 0.00005, "lo": -0.00004, "sens": null, "source": "unknown"})),
            lk("l5", json!({"label": "-dash", "inst": null, "sign": 1, "nominal": 2, "up": 0.1, "lo": -0.1, "sens": 1, "source": null}))
        ], "spec": {"min": 0, "max": 100}});
        let res = analyze(&st);
        check("csv", &csv(&st, &res, None), "8d58f5e8b9692486");
        let custom = |id: &Value| -> String {
            if id.as_str().is_some_and(|s| !s.is_empty()) { format!("[{}]", id.as_str().unwrap_or("")) } else { "—".to_string() }
        };
        check("csvCustom", &csv(&st, &res, Some(&custom)), "62ea139898832370");

        let vst = json!({"links": [
            {"id": "v1", "label": "A, x", "inst": "i1", "sign": 1, "nominal": 10, "up": 0.1, "lo": -0.1, "sens": 1, "source": "typed", "dir": [3, 4, 0], "ang": {"axis": [0, 0, 1], "up": 5, "lo": -3}},
            {"id": "v2", "label": "=B", "inst": "i2", "sign": -1, "nominal": 5, "up": 0.2, "lo": -0.2, "sens": 1, "source": "measured", "dir": [0, 1, 0]},
            {"id": "v3", "label": "C", "sign": 1, "nominal": 2, "up": 0, "lo": 0, "sens": 1, "source": "gdt", "dir": null}
        ], "outputs": [{"id": "o1", "name": "X, out", "dir": [1, 0, 0], "spec": {"min": 1, "max": 20}}, {"id": "o2", "name": "Y", "dir": [0, 1, 0], "spec": null}]});
        let vres = analyze_vector(&vst);
        check("vector", &csv_vector(&vst, &vres, None), "ab130ef5f7808232");
        let custom2 =
            |id: &Value| -> String { if let Some(s) = id.as_str().filter(|s| !s.is_empty()) { format!("P:{s}") } else { String::new() } };
        check("vectorCustom", &csv_vector(&vst, &vres, Some(&custom2)), "0d1f639ef0b4f6a6");
        let vgap =
            json!({"links": [{"id": "a", "sign": 1, "nominal": 3, "up": 0.1, "lo": -0.1, "sens": 1, "source": "typed", "dir": [3, 4, 0]}]});
        check("vectorGap", &csv_vector(&vgap, &analyze_vector(&vgap), None), "bb3e934c60fa4af9");
        let empty = json!({"links": []});
        check("csvEmpty", &csv(&empty, &analyze(&empty), None), "0d41a2ad9b7a8307");
        assert!(bad.is_empty(), "{bad:?}");
    }
}

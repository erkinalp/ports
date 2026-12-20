//! inlet.js: storm-drain inlets — gutter flow and spread (with an optional depressed section), frontal flow,
//! curb-opening and grate inlets on grade (HEC-22), inlets in a sag (weir and orifice, the smaller rules), the bypass
//! loop check and the inlet cleaner. Every coefficient is a placeholder the person's agency sheet governs.

use crate::js::{jnum, max, min, pow};
use serde_json::{Map, Value, json};

/// `KINDS`: the inlet kinds.
pub const KINDS: [&str; 4] = ["grate", "curb", "slotted", "combined"];
/// `LOCATIONS`: on grade or in a sag.
pub const LOCATIONS: [&str; 2] = ["grade", "sag"];

fn u_of(units: &str) -> &'static str {
    if units == "m" { "m" } else { "ft" }
}

fn kc(units: &str) -> f64 {
    if u_of(units) == "m" { 0.376 } else { 0.56 }
}

fn gnum(g: Option<&Value>, k: &str) -> f64 {
    g.and_then(|x| x.get(k)).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn fin(v: f64) -> bool {
    v.is_finite()
}

/// `INLET_DEFAULTS(units)`: the placeholders to start from.
pub fn inlet_defaults(units: &str) -> Value {
    if u_of(units) == "m" {
        json!({ "kind": "grate", "location": "grade", "L": 0.6, "W": 0.6, "Vo": 0.8, "open": 0.5, "h": 0.15, "Lc": 0.6, "clog": 0, "gutter": { "Sx": 0.02, "SL": 0.02, "n": 0.016, "W": 0, "a": 0 } })
    } else {
        json!({ "kind": "grate", "location": "grade", "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 2, "clog": 0, "gutter": { "Sx": 0.02, "SL": 0.02, "n": 0.016, "W": 0, "a": 0 } })
    }
}

/// The kerb profile: the depressed section's width W and cross slope Sw (0 when there is none).
fn profile(d0: f64, sx: f64, g: Option<&Value>) -> (f64, f64) {
    let (w, a) = (gnum(g, "W"), gnum(g, "a"));
    let w = if w > 0.0 && a > 0.0 { w } else { 0.0 };
    let sw = if w != 0.0 { sx + a / w } else { sx };
    (w, sw)
}

fn depth_at(d0: f64, w: f64, sw: f64, sx: f64, x: f64) -> f64 {
    if x <= w { d0 - sw * x } else { d0 - sw * w - sx * (x - w) }
}

fn p83(x: f64) -> f64 {
    pow(max(x, 0.0), 8.0 / 3.0)
}

/// Flow between kerb distances x1 < x2 (within the wet width) for kerb depth d0.
fn strip_flow(d0: f64, x1: f64, x2: f64, sx: f64, sl: f64, n: f64, g: Option<&Value>, units: &str) -> f64 {
    let (w, sw) = profile(d0, sx, g);
    let k = (kc(units) / n) * sl.sqrt();
    let mut q = 0.0f64;
    let mut seg = |a: f64, b: f64, s: f64| {
        if b > a {
            q += (k * (p83(max(depth_at(d0, w, sw, sx, a), 0.0)) - p83(max(depth_at(d0, w, sw, sx, b), 0.0)))) / s;
        }
    };
    if w != 0.0 {
        seg(x1, min(x2, w), sw);
    }
    seg(max(x1, w), x2, sx);
    q
}

fn spread_of_depth(d0: f64, sx: f64, g: Option<&Value>) -> f64 {
    let (w, sw) = profile(d0, sx, g);
    let dwedge = d0 - sw * w;
    if w != 0.0 && dwedge <= 0.0 { d0 / sw } else { w + dwedge / sx }
}

/// `gutterFlow(T, Sx, SL, n, g, units)`: the gutter's flow at spread T (Manning, the triangle of the cross slope, or
/// the depressed section through its own slope and then Sx).
pub fn gutter_flow(t: f64, sx: f64, sl: f64, n: f64, g: Option<&Value>, units: &str) -> f64 {
    let z = |v: f64| if v != 0.0 && !v.is_nan() { v } else { 0.0 };
    let gg = json!({ "W": jnum(z(gnum(g, "W"))), "a": jnum(z(gnum(g, "a"))) });
    let (w, a) = (gnum(Some(&gg), "W"), gnum(Some(&gg), "a"));
    if w > 0.0 && a > 0.0 {
        let sw = sx + a / w;
        if t <= w {
            return strip_flow(t * sw, 0.0, t, sx, sl, n, Some(&gg), units);
        }
        return strip_flow(t * sx + a, 0.0, t, sx, sl, n, Some(&gg), units);
    }
    (kc(units) / n) * pow(sx, 5.0 / 3.0) * sl.sqrt() * pow(t, 8.0 / 3.0)
}

fn kerb_depth(t: f64, sx: f64, g: Option<&Value>) -> f64 {
    let (w, a) = (gnum(g, "W"), gnum(g, "a"));
    if w > 0.0 && a > 0.0 { if t <= w { t * (sx + a / w) } else { t * sx + a } } else { t * sx }
}

fn area_of(t: f64, d0: f64, sx: f64, g: Option<&Value>) -> f64 {
    let (w, sw) = profile(d0, sx, g);
    let tri = |x1: f64, x2: f64| -> f64 {
        let a = max(depth_at(d0, w, sw, sx, x1), 0.0);
        let b = max(depth_at(d0, w, sw, sx, x2), 0.0);
        ((a + b) / 2.0) * (x2 - x1)
    };
    if w != 0.0 {
        tri(0.0, min(t, w)) + if t > w { tri(w, t) } else { 0.0 }
    } else {
        (d0 * t) / 2.0
    }
}

/// `gutter(Q, Sx, SL, n, g, units)`: the spread, kerb depth, flow area, velocity, frontal-flow ratio and Sw at flow Q
/// (the spread by bisection to 100 steps); null when the cross slope, grade or roughness cannot be worked with.
pub fn gutter(q: f64, sx: f64, sl: f64, n: f64, g: Option<&Value>, units_in: &str) -> Value {
    let mut units = units_in;
    if let Some(u) = g.and_then(|x| x.get("units")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
        units = u;
    }
    let (gw, ga) = (gnum(g, "W"), gnum(g, "a"));
    let w = if fin(gw) && gw > 0.0 { gw } else { 0.0 };
    let mut a = if fin(ga) && ga > 0.0 { ga } else { 0.0 };
    if a == 0.0 && w != 0.0 {
        let gsw = gnum(g, "Sw");
        if fin(gsw) && gsw > sx {
            a = w * (gsw - sx);
        }
    }
    let gg = json!({ "W": jnum(if a != 0.0 { w } else { 0.0 }), "a": jnum(a) });
    let sw_out = if a != 0.0 && w != 0.0 { sx + a / w } else { sx };
    if !(q > 0.0) {
        return json!({ "T": 0, "d": 0, "A": 0, "V": 0, "Eo": 0, "Sw": jnum(sw_out), "Q": 0 });
    }
    if !(sx > 0.0) || !(sl > 0.0) || !(n > 0.0) {
        return Value::Null;
    }
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    while gutter_flow(hi, sx, sl, n, Some(&gg), units) < q && hi < 1e5 {
        hi *= 2.0;
    }
    for _ in 0..100 {
        let m = (lo + hi) / 2.0;
        if gutter_flow(m, sx, sl, n, Some(&gg), units) < q {
            lo = m;
        } else {
            hi = m;
        }
    }
    let t = (lo + hi) / 2.0;
    let d = kerb_depth(t, sx, Some(&gg));
    let area = area_of(t, d, sx, Some(&gg));
    let eo = if gnum(Some(&gg), "W") != 0.0 {
        strip_flow(d, 0.0, min(t, gnum(Some(&gg), "W")), sx, sl, n, Some(&gg), units) / q
    } else {
        0.0
    };
    json!({
        "T": jnum(t), "d": jnum(d), "A": jnum(area), "V": jnum(if area > 0.0 { q / area } else { 0.0 }),
        "Eo": jnum(eo), "Sw": jnum(sw_out), "Q": jnum(q)
    })
}

/// `frontalFlow(Wf, T, Sx, SL, n, g, units)`: the flow over a grate's width Wf of the spread T.
pub fn frontal_flow(wf: f64, t: f64, sx: f64, sl: f64, n: f64, g: Option<&Value>, units: &str) -> f64 {
    let (gw, ga) = (gnum(g, "W"), gnum(g, "a"));
    let dep = gw > 0.0 && ga > 0.0;
    let gg = json!({ "W": jnum(if dep { gw } else { 0.0 }), "a": jnum(if dep { ga } else { 0.0 }) });
    let d0 = kerb_depth(t, sx, Some(&gg));
    strip_flow(d0, 0.0, min(wf, t), sx, sl, n, Some(&gg), units)
}

/// `LT = Kc·Q^0.42·SL^0.3·(1/(n·Se))^0.6` (Kc 0.817 m, 0.6 ft).
fn curb_lt(q: f64, sl: f64, n: f64, se: f64, units: &str) -> f64 {
    (if u_of(units) == "m" { 0.817 } else { 0.6 }) * pow(q, 0.42) * pow(sl, 0.3) * pow(1.0 / (n * se), 0.6)
}

fn merged(defaults: Value, sizes: Option<&Value>) -> Value {
    let mut m = defaults.as_object().cloned().unwrap_or_default();
    if let Some(o) = sizes.and_then(Value::as_object) {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

fn obj_or_empty(v: Option<&Value>) -> Value {
    v.filter(|x| x.is_object()).cloned().unwrap_or_else(|| json!({}))
}

fn clog_of(s: &Value) -> f64 {
    let c = gnum(Some(s), "clog");
    if fin(c) { min(max(c, 0.0), 1.0) } else { 0.0 }
}

/// `inletOnGrade(kind, sizes, g, Q, { units })`: the inlet on grade — the grate's efficiency (frontal flow ratio ×
/// the splash-over velocity ratio, side flow by velocity and length), the curb or slotted opening's (length against
/// the curb-opening length LT, 1 but for the 1.8 power), the combined inlet (a sweeper's curb opening upstream of the
/// grate) — the captured flow cut by the clogging fraction; null for a kind that is not an inlet or a gutter that
/// cannot be worked with.
pub fn inlet_on_grade(kind: &str, sizes: Option<&Value>, g: Option<&Value>, q: f64, units_in: &str) -> Value {
    let u = u_of(units_in);
    let s = merged(inlet_defaults(u), sizes);
    let clog = clog_of(&s);
    let sx = gnum(g, "Sx");
    let sl = gnum(g, "SL");
    let n = gnum(g, "n");
    let gt = gutter(q, sx, sl, n, g, u);
    if gt.is_null() {
        return Value::Null;
    }
    if !(q > 0.0) {
        return json!({ "Q": 0, "T": 0, "d": 0, "captured": 0, "bypass": 0, "E": 1, "form": kind, "V": 0 });
    }
    let (gw, ga) = (gnum(g, "W"), gnum(g, "a"));
    let dep = gw > 0.0 && ga > 0.0;
    let gg = json!({ "W": jnum(if dep { gw } else { 0.0 }), "a": jnum(if dep { ga } else { 0.0 }) });
    let s_w = gnum(Some(&s), "W");
    let s_vo = gnum(Some(&s), "Vo");
    let s_l = gnum(Some(&s), "L");
    let s_lc = gnum(Some(&s), "Lc");
    let gt_t = gnum(Some(&gt), "T");
    let gt_v = gnum(Some(&gt), "V");
    let gt_eo = gnum(Some(&gt), "Eo");
    let grate = |q: f64, gtq_t: f64, gtq_v: f64| -> (f64, f64, f64, f64, f64) {
        let eo = min(1.0, frontal_flow(s_w, gtq_t, sx, sl, n, Some(&gg), u) / q);
        let rf = if gtq_v > s_vo { max(0.0, 1.0 - (if u == "m" { 0.09 } else { 0.295 }) * (gtq_v - s_vo)) } else { 1.0 };
        let rs = 1.0 / (1.0 + ((if u == "m" { 0.15 } else { 0.0828 }) * pow(gtq_v, 1.8)) / (sx * pow(s_l, 2.3)));
        let e = rf * eo + rs * (1.0 - eo);
        (e, eo, rf, rs, q * e)
    };
    let curb = |q: f64, gtq_eo: f64, len: f64, depressed: bool| -> (f64, f64, f64) {
        let se = sx + if gnum(Some(&gg), "W") != 0.0 && depressed {
            let wv = gnum(Some(&gg), "W");
            let av = gnum(Some(&gg), "a");
            (av / wv) * gtq_eo
        } else {
            0.0
        };
        let lt = curb_lt(q, sl, n, se, u);
        let e = if len >= lt { 1.0 } else { 1.0 - pow(1.0 - len / lt, 1.8) };
        (e, lt, q * e)
    };
    // r: (form, captured, E, Eo, Rf, Rs, LT)
    let r: (String, f64, f64, Option<f64>, Option<f64>, Option<f64>, Option<f64>) = if kind == "grate" {
        let (e, eo, rf, rs, cap) = grate(q, gt_t, gt_v);
        ("grate".into(), cap, e, Some(eo), Some(rf), Some(rs), None)
    } else if kind == "curb" || kind == "slotted" {
        let (e, lt, cap) = curb(q, gt_eo, s_l, kind == "curb");
        (kind.to_string(), cap, e, None, None, None, Some(lt))
    } else if kind == "combined" {
        if !(s_lc > s_l + 1e-9) {
            let (e, eo, rf, rs, cap) = grate(q, gt_t, gt_v);
            ("combined-grate".into(), cap, e, Some(eo), Some(rf), Some(rs), None)
        } else {
            let (c_e, c_lt, c_cap) = curb(q, gt_eo, s_lc - s_l, true);
            let left = q - c_cap;
            let g2 = if left > 0.0 { gutter(left, sx, sl, n, g, u) } else { Value::Null };
            let (x_cap, x_eo, x_rf, x_rs) = if !g2.is_null() {
                let (_, eo, rf, rs, cap) = grate(left, gnum(Some(&g2), "T"), gnum(Some(&g2), "V"));
                (cap, eo, rf, rs)
            } else {
                (0.0, 0.0, 1.0, 1.0)
            };
            let cap = c_cap + x_cap;
            ("combined-sweeper".into(), cap, cap / q, Some(x_eo), Some(x_rf), Some(x_rs), Some(c_lt))
        }
    } else {
        return Value::Null;
    };
    let _ = r.2;
    let captured = min(q, max(0.0, r.1) * (1.0 - clog));
    let mut m = Map::new();
    m.insert("Q".into(), jnum(q));
    m.insert("T".into(), gt["T"].clone());
    m.insert("d".into(), gt["d"].clone());
    m.insert("V".into(), gt["V"].clone());
    m.insert("captured".into(), jnum(captured));
    m.insert("bypass".into(), jnum(q - captured));
    m.insert("E".into(), jnum(captured / q));
    m.insert("form".into(), json!(r.0));
    if let Some(eo) = r.3 {
        m.insert("Eo".into(), jnum(eo));
    }
    if let Some(rf) = r.4 {
        m.insert("Rf".into(), jnum(rf));
    }
    if let Some(rs) = r.5 {
        m.insert("Rs".into(), jnum(rs));
    }
    if let Some(lt) = r.6 {
        m.insert("LT".into(), jnum(lt));
    }
    Value::Object(m)
}

// ---------------------------------------------------------------------------- sag
fn cw_gm(u: &str) -> f64 {
    if u == "m" { 1.66 } else { 3.0 }
}
fn cw_cm(u: &str) -> f64 {
    if u == "m" { 1.6 } else { 3.0 }
}
fn cw_cmd(u: &str) -> f64 {
    if u == "m" { 1.25 } else { 2.3 }
}
fn gr_of(u: &str) -> f64 {
    if u == "m" { 9.81 } else { 32.174 }
}

/// The flow an inlet takes at ponded depth d (a weir and an orifice form; the smaller rules) → (Q, form).
fn sag_capacity(kind: &str, s: &Value, g: Option<&Value>, d: f64, u: &str) -> (f64, &'static str) {
    let gr = gr_of(u);
    let (gw, ga) = (gnum(g, "W"), gnum(g, "a"));
    let depressed = gw > 0.0 && ga > 0.0;
    let (w, l, open, h, lc) = (gnum(Some(s), "W"), gnum(Some(s), "L"), gnum(Some(s), "open"), gnum(Some(s), "h"), gnum(Some(s), "Lc"));
    let grate = || -> (f64, &'static str) {
        let p = 2.0 * w + l;
        let qw = cw_gm(u) * p * pow(d, 1.5);
        let qo = 0.67 * open * w * l * (2.0 * gr * d).sqrt();
        if qw <= qo { (qw, "weir") } else { (qo, "orifice") }
    };
    let curb = |len: f64| -> (f64, &'static str) {
        let wv = if gw != 0.0 && !gw.is_nan() { gw } else { 0.0 };
        let qw = if depressed { cw_cmd(u) * (len + 1.8 * wv) * pow(d, 1.5) } else { cw_cm(u) * len * pow(d, 1.5) };
        let qo = if d > h / 2.0 { 0.67 * h * len * (2.0 * gr * (d - h / 2.0)).sqrt() } else { 0.0 };
        if d <= h / 2.0 || qw <= qo { (qw, "weir") } else { (qo, "orifice") }
    };
    if kind == "grate" {
        return grate();
    }
    if kind == "curb" || kind == "slotted" {
        return curb(l);
    }
    let a = grate();
    let c = curb(max(lc, l));
    (a.0 + c.0, if a.1 == c.1 { a.1 } else { "weir+orifice" })
}

/// `inletInSag(kind, sizes, g, Q, { units })`: the inlet in a sag — the ponded depth at which the inlet takes the flow
/// (the capacity by bisection over 100 steps), the spread at that depth; null for a kind that is not an inlet, no
/// cross slope, or a completely clogged inlet.
pub fn inlet_in_sag(kind: &str, sizes: Option<&Value>, g: Option<&Value>, q: f64, units_in: &str) -> Value {
    let u = u_of(units_in);
    let s = merged(inlet_defaults(u), sizes);
    let clog = clog_of(&s);
    if !KINDS.contains(&kind) || !(gnum(g, "Sx") > 0.0) {
        return Value::Null;
    }
    if !(q > 0.0) {
        return json!({ "Q": 0, "T": 0, "d": 0, "captured": 0, "bypass": 0, "E": 1, "form": "weir" });
    }
    let f = |d: f64| -> f64 { sag_capacity(kind, &s, g, d, u).0 * (1.0 - clog) };
    if !(f(1e-3) >= 0.0) || clog >= 1.0 {
        return Value::Null;
    }
    let (mut lo, mut hi) = (0.0f64, 0.01f64);
    while f(hi) < q && hi < 1e4 {
        hi *= 2.0;
    }
    for _ in 0..100 {
        let m = (lo + hi) / 2.0;
        if f(m) < q {
            lo = m;
        } else {
            hi = m;
        }
    }
    let d = (lo + hi) / 2.0;
    let (gw, ga) = (gnum(g, "W"), gnum(g, "a"));
    let dep = gw > 0.0 && ga > 0.0;
    let gg = json!({ "W": jnum(if dep { gw } else { 0.0 }), "a": jnum(if dep { ga } else { 0.0 }) });
    let t = spread_of_depth(d, gnum(g, "Sx"), Some(&gg));
    let form = sag_capacity(kind, &s, g, d, u).1;
    json!({ "Q": jnum(q), "T": jnum(t), "d": jnum(d), "captured": jnum(q), "bypass": 0, "E": 1, "form": form })
}

/// `runInlet(inlet, Q, units)`: one inlet at the flow Q arriving — on grade by its location or wherever the gutter has
/// no grade (a sag); null when the gutter's cross slope or roughness cannot be worked with.
pub fn run_inlet(inlet: &Value, q: f64, units: &str) -> Value {
    let g = inlet.get("gutter").cloned().unwrap_or_else(|| json!({}));
    let sx = gnum(Some(&g), "Sx");
    let n = gnum(Some(&g), "n");
    if !(sx > 0.0) || !(n > 0.0) {
        return Value::Null;
    }
    let sag = inlet.get("location").and_then(Value::as_str) == Some("sag") || !(gnum(Some(&g), "SL") > 0.0);
    let kind = inlet.get("kind").and_then(Value::as_str).unwrap_or("");
    if sag { inlet_in_sag(kind, Some(inlet), Some(&g), q, units) } else { inlet_on_grade(kind, Some(inlet), Some(&g), q, units) }
}

/// `bypassLoop(structures)`: a structure on a loop of bypass links (each inlet's `to`), else null.
pub fn bypass_loop(structures: Option<&Value>) -> Value {
    let list: &[Value] = structures.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let mut order: Vec<String> = Vec::new();
    let mut to: Vec<(String, String)> = Vec::new();
    for s in list {
        let Some(t) = s.get("inlet").and_then(|i| i.get("to")).filter(|v| crate::js::truthy(Some(v))) else { continue };
        let id = s.get("id").map(|v| crate::js::to_js_string(v)).unwrap_or_default();
        let tv = crate::js::to_js_string(t);
        if let Some(e) = to.iter_mut().find(|(k, _)| *k == id) {
            e.1 = tv;
        } else {
            order.push(id.clone());
            to.push((id, tv));
        }
    }
    for id in &order {
        let mut seen: Vec<String> = vec![id.clone()];
        let mut c = to.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone());
        while let Some(cur) = c {
            if cur.is_empty() {
                break;
            }
            if seen.contains(&cur) {
                return json!(cur);
            }
            seen.push(cur.clone());
            c = to.iter().find(|(k, _)| *k == cur).map(|(_, v)| v.clone());
        }
    }
    Value::Null
}

fn num(v: f64, lo: f64, hi: f64, d: f64) -> f64 {
    if fin(v) && v >= lo && v <= hi { v } else { d }
}

/// `cleanInlet(o, units)`: an inlet from the project file or the UI (untrusted) — every field checked, else defaults;
/// null when it is not an inlet.
pub fn clean_inlet(o: Option<&Value>, units_in: &str) -> Value {
    let u = u_of(units_in);
    let Some(o) = o.filter(|v| v.is_object()) else { return Value::Null };
    let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
    if !KINDS.contains(&kind) {
        return Value::Null;
    }
    let d = inlet_defaults(u);
    let g = obj_or_empty(o.get("gutter"));
    let big = if u == "m" { 50.0 } else { 160.0 };
    let gw = num(gnum(Some(&g), "W"), 0.0, big, 0.0);
    let ga = num(gnum(Some(&g), "a"), 0.0, big, 0.0);
    let gn = |k: &str| num(gnum(Some(&g), k), f64::NAN, f64::NAN, f64::NAN);
    let _ = gn;
    let dg = |k: &str| gnum(Some(&d["gutter"]), k);
    let location = match o.get("location").and_then(Value::as_str) {
        Some(x) if LOCATIONS.contains(&x) => x.to_string(),
        _ => "grade".to_string(),
    };
    let to = match o.get("to") {
        Some(Value::String(s)) if crate::js::len16(s) < 40 => json!(s),
        _ => Value::Null,
    };
    json!({
        "kind": kind,
        "location": location,
        "L": jnum(num(gnum(Some(o), "L"), 0.01, big, d["L"].as_f64().unwrap_or(f64::NAN))),
        "W": jnum(num(gnum(Some(o), "W"), 0.01, big, d["W"].as_f64().unwrap_or(f64::NAN))),
        "Vo": jnum(num(gnum(Some(o), "Vo"), 0.0, 100.0, d["Vo"].as_f64().unwrap_or(f64::NAN))),
        "open": jnum(num(gnum(Some(o), "open"), 0.01, 1.0, d["open"].as_f64().unwrap_or(f64::NAN))),
        "h": jnum(num(gnum(Some(o), "h"), 0.001, big, d["h"].as_f64().unwrap_or(f64::NAN))),
        "Lc": jnum(num(gnum(Some(o), "Lc"), 0.01, big, d["Lc"].as_f64().unwrap_or(f64::NAN))),
        "clog": jnum(num(gnum(Some(o), "clog"), 0.0, 0.99, 0.0)),
        "to": to,
        "gutter": {
            "Sx": jnum(num(gnum(Some(&g), "Sx"), 0.0001, 1.0, dg("Sx"))),
            "SL": jnum(num(gnum(Some(&g), "SL"), 0.0, 1.0, dg("SL"))),
            "n": jnum(num(gnum(Some(&g), "n"), 0.001, 0.5, dg("n"))),
            "W": jnum(if ga != 0.0 { gw } else { 0.0 }),
            "a": jnum(if gw != 0.0 { ga } else { 0.0 })
        }
    })
}

//! water.js: water mains — a looped pressure network solved for heads and flows. Hazen–Williams head loss, the
//! minor-loss form K·v²/2g and the global gradient method (Todini and Pilati 1988), with the model's cleaner, the
//! pump curve and the single steady state. A calculation aid: an engineer checks every result.

use crate::js::{
    hypot, len16, lower, max, min, num_to_string, pad_start, pow, round, sign, slice16_range, str_to_number, strip_controls, to_js_string,
    trim, truthy, upper,
};
use crate::water_objects::clean_fittings;
use serde_json::{Map, Value, json};
use std::f64::consts::PI;

const G: f64 = 9.80665;
const FT: f64 = 0.3048;
const INCH: f64 = 0.0254;
const GPM: f64 = 6.30902e-5;
const LS: f64 = 1e-3;
const MM: f64 = 1e-3;
/// `PSI_PER_FT`.
pub const PSI_PER_FT: f64 = 0.433527;
/// `KPA_PER_M`.
pub const KPA_PER_M: f64 = 9.80665;
/// `LIMITS.nodes`.
pub const LIMITS_NODES: usize = 5000;
/// `LIMITS.pipes`.
pub const LIMITS_PIPES: usize = 8000;
/// `LIMITS.text`.
pub const LIMITS_TEXT: i64 = 120;
/// `LIMITS.pattern`.
pub const LIMITS_PATTERN: usize = 1000;
/// `LIMITS.curve`.
pub const LIMITS_CURVE: usize = 3;

/// `LIMITS`: the model's caps.
pub fn limits() -> Value {
    json!({ "nodes": LIMITS_NODES, "pipes": LIMITS_PIPES, "text": LIMITS_TEXT, "pattern": LIMITS_PATTERN, "curve": LIMITS_CURVE })
}

struct K {
    len: f64,
    dia: f64,
    q: f64,
    p: f64,
}

fn si(units: &str) -> K {
    if units == "m" { K { len: 1.0, dia: MM, q: LS, p: KPA_PER_M } } else { K { len: FT, dia: INCH, q: GPM, p: PSI_PER_FT / FT } }
}

/// `str(v, n)`: the string of v with the control characters as spaces, trimmed and cut to n UTF-16 units.
fn str_of(v: Option<&Value>, n: i64) -> String {
    let raw = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    };
    let cleaned = strip_controls(&raw, " ");
    slice16_range(trim(&cleaned), 0, Some(n))
}

/// `num(v, d)`: a number, or a non-blank numeric string read as a number; else d (no bool / null coercion).
fn num(v: Option<&Value>, d: Option<f64>) -> Option<f64> {
    let x = match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => {
            if trim(s).is_empty() {
                f64::NAN
            } else {
                str_to_number(s)
            }
        }
        _ => f64::NAN,
    };
    if x.is_finite() { Some(x) } else { d }
}

/// `pos(v, d)`: a positive number (else d).
fn pos(v: Option<&Value>, d: Option<f64>) -> Option<f64> {
    match num(v, None) {
        Some(x) if x > 0.0 => Some(x),
        _ => d,
    }
}

fn nval(x: Option<f64>) -> Value {
    match x {
        Some(v) if v.is_finite() => json!(v),
        _ => Value::Null,
    }
}

fn f(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// `defaults(units)`: the criteria placeholders (psi / ft / gpm or kPa / m / L/s).
pub fn defaults(units: &str) -> Value {
    if units == "m" {
        json!({ "minP": 140, "maxP": 700, "vMax": 3.0, "c": 130, "step": 3600, "duration": 24, "pattern": [] })
    } else {
        json!({ "minP": 20, "maxP": 100, "vMax": 10, "c": 130, "step": 3600, "duration": 24, "pattern": [] })
    }
}

/// `emptyWater(units)`.
pub fn empty_water(units: &str) -> Value {
    json!({ "nodes": [], "pipes": [], "settings": defaults(units) })
}

/// `cleanWater(raw, units)`: the model from a file or script (untrusted) — clamps numbers, drops what cannot be read,
/// keeps the ids unique; the fittings are the water-objects cleaner's.
pub fn clean_water(raw: Option<&Value>, units: &str) -> Value {
    let out = empty_water(units);
    let Some(raw) = raw.filter(|v| v.is_object()) else { return out };
    let d = defaults(units);
    let dg = |k: &str| d.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let s = raw.get("settings").filter(|v| truthy(Some(v))).cloned().unwrap_or_else(|| json!({}));
    let pat_src: &[Value] = s.get("pattern").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let pattern: Vec<Value> =
        pat_src.iter().take(LIMITS_PATTERN).map(|v| json!(max(0.0, num(Some(v), Some(1.0)).unwrap_or(1.0)))).collect();
    let step = max(60.0, min(86400.0, round(pos(s.get("step"), Some(dg("step"))).unwrap_or(dg("step")))));
    let duration = max(1.0, min(720.0, pos(s.get("duration"), Some(dg("duration"))).unwrap_or(dg("duration"))));
    let settings = json!({
        "minP": pos(s.get("minP"), Some(dg("minP"))),
        "maxP": pos(s.get("maxP"), Some(dg("maxP"))),
        "vMax": pos(s.get("vMax"), Some(dg("vMax"))),
        "c": min(200.0, pos(s.get("c"), Some(dg("c"))).unwrap_or(dg("c"))),
        "step": step,
        "duration": duration,
        "pattern": pattern
    });
    let mut ids: Vec<String> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let node_src: &[Value] = raw.get("nodes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for n in node_src.iter().take(LIMITS_NODES) {
        if !n.is_object() {
            continue;
        }
        let id = str_of(n.get("id"), 40);
        if id.is_empty() || ids.iter().any(|x| *x == id) {
            continue;
        }
        let Some(x) = num(n.get("x"), None) else { continue };
        let Some(y) = num(n.get("y"), None) else { continue };
        let kind = match n.get("kind").and_then(Value::as_str) {
            Some("reservoir") => "reservoir",
            Some("tank") => "tank",
            _ => "junction",
        };
        let mut m = Map::new();
        m.insert("id".into(), json!(id));
        m.insert("name".into(), json!(str_of(n.get("name"), LIMITS_TEXT)));
        m.insert("x".into(), json!(x));
        m.insert("y".into(), json!(y));
        m.insert("z".into(), nval(num(n.get("z"), None)));
        m.insert("demand".into(), json!(max(0.0, num(n.get("demand"), Some(0.0)).unwrap_or(0.0))));
        m.insert("kind".into(), json!(kind));
        if kind == "reservoir" {
            m.insert("head".into(), nval(num(n.get("head"), None)));
        }
        if kind == "tank" {
            let level0 = max(0.0, num(n.get("level"), Some(0.0)).unwrap_or(0.0));
            let min_level = max(0.0, num(n.get("minLevel"), Some(0.0)).unwrap_or(0.0));
            let max_default = max(level0, min_level + 1.0);
            let max_level = max(min_level, num(n.get("maxLevel"), Some(max_default)).unwrap_or(max_default));
            let level = min(max_level, max(min_level, level0));
            let diameter =
                pos(n.get("diameter"), Some(if units == "m" { 10.0 } else { 30.0 })).unwrap_or(if units == "m" { 10.0 } else { 30.0 });
            m.insert("level".into(), json!(level));
            m.insert("minLevel".into(), json!(min_level));
            m.insert("maxLevel".into(), json!(max_level));
            m.insert("diameter".into(), json!(diameter));
        }
        ids.push(id);
        nodes.push(Value::Object(m));
    }
    let mut pids: Vec<String> = Vec::new();
    let mut pipes: Vec<Value> = Vec::new();
    let pipe_src: &[Value] = raw.get("pipes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for p in pipe_src.iter().take(LIMITS_PIPES) {
        if !p.is_object() {
            continue;
        }
        let id = str_of(p.get("id"), 40);
        let a = str_of(p.get("a"), 40);
        let b = str_of(p.get("b"), 40);
        if id.is_empty() || pids.iter().any(|x| *x == id) || !ids.iter().any(|x| *x == a) || !ids.iter().any(|x| *x == b) || a == b {
            continue;
        }
        let kind = match p.get("kind").and_then(Value::as_str) {
            Some("pump") => "pump",
            Some("prv") => "prv",
            _ => "pipe",
        };
        let mut m = Map::new();
        m.insert("id".into(), json!(id));
        m.insert("name".into(), json!(str_of(p.get("name"), LIMITS_TEXT)));
        m.insert("a".into(), json!(a));
        m.insert("b".into(), json!(b));
        m.insert("kind".into(), json!(kind));
        m.insert("status".into(), json!(if p.get("status").and_then(Value::as_str) == Some("closed") { "closed" } else { "open" }));
        m.insert("length".into(), nval(pos(p.get("length"), None)));
        m.insert("d".into(), nval(pos(p.get("d"), None)));
        let c_raw = pos(p.get("c"), None).unwrap_or(0.0);
        let c_val = min(200.0, c_raw);
        m.insert("c".into(), if c_val != 0.0 && c_val.is_finite() { json!(c_val) } else { Value::Null });
        m.insert("minor".into(), json!(max(0.0, num(p.get("minor"), Some(0.0)).unwrap_or(0.0))));
        if kind == "pipe" {
            m.insert("check".into(), json!(p.get("check") == Some(&Value::Bool(true))));
        }
        if kind == "prv" {
            m.insert("setting".into(), json!(max(0.0, num(p.get("setting"), Some(0.0)).unwrap_or(0.0))));
        }
        if kind == "pump" {
            let curve_src: &[Value] = p.get("curve").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
            let mut cv: Vec<Value> = Vec::new();
            for r in curve_src.iter().take(LIMITS_CURVE) {
                let Some(row) = r.as_array() else { continue };
                let qv = num(row.first(), None);
                let hv = num(row.get(1), None);
                if let (Some(qv), Some(hv)) = (qv, hv) {
                    if qv >= 0.0 && hv >= 0.0 {
                        cv.push(json!([qv, hv]));
                    }
                }
            }
            m.insert("curve".into(), Value::Array(cv));
            let pp_src: &[Value] = p.get("pattern").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
            let pat: Vec<Value> = pp_src
                .iter()
                .take(LIMITS_PATTERN)
                .map(|v| json!(if num(Some(v), Some(1.0)).unwrap_or(1.0) > 0.0 { 1 } else { 0 }))
                .collect();
            m.insert("pattern".into(), Value::Array(pat));
        }
        pids.push(id);
        pipes.push(Value::Object(m));
    }
    let mut om = Map::new();
    om.insert("nodes".into(), Value::Array(nodes));
    om.insert("pipes".into(), Value::Array(pipes));
    om.insert("settings".into(), settings);
    let fit = clean_fittings(raw.get("fittings"), &Value::Object(om.clone()));
    if fit.as_array().is_some_and(|a| !a.is_empty()) {
        om.insert("fittings".into(), fit);
    }
    Value::Object(om)
}

/// `pumpCurve(curve)`: a pump curve's head at flow Q (in the caller's units): one point → shutoff 1.33334 H and 2 Q
/// at 0 head; three points → the power law H = H0 − r·Q^n through the shutoff point and the other two. Returns
/// `{ h0, r, n }` or null.
pub fn pump_curve(curve: Option<&Value>) -> Value {
    let mut c: Vec<(f64, f64)> = curve
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter_map(|r| {
            let a = r.as_array()?;
            let q = a.first()?.as_f64()?;
            let h = a.get(1)?.as_f64()?;
            Some((q, h))
        })
        .collect();
    crate::js::sort_by(&mut c, |a, b| a.0 - b.0);
    let out = if c.len() == 1 {
        let (q1, h1) = c[0];
        if !(q1 > 0.0 && h1 > 0.0) {
            None
        } else {
            let h0 = 1.33334 * h1;
            let q2 = 2.0 * q1;
            let h2 = 0.0;
            let n = libm::log((h0 - h2) / (h0 - h1)) / libm::log(q2 / q1);
            Some((h0, (h0 - h1) / pow(q1, n), n))
        }
    } else if c.len() == 3 && c[0].0 == 0.0 {
        let (q1, h1) = c[1];
        let (q2, h2) = c[2];
        let h0 = c[0].1;
        if !(h0 > h1 && h1 > h2 && q2 > q1 && q1 > 0.0) {
            None
        } else {
            let n = libm::log((h0 - h2) / (h0 - h1)) / libm::log(q2 / q1);
            Some((h0, (h0 - h1) / pow(q1, n), n))
        }
    } else if c.len() == 3 {
        let (q0, h0) = c[0];
        let (q1, h1) = c[1];
        let (q2, h2) = c[2];
        if !(h0 > h1 && h1 > h2 && q2 > q1 && q1 > q0) {
            None
        } else {
            let hh = h0;
            let n = libm::log((hh - h2) / (hh - h1)) / libm::log(q2 / q1);
            Some((hh, (hh - h1) / pow(q1, n), n))
        }
    } else {
        None
    };
    match out {
        Some((h0, r, n)) => json!({ "h0": h0, "r": r, "n": n }),
        None => Value::Null,
    }
}

/// `hwLoss(Q, L, D, C)`: Hazen–Williams in SI — head loss (m) for flow Q (m³/s) in a pipe L m long, D m wide.
pub fn hw_loss(q: f64, l: f64, d: f64, c: f64) -> f64 {
    10.67 * l * pow(q.abs(), 1.852) / (pow(c, 1.852) * pow(d, 4.871)) * sign(q)
}

#[derive(Clone)]
struct Link {
    id: String,
    kind: String,
    a: usize,
    b: usize,
    status: String,
    src_status: String,
    check: bool,
    pc: Option<(f64, f64, f64)>,
    q0: f64,
    d: f64,
    l: f64,
    c: f64,
    r: f64,
    m: f64,
    hs: f64,
    curve_q: f64,
}

fn qprv_get(map: &[(String, f64)], id: &str) -> Option<f64> {
    map.iter().find(|(k, _)| k == id).map(|(_, v)| *v)
}

fn qprv_set(map: &mut Vec<(String, f64)>, id: &str, v: f64) {
    if let Some(slot) = map.iter_mut().find(|(k, _)| k == id) {
        slot.1 = v;
    } else {
        map.push((id.to_string(), v));
    }
}

/// `solveSpd(M, diag, rows, rhs, x0)`: preconditioned conjugate gradient (Jacobi) on the sparse SPD system; dense
/// Cholesky when small.
fn solve_spd(m: usize, diag: &[f64], rows: &[Vec<(usize, f64)>], rhs: &[f64], x0: &[f64]) -> Vec<f64> {
    if m == 0 {
        return Vec::new();
    }
    if m <= 250 {
        let mut a = vec![vec![0.0f64; m]; m];
        for i in 0..m {
            a[i][i] = diag[i];
            for (j, v) in &rows[i] {
                a[i][*j] += v;
            }
        }
        for j in 0..m {
            let mut s = a[j][j];
            for k in 0..j {
                s -= a[j][k] * a[j][k];
            }
            let d = max(s, 1e-30).sqrt();
            a[j][j] = d;
            for i in (j + 1)..m {
                let mut t = a[i][j];
                for k in 0..j {
                    t -= a[i][k] * a[j][k];
                }
                a[i][j] = t / d;
            }
        }
        let mut y = vec![0.0f64; m];
        let mut x = vec![0.0f64; m];
        for i in 0..m {
            let mut t = rhs[i];
            for k in 0..i {
                t -= a[i][k] * y[k];
            }
            y[i] = t / a[i][i];
        }
        for i in (0..m).rev() {
            let mut t = y[i];
            for k in (i + 1)..m {
                t -= a[k][i] * x[k];
            }
            x[i] = t / a[i][i];
        }
        return x;
    }
    let mul = |v: &[f64], out: &mut [f64]| {
        for i in 0..m {
            let mut s = diag[i] * v[i];
            for (j, a) in &rows[i] {
                s += a * v[*j];
            }
            out[i] = s;
        }
    };
    let mut x = x0.to_vec();
    let mut r = vec![0.0f64; m];
    let mut z = vec![0.0f64; m];
    let mut p = vec![0.0f64; m];
    let mut ap = vec![0.0f64; m];
    mul(&x, &mut ap);
    for i in 0..m {
        r[i] = rhs[i] - ap[i];
    }
    for i in 0..m {
        z[i] = r[i] / diag[i];
        p[i] = z[i];
    }
    let mut rz: f64 = (0..m).map(|i| r[i] * z[i]).sum();
    let mut bn: f64 = rhs.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !(bn != 0.0) {
        bn = 1.0;
    }
    for _ in 0..2000usize.max(m * 4) {
        let rn: f64 = r.iter().map(|v| v * v).sum();
        if rn.sqrt() < 1e-13 * bn {
            break;
        }
        mul(&p, &mut ap);
        let pap: f64 = (0..m).map(|i| p[i] * ap[i]).sum();
        if !(pap > 0.0) {
            break;
        }
        let al = rz / pap;
        for i in 0..m {
            x[i] += al * p[i];
            r[i] -= al * ap[i];
            z[i] = r[i] / diag[i];
        }
        let rz2: f64 = (0..m).map(|i| r[i] * z[i]).sum();
        let be = rz2 / rz;
        rz = rz2;
        for i in 0..m {
            p[i] = z[i] + be * p[i];
        }
    }
    x
}

/// `solve(water, units, opts)`: one steady state. `opts`: mult (demand multiplier), extra { nodeId: flow in project
/// flow units } (fire flow, a draw), levels { tankId: level } (tank levels for this state), pumpOn { pumpId: bool }.
/// Returns `{ ok, converged, iterations, nodes, pipes, problems, totals, units }`.
pub fn solve(water: &Value, units: &str, opts: &Value) -> Value {
    let w = clean_water(Some(water), units);
    let k = si(units);
    let nodes: Vec<Value> = w.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let pipes: Vec<Value> = w.get("pipes").and_then(Value::as_array).cloned().unwrap_or_default();
    let s = w.get("settings").cloned().unwrap_or_else(|| defaults(units));
    let n = nodes.len();
    let idx_of = |id: &str| nodes.iter().position(|x| x.get("id").and_then(Value::as_str) == Some(id));
    let mult = opts.get("mult").and_then(Value::as_f64).unwrap_or(1.0);
    let mut problems: Vec<Value> = Vec::new();
    let z: Vec<f64> = nodes.iter().map(|nn| f(nn.get("z")).map_or(0.0, |v| v * k.len)).collect();
    for nn in nodes.iter() {
        if nn.get("z").is_none_or(Value::is_null) && nn.get("kind").and_then(Value::as_str) != Some("reservoir") {
            problems.push(json!({ "code": "noelev", "id": nn.get("id").cloned().unwrap_or(Value::Null) }));
        }
    }
    let mut fixed: Vec<Option<f64>> = vec![None; n];
    for (i, nn) in nodes.iter().enumerate() {
        let kind = nn.get("kind").and_then(Value::as_str).unwrap_or("");
        if kind == "reservoir" {
            let head = f(nn.get("head"));
            let zz = f(nn.get("z")).unwrap_or(0.0);
            fixed[i] = Some(head.unwrap_or(zz) * k.len);
        } else if kind == "tank" {
            let id = nn.get("id").and_then(Value::as_str).unwrap_or("");
            let lv = opts
                .get("levels")
                .filter(|v| v.is_object())
                .and_then(|l| l.get(id))
                .filter(|v| !v.is_null())
                .and_then(Value::as_f64)
                .or_else(|| f(nn.get("level")))
                .unwrap_or(0.0);
            fixed[i] = Some(z[i] + lv * k.len);
        }
    }
    let mut dem: Vec<f64> =
        nodes
            .iter()
            .map(|nn| {
                if nn.get("kind").and_then(Value::as_str) == Some("junction") {
                    f(nn.get("demand")).unwrap_or(0.0) * mult * k.q
                } else {
                    0.0
                }
            })
            .collect();
    if let Some(extra) = opts.get("extra").filter(|v| truthy(Some(v))).and_then(Value::as_object) {
        for (id, v) in extra {
            if let Some(i) = idx_of(id) {
                if nodes[i].get("kind").and_then(Value::as_str) == Some("junction") {
                    dem[i] += v.as_f64().unwrap_or(f64::NAN) * k.q;
                }
            }
        }
    }
    let pump_off = |id: &str| -> bool {
        opts.get("pumpOn").filter(|v| truthy(Some(v))).and_then(|m| m.get(id)).is_some_and(|v| v == &Value::Bool(false))
    };
    let mut links: Vec<Link> = Vec::new();
    for p in pipes.iter() {
        let pid = p.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let a_id = p.get("a").and_then(Value::as_str).unwrap_or("");
        let b_id = p.get("b").and_then(Value::as_str).unwrap_or("");
        let (Some(a), Some(b)) = (idx_of(a_id), idx_of(b_id)) else { continue };
        let kind = p.get("kind").and_then(Value::as_str).unwrap_or("pipe").to_string();
        let src_status = p.get("status").and_then(Value::as_str).unwrap_or("open").to_string();
        let mut lk = Link {
            id: pid.clone(),
            kind: kind.clone(),
            a,
            b,
            status: src_status.clone(),
            src_status: src_status.clone(),
            check: p.get("check") == Some(&Value::Bool(true)),
            pc: None,
            q0: 0.0,
            d: 0.0,
            l: 0.0,
            c: 0.0,
            r: 0.0,
            m: 0.0,
            hs: 0.0,
            curve_q: f64::INFINITY,
        };
        if kind == "pump" {
            let curve = p.get("curve").and_then(Value::as_array).cloned().unwrap_or_default();
            let si_curve: Vec<Value> = curve
                .iter()
                .filter_map(|r| {
                    let arr = r.as_array()?;
                    Some(json!([arr.first()?.as_f64()? * k.q, arr.get(1)?.as_f64()? * k.len]))
                })
                .collect();
            let pcj = pump_curve(Some(&Value::Array(si_curve)));
            lk.pc = pcj.as_object().and_then(|o| Some((o.get("h0")?.as_f64()?, o.get("r")?.as_f64()?, o.get("n")?.as_f64()?)));
            if lk.pc.is_none() {
                problems.push(json!({ "code": "pumpcurve", "id": pid }));
                lk.status = "closed".into();
            }
            if pump_off(&pid) {
                lk.status = "closed".into();
            }
            let idx_in_curve = min(1.0, if curve.is_empty() { 0.0 } else { (curve.len() - 1) as f64 }) as usize;
            let q0_raw = curve.get(idx_in_curve).and_then(|r| r.get(0)).and_then(Value::as_f64).map(|q| q * k.q).unwrap_or(f64::NAN);
            lk.q0 = if q0_raw != 0.0 && q0_raw.is_finite() { q0_raw } else { 0.001 };
            let cq = curve.get(idx_in_curve).and_then(|r| r.get(0)).and_then(Value::as_f64);
            lk.curve_q = match cq {
                Some(x) if x != 0.0 && !x.is_nan() => x,
                _ => f64::INFINITY,
            };
        } else {
            let len = match f(p.get("length")) {
                Some(v) => v * k.len,
                None => {
                    let ax = f(nodes[a].get("x")).unwrap_or(0.0);
                    let ay = f(nodes[a].get("y")).unwrap_or(0.0);
                    let bx = f(nodes[b].get("x")).unwrap_or(0.0);
                    let by = f(nodes[b].get("y")).unwrap_or(0.0);
                    hypot(ax - bx, ay - by) * k.len
                }
            };
            let dv = f(p.get("d")).unwrap_or(0.0) * k.dia;
            if !(dv > 0.0) {
                problems.push(json!({ "code": "nodiameter", "id": pid }));
                lk.status = "closed".into();
                lk.d = 0.1;
            } else {
                lk.d = dv;
            }
            if !(len > 0.0) {
                lk.l = 1.0;
                if kind == "pipe" {
                    problems.push(json!({ "code": "nolength", "id": pid }));
                }
            } else {
                lk.l = len;
            }
            lk.c = f(p.get("c")).filter(|c| *c != 0.0).unwrap_or_else(|| f(s.get("c")).unwrap_or(f64::NAN));
            lk.r = 10.67 * lk.l / (pow(lk.c, 1.852) * pow(lk.d, 4.871));
            lk.m = 8.0 * f(p.get("minor")).unwrap_or(0.0) / (PI * PI * G * pow(lk.d, 4.0));
            lk.q0 = PI * lk.d * lk.d / 4.0 * 0.3;
            if kind == "prv" {
                let zb = f(nodes[b].get("z")).unwrap_or(0.0);
                let setting = f(p.get("setting")).unwrap_or(0.0);
                lk.hs = zb * k.len + setting / k.p;
                lk.status = if src_status == "closed" { "closed".into() } else { "active".into() };
            }
        }
        links.push(lk);
    }
    let n_links = links.len();
    let mut q: Vec<f64> = links.iter().map(|l| if l.status == "closed" { 0.0 } else { l.q0 }).collect();
    let max_fixed = fixed.iter().filter_map(|x| *x).fold(0.0, |a, b| max(a, b));
    let mut h: Vec<f64> = (0..n).map(|i| fixed[i].unwrap_or(max_fixed)).collect();

    let qmin = 1e-7;
    let link_eval = |lk: &Link, qv: f64| -> (f64, f64) {
        if lk.kind == "pump" {
            let c = lk.pc.unwrap_or((0.0, 0.0, 0.0));
            let qq = max(qv, qmin);
            return (-(c.0 - c.1 * pow(qq, c.2)), max(c.1 * c.2 * pow(qq, c.2 - 1.0), 1e-6));
        }
        let aq = max(qv.abs(), qmin);
        let fl = (lk.r * pow(aq, 0.852) + lk.m * aq) * qv;
        (fl, max(1.852 * lk.r * pow(aq, 0.852) + 2.0 * lk.m * aq, 1e-9))
    };

    let mut converged = false;
    let mut it: usize = 0;
    let mut reach: Vec<bool> = vec![false; n];
    let mut qprv: Vec<(String, f64)> = Vec::new();
    for k_it in 1..=300usize {
        it = k_it;
        let mut fh = fixed.clone();
        for lk in links.iter() {
            if lk.kind == "prv" && lk.status == "active" {
                fh[lk.b] = Some(lk.hs);
            }
        }
        let mut pcoef = vec![0.0f64; n_links];
        let mut ycoef = vec![0.0f64; n_links];
        for (i, lk) in links.iter().enumerate() {
            if lk.kind == "prv" && lk.status == "active" {
                continue;
            }
            if lk.status == "closed" {
                pcoef[i] = 1e-8;
                ycoef[i] = q[i];
                continue;
            }
            let (fl, g) = link_eval(lk, q[i]);
            pcoef[i] = 1.0 / g;
            ycoef[i] = q[i] - fl / g;
        }
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, lk) in links.iter().enumerate() {
            if pcoef[i] > 0.0 && lk.status != "closed" {
                adj[lk.a].push(lk.b);
                adj[lk.b].push(lk.a);
            }
        }
        reach = vec![false; n];
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..n {
            if fh[i].is_some() {
                reach[i] = true;
                stack.push(i);
            }
        }
        while let Some(u) = stack.pop() {
            for &v in &adj[u] {
                if !reach[v] {
                    reach[v] = true;
                    stack.push(v);
                }
            }
        }
        let mut unk: Vec<usize> = Vec::new();
        let mut pos0 = vec![-1i64; n];
        for i in 0..n {
            if fh[i].is_none() && reach[i] {
                pos0[i] = unk.len() as i64;
                unk.push(i);
            }
        }
        let m = unk.len();
        let mut diag = vec![0.0f64; m];
        let mut rhs = vec![0.0f64; m];
        let mut rows: Vec<Vec<(usize, f64)>> = vec![Vec::new(); m];
        let mut extra = vec![0.0f64; n];
        for lk in links.iter() {
            if lk.kind == "prv" && lk.status == "active" {
                let qp = qprv_get(&qprv, &lk.id).unwrap_or(0.0);
                extra[lk.a] += qp;
            }
        }
        for j in 0..m {
            rhs[j] = -(dem[unk[j]] + extra[unk[j]]);
        }
        for (i, lk) in links.iter().enumerate() {
            if !(pcoef[i] > 0.0) {
                continue;
            }
            let ua = pos0[lk.a];
            let ub = pos0[lk.b];
            if ub >= 0 {
                let ub = ub as usize;
                diag[ub] += pcoef[i];
                rhs[ub] += ycoef[i];
                if ua >= 0 {
                    rows[ub].push((ua as usize, -pcoef[i]));
                } else if let Some(fa) = fh[lk.a] {
                    rhs[ub] += pcoef[i] * fa;
                }
            }
            if ua >= 0 {
                let ua = ua as usize;
                diag[ua] += pcoef[i];
                rhs[ua] -= ycoef[i];
                if ub >= 0 {
                    rows[ua].push((ub as usize, -pcoef[i]));
                } else if let Some(fb) = fh[lk.b] {
                    rhs[ua] += pcoef[i] * fb;
                }
            }
        }
        let x0: Vec<f64> = unk.iter().map(|&i| h[i]).collect();
        let hn = solve_spd(m, &diag, &rows, &rhs, &x0);
        for j in 0..m {
            h[unk[j]] = hn[j];
        }
        for i in 0..n {
            if let Some(fv) = fh[i] {
                h[i] = fv;
            }
        }
        let mut dq = 0.0;
        let mut sq = 0.0;
        for (i, lk) in links.iter().enumerate() {
            let qn: Option<f64> = if lk.kind == "prv" && lk.status == "active" {
                None
            } else if !reach[lk.a] && !reach[lk.b] {
                Some(0.0)
            } else if lk.status == "closed" {
                Some(0.0)
            } else {
                Some(pcoef[i] * (h[lk.a] - h[lk.b]) + ycoef[i])
            };
            if let Some(qn) = qn {
                dq += (qn - q[i]).abs();
                sq += qn.abs();
                q[i] = qn;
            }
        }
        let active_prvs: Vec<usize> = (0..n_links).filter(|&i| links[i].kind == "prv" && links[i].status == "active").collect();
        for i in active_prvs {
            let bn = links[i].b;
            let mut qp = dem[bn];
            for j in 0..n_links {
                if j == i {
                    continue;
                }
                if links[j].a == bn {
                    qp += q[j];
                }
                if links[j].b == bn {
                    qp -= q[j];
                }
            }
            let old = if q[i] == 0.0 || q[i].is_nan() { 0.0 } else { q[i] };
            dq += (qp - old).abs();
            sq += qp.abs();
            q[i] = qp;
            qprv_set(&mut qprv, &links[i].id, qp);
        }
        let mut status_changed = false;
        for i in 0..n_links {
            let lk = links[i].clone();
            if lk.src_status == "closed" {
                continue;
            }
            if lk.kind == "pump" && lk.status == "closed" && (lk.pc.is_none() || pump_off(&lk.id)) {
                continue;
            }
            let dh = h[lk.a] - h[lk.b];
            if lk.kind == "pipe" && lk.check {
                if lk.status == "open" && q[i] < -1e-9 && dh < 0.0 {
                    links[i].status = "closed".into();
                    q[i] = 0.0;
                    status_changed = true;
                } else if lk.status == "closed" && dh > 1e-9 {
                    links[i].status = "open".into();
                    status_changed = true;
                }
            } else if lk.kind == "pump" {
                if lk.status == "open" && q[i] < -1e-9 {
                    links[i].status = "closed".into();
                    q[i] = 0.0;
                    status_changed = true;
                } else if lk.status == "closed" && lk.pc.is_some() && dh + lk.pc.map(|c| c.0).unwrap_or(0.0) > 1e-6 {
                    links[i].status = "open".into();
                    q[i] = lk.q0;
                    status_changed = true;
                }
            } else if lk.kind == "prv" {
                if lk.status == "active" && q[i] < -1e-9 {
                    links[i].status = "closed".into();
                    q[i] = 0.0;
                    status_changed = true;
                } else if lk.status == "active" && h[lk.a] < lk.hs - 1e-6 {
                    links[i].status = "open".into();
                    q[i] = lk.q0;
                    status_changed = true;
                } else if lk.status == "open" && h[lk.b] > lk.hs + 1e-6 {
                    links[i].status = "active".into();
                    qprv_set(&mut qprv, &lk.id, max(0.0, q[i]));
                    status_changed = true;
                } else if lk.status == "closed" && h[lk.a] > lk.hs + 1e-6 && h[lk.b] < lk.hs {
                    links[i].status = "active".into();
                    qprv_set(&mut qprv, &lk.id, 0.0);
                    status_changed = true;
                }
            }
        }
        if !status_changed && sq > 0.0 && dq / sq < 1e-7 {
            converged = true;
            break;
        }
        if !status_changed && sq == 0.0 && it > 1 {
            converged = true;
            break;
        }
    }
    if !converged {
        it = 301;
        problems.push(json!({ "code": "noconverge", "iterations": it }));
    }
    let s_min_p = f(s.get("minP")).unwrap_or(f64::NAN);
    let s_max_p = f(s.get("maxP")).unwrap_or(f64::NAN);
    let s_vmax = f(s.get("vMax")).unwrap_or(f64::NAN);
    let mut totals_demand = 0.0;
    let mut totals_supplied = 0.0;
    let mut out_nodes = Map::new();
    let mut out_pipes = Map::new();
    for (i, nn) in nodes.iter().enumerate() {
        let connected = reach[i];
        let nid = nn.get("id").cloned().unwrap_or(Value::Null);
        let kind = nn.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
        let head = if connected { json!(h[i] / k.len) } else { Value::Null };
        let pressure = if connected && kind == "junction" { Some((h[i] - z[i]) * k.p) } else { None };
        let dv = dem[i] / k.q;
        if kind == "junction" {
            totals_demand += dv;
        }
        if kind == "junction" && !connected {
            problems.push(json!({ "code": "isolated", "id": nid.clone() }));
        }
        let mut o = Map::new();
        o.insert("head".into(), head);
        o.insert("pressure".into(), pressure.map_or(Value::Null, |p| json!(p)));
        o.insert("demand".into(), json!(dv));
        o.insert("kind".into(), json!(kind));
        o.insert("z".into(), nn.get("z").cloned().unwrap_or(Value::Null));
        let nkey = nn.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        out_nodes.insert(nkey, Value::Object(o));
        if let Some(p) = pressure {
            if p < s_min_p && dem[i] >= 0.0 {
                problems.push(json!({ "code": "lowp", "id": nid.clone(), "value": p, "limit": s_min_p }));
            }
            if p > s_max_p {
                problems.push(json!({ "code": "highp", "id": nid.clone(), "value": p, "limit": s_max_p }));
            }
            if p < 0.0 {
                problems.push(json!({ "code": "negp", "id": nid.clone(), "value": p }));
            }
        }
    }
    for (i, lk) in links.iter().enumerate() {
        let qq = q[i] / k.q;
        let hl = (h[lk.a] - h[lk.b]) / k.len;
        let mut v: Option<f64> = None;
        let mut hl1000: Option<f64> = None;
        if lk.kind != "pump" {
            let vv = q[i].abs() / (PI * lk.d * lk.d / 4.0) / k.len;
            v = Some(vv);
            if lk.kind == "pipe" {
                hl1000 = Some(hl.abs() / ((lk.l / k.len) / 1000.0));
                if vv > s_vmax {
                    problems.push(json!({ "code": "fast", "id": lk.id.clone(), "value": vv, "limit": s_vmax }));
                }
            }
        }
        let mut o = Map::new();
        o.insert("q".into(), json!(qq));
        o.insert("v".into(), v.map_or(Value::Null, |x| json!(x)));
        o.insert("hl".into(), json!(hl));
        o.insert("hl1000".into(), hl1000.map_or(Value::Null, |x| json!(x)));
        o.insert("status".into(), json!(lk.status));
        o.insert("kind".into(), json!(lk.kind));
        out_pipes.insert(lk.id.clone(), Value::Object(o));
        if lk.kind == "pump" && lk.pc.is_some() && lk.status == "open" && q[i] > 2.0 * lk.curve_q * k.q {
            problems.push(json!({ "code": "pumpfar", "id": lk.id.clone() }));
        }
    }
    for (i, nn) in nodes.iter().enumerate() {
        let kind = nn.get("kind").and_then(Value::as_str).unwrap_or("");
        if kind == "reservoir" || kind == "tank" {
            let mut inflow = 0.0;
            for (j, lk) in links.iter().enumerate() {
                if lk.b == i {
                    inflow += q[j];
                }
                if lk.a == i {
                    inflow -= q[j];
                }
            }
            let inflow_txt = inflow / k.q;
            let id = nn.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            if let Some(Value::Object(o)) = out_nodes.get_mut(&id) {
                o.insert("inflow".into(), json!(inflow_txt));
            }
            if inflow < 0.0 {
                totals_supplied -= inflow_txt;
            }
        }
    }
    let ok = converged && !problems.iter().any(|p| p.get("code").and_then(Value::as_str) == Some("noconverge"));
    json!({
        "ok": ok,
        "converged": converged,
        "iterations": it,
        "nodes": Value::Object(out_nodes),
        "pipes": Value::Object(out_pipes),
        "problems": problems,
        "totals": { "demand": totals_demand, "supplied": totals_supplied },
        "units": units
    })
}

/// The lowest pressure anywhere in a solve result and the node it is at (the iterate order of the nodes).
fn lowest_of(r: &Value) -> (f64, Option<String>) {
    let mut m = f64::INFINITY;
    let mut at: Option<String> = None;
    if let Some(obj) = r.get("nodes").and_then(Value::as_object) {
        for (id, n) in obj {
            if let Some(p) = n.get("pressure").filter(|v| !v.is_null()).and_then(Value::as_f64) {
                if p < m {
                    m = p;
                    at = Some(id.clone());
                }
            }
        }
    }
    (m, at)
}

/// `fireFlow(water, units, nodeId, { flow, residual, mult })`: the pressures with `flow` drawn at the node, and the
/// flow that brings the lowest pressure anywhere to `residual` (bisection on the draw).
pub fn fire_flow(water: &Value, units: &str, node_id: &str, opts: &Value) -> Value {
    let w = clean_water(Some(water), units);
    let d = defaults(units);
    let flow = opts.get("flow").filter(|v| !v.is_null()).and_then(Value::as_f64);
    let residual = opts.get("residual").filter(|v| !v.is_null()).and_then(Value::as_f64).unwrap_or(if units == "m" { 140.0 } else { 20.0 });
    let mult = opts.get("mult").filter(|v| !v.is_null()).and_then(Value::as_f64).unwrap_or(1.0);
    let lowest = |fdraw: f64| -> Value {
        let r = solve(&w, units, &json!({ "mult": mult, "extra": { node_id: fdraw } }));
        let (m, at) = lowest_of(&r);
        json!({ "r": r, "min": nval(Some(m)), "at": at })
    };
    let nodes = w.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let is_junction = nodes
        .iter()
        .any(|n| n.get("id").and_then(Value::as_str) == Some(node_id) && n.get("kind").and_then(Value::as_str) == Some("junction"));
    if !is_junction {
        return json!({ "error": "node" });
    }
    let at_flow = flow.map(&lowest);
    let mut lo = 0.0f64;
    let mut hi = if units == "m" { 200.0 } else { 3000.0 };
    let mut hi_r_min = lowest(hi).get("min").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let mut grow = 0;
    while hi_r_min >= residual && grow < 6 {
        grow += 1;
        lo = hi;
        hi *= 2.0;
        hi_r_min = lowest(hi).get("min").and_then(Value::as_f64).unwrap_or(f64::NAN);
    }
    let base = lowest(0.0);
    let base_min = base.get("min").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let available = if base_min >= residual {
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            let m = lowest(mid).get("min").and_then(Value::as_f64).unwrap_or(f64::NAN);
            if m >= residual {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(lo)
    } else {
        None
    };
    let at_flow_out = match at_flow {
        None => Value::Null,
        Some(l) => {
            let r = l.get("r").cloned().unwrap_or(Value::Null);
            let node_pressure = r.get("nodes").and_then(|n| n.get(node_id)).and_then(|n| n.get("pressure")).cloned().unwrap_or(Value::Null);
            let problems = r.get("problems").cloned().unwrap_or_else(|| json!([]));
            json!({
                "flow": flow,
                "minPressure": l.get("min").cloned().unwrap_or(Value::Null),
                "at": l.get("at").cloned().unwrap_or(Value::Null),
                "nodePressure": node_pressure,
                "problems": problems
            })
        }
    };
    json!({
        "atFlow": at_flow_out,
        "available": available.map_or(Value::Null, |x| json!(x)),
        "residual": residual,
        "base": nval(Some(base_min)),
        "d": d
    })
}

/// `extended(water, units, { hours, step })`: the extended period — tank levels and the demand pattern over time,
/// hourly (or `step`) hydraulic states. Tanks clamp at their limits and the step is reported as `tankfull` /
/// `tankempty`.
pub fn extended(water: &Value, units: &str, opts: &Value) -> Value {
    let w = clean_water(Some(water), units);
    let k = si(units);
    let s = w.get("settings").cloned().unwrap_or_else(|| defaults(units));
    let default_step = f(s.get("step")).unwrap_or(3600.0);
    let dt = opts.get("step").filter(|v| !v.is_null()).and_then(Value::as_f64).filter(|v| *v != 0.0).unwrap_or(default_step);
    let hours = opts.get("hours").filter(|v| !v.is_null()).and_then(Value::as_f64).unwrap_or_else(|| f(s.get("duration")).unwrap_or(24.0));
    let t_steps = round(hours * 3600.0 / dt) as i64;
    let nodes = w.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let pipes = w.get("pipes").and_then(Value::as_array).cloned().unwrap_or_default();
    let pattern: Vec<f64> =
        s.get("pattern").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_f64()).collect()).unwrap_or_default();
    let mut levels: Vec<(String, f64)> = Vec::new();
    for n in nodes.iter() {
        if n.get("kind").and_then(Value::as_str) == Some("tank") {
            let id = n.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let lv = f(n.get("level")).unwrap_or(0.0);
            levels.push((id, lv));
        }
    }
    let get_level = |levels: &[(String, f64)], id: &str| -> f64 { levels.iter().find(|(k, _)| k == id).map(|(_, v)| *v).unwrap_or(0.0) };
    let set_level = |levels: &mut Vec<(String, f64)>, id: &str, v: f64| {
        if let Some(slot) = levels.iter_mut().find(|(k, _)| k == id) {
            slot.1 = v;
        }
    };
    let mut steps: Vec<Value> = Vec::new();
    let mut problems: Vec<Value> = Vec::new();
    let mut si_step: i64 = 0;
    while si_step <= t_steps {
        let mult = if !pattern.is_empty() { pattern[(si_step as usize) % pattern.len()] } else { 1.0 };
        let mut pump_on = Map::new();
        for p in pipes.iter() {
            if p.get("kind").and_then(Value::as_str) == Some("pump") {
                let pp = p.get("pattern").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
                if !pp.is_empty() {
                    let on = pp[(si_step as usize) % pp.len()].as_f64().unwrap_or(0.0) > 0.0;
                    if let Some(pid) = p.get("id").and_then(Value::as_str) {
                        pump_on.insert(pid.to_string(), json!(on));
                    }
                }
            }
        }
        let mut lv_obj = Map::new();
        for (id, lv) in &levels {
            lv_obj.insert(id.clone(), json!(lv));
        }
        let r = solve(&w, units, &json!({ "mult": mult, "levels": Value::Object(lv_obj), "pumpOn": Value::Object(pump_on) }));
        let mut tanks = Map::new();
        for n in nodes.iter() {
            if n.get("kind").and_then(Value::as_str) == Some("tank") {
                let id = n.get("id").and_then(Value::as_str).unwrap_or("");
                let inflow = r.get("nodes").and_then(|m| m.get(id)).and_then(|m| m.get("inflow")).cloned().unwrap_or(Value::Null);
                tanks.insert(id.to_string(), json!({ "level": get_level(&levels, id), "inflow": inflow }));
            }
        }
        steps.push(json!({
            "t": (si_step as f64) * dt,
            "mult": mult,
            "nodes": r.get("nodes").cloned().unwrap_or(Value::Null),
            "pipes": r.get("pipes").cloned().unwrap_or(Value::Null),
            "tanks": Value::Object(tanks),
            "ok": r.get("ok").cloned().unwrap_or(Value::Null),
            "problems": r.get("problems").cloned().unwrap_or_else(|| json!([]))
        }));
        if si_step == t_steps {
            break;
        }
        for n in nodes.iter() {
            if n.get("kind").and_then(Value::as_str) == Some("tank") {
                let id = n.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let inflow_raw = r.get("nodes").and_then(|m| m.get(&id)).and_then(|m| m.get("inflow")).and_then(Value::as_f64);
                let inflow = match inflow_raw {
                    Some(x) if x != 0.0 && !x.is_nan() => x,
                    _ => 0.0,
                } * k.q;
                let diameter = f(n.get("diameter")).unwrap_or(if units == "m" { 10.0 } else { 30.0 });
                let area_si = PI * pow(diameter * k.len, 2.0) / 4.0;
                let mut lv = get_level(&levels, &id) + inflow * dt / area_si / k.len;
                let max_level = f(n.get("maxLevel")).unwrap_or(0.0);
                let min_level = f(n.get("minLevel")).unwrap_or(0.0);
                if lv > max_level {
                    problems.push(json!({ "code": "tankfull", "id": id, "t": ((si_step + 1) as f64) * dt }));
                    lv = max_level;
                }
                if lv < min_level {
                    problems.push(json!({ "code": "tankempty", "id": id, "t": ((si_step + 1) as f64) * dt }));
                    lv = min_level;
                }
                set_level(&mut levels, &id, lv);
            }
        }
        si_step += 1;
    }
    json!({ "steps": steps, "problems": problems, "dt": dt })
}

/// `f(v, d = 4)` of the EPANET writer: null → empty, else the number rounded to `d` decimals as text.
fn inp_num(v: Option<f64>) -> String {
    match v {
        None => String::new(),
        Some(x) => {
            if !x.is_finite() {
                "NaN".to_string()
            } else {
                num_to_string(round(x * 10000.0) / 10000.0)
            }
        }
    }
}

fn inp_f(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::Number(n)) => inp_num(n.as_f64()),
        Some(other) => inp_num(Some(str_to_number(&to_js_string(other)))),
    }
}

/// `writeInp(water, units)`: EPANET-format input text.
pub fn write_inp(water: &Value, units: &str) -> String {
    let w = clean_water(Some(water), units);
    let m = units == "m";
    let settings_c = w.get("settings").and_then(|s| f(s.get("c"))).unwrap_or(f64::NAN);
    let mut l: Vec<String> =
        vec!["[TITLE]".into(), "CadCraft water mains".into(), String::new(), "[JUNCTIONS]".into(), ";ID  Elevation  Demand".into()];
    let nodes = w.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let pipes = w.get("pipes").and_then(Value::as_array).cloned().unwrap_or_default();
    for n in nodes.iter() {
        if n.get("kind").and_then(Value::as_str) == Some("junction") {
            let z = f(n.get("z")).unwrap_or(0.0);
            l.push(format!("{}\t{}\t{}", n.get("id").and_then(Value::as_str).unwrap_or(""), inp_num(Some(z)), inp_f(n.get("demand"))));
        }
    }
    l.push(String::new());
    l.push("[RESERVOIRS]".into());
    l.push(";ID  Head".into());
    for n in nodes.iter() {
        if n.get("kind").and_then(Value::as_str) == Some("reservoir") {
            let h = f(n.get("head")).or_else(|| f(n.get("z"))).unwrap_or(0.0);
            l.push(format!("{}\t{}", n.get("id").and_then(Value::as_str).unwrap_or(""), inp_num(Some(h))));
        }
    }
    l.push(String::new());
    l.push("[TANKS]".into());
    l.push(";ID  Elevation  InitLevel  MinLevel  MaxLevel  Diameter  MinVol".into());
    for n in nodes.iter() {
        if n.get("kind").and_then(Value::as_str) == Some("tank") {
            let z = f(n.get("z")).unwrap_or(0.0);
            l.push(format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t0",
                n.get("id").and_then(Value::as_str).unwrap_or(""),
                inp_num(Some(z)),
                inp_f(n.get("level")),
                inp_f(n.get("minLevel")),
                inp_f(n.get("maxLevel")),
                inp_f(n.get("diameter"))
            ));
        }
    }
    l.push(String::new());
    l.push("[PIPES]".into());
    l.push(";ID  Node1  Node2  Length  Diameter  Roughness  MinorLoss  Status".into());
    let find_node = |id: &str| nodes.iter().find(|n| n.get("id").and_then(Value::as_str) == Some(id));
    let pipe_len = |p: &Value| -> Option<f64> {
        if let Some(v) = f(p.get("length")) {
            return Some(v);
        }
        let a = find_node(p.get("a").and_then(Value::as_str).unwrap_or(""));
        let b = find_node(p.get("b").and_then(Value::as_str).unwrap_or(""));
        let (Some(a), Some(b)) = (a, b) else { return Some(f64::NAN) };
        let ax = f(a.get("x")).unwrap_or(0.0);
        let ay = f(a.get("y")).unwrap_or(0.0);
        let bx = f(b.get("x")).unwrap_or(0.0);
        let by = f(b.get("y")).unwrap_or(0.0);
        Some(hypot(ax - bx, ay - by))
    };
    for p in pipes.iter() {
        if p.get("kind").and_then(Value::as_str) == Some("pipe") {
            let c = f(p.get("c")).unwrap_or(settings_c);
            let status = if p.get("status").and_then(Value::as_str) == Some("closed") {
                "Closed"
            } else if p.get("check") == Some(&Value::Bool(true)) {
                "CV"
            } else {
                "Open"
            };
            l.push(format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                p.get("id").and_then(Value::as_str).unwrap_or(""),
                p.get("a").and_then(Value::as_str).unwrap_or(""),
                p.get("b").and_then(Value::as_str).unwrap_or(""),
                inp_num(pipe_len(p)),
                inp_f(p.get("d")),
                inp_num(Some(c)),
                inp_f(p.get("minor")),
                status
            ));
        }
    }
    l.push(String::new());
    l.push("[PUMPS]".into());
    l.push(";ID  Node1  Node2  Parameters".into());
    let mut curves: Vec<&Value> = Vec::new();
    for p in pipes.iter() {
        if p.get("kind").and_then(Value::as_str) == Some("pump") {
            curves.push(p);
            l.push(format!(
                "{}\t{}\t{}\tHEAD C_{}",
                p.get("id").and_then(Value::as_str).unwrap_or(""),
                p.get("a").and_then(Value::as_str).unwrap_or(""),
                p.get("b").and_then(Value::as_str).unwrap_or(""),
                p.get("id").and_then(Value::as_str).unwrap_or("")
            ));
        }
    }
    l.push(String::new());
    l.push("[VALVES]".into());
    l.push(";ID  Node1  Node2  Diameter  Type  Setting  MinorLoss".into());
    for p in pipes.iter() {
        if p.get("kind").and_then(Value::as_str) == Some("prv") {
            l.push(format!(
                "{}\t{}\t{}\t{}\tPRV\t{}\t{}",
                p.get("id").and_then(Value::as_str).unwrap_or(""),
                p.get("a").and_then(Value::as_str).unwrap_or(""),
                p.get("b").and_then(Value::as_str).unwrap_or(""),
                inp_f(p.get("d")),
                inp_f(p.get("setting")),
                inp_f(p.get("minor"))
            ));
        }
    }
    l.push(String::new());
    l.push("[CURVES]".into());
    l.push(";ID  Flow  Head".into());
    for p in curves.iter() {
        let pid = p.get("id").and_then(Value::as_str).unwrap_or("");
        for row in p.get("curve").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]) {
            let q = row.get(0).and_then(Value::as_f64);
            let h = row.get(1).and_then(Value::as_f64);
            l.push(format!("C_{pid}\t{}\t{}", inp_num(q), inp_num(h)));
        }
    }
    let pattern: Vec<f64> = w
        .get("settings")
        .and_then(|s| s.get("pattern"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_f64()).collect())
        .unwrap_or_default();
    if !pattern.is_empty() {
        l.push(String::new());
        l.push("[PATTERNS]".into());
        let mut i = 0;
        while i < pattern.len() {
            let chunk: Vec<String> = pattern.iter().skip(i).take(6).map(|v| inp_num(Some(*v))).collect();
            l.push(format!("1\t{}", chunk.join("\t")));
            i += 6;
        }
    }
    let duration = w.get("settings").and_then(|s| f(s.get("duration"))).unwrap_or(f64::NAN);
    let step = w.get("settings").and_then(|s| f(s.get("step"))).unwrap_or(f64::NAN);
    let ts = round(step / 3600.0 * 100.0) / 100.0;
    let timestep = if ts >= 1.0 {
        format!("{}:00", num_to_string(round(step / 3600.0)))
    } else {
        format!("0:{}", pad_start(&num_to_string(round(step / 60.0)), 2, '0'))
    };
    l.push(String::new());
    l.push("[TIMES]".into());
    l.push(format!("Duration\t{}:00", num_to_string(duration)));
    l.push(format!("Hydraulic Timestep\t{timestep}"));
    l.push(String::new());
    l.push("[OPTIONS]".into());
    l.push(format!("Units\t{}", if m { "LPS" } else { "GPM" }));
    l.push("Headloss\tH-W".into());
    l.push("Pattern\t1".into());
    l.push(String::new());
    l.push("[COORDINATES]".into());
    l.push(";Node  X  Y".into());
    for n in nodes.iter() {
        l.push(format!("{}\t{}\t{}", n.get("id").and_then(Value::as_str).unwrap_or(""), inp_f(n.get("x")), inp_f(n.get("y"))));
    }
    l.push(String::new());
    l.push("[END]".into());
    l.push(String::new());
    l.join("\n")
}

/// The hour value of a `hh[:mm]` text (`hh(s)` in readInp): None when it does not start with digits.
fn hh_of(v: Option<&str>) -> Option<f64> {
    let s = v.unwrap_or("");
    let mut h = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            h.push(c);
        } else {
            break;
        }
    }
    if h.is_empty() {
        return None;
    }
    let rest = &s[h.len()..];
    let rest = rest.strip_prefix(':').unwrap_or(rest);
    let mut m = String::new();
    for c in rest.chars() {
        if c.is_ascii_digit() {
            m.push(c);
        } else {
            break;
        }
    }
    let hv = str_to_number(&h);
    let mv = if m.is_empty() { 0.0 } else { str_to_number(&m) };
    Some(hv + mv / 60.0)
}

fn is_ci_eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// `readInp(text)`: the EPANET-format text (untrusted). Units come from `[OPTIONS] Units` (GPM → US; LPS → SI; others
/// are named and refused). Returns `{ water, notes, units }` or `{ water: null, notes }`.
pub fn read_inp(text: &str) -> Value {
    let mut notes: Vec<String> = Vec::new();
    if len16(text) > 8 * 1024 * 1024 {
        return json!({ "water": null, "notes": ["too-big"] });
    }
    // sections: name uppercase -> rows of tokens
    let mut sec: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    let mut cur: Option<String> = None;
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let no_comment = match raw.find(';') {
            Some(i) => &raw[..i],
            None => raw,
        };
        let line = trim(no_comment);
        if line.is_empty() {
            continue;
        }
        if let Some(hdr) = line.strip_prefix('[') {
            let wlen = hdr.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').count();
            let after = &hdr[wlen.min(hdr.len())..];
            if wlen > 0 && after.starts_with(']') {
                let name = upper(&hdr[..wlen]);
                if !sec.iter().any(|(k, _)| *k == name) {
                    sec.push((name.clone(), Vec::new()));
                }
                cur = Some(name);
                continue;
            }
        }
        if let Some(cname) = &cur {
            let row: Vec<String> = line.split_whitespace().map(str::to_string).collect();
            if let Some((_, rows)) = sec.iter_mut().find(|(k, _)| k == cname) {
                rows.push(row);
            }
        }
    }
    let rows_of = |name: &str| -> &[Vec<String>] { sec.iter().find(|(k, _)| k == name).map(|(_, r)| r.as_slice()).unwrap_or(&[]) };
    let mut file_units = "GPM".to_string();
    for r in rows_of("OPTIONS") {
        if r.first().is_some_and(|x| is_ci_eq(x, "units")) {
            file_units = upper(r.get(1).filter(|s| !s.is_empty()).map(String::as_str).unwrap_or(""));
        }
    }
    for r in rows_of("OPTIONS") {
        if r.first().is_some_and(|x| is_ci_eq(x, "headloss")) {
            let hl = r.get(1).filter(|s| !s.is_empty()).map(String::as_str).unwrap_or("");
            if !is_ci_eq(hl, "H-W") {
                notes.push(format!("headloss:{}", r.get(1).map(String::as_str).unwrap_or("undefined")));
            }
        }
    }
    let is_si = file_units == "LPS";
    if !is_si && file_units != "GPM" {
        notes.push(format!("units:{file_units}"));
        return json!({ "water": null, "notes": notes });
    }
    let u = if is_si { "m" } else { "ft" };
    let mut w = empty_water(u);
    let mut xy: Vec<(String, (f64, f64))> = Vec::new();
    for r in rows_of("COORDINATES") {
        let id = r.first().cloned().unwrap_or_default();
        let x = num(r.get(1).map(|s| Value::String(s.clone())).as_ref(), Some(0.0)).unwrap_or(0.0);
        let y = num(r.get(2).map(|s| Value::String(s.clone())).as_ref(), Some(0.0)).unwrap_or(0.0);
        if let Some(slot) = xy.iter_mut().find(|(k, _)| *k == id) {
            slot.1 = (x, y);
        } else {
            xy.push((id, (x, y)));
        }
    }
    let place = |id: &str| -> (f64, f64) { xy.iter().find(|(k, _)| k == id).map(|(_, v)| *v).unwrap_or((0.0, 0.0)) };
    let tok_num = |r: &[String], i: usize, d: Option<f64>| -> Option<f64> { num(r.get(i).map(|s| Value::String(s.clone())).as_ref(), d) };
    for r in rows_of("JUNCTIONS") {
        let id = r.first().cloned().unwrap_or_default();
        let (x, y) = place(&id);
        let mut m = Map::new();
        m.insert("id".into(), json!(id));
        m.insert("name".into(), json!(""));
        m.insert("x".into(), json!(x));
        m.insert("y".into(), json!(y));
        m.insert("z".into(), json!(tok_num(r, 1, Some(0.0)).unwrap_or(0.0)));
        m.insert("demand".into(), json!(tok_num(r, 2, Some(0.0)).unwrap_or(0.0)));
        m.insert("kind".into(), json!("junction"));
        if let Some(a) = w.get_mut("nodes").and_then(Value::as_array_mut) {
            a.push(Value::Object(m));
        }
    }
    for r in rows_of("RESERVOIRS") {
        let id = r.first().cloned().unwrap_or_default();
        let (x, y) = place(&id);
        let z = tok_num(r, 1, Some(0.0)).unwrap_or(0.0);
        let mut m = Map::new();
        m.insert("id".into(), json!(id));
        m.insert("name".into(), json!(""));
        m.insert("x".into(), json!(x));
        m.insert("y".into(), json!(y));
        m.insert("z".into(), json!(z));
        m.insert("demand".into(), json!(0));
        m.insert("kind".into(), json!("reservoir"));
        m.insert("head".into(), json!(z));
        if let Some(a) = w.get_mut("nodes").and_then(Value::as_array_mut) {
            a.push(Value::Object(m));
        }
    }
    for r in rows_of("TANKS") {
        let id = r.first().cloned().unwrap_or_default();
        let (x, y) = place(&id);
        let mut m = Map::new();
        m.insert("id".into(), json!(id));
        m.insert("name".into(), json!(""));
        m.insert("x".into(), json!(x));
        m.insert("y".into(), json!(y));
        m.insert("z".into(), json!(tok_num(r, 1, Some(0.0)).unwrap_or(0.0)));
        m.insert("demand".into(), json!(0));
        m.insert("kind".into(), json!("tank"));
        m.insert("level".into(), json!(tok_num(r, 2, Some(0.0)).unwrap_or(0.0)));
        m.insert("minLevel".into(), json!(tok_num(r, 3, Some(0.0)).unwrap_or(0.0)));
        m.insert("maxLevel".into(), json!(tok_num(r, 4, Some(1.0)).unwrap_or(1.0)));
        m.insert("diameter".into(), json!(tok_num(r, 5, Some(10.0)).unwrap_or(10.0)));
        if let Some(a) = w.get_mut("nodes").and_then(Value::as_array_mut) {
            a.push(Value::Object(m));
        }
    }
    for r in rows_of("PIPES") {
        let st = upper(r.get(7).filter(|s| !s.is_empty()).map(String::as_str).unwrap_or("Open"));
        let mut m = Map::new();
        m.insert("id".into(), json!(r.first().cloned().unwrap_or_default()));
        m.insert("name".into(), json!(""));
        m.insert("a".into(), json!(r.get(1).cloned().unwrap_or_else(|| "undefined".into())));
        m.insert("b".into(), json!(r.get(2).cloned().unwrap_or_else(|| "undefined".into())));
        m.insert("kind".into(), json!("pipe"));
        m.insert("length".into(), nval(tok_num(r, 3, None)));
        m.insert("d".into(), nval(tok_num(r, 4, None)));
        m.insert("c".into(), nval(tok_num(r, 5, None)));
        m.insert("minor".into(), json!(tok_num(r, 6, Some(0.0)).unwrap_or(0.0)));
        m.insert("status".into(), json!(if st == "CLOSED" { "closed" } else { "open" }));
        m.insert("check".into(), json!(st == "CV"));
        if let Some(a) = w.get_mut("pipes").and_then(Value::as_array_mut) {
            a.push(Value::Object(m));
        }
    }
    let mut curves: Vec<(String, Vec<Value>)> = Vec::new();
    for r in rows_of("CURVES") {
        let id = r.first().cloned().unwrap_or_default();
        let q = tok_num(r, 1, Some(0.0)).unwrap_or(0.0);
        let h = tok_num(r, 2, Some(0.0)).unwrap_or(0.0);
        if let Some((_, c)) = curves.iter_mut().find(|(k, _)| *k == id) {
            c.push(json!([q, h]));
        } else {
            curves.push((id, vec![json!([q, h])]));
        }
    }
    for r in rows_of("PUMPS") {
        let head_i = r.iter().position(|x| is_ci_eq(x, "head"));
        let Some(i) = head_i else {
            notes.push(format!("pump-power:{}", r.first().cloned().unwrap_or_default()));
            continue;
        };
        let curve = r.get(i + 1).and_then(|cid| curves.iter().find(|(k, _)| k == cid)).map(|(_, c)| c.clone()).unwrap_or_default();
        let mut m = Map::new();
        m.insert("id".into(), json!(r.first().cloned().unwrap_or_default()));
        m.insert("name".into(), json!(""));
        m.insert("a".into(), json!(r.get(1).cloned().unwrap_or_else(|| "undefined".into())));
        m.insert("b".into(), json!(r.get(2).cloned().unwrap_or_else(|| "undefined".into())));
        m.insert("kind".into(), json!("pump"));
        m.insert("curve".into(), Value::Array(curve));
        m.insert("status".into(), json!("open"));
        m.insert("pattern".into(), json!([]));
        if let Some(a) = w.get_mut("pipes").and_then(Value::as_array_mut) {
            a.push(Value::Object(m));
        }
    }
    for r in rows_of("VALVES") {
        let vtype = upper(r.get(4).map(String::as_str).unwrap_or("undefined"));
        if vtype != "PRV" {
            notes.push(format!("valve:{}", r.get(4).map(String::as_str).unwrap_or("undefined")));
            continue;
        }
        let mut m = Map::new();
        m.insert("id".into(), json!(r.first().cloned().unwrap_or_default()));
        m.insert("name".into(), json!(""));
        m.insert("a".into(), json!(r.get(1).cloned().unwrap_or_else(|| "undefined".into())));
        m.insert("b".into(), json!(r.get(2).cloned().unwrap_or_else(|| "undefined".into())));
        m.insert("kind".into(), json!("prv"));
        m.insert("d".into(), nval(tok_num(r, 3, None)));
        m.insert("setting".into(), json!(tok_num(r, 5, Some(0.0)).unwrap_or(0.0)));
        m.insert("minor".into(), json!(tok_num(r, 6, Some(0.0)).unwrap_or(0.0)));
        m.insert("status".into(), json!("open"));
        if let Some(a) = w.get_mut("pipes").and_then(Value::as_array_mut) {
            a.push(Value::Object(m));
        }
    }
    let mut pat: Vec<f64> = Vec::new();
    for r in rows_of("PATTERNS") {
        for tok in r.iter().skip(1) {
            pat.push(num(Some(&Value::String(tok.clone())), Some(1.0)).unwrap_or(1.0));
        }
    }
    if !pat.is_empty() {
        if let Some(settings) = w.get_mut("settings").and_then(Value::as_object_mut) {
            settings.insert("pattern".into(), json!(pat));
        }
    }
    let mut pat_step = 0.0f64;
    for r in rows_of("TIMES") {
        let k = lower(r.first().map(String::as_str).unwrap_or(""));
        let has_timestep = r.get(1).is_some_and(|s| lower(s).contains("timestep"));
        if k == "duration" {
            let d = w.get("settings").and_then(|s| f(s.get("duration"))).unwrap_or(24.0);
            let hv = hh_of(r.get(1).map(String::as_str)).filter(|v| *v != 0.0).unwrap_or(d);
            if let Some(settings) = w.get_mut("settings").and_then(Value::as_object_mut) {
                settings.insert("duration".into(), json!(hv));
            }
        }
        if k == "hydraulic" && has_timestep {
            if let Some(h) = hh_of(r.get(2).map(String::as_str)).filter(|v| *v != 0.0) {
                if let Some(settings) = w.get_mut("settings").and_then(Value::as_object_mut) {
                    settings.insert("step".into(), json!(round(h * 3600.0)));
                }
            }
        }
        if k == "pattern" && has_timestep {
            if let Some(h) = hh_of(r.get(2).map(String::as_str)).filter(|v| *v != 0.0) {
                pat_step = round(h * 3600.0);
            }
        }
    }
    let step_now = w.get("settings").and_then(|s| f(s.get("step"))).unwrap_or(f64::NAN);
    let pat_len = w.get("settings").and_then(|s| s.get("pattern")).and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    if pat_step != 0.0 && pat_len > 0 && pat_step != step_now && step_now.is_finite() && step_now != 0.0 && pat_step % step_now == 0.0 {
        let n = (pat_step / step_now) as usize;
        if let Some(pat_arr) = w.get_mut("settings").and_then(|s| s.get_mut("pattern")).and_then(Value::as_array_mut) {
            let old = std::mem::take(pat_arr);
            for v in old {
                for _ in 0..n {
                    pat_arr.push(v.clone());
                }
            }
        }
    }
    let water = clean_water(Some(&w), u);
    json!({ "water": water, "notes": notes, "units": u })
}

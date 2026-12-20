//! water.js: water mains — a looped pressure network solved for heads and flows. Hazen–Williams head loss, the
//! minor-loss form K·v²/2g and the global gradient method (Todini and Pilati 1988), with the model's cleaner, the
//! pump curve and the single steady state. A calculation aid: an engineer checks every result.

use crate::js::{hypot, max, min, pow, round, sign, slice16_range, str_to_number, strip_controls, to_js_string, trim, truthy};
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

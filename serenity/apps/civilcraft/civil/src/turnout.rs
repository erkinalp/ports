//! turnout.js (0.8 CV.1): railway turnouts, crossovers and clearance envelopes — the plan geometry from the published
//! maths (Hay; Profillidis), the diverging speed, the curve allowance, the envelope at one station, and the polygon
//! tests the clearance check uses (`pip`, `segX`, `overlap`, `clashes`, `minSpacing`). Lengths in the caller's unit;
//! speeds in km/h. Every limit is a placeholder the person sets from their railway's standard.

use crate::js::{jnum, max, min};
use serde_json::{Value, json};

const EPS: f64 = 1e-14;

fn num(v: Option<&Value>, d: f64) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(d)
}

fn opt_num(v: Option<&Value>, d: Option<f64>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => d,
        Some(x) => Some(x.as_f64().unwrap_or(f64::NAN)),
    }
}

/// `frogAngle(n)`: the frog angle θ = 2·atan(1 / (2N)).
pub fn frog_angle(n: f64) -> f64 {
    2.0 * (1.0 / (2.0 * n)).atan()
}

/// `frogNumber(theta)`: N = ½·cot(θ/2).
pub fn frog_number(theta: f64) -> f64 {
    0.5 / (theta / 2.0).tan()
}

fn pt(x: f64, y: f64) -> Value {
    json!({ "x": jnum(x), "y": jnum(y) })
}

/// `turnout({ n, gauge, switchLength, switchAngle, side, step, heelSpread })`: the plan of a turnout — a straight switch
/// of length s at the switch angle β (the default 0.0143, or the heel spread's angle), then the circular closure of
/// radius R to the theoretical frog point (θ from the frog number) with the diverging centreline g = gauge off the
/// straight; `{ ok, n, theta, beta, R, lead, tfp, heel, centre, length, side, gauge, problems }` or `{ ok: false,
/// problems: [{ code: 'tur.geometry', theta, beta }] }`.
pub fn turnout(opts: &Value) -> Value {
    let n = num(opts.get("n"), f64::NAN);
    let gauge = num(opts.get("gauge"), 1.435);
    let switch_length = num(opts.get("switchLength"), 6.1);
    let switch_angle = opt_num(opts.get("switchAngle"), None);
    let heel_spread = opt_num(opts.get("heelSpread"), None);
    let side = opts.get("side").and_then(Value::as_str).unwrap_or("L").to_string();
    let step = num(opts.get("step"), 0.25);
    let theta = frog_angle(n);
    let beta = match (switch_angle, heel_spread) {
        (Some(a), _) => a,
        (None, Some(h)) => (h / switch_length).asin(),
        _ => 0.0143,
    };
    let denom = beta.cos() - theta.cos();
    if !(gauge > switch_length * beta.sin()) || !(denom > 0.0) || beta >= theta {
        return json!({ "ok": false, "problems": [{ "code": "tur.geometry", "theta": jnum(theta), "beta": jnum(beta) }] });
    }
    let r = (gauge - switch_length * beta.sin()) / denom;
    let lead = switch_length * beta.cos() + r * (theta.sin() - beta.sin());
    let sg = if side == "R" { -1.0 } else { 1.0 };
    let mut pts: Vec<Value> = vec![pt(0.0, 0.0)];
    let ns = max(1.0, (switch_length / step).ceil()) as usize;
    for i in 1..=ns {
        let s = (switch_length * i as f64) / ns as f64;
        pts.push(pt(s * beta.cos(), sg * s * beta.sin()));
    }
    let hx = switch_length * beta.cos();
    let hy = switch_length * beta.sin();
    let arc = r * (theta - beta);
    let na = max(2.0, (arc / step).ceil()) as usize;
    for i in 1..=na {
        let a = beta + ((theta - beta) * i as f64) / na as f64;
        pts.push(pt(hx + r * (a.sin() - beta.sin()), sg * (hy + r * (beta.cos() - a.cos()))));
    }
    let tfp = pts.last().cloned().unwrap_or_else(|| pt(0.0, 0.0));
    json!({
        "ok": true, "n": jnum(n), "theta": jnum(theta), "beta": jnum(beta), "R": jnum(r), "lead": jnum(lead),
        "tfp": tfp, "heel": pt(hx, sg * hy), "centre": pts, "length": jnum(switch_length + arc),
        "side": side, "gauge": jnum(gauge), "problems": []
    })
}

/// `crossover({ spacing, ...turnout })`: two turnouts facing each other between parallel tracks `spacing` apart, a
/// straight at θ between: c = 2g + t·sinθ; `{ ok, turnout, straight, length, spacing, problems }` (ok when the
/// straight is not negative, else `{ code: 'tur.spacing', min: 2·gauge }`).
pub fn crossover(opts: &Value) -> Value {
    let spacing = num(opts.get("spacing"), f64::NAN);
    let mut rest = opts.as_object().cloned().unwrap_or_default();
    rest.remove("spacing");
    let t = turnout(&Value::Object(rest));
    if t.get("ok") != Some(&Value::Bool(true)) {
        let problems = t.get("problems").cloned().unwrap_or_else(|| json!([]));
        return json!({ "ok": false, "turnout": t, "problems": problems });
    }
    let theta = num(t.get("theta"), f64::NAN);
    let gauge = num(t.get("gauge"), f64::NAN);
    let lead = num(t.get("lead"), f64::NAN);
    let straight = (spacing - 2.0 * gauge) / theta.sin();
    let length = 2.0 * lead + straight * theta.cos();
    let ok = straight >= 0.0;
    let problems = if ok { json!([]) } else { json!([{ "code": "tur.spacing", "min": jnum(2.0 * gauge) }]) };
    json!({ "ok": ok, "turnout": t, "straight": jnum(straight), "length": jnum(length), "spacing": jnum(spacing), "problems": problems })
}

/// `divergingSpeed(R, { cant, deficiency, rail })`: V(km/h) = √(R·(E + D) / (rail / 127.12)) (1500 mm → 11.8).
pub fn diverging_speed(r: f64, opts: Option<&Value>) -> f64 {
    let cant = num(opts.and_then(|o| o.get("cant")), 0.0);
    let deficiency = num(opts.and_then(|o| o.get("deficiency")), 100.0);
    let rail = num(opts.and_then(|o| o.get("rail")), 1500.0);
    ((r * (cant + deficiency)) / (rail / 127.12)).sqrt()
}

/// `curveAllowance({ radius, length, bogie })`: the middle's throw inward b² / 8R and the ends' outward (L² − b²) / 8R.
pub fn curve_allowance(radius: f64, length: f64, bogie: f64) -> (f64, f64) {
    ((bogie * bogie) / (8.0 * radius), (length * length - bogie * bogie) / (8.0 * radius))
}

/// `envelopeAt({ outline, radius, cant, base, length, bogie, curve, lowRail })`: the structure gauge or vehicle outline
/// at one station of a curve — tilted about the lower rail by the cant (mm over `base` mm; the low rail at ±base/2000
/// metres unless given) and the points on the inside pushed in / on the outside pushed out by the curve allowance.
pub fn envelope_at(opts: &Value) -> Vec<Value> {
    let outline: Vec<(f64, f64)> = opts
        .get("outline")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|p| (num(p.get("o"), f64::NAN), num(p.get("z"), f64::NAN))).collect())
        .unwrap_or_default();
    let radius = match opts.get("radius") {
        None | Some(Value::Null) => f64::INFINITY,
        Some(v) => v.as_f64().unwrap_or(f64::NAN),
    };
    let cant = num(opts.get("cant"), 0.0);
    let base = num(opts.get("base"), 1500.0);
    let length = num(opts.get("length"), 0.0);
    let bogie = num(opts.get("bogie"), 0.0);
    let curve = opts.get("curve").and_then(Value::as_str).unwrap_or("R");
    let low_rail = opt_num(opts.get("lowRail"), None);
    let tilt = min(1.0, cant / base).asin();
    let (cos, sin) = (tilt.cos(), tilt.sin());
    let sg = if curve == "R" { 1.0 } else { -1.0 };
    let pivot = low_rail.unwrap_or(sg * base / 2000.0);
    let (inside, outside) =
        if radius.is_finite() && length != 0.0 && !length.is_nan() { curve_allowance(radius, length, bogie) } else { (0.0, 0.0) };
    outline
        .into_iter()
        .map(|(po, pz)| {
            let dx = po - pivot;
            let ro = pivot + dx * cos + sg * pz * sin;
            let rz = pz * cos - sg * dx * sin;
            let to_inside = sg * po > 0.0;
            let shift = if po == 0.0 {
                0.0
            } else if to_inside {
                sg * inside
            } else {
                -sg * outside
            };
            json!({ "o": jnum(ro + shift), "z": jnum(rz) })
        })
        .collect()
}

/// `pip(p, poly)`: the even-odd point-in-polygon test in the (o, z) section.
pub fn pip(p: (f64, f64), poly: &[(f64, f64)]) -> bool {
    let mut c = false;
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (pi, pj) = (poly[i], poly[j]);
        if (pi.1 > p.1) != (pj.1 > p.1) && p.0 < ((pj.0 - pi.0) * (p.1 - pi.1)) / (pj.1 - pi.1) + pi.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// `segX(a, b, c, d)`: whether the segments ab and cd cross (touching included).
pub fn seg_x(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let (rx, rz) = (b.0 - a.0, b.1 - a.1);
    let (sx, sz) = (d.0 - c.0, d.1 - c.1);
    let den = rx * sz - rz * sx;
    if den.abs() < EPS {
        return false;
    }
    let t = ((c.0 - a.0) * sz - (c.1 - a.1) * sx) / den;
    let u = ((c.0 - a.0) * rz - (c.1 - a.1) * rx) / den;
    (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)
}

/// `overlap(A, B)`: whether two polygons touch or overlap — a vertex of one inside the other, or an edge crossing.
pub fn overlap(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    if a.iter().any(|p| pip(*p, b)) || b.iter().any(|p| pip(*p, a)) {
        return true;
    }
    let (na, nb) = (a.len(), b.len());
    if na == 0 || nb == 0 {
        return false;
    }
    for i in 0..na {
        for j in 0..nb {
            if seg_x(a[i], a[(i + 1) % na], b[j], b[(j + 1) % nb]) {
                return true;
            }
        }
    }
    false
}

/// The `{ o, z }` points of a JSON polygon (`o.poly || o.pts || o`).
pub fn points_of(v: &Value) -> Vec<(f64, f64)> {
    let arr = match v {
        Value::Array(a) => a,
        Value::Object(o) => match o.get("poly").or_else(|| o.get("pts")) {
            Some(Value::Array(a)) => a,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    arr.iter().map(|p| (num(p.get("o"), f64::NAN), num(p.get("z"), f64::NAN))).collect()
}

/// `clashes(poly, obstacles)`: the indexes of the obstacles the polygon touches (`obstacles[i]` an object with `poly`
/// or `pts`, or a point array).
pub fn clashes(poly: &[(f64, f64)], obstacles: &Value) -> Vec<usize> {
    let list: &[Value] = obstacles.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let mut hit = Vec::new();
    for (k, o) in list.iter().enumerate() {
        if overlap(poly, &points_of(o)) {
            hit.push(k);
        }
    }
    hit
}

/// `minSpacing(A, B, hi)`: the least track-centre spacing at which two envelopes (A left, B shifted right) do not
/// overlap, by bisection; Infinity when they still overlap at `hi`.
pub fn min_spacing(a: &[(f64, f64)], b: &[(f64, f64)], hi: f64) -> f64 {
    let shift = |p: &[(f64, f64)], d: f64| -> Vec<(f64, f64)> { p.iter().map(|q| (q.0 + d, q.1)).collect() };
    if overlap(a, &shift(b, hi)) {
        return f64::INFINITY;
    }
    let (mut lo, mut up) = (0.0f64, hi);
    for _ in 0..60 {
        let m = (lo + up) / 2.0;
        if overlap(a, &shift(b, m)) {
            lo = m;
        } else {
            up = m;
        }
    }
    up
}

//! pv/pv.js (0.8 EG.15): the PV module table — `STARTER_MODULE` (labelled generic values, not a maker's datasheet) and
//! `cleanModule` (a module row made safe: positive numbers, Vmp < Voc, Imp < Isc, coefficients in a sane range).

use crate::js::{int32, jnum, max, min, round, string_or_empty, to_number, truthy};
use serde_json::{Map, Value, json};

pub const POS: [&str; 8] = ["wp", "voc", "vmp", "isc", "imp", "noct", "lengthMm", "widthMm"];

/// `STARTER_MODULE`: a generic ~400 Wp module (typical values, not from any maker's datasheet).
pub fn starter_module() -> Value {
    json!({
        "id": "starter-400",
        "name": "Generic 400 Wp (starter values, not a maker's datasheet)",
        "starter": true,
        "wp": 400, "voc": 49.5, "vmp": 41.0, "isc": 10.3, "imp": 9.76,
        "betaVoc": -0.0028, "betaVmp": -0.003, "gammaPmax": -0.0035, "alphaIsc": 0.0005,
        "noct": 45, "lengthMm": 1722, "widthMm": 1134, "thicknessMm": 30, "iamB0": 0.05
    })
}

/// `STARTER_INVERTER`: a generic 5 kW string inverter (starter values, not a maker's datasheet).
pub fn starter_inverter() -> Value {
    json!({
        "id": "starter-5k",
        "name": "Generic 5 kW inverter (starter values, not a maker's datasheet)",
        "starter": true,
        "pacKw": 5, "vdcMax": 600, "mpptMin": 120, "mpptMax": 500, "mppts": 2, "idcMax": 13, "iscMax": 18, "eta": 0.97, "vac": 240, "phases": 1
    })
}

fn clip(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}

/// `cleanModule(m)` → `{ ok, module, errors: [key] }`.
pub fn clean_module(m: Option<&Value>) -> Value {
    let mut errors: Vec<String> = Vec::new();
    let empty = Map::new();
    let m = m.and_then(Value::as_object).unwrap_or(&empty);
    let id = clip(&string_or_empty(m.get("id")), 60);
    let name_raw = match m.get("name") {
        None | Some(Value::Null) => m.get("id"),
        Some(_) => m.get("name"),
    };
    let name = clip(&string_or_empty(name_raw), 120);
    let starter = truthy(m.get("starter"));
    let mut o = Map::new();
    o.insert("id".into(), Value::String(id.clone()));
    o.insert("name".into(), Value::String(name));
    o.insert("starter".into(), Value::Bool(starter));
    for k in POS {
        let v = to_number(m.get(k).unwrap_or(&Value::Null));
        if !(v > 0.0) || !v.is_finite() {
            errors.push(k.to_string());
        }
        o.insert(k.into(), jnum(v));
    }
    let th = to_number(m.get("thicknessMm").unwrap_or(&Value::Null));
    o.insert("thicknessMm".into(), jnum(if th > 0.0 { th } else { 30.0 }));
    let coef = |k: &str, lo: f64, hi: f64, d: f64, errors: &mut Vec<String>, o: &mut Map<String, Value>| {
        let raw = m.get(k);
        let v = match raw {
            None | Some(Value::Null) => d,
            Some(Value::String(s)) if s.is_empty() => d,
            Some(x) => to_number(x),
        };
        if !v.is_finite() || v < lo || v > hi {
            errors.push(k.to_string());
        }
        o.insert(k.into(), jnum(v));
    };
    coef("betaVoc", -0.01, 0.0, -0.0028, &mut errors, &mut o);
    coef("gammaPmax", -0.01, 0.0, -0.0035, &mut errors, &mut o);
    coef("alphaIsc", 0.0, 0.01, 0.0005, &mut errors, &mut o);
    let bv_default = match m.get("betaVoc") {
        None | Some(Value::Null) => -0.0028,
        Some(Value::String(s)) if s.is_empty() => -0.0028,
        Some(x) => {
            let n = to_number(x);
            if n.is_finite() { n } else { -0.0028 }
        }
    };
    coef("betaVmp", -0.01, 0.0, bv_default, &mut errors, &mut o);
    coef("iamB0", 0.0, 0.3, 0.05, &mut errors, &mut o);
    if id.is_empty() {
        errors.push("id".into());
    }
    let f = |k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    if f("vmp") >= f("voc") {
        errors.push("vmp".into());
    }
    if f("imp") >= f("isc") {
        errors.push("imp".into());
    }
    json!({ "ok": errors.is_empty(), "module": Value::Object(o), "errors": errors })
}

/// `cleanModules(list)` → `{ modules, errors: [{ index, id, keys }] }`: rows that fail are left out and listed, and a
/// duplicate id is a `duplicate` error.
pub fn clean_modules(list: Option<&Value>) -> Value {
    let mut modules: Vec<Value> = Vec::new();
    let mut errors: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (index, m) in crate::js::arr(list).iter().enumerate() {
        let c = clean_module(Some(m));
        let id = c["module"]["id"].as_str().unwrap_or("").to_string();
        if c["ok"] == json!(true) {
            if seen.iter().any(|x| x == &id) {
                errors.push(json!({ "index": index, "id": id, "keys": ["duplicate"] }));
                continue;
            }
            seen.push(id);
            modules.push(c["module"].clone());
        } else {
            errors.push(json!({ "index": index, "id": id, "keys": c["errors"] }));
        }
    }
    json!({ "modules": modules, "errors": errors })
}

/// A site's plan frame: the north unit vector (the site's own `north`, else plan north) and east (north turned right).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub north: [f64; 2],
    pub east: [f64; 2],
}

/// `frameOf(site)`.
pub fn frame_of(site: Option<&Value>) -> Frame {
    let n = site
        .and_then(|s| s.get("north"))
        .and_then(Value::as_array)
        .map(|a| [a.first().and_then(Value::as_f64).unwrap_or(f64::NAN), a.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN)])
        .filter(|n| n[0].hypot(n[1]) > 1e-9)
        .unwrap_or([0.0, 1.0]);
    let l = n[0].hypot(n[1]);
    let north = [n[0] / l, n[1] / l];
    Frame { north, east: [north[1], -north[0]] }
}

/// `bearing(az, site)`: the horizontal unit vector of compass bearing `az` degrees.
pub fn bearing(az: f64, site: Option<&Value>) -> [f64; 3] {
    let f = frame_of(site);
    let a = az * std::f64::consts::PI / 180.0;
    [f.north[0] * a.cos() + f.east[0] * a.sin(), f.north[1] * a.cos() + f.east[1] * a.sin(), 0.0]
}

/// `planeNormal(tilt, az, site)`: the unit normal out of a plane tilted `tilt` degrees from horizontal facing `az`.
pub fn plane_normal(tilt: f64, az: f64, site: Option<&Value>) -> [f64; 3] {
    let h = bearing(az, site);
    let t = tilt * std::f64::consts::PI / 180.0;
    let s = t.sin();
    [h[0] * s, h[1] * s, t.cos()]
}

/// `tiltAzimuthOf(n, site)` → `{ tilt, azimuth (0..360, null for a flat plane), flat }`.
pub fn tilt_azimuth_of(n: [f64; 3], site: Option<&Value>) -> Value {
    let f = frame_of(site);
    let tilt = (crate::js::max(-1.0, crate::js::min(1.0, n[2]))).acos() * 180.0 / std::f64::consts::PI;
    if tilt < 0.5 {
        return json!({ "tilt": jnum(tilt), "azimuth": null, "flat": true });
    }
    let east = n[0] * f.east[0] + n[1] * f.east[1];
    let north = n[0] * f.north[0] + n[1] * f.north[1];
    let az = (east.atan2(north) * 180.0 / std::f64::consts::PI + 360.0) % 360.0;
    json!({ "tilt": jnum(tilt), "azimuth": jnum(az), "flat": false })
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `basisOf(tilt, az, site)`: `{ n, u, v }` — out of the plane, along its horizontal edge, up the slope (flat: u east,
/// v north).
pub fn basis_of(tilt: f64, az: f64, site: Option<&Value>) -> Value {
    let f = frame_of(site);
    if tilt < 0.5 {
        return json!({ "n": [0.0, 0.0, 1.0], "u": [f.east[0], f.east[1], 0.0], "v": [f.north[0], f.north[1], 0.0] });
    }
    let h = bearing(az, site);
    let b = tilt * std::f64::consts::PI / 180.0;
    json!({
        "n": [jnum(h[0] * b.sin()), jnum(h[1] * b.sin()), jnum(b.cos())],
        "u": [jnum(-h[1]), jnum(h[0]), jnum(0.0)],
        "v": [jnum(-h[0] * b.cos()), jnum(-h[1] * b.cos()), jnum(b.sin())]
    })
}

/// `basisOfNormal(n, site)`: the basis from an exact unit normal (a nearly flat normal gives the flat basis).
pub fn basis_of_normal(n: [f64; 3], site: Option<&Value>) -> Value {
    let f = frame_of(site);
    let h = n[0].hypot(n[1]);
    if h < 0.0087 {
        return json!({ "n": [0.0, 0.0, 1.0], "u": [f.east[0], f.east[1], 0.0], "v": [f.north[0], f.north[1], 0.0] });
    }
    let u = [-n[1] / h, n[0] / h, 0.0];
    let v = cross3(n, u);
    json!({ "n": [jnum(n[0]), jnum(n[1]), jnum(n[2])], "u": [jnum(u[0]), jnum(u[1]), jnum(u[2])], "v": [jnum(v[0]), jnum(v[1]), jnum(v[2])] })
}

const CSV_COLS: [&str; 15] = [
    "id",
    "name",
    "wp",
    "voc",
    "vmp",
    "isc",
    "imp",
    "beta_voc_pct",
    "beta_vmp_pct",
    "gamma_pmax_pct",
    "alpha_isc_pct",
    "noct",
    "length_mm",
    "width_mm",
    "thickness_mm",
];

fn csv_cell(v: &str) -> String {
    let mut s = v.to_string();
    // pv.js's own csvCell: a plain number (e.g. -0.28) is never prefixed; `'*` then a formula char is.
    let formula = s.trim_start_matches('\'').starts_with(['=', '+', '-', '@', '\t', '\r']);
    let number = {
        let t = s.strip_prefix('-').unwrap_or(&s);
        let (mant, exp) = match t.find(['e', 'E']) {
            Some(i) => (&t[..i], Some(&t[i + 1..])),
            None => (t, None),
        };
        let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
        let mant_ok = match mant.split_once(['.', ',']) {
            Some((a, b)) => digits(a) && digits(b),
            None => digits(mant),
        };
        let exp_ok = exp.is_none_or(|e| {
            let e = e.strip_prefix(['+', '-']).unwrap_or(e);
            digits(e)
        });
        mant_ok && exp_ok
    };
    if formula && !number {
        s = format!("'{s}");
    }
    if s.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

fn num_str(x: f64) -> String {
    crate::js::to_js_string(&jnum(x))
}

/// `modulesCsv(list)`: the module table as CSV text (a leading `'` protects a cell starting with `= + - @`).
pub fn modules_csv(list: &[Value]) -> String {
    let mut rows: Vec<String> = vec![CSV_COLS.join(",")];
    for m in list {
        let f = |k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let bv = if m.get("betaVmp").is_none_or(Value::is_null) { f("betaVoc") } else { f("betaVmp") };
        let cols = [
            string_or_empty(m.get("id")),
            string_or_empty(m.get("name")),
            num_str(f("wp")),
            num_str(f("voc")),
            num_str(f("vmp")),
            num_str(f("isc")),
            num_str(f("imp")),
            num_str(f("betaVoc") * 100.0),
            num_str(bv * 100.0),
            num_str(f("gammaPmax") * 100.0),
            num_str(f("alphaIsc") * 100.0),
            num_str(f("noct")),
            num_str(f("lengthMm")),
            num_str(f("widthMm")),
            num_str(f("thicknessMm")),
        ];
        rows.push(cols.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
    }
    rows.join("\n")
}

/// `csvLine(line)`: one CSV line's cells (quotes and doubled quotes).
fn csv_line(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if q {
            if c == '"' && chars.get(i + 1) == Some(&'"') {
                cur.push('"');
                i += 1;
            } else if c == '"' {
                q = false;
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            q = true;
        } else if c == ',' {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
        i += 1;
    }
    out.push(cur);
    out
}

/// `parseModulesCsv(text)`: `{ modules, errors }` from CSV text with the header of `modulesCsv` (at least id, wp, voc,
/// vmp, isc, imp, length_mm, width_mm, noct).
pub fn parse_modules_csv(text: &str) -> Value {
    let cols_err = json!({ "modules": [], "errors": [{ "index": 0, "id": "", "keys": ["columns"] }] });
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = body.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 {
        return cols_err;
    }
    let head: Vec<String> = csv_line(lines[0]).iter().map(|h| h.trim().to_lowercase()).collect();
    let need = ["id", "wp", "voc", "vmp", "isc", "imp", "length_mm", "width_mm", "noct"];
    if need.iter().any(|k| !head.iter().any(|h| h == k)) {
        return cols_err;
    }
    let mut rows: Vec<Value> = Vec::new();
    for l in lines.iter().skip(1).take(2000) {
        let c = csv_line(l);
        let g = |k: &str| -> Option<String> {
            let i = head.iter().position(|h| h == k)?;
            let v = c.get(i)?.clone();
            if k == "id" || k == "name" {
                if let Some(rest) = v.strip_prefix('\'') {
                    let mut r = rest;
                    while let Some(t) = r.strip_prefix('\'') {
                        r = t;
                    }
                    if r.starts_with(['=', '+', '-', '@', '\t', '\r']) {
                        return Some(rest.to_string());
                    }
                }
                Some(v)
            } else {
                Some(v)
            }
        };
        let val = |k: &str| -> Value { g(k).map_or(Value::Null, Value::String) };
        let pct = |k: &str| -> Value {
            match g(k) {
                Some(s) if !s.is_empty() => jnum(to_number(&Value::String(s)) / 100.0),
                _ => Value::Null,
            }
        };
        rows.push(json!({
            "id": val("id"), "name": val("name"), "wp": val("wp"), "voc": val("voc"), "vmp": val("vmp"), "isc": val("isc"), "imp": val("imp"),
            "betaVoc": pct("beta_voc_pct"), "betaVmp": pct("beta_vmp_pct"), "gammaPmax": pct("gamma_pmax_pct"), "alphaIsc": pct("alpha_isc_pct"),
            "noct": val("noct"), "lengthMm": val("length_mm"), "widthMm": val("width_mm"), "thicknessMm": val("thickness_mm")
        }));
    }
    clean_modules(Some(&Value::Array(rows)))
}

/// `arrayKwp(modules, module)`: the array's kWp, rounded to 2 decimals.
pub fn array_kwp(modules: &[Value], module: &Value) -> f64 {
    let wp = module.get("wp").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let x = (modules.len() as f64) * wp / 1000.0;
    (x * 100.0).round() / 100.0
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add3(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit3(a: [f64; 3]) -> [f64; 3] {
    let l = a[0].hypot(a[1]).hypot(a[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}
fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

struct FaceCluster {
    n0: [f64; 3],
    m0: [f64; 3],
    nsum: [f64; 3],
    msum: [f64; 3],
    area: f64,
    tris: Vec<f64>,
}

/// `roofFaces(tris, site, opts)` (pv.js): the upward planes of placed triangles (flat `[x0,y0,z0, x1,y1,z1, …]` in mm) →
/// the faces, biggest first, each `{ id, normal, basis, tilt, azimuth, flat, areaM2, centroid, tris }`.
pub fn roof_faces(
    tris: &[f64],
    site: Option<&Value>,
    min_area_m2: Option<f64>,
    max_tilt: Option<f64>,
    angle_tol: Option<f64>,
    offset_tol: Option<f64>,
) -> Vec<Value> {
    let min_area_m2 = min_area_m2.unwrap_or(0.5);
    let max_tilt = max_tilt.unwrap_or(80.0);
    let angle_tol = angle_tol.unwrap_or(0.5);
    let offset_tol = offset_tol.unwrap_or(30.0);
    let cos_max = (max_tilt * std::f64::consts::PI / 180.0).cos();
    let cos_tol = (angle_tol * std::f64::consts::PI / 180.0).cos();
    let mut clusters: Vec<FaceCluster> = Vec::new();
    let mut i = 0usize;
    while i + 8 < tris.len() {
        let a = [tris[i], tris[i + 1], tris[i + 2]];
        let b = [tris[i + 3], tris[i + 4], tris[i + 5]];
        let c = [tris[i + 6], tris[i + 7], tris[i + 8]];
        i += 9;
        let cr = cross3(sub3(b, a), sub3(c, a));
        let l = cr[0].hypot(cr[1]).hypot(cr[2]);
        if l < 1e-6 {
            continue;
        }
        let n = [cr[0] / l, cr[1] / l, cr[2] / l];
        if n[2] < cos_max {
            continue;
        }
        let mid = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0];
        let area = l / 2.0;
        let found = clusters.iter().position(|cl| dot3(cl.n0, n) >= cos_tol && (dot3(cl.n0, mid) - dot3(cl.n0, cl.m0)).abs() <= offset_tol);
        let idx = match found {
            Some(k) => k,
            None => {
                clusters.push(FaceCluster { n0: n, m0: mid, nsum: [0.0; 3], msum: [0.0; 3], area: 0.0, tris: Vec::new() });
                clusters.len() - 1
            }
        };
        if let Some(k) = clusters.get_mut(idx) {
            k.nsum = add3(k.nsum, n, area);
            k.msum = add3(k.msum, mid, area);
            k.area += area;
            k.tris.extend_from_slice(&[a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]]);
        }
    }
    let mut kept: Vec<FaceCluster> = clusters.into_iter().filter(|k| k.area / 1e6 >= min_area_m2).collect();
    kept.sort_by(|a, b| b.area.partial_cmp(&a.area).unwrap_or(std::cmp::Ordering::Equal));
    kept.iter()
        .enumerate()
        .map(|(i, k)| {
            let normal = unit3(k.nsum);
            let ta = tilt_azimuth_of(normal, site);
            let tilt = ta["tilt"].as_f64().unwrap_or(f64::NAN);
            let az = if ta["azimuth"].is_null() { Value::Null } else { jnum(r2(ta["azimuth"].as_f64().unwrap_or(f64::NAN))) };
            let cen = [
                if k.area != 0.0 { k.msum[0] / k.area } else { f64::NAN },
                if k.area != 0.0 { k.msum[1] / k.area } else { f64::NAN },
                if k.area != 0.0 { k.msum[2] / k.area } else { f64::NAN },
            ];
            json!({
                "id": format!("F{}", i + 1),
                "normal": [jnum(normal[0]), jnum(normal[1]), jnum(normal[2])],
                "basis": basis_of_normal(normal, site),
                "tilt": jnum(r2(tilt)),
                "azimuth": az,
                "flat": ta["flat"].clone(),
                "areaM2": jnum(r2(k.area / 1e6)),
                "centroid": [jnum(cen[0]), jnum(cen[1]), jnum(cen[2])],
                "tris": k.tris
            })
        })
        .collect()
}

/// `inUnion(T2, s, t, eps)`: is (s, t) inside any of the 2-D triangles (flat `[s0,t0,s1,t1,s2,t2, …]`) with `eps` mm
/// of slack?
fn in_union(t2: &[f64], s: f64, t: f64, eps: f64) -> bool {
    let mut i = 0usize;
    while i + 5 < t2.len() {
        let (ax, ay, bx, by, cx, cy) = (t2[i], t2[i + 1], t2[i + 2], t2[i + 3], t2[i + 4], t2[i + 5]);
        i += 6;
        let d = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
        if d.abs() < 1e-9 {
            continue;
        }
        let l1 = ((s - ax) * (cy - ay) - (cx - ax) * (t - ay)) / d;
        let l2 = ((bx - ax) * (t - ay) - (s - ax) * (by - ay)) / d;
        let l3 = 1.0 - l1 - l2;
        let e = eps / d.abs().sqrt();
        if l1 >= -e && l2 >= -e && l3 >= -e {
            return true;
        }
    }
    false
}

/// `fitFace(face, module, opts)` (pv.js): the modules that fit inside a roof face's triangles at least `setback` mm
/// from every edge (a 3 x 3 sample grid, tried at 4 x 4 offsets, the most kept).
pub fn fit_face(face: &Value, module: &Value, orient: Option<&str>, setback: Option<f64>, gap: Option<f64>, max: Option<usize>) -> Value {
    let setback = setback.unwrap_or(300.0);
    let gap = gap.unwrap_or(20.0);
    let max = max.unwrap_or(100_000);
    let orient = orient.unwrap_or("portrait");
    let b = face.get("basis");
    let gv = |q: Option<&Value>, k: usize| q.and_then(|a| a.get(k)).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let p0v = face.get("centroid").and_then(Value::as_array);
    let gp = |k: usize| p0v.and_then(|a| a.get(k)).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let p0 = [gp(0), gp(1), gp(2)];
    let bu = [gv(b.and_then(|x| x.get("u")), 0), gv(b.and_then(|x| x.get("u")), 1), gv(b.and_then(|x| x.get("u")), 2)];
    let bv = [gv(b.and_then(|x| x.get("v")), 0), gv(b.and_then(|x| x.get("v")), 1), gv(b.and_then(|x| x.get("v")), 2)];
    let bn = [gv(b.and_then(|x| x.get("n")), 0), gv(b.and_then(|x| x.get("n")), 1), gv(b.and_then(|x| x.get("n")), 2)];
    let tris: Vec<f64> = crate::js::arr(face.get("tris")).iter().filter_map(Value::as_f64).collect();
    let mut t2: Vec<f64> = Vec::with_capacity(tris.len() / 3 * 2);
    let (mut smin, mut smax, mut tmin, mut tmax) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    let mut i = 0usize;
    while i + 2 < tris.len() {
        let q = [tris[i] - p0[0], tris[i + 1] - p0[1], tris[i + 2] - p0[2]];
        i += 3;
        let s = dot3(q, bu);
        let t = dot3(q, bv);
        t2.push(s);
        t2.push(t);
        smin = crate::js::min(smin, s);
        smax = crate::js::max(smax, s);
        tmin = crate::js::min(tmin, t);
        tmax = crate::js::max(tmax, t);
    }
    let lm = module.get("lengthMm").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let wm = module.get("widthMm").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let across = if orient == "landscape" { lm } else { wm };
    let along = if orient == "landscape" { wm } else { lm };
    let du = across + gap;
    let dv = along + gap;
    let sample = [0.0, 0.5, 1.0];
    let mut best: Vec<(f64, f64, f64, f64)> = Vec::new();
    for a in 0..4 {
        for bb in 0..4 {
            let s0 = smin + ((a as f64) * du) / 4.0;
            let t0 = tmin + ((bb as f64) * dv) / 4.0;
            let mut list: Vec<(f64, f64, f64, f64)> = Vec::new();
            let mut row = 0usize;
            while t0 + (row as f64) * dv + along <= tmax + 1.0 && row < 10_000 {
                let mut col = 0usize;
                while s0 + (col as f64) * du + across <= smax + 1.0 && col < 10_000 {
                    let sa = s0 + (col as f64) * du;
                    let ta = t0 + (row as f64) * dv;
                    let mut ok = true;
                    'sample: for fx in sample {
                        for fy in sample {
                            let ss = sa - setback + fx * (across + 2.0 * setback);
                            let tt = ta - setback + fy * (along + 2.0 * setback);
                            if !in_union(&t2, ss, tt, 1.0) {
                                ok = false;
                                break 'sample;
                            }
                        }
                    }
                    if ok {
                        list.push((row as f64, col as f64, sa, ta));
                    }
                    col += 1;
                }
                row += 1;
            }
            if list.len() > best.len() {
                best = list;
            }
        }
    }
    let corner = |s: f64, t: f64| -> Value {
        let p = add3(add3(p0, bu, s), bv, t);
        json!([jnum(p[0]), jnum(p[1]), jnum(p[2])])
    };
    let modules: Vec<Value> = best
        .iter()
        .take(max)
        .map(|&(row, col, sa, ta)| {
            let c = add3(add3(p0, bu, sa + across / 2.0), bv, ta + along / 2.0);
            json!({ "row": jnum(row), "col": jnum(col), "c": [jnum(c[0]), jnum(c[1]), jnum(c[2])],
            "corners": [corner(sa, ta), corner(sa + across, ta), corner(sa + across, ta + along), corner(sa, ta + along)] })
        })
        .collect();
    let count = modules.len();
    let wp = module.get("wp").and_then(Value::as_f64).unwrap_or(f64::NAN);
    json!({
        "modules": modules, "count": count, "kwp": jnum(r2((count as f64) * wp / 1000.0)),
        "u": [jnum(bu[0]), jnum(bu[1]), jnum(bu[2])], "v": [jnum(bv[0]), jnum(bv[1]), jnum(bv[2])], "n": [jnum(bn[0]), jnum(bn[1]), jnum(bn[2])],
        "setbackMm": jnum(setback), "across": jnum(across), "along": jnum(along)
    })
}

// ------------------------------------------------------------------------------------------------ the sun and the ground rows
// pv/render/sun.js's NOAA / Spencer sun position (the sun `pv-sun.js` uses) and pv.js's `winterPitch` / `groundLayout`.
const RAD: f64 = std::f64::consts::PI / 180.0;

/// `dayOfYear(month, day, year)` (pv/render/sun.js): the day of the year, 1..366.
pub fn day_of_year(month: i32, day: i32, year: i32) -> i32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let cum = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let idx = (month.clamp(1, 12) - 1) as usize;
    cum[idx] + day + i32::from(leap && month > 2)
}

/// The sun from `render/sun.js`: altitude / azimuth (degrees, azimuth clockwise from north), declination, equation of time
/// (minutes), the unit direction (east, north, up) and whether it is above the horizon. Refraction is ignored.
#[derive(Clone, Copy, Debug)]
pub struct PvSun {
    pub altitude: f64,
    pub azimuth: f64,
    pub declination: f64,
    pub eqtime: f64,
    pub dir: [f64; 3],
    pub up: bool,
}

/// `sunPosition({ month, day, hour, lat, lon, tz, year })` (pv/render/sun.js): Spencer's Fourier series (NOAA), true solar
/// time from longitude and the time zone.
pub fn pv_sun_position(month: i32, day: i32, hour: f64, lat: f64, lon: f64, tz: f64, year: i32) -> PvSun {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let n = f64::from(day_of_year(month, day, year));
    let two_pi = 2.0 * std::f64::consts::PI;
    let g = (two_pi / if leap { 366.0 } else { 365.0 }) * (n - 1.0 + (hour - 12.0) / 24.0);
    let eqtime = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let offset = eqtime + 4.0 * lon - 60.0 * tz; // minutes
    let tst = hour * 60.0 + offset; // true solar time, minutes
    let ha = (tst / 4.0 - 180.0) * RAD; // hour angle
    let phi = lat * RAD;
    let cos_z = phi.sin() * decl.sin() + phi.cos() * decl.cos() * ha.cos();
    let zen = max(-1.0, crate::js::min(1.0, cos_z)).acos();
    let altitude = 90.0 - zen / RAD;
    // azimuth measured from north, clockwise
    let az = ha.sin().atan2(ha.cos() * phi.sin() - decl.tan() * phi.cos()) / RAD + 180.0;
    let azimuth = ((az % 360.0) + 360.0) % 360.0;
    let alt = altitude * RAD;
    let a = azimuth * RAD;
    PvSun {
        altitude,
        azimuth,
        declination: decl / RAD,
        eqtime,
        dir: [a.sin() * alt.cos(), a.cos() * alt.cos(), alt.sin()],
        up: altitude > 0.0,
    }
}

/// `solarToClock(site, month, day, solarHour, tz)`: the clock hour at which solar time is `solar_hour` (two fixed-point
/// steps: clock = solar − (equation of time + 4 lon − 60 tz) / 60). `tz` defaults to `Math.round(lon / 15)`.
pub fn solar_to_clock(lat: f64, lon: f64, month: i32, day: i32, solar_hour: f64, tz: Option<f64>) -> f64 {
    let tz = tz.unwrap_or_else(|| round(lon / 15.0));
    let mut clock = solar_hour;
    for _ in 0..2 {
        let s = pv_sun_position(month, day, clock, lat, lon, tz, 2026);
        clock = solar_hour - (s.eqtime + 4.0 * lon - 60.0 * tz) / 60.0;
    }
    clock
}

/// `winterPitch({ slantMm, tilt, azimuth, site, hours })` (pv.js): the row spacing that leaves no shade at the
/// winter-solstice sun `hours` from solar noon → `{ shadowMm, heightMm, elevation, sunAzimuth, pitchMm }` or
/// `{ error: "pv.err.polar" }` when that sun is at or under 1°.
pub fn winter_pitch(slant_mm: f64, tilt: f64, azimuth: f64, site: Option<&Value>, hours: f64) -> Value {
    let fld = |k: &str| site.and_then(|s| s.get(k)).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let (lat, lon) = (fld("lat"), fld("lon"));
    let tz = site.and_then(|s| s.get("tz")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or_else(|| round(lon / 15.0));
    let (month, day) = (if lat >= 0.0 { 12 } else { 6 }, 21);
    let dts: Vec<f64> = if hours != 0.0 { vec![-hours.abs(), hours.abs()] } else { vec![0.0] };
    let mut worst: Option<(f64, f64, f64, f64)> = None; // shadow mm, table height mm, elevation, sun azimuth
    for dt in dts {
        let clock = solar_to_clock(lat, lon, month, day, 12.0 + dt, Some(tz));
        let s = pv_sun_position(month, day, clock, lat, lon, tz, 2026);
        if s.altitude <= 1.0 {
            return json!({ "error": "pv.err.polar" });
        }
        let d_az = (s.azimuth - azimuth) * RAD;
        let h = slant_mm * (tilt * RAD).sin();
        let shadow = h / (s.altitude * RAD).tan() * max(0.0, d_az.cos());
        if worst.is_none_or(|w| shadow > w.0) {
            worst = Some((shadow, h, s.altitude, s.azimuth));
        }
    }
    let (shadow, height, elevation, sun_azimuth) = match worst {
        Some(w) => w,
        None => (f64::NAN, f64::NAN, f64::NAN, f64::NAN),
    };
    json!({
        "shadowMm": jnum(shadow), "heightMm": jnum(height), "elevation": jnum(elevation), "sunAzimuth": jnum(sun_azimuth),
        "pitchMm": jnum(slant_mm * (tilt * RAD).cos() + shadow)
    })
}

/// `groundLayout(o)` (pv.js): rows of tables on the ground (or a flat roof) → `{ modules, tables, pitchMm, shadowMm, gcr,
/// count, kwp, rule, u, v, n, across, along, tilt, azimuth }` or `{ error }`. `o` carries `site`, `module`, `orient`,
/// `perRow`, `stack`, `rows`, `tilt`, `azimuth`, `origin` (mm), `clearance`, `gap`, `pitchMm`, `hours`; `contains(x, y)`
/// is the optional callback (a table is kept only when its two lower corners and the row's lower-edge origin are inside).
pub fn ground_layout(o: &Value, contains: Option<&dyn Fn(f64, f64) -> bool>) -> Value {
    let site = o.get("site");
    let module = o.get("module");
    let num = |k: &str, def: f64| match o.get(k) {
        None | Some(Value::Null) => def,
        Some(v) => to_number(v),
    };
    let lat = site.and_then(|s| s.get("lat")).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let tilt = num("tilt", 30.0);
    let azimuth = match o.get("azimuth") {
        None | Some(Value::Null) => {
            if lat >= 0.0 {
                180.0
            } else {
                0.0
            }
        }
        Some(v) => to_number(v),
    };
    let orient_landscape = o.get("orient").and_then(Value::as_str) == Some("landscape");
    let per_row = max(1.0, int32(to_number(o.get("perRow").unwrap_or(&Value::Null))));
    let st0 = int32(to_number(o.get("stack").unwrap_or(&Value::Null)));
    let stack = max(1.0, if st0 != 0.0 { st0 } else { 1.0 });
    let rows = max(1.0, int32(to_number(o.get("rows").unwrap_or(&Value::Null))));
    let gap = num("gap", 20.0);
    let clearance = num("clearance", 500.0);
    let ml = module.and_then(|m| m.get("lengthMm")).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let mw = module.and_then(|m| m.get("widthMm")).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let wp = module.and_then(|m| m.get("wp")).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let (across, along) = if orient_landscape { (ml, mw) } else { (mw, ml) };
    let table_across = per_row * across + (per_row - 1.0) * gap;
    let slant = stack * along + (stack - 1.0) * gap;
    let b = basis_of(tilt, azimuth, site);
    let nh = bearing(azimuth, site);
    let pitch_o = to_number(o.get("pitchMm").unwrap_or(&Value::Null));
    let rule = if pitch_o > 0.0 {
        json!({ "pitchMm": jnum(pitch_o), "shadowMm": jnum(pitch_o - slant * (tilt * RAD).cos()), "manual": true })
    } else {
        winter_pitch(slant, tilt, azimuth, site, num("hours", 0.0))
    };
    if let Some(e) = rule.get("error") {
        return json!({ "error": e.clone() });
    }
    let pitch = rule.get("pitchMm").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let org = match o.get("origin").and_then(Value::as_array) {
        Some(a) => [0, 1, 2].map(|k| a.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)),
        None => [0.0, 0.0, 0.0],
    };
    let vec_of = |key: &str| [0, 1, 2].map(|k| b.get(key).and_then(|x| x.get(k)).and_then(Value::as_f64).unwrap_or(f64::NAN));
    let (bu, bv, bn) = (vec_of("u"), vec_of("v"), vec_of("n"));
    let mut modules: Vec<Value> = Vec::new();
    let mut tables: Vec<Value> = Vec::new();
    let mut r = 0usize;
    while (r as f64) < rows {
        let rf = r as f64;
        let o0 = [org[0] - nh[0] * pitch * rf, org[1] - nh[1] * pitch * rf, org[2] + clearance];
        let p = |s: f64, t: f64| add3(add3(o0, bu, s), bv, t);
        let corners =
            [p(-table_across / 2.0, 0.0), p(table_across / 2.0, 0.0), p(table_across / 2.0, slant), p(-table_across / 2.0, slant)];
        let kept = match contains {
            Some(f) => [corners[0], corners[1], [o0[0], o0[1], 0.0]].iter().all(|q| f(q[0], q[1])),
            None => true,
        };
        if !kept {
            r += 1;
            continue;
        }
        let corner_json = |c: [f64; 3]| json!([jnum(c[0]), jnum(c[1]), jnum(c[2])]);
        tables.push(json!({ "row": jnum(rf), "corners": [corner_json(corners[0]), corner_json(corners[1]), corner_json(corners[2]), corner_json(corners[3])] }));
        let mut k = 0usize;
        while (k as f64) < stack {
            let kf = k as f64;
            let mut c = 0usize;
            while (c as f64) < per_row {
                let cf = c as f64;
                let s0 = -table_across / 2.0 + cf * (across + gap);
                let t0 = kf * (along + gap);
                let cm = p(s0 + across / 2.0, t0 + along / 2.0);
                modules.push(json!({
                    "row": jnum(rf * stack + kf), "col": jnum(cf), "table": jnum(rf),
                    "c": [jnum(cm[0]), jnum(cm[1]), jnum(cm[2])],
                    "corners": [corner_json(p(s0, t0)), corner_json(p(s0 + across, t0)), corner_json(p(s0 + across, t0 + along)), corner_json(p(s0, t0 + along))]
                }));
                c += 1;
            }
            k += 1;
        }
        r += 1;
    }
    let count = modules.len();
    json!({
        "modules": modules, "tables": tables, "pitchMm": jnum(r2(pitch)),
        "shadowMm": jnum(r2(rule.get("shadowMm").and_then(Value::as_f64).unwrap_or(f64::NAN))),
        "gcr": jnum(r2(slant * 1.0 / pitch)), "count": count, "kwp": jnum(r2((count as f64) * wp / 1000.0)),
        "rule": rule,
        "u": [jnum(bu[0]), jnum(bu[1]), jnum(bu[2])], "v": [jnum(bv[0]), jnum(bv[1]), jnum(bv[2])], "n": [jnum(bn[0]), jnum(bn[1]), jnum(bn[2])],
        "across": jnum(across), "along": jnum(along), "tilt": jnum(tilt), "azimuth": jnum(azimuth)
    })
}

// ------------------------------------------------------------------------------------------------ the sky and the year
// pv/pv-sun.js's sunAt / dayIrradiance / poa, pv/daylight-bim-sky.js's Hottel clear sky and climate factors.

/// Klein's representative day of each month (Duffie & Beckman, Table 1.6.1): `(month, day)`.
pub const KLEIN_DAYS: [(i32, i32); 12] =
    [(1, 17), (2, 16), (3, 16), (4, 15), (5, 15), (6, 11), (7, 17), (8, 16), (9, 15), (10, 15), (11, 14), (12, 10)];
/// The days in each month (February as 28.25).
pub const DAYS_IN_MONTH: [f64; 12] = [31.0, 28.25, 31.0, 30.0, 31.0, 30.0, 31.0, 31.0, 30.0, 31.0, 30.0, 31.0];
/// The solar constant of the Hottel clear sky (W/m²).
pub const GSC: f64 = 1367.0;

/// A PV site: latitude / longitude (degrees), the plan's north, time zone and elevation (metres).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PvSite {
    pub lat: f64,
    pub lon: f64,
    pub north: Option<[f64; 2]>,
    pub tz: Option<f64>,
    pub elevation: Option<f64>,
}

/// The site from JSON (`{ lat, lon, north?, tz?, elevation? }`).
pub fn pv_site(site: Option<&Value>) -> PvSite {
    let north = site.and_then(|s| s.get("north")).and_then(Value::as_array).and_then(|a| {
        let x = a.first().and_then(Value::as_f64)?;
        let y = a.get(1).and_then(Value::as_f64)?;
        Some([x, y])
    });
    PvSite {
        lat: site.and_then(|s| s.get("lat")).and_then(Value::as_f64).unwrap_or(f64::NAN),
        lon: site.and_then(|s| s.get("lon")).and_then(Value::as_f64).unwrap_or(f64::NAN),
        north,
        tz: site.and_then(|s| s.get("tz")).and_then(Value::as_f64).filter(|v| v.is_finite()),
        elevation: site.and_then(|s| s.get("elevation")).and_then(Value::as_f64).filter(|v| v.is_finite()),
    }
}

fn frame_of_site(site: &PvSite) -> Frame {
    let n = site.north.filter(|n| n[0].hypot(n[1]) > 1e-9).unwrap_or([0.0, 1.0]);
    let l = n[0].hypot(n[1]);
    let north = [n[0] / l, n[1] / l];
    Frame { north, east: [north[1], -north[0]] }
}

/// The sun at solar hour `h` of a day in the model's axes (`pv-sun.js` `sunAt`), or `None` when it is not up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunAt {
    pub alt: f64,
    pub az: f64,
    pub dir: [f64; 3],
    pub cos_z: f64,
    pub omega: f64,
    pub decl: f64,
    pub n: i32,
}

/// `sunAt(site, month, day, solarHour, { tz, year })`: the sun in the site's frame; None when altitude ≤ 0.
pub fn sun_at(site: &PvSite, month: i32, day: i32, solar_hour: f64, tz: Option<f64>, year: i32) -> Option<SunAt> {
    let tz_v = tz.unwrap_or_else(|| round(site.lon / 15.0));
    let clock = solar_to_clock(site.lat, site.lon, month, day, solar_hour, Some(tz_v));
    let s = pv_sun_position(month, day, clock, site.lat, site.lon, tz_v, year);
    if !(s.altitude > 0.0) {
        return None;
    }
    let f = frame_of_site(site);
    let dir = [f.east[0] * s.dir[0] + f.north[0] * s.dir[1], f.east[1] * s.dir[0] + f.north[1] * s.dir[1], s.dir[2]];
    Some(SunAt {
        alt: s.altitude,
        az: s.azimuth,
        dir,
        cos_z: s.dir[2],
        omega: 15.0 * (solar_hour - 12.0),
        decl: s.declination,
        n: day_of_year(month, day, year),
    })
}

/// `dailyExtraterrestrial(lat, n)`: daily extraterrestrial radiation on a horizontal plane, kWh/m²/day (D&B eq. 1.10.3).
pub fn daily_extraterrestrial(lat: f64, n: f64) -> f64 {
    let phi = lat * RAD;
    let dec = 23.45 * (2.0 * std::f64::consts::PI * (284.0 + n) / 365.0).sin() * RAD;
    let ws = (-phi.tan() * dec.tan()).clamp(-1.0, 1.0).acos();
    let gon = GSC * (1.0 + 0.033 * (2.0 * std::f64::consts::PI * n / 365.0).cos());
    24.0 / std::f64::consts::PI * gon / 1000.0 * (phi.cos() * dec.cos() * ws.sin() + ws * phi.sin() * dec.sin())
}

/// `monthlyDiffuseFraction(kt, wsDeg)`: Hd/H for a month's mean clearness index (Erbs et al. 1982, monthly form).
pub fn monthly_diffuse_fraction(kt: f64, ws_deg: f64) -> f64 {
    if ws_deg <= 81.4 {
        1.391 - 3.56 * kt + 4.189 * kt.powi(2) - 2.137 * kt.powi(3)
    } else {
        1.311 - 3.022 * kt + 3.427 * kt.powi(2) - 1.821 * kt.powi(3)
    }
}

/// Collares-Pereira & Rabl's share of the day's total falling in an hour centred on hour angle `omega_deg`:
/// `(rt, rd)` (total, diffuse).
fn cpr(omega_deg: f64, ws_deg: f64) -> (f64, f64) {
    let w = omega_deg * RAD;
    let ws = ws_deg * RAD;
    let den = ws.sin() - ws * ws.cos();
    if !(den > 1e-9) {
        return (0.0, 0.0);
    }
    let a = 0.409 + 0.5016 * (ws - 60.0 * RAD).sin();
    let b = 0.6609 - 0.4767 * (ws - 60.0 * RAD).sin();
    let top = w.cos() - ws.cos();
    if top <= 0.0 {
        return (0.0, 0.0);
    }
    (max(0.0, std::f64::consts::PI / 24.0 * (a + b * w.cos()) * top / den), std::f64::consts::PI / 24.0 * top / den)
}

/// One hour of a month's representative day: its solar hour, the sun (None when down), GHI / DHI / DNI (W/m²).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PvHour {
    pub h: i32,
    pub sun: Option<SunAt>,
    pub ghi: f64,
    pub dhi: f64,
    pub dni: f64,
}

/// A month's representative day: its hours, GHI total (kWh/m²) and the notes / problems.
#[derive(Clone, Debug, PartialEq)]
pub struct DayIrradiance {
    pub month: i32,
    pub day: i32,
    pub hours: Vec<PvHour>,
    pub ghi_kwh: f64,
    pub notes: Vec<Value>,
    pub problems: Vec<Value>,
}

/// The sky input of `dayIrradiance`: the clear-sky Hottel mode (with optional factor / climate / altitude) or the
/// person's monthly means (kWh/m²/day).
#[derive(Clone, Debug)]
pub enum Sky {
    Clear { factor: Option<f64>, climate: Option<String>, altitude_km: Option<f64> },
    Monthly { ghi: Vec<f64> },
}

impl Default for Sky {
    fn default() -> Self {
        Sky::Clear { factor: None, climate: None, altitude_km: None }
    }
}

impl Sky {
    /// `sky.mode`: `monthly` or `clear`.
    pub fn mode(&self) -> &'static str {
        match self {
            Sky::Monthly { .. } => "monthly",
            Sky::Clear { .. } => "clear",
        }
    }
}

/// The sky from JSON (`{ mode: 'monthly', ghi: [12] }` else the clear mode with `factor`, `climate`, `altitudeKm`).
pub fn sky_of(v: Option<&Value>) -> Sky {
    let Some(o) = v.filter(|x| x.is_object()) else { return Sky::default() };
    if o.get("mode").and_then(Value::as_str) == Some("monthly") {
        let ghi = crate::js::arr(o.get("ghi")).iter().map(to_number).collect();
        Sky::Monthly { ghi }
    } else {
        Sky::Clear {
            factor: o.get("factor").and_then(Value::as_f64).filter(|v| v.is_finite()),
            climate: o.get("climate").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string),
            altitude_km: o.get("altitudeKm").filter(|x| !x.is_null()).map(to_number),
        }
    }
}

/// The Hottel clear sky: `(gon, tau_b, gbn, gbh, gdh)` (W/m²).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClearSky {
    pub gon: f64,
    pub tau_b: f64,
    pub gbn: f64,
    pub gbh: f64,
    pub gdh: f64,
}

const CLIMATES: [(&str, [f64; 3]); 4] = [
    ("tropical", [0.95, 0.98, 1.02]),
    ("midlat-summer", [0.97, 0.99, 1.02]),
    ("subarctic-summer", [0.99, 0.99, 1.01]),
    ("midlat-winter", [1.03, 1.01, 1.0]),
];

/// `climateFor(lat, month)`: the climate factors that fit the date and hemisphere.
pub fn climate_for(lat: f64, month: f64) -> &'static str {
    if lat.abs() < 23.5 {
        "tropical"
    } else if (lat >= 0.0) == (month >= 4.0 && month <= 9.0) {
        "midlat-summer"
    } else {
        "midlat-winter"
    }
}

/// `clearSky(n, cosZ, { altitudeKm, climate })`: the Hottel clear sky, with `altitudeKm` clamped to 0..2.5.
pub fn clear_sky(n: f64, cos_z: f64, altitude_km: f64, climate: &str) -> ClearSky {
    let a = max(0.0, min(2.5, altitude_km));
    let [r0, r1, rk] = CLIMATES.iter().find(|(k, _)| *k == climate).map_or([0.97, 0.99, 1.02], |(_, v)| *v);
    let a0 = r0 * (0.4237 - 0.00821 * (6.0 - a).powi(2));
    let a1 = r1 * (0.5055 + 0.00595 * (6.5 - a).powi(2));
    let k = rk * (0.2711 + 0.01858 * (2.5 - a).powi(2));
    let gon = GSC * (1.0 + 0.033 * (2.0 * std::f64::consts::PI * n / 365.0).cos());
    if !(cos_z > 0.0) {
        return ClearSky { gon, tau_b: 0.0, gbn: 0.0, gbh: 0.0, gdh: 0.0 };
    }
    let tau_b = a0 + a1 * (-k / cos_z).exp();
    let tau_d = 0.271 - 0.294 * tau_b;
    ClearSky { gon, tau_b, gbn: gon * tau_b, gbh: gon * tau_b * cos_z, gdh: gon * cos_z * tau_d }
}

/// `dayIrradiance(site, month, sky, { tz })`: the irradiance each hour of a month's representative day (solar-time hours
/// 0…23, each at its middle), W/m². `problems` lists typed numbers that cannot be real.
pub fn day_irradiance(site: &PvSite, month: i32, sky: &Sky, tz: Option<f64>) -> DayIrradiance {
    let idx = (month - 1).clamp(0, 11) as usize;
    let (_, day) = KLEIN_DAYS[idx];
    let n = day_of_year(month, day, 2026);
    let tz_v = tz.unwrap_or_else(|| round(site.lon / 15.0));
    let mut hours: Vec<PvHour> = (0..24)
        .map(|h| PvHour { h, sun: sun_at(site, month, day, f64::from(h) + 0.5, Some(tz_v), 2026), ghi: 0.0, dhi: 0.0, dni: 0.0 })
        .collect();
    let mut notes: Vec<Value> = Vec::new();
    let mut problems: Vec<Value> = Vec::new();
    match sky {
        Sky::Monthly { ghi } => {
            let h_opt = ghi.get(idx).copied();
            let h = h_opt.unwrap_or(f64::NAN);
            if !(h >= 0.0) || h > 12.0 {
                let p = match h_opt {
                    Some(v) => json!({ "code": "sky.range", "month": month, "value": jnum(v) }),
                    None => json!({ "code": "sky.range", "month": month }),
                };
                problems.push(p);
                return DayIrradiance { month, day, hours, ghi_kwh: 0.0, notes, problems };
            }
            let up: Vec<usize> = hours.iter().enumerate().filter(|(_, x)| x.sun.is_some()).map(|(i, _)| i).collect();
            if up.is_empty() || h == 0.0 {
                return DayIrradiance { month, day, hours, ghi_kwh: 0.0, notes, problems };
            }
            let phi = site.lat * RAD;
            let dec = hours.get(up[0]).and_then(|x| x.sun).map_or(0.0, |s| s.decl) * RAD;
            let ws_deg = (-phi.tan() * dec.tan()).clamp(-1.0, 1.0).acos() / RAD;
            let h0 = daily_extraterrestrial(site.lat, f64::from(n));
            let kt = h / h0;
            if kt > 0.85 {
                problems.push(json!({ "code": "sky.kt", "month": month, "kt": jnum(round(kt * 100.0) / 100.0) }));
            }
            let fd = monthly_diffuse_fraction(min(kt, 0.85), ws_deg).clamp(0.05, 1.0);
            let hd = fd * h;
            let mut parts: Vec<(f64, f64)> = Vec::new();
            let (mut st, mut sd) = (0.0, 0.0);
            for &i in &up {
                let omega = hours.get(i).and_then(|x| x.sun).map_or(0.0, |s| s.omega);
                let c = cpr(omega, ws_deg);
                st += c.0;
                sd += c.1;
                parts.push(c);
            }
            for (j, &i) in up.iter().enumerate() {
                let (rt, rd) = parts.get(j).copied().unwrap_or((0.0, 0.0));
                let inten = if st > 0.0 { h * rt / st } else { 0.0 };
                let diff = if sd > 0.0 { min(inten, hd * rd / sd) } else { 0.0 };
                if let Some(x) = hours.get_mut(i) {
                    x.ghi = inten * 1000.0;
                    x.dhi = diff * 1000.0;
                    let cos_z = x.sun.map_or(0.0, |s| s.cos_z);
                    x.dni = if cos_z > 0.05 {
                        min((x.ghi - x.dhi) / cos_z, 0.8 * GSC * (1.0 + 0.033 * (2.0 * std::f64::consts::PI * f64::from(n) / 365.0).cos()))
                    } else {
                        0.0
                    };
                }
            }
            notes.push(json!({ "key": "pv.sky.spread", "vars": { "month": month } }));
        }
        Sky::Clear { factor, climate, altitude_km } => {
            let f = if factor.is_some_and(f64::is_finite) { factor.unwrap_or(1.0) } else { 1.0 };
            let cl = climate.clone().unwrap_or_else(|| climate_for(site.lat, f64::from(month)).to_string());
            let alt_km = altitude_km.unwrap_or_else(|| site.elevation.unwrap_or(0.0) / 1000.0);
            for x in &mut hours {
                let Some(sun) = x.sun else { continue };
                let c = clear_sky(f64::from(n), sun.cos_z, alt_km, &cl);
                x.dni = c.gbn * f;
                x.dhi = c.gdh * f;
                x.ghi = c.gbh * f + c.gdh * f;
            }
            notes.push(json!({ "key": "pv.note.clear" }));
        }
    }
    let ghi_kwh = hours.iter().map(|x| x.ghi).sum::<f64>() / 1000.0;
    DayIrradiance { month, day, hours, ghi_kwh, notes, problems }
}

/// The light on a plane in an hour (W/m²): `{ beam, beam_iam, sky, ground, total, total_no_iam, cos_i, iam }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Poa {
    pub beam: f64,
    pub beam_iam: f64,
    pub sky: f64,
    pub ground: f64,
    pub total: f64,
    pub total_no_iam: f64,
    pub cos_i: f64,
    pub iam: f64,
}

/// `poa(irr, normal, { albedo, b0 })`: Liu & Jordan isotropic sky with the ASHRAE incidence-angle modifier.
pub fn poa(irr: &PvHour, normal: [f64; 3], albedo: f64, b0: f64) -> Poa {
    let Some(s) = irr.sun else {
        return Poa { beam: 0.0, beam_iam: 0.0, sky: 0.0, ground: 0.0, total: 0.0, total_no_iam: 0.0, cos_i: 0.0, iam: 0.0 };
    };
    let cos_i = s.dir[0] * normal[0] + s.dir[1] * normal[1] + s.dir[2] * normal[2];
    let cos_b = normal[2];
    let iam = if cos_i > 0.0 { max(0.0, 1.0 - b0 * (1.0 / cos_i - 1.0)) } else { 0.0 };
    let beam_raw = if cos_i > 0.0 { irr.dni * cos_i } else { 0.0 };
    let sky = irr.dhi * (1.0 + cos_b) / 2.0;
    let ground = irr.ghi * albedo * (1.0 - cos_b) / 2.0;
    Poa {
        beam: beam_raw,
        beam_iam: beam_raw * iam,
        sky,
        ground,
        total: beam_raw * iam + sky + ground,
        total_no_iam: beam_raw + sky + ground,
        cos_i: max(0.0, cos_i),
        iam,
    }
}

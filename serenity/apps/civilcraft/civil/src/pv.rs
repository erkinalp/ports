//! pv/pv.js (0.8 EG.15): the PV module table — `STARTER_MODULE` (labelled generic values, not a maker's datasheet) and
//! `cleanModule` (a module row made safe: positive numbers, Vmp < Voc, Imp < Isc, coefficients in a sane range).

use crate::js::{jnum, string_or_empty, to_number, truthy};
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

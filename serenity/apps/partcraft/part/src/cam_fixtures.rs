//! cam-fixtures.js — vises, clamps and blocks of a setup (DOM-free; 0.16 MW.993): the record `{id, name, kind
//! 'vise'|'clamp'|'block', x, y, z, turn (degrees about Z), …sizes (mm)}`, its untrusted readers [`read_fixture`] /
//! [`read_fixtures`] (at most 24), a new fixture [`new_fixture`], its name [`fixture_name`], the vise around a stock
//! box [`vise_around_stock`], the solids and their triangles ([`fixture_mesh`], [`fixtures_mesh`], [`smallest_width`]),
//! the obstacles ready to be looked at ([`obstacles`]) and the named fixtures kept in the browser ([`starter_fixtures`],
//! [`saved_fixtures`], [`save_fixture`], [`delete_fixture`], [`library_fixtures`]) under `partcraft.fixtures`. The
//! readers landed in PAR-003; the solids, library and storage halves in PAR-006. Open: the toolpath check
//! (`fixtureRefusal`, `checkFixtureMoves`, `fixtureWarnings`, `checkProgramFixtures` — it samples the moves of
//! cam-paths.js's `segments`).

use crate::cam_tools::Storage;
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;

/// The most fixtures a setup may carry.
pub const FIXTURES_MAX: usize = 24;
pub const FIXTURES_KEY: &str = "partcraft.fixtures";
pub const LIBRARY_MAX: usize = 200;
pub const LIBRARY_BYTES: usize = 500_000;
pub const FIXTURE_SAMPLE_CAP: usize = 200_000;

/// kind → `[[field, lowest, highest, default]]`.
pub const FIXTURE_SIZES: [(&str, &[(&str, f64, f64, f64)]); 3] = [
    (
        "vise",
        &[
            ("jawW", 5.0, 1000.0, 100.0),
            ("jawH", 1.0, 500.0, 40.0),
            ("jawT", 1.0, 500.0, 20.0),
            ("opening", 0.0, 2000.0, 60.0),
            ("base", 0.0, 500.0, 50.0),
        ],
    ),
    (
        "clamp",
        &[
            ("l", 1.0, 1000.0, 60.0),
            ("w", 1.0, 1000.0, 20.0),
            ("h", 0.5, 500.0, 12.0),
            ("boltD", 1.0, 100.0, 10.0),
            ("boltH", 0.0, 500.0, 20.0),
        ],
    ),
    ("block", &[("l", 0.5, 2000.0, 40.0), ("w", 0.5, 2000.0, 40.0), ("h", 0.5, 2000.0, 20.0)]),
];

/// The language key of a size field (keys are lower case).
pub fn size_key(k: &str) -> String {
    let mut out = String::from("mfg.fix.f.");
    for c in k.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn clean(v: Option<&Value>) -> String {
    js::slice16(js::trim(&js::strip_ctrl(&js::str_of(v))), 60)
}
fn clean_str(s: &str, n: usize) -> String {
    js::slice16(js::trim(&js::strip_ctrl(s)), n)
}
fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
fn in_range(v: Option<&Value>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match v.and_then(|x| jv::as_num(Some(x))) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        _ => Err(t("mfg.tool.err.range", &[("what", F::S(what.to_string()))])),
    }
}
/// A number off a fixture record (`f[k]`, NaN when missing — the JS throws on a missing size of a valid record only
/// when the kind is unknown).
fn fnum(f: &Value, k: &str) -> f64 {
    jv::as_num(f.get(k)).unwrap_or(f64::NAN)
}

/// `readFixture(j)`: a fixture from untrusted data (part files, libraries) — every field range-checked, nothing else kept.
pub fn read_fixture(j: Option<&Value>) -> Result<Value, String> {
    let Some(j) = j.filter(|v| v.is_object()) else { return Err(t("mfg.fix.err.kind", &[])) };
    let kind = j.get("kind").and_then(Value::as_str).filter(|k| FIXTURE_SIZES.iter().any(|(n, _)| *n == *k));
    let Some(kind) = kind else { return Err(t("mfg.fix.err.kind", &[])) };
    let Some(id) = j.get("id").and_then(Value::as_str).filter(|s| id_ok(s)) else { return Err(t("mfg.fix.err.kind", &[])) };
    let what = t("mfg.fix.title", &[]);
    let x = in_range(j.get("x"), -100_000.0, 100_000.0, "X")?;
    let y = in_range(j.get("y"), -100_000.0, 100_000.0, "Y")?;
    let z = in_range(j.get("z"), -100_000.0, 100_000.0, "Z")?;
    let turn_v = match j.get("turn") {
        None | Some(Value::Null) => jv::num(0.0),
        Some(v) => v.clone(),
    };
    let turn = in_range(Some(&turn_v), -360.0, 360.0, &t("mfg.fix.turn", &[]))?;
    let mut out = jv::obj(vec![
        ("id", id.into()),
        ("name", clean(j.get("name")).into()),
        ("kind", kind.into()),
        ("x", jv::num(x)),
        ("y", jv::num(y)),
        ("z", jv::num(z)),
        ("turn", jv::num(turn)),
    ]);
    let sizes = FIXTURE_SIZES.iter().find(|(n, _)| *n == kind).map(|(_, s)| *s).unwrap_or(&[]);
    for (key, lo, hi, _) in sizes {
        let w = format!("{what}: {}", t(&size_key(key), &[]));
        let v = in_range(j.get(*key), *lo, *hi, &w)?;
        jv::set(&mut out, key, jv::num(v));
    }
    Ok(out)
}

/// `readFixtures(list)`: 0..24 fixtures with distinct ids.
pub fn read_fixtures(list: Option<&Value>) -> Result<Vec<Value>, String> {
    let Some(arr) = list.and_then(Value::as_array).filter(|a| a.len() <= FIXTURES_MAX) else {
        return Err(t("mfg.fix.err.many", &[("max", F::N(js::f(FIXTURES_MAX)))]));
    };
    let out: Vec<Value> = arr.iter().map(|f| read_fixture(Some(f))).collect::<Result<_, _>>()?;
    let mut ids: Vec<&str> = Vec::new();
    for f in &out {
        let id = f.get("id").and_then(Value::as_str).unwrap_or("");
        if ids.contains(&id) {
            return Err(t("mfg.fix.err.kind", &[]));
        }
        ids.push(id);
    }
    Ok(out)
}

/// `newFixture(kind, id, more = {})`: a fixture of a kind with the first sizes, `more` spread over it. Spec gap: an
/// unknown kind throws a TypeError in the JS (no `FIXTURE_SIZES[kind]`); here it has no sizes.
pub fn new_fixture(kind: &str, id: &str, more: Option<&Value>) -> Value {
    let mut out = jv::obj(vec![
        ("id", id.into()),
        ("name", "".into()),
        ("kind", kind.into()),
        ("x", jv::num(0.0)),
        ("y", jv::num(0.0)),
        ("z", jv::num(0.0)),
        ("turn", jv::num(0.0)),
    ]);
    if let Some((_, sizes)) = FIXTURE_SIZES.iter().find(|(n, _)| *n == kind) {
        for (k, _, _, d) in *sizes {
            jv::set(&mut out, k, jv::num(*d));
        }
    }
    if let Some(m) = more.and_then(Value::as_object) {
        for (k, v) in m {
            jv::set(&mut out, k, v.clone());
        }
    }
    out
}

/// `fixtureName(f)`: its own name, or the translated kind.
pub fn fixture_name(f: &Value) -> String {
    if jv::truthy(f.get("name")) {
        return js::str_of(f.get("name"));
    }
    t(&format!("mfg.fix.kind.{}", jv::s(f, "kind")), &[])
}

/// `viseAroundStock(f, min, max, grip)`: a vise around a stock box (stored frame) — the jaws on its two Y faces, the
/// jaw top `grip` below the stock top, rounded to four places as the JS's `+(…).toFixed(4)` does.
pub fn vise_around_stock(f: &Value, min: [f64; 3], max: [f64; 3], grip: f64) -> Value {
    let mut out = f.clone();
    if !out.is_object() {
        out = jv::obj(vec![]);
    }
    let jaw_h = fnum(f, "jawH");
    let base = fnum(f, "base");
    jv::set(&mut out, "x", jv::num(js::fixed_num((min[0] + max[0]) / 2.0, 4)));
    jv::set(&mut out, "y", jv::num(js::fixed_num((min[1] + max[1]) / 2.0, 4)));
    jv::set(&mut out, "z", jv::num(js::fixed_num(max[2] - grip - jaw_h - base, 4)));
    jv::set(&mut out, "turn", jv::num(0.0));
    jv::set(&mut out, "opening", jv::num(js::fixed_num(max[1] - min[1], 4)));
    out
}

/// A box or cylinder a fixture is made of, about its own middle and underside, before the turn. The JS calls the box
/// `{cx, cy, z0, sx, sy, sz}` and the cylinder `{cx, cy, z0, r, sz}` (the box's `sy` is then 0).
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub cx: f64,
    pub cy: f64,
    pub z0: f64,
    pub sx: f64,
    pub sy: f64,
    pub sz: f64,
    pub r: Option<f64>,
}

fn box_solid(cx: f64, cy: f64, z0: f64, sx: f64, sy: f64, sz: f64) -> Solid {
    Solid { cx, cy, z0, sx, sy, sz, r: None }
}

/// `solids(f)` (internal in the JS): the boxes and cylinders a fixture is made of.
pub fn solids(f: &Value) -> Vec<Solid> {
    match jv::s(f, "kind") {
        "vise" => {
            let y = fnum(f, "opening") / 2.0 + fnum(f, "jawT") / 2.0;
            let base = fnum(f, "base");
            let mut out = vec![
                box_solid(0.0, -y, base, fnum(f, "jawW"), fnum(f, "jawT"), fnum(f, "jawH")),
                box_solid(0.0, y, base, fnum(f, "jawW"), fnum(f, "jawT"), fnum(f, "jawH")),
            ];
            if base > 0.0 {
                out.push(box_solid(0.0, 0.0, 0.0, fnum(f, "jawW"), fnum(f, "opening") + 2.0 * fnum(f, "jawT"), base));
            }
            out
        }
        "clamp" => {
            let mut out = vec![box_solid(0.0, 0.0, 0.0, fnum(f, "l"), fnum(f, "w"), fnum(f, "h"))];
            let bolt_h = fnum(f, "boltH");
            if bolt_h > 0.0 {
                out.push(Solid { cx: 0.0, cy: 0.0, z0: fnum(f, "h"), sx: 0.0, sy: 0.0, sz: bolt_h, r: Some(fnum(f, "boltD") / 2.0) });
            }
            out
        }
        _ => vec![box_solid(0.0, 0.0, 0.0, fnum(f, "l"), fnum(f, "w"), fnum(f, "h"))],
    }
}

/// `smallestWidth(f)`: the smallest width across a fixture — a path sampled more coarsely than this could step over
/// it.
pub fn smallest_width(f: &Value) -> f64 {
    match jv::s(f, "kind") {
        "vise" => js::min(fnum(f, "jawT"), fnum(f, "jawW")),
        "clamp" => js::min(js::min(fnum(f, "l"), fnum(f, "w")), if fnum(f, "boltH") > 0.0 { fnum(f, "boltD") } else { fnum(f, "w") }),
        _ => js::min(fnum(f, "l"), fnum(f, "w")),
    }
}

/// The triangles of a fixture's solids (`segments` around a cylinder).
pub const FIXTURE_SEG: usize = 32;

/// `fixtureMesh(f, origin = [0, 0, 0])`: the fixture's closed triangles as `{positions, indices}`; `origin` is taken off
/// every point. Spec gap: the JS returns `Float64Array` / `Uint32Array`, here plain arrays (a document value).
pub fn fixture_mesh(f: &Value, origin: [f64; 3]) -> (Vec<f64>, Vec<u32>) {
    let mut p: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let fx = fnum(f, "x");
    let fy = fnum(f, "y");
    let fz = fnum(f, "z");
    let turn = fnum(f, "turn");
    let c = js::cos(turn * core::f64::consts::PI / 180.0);
    let s = js::sin(turn * core::f64::consts::PI / 180.0);
    let mut vert = |x: f64, y: f64, z: f64| -> u32 {
        p.push(fx + c * x - s * y - origin[0]);
        p.push(fy + s * x + c * y - origin[1]);
        p.push(fz + z - origin[2]);
        (p.len() / 3 - 1) as u32
    };
    for q in solids(f) {
        let mut outline: Vec<(f64, f64)> = Vec::new();
        if let Some(r) = q.r {
            let rr = r / js::cos(core::f64::consts::PI / FIXTURE_SEG as f64);
            for i in 0..FIXTURE_SEG {
                let a = 2.0 * core::f64::consts::PI * i as f64 / FIXTURE_SEG as f64;
                outline.push((q.cx + rr * js::cos(a), q.cy + rr * js::sin(a)));
            }
        } else if q.sy > 0.0 {
            outline.push((q.cx - q.sx / 2.0, q.cy - q.sy / 2.0));
            outline.push((q.cx + q.sx / 2.0, q.cy - q.sy / 2.0));
            outline.push((q.cx + q.sx / 2.0, q.cy + q.sy / 2.0));
            outline.push((q.cx - q.sx / 2.0, q.cy + q.sy / 2.0));
        } else {
            continue;
        }
        let z0 = q.z0;
        let z1 = q.z0 + q.sz;
        let n = outline.len();
        let lo: Vec<u32> = outline.iter().map(|&(x, y)| vert(x, y, z0)).collect();
        let hi: Vec<u32> = outline.iter().map(|&(x, y)| vert(x, y, z1)).collect();
        for i in 0..n {
            let k = (i + 1) % n;
            idx.extend([lo[i], lo[k], hi[k], lo[i], hi[k], hi[i]]);
        }
        for i in 1..n.saturating_sub(1) {
            idx.extend([hi[0], hi[i], hi[i + 1], lo[0], lo[i + 1], lo[i]]);
        }
    }
    (p, idx)
}

/// `fixturesMesh(list, origin)`: every fixture's triangles as one mesh.
pub fn fixtures_mesh(list: &[Value], origin: [f64; 3]) -> (Vec<f64>, Vec<u32>) {
    let mut p: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for f in list {
        let (mp, mi) = fixture_mesh(f, origin);
        let at = (p.len() / 3) as u32;
        p.extend(mp);
        for i in mi {
            idx.push(i + at);
        }
    }
    (p, idx)
}

/// `obstacles(list, origin)`: the fixtures ready to be looked at, in the work frame — `{id, name, thin, mesh, min,
/// max}` each.
pub fn obstacles(list: &[Value], origin: [f64; 3]) -> Vec<Value> {
    list.iter()
        .map(|f| {
            let (p, idx) = fixture_mesh(f, origin);
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            for chunk in p.chunks_exact(3) {
                for k in 0..3 {
                    min[k] = js::min(min[k], chunk[k]);
                    max[k] = js::max(max[k], chunk[k]);
                }
            }
            jv::obj(vec![
                ("id", f.get("id").cloned().unwrap_or(Value::Null)),
                ("name", fixture_name(f).into()),
                ("thin", jv::num(smallest_width(f))),
                (
                    "mesh",
                    jv::obj(vec![
                        ("positions", jv::nums(&p)),
                        ("indices", Value::Array(idx.into_iter().map(|i| jv::unum(i as usize)).collect())),
                    ]),
                ),
                ("min", jv::pt3(min)),
                ("max", jv::pt3(max)),
            ])
        })
        .collect()
}

/// `starterFixtures()`: our own round sizes, a place to start from — vises of 100, 125 and 150 mm.
pub fn starter_fixtures() -> Vec<Value> {
    [100.0, 125.0, 150.0]
        .iter()
        .map(|&w| {
            let id = format!("start{}", js::num_str(w));
            let more = jv::obj(vec![
                ("name", t("mfg.fix.starter", &[("w", F::N(w))]).into()),
                ("jawW", jv::num(w)),
                ("jawH", jv::num(js::round(w * 0.4))),
                ("jawT", jv::num(js::round(w * 0.2))),
                ("opening", jv::num(w)),
                ("base", jv::num(js::round(w * 0.5))),
            ]);
            new_fixture("vise", &id, Some(&more))
        })
        .collect()
}

/// My saved fixtures (empty where the browser keeps nothing or holds a broken file; never throws). Only entries with
/// a name are kept.
pub fn saved_fixtures(storage: Option<&dyn Storage>) -> Vec<Value> {
    let Some(st) = storage else { return Vec::new() };
    let Some(raw) = st.get(FIXTURES_KEY).filter(|r| !r.is_empty()) else { return Vec::new() };
    if js::len16(&raw) > LIBRARY_BYTES {
        return Vec::new();
    }
    let Some(list) = jv::parse(&raw).and_then(|v| v.as_array().cloned()) else { return Vec::new() };
    list.iter().take(LIBRARY_MAX).filter_map(|f| read_fixture(Some(f)).ok()).filter(|f| jv::truthy(f.get("name"))).collect()
}

/// `saveFixture(fixture, storage)`: keep a named fixture (one of the same name is replaced; its place is not part of
/// it) → true when the browser kept it. A fixture that does not read is the reader's error (as the JS throws).
pub fn save_fixture(fixture: &Value, storage: Option<&dyn Storage>) -> Result<bool, String> {
    let Some(st) = storage else { return Ok(false) };
    if !jv::truthy(fixture.get("name")) {
        return Ok(false);
    }
    let cname = clean_str(&js::str_of(fixture.get("name")), 60);
    let mut list: Vec<Value> =
        saved_fixtures(Some(st)).into_iter().filter(|f| f.get("name").and_then(Value::as_str) != Some(cname.as_str())).collect();
    if list.len() >= LIBRARY_MAX {
        return Ok(false);
    }
    let mut placed = fixture.clone();
    if placed.is_object() {
        jv::set(&mut placed, "x", jv::num(0.0));
        jv::set(&mut placed, "y", jv::num(0.0));
        jv::set(&mut placed, "z", jv::num(0.0));
    }
    list.push(read_fixture(Some(&placed))?);
    let raw = jv::stringify(&Value::Array(list));
    if js::len16(&raw) > LIBRARY_BYTES {
        return Ok(false);
    }
    Ok(st.set(FIXTURES_KEY, &raw))
}

/// `deleteFixture(name, storage)`: take a named fixture out of my library.
pub fn delete_fixture(name: &str, storage: Option<&dyn Storage>) -> bool {
    let Some(st) = storage else { return false };
    let list = saved_fixtures(Some(st));
    let left: Vec<Value> = list.iter().filter(|f| f.get("name").and_then(Value::as_str) != Some(name)).cloned().collect();
    if left.len() == list.len() {
        return false;
    }
    st.set(FIXTURES_KEY, &jv::stringify(&Value::Array(left)))
}

/// `libraryFixtures(storage)`: what the library offers — the saved ones, or the starters while there is none.
pub fn library_fixtures(storage: Option<&dyn Storage>) -> Vec<Value> {
    let own = saved_fixtures(storage);
    if own.is_empty() { starter_fixtures() } else { own }
}

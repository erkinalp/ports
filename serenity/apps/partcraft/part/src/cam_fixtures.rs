//! cam-fixtures.js — vises, clamps and blocks of a setup (DOM-free; 0.16 MW.993), the part slice PAR-003 needs: the
//! record `{id, name, kind 'vise'|'clamp'|'block', x, y, z, turn (degrees about Z), …sizes (mm)}` and its untrusted
//! readers [`read_fixture`] / [`read_fixtures`] (at most 24). The solids, the toolpath check and the saved fixtures
//! (`fixtureMesh`, `fixtureRefusal`, `fixtureCheck`, …) remain for a later slice.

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
fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
fn in_range(v: Option<&Value>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match v.and_then(|x| jv::as_num(Some(x))) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        _ => Err(t("mfg.tool.err.range", &[("what", F::S(what.to_string()))])),
    }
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

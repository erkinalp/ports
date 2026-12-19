//! `modeltakeoff/read.js` `readModel` over the workspace IFC reader (`cc_io_ifc`): the sample house read both without
//! and with an opening-cutting solid engine, and the cases pinned against the JS module run under node on the same
//! file (the full model without meshes, the mesh/chunk summary with meshes, and the mesh-budget capping).

use cc_io_ifc::geo::bool_ops::NoSolidOps;
use cc_takeoff::model_read::*;
use serde_json::Value;

fn fixture() -> Vec<u8> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc");
    std::fs::read(path).unwrap_or_default()
}

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
            (x - y).abs() <= 1e-9 * 1.0f64.max(x.abs()).max(y.abs())
        }
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(u, v)| close(u, v)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map(|w| close(v, w)).unwrap_or(false)),
        _ => false,
    }
}

#[test]
fn read_model_matches_the_js_oracle_without_booleans() {
    let bytes = fixture();
    let got = read_model_with_ops(&bytes, &NoSolidOps, false, MESH_BUDGET).unwrap_or(Value::Null);
    let exp = want(include_str!("data/model_read_ifc.json"));
    assert!(close(&got, &exp), "the read model differs from the JS oracle");
    assert_eq!(got.get("booleans"), Some(&Value::Bool(false)));
    assert_eq!(got.get("elements").and_then(Value::as_array).map(Vec::len), Some(53));
    assert_eq!(got.get("spaces").and_then(Value::as_f64), Some(5.0));
    assert_eq!(got.get("tris").and_then(Value::as_f64), Some(18254.0));
}

#[test]
fn read_model_meshes_are_placed_joined_and_boxed() {
    let bytes = fixture();
    let got = read_model_with_ops(&bytes, &NoSolidOps, true, MESH_BUDGET).unwrap_or(Value::Null);
    let exp = want(include_str!("data/model_read_ifc_mesh.json"));
    assert!(close(got.get("spaces").unwrap_or(&Value::Null), exp.get("spaces").unwrap_or(&Value::Null)));
    assert!(close(got.get("tris").unwrap_or(&Value::Null), exp.get("tris").unwrap_or(&Value::Null)));
    let ge = got.get("elements").and_then(Value::as_array).cloned().unwrap_or_default();
    let we = exp.get("elements").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(ge.len(), we.len());
    for (g, w) in ge.iter().zip(we.iter()) {
        assert!(close(g.get("id").unwrap_or(&Value::Null), w.get("id").unwrap_or(&Value::Null)));
        assert!(close(g.get("bbox").unwrap_or(&Value::Null), w.get("bbox").unwrap_or(&Value::Null)), "bbox {:?}", g.get("id"));
        assert_eq!(g.get("capped"), w.get("capped"), "capped {:?}", g.get("id"));
        let gm = g.get("mesh").unwrap_or(&Value::Null);
        let wm = w.get("mesh").unwrap_or(&Value::Null);
        assert_eq!(gm.is_object(), wm.is_object(), "mesh {:?}", g.get("id"));
        if !wm.is_object() {
            continue;
        }
        let gv = gm.get("v").and_then(Value::as_array).cloned().unwrap_or_default();
        let gi = gm.get("i").and_then(Value::as_array).cloned().unwrap_or_default();
        let gnv = Value::from(gv.len());
        let gni = Value::from(gi.len());
        let wv = wm.get("v0").and_then(Value::as_array).cloned().unwrap_or_default();
        let wi = wm.get("i0").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(close(&gnv, wm.get("nv").unwrap_or(&Value::Null)), "nv {:?}", g.get("id"));
        assert!(close(&gni, wm.get("ni").unwrap_or(&Value::Null)), "ni {:?}", g.get("id"));
        for (a, b) in gv.iter().take(wv.len()).zip(wv.iter()) {
            assert!(close(a, b), "v {:?}", g.get("id"));
        }
        for (a, b) in gi.iter().take(wi.len()).zip(wi.iter()) {
            assert!(close(a, b), "i {:?}", g.get("id"));
        }
    }
}

#[test]
fn mesh_budget_spends_then_boxes_the_rest() {
    let bytes = fixture();
    let got = read_model_with_ops(&bytes, &NoSolidOps, true, 100.0).unwrap_or(Value::Null);
    let els = got.get("elements").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(els.len(), 53);
    let capped: Vec<&Value> = els.iter().filter(|e| e.get("capped") == Some(&Value::Bool(true))).collect();
    assert_eq!(capped.len(), 49, "JS: 49 elements over the 100-triangle budget");
    let first = capped.first().copied().unwrap_or(&Value::Null);
    let bbox = first.get("bbox").and_then(Value::as_array).cloned().unwrap_or_default();
    let b: Vec<f64> = bbox.iter().filter_map(Value::as_f64).collect();
    let boxed = box_mesh(&b);
    assert!(close(first.get("mesh").unwrap_or(&Value::Null), &boxed), "a capped element is its box mesh");
}

#[test]
fn the_workspace_manifold_engine_cuts_openings() {
    let bytes = fixture();
    let got = read_model(&bytes, false, MESH_BUDGET).unwrap_or(Value::Null);
    assert_eq!(got.get("booleans"), Some(&Value::Bool(true)));
    assert_eq!(got.get("elements").and_then(Value::as_array).map(Vec::len), Some(53));
    assert_eq!(got.get("spaces").and_then(Value::as_f64), Some(5.0));
    assert_eq!(got.get("tris").and_then(Value::as_f64), Some(18026.0));
}

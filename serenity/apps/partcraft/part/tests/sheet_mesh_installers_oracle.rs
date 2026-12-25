//! The Node oracle for slice 4/5 of sheet-mesh.js (the first four installers: sheetbase with its plate and open-chain
//! bent paths, sheethem, sheetcontour and sheetmiter, with openChain and the state they read): every part of
//! `tests/fixtures/sheet_mesh_installers.json` is rebuilt here with `kernel::regenerate` and in Node with the app's
//! kernel.js on manifold-3d 3.5.4, and the FNV-1a 64 hashes of `{ results (without lineage lost), sheetmetal, stats
//! (rounded), faces: sorted [name|type] }` are compared: `tests/asm_sheet_mesh_installers_oracle.mjs` prints them.
//! The rebuild is the one-at-a-time tool path JS also has (`batch: false`), because the batched path only reorders
//! the triangles of a multi-tool feature; the hash leaves out what the solid libraries decide differently for a
//! mitred union (vertex and triangle order, the unnamed mitre face's triangles landing on the arc surfaces in
//! different pieces, the last bit of the volume, the order of the faces, a one-segment edge sliver): volume, area,
//! tris, bodies, bbox and face count are rounded/order-free, and the face names and types are a sorted set.

use cc_part::kernel;
use cc_part::{js, jv, part};
use serde_json::Value;
use std::collections::HashMap;

fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

fn map_of(items: Vec<(String, Value)>) -> Value {
    let mut m = serde_json::Map::new();
    for (k, v) in items {
        m.insert(k, v);
    }
    Value::Object(m)
}

fn rebuilt_hash(part: &Value) -> String {
    let r = kernel::regenerate(part, None);
    let mut results = Vec::new();
    for (k, v) in r.results.iter() {
        let mut v = v.clone();
        if let Some(m) = v.as_object_mut() {
            m.shift_remove("lost");
        }
        results.push((k.to_string(), v));
    }
    let mut fl: Vec<String> =
        jv::arr(r.faces.as_ref()).iter().map(|f| format!("{}|{}", js::str_of(f.get("name")), js::str_of(f.get("type")))).collect();
    fl.sort_by(|a, b| js::cmp16(a, b));
    let faces = Value::Array(fl.into_iter().map(Value::String).collect());
    let r6 = |x: f64| jv::num(js::fixed_num(x, 6));
    let stats = match &r.stats {
        Some(s) => {
            let bb = s.get("bbox").cloned().unwrap_or(Value::Null);
            let axis = |a: Option<&Value>| Value::Array(jv::arr(a).iter().map(|x| r6(jv::as_num(Some(x)).unwrap_or(f64::NAN))).collect());
            jv::obj(vec![
                ("volume", r6(jv::n(s, "volume"))),
                ("area", r6(jv::n(s, "area"))),
                ("tris", s.get("tris").cloned().unwrap_or(Value::Null)),
                ("bodies", s.get("bodies").cloned().unwrap_or(Value::Null)),
                ("bbox", jv::obj(vec![("min", axis(bb.get("min"))), ("max", axis(bb.get("max")))])),
                ("faces", s.get("faces").cloned().unwrap_or(Value::Null)),
            ])
        }
        None => Value::Null,
    };
    let o = jv::obj(vec![("results", map_of(results)), ("sheetmetal", map_of(r.sheetmetal.items())), ("stats", stats), ("faces", faces)]);
    fnv(&jv::stringify(&o))
}

const WANT: [(&str, &str); 47] = [
    ("plate", "f5e2d17f13aacdfe"),
    ("plate_reverse", "94d7f7d0f3a0bd75"),
    ("plate_hole", "1cfc36e02e9887cf"),
    ("plate_circle", "994cc957714eda6a"),
    ("plate_thin_k", "1f512880bc5aa73f"),
    ("bent", "29b01bd4d39287a6"),
    ("bent_reverse", "f576d2bb1a798195"),
    ("bent_z", "090396a1c6663aef"),
    ("bent_err_short", "0dabaf8095a74d33"),
    ("bent_err_straight", "afe4b30030623b8b"),
    ("base_err_profile", "4fc96983b7383b53"),
    ("base_err_sketch", "54528e998f2ce715"),
    ("hem_closed", "c3e0b7fc235dca1d"),
    ("hem_closed_flip", "017262012d327e01"),
    ("hem_open", "1afc21c86e1d9f75"),
    ("hem_open_ffs", "88db5f0ccbcf92ad"),
    ("hem_teardrop", "7d6c31440e51dbc8"),
    ("hem_teardrop_too_long", "5176b41b90a0a743"),
    ("hem_rolled", "2e605d15abc8417f"),
    ("hem_open_nogap", "84f295a6d259661a"),
    ("hem_teardrop_nor", "c3f0279dc43647c3"),
    ("hem_no_base", "d47cd2539879029e"),
    ("hem_no_edge", "1a51b8a17593c981"),
    ("hem_gone_edge", "16f4526ebcdf5eb9"),
    ("hem_circle_edge", "af510eabd0e4c81e"),
    ("bent_hem", "8633562e7f516997"),
    ("contour", "15b26ebe4b410c18"),
    ("contour_reverse_chain", "2568d177af52c838"),
    ("contour_flip", "f7fb37c31b36af4f"),
    ("contour_4line", "8fb65632bdd6d836"),
    ("contour_bent", "80c6cb029f0bca5e"),
    ("contour_err_first", "d1bbdf5eba908ca6"),
    ("contour_err_straight_on", "4eff8f67023bfd5b"),
    ("contour_err_chain", "41264679e5a0ef43"),
    ("contour_err_short", "ec9b4b6d0f8965f4"),
    ("contour_err_pick", "1a51b8a17593c981"),
    ("contour_err_circle", "de3d6182bfaea5ce"),
    ("miter_2", "5046ee9f4a87d0a8"),
    ("miter_1", "08b768bd3dc6e9d1"),
    ("miter_opp", "8176c68dffbd28c3"),
    ("miter_4", "373dcc000a93c746"),
    ("miter_none", "694167309fa26f5e"),
    ("miter_branch", "0383f65bb7216a91"),
    ("miter_one_face", "367fe96e6b2c458a"),
    ("miter_flip", "4d22549b9bef05bd"),
    ("miter_bent", "95c5be39792c182a"),
    ("hem_after_contour", "74877cf540d5027e"),
];

#[test]
fn sheet_mesh_slice4_matches_the_js_under_node() {
    let raw =
        std::fs::read_to_string(format!("{}/tests/fixtures/sheet_mesh_installers.json", env!("CARGO_MANIFEST_DIR"))).expect("fixture");
    let fixture: Value = serde_json::from_str(&raw).expect("fixture json");
    let cases = jv::arr(fixture.get("cases"));
    let want: HashMap<&str, &str> = WANT.into_iter().collect();
    let mut bad = Vec::new();
    let mut seen = 0usize;
    for c in cases {
        let name = jv::s(c, "name");
        let p = c.get("part").cloned().unwrap_or(Value::Null);
        let got = rebuilt_hash(&p);
        match want.get(name) {
            Some(w) if *w == got => seen += 1,
            Some(w) => bad.push(format!("{name}: {got} != {w}")),
            None => bad.push(format!("{name}: no expected hash ({got})")),
        }
    }
    if seen != WANT.len() {
        bad.push(format!("hashes matched {seen} of {} cases", WANT.len()));
    }
    assert!(bad.is_empty(), "mismatches:\n{}", bad.join("\n"));
}

#[test]
fn sheetflange_is_still_exact_only_and_the_other_sheet_types_are_not_built_yet() {
    // PAR-010 interim wiring: sheetbase builds; sheetflange is still skipped as not built (exact_only) and the
    // eleven other sheet types reach build_feature, where they answer build_failed.
    let p = serde_json::json!({
        "format": "partcraft", "version": 2, "name": "S", "resolution": 32,
        "features": [
            {"id": "f1", "type": "sketch", "name": "Sketch1", "plane": {"kind": "base", "name": "front"}, "sketch": {
                "seq": 1,
                "entities": [
                    {"id": "p1", "type": "point", "x": 0, "y": 0}, {"id": "p2", "type": "point", "x": 40, "y": 0},
                    {"id": "p3", "type": "point", "x": 40, "y": 30}, {"id": "p4", "type": "point", "x": 0, "y": 30},
                    {"id": "l1", "type": "line", "p1": "p1", "p2": "p2"}, {"id": "l2", "type": "line", "p1": "p2", "p2": "p3"},
                    {"id": "l3", "type": "line", "p1": "p3", "p2": "p4"}, {"id": "l4", "type": "line", "p1": "p4", "p2": "p1"}
                ], "constraints": [] }},
            {"id": "f2", "type": "sheetbase", "name": "BaseFlange1", "sketch": "f1", "t": 1.5, "r": 1, "k": 0.4, "depth": 20, "reverse": false},
            {"id": "f3", "type": "sheetflange", "name": "EdgeFlange1", "edge": null},
            {"id": "f4", "type": "sheetjoin", "name": "Join1", "edges": [], "r": null}
        ]
    });
    assert!(!part::exact_only("sheetbase"));
    assert!(part::exact_only("sheetflange"));
    assert!(!part::exact_only("sheetjoin"));
    let r = kernel::regenerate(&p, None);
    let st = |id: &str| jv::s(r.results.get(id).unwrap_or(&Value::Null), "status").to_string();
    assert_eq!(st("f2"), "ok");
    assert_eq!(st("f3"), "skipped");
    assert!(jv::s(r.results.get("f3").unwrap_or(&Value::Null), "message").contains("not built"));
    assert_eq!(st("f4"), "error");
    assert!(jv::s(r.results.get("f4").unwrap_or(&Value::Null), "message").contains("FEATURES[f.type] is not a function"));
    assert!(r.sheetmetal.get("f2").is_some());
    // the sheet state comes back with the rebuild as JS regenerate returns it
    let j = r.to_json();
    assert!(j.get("sheetmetal").and_then(|s| s.get("f2")).is_some());
}

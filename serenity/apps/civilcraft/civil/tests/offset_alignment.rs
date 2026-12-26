//! offset-alignment.js: the straight offset / taper / S curve / widening, the concentric arc, the vertical cross slopes
//! and elevation table, the own stationing and the cleaner (the hand-worked values of the JS test).

use cc_civil::alignment::{Pi, build_alignment};
use cc_civil::offset_alignment::*;
use cc_civil::profile::{Pvi, build_profile};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn mk(hz: Value, vt: Option<Value>, extra: Value) -> Value {
    let mut v = json!({ "id": "oa1", "name": "T", "parent": "a1", "hz": hz });
    if let Some(t) = vt {
        v["vt"] = t;
    }
    if let Some(o) = extra.as_object() {
        for (k, x) in o {
            v[k] = x.clone();
        }
    }
    v
}
fn at(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}
fn straight() -> cc_civil::alignment::Alignment {
    build_alignment(&[Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() }, Pi { x: 1000.0, y: 0.0, r: 0.0, ..Default::default() }], 0.0)
}
fn prof() -> cc_civil::profile::Profile {
    build_profile(&[
        Pvi { sta: 0.0, z: 100.0, l: Some(0.0), k: None, r: 0.0 },
        Pvi { sta: 1000.0, z: 110.0, l: Some(0.0), k: None, r: 0.0 },
    ])
}
fn arc_left() -> cc_civil::alignment::Alignment {
    build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() },
            Pi { x: 1000.0, y: 0.0, r: 500.0, ..Default::default() },
            Pi { x: 1000.0, y: 1000.0, r: 0.0, ..Default::default() },
        ],
        0.0,
    )
}

#[test]
fn the_straight_parent_offsets() {
    let s = straight();
    let p = prof();
    let o = build_offset_alignment(&mk(json!([{ "sta": 0, "off": 12 }]), None, json!({})), Some(&s), Some(&p));
    assert!(o.ok(), "{:?}", o.errors);
    near(o.length, 1000.0, 1e-12, "a constant offset keeps the length");
    let q = o.at_parent_station(500.0);
    near(at(&q, "x"), 500.0, 1e-9, "x");
    near(at(&q, "y"), -12.0, 1e-9, "right 12 is y = -12");
    near(at(&q, "sta"), 500.0, 1e-9, "own station");
    near(at(&q, "off"), 12.0, 1e-9, "offset");
    let l = build_offset_alignment(&mk(json!([{ "sta": 0, "off": -12 }]), None, json!({})), Some(&s), Some(&p));
    near(at(&l.at_parent_station(500.0), "y"), 12.0, 1e-9, "left 12 is y = +12");
    let t = build_offset_alignment(&mk(json!([{ "sta": 0, "off": 0 }, { "sta": 1000, "off": 12 }]), None, json!({})), Some(&s), Some(&p));
    near(t.length, 1000.0719974081866, 1e-10, "a taper is a straight line: hypot(1000, 12)");
    near(at(&t.at_parent_station(500.0), "y"), -6.0, 1e-12, "taper is linear in station");
    near(at(&t.at_parent_station(300.0), "dir"), -(12.0_f64).atan2(1000.0), 1e-12, "the taper heading is the line heading");
    let sc = build_offset_alignment(
        &mk(json!([{ "sta": 0, "off": 0 }, { "sta": 1000, "off": 12, "tr": "curve" }]), None, json!({})),
        Some(&s),
        Some(&p),
    );
    near(at(&sc.at_parent_station(500.0), "y"), -6.0, 1e-12, "the S curve is half way at the middle");
    near(at(&sc.at_parent_station(0.0), "dir"), 0.0, 1e-12, "level at the start");
    near(at(&sc.at_parent_station(1000.0), "dir"), 0.0, 1e-12, "level at the end");
    let w = build_offset_alignment(
        &mk(json!([{ "sta": 0, "off": 6 }, { "sta": 300, "off": 18, "widen": 100 }]), None, json!({})),
        Some(&s),
        Some(&p),
    );
    for (sta, off) in [(200.0, 6.0), (300.0, 6.0), (350.0, 12.0), (400.0, 18.0), (900.0, 18.0)] {
        near(w.offset_at(sta), off, 1e-9, &format!("widening at {sta}"));
    }
}

#[test]
fn the_concentric_arc_and_the_own_stationing() {
    let left = arc_left();
    let arc = left
        .elements
        .iter()
        .find_map(|e| if let cc_civil::alignment::Element::Arc(a) = e { Some(a.clone()) } else { None })
        .expect("an arc");
    near(arc.r, 500.0, 1e-9, "the parent's arc radius");
    near(arc.len, 250.0 * std::f64::consts::PI, 1e-9, "and length");
    let o = build_offset_alignment(&mk(json!([{ "sta": 0, "off": 20 }]), None, json!({})), Some(&left), None);
    assert!(o.ok(), "{:?}", o.errors);
    near(o.length, 1000.0 + 520.0 * std::f64::consts::FRAC_PI_2, 1e-9, "right 20 of a left turn is outside: length 1000 + 520 π/2");
    let mid = o.at_parent_station(500.0 + 250.0 * std::f64::consts::FRAC_PI_2);
    near(at(&mid, "x"), 867.6955262170047, 1e-9, "the mid-arc x");
    near(at(&mid, "y"), 132.30447378299533, 1e-9, "the mid-arc y");
    let bad = build_offset_alignment(&mk(json!([{ "sta": 0, "off": -520 }]), None, json!({})), Some(&left), None);
    assert!(!bad.ok() && !bad.errors.is_empty(), "an offset past the centre of the curve is refused");
    let edge = build_offset_alignment(&mk(json!([{ "sta": 0, "off": -499 }]), None, json!({})), Some(&left), None);
    assert!(edge.ok(), "left 499 on radius 500 is still fine");
    // own stationing: the start offset and a from / to range
    let s = straight();
    let p3 = build_offset_alignment(&mk(json!([{ "sta": 0, "off": 7 }]), None, json!({ "start": 5000 })), Some(&s), None);
    near(p3.start, 5000.0, 1e-9, "own start station");
    near(at(&p3.point_at(5500.0), "x"), 500.0, 1e-9, "the own stationing runs from the start");
    near(p3.end, 6000.0, 1e-9, "and the end");
    let part = build_offset_alignment(&mk(json!([{ "sta": 0, "off": 7 }]), None, json!({ "from": 200, "to": 700 })), Some(&s), None);
    near(part.length, 500.0, 1e-9, "from / to limit the length");
    near(part.start, 200.0, 1e-9, "own start is the parent station where it begins");
    let q = part.at_parent_station(0.0);
    near(at(&q, "psta"), 200.0, 1e-9, "clamped to the range");
    assert_eq!(q["outside"], json!(true), "and said outside");
}

#[test]
fn the_vertical_cross_slopes_and_elevation_table() {
    let s = straight();
    let p = prof();
    let z = |vt: Option<Value>, off: f64, sta: f64, with_prof: bool| -> Option<f64> {
        build_offset_alignment(&mk(json!([{ "sta": 0, "off": off }]), vt, json!({})), Some(&s), if with_prof { Some(&p) } else { None })
            .elevation_at_parent(sta)
    };
    near(z(None, 12.0, 500.0, true).unwrap(), 105.0, 1e-12, "no vertical entries follows the parent profile");
    near(z(Some(json!([{ "sta": 0, "slope": -0.02 }])), 12.0, 500.0, true).unwrap(), 104.76, 1e-12, "right 12 at -2 %");
    near(z(Some(json!([{ "sta": 0, "slope": 0.02 }])), -12.0, 500.0, true).unwrap(), 104.76, 1e-12, "left 12 at +2 % (a crown)");
    near(
        z(Some(json!([{ "sta": 0, "slope": -0.02 }, { "sta": 1000, "slope": 0.06 }])), 12.0, 500.0, true).unwrap(),
        105.24,
        1e-12,
        "slope -2 % to +6 %: 2 % at 500",
    );
    near(
        z(Some(json!([{ "sta": 0, "z": 50 }, { "sta": 1000, "z": 60 }])), 12.0, 250.0, true).unwrap(),
        52.5,
        1e-12,
        "elevation entries 50 and 60: 52.5 at 250",
    );
    near(
        z(Some(json!([{ "sta": 0, "z": 100 }, { "sta": 500, "z": 100 }, { "sta": 1000, "z": 110 }])), 0.0, 750.0, true).unwrap(),
        105.0,
        1e-12,
        "own profile with a grade break: 105 at 750",
    );
    assert!(
        z(Some(json!([{ "sta": 0, "slope": -0.02 }])), 12.0, 500.0, false).is_none(),
        "a parent with no profile gives no elevation from a slope"
    );
    let both = build_offset_alignment(
        &mk(
            json!([{ "sta": 0, "off": 12 }]),
            Some(json!([{ "sta": 200, "z": 70 }, { "sta": 400, "z": 80 }, { "sta": 0, "slope": -0.02 }])),
            json!({}),
        ),
        Some(&s),
        Some(&p),
    );
    near(both.elevation_at_parent(300.0).unwrap(), 75.0, 1e-12, "inside the elevation entries: 75");
    near(both.elevation_at_parent(100.0).unwrap(), 100.0 + 1.0 - 0.24, 1e-12, "outside them the slope applies");
    let q = build_offset_alignment(
        &mk(json!([{ "sta": 0, "off": 12 }]), Some(json!([{ "sta": 0, "slope": -0.02 }])), json!({})),
        Some(&s),
        Some(&p),
    )
    .at_parent_station(500.0);
    near(at(&q, "slope"), -0.02, 1e-12, "atParentStation carries the slope");
    near(at(&q, "z"), 104.76, 1e-12, "and the elevation");
}

#[test]
fn the_cleaner_and_the_bad_tables() {
    let s = straight();
    assert!(!build_offset_alignment(&mk(json!([{ "sta": 0, "off": 5 }]), None, json!({})), None, None).errors.is_empty(), "no parent");
    assert!(
        !build_offset_alignment(&mk(json!([{ "sta": 0, "off": 5 }, { "sta": 0, "off": 6 }]), None, json!({})), Some(&s), None).ok(),
        "two entries at one station with different offsets"
    );
    assert!(
        build_offset_alignment(&mk(json!([{ "sta": 0, "off": 5 }, { "sta": 0, "off": 5 }]), None, json!({})), Some(&s), None).ok(),
        "the same entry twice is one"
    );
    assert!(
        !build_offset_alignment(&mk(json!([{ "sta": 0, "off": 5 }]), Some(json!([{ "sta": 0, "z": 100 }])), json!({})), Some(&s), None)
            .ok(),
        "one elevation entry alone"
    );
    let c = clean_offset_alignment(Some(&json!({ "parent": "a1", "hz": [{ "sta": 0, "off": 1 }], "from": 600, "to": 500 })));
    let c = c.expect("a record");
    assert!(c.get("to").is_none(), "cleaner drops a to before from");
    assert!(clean_offset_alignment(Some(&json!({ "parent": "zz", "hz": [] }))).is_none());
    assert!(clean_offset_alignment(Some(&json!({ "parent": "../x", "hz": [{ "sta": 0, "off": 1 }] }))).is_none());
    assert!(clean_offset_alignment(None).is_none());
    let c = clean_offset_alignment(Some(&json!({ "id": "oa7", "name": "<b>x</b>\u{7}", "parent": "a1",
        "hz": [{ "sta": 5, "off": 1, "tr": "bogus", "widen": -1 }, { "sta": "x", "off": 1 }, { "sta": 1, "off": 1e12 }, { "sta": 0, "off": 2 }],
        "vt": [{ "sta": 3, "slope": 99 }, { "sta": 4, "slope": 0.01, "z": 5 }], "extra": 1 }))).expect("the cleaned record");
    assert_eq!(c["id"], json!("oa7"));
    assert_eq!(c["hz"].as_array().unwrap().len(), 2, "the sorted plan table's bad rows dropped");
    assert_eq!(c["hz"][0]["sta"], json!(0.0));
    assert!(c["hz"][1].get("tr").is_none(), "a bogus transition is not kept");
    assert!(c["hz"][1].get("widen").is_none(), "nor a negative widen");
    assert_eq!(c["vt"].as_array().unwrap().len(), 1, "the bad slope dropped, the slope+z row kept");
    assert_eq!(c["vt"][0]["slope"], json!(0.01));
    assert!(c.get("extra").is_none(), "unknown keys gone");
    let name = c["name"].as_str().unwrap_or("");
    assert!(!name.contains('\u{7}'), "control characters cleaned");
}

#[test]
fn the_polyline_to_alignment_and_projection() {
    let s = straight();
    let o = build_offset_alignment(&mk(json!([{ "sta": 0, "off": 12 }]), None, json!({})), Some(&s), None);
    let pl = o.polyline(f64::INFINITY, std::f64::consts::PI / 360.0);
    assert!(pl.len() >= 2, "the offset line's plan points");
    near(pl[0]["y"].as_f64().unwrap(), -12.0, 1e-9, "the offset line is 12 right");
    near(pl[pl.len() - 1]["sta"].as_f64().unwrap(), o.length, 1e-9, "the last station is the length");
    let al = o.to_alignment().expect("the Alignment form");
    near(al.end - al.start, o.length, 1e-9, "the Alignment form has the same length");
    near(pl.len() as f64, 2.0, 1e-9, "a straight constant offset is one line: two points");
    // the concentric arc is one exact arc
    let left = arc_left();
    let oa = build_offset_alignment(&mk(json!([{ "sta": 0, "off": 20 }]), None, json!({})), Some(&left), None);
    let aa = oa.to_alignment().expect("the arc's Alignment form");
    let arc = aa
        .elements
        .iter()
        .find_map(|e| if let cc_civil::alignment::Element::Arc(a) = e { Some(a.clone()) } else { None })
        .expect("an arc element");
    near(arc.r, 520.0, 1e-9, "the concentric arc radius");
    near(arc.c.x, 500.0, 1e-9, "the same centre x");
    near(arc.c.y, 500.0, 1e-9, "the same centre y");
    near(aa.end - aa.start, oa.length, 1e-9, "and the same length");
    // pointAt(500) then stationOffsetAt gives the same station and offset 0
    let q = o.point_at(500.0);
    let back = o.station_offset_at(q["x"].as_f64().unwrap(), q["y"].as_f64().unwrap());
    near(back["sta"].as_f64().unwrap(), 500.0, 1e-6, "the station comes back");
    assert!(back["off"].as_f64().unwrap().abs() < 1e-6, "offset 0 on the line");
    // a point 5 to the right of the offset line: off 5, parentOff 17
    let p2 = o.station_offset_at(500.0, -17.0);
    near(p2["off"].as_f64().unwrap(), 5.0, 1e-6, "5 right of the offset line");
    near(p2["parentOff"].as_f64().unwrap(), 17.0, 1e-6, "17 right of the parent");
    // the parent / own stationing inverses
    let ps = o.parent_station_of(777.7).unwrap();
    near(o.station_of_parent(ps).unwrap(), 777.7, 1e-9, "stationOfParent and parentStationOf are inverses");
}

#[test]
fn the_project_install_builds_and_lists_the_offsets() {
    let mut p = cc_civil::project::Project::new();
    p.change("offsets", &mut |s| {
        s["alignments"] = json!([{ "id": "a1", "name": "Road", "start": 0,
            "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
            "pvis": [{ "sta": 0, "z": 100, "L": 0 }, { "sta": 1000, "z": 100, "L": 0 }] }]);
        s["offsetAlignments"] = json!([{ "id": "oa1", "name": "Left edge", "parent": "a1", "hz": [{ "sta": 0, "off": -14 }, { "sta": 1000, "off": -20 }], "vt": [{ "sta": 0, "slope": 0.03 }] }]);
    });
    let rec = p.state["offsetAlignments"][0].clone();
    let one = project_offset_alignment(&mut p, &rec);
    assert_eq!(one["ok"], json!(true), "{one}");
    near(one["length"].as_f64().unwrap(), 1000.0_f64.hypot(6.0), 1e-6, "the offset line's length (a taper from -14 to -20)");
    let list = project_offset_alignments(&mut p);
    assert_eq!(list.len(), 1, "one offset alignment");
    assert_eq!(list[0]["oa"]["ok"], json!(true));
    assert_eq!(list[0]["parent"]["id"], json!("a1"));
    let deps = project_offset_deps(&p);
    assert!(deps.contains("hz") && deps.contains("oa1"), "the deps carry the state's offset alignments: {deps}");
}

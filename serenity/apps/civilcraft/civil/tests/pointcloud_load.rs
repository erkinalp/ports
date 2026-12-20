//! pointcloud.js (0.5 SG.1 / 0.6 PF.1): the loading half — the Keeper (even thinning, halving), the bounds, clamp16,
//! the intensity stretch, ptxInfo and scanText + finish.

use cc_civil::i18n::{self, F};
use cc_civil::pointcloud::{clamp16, finish, intensities, ptx_info, scan_text, text_columns, Bounds, Keeper};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

#[test]
fn the_keeper_bounds_ptx_and_text_scan() {
    // ---- Keeper: the halving and the accumulator, from the Node oracle
    let mut k = Keeper::new(5.0, 1.0, true, true, true);
    for i in 0..10 {
        if k.want() {
            let v = i as f64;
            k.put(v, v * 2.0, v * 3.0, v * 10.0, v * 10.0 + 1.0, v * 10.0 + 2.0, v + 0.5, v);
        }
    }
    assert_eq!((k.n, k.rate, k.acc), (4, 0.25, 0.0));
    assert_eq!(&k.x[..k.n], &[0.0, 4.0, 7.0, 9.0]);
    assert_eq!(&k.y[..k.n], &[0.0, 8.0, 14.0, 18.0]);
    assert_eq!(&k.z[..k.n], &[0.0, 12.0, 21.0, 27.0]);
    assert_eq!(&k.rgb.clone().unwrap()[..k.n * 3], &[0, 1, 2, 40, 41, 42, 70, 71, 72, 90, 91, 92]);
    assert_eq!(&k.inten.clone().unwrap()[..k.n], &[0.5, 4.5, 7.5, 9.5]);
    assert_eq!(&k.cls.clone().unwrap()[..k.n], &[0, 4, 7, 9]);
    let mut k2 = Keeper::new(2.7, 0.6, false, false, false);
    let mut wants = Vec::new();
    for i in 0..6 {
        let w = k2.want();
        wants.push(w);
        if w {
            k2.put(i as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        }
    }
    assert_eq!(k2.cap, 2);
    assert_eq!(wants, vec![false, true, false, true, false, true]);
    assert_eq!((k2.rate, k2.n), (0.3, 2));
    assert_eq!(&k2.x[..k2.n], &[1.0, 5.0]);
    // ---- Bounds
    let mut b = Bounds::new();
    for (x, y, z) in [(1.0, 2.0, 3.0), (-4.0, 5.0, -6.0), (0.0, 0.0, 0.0)] {
        b.add(x, y, z);
    }
    same(
        &json!({ "min": b.min, "max": b.max, "n": b.n }),
        &json!({ "min": [-4, 0, -6], "max": [1, 5, 3], "n": 3 }),
        "the bounds",
    );
    // ---- clamp16 and the intensity stretch
    let cl: Vec<f64> = [-1.0, 0.4, 2.6, 70000.0, 65535.0, 0.0].iter().map(|v| clamp16(*v)).collect();
    assert_eq!(cl, vec![0.0, 0.0, 3.0, 65535.0, 65535.0, 0.0]);
    let stretch = |a: &[f64]| intensities(&a.iter().map(|v| f64::from(*v as f32)).collect::<Vec<_>>(), a.len());
    assert_eq!(stretch(&[0.5, 1.5, 2.5]), vec![0u16, 32768, 65535]);
    assert_eq!(stretch(&[0.0, 10.0, 65535.0]), vec![0u16, 10, 65535]);
    assert_eq!(stretch(&[0.0, 10.0, 70000.0]), vec![0u16, 9, 65535]);
    assert_eq!(stretch(&[5.0, 5.0, 5.0]), vec![5u16, 5, 5]);
    assert_eq!(stretch(&[3.25, 3.25, 7.5]), vec![0u16, 0, 65535]);
    // ---- ptxInfo
    let ptx = "2\n3\n0 0 0\n0 0 0\n0 0 0\n0 0 0\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n1 2 3 0.5 10 20 30\n4 5 6 1 40 50 60\n7 8 9 2\n";
    let info = ptx_info("a.ptx", ptx.len() as f64, ptx.as_bytes()).expect("ptx info");
    let mut want = cc_civil::pointcloud::plain_info("a.ptx", "ptx", ptx.len() as f64);
    if let Some(o) = want.as_object_mut() {
        o.insert("count".into(), json!(7));
        o.insert("estimate".into(), json!(true));
        o.insert("color".into(), json!(true));
        o.insert("intensity".into(), json!(true));
        o.insert("unit".into(), json!("m"));
        o.insert("zUnit".into(), json!("m"));
        o.insert("ptx".into(), json!({ "columns": 7 }));
    }
    same(&info, &want, "ptxInfo of a scan with 7-column rows");
    let ptx_empty_rows = "1\n2\n0 0 0\n0 0 0\n0 0 0\n0 0 0\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n";
    let info = ptx_info("c.ptx", ptx_empty_rows.len() as f64, ptx_empty_rows.as_bytes()).expect("ptx info");
    let mut want = cc_civil::pointcloud::plain_info("c.ptx", "ptx", ptx_empty_rows.len() as f64);
    if let Some(o) = want.as_object_mut() {
        o.insert("count".into(), json!(2));
        o.insert("estimate".into(), json!(true));
        o.insert("color".into(), json!(false));
        o.insert("intensity".into(), json!(true));
        o.insert("unit".into(), json!("m"));
        o.insert("zUnit".into(), json!("m"));
        o.insert("ptx".into(), json!({ "columns": 4 }));
    }
    same(&info, &want, "ptxInfo with no rows after the header: columns x rows");
    let bad_ptx = "2\n3\n0 0 0\n";
    assert_eq!(
        ptx_info("b.ptx", bad_ptx.len() as f64, bad_ptx.as_bytes()).expect_err("a short head"),
        i18n::t("pc.ptx.bad", &[("name", F::from("b.ptx"))])
    );
    let bad_shape = "2\n3\n0\n0 0 0\n0 0 0\n0 0 0\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n";
    assert_eq!(
        ptx_info("e.ptx", bad_shape.len() as f64, bad_shape.as_bytes()).expect_err("a wrong line shape"),
        i18n::t("pc.ptx.bad", &[("name", F::from("e.ptx"))])
    );
    // ---- scanText + finish: the Node oracle's text
    let text = "9\n1 2 3 4 5 6 7\n8 9 10 0.5 100 150 200\nbad line here x y z\n\n11 12 13\n14 15 16 1 2 3 4\n";
    let cols = text_columns(7);
    let mut keep = Keeper::new(2.0, 1.0, true, true, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    let read = scan_text(text, &cols, &mut keep, &mut box_b, &mut notes);
    assert_eq!(read, 4.0, "the count line is skipped; the bad line is skipped; 4 points read");
    same(
        &Value::Array(notes.clone()),
        &json!([i18n::t("pc.text.skipped", &[("n", F::from(1)), ("count", F::from("1"))])]),
        "the skipped-line note",
    );
    same(
        &json!({ "min": box_b.min, "max": box_b.max, "n": box_b.n }),
        &json!({ "min": [1, 2, 3], "max": [14, 15, 16], "n": 4 }),
        "the bounds of every point read",
    );
    assert_eq!((keep.n, keep.rate), (2, 0.5));
    assert_eq!(&keep.x[..keep.n], &[1.0, 11.0]);
    assert_eq!(&keep.y[..keep.n], &[2.0, 12.0]);
    assert_eq!(&keep.z[..keep.n], &[3.0, 13.0]);
    assert_eq!(&keep.rgb.clone().unwrap()[..keep.n * 3], &[5, 6, 7, 0, 0, 0], "the 3-number row has no colours");
    assert_eq!(&keep.inten.clone().unwrap()[..keep.n], &[4.0, 0.0]);
    let info = json!({ "kind": "xyz", "count": 5, "unit": null, "zUnit": null });
    let cloud = finish("t.xyz", &info, &keep, &box_b, &BTreeMap::new(), read, &notes);
    assert_eq!((cloud.name.as_str(), cloud.kind.as_str()), ("t.xyz", "xyz"));
    assert_eq!((cloud.read, cloud.n), (4.0, 2));
    assert_eq!(cloud.origin, [1.0, 2.0, 3.0]);
    assert_eq!(cloud.pos, vec![0.0, 0.0, 0.0, 10.0, 10.0, 10.0]);
    assert_eq!(cloud.rgb, Some(vec![5, 6, 7, 0, 0, 0]));
    assert_eq!(cloud.inten, Some(vec![4u16, 0]));
    assert_eq!(cloud.cls, None);
    assert_eq!((cloud.min, cloud.max), ([1.0, 2.0, 3.0], [14.0, 15.0, 16.0]));
    assert_eq!((cloud.unit.clone(), cloud.z_unit.clone()), (None, None));
    same(
        &Value::Array(cloud.notes.clone()),
        &json!([i18n::t("pc.text.skipped", &[("n", F::from(1)), ("count", F::from("1"))])]),
        "the notes carry through",
    );
    // the Cloud view: the intensities as 0..65535 numbers
    let cl = cloud.to_cloud();
    assert_eq!(cl.n(), 2);
    assert_eq!(cl.inten, Some(vec![4.0, 0.0]));
    assert_eq!(cl.pos, cloud.pos);
    // ---- finish: the 16-bit colours shifted by 8, all-zero colours noted, zUnit falling back to unit
    let mut k3 = Keeper::new(1.0, 1.0, true, false, false);
    k3.want();
    k3.put(0.1, 0.0, 0.0, 300.0, 400.0, 500.0, 0.0, 0.0);
    let mut b3 = Bounds::new();
    b3.add(0.1, 0.0, 0.0);
    let c3 = finish("c.ply", &json!({ "kind": "ply", "count": 1, "unit": "ft", "zUnit": null }), &k3, &b3, &BTreeMap::new(), 1.0, &[]);
    assert_eq!(c3.rgb, Some(vec![1, 1, 1]), "16-bit colours shift right by 8");
    assert_eq!(c3.pos[0], f64::from(0.1f32), "positions are float32");
    assert_eq!((c3.unit.clone(), c3.z_unit.clone()), (Some("ft".to_string()), Some("ft".to_string())));
    assert_eq!(c3.notes.len(), 0);
    let mut k4 = Keeper::new(1.0, 1.0, true, false, false);
    k4.want();
    k4.put(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let c4 = finish("d.ply", &json!({ "kind": "ply", "count": 1 }), &k4, &b3, &BTreeMap::new(), 1.0, &[]);
    assert_eq!(c4.rgb, None, "all-zero colours are left out");
    same(&Value::Array(c4.notes.clone()), &json!([i18n::t("pc.no_color", &[])]), "with the no-colour note");
    // a short LAS read is noted
    let c5 = finish("e.las", &json!({ "kind": "las", "count": 1234 }), &k4, &b3, &BTreeMap::new(), 1000.0, &[]);
    same(
        &Value::Array(c5.notes.clone()),
        &json!([i18n::t("pc.no_color", &[]), i18n::t("pc.read_short", &[("read", F::from("1,000")), ("count", F::from("1,234"))])]),
        "a short LAS read adds the read_short note",
    );
}

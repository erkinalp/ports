//! pointcloud.js: the PTX scan loader and `loadCloud` — the 10-line scan headers, the 4 × 4 transform, the missing
//! and skipped lines, several scans, a broken header, and the whole read of a text / PTX cloud (budget clamp, keeper,
//! bounds, notes, finish).

use cc_civil::i18n::{self, F};
use cc_civil::pointcloud::{load_cloud, pcd_info, ptx_info, text_info};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn frame(c: u32, r: u32) -> String {
    [
        c.to_string(),
        r.to_string(),
        "0 0 0".into(),
        "0 0 0".into(),
        "0 0 0".into(),
        "0 0 0".into(),
        "1 0 0 0".into(),
        "0 1 0 0".into(),
        "0 0 1 0".into(),
        "0 0 0 1".into(),
    ]
    .join("\n")
}

#[test]
fn the_ptx_scan_and_the_load_cloud() {
    // ---- one PTX scan: 2 x 3, the transform's last row (10, 20, 30, 1), a 7-column row, a 3-column row, a zero row, a bad line
    let ptx = "2\n3\n0 0 0\n0 0 0\n0 0 0\n0 0 0\n1 0 0 0\n0 1 0 0\n0 0 1 0\n10 20 30 1\n1 2 3 0.5 10 20 30\n4 5 6\n0 0 0\nbad line\n7 8 9 1 40 50 60\n";
    let bytes = ptx.as_bytes().to_vec();
    let info = ptx_info("a.ptx", bytes.len() as f64, &bytes).expect("ptx info");
    assert_eq!(info["count"].as_f64(), Some(7.0), "the info's count (from the byte rate)");
    let c = load_cloud("a.ptx", &bytes, &info, 100.0).expect("load ptx");
    assert_eq!((c.name.as_str(), c.kind.as_str()), ("a.ptx", "ptx"));
    assert_eq!((c.read, c.n), (3.0, 3));
    assert_eq!(c.origin, [11.0, 22.0, 33.0], "p . M adds the translation row");
    assert_eq!(c.pos, vec![0.0, 0.0, 0.0, 3.0, 3.0, 3.0, 6.0, 6.0, 6.0]);
    assert_eq!(c.rgb, Some(vec![10, 20, 30, 0, 0, 0, 40, 50, 60]), "a 3-column row has no colours");
    assert_eq!(c.inten, Some(vec![32768u16, 0, 65535]), "0.5 / 0 / 1 stretched to 0..65535");
    assert_eq!(c.cls, None);
    assert_eq!((c.min, c.max), ([11.0, 22.0, 33.0], [17.0, 28.0, 39.0]));
    assert_eq!((c.unit.clone(), c.z_unit.clone()), (Some("m".to_string()), Some("m".to_string())));
    same(
        &Value::Array(c.notes.clone()),
        &json!([
            i18n::t("pc.ptx.missing", &[("n", F::from(1.0)), ("count", F::from("1"))]),
            i18n::t("pc.text.skipped", &[("n", F::from(1.0)), ("count", F::from("1"))])
        ]),
        "the missing zero row and the skipped bad line",
    );
    // ---- two scans, the second with one row, then a third header broken off ("9 9")
    let ptx2 = format!("{}\n1 1 1\n2 2 2\n{}\n5 5 5\n9 9\n", frame(1, 2), frame(1, 1));
    let bytes2 = ptx2.as_bytes().to_vec();
    let info2 = ptx_info("b.ptx", bytes2.len() as f64, &bytes2).expect("ptx info");
    assert_eq!(info2["color"].as_bool(), Some(false), "3-column rows: no colours");
    let c2 = load_cloud("b.ptx", &bytes2, &info2, 5000.0).expect("load ptx");
    assert_eq!((c2.read, c2.n), (3.0, 3));
    assert_eq!(c2.origin, [1.0, 1.0, 1.0]);
    assert_eq!(c2.pos, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 4.0, 4.0, 4.0]);
    assert_eq!(c2.rgb, None);
    assert_eq!(c2.inten, Some(vec![0u16, 0, 0]));
    same(
        &Value::Array(c2.notes.clone()),
        &json!([
            i18n::t("pc.ptx.scans", &[("n", F::from(2.0)), ("count", F::from("2"))]),
            i18n::t("pc.ptx.stopped", &[("n", F::from(3.0))])
        ]),
        "two scans and the stopped third header",
    );
    // ---- a text cloud with 7 columns (colours and intensity), budget 100 (clamped to 1000)
    let txt = "1 2 3 0.5 10 20 30\n4 5 6 1 40 50 60\n7 8 9 0 7 8 9\n";
    let tb = txt.as_bytes().to_vec();
    let tinfo = text_info("a.pts", tb.len() as f64, &tb).expect("text info");
    let tc = load_cloud("a.pts", &tb, &tinfo, 100.0).expect("load text");
    assert_eq!((tc.kind.as_str(), tc.read, tc.n), ("xyz", 3.0, 3));
    assert_eq!(tc.origin, [1.0, 2.0, 3.0]);
    assert_eq!(tc.pos, vec![0.0, 0.0, 0.0, 3.0, 3.0, 3.0, 6.0, 6.0, 6.0]);
    assert_eq!(tc.rgb, Some(vec![10, 20, 30, 40, 50, 60, 7, 8, 9]));
    assert_eq!(tc.inten, Some(vec![32768u16, 65535, 0]));
    assert_eq!(tc.notes.len(), 0);
    assert_eq!((tc.unit.clone(), tc.z_unit.clone()), (None, None));
    // ---- the budget clamp: 1200 rows, budget 100 → the keeper's 1000 cap halves once
    let mut big = String::new();
    for i in 1..=1200 {
        big.push_str(&format!("{i} {} {}\n", 2 * i, 3 * i));
    }
    let bb = big.as_bytes().to_vec();
    let binfo = text_info("big.xyz", bb.len() as f64, &bb).expect("text info");
    assert_eq!(binfo["count"].as_f64(), Some(1200.0), "the estimated count");
    let bc = load_cloud("big.xyz", &bb, &binfo, 100.0).expect("load big");
    assert_eq!((bc.read, bc.n), (1200.0, 1000), "the clamped budget of 1000");
    assert_eq!(bc.origin, [1.0, 2.0, 3.0]);
    assert_eq!((bc.min, bc.max), ([1.0, 2.0, 3.0], [1200.0, 2400.0, 3600.0]));
    assert_eq!(&bc.pos[..9], &[1.0, 2.0, 3.0, 2.0, 4.0, 6.0, 3.0, 6.0, 9.0], "the first kept points");
    assert_eq!(
        &bc.pos[bc.pos.len() - 9..],
        &[1197.0, 2394.0, 3591.0, 1198.0, 2396.0, 3594.0, 1199.0, 2398.0, 3597.0],
        "the last kept points (1200, offset by the origin)"
    );
    assert_eq!(bc.notes.len(), 0);
    assert_eq!((bc.rgb.clone(), bc.inten.clone()), (None, None));
    // ---- an empty read is the pc.empty error
    let pcd_empty = "FIELDS x y z\nSIZE 4 4 4\nTYPE F F F\nCOUNT 1 1 1\nWIDTH 2\nHEIGHT 1\nDATA ascii\n";
    let eb = pcd_empty.as_bytes().to_vec();
    let einfo = pcd_info("e.pcd", eb.len() as f64, &eb).expect("pcd info");
    assert_eq!(einfo["count"].as_f64(), Some(2.0));
    let err = load_cloud("e.pcd", &eb, &einfo, 100.0).expect_err("no points read");
    assert_eq!(err, i18n::t("pc.empty", &[("name", F::from("e.pcd"))]));
    // the unported kinds say so
    let las_info = json!({ "kind": "las", "count": 10, "color": false, "intensity": false, "classes": false });
    assert!(load_cloud("x.las", &[], &las_info, 100.0).expect_err("las").contains("scanLas"));
    let e57_info = json!({ "kind": "e57", "count": 10 });
    assert!(load_cloud("x.e57", &[], &e57_info, 100.0).expect_err("e57").contains("loadE57"));
}

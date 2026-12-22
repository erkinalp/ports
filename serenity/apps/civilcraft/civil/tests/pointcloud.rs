//! pointcloud.js (0.5 SG.1 / 0.6 PF.2): the cloud sniffing and format cards, the column layout, the ASPRS class colours
//! and names, colouring by height / RGB / class / intensity, the modes, slices, snapping and summary.

use cc_civil::i18n::{self, F};
use cc_civil::pointcloud::{
    Cloud, class_colors, class_name, cloud_summary, color_modes, colorize, limits, native_card, native_error, nearest_on_screen, numbers,
    point_at, slice_of, sniff_cloud, text_columns,
};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn test_cloud() -> Cloud {
    let mut cc = BTreeMap::new();
    cc.insert(2, 1.0);
    cc.insert(6, 1.0);
    cc.insert(9, 1.0);
    cc.insert(99, 1.0);
    Cloud {
        pos: vec![0.0, 0.0, 0.0, 1.0, 2.0, 10.0, 2.0, 1.0, 20.0, 3.0, 0.0, 30.0],
        origin: [100.0, 200.0, 300.0],
        min: [0.0, 0.0, 0.0],
        max: [3.0, 2.0, 30.0],
        rgb: Some((1..=12).collect()),
        inten: Some(vec![0.1, 0.5, 0.2, 0.9]),
        cls: Some(vec![2, 6, 9, 99]),
        class_counts: cc,
        read: 4.0,
    }
}

#[test]
fn the_cloud_types_colouring_slices_and_summary() {
    assert_eq!(limits()["fileBytes"], json!(2_097_152_000i64));
    assert_eq!(limits()["budget"].as_f64(), Some(20_000_000.0));
    // sniffCloud: by signature, else by extension
    assert_eq!(sniff_cloud("a.las", None), Some("las"));
    assert_eq!(sniff_cloud("a.laz", None), Some("las"));
    assert_eq!(sniff_cloud("a.xyz", None), Some("xyz"));
    assert_eq!(sniff_cloud("a.pts", None), Some("xyz"));
    assert_eq!(sniff_cloud("a.ply", None), Some("ply"));
    assert_eq!(sniff_cloud("a.pcd", None), Some("pcd"));
    assert_eq!(sniff_cloud("a.ptx", None), Some("ptx"));
    assert_eq!(sniff_cloud("a.e57", None), Some("e57"));
    assert_eq!(sniff_cloud("A.LAS", None), Some("las"));
    assert_eq!(sniff_cloud("a.bin", None), None);
    assert_eq!(sniff_cloud("", None), None);
    assert_eq!(sniff_cloud("b.bin", Some(b"LASF\x01")), Some("las"), "the LAS signature");
    assert_eq!(sniff_cloud("b.bin", Some(b"ASTM-E57")), Some("e57"), "the E57 signature");
    assert_eq!(sniff_cloud("b.bin", Some(b"ply\n")), Some("ply"), "ply + LF");
    assert_eq!(sniff_cloud("b.bin", Some(b"ply\r")), Some("ply"), "ply + CR");
    assert_eq!(sniff_cloud("b.bin", Some(b"ply ")), None, "ply without LF/CR is no signature");
    assert_eq!(sniff_cloud("b.bin", Some(b"ply")), None);
    assert_eq!(sniff_cloud("b.bin", Some(b"# .PCD v0.7")), Some("pcd"));
    assert_eq!(sniff_cloud("b.bin", Some(b"VERSION .7")), Some("pcd"));
    assert_eq!(sniff_cloud("b.bin", Some(b"VERSION 0.7")), Some("pcd"));
    // the native format error and card
    let ne = native_error("site.rcp", "rcp");
    assert_eq!(ne["code"], json!("native"));
    assert_eq!(ne["format"], json!("rcp"));
    assert_eq!(ne["userFacing"], json!(true));
    assert_eq!(ne["message"], json!(i18n::t("pc.native.short", &[("name", F::from("site.rcp")), ("format", F::from("ReCap project"))])));
    let nc = native_card("site.rcp", "rcp");
    assert_eq!(nc["title"], json!(i18n::t("pc.native.title", &[])));
    assert_eq!(nc["body"], json!(i18n::t("pc.native.body", &[("name", F::from("site.rcp")), ("format", F::from("ReCap project"))])));
    assert_eq!(nc["how"], json!(i18n::t("pc.native.how.rcp", &[])));
    assert_eq!(native_card("s.fls", "fls")["how"], json!(i18n::t("pc.native.how.fls", &[])));
    assert_eq!(native_card("s.zfs", "zfs")["how"], json!(i18n::t("pc.native.how.zfs", &[])));
    // textColumns
    same(&text_columns(7), &json!({ "n": 7, "i": 3, "rgb": 4 }), "7 columns (PTS)");
    same(&text_columns(6), &json!({ "n": 6, "i": -1, "rgb": 3 }), "6 columns");
    same(&text_columns(4), &json!({ "n": 4, "i": 3, "rgb": -1 }), "4 columns");
    same(&text_columns(3), &json!({ "n": 3, "i": -1, "rgb": -1 }), "3 columns");
    same(&text_columns(10), &json!({ "n": 10, "i": 3, "rgb": 4 }), "10 columns");
    // CLASS_COLORS and the ASPRS names
    let cc = class_colors();
    assert_eq!(cc.as_object().unwrap().len(), 19);
    assert_eq!(cc["0"], json!([150, 150, 150]));
    assert_eq!(cc["2"], json!([160, 120, 70]));
    assert_eq!(cc["6"], json!([215, 70, 50]));
    assert_eq!(cc["18"], json!([80, 80, 80]));
    assert_eq!(class_name(2), Some(i18n::t("las.class.2", &[])));
    assert_eq!(class_name(0), Some(i18n::t("las.class.0", &[])));
    assert_eq!(class_name(19), None);
    // the cloud and its colouring
    let cloud = test_cloud();
    assert_eq!(cloud.n(), 4);
    assert_eq!(colorize(&cloud, "height", [0, 0, 0]), vec![48, 74, 191, 51, 179, 89, 217, 64, 38, 217, 64, 38]);
    assert_eq!(colorize(&cloud, "rgb", [0, 0, 0]), (1..=12).collect::<Vec<u8>>());
    assert_eq!(colorize(&cloud, "single", [10, 20, 30]), vec![10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30]);
    assert_eq!(colorize(&cloud, "single", [200, 200, 200]).len(), 12);
    assert_eq!(colorize(&cloud, "class", [0, 0, 0]), vec![160, 120, 70, 215, 70, 50, 50, 110, 220, 200, 200, 200]);
    assert_eq!(colorize(&cloud, "intensity", [0, 0, 0]), vec![40, 40, 40, 126, 126, 126, 62, 62, 62, 212, 212, 212]);
    let mut no_rgb = cloud.clone();
    no_rgb.rgb = None;
    assert_eq!(
        colorize(&no_rgb, "rgb", [0, 0, 0]),
        vec![48, 74, 191, 51, 179, 89, 217, 64, 38, 217, 64, 38],
        "rgb without colours falls back to height"
    );
    let mut two = Cloud::default();
    two.pos = vec![0.0, 0.0, 5.0, 1.0, 1.0, 15.0];
    two.origin = [0.0, 0.0, 0.0];
    two.min = [0.0, 0.0, 5.0];
    two.max = [1.0, 1.0, 15.0];
    two.inten = Some(vec![2.0, 2.0]);
    two.read = 2.0;
    assert_eq!(colorize(&two, "intensity", [0, 0, 0]), vec![40, 40, 40, 40, 40, 40], "a flat intensity range gives 40");
    assert_eq!(colorize(&two, "height", [0, 0, 0]), vec![48, 74, 191, 217, 64, 38]);
    // colorModes
    assert_eq!(color_modes(&cloud), vec!["rgb", "height", "intensity", "class", "single"]);
    let mut plain = cloud.clone();
    plain.rgb = None;
    plain.inten = None;
    plain.cls = None;
    assert_eq!(color_modes(&plain), vec!["height", "single"]);
    let mut one_class = cloud.clone();
    one_class.class_counts = BTreeMap::from([(2, 4.0)]);
    assert_eq!(color_modes(&one_class), vec!["rgb", "height", "intensity", "single"], "one class: no class mode");
    // slices
    assert_eq!(slice_of(&cloud, Some("z"), 320.0, 10.0), vec![2]);
    assert_eq!(slice_of(&cloud, Some("x"), 100.5, 2.0), vec![0, 1]);
    assert_eq!(slice_of(&cloud, Some("z"), 40.0, 100.0), Vec::<u32>::new());
    assert_eq!(slice_of(&cloud, Some("q"), 320.0, 10.0), vec![2], "an unknown axis is z");
    assert_eq!(slice_of(&cloud, None, 320.0, 10.0), vec![2]);
    // pointAt
    assert_eq!(point_at(&cloud, 0), [100.0, 200.0, 300.0]);
    assert_eq!(point_at(&cloud, 2), [102.0, 201.0, 320.0]);
    // nearestOnScreen: the world x / y as screen coordinates
    let screen = |x: f64, y: f64, _z: f64| Some([x, y]);
    assert_eq!(nearest_on_screen(&cloud, None, &screen, 101.0, 200.0, 1.0), 0);
    assert_eq!(nearest_on_screen(&cloud, Some(&[1, 2, 3]), &screen, 102.0, 201.0, 1.0), 2);
    assert_eq!(nearest_on_screen(&cloud, Some(&[1]), &screen, 102.0, 201.0, 0.5), -1);
    let none = |_: f64, _: f64, _: f64| None;
    assert_eq!(nearest_on_screen(&cloud, None, &none, 100.0, 200.0, 10.0), -1, "no screen point matches");
    // cloudSummary
    same(
        &cloud_summary(&cloud),
        &json!({
            "read": 4, "kept": 4, "size": [3, 2, 30],
            "classes": [
                { "c": 2, "name": i18n::t("las.class.2", &[]), "n": 1 },
                { "c": 6, "name": i18n::t("las.class.6", &[]), "n": 1 },
                { "c": 9, "name": i18n::t("las.class.9", &[]), "n": 1 },
                { "c": 99, "name": i18n::t("pc.class.other", &[("c", F::from(99))]), "n": 1 }
            ]
        }),
        "the cloud summary",
    );
    // numbers: whitespace, commas and semicolons; a token that is not a number fails the line
    assert_eq!(numbers(" 1, 2.5;3\t4 "), Some(vec![1.0, 2.5, 3.0, 4.0]));
    assert_eq!(numbers("1,,2"), Some(vec![1.0, 2.0]));
    assert_eq!(numbers("1 x 2"), None);
    assert_eq!(numbers("1e3 -5"), Some(vec![1000.0, -5.0]));
    assert_eq!(numbers(""), Some(vec![]));
}

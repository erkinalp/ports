//! pointcloud.js (0.5 SG.1 / 0.6 PF.1): the header / info parsers — textInfo (PTS count line, columns, estimate),
//! plyInfo (the PLY header: format, elements, properties, xyz / colour / intensity, faces note) and pcdInfo (the PCD
//! header: FIELDS / SIZE / TYPE / COUNT, the data encoding, the record layout and the viewpoint note).

use cc_civil::i18n::{self, F};
use cc_civil::pointcloud::{pcd_info, plain_info, ply_info, text_info, us_num};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn base(name: &str, kind: &str, size: f64) -> Value {
    plain_info(name, kind, size)
}

#[test]
fn the_text_ply_and_pcd_headers() {
    // us_num: the en-US grouping the notes use
    assert_eq!(us_num(2.0), "2");
    assert_eq!(us_num(1234.0), "1,234");
    assert_eq!(us_num(1234567.0), "1,234,567");
    // ---- textInfo
    let t1 = "1,2,3,4,5,6,7\n2,3,4,5,6,7,8\n3,4,5\n\n4,5,6,7\n";
    let info = text_info("a.pts", t1.len() as f64, t1.as_bytes()).expect("text info");
    same(
        &info,
        &json!({
            "kind": "xyz", "name": "a.pts", "size": t1.len(), "count": 4, "estimate": true, "min": null, "max": null,
            "color": true, "intensity": true, "classes": false, "crs": null, "code": null,
            "crsNote": i18n::t("las.crs.none", &[]), "unit": null, "zUnit": null, "notes": [], "las": null,
            "columns": { "n": 7, "i": 3, "rgb": 4 }
        }),
        "textInfo of the PTS-like file",
    );
    let t2 = "5\n1 2 3\n4 5 6\n7 8 9\n";
    let info = text_info("b.xyz", t2.len() as f64, t2.as_bytes()).expect("text info");
    same(
        &info,
        &json!({
            "kind": "xyz", "name": "b.xyz", "size": t2.len(), "count": 5, "estimate": false, "min": null, "max": null,
            "color": false, "intensity": false, "classes": false, "crs": null, "code": null,
            "crsNote": i18n::t("las.crs.none", &[]), "unit": null, "zUnit": null, "notes": [], "las": null,
            "columns": { "n": 3, "i": -1, "rgb": -1 }
        }),
        "textInfo of a PTS file with its count line",
    );
    let e = text_info("c.xyz", 6.0, b"hello\n").expect_err("no rows");
    assert_eq!(e, i18n::t("pc.text.none", &[("name", F::from("c.xyz"))]));
    let e = text_info("d.xyz", 14.0, b"1 2 3 4 nope\n").expect_err("a bad token");
    assert_eq!(e, i18n::t("pc.text.none", &[("name", F::from("d.xyz"))]), "a line with a non-number is skipped");
    let big = 500.0 * 1048576.0;
    let e = text_info("e.xyz", big, b"1 2 3\n").expect_err("too big");
    assert_eq!(e, i18n::t("pc.too_big", &[("name", F::from("e.xyz")), ("mb", F::from(500.0)), ("max", F::from(400.0))]));
    // ---- plyInfo
    let ply_ascii = "ply\nformat ascii 1.0\ncomment hi\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty float intensity\nelement face 2\nproperty list uchar int vertex_indices\nend_header\n1 2 3 255 0 0 0.5\n4 5 6 0 255 0 1\n7 8 9 10 20 30 0\n";
    let info = ply_info("a.ply", ply_ascii.len() as f64, ply_ascii.as_bytes()).expect("ply info");
    let mut want = base("a.ply", "ply", ply_ascii.len() as f64);
    if let Some(o) = want.as_object_mut() {
        o.insert("notes".into(), json!([i18n::t("pc.ply.faces", &[("n", F::from(2.0)), ("count", F::from("2"))])]));
        o.insert("count".into(), json!(3));
        o.insert("color".into(), json!(true));
        o.insert("intensity".into(), json!(true));
        o.insert(
            "ply".into(),
            json!({
                "format": "ascii", "little": true,
                "elements": [
                    { "name": "vertex", "count": 3, "props": [
                        { "name": "x", "list": false, "type": "Float32" },
                        { "name": "y", "list": false, "type": "Float32" },
                        { "name": "z", "list": false, "type": "Float32" },
                        { "name": "red", "list": false, "type": "Uint8" },
                        { "name": "green", "list": false, "type": "Uint8" },
                        { "name": "blue", "list": false, "type": "Uint8" },
                        { "name": "intensity", "list": false, "type": "Float32" }
                    ] },
                    { "name": "face", "count": 2, "props": [
                        { "name": "vertex_indices", "list": true, "countType": "Uint8", "type": "Int32" }
                    ] }
                ],
                "vi": 0, "xyz": [0, 1, 2], "rgb": [3, 4, 5], "inten": 6, "start": 250
            }),
        );
    }
    same(&info, &want, "plyInfo of the ascii PLY header");
    let ply_bin = "ply\r\nformat binary_little_endian 1.0\r\nelement vertex 2\r\nproperty float x\r\nproperty float y\r\nproperty float z\r\nproperty double diffuse_red\r\nproperty double diffuse_green\r\nproperty double diffuse_blue\r\nend_header\r\n";
    let info = ply_info("b.ply", ply_bin.len() as f64, ply_bin.as_bytes()).expect("ply info");
    let mut want = base("b.ply", "ply", ply_bin.len() as f64);
    if let Some(o) = want.as_object_mut() {
        o.insert("count".into(), json!(2));
        o.insert("color".into(), json!(true));
        o.insert("intensity".into(), json!(false));
        o.insert(
            "ply".into(),
            json!({
                "format": "binary_little_endian", "little": true,
                "elements": [{ "name": "vertex", "count": 2, "props": [
                    { "name": "x", "list": false, "type": "Float32" },
                    { "name": "y", "list": false, "type": "Float32" },
                    { "name": "z", "list": false, "type": "Float32" },
                    { "name": "diffuse_red", "list": false, "type": "Float64" },
                    { "name": "diffuse_green", "list": false, "type": "Float64" },
                    { "name": "diffuse_blue", "list": false, "type": "Float64" }
                ] }],
                "vi": 0, "xyz": [0, 1, 2], "rgb": [3, 4, 5], "inten": -1, "start": ply_bin.len()
            }),
        );
    }
    same(&info, &want, "plyInfo of the binary PLY header with diffuse_ colours");
    assert_eq!(ply_info("c.ply", 5.0, b"nope\n").expect_err("not ply"), i18n::t("pc.ply.bad", &[("name", F::from("c.ply"))]));
    let bad_type = "ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty complex y\nend_header\n";
    assert_eq!(
        ply_info("d.ply", bad_type.len() as f64, bad_type.as_bytes()).expect_err("the type"),
        i18n::t("pc.ply.type", &[("name", F::from("d.ply")), ("type", F::from("complex"))])
    );
    let no_vertex = "ply\nformat ascii 1.0\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n";
    assert_eq!(
        ply_info("e.ply", no_vertex.len() as f64, no_vertex.as_bytes()).expect_err("no vertex"),
        i18n::t("pc.ply.no_vertex", &[("name", F::from("e.ply"))])
    );
    let no_z = "ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nend_header\n";
    assert_eq!(
        ply_info("f.ply", no_z.len() as f64, no_z.as_bytes()).expect_err("no z"),
        i18n::t("pc.ply.no_vertex", &[("name", F::from("f.ply"))])
    );
    // ---- pcdInfo
    let pcd1 = "# .PCD v0.7\nVERSION 0.7\nFIELDS x y z rgb\nSIZE 4 4 4 4\nTYPE F F F F\nCOUNT 1 1 1 1\nWIDTH 2\nHEIGHT 1\nVIEWPOINT 0 0 0 1 0 0 0\nPOINTS 2\nDATA binary\n0123456789abcdef";
    let info = pcd_info("a.pcd", pcd1.len() as f64, pcd1.as_bytes()).expect("pcd info");
    let mut want = base("a.pcd", "pcd", pcd1.len() as f64);
    if let Some(o) = want.as_object_mut() {
        o.insert("count".into(), json!(2));
        o.insert("color".into(), json!(true));
        o.insert("intensity".into(), json!(false));
        o.insert(
            "pcd".into(),
            json!({
                "data": "binary", "start": 143, "stride": 16, "columns": 4,
                "fields": ["x", "y", "z", "rgb"], "size": [4, 4, 4, 4], "type": ["F", "F", "F", "F"], "count": [1, 1, 1, 1],
                "offset": [0, 4, 8, 12], "column": [0, 1, 2, 3], "xyz": [0, 1, 2], "packed": 3, "split": null, "inten": -1,
                "view": ["Float32", "Float32", "Float32", "Float32"]
            }),
        );
    }
    same(&info, &want, "pcdInfo of a binary x y z rgb file");
    let pcd2 = "FIELDS x y z intensity\nSIZE 8 8 8 4\nTYPE F F F U\nCOUNT 1 1 1 1\nWIDTH 3\nHEIGHT 1\nDATA ascii\n1 2 3 4\n";
    let info = pcd_info("b.pcd", pcd2.len() as f64, pcd2.as_bytes()).expect("pcd info");
    let mut want = base("b.pcd", "pcd", pcd2.len() as f64);
    if let Some(o) = want.as_object_mut() {
        o.insert("count".into(), json!(3));
        o.insert("color".into(), json!(false));
        o.insert("intensity".into(), json!(true));
        o.insert(
            "pcd".into(),
            json!({
                "data": "ascii", "start": 91, "stride": 28, "columns": 4,
                "fields": ["x", "y", "z", "intensity"], "size": [8, 8, 8, 4], "type": ["F", "F", "F", "U"], "count": [1, 1, 1, 1],
                "offset": [0, 8, 16, 24], "column": [0, 1, 2, 3], "xyz": [0, 1, 2], "packed": -1, "split": null, "inten": 3,
                "view": ["Float64", "Float64", "Float64", "Uint32"]
            }),
        );
    }
    same(&info, &want, "pcdInfo of an ascii x y z intensity file (the count from WIDTH x HEIGHT)");
    let pcd3 = "FIELDS x y z r g b\nSIZE 4 4 4 1 1 1\nTYPE F F F U U U\nCOUNT 1 1 1 1 1 1\nWIDTH 1\nHEIGHT 1\nVIEWPOINT 1 2 3 1 0 0 0\nDATA ascii\n";
    let info = pcd_info("c.pcd", pcd3.len() as f64, pcd3.as_bytes()).expect("pcd info");
    let mut want = base("c.pcd", "pcd", pcd3.len() as f64);
    if let Some(o) = want.as_object_mut() {
        o.insert("notes".into(), json!([i18n::t("pc.pcd.viewpoint", &[])]));
        o.insert("count".into(), json!(1));
        o.insert("color".into(), json!(true));
        o.insert("intensity".into(), json!(false));
        o.insert(
            "pcd".into(),
            json!({
                "data": "ascii", "start": pcd3.len(), "stride": 15, "columns": 6,
                "fields": ["x", "y", "z", "r", "g", "b"], "size": [4, 4, 4, 1, 1, 1], "type": ["F", "F", "F", "U", "U", "U"], "count": [1, 1, 1, 1, 1, 1],
                "offset": [0, 4, 8, 12, 13, 14], "column": [0, 1, 2, 3, 4, 5], "xyz": [0, 1, 2], "packed": -1, "split": [3, 4, 5], "inten": -1,
                "view": ["Float32", "Float32", "Float32", "Uint8", "Uint8", "Uint8"]
            }),
        );
    }
    same(&info, &want, "pcdInfo of an r g b file with a viewpoint note");
    let pcd4 = "FIELDS x y z\nSIZE 4 4 4\nTYPE F F F\nCOUNT 1 1 1\nWIDTH 1\nHEIGHT 1\nDATA binary_compressed\n";
    assert_eq!(
        pcd_info("d.pcd", pcd4.len() as f64, pcd4.as_bytes()).expect_err("compressed"),
        i18n::t("pc.pcd.compressed", &[("name", F::from("d.pcd"))])
    );
    let pcd5 = "FIELDS x y\nSIZE 4 4\nTYPE F F\nCOUNT 1 1\nWIDTH 1\nHEIGHT 1\nDATA ascii\n";
    assert_eq!(
        pcd_info("e.pcd", pcd5.len() as f64, pcd5.as_bytes()).expect_err("no z"),
        i18n::t("pc.pcd.no_xyz", &[("name", F::from("e.pcd"))])
    );
    let pcd6 = "FIELDS x y z\nSIZE 4 4 3\nTYPE F F F\nCOUNT 1 1 1\nWIDTH 1\nHEIGHT 1\nDATA ascii\n";
    assert_eq!(
        pcd_info("f.pcd", pcd6.len() as f64, pcd6.as_bytes()).expect_err("a bad size"),
        i18n::t("pc.pcd.bad", &[("name", F::from("f.pcd"))])
    );
    let pcd7 = "FIELDS x y z\nSIZE 4 4 4\nTYPE F F F\nCOUNT 1 1 1\nWIDTH 2\nHEIGHT 2\nPOINTS 5\nDATA ascii  # c\n";
    let info = pcd_info("g.pcd", pcd7.len() as f64, pcd7.as_bytes()).expect("pcd info");
    assert_eq!(info["count"].as_f64(), Some(5.0), "POINTS wins over WIDTH x HEIGHT");
    assert_eq!(info["pcd"]["data"], json!("ascii"), "the DATA token is the first word after the key");
}

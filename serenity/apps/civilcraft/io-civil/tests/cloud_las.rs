//! pointcloud.js `lasInfo` and `scanLas` over crate::las: the info object of a LAS 1.2 file and the whole load of it
//! (the record decoder's intensity, class and colour, the class counts, the bounds and the finish).

use cc_civil::i18n;
use cc_civil::project::js_stringify;
use cc_io_civil::cloud_las::{las_info, load_cloud_any};
use cc_io_civil::raster::InFile;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

/// A LAS 1.2, point format 3 (34-byte records: GPS time and RGB), scale (0.01, 0.01, 0.001), offset (100, 200, 0).
fn las(pts: &[(f64, f64, f64, u16, u8, [u16; 3])]) -> Vec<u8> {
    let len: usize = 34;
    let mut b = vec![0u8; 227 + pts.len() * len];
    b[..4].copy_from_slice(b"LASF");
    b[24] = 1;
    b[25] = 2;
    b[94..96].copy_from_slice(&227u16.to_le_bytes());
    b[96..100].copy_from_slice(&227u32.to_le_bytes());
    b[104] = 3;
    b[105..107].copy_from_slice(&(len as u16).to_le_bytes());
    b[107..111].copy_from_slice(&(pts.len() as u32).to_le_bytes());
    let sc = [0.01f64, 0.01, 0.001];
    let of = [100.0f64, 200.0, 0.0];
    for i in 0..3 {
        b[131 + i * 8..139 + i * 8].copy_from_slice(&sc[i].to_le_bytes());
        b[155 + i * 8..163 + i * 8].copy_from_slice(&of[i].to_le_bytes());
    }
    for (k, &(x, y, z, inten, cls, rgb)) in pts.iter().enumerate() {
        let r = 227 + k * len;
        let q = |v: f64, o: f64, s: f64| ((v - o) / s).round() as i32;
        b[r..r + 4].copy_from_slice(&q(x, of[0], sc[0]).to_le_bytes());
        b[r + 4..r + 8].copy_from_slice(&q(y, of[1], sc[1]).to_le_bytes());
        b[r + 8..r + 12].copy_from_slice(&q(z, of[2], sc[2]).to_le_bytes());
        b[r + 12..r + 14].copy_from_slice(&inten.to_le_bytes());
        b[r + 15] = cls & 31;
        for (j, c) in rgb.iter().enumerate() {
            b[r + 28 + j * 2..r + 30 + j * 2].copy_from_slice(&c.to_le_bytes());
        }
    }
    b
}

#[test]
fn the_las_info_and_the_las_cloud_load() {
    let bytes = las(&[
        (101.0, 202.0, 0.3, 100, 2, [1000, 2000, 3000]),
        (99.5, 200.0, 1.0, 200, 6, [0, 0, 0]),
        (100.0, 200.0, 0.0, 0, 9, [255, 255, 255]),
    ]);
    let file = InFile { name: "a.las".into(), bytes };
    let info = las_info(&file).expect("las info");
    let crs_none = i18n::t("las.crs.none", &[]);
    // the info object, against the Node oracle
    for (k, want) in [
        ("kind", json!("las")),
        ("name", json!("a.las")),
        ("size", json!(329)),
        ("count", json!(3)),
        ("estimate", json!(false)),
        ("color", json!(true)),
        ("intensity", json!(true)),
        ("classes", json!(true)),
        ("version", json!("1.2")),
        ("format", json!(3)),
        ("columns", Value::Null),
        ("unit", Value::Null),
        ("zUnit", Value::Null),
    ] {
        same(&info[k], &want, &format!("info.{k}"));
    }
    same(&info["min"], &json!([0, 0, 0]), "the header's min (left zero in this file)");
    same(&info["max"], &json!([0, 0, 0]), "the header's max");
    assert_eq!(info["crs"], Value::Null);
    assert_eq!(info["code"], Value::Null);
    assert_eq!(info["crsNote"], json!(crs_none));
    same(&info["notes"], &json!([]), "no header notes");
    for (k, want) in [
        ("format", json!(3)),
        ("version", json!("1.2")),
        ("recordLength", json!(34)),
        ("compressed", json!(false)),
        ("available", json!(3)),
        ("count", json!(3)),
        ("offsetToPoints", json!(227)),
        ("headerSize", json!(227)),
        ("zUnit", Value::Null),
        ("notes", json!([])),
    ] {
        same(&info["las"][k], &want, &format!("info.las.{k}"));
    }
    same(&info["las"]["scale"], &json!([0.01, 0.01, 0.001]), "the scale");
    same(&info["las"]["offset"], &json!([100, 200, 0]), "the offset");
    // the whole load: budget 100 clamps to 1000, everything kept
    let c = load_cloud_any(&file, &info, 100.0).expect("load las");
    assert_eq!((c.name.as_str(), c.kind.as_str()), ("a.las", "las"));
    assert_eq!((c.read, c.n), (3.0, 3));
    assert_eq!(c.origin, [99.0, 200.0, 0.0]);
    assert_eq!(c.pos, vec![2.0, 2.0, 0.30000001192092896, 0.5, 0.0, 1.0, 1.0, 0.0, 0.0], "the float32 offsets from the floored low corner");
    assert_eq!(c.rgb, Some(vec![3, 7, 11, 0, 0, 0, 0, 0, 0]), "16-bit colours shifted right by 8 (255 → 0)");
    assert_eq!(c.inten, Some(vec![100u16, 200, 0]));
    assert_eq!(c.cls, Some(vec![2u8, 6, 9]), "the class at byte 15 in its low five bits");
    assert_eq!((c.min, c.max), ([99.5, 200.0, 0.0], [101.0, 202.0, 1.0]));
    assert_eq!((c.unit.clone(), c.z_unit.clone()), (None, None));
    assert_eq!(c.notes.len(), 0);
    same(
        &json!(c.class_counts.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<String, Value>>()),
        &json!({ "2": 1, "6": 1, "9": 1 }),
        "the class counts",
    );
    // a LAS file handed to the E57 kind is refused with the E57 message
    let e57 = json!({ "kind": "e57", "count": 10, "notes": [] });
    let err = load_cloud_any(&file, &e57, 100.0).expect_err("not an E57 file");
    assert!(err.contains("e57") || err.contains("E57"), "the refusal names E57: {err}");
}

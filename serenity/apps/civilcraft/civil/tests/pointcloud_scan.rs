//! pointcloud.js: the PLY and PCD scan loaders — the ascii rows and the binary records (little / big endian, the
//! element before the vertices stepped over, lists stepped over), the colours, the packed colour, the intensity, the
//! pc.nan / pc.read_short notes.

use cc_civil::i18n::{self, F};
use cc_civil::pointcloud::{Bounds, Keeper, pcd_info, ply_info, scan_pcd, scan_ply};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn info_of(v: Value) -> Value {
    v
}

fn esc(v: f64) -> String {
    // the JS number text of a value (the oracle rows are written with it)
    cc_civil::js::num_to_string(v)
}

#[test]
fn the_ply_and_pcd_scan_loaders() {
    let enc = |s: &str| s.as_bytes().to_vec();
    // ---- plyA: ascii vertices with uchar colours and a float intensity, faces after the vertices
    let ply_a = "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty float intensity\nelement face 2\nproperty list uchar int vertex_indices\nend_header\n1 2 3 255 0 0 0.5\n4 5 6 0 255 0 1\n7 8 9 10 20 30 0\n3 0 1 2\n";
    let bytes = enc(ply_a);
    let info = info_of(ply_info("a.ply", bytes.len() as f64, &bytes).expect("ply info"));
    let mut keep = Keeper::new(10.0, 1.0, true, true, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    let read = scan_ply(&bytes, &info, &mut keep, &mut box_b, &mut notes);
    assert_eq!(read, 3.0);
    assert_eq!(notes.len(), 0);
    same(
        &json!({ "min": box_b.min, "max": box_b.max, "n": box_b.n }),
        &json!({ "min": [1, 2, 3], "max": [7, 8, 9], "n": 3 }),
        "plyA bounds",
    );
    assert_eq!(&keep.x[..keep.n], &[1.0, 4.0, 7.0]);
    assert_eq!(&keep.y[..keep.n], &[2.0, 5.0, 8.0]);
    assert_eq!(&keep.z[..keep.n], &[3.0, 6.0, 9.0]);
    assert_eq!(&keep.rgb.clone().unwrap()[..keep.n * 3], &[255, 0, 0, 0, 255, 0, 10, 20, 30]);
    assert_eq!(&keep.inten.clone().unwrap()[..keep.n], &[0.5, 1.0, 0.0]);
    // ---- plyB: a face element BEFORE the vertices: its two ascii lines are stepped over
    let ply_b = "ply\nformat ascii 1.0\nelement face 2\nproperty list uchar int vertex_indices\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nend_header\n3 0 1 2\n3 1 2 3\n10 20 30\n40 50 60\n70 80 90\n";
    let bytes = enc(ply_b);
    let info = ply_info("b.ply", bytes.len() as f64, &bytes).expect("ply info");
    let mut keep = Keeper::new(10.0, 1.0, false, false, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_ply(&bytes, &info, &mut keep, &mut box_b, &mut notes), 3.0);
    assert_eq!(notes.len(), 0);
    assert_eq!(&keep.x[..keep.n], &[10.0, 40.0, 70.0]);
    assert_eq!(&keep.y[..keep.n], &[20.0, 50.0, 80.0]);
    assert_eq!(&keep.z[..keep.n], &[30.0, 60.0, 90.0]);
    assert_eq!((keep.rgb.clone(), keep.inten.clone()), (None, None), "no colour / intensity columns");
    // ---- plyC: a bad coordinate (text in z) → pc.nan note
    let ply_c = "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nend_header\n1 2 3\n4 5 abc\n6 7 8\n";
    let bytes = enc(ply_c);
    let info = ply_info("c.ply", bytes.len() as f64, &bytes).expect("ply info");
    let mut keep = Keeper::new(10.0, 1.0, false, false, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_ply(&bytes, &info, &mut keep, &mut box_b, &mut notes), 2.0);
    same(&Value::Array(notes.clone()), &json!([i18n::t("pc.nan", &[("n", F::from(1.0)), ("count", F::from("1"))])]), "plyC notes");
    assert_eq!(&keep.x[..keep.n], &[1.0, 6.0]);
    // ---- plyD: a short ascii vertex list → pc.nan and pc.read_short
    let ply_d =
        "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nend_header\n1 2 3\ngarbage line\n";
    let bytes = enc(ply_d);
    let info = ply_info("d.ply", bytes.len() as f64, &bytes).expect("ply info");
    let mut keep = Keeper::new(10.0, 1.0, false, false, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_ply(&bytes, &info, &mut keep, &mut box_b, &mut notes), 1.0);
    same(
        &Value::Array(notes.clone()),
        &json!([
            i18n::t("pc.nan", &[("n", F::from(1.0)), ("count", F::from("1"))]),
            i18n::t("pc.read_short", &[("read", F::from("1")), ("count", F::from("3"))])
        ]),
        "plyD notes",
    );
    // ---- plyE: binary little endian, float xyz, uchar rgb, ushort intensity
    let mut ply_e = enc(
        "ply\nformat binary_little_endian 1.0\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty ushort intensity\nend_header\n",
    );
    for (x, y, z, r, g, b, i) in [(1.5f32, 2.5f32, 3.5f32, 255u8, 0u8, 128u8, 40000u16), (4.0, 5.0, 6.0, 0, 255, 0, 0)] {
        ply_e.extend_from_slice(&x.to_le_bytes());
        ply_e.extend_from_slice(&y.to_le_bytes());
        ply_e.extend_from_slice(&z.to_le_bytes());
        ply_e.extend_from_slice(&[r, g, b]);
        ply_e.extend_from_slice(&i.to_le_bytes());
    }
    let info = ply_info("e.ply", ply_e.len() as f64, &ply_e).expect("ply info");
    let mut keep = Keeper::new(10.0, 1.0, true, true, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_ply(&ply_e, &info, &mut keep, &mut box_b, &mut notes), 2.0);
    assert_eq!(notes.len(), 0);
    same(&json!({ "min": box_b.min, "max": box_b.max }), &json!({ "min": [1.5, 2.5, 3.5], "max": [4, 5, 6] }), "plyE bounds");
    assert_eq!(&keep.x[..keep.n], &[1.5, 4.0]);
    assert_eq!(&keep.rgb.clone().unwrap()[..keep.n * 3], &[255, 0, 128, 0, 255, 0]);
    assert_eq!(&keep.inten.clone().unwrap()[..keep.n], &[40000.0, 0.0]);
    // a cut-off binary PLY: the short note and what was read (no pc.nan note on this path)
    let mut ply_g = ply_e.clone();
    ply_g.truncate(ply_e.len() - 13);
    let info = ply_info("g.ply", ply_g.len() as f64, &ply_g).expect("ply info");
    let mut keep = Keeper::new(10.0, 1.0, true, true, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_ply(&ply_g, &info, &mut keep, &mut box_b, &mut notes), 1.0);
    same(
        &Value::Array(notes.clone()),
        &json!([i18n::t("pc.read_short", &[("read", F::from("1")), ("count", F::from("2"))])]),
        "a cut-off binary PLY notes the short read",
    );
    // ---- plyF: binary big endian
    let mut ply_f =
        enc("ply\nformat binary_big_endian 1.0\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nend_header\n");
    for v in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0] {
        ply_f.extend_from_slice(&v.to_be_bytes());
    }
    let info = ply_info("f.ply", ply_f.len() as f64, &ply_f).expect("ply info");
    let mut keep = Keeper::new(10.0, 1.0, false, false, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_ply(&ply_f, &info, &mut keep, &mut box_b, &mut notes), 2.0);
    assert_eq!(&keep.x[..keep.n], &[1.0, 4.0]);
    assert_eq!(&keep.y[..keep.n], &[2.0, 5.0]);
    assert_eq!(&keep.z[..keep.n], &[3.0, 6.0]);
    // ---- pcdA: ascii x y z rgb (packed float) intensity; a blank line, a short row and a bad coordinate
    let pcd_a = format!(
        "FIELDS x y z rgb intensity\nSIZE 4 4 4 4 4\nTYPE F F F F F\nCOUNT 1 1 1 1 1\nWIDTH 4\nHEIGHT 1\nDATA ascii\n1 2 3 {} 0.5\n4 5 6 {} 1\n\n7 8 9 {} 2\n10 11 12 0.1\nx 2 3 {} 0.5\n",
        esc(123.0),
        esc(123.0),
        esc(123.0),
        esc(123.0)
    );
    let bytes = enc(&pcd_a);
    let info = pcd_info("a.pcd", bytes.len() as f64, &bytes).expect("pcd info");
    let mut keep = Keeper::new(10.0, 1.0, true, true, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_pcd(&bytes, &info, &mut keep, &mut box_b, &mut notes), 3.0);
    same(
        &Value::Array(notes.clone()),
        &json!([i18n::t("pc.nan", &[("n", F::from(1.0)), ("count", F::from("1"))])]),
        "pcdA notes: the bad coordinate and the short row",
    );
    same(
        &json!({ "min": box_b.min, "max": box_b.max, "n": box_b.n }),
        &json!({ "min": [1, 2, 3], "max": [7, 8, 9], "n": 3 }),
        "pcdA bounds",
    );
    assert_eq!(&keep.x[..keep.n], &[1.0, 4.0, 7.0]);
    assert_eq!(&keep.rgb.clone().unwrap()[..keep.n * 3], &[246, 0, 0, 246, 0, 0, 246, 0, 0], "123.0's float bits are 0x42F60000");
    assert_eq!(&keep.inten.clone().unwrap()[..keep.n], &[0.5, 1.0, 2.0]);
    // ---- pcdB: binary, the packed colour read as a uint32 whatever TYPE says
    let mut pcd_b = enc("FIELDS x y z rgb\nSIZE 4 4 4 4\nTYPE F F F U\nCOUNT 1 1 1 1\nWIDTH 2\nHEIGHT 1\nDATA binary\n");
    for (x, y, z, u) in [(1.0f32, 2.0f32, 3.0f32, 0x00123456u32), (4.0, 5.0, 6.0, 0x00FF8040)] {
        pcd_b.extend_from_slice(&x.to_le_bytes());
        pcd_b.extend_from_slice(&y.to_le_bytes());
        pcd_b.extend_from_slice(&z.to_le_bytes());
        pcd_b.extend_from_slice(&u.to_le_bytes());
    }
    let info = pcd_info("b.pcd", pcd_b.len() as f64, &pcd_b).expect("pcd info");
    let mut keep = Keeper::new(10.0, 1.0, true, false, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_pcd(&pcd_b, &info, &mut keep, &mut box_b, &mut notes), 2.0);
    assert_eq!(&keep.x[..keep.n], &[1.0, 4.0]);
    assert_eq!(&keep.rgb.clone().unwrap()[..keep.n * 3], &[18, 52, 86, 255, 128, 64]);
    // ---- pcdC: a truncated binary PCD (6 points listed, 2 records there): the short note and the two points
    let mut pcd_c = enc("FIELDS x y z rgb\nSIZE 4 4 4 4\nTYPE F F F U\nCOUNT 1 1 1 1\nWIDTH 6\nHEIGHT 1\nDATA binary\n");
    for (x, y, z, u) in [(1.0f32, 2.0f32, 3.0f32, 0x00123456u32), (4.0, 5.0, 6.0, 0x00FF8040)] {
        pcd_c.extend_from_slice(&x.to_le_bytes());
        pcd_c.extend_from_slice(&y.to_le_bytes());
        pcd_c.extend_from_slice(&z.to_le_bytes());
        pcd_c.extend_from_slice(&u.to_le_bytes());
    }
    let info = pcd_info("c.pcd", pcd_c.len() as f64, &pcd_c).expect("pcd info");
    let mut keep = Keeper::new(10.0, 1.0, true, false, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_pcd(&pcd_c, &info, &mut keep, &mut box_b, &mut notes), 2.0);
    same(
        &Value::Array(notes.clone()),
        &json!([i18n::t("pc.read_short", &[("read", F::from("2")), ("count", F::from("6"))])]),
        "pcdC notes",
    );
    // ---- pcdD: ascii r g b columns (a 300 kept as a 16-bit colour; finish shifts it later)
    let pcd_d = "FIELDS x y z r g b\nSIZE 4 4 4 1 1 1\nTYPE F F F U U U\nCOUNT 1 1 1 1 1 1\nWIDTH 2\nHEIGHT 1\nDATA ascii\n1 2 3 10 20 30\n4 5 6 300 0 0\n";
    let bytes = enc(pcd_d);
    let info = pcd_info("d.pcd", bytes.len() as f64, &bytes).expect("pcd info");
    let mut keep = Keeper::new(10.0, 1.0, true, false, false);
    let mut box_b = Bounds::new();
    let mut notes: Vec<Value> = Vec::new();
    assert_eq!(scan_pcd(&bytes, &info, &mut keep, &mut box_b, &mut notes), 2.0);
    assert_eq!(&keep.rgb.clone().unwrap()[..keep.n * 3], &[10, 20, 30, 300, 0, 0]);
}

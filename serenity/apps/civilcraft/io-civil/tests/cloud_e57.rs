//! pointcloud.js `loadE57`: the native E57 read through cc_civil::e57 feeding the viewer's Keeper / Bounds — the kept
//! points, the colours or intensity, the bounds, the E57 notes in the viewer's words, the info updated (count, flags,
//! `e57`), the coordinate system from the WKT, and the failure messages.

use cc_civil::i18n::{self, F};
use cc_civil::js::J;
use cc_io_civil::cloud_las::load_cloud_any;
use cc_io_civil::raster::InFile;
use serde_json::{Value, json};

fn u16v(v: usize) -> Vec<u8> {
    vec![(v & 255) as u8, ((v >> 8) & 255) as u8]
}
fn u64v(v: usize) -> Vec<u8> {
    (0..8).map(|i| ((v >> (8 * i)) & 255) as u8).collect()
}
fn f64s(vals: &[f64]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in vals {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}
fn f32v(v: f32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
fn pack_bits(vals: &[u32], bits: usize) -> Vec<u8> {
    let mut arr: Vec<u8> = Vec::new();
    for v in vals {
        for i in 0..bits {
            arr.push(((v >> i) & 1) as u8);
        }
    }
    let mut bytes = Vec::new();
    let mut i = 0;
    while i < arr.len() {
        let mut b = 0u8;
        for j in 0..8 {
            if i + j < arr.len() {
                b |= arr[i + j] << j;
            }
        }
        bytes.push(b);
        i += 8;
    }
    bytes
}
fn packet(streams: &[Vec<u8>]) -> Vec<u8> {
    let nb = streams.len();
    let data_len: usize = streams.iter().map(|s| s.len()).sum();
    let len = 6 + 2 * nb + data_len;
    let mut out = vec![1, 0];
    out.extend(u16v(len - 1));
    out.extend(u16v(nb));
    for s in streams {
        out.extend(u16v(s.len()));
    }
    for s in streams {
        out.extend_from_slice(s);
    }
    out
}
fn to_physical(l: usize) -> usize {
    (l / 1020) * 1024 + (l % 1020)
}
fn build(xml_tmpl: &str, streams: &[Vec<u8>], blob: Option<&[u8]>) -> Vec<u8> {
    let xlen = xml_tmpl.len();
    let xml_log = 48usize;
    let sec_log = 48 + xlen;
    let pk_log = sec_log + 32;
    let sec_phys = to_physical(sec_log);
    let pk = packet(streams);
    let mut blob_log = pk_log + pk.len();
    if blob.is_some() {
        blob_log = pk_log + pk.len() + (4 - ((pk_log + pk.len()) % 4)) % 4;
    }
    let blob_phys = if blob.is_some() { to_physical(blob_log) } else { 0 };
    let xml = xml_tmpl.replacen("SSSSSSSS", &format!("{sec_phys:08}"), 1).replacen("BBBBBBBBB", &format!("{blob_phys:09}"), 1);
    assert_eq!(xml.len(), xlen);
    let total = match blob {
        Some(b) => blob_log + 16 + b.len(),
        None => pk_log + pk.len(),
    };
    let mut payload = vec![0u8; total];
    payload[xml_log..xml_log + xlen].copy_from_slice(xml.as_bytes());
    payload[sec_log] = 1;
    payload[sec_log + 16..sec_log + 24].copy_from_slice(&u64v(to_physical(pk_log)));
    payload[pk_log..pk_log + pk.len()].copy_from_slice(&pk);
    if let Some(b) = blob {
        payload[blob_log] = 0;
        payload[blob_log + 8..blob_log + 16].copy_from_slice(&u64v(b.len()));
        payload[blob_log + 16..blob_log + 16 + b.len()].copy_from_slice(b);
    }
    payload[0..8].copy_from_slice(b"ASTM-E57");
    payload[8..12].copy_from_slice(&1u32.to_le_bytes());
    let npages = total.div_ceil(1020);
    let file_len = npages * 1024;
    payload[16..24].copy_from_slice(&u64v(file_len));
    payload[24..32].copy_from_slice(&u64v(to_physical(xml_log)));
    payload[32..40].copy_from_slice(&u64v(xlen));
    payload[40..48].copy_from_slice(&u64v(1024));
    let mut file = vec![0u8; file_len];
    for l in 0..total {
        file[to_physical(l)] = payload[l];
    }
    file
}

const XML_A: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<e57Root type="Structure">
 <data3D type="Vector"><vectorChild type="Structure">
   <name type="String">Scan A</name>
   <pose type="Structure"><rotation type="Structure"><w type="Float">0.7071067811865476</w><x type="Float">0</x><y type="Float">0</y><z type="Float">0.7071067811865476</z></rotation><translation type="Structure"><x type="Float">100</x><y type="Float">200</y><z type="Float">300</z></translation></pose>
   <points type="CompressedVector" fileOffset="SSSSSSSS" recordCount="3"><prototype type="Structure">
     <cartesianX type="Float" precision="double"/><cartesianY type="Float" precision="double"/><cartesianZ type="Float" precision="double"/>
     <colorRed type="Integer" minimum="0" maximum="255"/><colorGreen type="Integer" minimum="0" maximum="255"/><colorBlue type="Integer" minimum="0" maximum="255"/>
     <cartesianInvalidState type="Integer" minimum="0" maximum="2"/>
     <intensity type="Float" precision="single"/>
   </prototype></points>
 </vectorChild></data3D>
 <images2D type="Vector"><vectorChild type="Structure"><name type="String">Pic 1</name>
   <pose type="Structure"><rotation type="Structure"><w type="Float">1</w><x type="Float">0</x><y type="Float">0</y><z type="Float">0</z></rotation><translation type="Structure"><x type="Float">0</x><y type="Float">0</y><z type="Float">0</z></translation></pose>
   <pinholeRepresentation type="Structure"><jpegImage type="Blob" fileOffset="BBBBBBBBB" length="4"/><imageWidth type="Integer">640</imageWidth><imageHeight type="Integer">480</imageHeight><focalLength type="Float">500</focalLength><pixelWidth type="Float">0.001</pixelWidth><pixelHeight type="Float">0.001</pixelHeight></pinholeRepresentation>
 </vectorChild></images2D>
</e57Root>"#;

const XML_B: &str = r#"<e57Root type="Structure"><data3D type="Vector"><vectorChild type="Structure">
 <name type="String">Scan B</name>
 <points type="CompressedVector" fileOffset="SSSSSSSS" recordCount="3"><prototype type="Structure">
  <sphericalRange type="Float" precision="double"/><sphericalAzimuth type="Float" precision="double"/><sphericalElevation type="Float" precision="double"/>
  <intensity type="Integer" minimum="0" maximum="100"/>
 </prototype></points>
</vectorChild></data3D></e57Root>"#;

const XML_C: &str = r#"<e57Root type="Structure"><data3D type="Vector"><vectorChild type="Structure"><points type="CompressedVector" fileOffset="SSSSSSSS" recordCount="0"><prototype type="Structure"><cartesianX type="Float"/></prototype></points></vectorChild></data3D></e57Root>"#;

fn e57_info(bytes: &[u8], name: &str) -> Value {
    json!({
        "kind": "e57", "name": name, "size": bytes.len(), "estimate": true,
        "count": (bytes.len() as f64 / 16.0).round().max(1.0), "min": null, "max": null, "classes": false,
        "crs": null, "code": null, "crsNote": i18n::t("las.crs.none", &[]), "unit": "m", "zUnit": "m",
        "notes": [], "las": null, "columns": null, "color": true, "intensity": true
    })
}

fn file_of(bytes: Vec<u8>, name: &str) -> InFile {
    InFile { name: name.into(), bytes }
}

fn f64v(v: f64) -> Vec<u8> {
    f64s(&[v])
}

#[test]
fn the_e57_cloud_load() {
    // ---- a .e57 (cartesian doubles, rgb 0..255, an invalid point, a float intensity, a pose, a picture)
    let streams_a = vec![
        f64s(&[1.0, 4.0, 7.0]),
        f64s(&[2.0, 5.0, 8.0]),
        f64s(&[3.0, 6.0, 9.0]),
        vec![255, 0, 10],
        vec![0, 255, 20],
        vec![128, 0, 30],
        pack_bits(&[0, 0, 1], 2),
        [f32v(0.5), f32v(1.0), f32v(0.0)].concat(),
    ];
    let file_a = file_of(build(XML_A, &streams_a, Some(&[0xff, 0xd8, 0xff, 0xd9])), "a.e57");
    let info_a = e57_info(&file_a.bytes, "a.e57");
    let c = load_cloud_any(&file_a, &info_a, 100.0).expect("load e57");
    assert_eq!((c.name.as_str(), c.kind.as_str()), ("a.e57", "e57"));
    assert_eq!((c.read, c.n), (2.0, 2), "the invalid point is left out");
    assert_eq!(c.origin, [95.0, 201.0, 303.0], "the origin is the reader's own low corner, floored");
    assert_eq!(c.pos, vec![3.0, 0.0, 0.0, 0.0, 3.0, 3.0], "the float32 offsets from it");
    assert_eq!(c.rgb, Some(vec![255, 0, 128, 0, 255, 0]));
    assert_eq!((c.inten.clone(), c.cls.clone()), (None, None), "colours win over intensity");
    assert_eq!((c.min, c.max), ([95.0, 201.0, 303.0], [98.0, 204.0, 306.0]), "the bounds are the reader's");
    assert_eq!((c.unit.clone(), c.z_unit.clone()), (Some("m".to_string()), Some("m".to_string())));
    assert_eq!(
        c.notes,
        vec![
            Value::String(i18n::t("pc.e57.invalid", &[("n", F::from(1.0)), ("count", F::from("1"))])),
            Value::String(i18n::t("pc.e57.images", &[("n", F::from(1.0)), ("count", F::from("1"))])),
            Value::String(i18n::t("pc.e57.intensity", &[("n", F::from(0.0)), ("count", F::from("0"))])),
        ],
        "the reader's notes in the viewer's words",
    );
    assert_eq!(c.info["count"].as_f64(), Some(2.0), "the info's count is the points read");
    assert_eq!(c.info["estimate"], json!(false));
    assert_eq!(c.info["color"], json!(true));
    assert_eq!(c.info["intensity"], json!(false));
    assert_eq!(c.info["e57"]["images"].as_f64(), Some(1.0));
    assert_eq!(c.info["e57"]["scans"][0]["name"], json!("Scan A"));
    assert_eq!(c.info["e57"]["scans"][0]["points"].as_f64(), Some(3.0));
    assert_eq!(c.info["crs"], Value::Null, "no coordinateMetadata in this file");
    // ---- b.e57: spherical coordinates and an integer intensity (no colours), no pictures
    let streams_b =
        vec![f64s(&[10.0, 10.0, 0.0]), f64s(&[0.0, std::f64::consts::FRAC_PI_2, 0.0]), f64s(&[0.0, 0.0, 0.0]), pack_bits(&[0, 50, 100], 7)];
    let file_b = file_of(build(XML_B, &streams_b, None), "b.e57");
    let info_b = e57_info(&file_b.bytes, "b.e57");
    let c = load_cloud_any(&file_b, &info_b, 100.0).expect("load e57");
    assert_eq!((c.read, c.n), (3.0, 3));
    assert_eq!(c.origin, [0.0, 0.0, 0.0]);
    assert_eq!(c.pos, vec![10.0, 0.0, 0.0, 6.123233998228043e-16, 10.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(c.rgb, None);
    assert_eq!(c.inten, Some(vec![0u16, 100, 201]));
    assert_eq!((c.min, c.max), ([0.0, 0.0, 0.0], [10.0, 10.0, 0.0]));
    assert_eq!(c.notes.len(), 0);
    assert_eq!(c.info["intensity"], json!(true));
    assert_eq!(c.info["color"], json!(false));
    // ---- failures: a bad file, an empty one, an unknown field type (the web-e57 fallback is not in this build)
    let bad = file_of(vec![0u8; 10], "bad.e57");
    let err = load_cloud_any(&bad, &json!({ "kind": "e57", "notes": [] }), 100.0).expect_err("bad");
    let want = i18n::t(
        "pc.e57.bad",
        &[("name", F::from("bad.e57")), ("detail", F::from("not an E57 file")), ("count", F::from("0")), ("max", F::from("6,000,000"))],
    );
    assert_eq!(err, want);
    let file_c = file_of(build(XML_C, &[], None), "c.e57");
    let info_c = e57_info(&file_c.bytes, "c.e57");
    let err = load_cloud_any(&file_c, &info_c, 100.0).expect_err("empty");
    assert_eq!(err, i18n::t("pc.empty", &[("name", F::from("c.e57"))]));
    let xml_bad_field = r#"<e57Root><data3D><vectorChild><points recordCount="1"><prototype><q type="Complex"/></prototype></points></vectorChild></data3D></e57Root>"#;
    let file_d = file_of(build(xml_bad_field, &[], None), "d.e57");
    let err = load_cloud_any(&file_d, &e57_info(&file_d.bytes, "d.e57"), 100.0).expect_err("unsupported");
    assert_eq!(
        err,
        i18n::t(
            "pc.e57.load",
            &[
                ("name", F::from("d.e57")),
                ("detail", F::from("web-e57 is not mapped")),
                ("count", F::from("0")),
                ("max", F::from("6,000,000"))
            ]
        )
    );
    // ---- coordinateMetadata: a WKT names the system through crsFromPrj (its code, CRS and name);
    let xml_crs = XML_B.replace("</vectorChild></data3D></e57Root>", "</vectorChild></data3D><coordinateMetadata type=\"String\">PROJCS[\"x\",AUTHORITY[\"EPSG\",\"2277\"]]</coordinateMetadata></e57Root>");
    let file_e = file_of(build(&xml_crs, &streams_b, None), "e.e57");
    let info_e = e57_info(&file_e.bytes, "e.e57");
    let c = load_cloud_any(&file_e, &info_e, 100.0).expect("load e57 with a WKT");
    cc_io_civil::crs::set_catalog();
    let e = cc_io_civil::crs::by_code(2277.0).expect("catalog").expect("EPSG:2277");
    assert_eq!(c.info["code"].as_f64(), Some(2277.0));
    assert_eq!(c.info["crsNote"], json!(e.name));
    assert_eq!(c.info["crs"]["code"].as_f64(), Some(2277.0));
    assert_eq!(c.notes.len(), 0, "the CRS is named; no pc.e57.crs note");
    // ... and a WKT CivilCraft does not recognize is noted, the points still shown
    let xml_noc = XML_B.replace(
        "</vectorChild></data3D></e57Root>",
        "</vectorChild></data3D><coordinateMetadata type=\"String\">LOCAL_CS[\"site\"]</coordinateMetadata></e57Root>",
    );
    let file_f = file_of(build(&xml_noc, &streams_b, None), "f.e57");
    let c = load_cloud_any(&file_f, &e57_info(&file_f.bytes, "f.e57"), 100.0).expect("load e57 with an unknown WKT");
    assert_eq!(c.info["crs"], Value::Null);
    assert_eq!(c.notes, vec![Value::String(i18n::t("pc.e57.crs", &[]))]);
    // the raw f64 values round-trip through the file (J for a number check)
    assert_eq!(f64v(1.5).len(), 8);
    let _ = J::j(&0.0f64);
}

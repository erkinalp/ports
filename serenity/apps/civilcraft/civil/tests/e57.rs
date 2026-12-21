//! e57.js (0.6 PF.1 / 0.8 PF.1): the E57 XML section (parse_xml, e57Contents, e57Detail) and our own in-process reader
//! (decodeE57Native: the paged file, data packets, the bit-packed codecs, poses, colours / intensity, pictures).

use cc_civil::e57::{decode_e57_native, e57_contents, e57_detail, parse_xml, E57Error, E57_MAX_POINTS};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn near(a: f64, b: f64, m: &str) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{m}: {a} vs {b}");
}

const XML_A_ORACLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<e57Root type="Structure">
 <data3D type="Vector"><vectorChild type="Structure">
   <name type="String">Scan A</name>
   <pose type="Structure"><rotation type="Structure"><w type="Float">0.7071067811865476</w><x type="Float">0</x><y type="Float">0</y><z type="Float">0.7071067811865476</z></rotation><translation type="Structure"><x type="Float">100</x><y type="Float">200</y><z type="Float">300</z></translation></pose>
   <points type="CompressedVector" fileOffset="00001895" recordCount="3"><prototype type="Structure">
     <cartesianX type="Float" precision="double"/><cartesianY type="Float" precision="double"/><cartesianZ type="Float" precision="double"/>
     <colorRed type="Integer" minimum="0" maximum="255"/><colorGreen type="Integer" minimum="0" maximum="255"/><colorBlue type="Integer" minimum="0" maximum="255"/>
     <cartesianInvalidState type="Integer" minimum="0" maximum="2"/>
     <intensity type="Float" precision="single"/>
   </prototype></points>
 </vectorChild></data3D>
 <images2D type="Vector"><vectorChild type="Structure"><name type="String">Pic 1</name>
   <pose type="Structure"><rotation type="Structure"><w type="Float">1</w><x type="Float">0</x><y type="Float">0</y><z type="Float">0</z></rotation><translation type="Structure"><x type="Float">0</x><y type="Float">0</y><z type="Float">0</z></translation></pose>
   <pinholeRepresentation type="Structure"><jpegImage type="Blob" fileOffset="000002048" length="4"/><imageWidth type="Integer">640</imageWidth><imageHeight type="Integer">480</imageHeight><focalLength type="Float">500</focalLength><pixelWidth type="Float">0.001</pixelWidth><pixelHeight type="Float">0.001</pixelHeight></pinholeRepresentation>
 </vectorChild></images2D>
 <coordinateMetadata type="String">LOCAL_CS["site"]</coordinateMetadata>
</e57Root>"#;

const XML_D: &str = r#"<e57Root type="Structure"><data3D type="Vector"><vectorChild type="Structure">
 <name type="String">Scan D</name>
 <points type="CompressedVector" fileOffset="100" recordCount="2"><prototype type="Structure">
  <cartesianX type="Float" precision="single"/><cartesianY type="Float" precision="double"/><cartesianZ type="ScaledInteger" minimum="-100" maximum="4095" scale="0.0005" offset="10"/>
  <colorRed type="Integer" minimum="0" maximum="255"/><intensity type="Float" precision="double"/>
 </prototype></points>
 <colorLimits type="Structure"><colorRedMinimum type="Float">0</colorRedMinimum><colorRedMaximum type="Float">200</colorRedMaximum><colorGreenMinimum type="Float">1</colorGreenMinimum><colorGreenMaximum type="Float">2</colorGreenMaximum></colorLimits>
 <intensityLimits type="Structure"><intensityMinimum type="Float">-50</intensityMinimum><intensityMaximum type="Float">150</intensityMaximum></intensityLimits>
</vectorChild></data3D>
 <images2D type="Vector"><vectorChild type="Structure"><name type="String">P</name>
  <sphericalRepresentation type="Structure"><pngImage type="Blob" fileOffset="5" length="7"/><imageWidth type="Integer">10</imageWidth><imageHeight type="Integer">20</imageHeight></sphericalRepresentation>
 </vectorChild></images2D>
</e57Root>"#;

#[test]
fn the_e57_xml_contents_and_detail() {
    assert_eq!(E57_MAX_POINTS, 6_000_000);
    // parseXml: attributes (both quotes), the five entities, a self-closing child, a comment, CDATA
    let px = parse_xml(r#"<a k="1" j='two'>hi &amp; &lt;b&gt;<b/>t<!-- c --><![CDATA[<raw>&]]></a>"#);
    assert_eq!(px.name, "#root");
    assert_eq!(px.kids.len(), 1);
    let a = &px.kids[0];
    assert_eq!(a.name, "a");
    assert_eq!(a.attrs.get("k").map(|s| s.as_str()), Some("1"));
    assert_eq!(a.attrs.get("j").map(|s| s.as_str()), Some("two"));
    assert_eq!(a.text, "hi & <b>t<raw>&");
    assert_eq!(a.kids.len(), 1);
    assert_eq!(a.kids[0].name, "b");
    // e57Contents
    same(
        &e57_contents(XML_A_ORACLE).expect("contents"),
        &json!({
            "scans": [{
                "name": "Scan A", "points": 3,
                "fields": ["cartesianX", "cartesianY", "cartesianZ", "colorRed", "colorGreen", "colorBlue", "cartesianInvalidState", "intensity"],
                "pose": { "rotation": [0.7071067811865476, 0, 0, 0.7071067811865476], "translation": [100, 200, 300] }
            }],
            "images": 1,
            "crs": "LOCAL_CS[\"site\"]"
        }),
        "e57Contents of the A section",
    );
    // e57Detail of A
    same(
        &e57_detail(XML_A_ORACLE).expect("detail").expect("some"),
        &json!({
            "scans": [{
                "name": "Scan A", "points": 3, "offset": 1895,
                "fields": [
                    { "name": "cartesianX", "kind": "f64" }, { "name": "cartesianY", "kind": "f64" }, { "name": "cartesianZ", "kind": "f64" },
                    { "name": "colorRed", "kind": "int", "bits": 8, "min": 0, "scale": 1, "offset": 0 },
                    { "name": "colorGreen", "kind": "int", "bits": 8, "min": 0, "scale": 1, "offset": 0 },
                    { "name": "colorBlue", "kind": "int", "bits": 8, "min": 0, "scale": 1, "offset": 0 },
                    { "name": "cartesianInvalidState", "kind": "int", "bits": 2, "min": 0, "scale": 1, "offset": 0 },
                    { "name": "intensity", "kind": "f32" }
                ],
                "pose": { "rotation": [0.7071067811865476, 0, 0, 0.7071067811865476], "translation": [100, 200, 300] },
                "colorLimits": null, "intensityLimit": null
            }],
            "pictures": [{
                "name": "Pic 1", "representation": "pinhole", "mime": "image/jpeg", "width": 640, "height": 480,
                "offset": 2048, "length": 4,
                "pose": { "rotation": [1, 0, 0, 0], "translation": [0, 0, 0] },
                "focalLength": 500, "pixelWidth": 0.001, "pixelHeight": 0.001
            }],
            "crs": "LOCAL_CS[\"site\"]",
            "imageCount": 1
        }),
        "e57Detail of the A section",
    );
    // e57Contents / e57Detail of D: a ScaledInteger field, color and intensity limits, a PNG spherical picture
    same(
        &e57_contents(XML_D).expect("contents"),
        &json!({
            "scans": [{ "name": "Scan D", "points": 2, "fields": ["cartesianX", "cartesianY", "cartesianZ", "colorRed", "intensity"], "pose": null }],
            "images": 1,
            "crs": null
        }),
        "e57Contents of the D section",
    );
    same(
        &e57_detail(XML_D).expect("detail").expect("some"),
        &json!({
            "scans": [{
                "name": "Scan D", "points": 2, "offset": 100,
                "fields": [
                    { "name": "cartesianX", "kind": "f32" },
                    { "name": "cartesianY", "kind": "f64" },
                    { "name": "cartesianZ", "kind": "int", "bits": 13, "min": -100, "scale": 0.0005, "offset": 10 },
                    { "name": "colorRed", "kind": "int", "bits": 8, "min": 0, "scale": 1, "offset": 0 },
                    { "name": "intensity", "kind": "f64" }
                ],
                "pose": null,
                "colorLimits": [[0, 200], [1, 2], null],
                "intensityLimit": [-50, 150]
            }],
            "pictures": [{
                "name": "P", "representation": "spherical", "mime": "image/png", "width": 10, "height": 20,
                "offset": 5, "length": 7, "pose": null, "focalLength": null, "pixelWidth": null, "pixelHeight": null
            }],
            "crs": null,
            "imageCount": 1
        }),
        "e57Detail of the D section",
    );
    // no e57Root: both null
    assert!(e57_contents("<x/>").is_none());
    assert!(e57_detail("<x/>").expect("no error").is_none());
    // an unknown field type is refused as unsupported
    let err: E57Error = e57_detail(r#"<e57Root><data3D><vectorChild><points><prototype><q type="Complex"/></prototype></points></vectorChild></data3D></e57Root>"#)
        .expect_err("unsupported");
    assert_eq!(err.code, "unsupported");
    assert_eq!(err.detail.as_deref(), Some("field type Complex"));
}

// ---- the native reader: an E57 file built in the test (the paged layout, one data packet per scan) ----
fn u16v(v: usize) -> Vec<u8> {
    vec![(v & 255) as u8, ((v >> 8) & 255) as u8]
}
fn u64v(v: usize) -> Vec<u8> {
    (0..8).map(|i| ((v >> (8 * i)) & 255) as u8).collect()
}
fn f64v(v: f64) -> Vec<u8> {
    v.to_le_bytes().to_vec()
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
    assert_eq!(xml.len(), xlen, "the placeholder offsets keep the length");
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

const XML_A_TMPL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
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
 <coordinateMetadata type="String">LOCAL_CS["site"]</coordinateMetadata>
</e57Root>"#;

const XML_B_TMPL: &str = r#"<e57Root type="Structure"><data3D type="Vector"><vectorChild type="Structure">
 <name type="String">Scan B</name>
 <points type="CompressedVector" fileOffset="SSSSSSSS" recordCount="3"><prototype type="Structure">
  <sphericalRange type="Float" precision="double"/><sphericalAzimuth type="Float" precision="double"/><sphericalElevation type="Float" precision="double"/>
  <intensity type="Integer" minimum="0" maximum="100"/>
 </prototype></points>
</vectorChild></data3D></e57Root>"#;

const XML_C_TMPL: &str = r#"<e57Root type="Structure"><data3D type="Vector"><vectorChild type="Structure"><points type="CompressedVector" fileOffset="SSSSSSSS" recordCount="0"><prototype type="Structure"><cartesianX type="Float"/></prototype></points></vectorChild></data3D></e57Root>"#;

fn f64s(vals: &[f64]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in vals {
        out.extend(f64v(*v));
    }
    out
}

#[test]
fn the_e57_native_reader() {
    // the A file: cartesian doubles + rgb int 0..255 + cartesianInvalidState 0..2 + a single-precision intensity,
    // a pose (90° about z, translation 100 / 200 / 300) and a 4-byte JPEG picture blob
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
    let file_a = build(XML_A_TMPL, &streams_a, Some(&[0xff, 0xd8, 0xff, 0xd9]));
    let ra = decode_e57_native(&file_a, 100.0, None).expect("read A");
    same(
        &Value::Array(ra.scans.clone()),
        &json!([{
            "name": "Scan A", "points": 3,
            "fields": ["cartesianX", "cartesianY", "cartesianZ", "colorRed", "colorGreen", "colorBlue", "cartesianInvalidState", "intensity"],
            "pose": { "rotation": [0.7071067811865476, 0, 0, 0.7071067811865476], "translation": [100, 200, 300] }
        }]),
        "the scan list",
    );
    assert_eq!(ra.count, 2.0, "the invalid point is skipped");
    assert_eq!(ra.kept, 2);
    assert_eq!(ra.xyz.len(), 6);
    for (got, want, m) in [
        (ra.xyz[0], 98.0, "p1 x"),
        (ra.xyz[1], 201.0, "p1 y"),
        (ra.xyz[2], 303.0, "p1 z"),
        (ra.xyz[3], 95.0, "p2 x"),
        (ra.xyz[4], 204.0, "p2 y"),
        (ra.xyz[5], 306.0, "p2 z"),
        (ra.min[0], 95.0, "min x"),
        (ra.min[1], 201.0, "min y"),
        (ra.min[2], 303.0, "min z"),
        (ra.max[0], 98.0, "max x"),
        (ra.max[1], 204.0, "max y"),
        (ra.max[2], 306.0, "max z"),
    ] {
        near(got, want, m);
    }
    assert_eq!(ra.rgb, Some(vec![255, 0, 128, 0, 255, 0]));
    assert_eq!(ra.inten, None, "colours win over intensity");
    assert_eq!(ra.images, 1.0);
    assert_eq!(ra.pictures.len(), 1);
    let pic = &ra.pictures[0];
    assert_eq!(pic["name"], json!("Pic 1"));
    assert_eq!(pic["representation"], json!("pinhole"));
    assert_eq!(pic["mime"], json!("image/jpeg"));
    assert_eq!(pic["width"].as_f64(), Some(640.0));
    assert_eq!(pic["height"].as_f64(), Some(480.0));
    assert_eq!(pic["length"].as_f64(), Some(4.0));
    assert_eq!(pic["focalLength"].as_f64(), Some(500.0));
    assert_eq!(pic["pixelWidth"].as_f64(), Some(0.001));
    assert_eq!(pic["pixelHeight"].as_f64(), Some(0.001));
    same(&pic["pose"], &json!({ "rotation": [1, 0, 0, 0], "translation": [0, 0, 0] }), "the picture pose");
    same(&pic["bytes"], &json!([255, 216, 255, 217]), "the picture bytes");
    assert_eq!(ra.crs.as_deref(), Some("LOCAL_CS[\"site\"]"));
    same(
        &Value::Array(ra.notes.clone()),
        &json!([{ "code": "invalid", "n": 1 }, { "code": "images", "n": 1 }, { "code": "intensity", "n": 0 }]),
        "the notes",
    );
    assert_eq!(ra.to_json()["reader"], json!("native"));
    assert_eq!(ra.to_json()["kept"].as_f64(), Some(2.0));
    // the B file: spherical coordinates + an integer intensity 0..100 (7 bits)
    let streams_b = vec![
        f64s(&[10.0, 10.0, 0.0]),
        f64s(&[0.0, std::f64::consts::FRAC_PI_2, 0.0]),
        f64s(&[0.0, 0.0, 0.0]),
        pack_bits(&[0, 50, 100], 7),
    ];
    let file_b = build(XML_B_TMPL, &streams_b, None);
    let rb = decode_e57_native(&file_b, 100.0, None).expect("read B");
    assert_eq!((rb.count, rb.kept), (3.0, 3));
    for (got, want, m) in [
        (rb.xyz[0], 10.0, "b1 x"),
        (rb.xyz[1], 0.0, "b1 y"),
        (rb.xyz[2], 0.0, "b1 z"),
        (rb.xyz[3], 6.123_233_995_736_766e-16, "b2 x"),
        (rb.xyz[4], 10.0, "b2 y"),
        (rb.xyz[5], 0.0, "b2 z"),
        (rb.xyz[6], 0.0, "b3 x"),
        (rb.xyz[7], 0.0, "b3 y"),
        (rb.xyz[8], 0.0, "b3 z"),
        (rb.min[0], 0.0, "b min x"),
        (rb.max[1], 10.0, "b max y"),
    ] {
        near(got, want, m);
    }
    assert_eq!(rb.rgb, None);
    assert_eq!(rb.inten, Some(vec![0.0, 100.0, 201.0]), "0 .. 127 stretched to 0 .. 255");
    assert_eq!(rb.notes.len(), 0);
    // the budget thins the points evenly (2 of 3): one kept, the second point (floating point at the edge)
    let rt = decode_e57_native(&file_b, 2.0, None).expect("read B thinned");
    assert_eq!((rt.kept, rt.count), (1, 3.0));
    assert_eq!(rt.xyz.len(), 3);
    near(rt.xyz[0], 6.123_233_995_736_766e-16, "thinned x");
    near(rt.xyz[1], 10.0, "thinned y");
    near(rt.max[0], 10.0, "the bounds cover every point read");
    // report: the packet reports min(0.98, done / listed)
    let mut seen: Vec<f64> = Vec::new();
    let mut rep = |x: f64| seen.push(x);
    decode_e57_native(&file_b, 100.0, Some(&mut rep)).expect("read B with report");
    assert_eq!(seen, vec![0.98]);
    // errors
    let err = decode_e57_native(&[0u8; 10], 100.0, None).expect_err("short");
    assert_eq!(err.code, "bad");
    assert_eq!(err.detail.as_deref(), Some("not an E57 file"));
    let err = decode_e57_native(&file_a[..2000], 100.0, None).expect_err("cut off");
    assert_eq!(err.code, "bad");
    assert_eq!(err.detail.as_deref(), Some("the file is cut off (2000 of 3072 bytes)"));
    let file_c = build(XML_C_TMPL, &[], None);
    let err = decode_e57_native(&file_c, 100.0, None).expect_err("empty");
    assert_eq!(err.code, "empty");
    let mut bad_major = file_a.clone();
    bad_major[8] = 2;
    let err = decode_e57_native(&bad_major, 100.0, None).expect_err("major");
    assert_eq!(err.code, "unsupported");
    assert_eq!(err.detail.as_deref(), Some("E57 major version 2"));
}

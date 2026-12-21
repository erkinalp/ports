//! A compressed LAZ cloud built in the test (laz-rs): `lasInfo` reports kind `laz` with the compressed header, and
//! `loadCloud` decodes the records through `las::scan_records` (the laz crate) into the viewer's keeper — the same
//! points as the raw file (x y z, intensity, class, RGB, class counts), with no `stopped` note.

use cc_io_civil::cloud_las::{las_info, load_cloud_any};
use cc_io_civil::raster::InFile;
use laz::{LazItemRecordBuilder, LazItemType, LazVlrBuilder};
use serde_json::json;

fn items() -> Vec<laz::LazItem> {
    LazItemRecordBuilder::new()
        .add_item(LazItemType::Point10)
        .add_item(LazItemType::GpsTime)
        .add_item(LazItemType::RGB12)
        .build()
}

/// A LAZ 1.2 file, point format 3 (34-byte records), compressed by laz-rs: the LAS header, one `laszip encoded` VLR
/// (22204) carrying the LazVlr record, then the compressed points (with their chunk table).
fn laz(pts: &[(f64, f64, f64, u16, u8, [u16; 3])]) -> Vec<u8> {
    let len: usize = 34;
    let sc = [0.01f64, 0.01, 0.001];
    let of = [100.0f64, 200.0, 0.0];
    let items = items();
    let vlr = LazVlrBuilder::new(items.clone()).build();
    let mut vbytes: Vec<u8> = Vec::new();
    vlr.write_to(&mut vbytes).expect("the LazVlr record");
    let mut points = vec![0u8; pts.len() * len];
    for (k, &(x, y, z, inten, cls, rgb)) in pts.iter().enumerate() {
        let r = k * len;
        let q = |v: f64, o: f64, s: f64| ((v - o) / s).round() as i32;
        points[r..r + 4].copy_from_slice(&q(x, of[0], sc[0]).to_le_bytes());
        points[r + 4..r + 8].copy_from_slice(&q(y, of[1], sc[1]).to_le_bytes());
        points[r + 8..r + 12].copy_from_slice(&q(z, of[2], sc[2]).to_le_bytes());
        points[r + 12..r + 14].copy_from_slice(&inten.to_le_bytes());
        points[r + 15] = cls & 31;
        for (j, c) in rgb.iter().enumerate() {
            points[r + 28 + j * 2..r + 30 + j * 2].copy_from_slice(&c.to_le_bytes());
        }
    }
    let offset_to_points = 227 + 54 + vbytes.len();
    let mut b = vec![0u8; offset_to_points];
    b[..4].copy_from_slice(b"LASF");
    b[24] = 1;
    b[25] = 2;
    b[94..96].copy_from_slice(&227u16.to_le_bytes());
    b[96..100].copy_from_slice(&(offset_to_points as u32).to_le_bytes());
    b[100..104].copy_from_slice(&1u32.to_le_bytes());
    b[104] = 3 | 0x80;
    b[105..107].copy_from_slice(&(len as u16).to_le_bytes());
    b[107..111].copy_from_slice(&(pts.len() as u32).to_le_bytes());
    for i in 0..3 {
        b[131 + i * 8..139 + i * 8].copy_from_slice(&sc[i].to_le_bytes());
        b[155 + i * 8..163 + i * 8].copy_from_slice(&of[i].to_le_bytes());
    }
    // the VLR header (54 bytes): reserved, user, record id, record length, description
    let v = 227;
    b[v + 2..v + 16].copy_from_slice(b"laszip encoded");
    b[v + 18..v + 20].copy_from_slice(&22204u16.to_le_bytes());
    b[v + 20..v + 22].copy_from_slice(&(vbytes.len() as u16).to_le_bytes());
    b[v + 22..v + 28].copy_from_slice(b"laz-rs");
    b[v + 54..v + 54 + vbytes.len()].copy_from_slice(&vbytes);
    // the compressor writes the chunk table's offset as a position in its output: give it the file, positioned at
    // the points (so the offset it records is the file offset the decompressor seeks to)
    let mut cur = std::io::Cursor::new(b);
    cur.set_position(offset_to_points as u64);
    laz::compress_buffer(&mut cur, &points, LazVlrBuilder::new(items).build()).expect("compress");
    cur.into_inner()
}

#[test]
fn the_laz_info_and_the_decoded_laz_cloud() {
    let file = InFile {
        name: "a.laz".into(),
        bytes: laz(&[
            (101.0, 202.0, 0.3, 100, 2, [1000, 2000, 3000]),
            (99.5, 200.0, 1.0, 200, 6, [0, 0, 0]),
            (100.0, 200.0, 0.0, 0, 9, [255, 255, 255]),
        ]),
    };
    let info = las_info(&file).expect("las info of a LAZ");
    assert_eq!(info["kind"], json!("laz"), "the compressed format byte");
    assert_eq!(info["count"].as_f64(), Some(3.0), "a compressed header's count is its point count");
    assert_eq!(info["format"].as_f64(), Some(3.0));
    assert_eq!(info["color"], json!(true));
    assert_eq!(info["las"]["compressed"], json!(true));
    assert_eq!(info["las"]["recordLength"].as_f64(), Some(34.0));
    assert_eq!(info["version"], json!("1.2"));
    // the load decodes the compressed records through the laz crate
    let c = load_cloud_any(&file, &info, 100.0).expect("load laz");
    assert_eq!((c.name.as_str(), c.kind.as_str()), ("a.laz", "laz"));
    assert_eq!((c.read, c.n), (3.0, 3), "every compressed point decoded");
    assert_eq!(c.origin, [99.0, 200.0, 0.0]);
    assert_eq!(c.pos, vec![2.0, 2.0, 0.30000001192092896, 0.5, 0.0, 1.0, 1.0, 0.0, 0.0], "the same points as the raw file");
    assert_eq!(c.rgb, Some(vec![3, 7, 11, 0, 0, 0, 0, 0, 0]));
    assert_eq!(c.inten, Some(vec![100u16, 200, 0]));
    assert_eq!(c.cls, Some(vec![2u8, 6, 9]));
    assert_eq!((c.min, c.max), ([99.5, 200.0, 0.0], [101.0, 202.0, 1.0]));
    assert_eq!(c.notes.len(), 0, "no stopped / read_short note");
    let counts: Vec<(u32, f64)> = c.class_counts.iter().map(|(k, v)| (*k, *v)).collect();
    assert_eq!(counts, vec![(2, 1.0), (6, 1.0), (9, 1.0)]);
}

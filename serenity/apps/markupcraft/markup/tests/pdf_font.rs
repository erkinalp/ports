//! `report/pdf-font.js` against the JS module run under node (when the reference checkout is present, with the
//! expected values from it pinned here too): the TrueType tables, glyph/advance/lsb/glyf lookups, FontUse.encode
//! (Latin, Greek, Cyrillic, the stand-ins, missing Thai marks, NFC), missingGlyphs, subsetTtf (including a composite
//! glyph, byte-for-byte) and fontObjects (the Type0 / CIDFontType2 / FontDescriptor / FontFile2 / ToUnicode objects,
//! no pack and with a pack callback).
//! Fixture: the repo's `assets/fonts/Inter-Regular.ttf` (it has Latin, Greek and Cyrillic; no Thai glyphs).

use cc_markup::pdf_font::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;

const FONT: &[u8] = include_bytes!("../../../../assets/fonts/Inter-Regular.ttf");
const ARCHIVO: &[u8] = include_bytes!("../../../../assets/fonts/Archivo-Variable.ttf");

fn fnv32(b: &[u8]) -> u32 {
    let mut h = 2_166_136_261u32;
    for &x in b {
        h ^= u32::from(x);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

#[test]
fn a_cmap_format_4_font_reads_the_same_metrics() {
    // Archivo-Variable has only a format 4 cmap (Inter's newest subtable is format 12)
    let f = read_ttf(ARCHIVO).expect("Archivo-Variable.ttf is a TrueType font");
    assert_eq!(f.num_glyphs, 834);
    assert_eq!(f.units_per_em, 1000);
    assert_eq!(f.glyph(u32::from('A')), 1);
    assert_eq!(f.advance(1), 709);
    assert_eq!(f.ascent, 878.0);
    assert_eq!(f.descent, -210.0);
    assert_eq!(f.cap_height, 686.0);
    assert_eq!(f.italic_angle, 0.0);
    let mut fu = FontUse::new(&f);
    let e = fu.encode("A");
    assert_eq!(e.hex, "0001");
    assert_eq!(e.width, 709.0);
    assert_eq!(e.missing, 0);
    let body = "const f=readTtf(fs.readFileSync(process.argv[1])); console.log(JSON.stringify({n:f.numGlyphs,u:f.unitsPerEm,g:f.glyph(65),a:f.advance(f.glyph(65)),asc:f.ascent,desc:f.descent,cap:f.capHeight}));";
    let mp = std::fs::canonicalize(format!("{}/../../../assets/fonts/Archivo-Variable.ttf", env!("CARGO_MANIFEST_DIR"))).ok();
    let dir = std::env::var("MARKUPCRAFT_JS_REPORT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/markupcraft/app/report"));
    if let (Some(mp), true) = (mp, dir.join("pdf-font.js").is_file()) {
        let url = format!("file://{}", dir.join("pdf-font.js").display());
        let code = format!("import fs from 'fs'; import {{readTtf}} from '{url}';\n{body}");
        if let Ok(out) = Command::new("node").args(["--input-type=module", "-e", &code, &mp.display().to_string()]).output() {
            if out.status.success() {
                if let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) {
                    assert_eq!(v["n"], 834);
                    assert_eq!(v["u"], 1000);
                    assert_eq!(v["g"], 1);
                    assert_eq!(v["a"], 709);
                    assert_eq!(v["asc"], 878.0);
                }
            }
        }
    }
}

fn to_latin1(b: &[u8]) -> String {
    b.iter().map(|&x| char::from(x)).collect()
}

fn node_oracle(body: &str) -> Option<Value> {
    let dir = std::env::var("MARKUPCRAFT_JS_REPORT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/markupcraft/app/report"));
    if !dir.join("pdf-font.js").is_file() {
        return None;
    }
    let font_path = std::fs::canonicalize(format!("{}/../../../assets/fonts/Inter-Regular.ttf", env!("CARGO_MANIFEST_DIR"))).ok()?;
    let url = format!("file://{}", dir.join("pdf-font.js").display());
    let code = format!(
        "import fs from 'fs';\nimport {{readTtf, FontUse, missingGlyphs, subsetTtf, fontObjects}} from '{url}';\nconst font=readTtf(fs.readFileSync('{}'));\nconst fnv=(u)=>{{let h=2166136261>>>0;for(const x of u){{h^=x;h=Math.imul(h,16777619)>>>0;}}return h>>>0;}};\nconst latin1=(b)=>Buffer.from(b).toString('latin1');\n{body}",
        font_path.display()
    );
    let out = Command::new("node").args(["--input-type=module", "-e", &code]).output().ok()?;
    if !out.status.success() {
        panic!("node oracle failed: {}", String::from_utf8_lossy(&out.stderr));
    }
    serde_json::from_slice(&out.stdout).ok()
}

#[test]
fn the_ttf_tables_and_metrics() {
    let f = read_ttf(FONT).expect("Inter-Regular.ttf is a TrueType font");
    assert_eq!(f.num_glyphs, 2937);
    assert_eq!(f.units_per_em, 2048);
    assert_eq!(f.bbox, [-1513, -660, 5290, 2269]);
    assert_eq!(f.ascent, 1984.0);
    assert_eq!(f.descent, -494.0);
    assert_eq!(f.cap_height, 1490.0);
    assert_eq!(f.italic_angle, 0.0);
    let mut tags: Vec<String> = f.table_list().into_iter().map(|(t, _, _)| t).collect();
    tags.sort();
    assert_eq!(
        tags,
        [
            "GDEF", "GPOS", "GSUB", "OS/2", "cmap", "cvt ", "fpgm", "gasp", "glyf", "head", "hhea", "hmtx", "loca", "maxp", "name", "post",
            "prep"
        ]
    );
    assert!(f.table("name").is_some());
    assert!(f.table("nope").is_none());
    // (code point, glyph, advance, lsb, box)
    let cases: [(u32, u32, u16, i16, Option<[i16; 4]>); 9] = [
        (0x41, 2, 1413, 52, Some([52, 0, 1361, 1490])),
        (0x61, 507, 1150, 90, Some([90, -26, 992, 1132])),
        (0x20, 1777, 576, 0, None),
        (0x3b1, 1110, 1360, 104, Some([104, -24, 1281, 1132])),
        (0x410, 48, 1413, 52, Some([52, 0, 1361, 1490])),
        (0xd8, 324, 1566, 122, Some([122, -46, 1444, 1536])),
        (0xe9, 618, 1194, 104, Some([104, -24, 1094, 1558])),
        (0x2014, 1462, 2048, 0, Some([0, 553, 2048, 719])),
        (0x0e17, 0, 1344, 328, Some([328, -416, 1016, 1856])),
    ];
    let mut fu = FontUse::new(&f);
    for (cp, g, adv, lsb, bx) in cases {
        assert_eq!(f.glyph(cp), g, "glyph U+{cp:04X}");
        assert_eq!(f.advance(g), adv, "advance of {g}");
        assert_eq!(f.lsb(g), lsb, "lsb of {g}");
        assert_eq!(fu.box_(g), bx, "box of {g}");
    }
    assert_portable_errors();
}

fn assert_portable_errors() {
    assert_eq!(read_ttf(b"not a font").err().as_deref(), Some("not a TrueType font"));
    // a table directory whose table runs past the end
    let mut bad = vec![0u8; 28];
    bad[..4].copy_from_slice(&[0, 1, 0, 0]);
    bad[4..6].copy_from_slice(&[0, 1]);
    bad[12..16].copy_from_slice(b"head");
    bad[20..24].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
    bad[24..28].copy_from_slice(&[0, 0, 0, 4]);
    assert_eq!(read_ttf(&bad).err().as_deref(), Some("font table head runs past the end"));
    // a valid header with no tables at all: the first required table is missing
    let none = [0u8, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(read_ttf(&none).err().as_deref(), Some("font has no head table"));
}

#[test]
fn encode_missing_and_nfc_with_the_js_oracle() {
    let f = read_ttf(FONT).expect("font");
    let texts = ["Hello", "αβγ", "Привет", "⌀−′″\t", "ที่", "e\u{0301}"];
    let mut fu = FontUse::new(&f);
    let mut encs: Vec<Value> = Vec::new();
    for t in texts {
        let e = fu.encode(t);
        encs.push(json!({
            "hex": e.hex,
            "width": e.width,
            "missing": e.missing,
            "ops": match e.ops { Some(o) => Value::String(o), None => Value::Null },
        }));
    }
    // pinned from the JS module run under node
    assert_eq!(encs[0], json!({ "hex": "00010002000300030004", "width": 2410.15625, "missing": 0, "ops": null }));
    assert_eq!(encs[1], json!({ "hex": "000500060007", "width": 1821.77734375, "missing": 0, "ops": null }));
    assert_eq!(encs[2], json!({ "hex": "00080009000a000b000c000d", "width": 3560.546875, "missing": 0, "ops": null }));
    assert_eq!(encs[3], json!({ "hex": "000e000f001000110012", "width": 2372.55859375, "missing": 0, "ops": null }));
    assert_eq!(
        encs[4],
        json!({ "hex": "001300130013", "width": 1533.69140625, "missing": 3, "ops": "<00130013> Tj 0.763 Ts [<0013>] TJ 0 Ts" })
    );
    assert_eq!(encs[5], json!({ "hex": "0014", "width": 583.0078125, "missing": 0, "ops": null }));
    assert_eq!(missing_glyphs(&f, "Hello α β ที่ ⌀"), 3);
    let body = format!(
        "const use=new FontUse(font);\nconst texts={texts};\nconst encs=texts.map(t=>{{const e=use.encode(t);return {{hex:e.hex,width:e.width,missing:e.missing,ops:e.ops??null}};}});\nconsole.log(JSON.stringify({{encs,miss:missingGlyphs(font,'Hello α β ที่ ⌀')}}));",
        texts = serde_json::to_string(&texts).unwrap_or_default()
    );
    if let Some(o) = node_oracle(&body) {
        assert_eq!(Value::Array(encs), o["encs"]);
        assert_eq!(Value::from(3u64), o["miss"]);
    }
}

#[test]
fn subset_ttf_bytes_and_round_trip_with_the_js_oracle() {
    let f = read_ttf(FONT).expect("font");
    // gid 3 is a composite glyph (its components are pulled in and renumbered)
    let s1 = subset_ttf(&f, &[3, 618, 1110]);
    assert_eq!(s1.n, 8);
    assert_eq!(s1.bytes.len(), 6328);
    assert_eq!(fnv32(&s1.bytes), 3_634_071_271);
    let gids = [0u32, 3, 618, 1110, 1, 2, 4, 5];
    assert_eq!(gids.iter().map(|g| s1.new_gid(*g)).collect::<Vec<_>>(), [0, 1, 2, 3, 0, 4, 0, 0]);
    let back = read_ttf(&s1.bytes).expect("the subset reads back as a TrueType font");
    assert_eq!(back.num_glyphs, 8);
    assert_eq!(back.units_per_em, 2048);
    assert_eq!(back.glyph(0x3b1), 3);
    assert_eq!(back.glyph(0xe9), 2);
    assert_eq!(back.glyph(0x41), 4); // glyph 2 ('A') is pulled in as a composite component
    assert_eq!(back.glyph(0x61), 0);
    // a composite glyph's first component id is renumbered to a subset id
    let g1 = back.glyf(1);
    assert!(g1.len() >= 10 && i16::from_be_bytes([g1[0], g1[1]]) < 0);

    let mut use2 = FontUse::new(&f);
    use2.encode("Hello");
    let s2 = subset_ttf(&f, &use2.order);
    assert_eq!(s2.n, 5);
    assert_eq!(s2.bytes.len(), 5940);
    assert_eq!(fnv32(&s2.bytes), 1_707_466_631);
    assert_eq!(s2.new_gid(use2.order[0]), 1);
    assert_eq!(s2.new_gid(use2.order[3]), 4);
    let back2 = read_ttf(&s2.bytes).expect("subset 2 reads back");
    assert_eq!(back2.glyph(u32::from('H')), 1);
    assert_eq!(use2.order, [161, 614, 736, 790]);

    let body = "const use2=new FontUse(font); use2.encode('Hello');\nconst sub1=subsetTtf(font,[3,618,1110]); const sub2=subsetTtf(font,use2.order);\nconst info=(s,gids)=>({n:s.n,len:s.bytes.length,fnv:fnv(s.bytes),newGids:gids.map(g=>s.newGid(g)),latin1:latin1(s.bytes)});\nconsole.log(JSON.stringify({s1:info(sub1,[0,3,618,1110,1,2,4,5]),s2:info(sub2,use2.order),order:use2.order}));";
    if let Some(o) = node_oracle(body) {
        assert_eq!(to_latin1(&s1.bytes), o["s1"]["latin1"].as_str().unwrap_or(""));
        assert_eq!(to_latin1(&s2.bytes), o["s2"]["latin1"].as_str().unwrap_or(""));
        assert_eq!(Value::from(s1.n as u64), o["s1"]["n"]);
        assert_eq!(Value::from(fnv32(&s1.bytes) as u64), o["s1"]["fnv"]);
        assert_eq!(Value::from(s2.n as u64), o["s2"]["n"]);
        assert_eq!(Value::from(fnv32(&s2.bytes) as u64), o["s2"]["fnv"]);
    }
}

fn stream_parts_json(p: &PdfParts) -> Value {
    match p {
        PdfParts::Text(s) => json!({ "parts": s }),
        PdfParts::Stream { head, data, tail } => json!({ "head": head, "len": data.len(), "latin1": to_latin1(data), "tail": tail }),
    }
}

fn objects_json(fo: &FontObjects) -> Value {
    Value::Array(
        fo.objects
            .iter()
            .map(|o| match &o.parts {
                PdfParts::Text(s) => json!({ "n": o.n, "parts": s }),
                PdfParts::Stream { head, data, tail } => {
                    json!({ "n": o.n, "head": head, "len": data.len(), "latin1": to_latin1(data), "tail": tail })
                }
            })
            .collect(),
    )
}

#[test]
fn font_objects_strings_streams_and_round_trip_with_the_js_oracle() {
    let f = read_ttf(FONT).expect("font");
    let text = "Hello αβγ Привет ⌀−′″\t ที่";
    let mut fu = FontUse::new(&f);
    let e = fu.encode(text);
    assert_eq!(e.hex, "00010002000300030004000500060007000800050009000a000b000c000d000e0005000f00100011001200050005001300130013");
    assert_eq!(e.missing, 3);
    let fo = font_objects(&mut fu, 9, None).expect("font objects");
    assert_eq!(fo.glyphs, 25);
    assert_eq!(fo.name, "OSELVA+LiberationSans");
    assert_eq!(fo.size, 8060);
    assert_eq!(fo.objects.len(), 5);
    assert_eq!(fo.objects[0].n, 9);
    assert_eq!(
        fo.objects[0].parts,
        PdfParts::Text("<< /Type /Font /Subtype /Type0 /BaseFont /OSELVA+LiberationSans /Encoding /Identity-H /DescendantFonts [10 0 R] /ToUnicode 13 0 R >>".into())
    );
    assert_eq!(
        fo.objects[1].parts,
        PdfParts::Text("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /OSELVA+LiberationSans /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 11 0 R /DW 656 /W [1 [743 583 242 600 281 664 596 562 743 612 591 565 583 466 765 662 223 442 511]] /CIDToGIDMap /Identity >>".into())
    );
    assert_eq!(
        fo.objects[2].parts,
        PdfParts::Text("<< /Type /FontDescriptor /FontName /OSELVA+LiberationSans /Flags 32 /FontBBox [-739 -322 2583 1108] /ItalicAngle 0 /Ascent 969 /Descent -241 /CapHeight 728 /StemV 80 /FontFile2 12 0 R >>".into())
    );
    let PdfParts::Stream { head, data, tail } = &fo.objects[3].parts else { panic!("FontFile2 is a stream") };
    assert_eq!(head, "<< /Length1 8060 /Length 8060 >>\nstream\n");
    assert_eq!(tail, "\nendstream");
    let sub3 = subset_ttf(&f, &fu.order);
    assert_eq!(data, &sub3.bytes);
    let PdfParts::Stream { head: h13, data: d13, tail: t13 } = &fo.objects[4].parts else { panic!("ToUnicode is a stream") };
    assert_eq!(h13, "<< /Length 590 >>\nstream\n");
    assert_eq!(t13, "\nendstream");
    let cmap = String::from_utf8(d13.clone()).unwrap_or_default();
    assert!(cmap.starts_with("/CIDInit /ProcSet findresource begin\n"));
    assert!(cmap.contains("<0001> <0048>"));
    assert!(cmap.ends_with("CMapName currentdict /CMap defineresource pop\nend\nend"));
    // the FontFile2 bytes read back as a TrueType font
    let back = read_ttf(data).expect("the embedded subset reads back");
    assert_eq!(back.num_glyphs, 25);
    assert_eq!(back.glyph(u32::from('H')), 1);

    let body = format!(
        "const use=new FontUse(font); const T={t}; const e=use.encode(T);\nconst fo=await fontObjects(use,9,null);\nconsole.log(JSON.stringify({{glyphs:fo.glyphs,name:fo.name,size:fo.size,encode:{{hex:e.hex,width:e.width,missing:e.missing,ops:e.ops??null}},objects:fo.objects.map(o=>Array.isArray(o.parts)?{{n:o.n,head:o.parts[0],len:o.parts[1].length,latin1:latin1(o.parts[1]),tail:o.parts[2]}}:{{n:o.n,parts:o.parts}})}}));",
        t = serde_json::to_string(text).unwrap_or_default()
    );
    if let Some(o) = node_oracle(&body) {
        assert_eq!(Value::from(fo.glyphs as u64), o["glyphs"]);
        assert_eq!(Value::from(fo.name.as_str()), o["name"]);
        assert_eq!(Value::from(fo.size as u64), o["size"]);
        assert_eq!(objects_json(&fo), o["objects"]);
    }
}

#[test]
fn font_objects_with_a_pack_callback() {
    let f = read_ttf(FONT).expect("font");
    let mut fu = FontUse::new(&f);
    fu.encode("A");
    let sub = subset_ttf(&f, &fu.order);
    let pack = |b: &[u8]| b.iter().rev().copied().collect::<Vec<u8>>();
    let fo = font_objects(&mut fu, 3, Some(&pack)).expect("font objects");
    let PdfParts::Stream { head, data, tail } = &fo.objects[3].parts else { panic!("FontFile2 is a stream") };
    assert_eq!(head, &format!("<< /Length1 {} /Length {} /Filter /FlateDecode >>\nstream\n", sub.bytes.len(), sub.bytes.len()));
    let rev: Vec<u8> = sub.bytes.iter().rev().copied().collect();
    assert_eq!(data, &rev);
    assert_eq!(tail, "\nendstream");
    let PdfParts::Stream { head: h5, data: d5, .. } = &fo.objects[4].parts else { panic!("ToUnicode is a stream") };
    assert_eq!(h5, &format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", d5.len()));
    // the base objects still point at the same numbers
    assert!(stream_parts_json(&fo.objects[0].parts).get("parts").is_some());
}

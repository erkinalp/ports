//! Oracle tests for `ole.rs` (ole.js) and `metafile.rs` (metafile.js).
//!
//! `tests/data/ole_oracle.json` and `tests/data/metafile_oracle.json` were made by running the 0.16.0 JavaScript modules
//! (`ole.js`, `metafile.js`) under node on the inputs the generator builds (a copy of the reference test's own WMF / EMF /
//! compound-file builders, plus hostile variants: truncations and bit-flipped headers). The generator, `gen-ole.mjs`, is
//! run as `node gen-ole.mjs <outdir>`. Numbers are compared to 1e-9; byte strings by length and FNV-1a hash.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cc_io_cad::metafile::{ItemKind, Mf, MfColor, MfEntity, MfParts, metafile_font_family, metafile_parts, read_metafile};
use cc_io_cad::ole::*;
use serde_json::{Map, Value, json};

fn fnv(b: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &c in b {
        h = (h ^ u32::from(c)).wrapping_mul(0x0100_0193);
    }
    h
}
fn binfo(b: &[u8]) -> Value {
    json!({ "len": b.len(), "fnv": fnv(b) })
}
fn same(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0), "{path}: {x} vs {y}");
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: array length");
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                same(p, q, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            let kx: Vec<&String> = x.keys().collect();
            for k in &kx {
                assert!(y.contains_key(*k), "{path}: missing key {k} on the right ({:?})", y.keys().collect::<Vec<_>>());
            }
            assert_eq!(x.len(), y.len(), "{path}: keys {:?} vs {:?}", x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>());
            for (k, v) in x {
                same(v, &y[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn load(name: &str) -> Value {
    let p = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}
fn filler(k: usize, n: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * 7 + k * 13 + 3) & 255) as u8).collect()
}
fn streams_json(s: &Option<Streams>) -> Value {
    match s {
        None => Value::Null,
        Some(v) => Value::Array(v.iter().map(|(n, d)| json!([n, d.len(), fnv(d)])).collect()),
    }
}
fn bmp_json(b: &Bmp) -> Value {
    json!({ "mime": b.mime, "bytes": binfo(&b.bytes), "w": b.w, "h": b.h })
}
fn opt_bmp(b: &Option<Bmp>) -> Value {
    b.as_ref().map_or(Value::Null, bmp_json)
}

fn num(v: f64) -> Value {
    json!(v)
}
fn pt_list(p: &[[f64; 2]]) -> Value {
    Value::Array(p.iter().map(|q| json!([q[0], q[1]])).collect())
}
fn mf_json(mf: &Mf) -> Value {
    let mut skipped = Map::new();
    for (n, c) in &mf.skipped {
        skipped.insert(n.clone(), json!(c));
    }
    let items: Vec<Value> = mf
        .items
        .iter()
        .map(|it| {
            let mut o = Map::new();
            match &it.kind {
                ItemKind::Poly { pts, rings, closed, pen, fill, wind } => {
                    o.insert("t".into(), json!("poly"));
                    o.insert("pts".into(), pt_list(pts));
                    o.insert("closed".into(), json!(closed));
                    o.insert("pen".into(), pen.as_ref().map_or(Value::Null, |p| json!({ "c": p.c, "w": num(p.w) })));
                    o.insert("fill".into(), fill.as_ref().map_or(Value::Null, |f| json!(f)));
                    if *wind {
                        o.insert("wind".into(), json!(true));
                    }
                    if !rings.is_empty() {
                        o.insert("rings".into(), Value::Array(rings.iter().map(|r| pt_list(r)).collect()));
                    }
                }
                ItemKind::Text { s, x, y, em, ang, c, ha, bold, italic, rx, ry, va, size, cell, font, ul, so, adv, tclip } => {
                    o.insert("t".into(), json!("text"));
                    for (k, v) in [
                        ("s", json!(s)),
                        ("x", num(*x)),
                        ("y", num(*y)),
                        ("em", num(*em)),
                        ("ang", num(*ang)),
                        ("c", json!(c)),
                        ("ha", json!(ha)),
                        ("bold", json!(bold)),
                        ("italic", json!(italic)),
                        ("rx", num(*rx)),
                        ("ry", num(*ry)),
                        ("va", json!(va)),
                        ("size", num(*size)),
                    ] {
                        o.insert(k.into(), v);
                    }
                    if *cell {
                        o.insert("cell".into(), json!(true));
                    }
                    if let Some(f) = font {
                        o.insert("font".into(), json!(f));
                    }
                    if *ul {
                        o.insert("ul".into(), json!(true));
                    }
                    if *so {
                        o.insert("so".into(), json!(true));
                    }
                    if *adv != 0.0 {
                        o.insert("adv".into(), num(*adv));
                    }
                    if let Some(t) = tclip {
                        o.insert("tclip".into(), json!(t));
                    }
                }
                ItemKind::Grad { x0, y0, x1, y1, c0, c1, vert } => {
                    o.insert("t".into(), json!("grad"));
                    for (k, v) in [
                        ("x0", num(*x0)),
                        ("y0", num(*y0)),
                        ("x1", num(*x1)),
                        ("y1", num(*y1)),
                        ("c0", json!(c0)),
                        ("c1", json!(c1)),
                        ("vert", json!(vert)),
                    ] {
                        o.insert(k.into(), v);
                    }
                }
                ItemKind::Img { x, y, w, h, flip_x, flip_y, bmp } => {
                    o.insert("t".into(), json!("img"));
                    for (k, v) in [
                        ("x", num(*x)),
                        ("y", num(*y)),
                        ("w", num(*w)),
                        ("h", num(*h)),
                        ("flipX", json!(flip_x)),
                        ("flipY", json!(flip_y)),
                        ("bmp", bmp_json(bmp)),
                    ] {
                        o.insert(k.into(), v);
                    }
                }
            }
            if let Some(c) = &it.clip {
                o.insert("clip".into(), json!(c.iter().collect::<Vec<_>>()));
            }
            Value::Object(o)
        })
        .collect();
    json!({ "kind": mf.kind, "rect": { "x0": mf.rect.x0, "y0": mf.rect.y0, "x1": mf.rect.x1, "y1": mf.rect.y1 }, "items": items, "drawn": mf.drawn, "skipped": skipped, "skippedCount": mf.skipped_count })
}
fn parts_json(p: &MfParts) -> Value {
    let base = |mut o: Map<String, Value>| {
        o.insert("layer".into(), json!("0"));
        o.insert("mf".into(), json!(true));
        o
    };
    let ents: Vec<Value> = p
        .entities
        .iter()
        .map(|e| {
            let mut o = Map::new();
            match e {
                MfEntity::Hatch { color, loops } => {
                    o.insert("type".into(), json!("hatch"));
                    o.insert("color".into(), json!(color));
                    o.insert("solid".into(), json!(true));
                    o.insert("pattern".into(), json!(""));
                    o.insert("loops".into(), json!(loops));
                }
                MfEntity::Poly { color, closed, w, pts, pic } => {
                    o.insert("type".into(), json!("poly"));
                    o.insert("color".into(), match color { MfColor::Index(i) => json!(i), MfColor::Hex(h) => json!(h) });
                    o.insert("closed".into(), json!(closed));
                    if let Some(w) = w {
                        o.insert("w".into(), json!(w));
                    }
                    o.insert("pts".into(), Value::Array(pts.iter().map(|q| json!({ "x": q[0], "y": q[1], "b": 0 })).collect()));
                    if let Some(pc) = pic {
                        o.insert("pic".into(), json!({ "file": pc.file, "x": pc.x, "y": pc.y, "ux": pc.ux, "uy": pc.uy, "vx": pc.vx, "vy": pc.vy, "w": pc.w, "h": pc.h }));
                        o.insert("mfpic".into(), json!(true));
                    }
                }
                MfEntity::Text { color, x, y, h, rot, s, ha, wf } => {
                    o.insert("type".into(), json!("text"));
                    for (k, v) in [("color", json!(color)), ("x", json!(x)), ("y", json!(y)), ("h", json!(h)), ("rot", json!(rot)), ("s", json!(s)), ("ha", json!(ha)), ("va", json!("baseline"))] {
                        o.insert(k.into(), v);
                    }
                    if let Some(w) = wf {
                        o.insert("wf".into(), json!(w));
                    }
                }
            }
            Value::Object(base(o))
        })
        .collect();
    let pics: Vec<Value> = p
        .pictures
        .iter()
        .map(|q| json!({ "key": q.key, "name": q.name, "bytes": binfo(&q.bytes), "mime": q.mime, "w": q.w, "h": q.h }))
        .collect();
    let mut skipped = Map::new();
    for (n, c) in &p.skipped {
        skipped.insert(n.clone(), json!(c));
    }
    json!({ "entities": ents, "pictures": pics, "drawn": p.drawn, "skippedCount": p.skipped_count, "skipped": skipped })
}

fn frames() -> ([[f64; 2]; 4], [[f64; 2]; 4]) {
    ([[1000.0, 550.0], [1100.0, 550.0], [1100.0, 500.0], [1000.0, 500.0]], [[10.0, 10.0], [10.0, 60.0], [-40.0, 60.0], [-40.0, 10.0]])
}

#[test]
fn metafile_matches_the_javascript() {
    let cases = load("metafile_oracle.json");
    let cases = cases.as_array().unwrap();
    let base = |k: &str| -> Vec<u8> {
        let want = if k == "wmf" { "sampleWmf" } else { "sampleEmf" };
        let c = cases.iter().find(|c| c["name"] == want).unwrap();
        from_b64(c["in"].as_str().unwrap())
    };
    let (f1, f2) = frames();
    let mut parts_checked = 0;
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let input = if let Some(m) = c.get("mut") {
            let mut d = base(m["base"].as_str().unwrap());
            if let Some(t) = m.get("trunc") {
                d.truncate(t.as_u64().unwrap() as usize);
            } else {
                let off = m["off"].as_u64().unwrap() as usize;
                let v = m["v"].as_u64().unwrap() as u32;
                d[off..off + 4].copy_from_slice(&v.to_le_bytes());
            }
            d
        } else {
            from_b64(c["in"].as_str().unwrap())
        };
        assert!(!c["out"].is_string(), "{name}: the JavaScript threw: {}", c["out"]);
        let got = read_metafile(&input);
        match (&c["out"], &got) {
            (Value::Null, None) => {}
            (Value::Null, Some(_)) => panic!("{name}: JavaScript gave null, Rust gave a metafile"),
            (_, None) => panic!("{name}: Rust gave None, JavaScript gave {}", c["out"]["kind"]),
            (want, Some(mf)) => {
                same(want, &mf_json(mf), name);
                if let Some(p) = c.get("parts") {
                    same(p, &parts_json(&metafile_parts(mf, &f1, "unit")), &format!("{name} parts"));
                    parts_checked += 1;
                }
                if let Some(p) = c.get("rot") {
                    same(p, &parts_json(&metafile_parts(mf, &f2, "unit")), &format!("{name} rot"));
                }
            }
        }
    }
    assert!(parts_checked >= 10, "parts checked: {parts_checked}");
}

#[test]
fn font_families() {
    assert_eq!(metafile_font_family("Arial"), "\"Arial\", \"Liberation Sans\", Arial, Helvetica, sans-serif");
    assert_eq!(metafile_font_family("Times New Roman"), "\"Times New Roman\", \"Liberation Serif\", serif");
    assert_eq!(metafile_font_family("Courier New"), "\"Courier New\", \"Liberation Mono\", monospace");
    assert_eq!(metafile_font_family("Bad\"<name>;"), "\"Badname\", Arial, Helvetica, sans-serif");
    assert_eq!(metafile_font_family(""), "Arial, Helvetica, sans-serif");
    assert_eq!(metafile_font_family("Foo Serif"), "\"Foo Serif\", serif");
    // expected values below were taken from running metafileFontFamily under node
    assert_eq!(metafile_font_family("Foo Sans Serif"), "\"Foo Sans Serif\", serif");
    assert_eq!(metafile_font_family("Serif Sans"), "\"Serif Sans\", Arial, Helvetica, sans-serif");
    assert_eq!(metafile_font_family("Calibri"), "\"Calibri\", \"Carlito\", Arial, Helvetica, sans-serif");
    assert_eq!(metafile_font_family("  Consolas "), "\"Consolas\", monospace");
    assert_eq!(metafile_font_family(&"a".repeat(70)), format!("\"{}\", Arial, Helvetica, sans-serif", "a".repeat(64)));
}

#[test]
fn ole_cases_match_the_javascript() {
    let o = load("ole_oracle.json");
    for c in o["cases"].as_array().unwrap() {
        let (f, name) = (c["fn"].as_str().unwrap(), c["name"].as_str().unwrap());
        let input = from_b64(c["in"].as_str().unwrap());
        let want = &c["out"];
        let tag = format!("{f}/{name}");
        match f {
            "metafileBitmap" => same(want, &opt_bmp(&metafile_bitmap(&input)), &tag),
            "dibToBmp" => same(want, &opt_bmp(&dib_to_bmp(&input)), &tag),
            "olePreview" => {
                let got = ole_preview(&input).map_or(Value::Null, |p| {
                    let mut v = bmp_json(&p.pic);
                    v["how"] = json!(p.how);
                    v
                });
                // the JavaScript's jpeg preview has w = h = 0 like ours
                same(want, &got, &tag);
            }
            "olePicture" => {
                let got = ole_picture(&input).map_or(Value::Null, |p| {
                    let mut v = json!({ "key": p.key, "name": p.name, "bytes": binfo(&p.bytes), "mime": p.mime, "w": p.w, "h": p.h });
                    if let Some(mf) = &p.mf {
                        v["mf"] = mf_json(mf);
                    }
                    v
                });
                same(want, &got, &tag);
            }
            "oleMetafile" => {
                let got =
                    ole_metafile(&input).map_or(Value::Null, |r| json!({ "how": r.how, "bytes": binfo(&r.bytes), "mf": mf_json(&r.mf) }));
                same(want, &got, &tag);
            }
            "oleTitle" => same(want, &json!({ "t": ole_title(&input) }), &tag),
            "oleCorners" => {
                let got = ole_corners(&input)
                    .map_or(Value::Null, |c| Value::Array(c.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect()));
                same(&want["c"], &got, &tag);
            }
            "oleWithCorners" => {
                let m = want["moved"].as_array().unwrap();
                let mut pts = [Pt3 { x: 0.0, y: 0.0, z: 0.0 }; 4];
                for (i, p) in pts.iter_mut().enumerate() {
                    p.x = m[i][0].as_f64().unwrap();
                    p.y = m[i][1].as_f64().unwrap();
                }
                same(&want["r"], &binfo(&ole_with_corners(&input, &pts)), &tag);
            }
            _ => panic!("unknown case kind {f}"),
        }
    }
}

fn spec_streams(s: &Value) -> Vec<(String, Vec<u8>)> {
    s["streams"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(k, p)| (p[0].as_str().unwrap().to_string(), filler(k, p[1].as_u64().unwrap() as usize)))
        .collect()
}

#[test]
fn write_cfb_is_byte_identical_and_reads_back() {
    let o = load("ole_oracle.json");
    let clsid: Vec<u8> = (1..=16).collect();
    for s in o["write"].as_array().unwrap() {
        let streams = spec_streams(s);
        let cfb = write_cfb(&streams, if s["clsid"] == true { Some(&clsid) } else { None });
        let name = s["name"].as_str().unwrap();
        same(&s["cfb"], &binfo(&cfb), &format!("write {name}"));
        same(&s["read"], &streams_json(&read_cfb(&cfb)), &format!("read {name}"));
    }
}

#[test]
fn read_cfb_hostile_mutations() {
    let o = load("ole_oracle.json");
    let mixed_spec = &o["write"][2];
    assert_eq!(mixed_spec["name"], "mixed");
    let mixed = write_cfb(&spec_streams(mixed_spec), None);
    for m in o["mutations"].as_array().unwrap() {
        let mut d = mixed.clone();
        if let Some(t) = m.get("trunc") {
            d.truncate(t.as_u64().unwrap() as usize);
        } else {
            let off = m["off"].as_u64().unwrap() as usize;
            d[off..off + 4].copy_from_slice(&(m["v"].as_u64().unwrap() as u32).to_le_bytes());
        }
        let got = read_cfb(&d);
        if m["out"] == "threw" {
            assert!(got.is_none(), "{m}: the JavaScript threw; Rust must refuse");
        } else {
            same(&m["out"], &streams_json(&got), &format!("{m}"));
        }
    }
}

#[test]
fn pasted_picture_object() {
    let o = load("ole_oracle.json");
    for c in o["images"].as_array().unwrap() {
        let (w, h) = (c["w"].as_u64().unwrap() as u32, c["h"].as_u64().unwrap() as u32);
        let rgb: Vec<u8> = (0..(w * h * 3) as usize).map(|i| ((i * 31 + 7) & 255) as u8).collect();
        let img = Img { w, h, rgb };
        let emf = bitmap_emf(&img).unwrap();
        same(&c["emf"], &binfo(&emf), "emf");
        let corners = [
            Pt3 { x: 0.0, y: 50.0, z: 0.0 },
            Pt3 { x: 100.0, y: 50.0, z: 0.0 },
            Pt3 { x: 100.0, y: 0.0, z: 0.0 },
            Pt3 { x: 0.0, y: 0.0, z: 0.0 },
        ];
        let d = ole_picture_data(&img, &corners, 3).unwrap();
        same(&c["data"], &binfo(&d), "data");
        let back = ole_preview(&d[128..]).map_or(Value::Null, |p| {
            let mut v = bmp_json(&p.pic);
            v["how"] = json!(p.how);
            v
        });
        same(&c["back"], &back, "back");
        assert!(ole_corners(&d).is_some());
    }
    // hostile: no pixels
    assert!(bitmap_emf(&Img { w: 0, h: 5, rgb: vec![] }).is_none());
    assert!(bitmap_emf(&Img { w: 100_000, h: 100_000, rgb: vec![] }).is_none());
    // short pixel data is zero-filled, as the JavaScript's typed array reads undefined as 0
    assert!(bitmap_emf(&Img { w: 4, h: 4, rgb: vec![1, 2, 3] }).is_some());
}

#[test]
fn base64() {
    let o = load("ole_oracle.json");
    for c in o["b64"].as_array().unwrap() {
        let raw: Vec<u8> = c.get("raw").map_or_else(
            || c["s"].as_str().unwrap().as_bytes().to_vec(),
            |r| r.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect(),
        );
        assert_eq!(to_b64(&raw), c["enc"].as_str().unwrap());
    }
    for c in o["unb64"].as_array().unwrap() {
        let want: Vec<u8> = c["out"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect();
        assert_eq!(from_b64(c["s"].as_str().unwrap()), want, "{}", c["s"]);
    }
}

#[test]
fn hostile_inputs_never_panic() {
    // not a compound file / metafile at all
    for n in [0usize, 1, 7, 8, 24, 87, 88, 511, 512, 4096] {
        let z = vec![0u8; n];
        assert!(read_cfb(&z).is_none() && read_metafile(&z).is_none() && ole_preview(&z).is_none() && metafile_bitmap(&z).is_none());
        let f = vec![0xffu8; n];
        let _ = (
            read_cfb(&f),
            read_metafile(&f),
            ole_preview(&f),
            ole_picture(&f),
            ole_title(&f),
            ole_corners(&f),
            dib_to_bmp(&f),
            metafile_bitmap(&f),
        );
    }
    // a magic header with garbage after it
    let mut g = vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    g.extend((0..2000usize).map(|i| (i * 131 % 251) as u8));
    let _ = (read_cfb(&g), ole_preview(&g));
    // the corners moved by a frame that has no data
    assert_eq!(ole_with_corners(&[1, 2, 3], &[Pt3 { x: 0.0, y: 0.0, z: 0.0 }; 4]), vec![1, 2, 3]);
}

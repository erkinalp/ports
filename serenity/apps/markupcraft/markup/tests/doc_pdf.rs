//! `report/doc-pdf.js` against the JS module run under node (the expected values from it are pinned here too):
//! textWidth, fontKinds, a small document's exact bytes / pages / missing / rows (a heading, runs, a list, a table,
//! a quote, a rule, a numbered list), a document that breaks over two pages (the table header repeated and the row
//! pages), a document printed with the Inter font subset (Greek and Cyrillic embedded), and characters outside
//! WinAnsi counted in `missing`.

use cc_markup::doc_pdf::*;
use cc_markup::pdf_font::read_ttf;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;

const FONT: &[u8] = include_bytes!("../../../../assets/fonts/Inter-Regular.ttf");

fn fnv32(b: &[u8]) -> u32 {
    let mut h = 2_166_136_261u32;
    for &x in b {
        h ^= u32::from(x);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

fn to_latin1(b: &[u8]) -> String {
    b.iter().map(|&x| char::from(x)).collect()
}

fn node_oracle(body: &str) -> Option<Value> {
    let dir = std::env::var("MARKUPCRAFT_JS_REPORT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/markupcraft/app/report"));
    if !dir.join("doc-pdf.js").is_file() || !dir.join("pdf-font.js").is_file() {
        return None;
    }
    let font_path = std::fs::canonicalize(format!("{}/../../../assets/fonts/Inter-Regular.ttf", env!("CARGO_MANIFEST_DIR"))).ok()?;
    let doc_url = format!("file://{}", dir.join("doc-pdf.js").display());
    let font_url = format!("file://{}", dir.join("pdf-font.js").display());
    let code = format!(
        "import fs from 'fs';\nimport {{docPdf, docPdfFonts, textWidth, fontKinds}} from '{doc_url}';\nimport {{readTtf}} from '{font_url}';\nconst inter=readTtf(fs.readFileSync('{}'));\nconst fnv=(u)=>{{let h=2166136261>>>0;for(const x of u){{h^=x;h=Math.imul(h,16777619)>>>0;}}return h>>>0;}};\nconst latin1=(b)=>Buffer.from(b).toString('latin1');\nconst out=(r)=>({{pages:r.pages,missing:r.missing,rows:r.rows,len:r.bytes.length,fnv:fnv(r.bytes),latin1:latin1(r.bytes)}});\n{body}",
        font_path.display()
    );
    let out = Command::new("node").args(["--input-type=module", "-e", &code]).output().ok()?;
    if !out.status.success() {
        panic!("node oracle failed: {}", String::from_utf8_lossy(&out.stderr));
    }
    serde_json::from_slice(&out.stdout).ok()
}

fn blocks_a() -> Value {
    json!([
        {"t":"h","level":1,"runs":[{"s":"Spec"}]},
        {"t":"p","runs":[{"s":"Hello "},{"s":"world","b":true},{"s":" and "},{"s":"code","code":true}]},
        {"t":"ul","items":[[{"s":"One"}],[{"s":"Two "},{"s":"bold","b":true}]]},
        {"t":"table","head":[[{"s":"Name"}],[{"s":"Qty"}]],"align":["l","r"],"rows":[[[{"s":"Apples"}],[{"s":"12"}]],[[{"s":"Pears"}],[{"s":"7"}]]]},
        {"t":"quote","runs":[{"s":"A quote"}]},
        {"t":"hr"},
        {"t":"ol","items":[[{"s":"Step"}]]},
        {"t":"p","runs":[{"s":"End."}]}
    ])
}

fn blocks_b() -> Value {
    let long = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. ".repeat(24);
    let rows: Vec<Value> = (0..60).map(|i| json!([[{"s": format!("row {i}")}], [{"s": i.to_string()}]])).collect();
    json!([
        {"t":"p","runs":[{"s": long}]},
        {"t":"table","head":[[{"s":"A"}],[{"s":"B"}]],"align":["l","r"],"rows": rows}
    ])
}

fn blocks_c() -> Value {
    json!([
        {"t":"p","runs":[{"s":"Hello "},{"s":"αβγ Привет","b":true},{"s":" — done"}]},
        {"t":"table","head":[[{"s":"G"}],[{"s":"Q"}]],"align":["l","r"],"rows":[[[{"s":"α"}],[{"s":"1"}]]]}
    ])
}

fn blocks_d() -> Value {
    json!([{"t":"p","runs":[{"s":"Thai ที่ and ≤ → −"}]}])
}

#[test]
fn text_width_and_font_kinds_with_the_js_oracle() {
    let tw =
        [text_width("Hello", 10.0, false), text_width("Hello", 10.0, true), text_width("é€", 12.0, false), text_width("a😀b", 10.0, false)];
    assert_eq!(tw, [22.78, 23.919, 13.344_000_000_000_001, 16.68]);
    let cases = ["Hello", "αβγ", "Привет", "שלום", "สวัสดี", "漢字", "→", "Ա", "Hello αβγ Привет שלום สวัสดี 漢字"];
    let kinds: Vec<Vec<&str>> = cases.iter().map(|s| font_kinds(s)).collect();
    assert_eq!(
        kinds,
        vec![
            vec![],
            vec!["latin"],
            vec!["latin"],
            vec!["rtl"],
            vec!["thai"],
            vec!["cjk"],
            vec![],
            vec!["rtl"],
            vec!["latin", "rtl", "thai", "cjk"],
        ]
    );
    let body = format!(
        "console.log(JSON.stringify({{tw:[textWidth('Hello',10,false),textWidth('Hello',10,true),textWidth('é€',12,false),textWidth('a😀b',10,false)],fk:{cases}.map(s=>fontKinds(s))}}));",
        cases = serde_json::to_string(&cases).unwrap_or_default()
    );
    if let Some(o) = node_oracle(&body) {
        assert_eq!(Value::from(tw.iter().copied().collect::<Vec<_>>()), o["tw"]);
        assert_eq!(json!(kinds), o["fk"]);
    }
    assert_eq!(FONT_FILES.len(), 4);
    assert_eq!(FONT_FILES[0], ("latin", "liberation-sans/current/LiberationSans-Regular.ttf"));
}

#[test]
fn a_small_document_matches_the_js_oracle() {
    let blocks = blocks_a();
    let opts = DocOptions { title: "Test Doc", paper: "letter", page: None, footer: "MarkupCraft", producer: "CadCraft" };
    let d = doc_pdf(&blocks, &opts);
    assert_eq!(d.pages, 1);
    assert_eq!(d.missing, 0);
    assert_eq!(d.bytes.len(), 2569);
    assert_eq!(fnv32(&d.bytes), 3_346_862_240);
    assert_eq!(d.rows.len(), 2);
    assert_eq!(d.rows[0]["table"], 0);
    assert_eq!(d.rows[0]["row"], 0);
    assert_eq!(d.rows[0]["page"], 0);
    let body = format!(
        "const blocks={};\nconsole.log(JSON.stringify(out(docPdf(blocks,{{title:'Test Doc',paper:'letter',footer:'MarkupCraft'}}))));",
        serde_json::to_string(&blocks).unwrap_or_default()
    );
    if let Some(o) = node_oracle(&body) {
        assert_eq!(to_latin1(&d.bytes), o["latin1"].as_str().unwrap_or(""));
        assert_eq!(Value::from(d.pages as u64), o["pages"]);
        assert_eq!(Value::from(d.missing as u64), o["missing"]);
        assert_eq!(Value::Array(d.rows.clone()), o["rows"]);
        assert_eq!(Value::from(d.bytes.len() as u64), o["len"]);
        assert_eq!(Value::from(fnv32(&d.bytes) as u64), o["fnv"]);
    }
}

#[test]
fn page_breaks_and_row_pages_match_the_js_oracle() {
    let blocks = blocks_b();
    let opts = DocOptions { title: "Long", ..DocOptions::default() };
    let d = doc_pdf(&blocks, &opts);
    assert_eq!(d.pages, 2);
    assert_eq!(d.missing, 0);
    assert_eq!(d.bytes.len(), 12063);
    assert_eq!(fnv32(&d.bytes), 2_398_309_354);
    assert_eq!(d.rows.len(), 60);
    assert_eq!(d.rows[30]["page"], 0);
    assert_eq!(d.rows[31]["page"], 1);
    assert_eq!(d.rows[59]["page"], 1);
    let body = format!(
        "const blocks={};\nconsole.log(JSON.stringify(out(docPdf(blocks,{{title:'Long'}}))));",
        serde_json::to_string(&blocks).unwrap_or_default()
    );
    if let Some(o) = node_oracle(&body) {
        assert_eq!(to_latin1(&d.bytes), o["latin1"].as_str().unwrap_or(""));
        assert_eq!(Value::from(d.pages as u64), o["pages"]);
        assert_eq!(Value::Array(d.rows.clone()), o["rows"]);
    }
}

#[test]
fn document_with_embedded_inter_font_matches_the_js_oracle() {
    let blocks = blocks_c();
    let opts = DocOptions { title: "Fonts", paper: "a4", page: None, footer: "F", producer: "CadCraft" };
    let f = read_ttf(FONT).expect("font");
    let d = doc_pdf_fonts(&blocks, &opts, &[&f]).expect("embedded document");
    assert_eq!(d.pages, 1);
    assert_eq!(d.missing, 0);
    assert_eq!(d.bytes.len(), 10222);
    assert_eq!(fnv32(&d.bytes), 1_468_404_073);
    assert_eq!(d.rows.len(), 1);
    // no fonts: the plain document, unchanged
    let plain = doc_pdf(&blocks, &opts);
    assert_eq!(doc_pdf_fonts(&blocks, &opts, &[]).expect("plain").bytes, plain.bytes);
    assert!(String::from_utf8_lossy(&d.bytes).contains("/BaseFont /"));
    assert!(String::from_utf8_lossy(&d.bytes).contains("+LiberationSans"));
    let body = format!(
        "const blocks={};\nconst r=await docPdfFonts(blocks,{{title:'Fonts',footer:'F',fonts:[inter]}});\nconsole.log(JSON.stringify(out(r)));",
        serde_json::to_string(&blocks).unwrap_or_default()
    );
    if let Some(o) = node_oracle(&body) {
        assert_eq!(to_latin1(&d.bytes), o["latin1"].as_str().unwrap_or(""));
        assert_eq!(Value::from(d.pages as u64), o["pages"]);
        assert_eq!(Value::from(d.missing as u64), o["missing"]);
        assert_eq!(Value::Array(d.rows.clone()), o["rows"]);
        assert_eq!(Value::from(d.bytes.len() as u64), o["len"]);
        assert_eq!(Value::from(fnv32(&d.bytes) as u64), o["fnv"]);
    }
}

#[test]
fn characters_outside_winansi_are_counted_missing_with_the_js_oracle() {
    let blocks = blocks_d();
    let d = doc_pdf(&blocks, &DocOptions::default());
    assert_eq!(d.pages, 1);
    assert_eq!(d.missing, 3);
    assert_eq!(d.bytes.len(), 1356);
    assert_eq!(fnv32(&d.bytes), 888_853_326);
    let body = format!(
        "const blocks={};\nconsole.log(JSON.stringify(out(docPdf(blocks,{{}}))));",
        serde_json::to_string(&blocks).unwrap_or_default()
    );
    if let Some(o) = node_oracle(&body) {
        assert_eq!(to_latin1(&d.bytes), o["latin1"].as_str().unwrap_or(""));
        assert_eq!(Value::from(d.missing as u64), o["missing"]);
    }
}

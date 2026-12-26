//! The page-content reader against the 0.16.0 JS oracle (`base-content.js`, `base-lex.js`, `base-fonts.js` run under
//! node with pdf-lib on the fixtures in `tests/data/base-*.pdf`; the expected JSON is `tests/data/base-oracle.json`).

use cc_io_markup::base_content::{PageContent, content_use_counts, edit_blocker, objects_in, objects_of_kind, read_page, token_json};
use cc_io_markup::base_fonts::font_info;
use cc_io_markup::base_lex::{Kind, parse_ops};
use cc_io_markup::libdoc::LibDoc;
use cc_io_markup::obj::Obj;
use serde_json::Value;
use std::path::PathBuf;

fn data_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn oracle() -> Value {
    let bytes = std::fs::read(data_path("base-oracle.json")).expect("oracle json");
    serde_json::from_slice(&bytes).expect("oracle json parses")
}

/// Normalise every number to an f64 so JSON `1` and `1.0` compare equal.
fn norm(v: &Value) -> Value {
    match v {
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            match serde_json::Number::from_f64(x) {
                Some(n) => Value::Number(n),
                None => Value::Null,
            }
        }
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
        x => x.clone(),
    }
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 160 { format!("{}...", s.get(..160).unwrap_or(&s)) } else { s }
}

fn diff(a: &Value, b: &Value, path: &str, out: &mut Option<String>) {
    if out.is_some() {
        return;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, v) in x {
                match y.get(k) {
                    Some(w) => diff(v, w, &format!("{path}.{k}"), out),
                    None => *out = Some(format!("{path}.{k}: missing on the right; left={}", short(v))),
                }
                if out.is_some() {
                    return;
                }
            }
            for (k, w) in y {
                if !x.contains_key(k) {
                    *out = Some(format!("{path}.{k}: missing on the left; right={}", short(w)));
                    return;
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                *out = Some(format!("{path}: length {} vs {}", x.len(), y.len()));
                return;
            }
            for (i, (v, w)) in x.iter().zip(y).enumerate() {
                diff(v, w, &format!("{path}[{i}]"), out);
                if out.is_some() {
                    return;
                }
            }
        }
        _ => {
            if a != b {
                *out = Some(format!("{path}: left={} right={}", short(a), short(b)));
            }
        }
    }
}

fn assert_json_eq(got: &Value, want: &Value, what: &str) {
    let mut out = None;
    diff(&norm(got), &norm(want), "$", &mut out);
    if let Some(d) = out {
        panic!("{what}: {d}");
    }
}

fn doc(name: &str) -> LibDoc {
    let bytes = std::fs::read(data_path(name)).expect("fixture");
    LibDoc::parse(&bytes).expect("fixture parses")
}

#[test]
fn edit_blocker_matches_js() {
    let o = oracle();
    for name in ["base-content-1", "base-plain", "base-signed", "base-sigflags", "base-perms", "base-encrypted"] {
        let d = doc(&format!("{name}.pdf"));
        let expect = o.get(name).and_then(|x| x.get("blocker")).and_then(Value::as_str);
        assert_eq!(edit_blocker(&d), expect, "{name}");
    }
}

#[test]
fn page_count_matches_js() {
    let o = oracle();
    for name in ["base-content-1", "base-plain", "base-signed", "base-sigflags", "base-perms", "base-encrypted"] {
        let d = doc(&format!("{name}.pdf"));
        let expect = o.get(name).and_then(|x| x.get("pages")).and_then(Value::as_u64).unwrap_or(0) as usize;
        assert_eq!(d.pages().len(), expect, "{name}");
    }
}

#[test]
fn read_page_matches_js() {
    let o = oracle();
    for name in ["base-content-1", "base-plain"] {
        let d = doc(&format!("{name}.pdf"));
        let pcs = o.get(name).and_then(|x| x.get("pcs")).and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(pcs.len(), d.pages().len(), "{name}: page count");
        for (i, expect) in pcs.iter().enumerate() {
            let pc = read_page(&d, i).expect("page reads");
            assert_json_eq(&pc.to_json(), expect, &format!("{name} page {i}"));
        }
    }
}

#[test]
fn fonts_match_js() {
    let o = oracle();
    let d = doc("base-content-1.pdf");
    let pc = read_page(&d, 0).expect("page reads");
    let detail = o.get("base-content-1").and_then(|x| x.get("fontsDetail")).and_then(Value::as_object).cloned().unwrap_or_default();
    for (key, want) in &detail {
        let f = pc.fonts.get(key).cloned().flatten().expect("font cached");
        assert_eq!(f.base, want.get("base").and_then(Value::as_str).unwrap_or(""), "{key} base");
        assert_eq!(f.subtype, want.get("subtype").and_then(Value::as_str).unwrap_or(""), "{key} subtype");
        assert_eq!(f.subset, want.get("subset").and_then(Value::as_bool).unwrap_or(false), "{key} subset");
        assert_eq!(f.two_byte, want.get("twoByte").and_then(Value::as_bool).unwrap_or(false), "{key} twoByte");
        assert_eq!(f.problem.as_deref(), want.get("problem").and_then(Value::as_str), "{key} problem");
        let sample = [0u8, 1, 0, 2, 32, 65, 66, 67, 68, 97];
        let codes: Vec<Value> = f.codes(&sample).into_iter().map(Value::from).collect();
        assert_json_eq(&Value::Array(codes), want.get("codes").unwrap_or(&Value::Null), &format!("{key} codes"));
        assert_eq!(Value::String(f.text(&sample)), norm(want.get("text").unwrap_or(&Value::Null)), "{key} text");
        let codes2 = [0u32, 1, 2, 3, 32, 65, 66, 67, 68, 97];
        let widths: Vec<Value> = codes2.iter().map(|c| norm(&serde_json::json!(f.width(*c)))).collect();
        assert_json_eq(&Value::Array(widths), want.get("widths").unwrap_or(&Value::Null), &format!("{key} widths"));
        let mut have: Vec<(String, u32)> = f.have().into_iter().map(|(ch, c)| (ch.to_string(), c)).collect();
        have.sort();
        let have_json: Vec<Value> = have.iter().map(|(ch, c)| serde_json::json!([ch, c])).collect();
        assert_json_eq(&Value::Array(have_json), want.get("have").unwrap_or(&Value::Null), &format!("{key} have"));
        for enc_name in ["encAbz", "encHello"] {
            let s = if enc_name == "encAbz" { "Abz" } else { "Hello" };
            let e = f.encode(s);
            let got = serde_json::json!({
                "bytes": e.bytes,
                "missing": e.missing.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
                "runs": e.runs.iter().map(|r| serde_json::json!({"text": r.text, "have": r.have})).collect::<Vec<_>>(),
            });
            assert_json_eq(&got, want.get(enc_name).unwrap_or(&Value::Null), &format!("{key} {enc_name}"));
        }
    }
}

#[test]
fn helper_queries_match_js() {
    let o = oracle();
    let d = doc("base-content-1.pdf");
    let pc: PageContent = read_page(&d, 0).expect("page reads");
    let want = o.get("base-content-1").expect("oracle entry");
    let counts = content_use_counts(&d);
    let got: serde_json::Map<String, Value> = counts.iter().map(|(k, v)| (k.clone(), Value::from(*v))).collect();
    assert_json_eq(&Value::Object(got), want.get("useCounts").unwrap_or(&Value::Null), "useCounts");
    for pair in want.get("kinds").and_then(Value::as_array).cloned().unwrap_or_default() {
        let arr = pair.as_array().cloned().unwrap_or_default();
        let k = arr.first().and_then(Value::as_str).unwrap_or("");
        let n = arr.get(1).and_then(Value::as_u64).unwrap_or(0) as usize;
        assert_eq!(objects_of_kind(&pc, &[k]).len(), n, "kind {k}");
    }
    let touching: Vec<Value> = objects_in(&pc, [0.0, 0.0, 100.0, 100.0], true).iter().map(|o| Value::from(o.id)).collect();
    assert_json_eq(&Value::Array(touching), want.get("inRect").unwrap_or(&Value::Null), "inRect");
    let inside: Vec<Value> = objects_in(&pc, [0.0, 0.0, 100.0, 100.0], false).iter().map(|o| Value::from(o.id)).collect();
    assert_json_eq(&Value::Array(inside), want.get("inRectInside").unwrap_or(&Value::Null), "inRectInside");
}

#[test]
fn lexer_matches_js() {
    let o = oracle();
    let samples = o.get("__lex").and_then(Value::as_array).cloned().unwrap_or_default();
    let inputs: Vec<Vec<u8>> = vec![
        b"1.5 .5 +3 -4 1. 0.0 null true false /A#41 /B (a\\(b\\)c) <4142> [1 2 /X] << /K 3 >>".to_vec(),
        b"q 1 0 0 1 0 0 cm BI /W 2 /H 1 /BPC 8 /CS /G ID \x00\x01 EI Q".to_vec(),
        b"1 0 0 1 5 5 d % comment\n0 0 0 ro".to_vec(),
        b"% only comment".to_vec(),
        b"(unclosed".to_vec(),
        b"<< /A 1".to_vec(),
        b"1.2.3 ] 4".to_vec(),
        b"q (line\r\ncont) Tj [ (x) -3 (y) ] TJ".to_vec(),
    ];
    assert_eq!(inputs.len(), samples.len());
    for (idx, input) in inputs.iter().enumerate() {
        let parsed = parse_ops(input, input.len());
        let got = serde_json::json!({
            "ops": parsed.ops.iter().map(|o| {
                let mut m = serde_json::Map::new();
                m.insert("op".into(), Value::String(o.op.clone()));
                m.insert("args".into(), Value::Array(o.args.iter().map(token_json).collect()));
                m.insert("s".into(), Value::from(o.s));
                m.insert("e".into(), Value::from(o.e));
                if !o.dict.is_empty() || o.data.is_some() {
                    m.insert("dict".into(), Value::Array(o.dict.iter().map(token_json).collect()));
                    if let Some((s, e)) = o.data {
                        m.insert("data".into(), serde_json::json!({"s": s, "e": e}));
                    }
                }
                Value::Object(m)
            }).collect::<Vec<_>>(),
            "problems": parsed.problems.iter().map(|p| serde_json::json!({"at": p.at, "what": p.what})).collect::<Vec<_>>(),
            "tail": parsed.tail.iter().map(token_json).collect::<Vec<_>>(),
        });
        let want = samples.get(idx).cloned().unwrap_or(Value::Null);
        assert_json_eq(&got, &want, &format!("lex sample {idx}"));
    }
}

/// A form XObject drawing itself is refused with a problem instead of recursing without end.
#[test]
fn cyclic_form_stops() {
    let content = b"0 0 10 10 re f /F Do";
    let form = {
        let mut s = Vec::new();
        s.extend_from_slice(
            b"<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << /XObject << /F 6 0 R >> >> /Length 20 >>\nstream\n",
        );
        s.extend_from_slice(content);
        s.extend_from_slice(b"\nendstream");
        s
    };
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
    pdf.extend_from_slice(b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /XObject << /F 6 0 R >> >> /Contents 4 0 R >>\nendobj\n");
    pdf.extend_from_slice(b"4 0 obj\n<< /Length 5 >>\nstream\n/F Do\nendstream\nendobj\n");
    pdf.extend_from_slice(b"6 0 obj\n");
    pdf.extend_from_slice(&form);
    pdf.extend_from_slice(b"\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
    let d = LibDoc::parse(&pdf).expect("loop fixture parses");
    let pc = read_page(&d, 0).expect("page reads");
    assert!(pc.problems.iter().any(|p| p.what.starts_with("form XObject nested too deep or in a loop")), "problems: {:?}", pc.problems);
    let depths: Vec<usize> = pc.contents.values().map(|c| c.depth).collect();
    assert!(depths.iter().all(|d| *d <= cc_io_markup::base_content::MAX_FORM_DEPTH), "depths {depths:?}");
}

/// A raw font dictionary: Helvetica with no /Widths (standard 14 metrics), a subset font with ToUnicode and a Type0.
#[test]
fn font_info_text_and_width() {
    let d = doc("base-content-1.pdf");
    let Obj::Dict(f1) = d.get((5, 0)).cloned().unwrap_or(Obj::Null) else { panic!("font 5") };
    let info = font_info(&d, &f1);
    assert_eq!(info.base, "Helvetica");
    assert!(info.problem.is_none());
    assert_eq!(info.text(b"Hello"), "Hello");
    assert_eq!(info.width(32), 278.0);
    assert_eq!(info.width(65), 667.0);
    assert_eq!(info.code_bytes(65), vec![65]);
    assert_eq!(info.encode("A").bytes, vec![65]);
    let Obj::Dict(f2) = d.get((6, 0)).cloned().unwrap_or(Obj::Null) else { panic!("font 6") };
    let info = font_info(&d, &f2);
    assert!(info.subset);
    assert_eq!(info.text(b"ABCD"), "ABCD");
    assert_eq!(info.width(65), 600.0);
    assert_eq!(info.width(66), 700.0);
    assert_eq!(info.width(67), 800.0);
    assert_eq!(info.encode("z").missing, vec!['z']);
    assert_eq!(info.encode("A").bytes, vec![65]);
    let Obj::Dict(f3) = d.get((9, 0)).cloned().unwrap_or(Obj::Null) else { panic!("font 9") };
    let info = font_info(&d, &f3);
    assert!(info.two_byte);
    assert_eq!(info.codes(&[0, 1, 0, 2]), vec![1, 2]);
    assert_eq!(info.text(&[0, 1, 0, 2, 0, 3, 0, 4]), "ABCD");
    assert_eq!(info.width(1), 500.0);
    assert_eq!(info.width(2), 600.0);
    assert_eq!(info.width(3), 700.0);
    assert_eq!(info.width(4), 700.0);
    assert_eq!(info.width(9), 1000.0);
}

/// Every op's byte range ends at its own operator and starts at its first operand.
#[test]
fn op_ranges_cover_tokens() {
    let input = b"q 1 0 0 1 5 6 cm 0 0 10 10 re f Q";
    let parsed = parse_ops(input, input.len());
    assert_eq!(parsed.ops.len(), 5);
    for op in &parsed.ops {
        assert!(op.s <= op.e && op.e <= input.len());
        assert!(input[op.s..op.e].ends_with(op.op.as_bytes()), "{}", op.op);
    }
    assert_eq!(parsed.ops[0].op, "q");
    assert!(matches!(parsed.ops[1].args.first().map(|t| &t.kind), Some(Kind::Num(_))));
}

//! `base-lex.js` of 0.16.0, writer half: `writeOps` (byte-exact round trip and the edit path), `tokenValue`, and the
//! writer helpers against the node oracle (`tests/data/base-lex-oracle.json`, the 0.16.0 module run under node).
//! Every stream is parsed by `parse_ops`; `write_ops` with no edits gives the input back byte for byte, and the
//! expected JSON for ops, problems, token values and edit outputs comes from the JS.

use cc_io_markup::base_lex::{ByteEdit, Kind, Op, Token, ascii, concat, num, parse_ops, splice, string_token, token_value, write_ops};
use serde_json::{Map, Value};
use std::path::PathBuf;

fn data_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn oracle() -> Value {
    let bytes = std::fs::read(data_path("base-lex-oracle.json")).expect("oracle json");
    serde_json::from_slice(&bytes).expect("oracle json parses")
}

fn unhex(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    assert!(b.len().is_multiple_of(2), "odd hex length");
    (0..b.len() / 2)
        .map(|i| {
            let pair = std::str::from_utf8(&b[i * 2..i * 2 + 2]).expect("hex ascii");
            u8::from_str_radix(pair, 16).expect("hex pair")
        })
        .collect()
}

fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for c in b {
        s.push_str(&format!("{c:02x}"));
    }
    s
}

/// Numbers compared as floats; `-0` is `0` as JSON writes it.
fn norm(v: &Value) -> Value {
    match v {
        Value::Number(n) => {
            let mut x = n.as_f64().unwrap_or(f64::NAN);
            if x == 0.0 {
                x = 0.0;
            }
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

fn assert_same(got: &Value, want: &Value, what: &str) {
    let (a, b) = (norm(got), norm(want));
    assert_eq!(&a, &b, "{what}: got {} want {}", short(got), short(want));
}

/// A token's value entry: `{t, s, e, v}` or `{t, s, e, u: true}` when `token_value` is `undefined`.
fn entry_json(tk: &Token) -> Value {
    let mut m = Map::new();
    m.insert("t".into(), Value::String(tk.kind.type_name().into()));
    m.insert("s".into(), Value::from(tk.s));
    m.insert("e".into(), Value::from(tk.e));
    match token_value(tk) {
        Some(v) => {
            m.insert("v".into(), v);
        }
        None => {
            m.insert("u".into(), Value::Bool(true));
        }
    }
    Value::Object(m)
}

fn result_json(tk: &Token) -> Value {
    let mut m = Map::new();
    match token_value(tk) {
        Some(v) => {
            m.insert("v".into(), v);
        }
        None => {
            m.insert("u".into(), Value::Bool(true));
        }
    }
    Value::Object(m)
}

fn bytes_of(v: Option<&Value>) -> Vec<u8> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_u64().and_then(|n| u8::try_from(n).ok())).collect())
        .unwrap_or_default()
}

fn items_of(v: &Value) -> Vec<Token> {
    v.get("items").and_then(Value::as_array).map(|a| a.iter().map(token_from_json).collect()).unwrap_or_default()
}

/// Decode a synthetic token from the oracle (the shapes `tokenValue` reads: `t`, `v`, `items`).
fn token_from_json(v: &Value) -> Token {
    let t = v.get("t").and_then(Value::as_str).unwrap_or("");
    let val = v.get("v");
    let kind = match t {
        "num" => Kind::Num(val.and_then(Value::as_f64).unwrap_or(0.0)),
        "name" => Kind::Name(val.and_then(Value::as_str).unwrap_or("").to_string()),
        "str" => Kind::Str(bytes_of(val)),
        "hex" => Kind::Hex(bytes_of(val)),
        "bool" => Kind::Bool(val.and_then(Value::as_bool).unwrap_or(false)),
        "null" => Kind::Null,
        "arr" => Kind::Arr(items_of(v)),
        "dict" => Kind::Dict(items_of(v)),
        "op" => Kind::Op(val.and_then(Value::as_str).unwrap_or("").to_string()),
        "kw" => Kind::Kw(val.and_then(Value::as_str).unwrap_or("").to_string()),
        "[" => Kind::LBracket,
        "]" => Kind::RBracket,
        "<<" => Kind::LDict,
        ">>" => Kind::RDict,
        "{" => Kind::LBrace,
        "}" => Kind::RBrace,
        other => panic!("unknown token type in oracle: {other}"),
    };
    Token { kind, s: 0, e: 0, open: false }
}

#[test]
fn write_ops_round_trips_every_stream_byte_for_byte() {
    let o = oracle();
    let streams = o["streams"].as_array().expect("streams");
    assert!(streams.len() >= 20, "oracle covers the lexical table");
    for (idx, c) in streams.iter().enumerate() {
        let name = c["name"].as_str().unwrap_or("?");
        let bytes = unhex(c["hex"].as_str().unwrap_or(""));
        let parsed = parse_ops(&bytes, bytes.len());
        let where_ = format!("stream {idx} {name}");

        // byte-exact round trip: write_ops with no edits gives the input back
        let out = write_ops(&bytes, &parsed.ops, &[]).expect("valid op ranges");
        assert_eq!(out, bytes, "{where_}: round trip is not byte-exact");
        assert_eq!(hex(&out), c["rtHex"].as_str().unwrap_or(""), "{where_}: round trip hex");
        // and the written bytes parse back to the same ops with the same ranges
        let again = parse_ops(&out, out.len());
        assert_eq!(again.ops, parsed.ops, "{where_}: reparsed ops");
        assert_eq!(again.problems, parsed.problems, "{where_}: reparsed problems");

        // ops: operator, byte range, inline-image dict token kinds and data range
        let wops = c["ops"].as_array().expect("ops");
        assert_eq!(parsed.ops.len(), wops.len(), "{where_}: op count");
        for (i, (got, want)) in parsed.ops.iter().zip(wops.iter()).enumerate() {
            assert_eq!(got.op, want["op"].as_str().unwrap_or(""), "{where_}: op {i} operator");
            assert_eq!(got.s, want["s"].as_u64().unwrap_or(u64::MAX) as usize, "{where_}: op {i} s");
            assert_eq!(got.e, want["e"].as_u64().unwrap_or(u64::MAX) as usize, "{where_}: op {i} e");
            let dict_types: Vec<&str> = got.dict.iter().map(|t| t.kind.type_name()).collect();
            let want_types: Vec<&str> =
                want["dictTypes"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            assert_eq!(dict_types, want_types, "{where_}: op {i} dict token kinds");
            let want_data = match &want["data"] {
                Value::Null => None,
                d => Some((d["s"].as_u64().unwrap_or(u64::MAX) as usize, d["e"].as_u64().unwrap_or(u64::MAX) as usize)),
            };
            assert_eq!(got.data, want_data, "{where_}: op {i} data range");
        }

        // problems (damaged streams keep their bytes and report the oddity)
        let wprobs = c["problems"].as_array().expect("problems");
        assert_eq!(parsed.problems.len(), wprobs.len(), "{where_}: problem count");
        for (i, (got, want)) in parsed.problems.iter().zip(wprobs.iter()).enumerate() {
            assert_eq!(got.at as u64, want["at"].as_u64().unwrap_or(u64::MAX), "{where_}: problem {i} at");
            assert_eq!(got.what, want["what"].as_str().unwrap_or(""), "{where_}: problem {i} what");
        }

        // tokenValue for every operand, inline-image dict token and tail token, in order
        let mut toks: Vec<&Token> = Vec::new();
        for op in &parsed.ops {
            toks.extend(op.args.iter());
            toks.extend(op.dict.iter());
        }
        toks.extend(parsed.tail.iter());
        let want_vals = c["values"].as_array().expect("values");
        assert_eq!(toks.len(), want_vals.len(), "{where_}: token value count");
        for (i, (got, want)) in toks.iter().zip(want_vals.iter()).enumerate() {
            assert_same(&entry_json(got), want, &format!("{where_}: token value {i}"));
        }
    }
}

#[test]
fn write_ops_edits_match_splice() {
    let o = oracle();
    let edits_cases = o["edits"].as_array().expect("edits");
    assert!(edits_cases.len() >= 40, "oracle covers the edit cases");
    let streams = o["streams"].as_array().expect("streams");
    for (idx, c) in edits_cases.iter().enumerate() {
        let sname = c["stream"].as_str().unwrap_or("");
        let stream = streams.iter().find(|s| s["name"].as_str() == Some(sname)).expect("stream by name");
        let bytes = unhex(stream["hex"].as_str().unwrap_or(""));
        let parsed = parse_ops(&bytes, bytes.len());
        let edits: Vec<ByteEdit> = c["edits"]
            .as_array()
            .expect("edit list")
            .iter()
            .map(|e| ByteEdit {
                s: e["s"].as_u64().unwrap_or(0) as usize,
                e: e["e"].as_u64().unwrap_or(0) as usize,
                bytes: unhex(e["hex"].as_str().unwrap_or("")),
            })
            .collect();
        let where_ = format!("edit {idx} {sname} {}", c["case"].as_str().unwrap_or("?"));
        let want = unhex(c["outHex"].as_str().unwrap_or(""));
        let got = write_ops(&bytes, &parsed.ops, &edits).expect("valid edits");
        assert_eq!(hex(&got), hex(&want), "{where_}: write_ops with edits");
        assert_eq!(splice(&bytes, &edits).expect("valid edits"), want, "{where_}: splice");
    }
}

#[test]
fn write_ops_refuses_overlapping_or_out_of_range_operations() {
    let bytes = b"1 0 0 1 0 0 cm Q".to_vec();
    let parsed = parse_ops(&bytes, bytes.len());
    assert_eq!(parsed.ops.len(), 2);
    assert!(write_ops(&bytes, &parsed.ops, &[]).is_ok());

    // an op starting before the previous op ends
    let mut overlapping = parsed.ops.clone();
    overlapping[1].s = overlapping[0].e.saturating_sub(1);
    assert_eq!(write_ops(&bytes, &overlapping, &[]), Err("overlapping operations"));

    // an op past the stream
    let mut past = parsed.ops.clone();
    past[1].e = bytes.len() + 1;
    assert_eq!(write_ops(&bytes, &past, &[]), Err("overlapping operations"));

    // an op whose end is before its start
    let mut reversed = parsed.ops.clone();
    reversed[1].e = reversed[1].s.saturating_sub(1);
    assert_eq!(write_ops(&bytes, &reversed, &[]), Err("overlapping operations"));

    // empty ops write the stream unchanged; empty edits too
    assert_eq!(write_ops(&bytes, &[], &[]).expect("empty ops"), bytes);
    assert_eq!(write_ops(&bytes, &parsed.ops, &[]).expect("empty edits"), bytes);

    // splice refuses overlapping edits and edits off the end
    let a = ByteEdit { s: 0, e: 2, bytes: b"x".to_vec() };
    let b = ByteEdit { s: 1, e: 3, bytes: b"y".to_vec() };
    assert_eq!(splice(&bytes, &[a.clone(), b]), Err("overlapping edits"));
    let past = ByteEdit { s: 0, e: bytes.len() + 1, bytes: Vec::new() };
    assert_eq!(splice(&bytes, &[past]), Err("overlapping edits"));
    let backwards = ByteEdit { s: 2, e: 1, bytes: Vec::new() };
    assert_eq!(splice(&bytes, &[backwards]), Err("overlapping edits"));
}

#[test]
fn token_value_matches_the_js_on_synthetic_tokens() {
    let o = oracle();
    let cases = o["synthetic"].as_array().expect("synthetic");
    assert!(cases.len() >= 20, "synthetic token cases");
    for (i, c) in cases.iter().enumerate() {
        let tk = token_from_json(&c["token"]);
        let got = result_json(&tk);
        let want = if c.get("u").is_some() {
            let mut m = Map::new();
            m.insert("u".into(), Value::Bool(true));
            Value::Object(m)
        } else {
            let mut m = Map::new();
            m.insert("v".into(), c["v"].clone());
            Value::Object(m)
        };
        assert_same(&got, &want, &format!("synthetic token {i}"));
    }
    // JSON has no NaN or Infinity: a non-finite number is null, never a panic
    let nan = Token { kind: Kind::Num(f64::NAN), s: 0, e: 1, open: false };
    let inf = Token { kind: Kind::Num(f64::INFINITY), s: 0, e: 1, open: false };
    assert_eq!(token_value(&nan), Some(Value::Null));
    assert_eq!(token_value(&inf), Some(Value::Null));
    // a bracket token has no `v`: undefined
    let bracket = Token { kind: Kind::RBracket, s: 0, e: 1, open: false };
    assert_eq!(token_value(&bracket), None);
}

#[test]
fn num_matches_the_js() {
    let o = oracle();
    for c in o["numbers"].as_array().expect("numbers") {
        let x = match c["x"].as_str().unwrap_or("") {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            s => s.parse::<f64>().expect("oracle number parses"),
        };
        assert_eq!(num(x), c["out"].as_str().unwrap_or(""), "num({})", c["x"]);
    }
}

#[test]
fn string_token_and_ascii_match_the_js() {
    let o = oracle();
    for c in o["stringTokens"].as_array().expect("string tokens") {
        let bytes = unhex(c["hex"].as_str().unwrap_or(""));
        assert_eq!(string_token(&bytes), c["out"].as_str().unwrap_or(""), "stringToken({})", c["hex"]);
    }
    for c in o["asciiText"].as_array().expect("ascii text") {
        let s = c["s"].as_str().unwrap_or("");
        assert_eq!(hex(&ascii(s)), c["hex"].as_str().unwrap_or(""), "ascii({s:?})");
    }
    // ascii masks to Latin-1 like charCodeAt & 255
    assert_eq!(ascii("Ā"), vec![0]);
    assert_eq!(ascii("ā"), vec![1]);
    assert_eq!(ascii("ÿ"), vec![0xff]);
    // concat of nothing is empty; a single part is itself
    assert!(concat(&[]).is_empty());
    assert_eq!(concat(&[b"ab", b"cd"]), b"abcd");
}

/// An `Op` built by hand (the writer is also handed op lists from edits, not only from `parse_ops`).
fn op(op: &str, s: usize, e: usize) -> Op {
    Op { op: op.into(), args: Vec::new(), dict: Vec::new(), data: None, s, e }
}

#[test]
fn write_ops_with_hand_built_ops_and_partial_stream() {
    // `parseOps(b, end)` stops at `end`; write_ops writes the whole given bytes, not only up to `end`.
    let bytes = b"q Q trailing".to_vec();
    let parsed = parse_ops(&bytes, 3);
    assert_eq!(parsed.ops.len(), 2);
    assert_eq!(parsed.ops[1].e, 3);
    let out = write_ops(&bytes, &parsed.ops, &[]).expect("valid ranges");
    assert_eq!(out, bytes);
    // ops that end before the tail leave the tail bytes untouched
    let hand = vec![op("q", 0, 1)];
    assert_eq!(write_ops(&bytes, &hand, &[]).expect("valid range"), bytes);
    // a custom op range copies exactly those bytes
    let custom = vec![op("X", 2, 3)];
    assert_eq!(write_ops(&bytes, &custom, &[]).expect("valid range"), bytes);
}

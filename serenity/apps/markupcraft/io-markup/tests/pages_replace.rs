//! `pages.js`'s Replace pages family (0.16.0, FX.848): `replacePages`, `retarget`, `dropUnreachable`,
//! `orderReplace`, `pageFrames`, `frameOf`, `sameFrame`, against the 0.16.0 module run under node with pdf-lib
//! (`tests/data/pages-replace-oracle.json`). The expected JSON records each case's result fields and a structural
//! summary of the saved PDF read back through pdf-lib (pages, frames, sheet names, scales, annotations, labels,
//! outlines, named destinations, open action, additional actions and the object count); this crate's saved PDF is
//! read back through its own reader and summarized the same way.

use cc_io_markup::libdoc::{LibDoc, Ref};
use cc_io_markup::obj::{Dict, Obj};
use cc_io_markup::pages::{Frame, drop_unreachable, page_frames, replace_pages, retarget, same_frame};
use cc_markup::pages::order_replace;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

fn data_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn oracle() -> Value {
    let bytes = std::fs::read(data_path("pages-replace-oracle.json")).expect("oracle json");
    serde_json::from_slice(&bytes).expect("oracle json parses")
}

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

/// An oracle number, or the tagged non-finite the oracle records (`"NaN"`, `"Infinity"`, `"-Infinity"`).
fn oracle_f64(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().expect("number"),
        Value::String(s) => match s.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            other => panic!("unexpected number tag {other}"),
        },
        other => panic!("unexpected number value {other}"),
    }
}

fn frame_from(v: &Value) -> Option<Frame> {
    if v.is_null() {
        return None;
    }
    Some(Frame {
        x: v["x"].as_f64().expect("x"),
        y: v["y"].as_f64().expect("y"),
        w: v["w"].as_f64().expect("w"),
        h: v["h"].as_f64().expect("h"),
        rot: v["rot"].as_f64().expect("rot"),
        uu: v["uu"].as_f64().expect("uu"),
    })
}

fn frame_json(f: &Frame) -> Value {
    json!({ "x": f.x, "y": f.y, "w": f.w, "h": f.h, "rot": f.rot, "uu": f.uu })
}

fn getd<'a>(d: &'a Dict, k: &str) -> Option<&'a Obj> {
    d.get(k).filter(|v| !matches!(v, Obj::Null))
}

fn as_dict<'a>(doc: &'a LibDoc, v: &'a Obj) -> Option<&'a Dict> {
    match doc.lookup(v) {
        Obj::Dict(d) => Some(d),
        _ => None,
    }
}

fn as_dict_ref(doc: &LibDoc, r: Ref) -> Option<&Dict> {
    match doc.get(r) {
        Some(Obj::Dict(d)) => Some(d),
        _ => None,
    }
}

fn decode_val(doc: &LibDoc, v: Option<&Obj>) -> Value {
    match v {
        Some(v) => {
            let o = doc.lookup(v);
            if o.is_string() { o.decode_text().map(Value::String).unwrap_or(Value::Null) } else { Value::Null }
        }
        None => Value::Null,
    }
}

/// `target(v)` of the oracle summarizer: what a destination array / name resolves to.
fn target(doc: &LibDoc, pidx: &HashMap<Ref, usize>, v: Option<&Obj>) -> Value {
    let Some(v) = v else { return Value::Null };
    let o = doc.lookup(v);
    match o {
        Obj::Arr(a) => {
            let Some(first) = a.first() else { return json!("noref") };
            if let Some(r) = first.as_ref() {
                if let Some(i) = pidx.get(&r) {
                    return json!(i);
                }
                return match doc.get(r) {
                    None => json!("missing"),
                    Some(Obj::Dict(d)) if d.get("Type").and_then(Obj::as_name) == Some("Page") => json!("detached"),
                    Some(_) => json!("nonpage"),
                };
            }
            let f = doc.lookup(first);
            match f {
                Obj::Name(n) => json!(format!("named:{n}")),
                x if x.is_string() => match x.decode_text() {
                    Some(s) => json!(format!("named:{s}")),
                    None => json!("noref"),
                },
                _ => json!("noref"),
            }
        }
        Obj::Name(n) => json!(format!("named:{n}")),
        x if x.is_string() => match x.decode_text() {
            Some(s) => json!(format!("named:{s}")),
            None => json!("other"),
        },
        _ => json!("other"),
    }
}

fn dest_of(doc: &LibDoc, pidx: &HashMap<Ref, usize>, d: &Dict) -> Value {
    if let Some(dv) = getd(d, "Dest") {
        return target(doc, pidx, Some(dv));
    }
    if let Some(av) = getd(d, "A")
        && let Some(ad) = as_dict(doc, av)
        && let Some(dv) = getd(ad, "D")
    {
        return target(doc, pidx, Some(dv));
    }
    Value::Null
}

fn aa_walk(doc: &LibDoc, pidx: &HashMap<Ref, usize>, o: &Obj, out: &mut Vec<Value>) {
    match o {
        Obj::Arr(a) => {
            for x in a {
                aa_walk(doc, pidx, x, out);
            }
        }
        Obj::Dict(d) => {
            for (k, val) in &d.0 {
                if k == "D" || k == "Dest" {
                    out.push(target(doc, pidx, Some(val)));
                }
                aa_walk(doc, pidx, val, out);
            }
        }
        _ => {}
    }
}

fn aa_targets(doc: &LibDoc, pidx: &HashMap<Ref, usize>, v: &Obj) -> Vec<Value> {
    let mut out = Vec::new();
    aa_walk(doc, pidx, doc.lookup(v), &mut out);
    out
}

/// The structural summary the oracle records for a saved PDF.
fn summarize(bytes: &[u8]) -> Value {
    let doc = LibDoc::parse(bytes).expect("saved pdf parses");
    let pages = doc.pages();
    let pidx: HashMap<Ref, usize> = pages.iter().enumerate().map(|(i, &r)| (r, i)).collect();
    let mut out_pages = Vec::new();
    for &pref in &pages {
        let Some(d) = as_dict_ref(&doc, pref) else {
            out_pages.push(Value::Null);
            continue;
        };
        let fr = cc_io_markup::pages::frame_of(&doc, pref).expect("page frame");
        let sheet = decode_val(&doc, getd(d, "MarkupCraftSheet"));
        let vp = match getd(d, "VP") {
            None => Value::Null,
            Some(vpr) => {
                let vpo = doc.lookup(vpr);
                if let Obj::Arr(a) = vpo
                    && !a.is_empty()
                {
                    match as_dict(&doc, &a[0]) {
                        Some(vdd) => match getd(vdd, "Name") {
                            Some(nv) => match doc.lookup(nv) {
                                Obj::Name(n) => json!(n.clone()),
                                _ => Value::Null,
                            },
                            None => json!("present"),
                        },
                        None => json!("present"),
                    }
                } else {
                    json!("present")
                }
            }
        };
        let cal = decode_val(&doc, getd(d, "MarkupCraftCal"));
        let mut annots = Vec::new();
        let list: Option<&[Obj]> = getd(d, "Annots").and_then(|raw| match doc.lookup(raw) {
            Obj::Arr(a) => Some(a.as_slice()),
            _ => None,
        });
        if let Some(list) = list {
            for it in list {
                let Some(ad) = as_dict(&doc, it) else {
                    annots.push(json!({
                        "sub": Value::Null, "ours": false, "contents": Value::Null,
                        "p": Value::Null, "parentIdx": Value::Null, "dest": Value::Null,
                    }));
                    continue;
                };
                let sub = getd(ad, "Subtype").and_then(Obj::as_name);
                let ours = getd(ad, "MarkupCraftLink").is_some();
                let pstate = match getd(ad, "P") {
                    None => Value::Null,
                    Some(pv) => match pv.as_ref() {
                        Some(r) if r == pref => json!("this"),
                        _ => json!("other"),
                    },
                };
                let mut parent_idx = Value::Null;
                if let Some(par) = getd(ad, "Parent").and_then(Obj::as_ref) {
                    for (j, item) in list.iter().enumerate() {
                        if item.as_ref() == Some(par) {
                            parent_idx = json!(j);
                            break;
                        }
                    }
                }
                let dest = if sub == Some("Link") { dest_of(&doc, &pidx, ad) } else { Value::Null };
                annots.push(json!({
                    "sub": sub.map(|s| Value::String(s.to_string())).unwrap_or(Value::Null),
                    "ours": ours,
                    "contents": decode_val(&doc, getd(ad, "Contents")),
                    "p": pstate,
                    "parentIdx": parent_idx,
                    "dest": dest,
                }));
            }
        }
        let aa: Vec<Value> = match getd(d, "AA") {
            None => Vec::new(),
            Some(v) => aa_targets(&doc, &pidx, v),
        };
        out_pages.push(json!({
            "box": [fr.x, fr.y, fr.w, fr.h],
            "rot": fr.rot,
            "uu": fr.uu,
            "sheet": sheet,
            "vp": vp,
            "cal": cal,
            "annots": annots,
            "aa": aa,
        }));
    }
    let cat: Option<&Dict> = doc.root_ref().and_then(|r| as_dict_ref(&doc, r));
    let mut labels = Value::Null;
    if let Some(cat) = cat
        && let Some(plv) = getd(cat, "PageLabels")
        && let Some(pld) = as_dict(&doc, plv)
        && let Some(nv) = getd(pld, "Nums")
        && let Obj::Arr(na) = doc.lookup(nv)
    {
        let mut rows = Vec::new();
        let mut i = 0usize;
        while i + 1 < na.len() {
            let num = match doc.lookup(&na[i]) {
                Obj::Num(n) => json!(n),
                _ => Value::Null,
            };
            let p = match as_dict(&doc, &na[i + 1]) {
                Some(dd) => decode_val(&doc, getd(dd, "P")),
                None => Value::Null,
            };
            rows.push(json!([num, p]));
            i += 2;
        }
        labels = Value::Array(rows);
    }
    let mut outlines = Vec::new();
    if let Some(cat) = cat
        && let Some(olv) = getd(cat, "Outlines")
        && let Some(old) = as_dict(&doc, olv)
        && let Some(first) = getd(old, "First")
    {
        let mut stack: VecDeque<Obj> = VecDeque::new();
        stack.push_back(first.clone());
        let mut seen: HashSet<Ref> = HashSet::new();
        while let Some(cur) = stack.pop_front() {
            let Some(r) = cur.as_ref() else { continue };
            if !seen.insert(r) {
                continue;
            }
            let Some(d) = as_dict_ref(&doc, r) else { continue };
            outlines.push(json!({
                "title": decode_val(&doc, getd(d, "Title")),
                "dest": dest_of(&doc, &pidx, d),
            }));
            if let Some(nx) = getd(d, "Next") {
                stack.push_back(nx.clone());
            }
            if let Some(ch) = getd(d, "First") {
                stack.push_front(ch.clone());
            }
        }
    }
    let mut names_out = Vec::new();
    if let Some(cat) = cat
        && let Some(nv) = getd(cat, "Names")
        && let Some(names) = as_dict(&doc, nv)
        && let Some(dv) = getd(names, "Dests")
        && let Some(dnodes) = as_dict(&doc, dv)
        && let Some(arr) = getd(dnodes, "Names")
        && let Obj::Arr(a2) = doc.lookup(arr)
    {
        let mut i = 0usize;
        while i + 1 < a2.len() {
            names_out.push(json!([decode_val(&doc, Some(&a2[i])), target(&doc, &pidx, Some(&a2[i + 1]))]));
            i += 2;
        }
    }
    let mut dests_out: Vec<(String, Value)> = Vec::new();
    if let Some(cat) = cat
        && let Some(dv) = getd(cat, "Dests")
        && let Some(destsd) = as_dict(&doc, dv)
    {
        for (k, v) in &destsd.0 {
            dests_out.push((k.clone(), target(&doc, &pidx, Some(v))));
        }
    }
    dests_out.sort_by(|a, b| a.0.cmp(&b.0));
    let dests_json: Vec<Value> = dests_out.iter().map(|(k, v)| json!([k, v])).collect();
    let open = cat.and_then(|c| getd(c, "OpenAction")).map(|v| target(&doc, &pidx, Some(v))).unwrap_or(Value::Null);
    let aa: Vec<Value> = cat.and_then(|c| getd(c, "AA")).map(|v| aa_targets(&doc, &pidx, v)).unwrap_or_default();
    json!({
        "pages": out_pages,
        "labels": labels,
        "outlines": outlines,
        "names": names_out,
        "dests": dests_json,
        "open": open,
        "aa": aa,
        "objectCount": doc.objects.len(),
    })
}

#[test]
fn order_replace_cases_match_the_0_16_oracle() {
    let o = oracle();
    let cases = o["orderReplace"].as_array().expect("orderReplace cases");
    assert!(!cases.is_empty());
    for c in cases {
        let n = c["n"].as_f64().expect("n");
        let at = c["at"].as_f64().expect("at");
        let count = c["count"].as_f64().expect("count");
        let added = c["added"].as_f64().expect("added");
        let got: Vec<Value> = order_replace(n, at, count, added)
            .into_iter()
            .map(|v| match v {
                Some(i) => json!(i),
                None => Value::Null,
            })
            .collect();
        assert_json_eq(&Value::Array(got), &c["out"], &format!("orderReplace({n}, {at}, {count}, {added})"));
    }
}

#[test]
fn page_frames_and_same_frame_match_the_0_16_oracle() {
    let o = oracle();
    let frames = o["frames"].as_object().expect("frames");
    assert!(!frames.is_empty());
    for (name, want) in frames {
        let bytes = std::fs::read(data_path(name)).expect("fixture");
        let got = page_frames(&bytes).expect("page_frames");
        let got_json: Vec<Value> = got.iter().map(frame_json).collect();
        assert_json_eq(&Value::Array(got_json), want, name);
    }
    let cases = o["sameFrame"].as_array().expect("sameFrame cases");
    assert!(!cases.is_empty());
    for (i, c) in cases.iter().enumerate() {
        let a = frame_from(&c["a"]);
        let b = frame_from(&c["b"]);
        let tol = if c["tol"].is_null() { 0.5 } else { c["tol"].as_f64().expect("tol") };
        let got = same_frame(a.as_ref(), b.as_ref(), tol);
        assert_eq!(got, c["out"].as_bool().expect("out"), "sameFrame case {i}");
    }
}

#[test]
fn replace_pages_cases_match_the_0_16_oracle() {
    let o = oracle();
    let cases = o["replace"].as_array().expect("replace cases");
    assert!(!cases.is_empty());
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let base = std::fs::read(data_path(c["base"].as_str().expect("base"))).expect("base fixture");
        let src = std::fs::read(data_path(c["src"].as_str().expect("src"))).expect("src fixture");
        let at = oracle_f64(&c["at"]);
        let count = oracle_f64(&c["count"]);
        let indices: Option<Vec<f64>> = c["indices"].as_array().map(|a| a.iter().map(|x| x.as_f64().expect("index")).collect());
        let labels: Option<Vec<String>> =
            c["labels"].as_array().map(|a| a.iter().map(|x| x.as_str().expect("label").to_string()).collect());
        let keep = c["keepMarkups"].as_bool().expect("keepMarkups");
        let got = replace_pages(&base, &src, at, indices.as_deref(), labels.as_deref(), keep, count);
        if let Some(err) = c.get("error").and_then(Value::as_str) {
            match got {
                Err(e) => assert_eq!(e, err, "{name}: error text"),
                Ok(_) => panic!("{name}: expected error {err}"),
            }
            continue;
        }
        let r = got.unwrap_or_else(|e| panic!("{name}: {e}"));
        let want = &c["result"];
        assert_eq!(r.count, want["count"].as_u64().expect("count") as usize, "{name}: count");
        assert_eq!(r.kept, want["kept"].as_u64().expect("kept") as usize, "{name}: kept");
        assert_eq!(r.same_frame, want["sameFrame"].as_bool().expect("sameFrame"), "{name}: sameFrame");
        assert_eq!(r.freed, want["freed"].as_u64().expect("freed") as usize, "{name}: freed");
        let got_summary = summarize(&r.bytes);
        assert_json_eq(&got_summary, &c["summary"], name);
    }
}

#[test]
fn retarget_and_drop_unreachable_on_a_clean_file() {
    let bytes = std::fs::read(data_path("pages-replace-base.pdf")).expect("base fixture");
    let mut doc = LibDoc::parse(&bytes).expect("base parses");
    let before = doc.objects.len();
    assert_eq!(drop_unreachable(&mut doc), 0, "a clean file has nothing unreachable");
    assert_eq!(doc.objects.len(), before, "nothing dropped");
    let pages = doc.pages();
    // outline Chapter 1, name d0, catalog Dests old0, OpenAction, catalog AA, page 1 AA, page 0's ours-link,
    // page 1's link to page 0: eight destination arrays point at page 0.
    assert_eq!(retarget(&mut doc, pages[0], pages[3]), 8, "every destination to page 0 is rewritten");
    let after = doc.save();
    let reparsed = LibDoc::parse(&after).expect("rewritten file parses");
    let p3 = reparsed.pages()[3];
    let root = reparsed.root_ref().expect("catalog");
    let cat = as_dict_ref(&reparsed, root).expect("catalog dict");
    let open = getd(cat, "OpenAction").expect("OpenAction");
    assert_eq!(target(&reparsed, &HashMap::new(), Some(open)), json!("detached"), "OpenAction now names page 3");
    let mut pidx = HashMap::new();
    pidx.insert(p3, 3usize);
    assert_eq!(target(&reparsed, &pidx, Some(open)), json!(3), "OpenAction names page 3");
}

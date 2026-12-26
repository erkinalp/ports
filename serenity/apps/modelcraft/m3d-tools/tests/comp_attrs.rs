//! JS-oracle tests for `cc_m3d_tools::comp_attrs` (comp-attrs.js at tag modelcraft-v0.16.0, run under Node v26):
//! `cleanAttrs` / `cleanValues` / `attrNameProblem`, the evaluator (`value`, `number`, `length`, `truth`, `paint`;
//! own values, model variables, ternary, comparisons, limits, every refusal), `lengthText` / `ownText`,
//! `buildParam` (the rule set: pos/size/copies/spacing/hidden/material, placement fields, own geometry, errors),
//! `rebuildCopies` (kept values, changed and removed tables), `sizeValues`, `originOf` / `hasAttrs`,
//! `scaleByAttrs` (uniform/axis scales, rotated instances, copies with values, refusals and errors) and the model's
//! save/load of `def.attrs` and `dyn.values`. Expected values are the Node output
//! (`data/comp_attrs_oracle.json`).

use std::collections::HashMap;
use std::sync::OnceLock;

use cc_m3d::attrs::{Attrs, attrs_to_value, clean_attrs, clean_values, values_to_value};
use cc_m3d::def::{Def, GroupMods, Rule, f_add, v_add};
use cc_m3d::file::def_value;
use cc_m3d::model::{Model, place};
use cc_m3d::omap::OMap;
use cc_m3d::ops::Sel;
use cc_m3d::variables::Variable;
use cc_m3d::vec::{M4, P3};
use cc_m3d_tools::comp_attrs::*;
use serde_json::{Value, json};

const ORACLE: &str = include_str!("data/comp_attrs_oracle.json");

fn oracle() -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(ORACLE).expect("oracle json"))
}

fn close(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs()))
}

/// JSON equality with a number tolerance and object keys in any order; extra or missing keys fail.
fn same_json(got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Null, Value::Null) => {}
        (Value::Bool(a), Value::Bool(b)) => assert_eq!(a, b, "{path}: bool"),
        (Value::String(a), Value::String(b)) => assert_eq!(a, b, "{path}: string"),
        (Value::Number(a), Value::Number(b)) => {
            assert!(close(a.as_f64().expect("a"), b.as_f64().expect("b")), "{path}: {a} vs {b}")
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: array length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                same_json(x, y, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: object keys");
            for (k, y) in b {
                let x = a.get(k).unwrap_or_else(|| panic!("{path}: missing key {k}"));
                same_json(x, y, &format!("{path}.{k}"));
            }
        }
        _ => panic!("{path}: kind mismatch {got} vs {want}"),
    }
}

fn omap_of(v: &Value) -> OMap<String, String> {
    let mut out = OMap::new();
    for (k, x) in v.as_object().expect("object") {
        out.set(k.clone(), x.as_str().expect("string value").to_string());
    }
    out
}

fn attrs_json(a: &Option<Attrs>) -> Value {
    a.as_ref().map_or(Value::Null, attrs_to_value)
}

fn values_json(v: &Option<OMap<String, String>>) -> Value {
    v.as_ref().map_or(Value::Null, values_to_value)
}

fn attr_value_json(v: &AttrValue) -> Value {
    match v {
        AttrValue::Length(x) => json!({"kind": "length", "value": x}),
        AttrValue::Number(x) => json!({"kind": "number", "value": x}),
        AttrValue::Choice(w) => json!({"kind": "choice", "word": w}),
    }
}

const T: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

fn tmat(x: f64, y: f64, z: f64) -> M4 {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
}

fn rot_z(a: f64, t: P3) -> M4 {
    let (c, s) = (a.cos(), a.sin());
    [c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, t[0], t[1], t[2], 1.0]
}

struct Fixture {
    model: Model,
    src: String,
}

fn box_def(model: &mut Model, name: &str, sx: f64, sy: f64, sz: f64) -> String {
    let id = model.new_def("group", Some(name));
    let pts = [[0.0, 0.0, 0.0], [sx, 0.0, 0.0], [sx, sy, 0.0], [0.0, sy, 0.0], [0.0, 0.0, sz], [sx, 0.0, sz], [sx, sy, sz], [0.0, sy, sz]];
    let v: Vec<f64> = {
        let d = model.def_mut(&id).expect("def");
        pts.iter().map(|p| v_add(d, *p)).collect()
    };
    let faces = [
        vec![v[0], v[3], v[2], v[1]],
        vec![v[4], v[5], v[6], v[7]],
        vec![v[0], v[1], v[5], v[4]],
        vec![v[1], v[2], v[6], v[5]],
        vec![v[2], v[3], v[7], v[6]],
        vec![v[3], v[0], v[4], v[7]],
    ];
    let d = model.def_mut(&id).expect("def");
    for f in faces {
        f_add(d, vec![f], None, None, false);
    }
    id
}

#[allow(clippy::too_many_arguments)]
fn part_fields(
    model: &mut Model,
    src: &str,
    iid: f64,
    name: &str,
    color: Option<&str>,
    hidden: bool,
    tag: Option<&str>,
    rule: Option<Rule>,
) {
    let d = model.def_mut(src).expect("src");
    let inst = d.insts.get_mut(iid).expect("inst");
    inst.name = Some(name.to_string());
    inst.color = color.map(str::to_string);
    inst.hidden = hidden;
    inst.tag = tag.map(str::to_string);
    inst.rule = rule;
}

fn parts_fixture() -> Fixture {
    let mut model = Model::new();
    model.units = "m".into();
    model.variables = vec![
        Variable { name: "span".into(), text: "4".into() },
        Variable { name: "k".into(), text: "2".into() },
        Variable { name: "zero".into(), text: "0".into() },
    ];
    let src = model.new_def("component", Some("Parts"));
    let leg = box_def(&mut model, "Leg", 0.1, 0.2, 0.3);
    let i1 = place(model.def_mut(&src).expect("src"), &leg, &T);
    part_fields(&mut model, &src, i1, "legA", Some("#112233"), false, Some("T1"), None);
    let slab = box_def(&mut model, "Slab", 0.2, 0.1, 0.1);
    let i2 = place(model.def_mut(&src).expect("src"), &slab, &tmat(0.4, 0.05, 0.0));
    part_fields(
        &mut model,
        &src,
        i2,
        "slab",
        None,
        false,
        None,
        Some(Rule { x: Some("end".into()), y: Some("move".into()), z: Some("stretch".into()), ..Rule::default() }),
    );
    let post = box_def(&mut model, "Post", 0.05, 0.05, 0.05);
    let i3 = place(model.def_mut(&src).expect("src"), &post, &tmat(0.3, 0.3, 0.1));
    part_fields(&mut model, &src, i3, "post", None, true, None, Some(Rule { z: Some("end".into()), sx: Some(0.1), ..Rule::default() }));
    let bar = box_def(&mut model, "Bar", 0.15, 0.02, 0.02);
    let i4 = place(model.def_mut(&src).expect("src"), &bar, &rot_z(std::f64::consts::FRAC_PI_2, [0.2, 0.1, 0.02]));
    part_fields(
        &mut model,
        &src,
        i4,
        "bar",
        Some("#abcdef"),
        false,
        None,
        Some(Rule { x: Some("repeat".into()), sx: Some(0.2), ..Rule::default() }),
    );
    let tri: Vec<f64> = {
        let d = model.def_mut(&src).expect("src");
        [[0.0, 0.0, 0.0], [0.05, 0.0, 0.0], [0.0, 0.05, 0.0]].iter().map(|p| v_add(d, *p)).collect()
    };
    f_add(model.def_mut(&src).expect("src"), vec![tri], None, None, false);
    Fixture { model, src }
}

fn scale_fixture() -> Fixture {
    let mut model = Model::new();
    model.units = "m".into();
    let src = model.new_def("component", Some("Kit"));
    let body = box_def(&mut model, "Body", 0.2, 0.3, 0.4);
    let i1 = place(model.def_mut(&src).expect("src"), &body, &T);
    part_fields(&mut model, &src, i1, "body", None, false, None, None);
    Fixture { model, src }
}

fn set_attrs(f: &mut Fixture, raw: &Value) {
    let at = clean_attrs(Some(raw));
    f.model.def_mut(&f.src).expect("src").attrs = at;
}

fn fill_attrs() -> Value {
    oracle()["fill"].as_array().expect("fill")[0]["attrs"].clone()
}

#[test]
fn constants_match() {
    let o = oracle();
    let c = &o["constants"];
    assert_eq!(c["AXES"], json!(AXES));
    assert_eq!(c["KINDS"], json!(KINDS));
    assert_eq!(c["PROPS"], json!(PROPS));
    assert_eq!(c["NEEDS_AXIS"], json!(NEEDS_AXIS));
    assert_eq!(c["MAX_ATTRS"], json!(MAX_ATTRS));
    assert_eq!(c["MAX_RULES"], json!(MAX_RULES));
    assert_eq!(c["MAX_COPIES"], json!(MAX_COPIES));
}

#[test]
fn clean_attrs_matches_oracle() {
    let cases = oracle()["cleanAttrs"].as_array().expect("cleanAttrs");
    assert!(cases.len() >= 25);
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let raw = c.get("raw").unwrap_or(&Value::Null);
        let got = clean_attrs(Some(raw));
        same_json(&attrs_json(&got), &c["result"], name);
    }
}

#[test]
fn clean_values_matches_oracle() {
    let cases = oracle()["cleanValues"].as_array().expect("cleanValues");
    assert!(cases.len() >= 8);
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let raw = c.get("raw").unwrap_or(&Value::Null);
        let got = clean_values(Some(raw));
        same_json(&values_json(&got), &c["result"], name);
    }
}

#[test]
fn attr_name_problem_matches_oracle() {
    for c in oracle()["attrNameProblem"].as_array().expect("attrNameProblem") {
        let name = c["name"].as_str().expect("name");
        let got = attr_name_problem(name);
        let want = &c["problem"];
        match (&got, want) {
            (None, Value::Null) => {}
            (Some(g), Value::String(w)) => assert_eq!(g, w, "attrNameProblem({name:?})"),
            _ => panic!("attrNameProblem({name:?}): {got:?} vs {want}"),
        }
    }
}

#[test]
fn length_text_matches_oracle() {
    for c in oracle()["lengthText"].as_array().expect("lengthText") {
        let v = c["v"].as_f64().expect("v");
        let units = c["units"].as_str().expect("units");
        assert_eq!(length_text(v, units), c["result"].as_str().expect("result"), "lengthText({v}, {units})");
    }
}

#[test]
fn own_text_matches_oracle() {
    for c in oracle()["ownText"].as_array().expect("ownText") {
        let kind = c["kind"].as_str().expect("kind");
        let units = c["units"].as_str().expect("units");
        let text = c["text"].as_str().expect("text");
        assert_eq!(own_text(kind, text, units), c["result"].as_str().expect("result"), "ownText({kind}, {text:?}, {units})");
    }
}

#[test]
fn evaluator_matches_oracle() {
    let cases = oracle()["evaluator"].as_array().expect("evaluator");
    assert!(cases.len() >= 13);
    let mut ok = 0usize;
    let mut refused = 0usize;
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let mut f = parts_fixture();
        if let Some(u) = c["units"].as_str() {
            f.model.units = u.to_string();
        }
        if let Some(vars) = c["vars"].as_array() {
            f.model.variables = vars
                .iter()
                .map(|v| Variable {
                    name: v["name"].as_str().expect("name").to_string(),
                    text: v["text"].as_str().expect("text").to_string(),
                })
                .collect();
        }
        set_attrs(&mut f, &c["attrs"]);
        let values = c["values"].as_object().map(|_| omap_of(&c["values"]));
        for ex in c["exprs"].as_array().expect("exprs") {
            let op = ex["op"].as_str().expect("op");
            let arg = ex["arg"].as_str().expect("arg");
            let where_ = ex["where"].as_str().unwrap_or("x");
            let out: cc_m3d::Res<Value> = (|| {
                let src = f.model.def(&f.src).ok_or(cc_m3d::Error::Type)?.clone();
                let mut e = evaluator(&f.model, &src, values.as_ref());
                Ok(match op {
                    "value" => attr_value_json(&e.value(arg)?),
                    "number" => json!(e.number(arg, where_)?),
                    "length" => json!(e.length(arg, where_)?),
                    "truth" => json!(e.truth(arg, where_)?),
                    "paint" => json!(e.paint(arg, where_)?),
                    _ => return Err(cc_m3d::Error::Type),
                })
            })();
            let want_ok = ex["ok"].as_bool().expect("ok");
            match (out, want_ok) {
                (Ok(got), true) => {
                    same_json(&got, &ex["result"], &format!("{name}/{arg}"));
                    ok += 1;
                }
                (Err(e), false) => {
                    if ex["errorName"].as_str() == Some("TypeError") {
                        // a V8 TypeError in the JS: the port's Error::Type (compared by kind)
                        assert_eq!(e.to_string(), "$TypeError", "{name}/{arg}");
                    } else {
                        assert_eq!(e.to_string(), ex["error"].as_str().expect("error"), "{name}/{arg}");
                    }
                    refused += 1;
                }
                (Ok(g), false) => panic!("{name}/{arg}: expected error {}, got {g}", ex["error"]),
                (Err(e), true) => panic!("{name}/{arg}: expected ok, got error {e}"),
            }
        }
    }
    assert!(ok >= 100 && refused >= 40, "ok {ok}, refused {refused}");
}

#[test]
fn fill_matches_oracle() {
    let cases = oracle()["fill"].as_array().expect("fill");
    assert!(cases.len() >= 15);
    let fill_attrs = fill_attrs();
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let mut f = if name == "empty_component" { scale_fixture() } else { parts_fixture() };
        if name == "empty_component" {
            f.model.def_mut(&f.src).expect("src").insts.clear();
        }
        if let Some(st) = c["starter"].as_str() {
            f.model.def_mut(&f.src).expect("src").starter = Some(st.to_string());
        }
        set_attrs(&mut f, &c["attrs"]);
        let values = c["values"].as_object().map(|_| omap_of(&c["values"]));
        let name_base = c["nameBase"].as_str().expect("nameBase");
        let src_id = f.src.clone();
        let res: cc_m3d::Res<String> = f.model.change("attrs", |m| {
            let sd = m.def(&src_id).ok_or(cc_m3d::Error::Type)?.clone();
            let uname = m.unique_name(name_base);
            build_param(m, &sd, values.as_ref(), &uname)
        });
        if c["ok"].as_bool().expect("ok") {
            let id = res.unwrap_or_else(|e| panic!("{name}: {e}"));
            let got = def_value(f.model.def(&id).expect("built"));
            same_json(&got, &c["result"]["def"], name);
            assert_eq!(f.model.defs.len() as f64, c["result"]["defs"].as_f64().expect("defs"), "{name}: defs");
            assert_eq!(f.model.next_id, c["result"]["nextId"].as_f64().expect("nextId"), "{name}: nextId");
        } else {
            let e = res.expect_err(&format!("{name}: expected an error"));
            assert_eq!(e.to_string(), c["error"].as_str().expect("error"), "{name}: message");
        }
    }
    {
        let mut f = parts_fixture();
        set_attrs(&mut f, &fill_attrs);
        f.model.def_mut(&f.src).expect("src").mods = Some(GroupMods { src: "d2".into(), ops: Vec::new() });
        let sd = f.model.def(&f.src).expect("src").clone();
        let e = build_param(&mut f.model, &sd, None, "Parts").expect_err("stacked");
        assert_eq!(e.to_string(), oracle()["buildParamStacked"]["error"].as_str().expect("error"));
    }
}

#[test]
fn rebuild_copies_matches_oracle() {
    for c in oracle()["rebuildCopies"].as_array().expect("rebuildCopies") {
        let name = c["name"].as_str().expect("name");
        let mut f = parts_fixture();
        set_attrs(&mut f, &c["attrs"]);
        let copies: Vec<Option<OMap<String, String>>> =
            c["copies"].as_array().expect("copies").iter().map(|v| if v.is_null() { None } else { Some(omap_of(v)) }).collect();
        let src_id = f.src.clone();
        let mut copy_ids: Vec<String> = Vec::new();
        f.model
            .change("setup", |m| {
                let sd = m.def(&src_id).ok_or(cc_m3d::Error::Type)?.clone();
                for v in &copies {
                    let nm = m.unique_name("Parts");
                    copy_ids.push(build_param(m, &sd, v.as_ref(), &nm)?);
                }
                Ok(())
            })
            .expect("setup");
        let remove = c["removeAttrs"].as_bool() == Some(true);
        let new_attrs = if remove {
            Some(None)
        } else if !c["newAttrs"].is_null() {
            Some(clean_attrs(Some(&c["newAttrs"])))
        } else {
            None
        };
        let mut count = 0usize;
        let res: cc_m3d::Res<()> = f.model.change("rebuild", |m| {
            if remove {
                if let Some(d) = m.def_mut(&src_id) {
                    d.attrs = None;
                }
            } else if let Some(at) = &new_attrs
                && let Some(d) = m.def_mut(&src_id)
            {
                d.attrs = at.clone();
            }
            count = rebuild_copies(m, &src_id)?;
            Ok(())
        });
        if !c["ok"].as_bool().expect("ok") {
            let e = res.expect_err(&format!("{name}: expected an error"));
            assert_eq!(e.to_string(), c["error"].as_str().expect("error"), "{name}: message");
            continue;
        }
        res.expect("rebuild");
        let want = &c["result"];
        assert_eq!(count as f64, want["count"].as_f64().expect("count"), "{name}: count");
        let want_copies = want["copies"].as_array().expect("copies");
        assert_eq!(copy_ids.len(), want_copies.len(), "{name}: copy count");
        for (i, id) in copy_ids.iter().enumerate() {
            let got = def_value(f.model.def(id).expect("copy"));
            same_json(&got, &want_copies[i], &format!("{name}.copies[{i}]"));
        }
        same_json(&attrs_json(&f.model.def(&src_id).expect("src").attrs.clone()), &want["srcAttrs"], &format!("{name}.srcAttrs"));
    }
}

#[test]
fn size_values_matches_oracle() {
    for c in oracle()["sizeValues"].as_array().expect("sizeValues") {
        let name = c["name"].as_str().expect("name");
        let mut f = parts_fixture();
        if let Some(u) = c["units"].as_str() {
            f.model.units = u.to_string();
        }
        set_attrs(&mut f, &c["attrs"]);
        let copy_values = c["copyValues"].as_object().map(|_| omap_of(&c["copyValues"]));
        let sz = c["size"].as_array().expect("size");
        let size = [sz[0].as_f64().expect("x"), sz[1].as_f64().expect("y"), sz[2].as_f64().expect("z")];
        let src_id = f.src.clone();
        let out: cc_m3d::Res<OMap<String, String>> = (|| {
            let src = f.model.def(&src_id).ok_or(cc_m3d::Error::Type)?.clone();
            let def = match &copy_values {
                None => None,
                Some(v) => {
                    let id = f.model.change("copy", |m| {
                        let sd = m.def(&src_id).ok_or(cc_m3d::Error::Type)?.clone();
                        let nm = m.unique_name("Parts");
                        build_param(m, &sd, Some(v), &nm)
                    })?;
                    Some(f.model.def(&id).ok_or(cc_m3d::Error::Type)?.clone())
                }
            };
            size_values(&f.model, &src, size, def.as_ref())
        })();
        if c["ok"].as_bool().expect("ok") {
            same_json(&values_to_value(&out.expect("values")), &c["result"], name);
        } else {
            assert_eq!(out.expect_err("error").to_string(), c["error"].as_str().expect("error"), "{name}");
        }
    }
}

#[test]
fn origin_matches_oracle() {
    let o = oracle();
    let mut f = parts_fixture();
    set_attrs(&mut f, &json!({"list":[{"name":"W","kind":"length","text":"1","axis":"x"}],"rules":[]}));
    let src_id = f.src.clone();
    let mut copy_id = String::new();
    f.model
        .change("copy", |m| {
            let sd = m.def(&src_id).ok_or(cc_m3d::Error::Type)?.clone();
            let mut values = OMap::new();
            values.set("W".into(), "1.5".into());
            copy_id = build_param(m, &sd, Some(&values), &m.unique_name("Parts"))?;
            Ok(())
        })
        .expect("copy");
    let src = f.model.def(&src_id).expect("src").clone();
    let copy = f.model.def(&copy_id).expect("copy").clone();
    let with = json!({
        "src": origin_of(&f.model, &src).id,
        "hasSrc": has_attrs(&f.model, &src),
        "copy": origin_of(&f.model, &copy).id,
        "hasCopy": has_attrs(&f.model, &copy),
    });
    same_json(&with, &o["origin"]["withAttrs"], "origin.withAttrs");
    let mut missing = copy.clone();
    if let Some(dy) = missing.dyn_.as_mut() {
        dy.src = "d999".into();
    }
    let miss = json!({"originMissing": origin_of(&f.model, &missing).id, "hasMissing": has_attrs(&f.model, &missing)});
    same_json(&miss, &o["origin"]["missingSrc"], "origin.missingSrc");
    let g = parts_fixture();
    let gsrc = g.model.def(&g.src).expect("src");
    let none = json!({"noAttrsOrigin": origin_of(&g.model, gsrc).id, "hasNoAttrs": has_attrs(&g.model, gsrc)});
    same_json(&none, &o["origin"]["noAttrs"], "origin.noAttrs");
}

fn m4_of(v: &Value) -> M4 {
    let a = v.as_array().expect("matrix");
    let mut m = [0.0f64; 16];
    for (i, x) in a.iter().take(16).enumerate() {
        m[i] = x.as_f64().expect("number");
    }
    m
}

#[test]
fn scale_by_attrs_matches_oracle() {
    for c in oracle()["scaleByAttrs"].as_array().expect("scaleByAttrs") {
        let name = c["name"].as_str().expect("name");
        let mut f = scale_fixture();
        if !c["attrs"].is_null() {
            set_attrs(&mut f, &c["attrs"]);
        }
        let src_id = f.src.clone();
        let mut target = src_id.clone();
        if c["mode"].as_str() == Some("copy") {
            let values = c["values"].as_object().map(|_| omap_of(&c["values"]));
            target = f
                .model
                .change("copy", |m| {
                    let sd = m.def(&src_id).ok_or(cc_m3d::Error::Type)?.clone();
                    let nm = m.unique_name("Kit");
                    build_param(m, &sd, values.as_ref(), &nm)
                })
                .expect("copy");
        }
        let ctx = f.model.new_def("group", Some("Ctx"));
        let empty = c["emptyCtx"].as_bool() == Some(true);
        let iid = if empty { 1.0 } else { place(f.model.def_mut(&ctx).expect("ctx"), &target, &m4_of(&c["m"])) };
        let sel: Vec<Sel> = c["sel"]
            .as_array()
            .expect("sel")
            .iter()
            .map(|s| Sel::new(s["t"].as_str().expect("t"), s["id"].as_f64().expect("id")))
            .collect();
        let m4 = m4_of(&c["m4"]);
        let ctx_id = ctx.clone();
        let res: cc_m3d::Res<bool> = f.model.change("scale", |m| scale_by_attrs(m, &ctx_id, &sel, &m4));
        let it = |m: &Model| -> Option<String> { m.def(&ctx).and_then(|d| d.insts.get(iid)).map(|i| i.def.clone()) };
        if c["ok"].as_bool().expect("ok") {
            let want = &c["result"];
            let ret = res.unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(json!(ret), want["ret"], "{name}: ret");
            same_json(&def_value(f.model.def(&ctx).expect("ctx")), &want["ctx"], &format!("{name}.ctx"));
            match it(&f.model) {
                Some(did) => same_json(&def_value(f.model.def(&did).expect("def")), &want["targetDef"], &format!("{name}.targetDef")),
                None => assert!(want["targetDef"].is_null(), "{name}: targetDef expected null"),
            }
            assert_eq!(f.model.defs.len() as f64, want["defs"].as_f64().expect("defs"), "{name}: defs");
            assert_eq!(f.model.next_id, want["nextId"].as_f64().expect("nextId"), "{name}: nextId");
        } else {
            let e = res.expect_err(&format!("{name}: expected an error"));
            assert_eq!(e.to_string(), c["error"].as_str().expect("error"), "{name}: message");
            same_json(&def_value(f.model.def(&ctx).expect("ctx")), &c["ctxAfter"], &format!("{name}.ctxAfter"));
            assert_eq!(f.model.defs.len() as f64, c["defsAfter"].as_f64().expect("defsAfter"), "{name}: defsAfter");
        }
    }
}

#[test]
fn round_trip_matches_oracle() {
    let o = oracle();
    let rt = o["roundTrip"].as_array().expect("roundTrip");
    let fill_attrs = fill_attrs();
    let mut f = parts_fixture();
    set_attrs(&mut f, &fill_attrs);
    let src_id = f.src.clone();
    let mut copy_id = String::new();
    f.model
        .change("copy", |m| {
            let sd = m.def(&src_id).ok_or(cc_m3d::Error::Type)?.clone();
            let mut values = OMap::new();
            values.set("W".into(), "1.5".into());
            values.set("mode".into(), "left".into());
            copy_id = build_param(m, &sd, Some(&values), &m.unique_name("Parts"))?;
            Ok(())
        })
        .expect("copy");
    let text = f.model.to_json_string(false);
    let j: Value = serde_json::from_str(&text).expect("json");
    let mut m2 = Model::new();
    m2.load(&j, false).expect("load");
    same_json(&def_value(m2.def(&src_id).expect("src")), &rt[0]["srcDef"], "roundTrip.load_saved.srcDef");
    same_json(&def_value(m2.def(&copy_id).expect("copy")), &rt[0]["copyDef"], "roundTrip.load_saved.copyDef");
    same_json(&attrs_json(&m2.def(&src_id).expect("src").attrs.clone()), &rt[0]["srcAttrs"], "roundTrip.load_saved.srcAttrs");
    same_json(&def_value(m2.def(&copy_id).expect("copy"))["dyn"], &rt[0]["copyDyn"], "roundTrip.load_saved.copyDyn");
    let mut j2 = j.clone();
    let malformed_attrs = json!({
        "list": [
            {"name": "W", "kind": "length", "text": "= 5", "label": "Width", "min": "=0.1", "max": " 9 ", "axis": "x"},
            {"name": "w", "kind": "number", "text": "2"},
            {"name": "2a", "kind": "length", "text": "1"},
            {"name": "mm", "kind": "number", "text": "3"},
            {"name": "M", "kind": "choice", "text": " a ", "choices": [" a ", "b", "", 5, "x"], "min": "1", "axis": "y"},
            {"name": "X", "kind": "length", "text": "1", "axis": "x"},
            {"name": "Y", "kind": "length", "text": 7, "axis": "y"}
        ],
        "rules": [
            {"part": 1, "prop": "pos", "axis": "x", "text": "=W"},
            {"part": 1, "prop": "size", "axis": "x", "text": "1"},
            {"part": 1, "prop": "pos", "text": "2"},
            {"part": 2.5, "prop": "hidden", "text": "yes"},
            {"part": 2, "prop": "hidden", "text": " no "},
            {"part": 3, "prop": "material", "text": "#AABBCC", "axis": "x"},
            {"part": 4, "prop": "spacing", "axis": "z", "text": " = 0.2 "}
        ],
        "units": "mm"
    });
    let malformed_values =
        json!({"W": " =2 ", "n": 5, "": "x", "2a": "y", "mode": " left ", "bad": "a\u{0}\u{1}b", "long": "x".repeat(700)});
    if let Some(arr) = j2.get_mut("defs").and_then(Value::as_array_mut) {
        for d in arr.iter_mut() {
            if d.get("id").and_then(Value::as_str) == Some(src_id.as_str()) {
                d["attrs"] = malformed_attrs.clone();
            }
            if d.get("id").and_then(Value::as_str) == Some(copy_id.as_str()) {
                d["dyn"]["values"] = malformed_values.clone();
            }
        }
    }
    let mut m3 = Model::new();
    m3.load(&j2, false).expect("load malformed");
    same_json(&def_value(m3.def(&src_id).expect("src")), &rt[1]["srcDef"], "roundTrip.malformed.srcDef");
    same_json(&def_value(m3.def(&copy_id).expect("copy")), &rt[1]["copyDef"], "roundTrip.malformed.copyDef");
    same_json(&attrs_json(&m3.def(&src_id).expect("src").attrs.clone()), &rt[1]["srcAttrs"], "roundTrip.malformed.srcAttrs");
    same_json(&def_value(m3.def(&copy_id).expect("copy"))["dyn"], &rt[1]["copyDyn"], "roundTrip.malformed.copyDyn");
    let mut j3 = j.clone();
    let only = json!({
        "list": [{"name": "2a", "kind": "length", "text": "1"}, {"name": "A", "kind": "length", "text": "1"}, {"name": "a", "kind": "length", "text": "2"}],
        "rules": [{"part": 0, "prop": "pos", "axis": "x", "text": "1"}]
    });
    if let Some(arr) = j3.get_mut("defs").and_then(Value::as_array_mut) {
        for d in arr.iter_mut() {
            if d.get("id").and_then(Value::as_str) == Some(src_id.as_str()) {
                d["attrs"] = only.clone();
            }
        }
    }
    let mut m4 = Model::new();
    m4.load(&j3, false).expect("load only-dupes");
    same_json(&attrs_json(&m4.def(&src_id).expect("src").attrs.clone()), &rt[2]["srcAttrs"], "roundTrip.only_dupes.srcAttrs");
}

#[test]
fn dyn_values_order_and_snapshot_equality() {
    let mut a = OMap::new();
    a.set("W".into(), "1".into());
    a.set("H".into(), "2".into());
    let mut b = OMap::new();
    b.set("H".into(), "2".into());
    b.set("W".into(), "1".into());
    assert_ne!(a, b);
    assert_ne!(serde_json::to_string(&values_to_value(&a)).expect("json"), serde_json::to_string(&values_to_value(&b)).expect("json"));
    let f = parts_fixture();
    let d: &Def = f.model.def(&f.src).expect("src");
    let mut snapshot = HashMap::new();
    snapshot.insert("src", d.id.clone());
    assert_eq!(snapshot.len(), 1);
    assert_eq!(dyn_probe(), Some(()));
}

/// A definition with values round-trips through its snapshot text (defToJSON → defFromJSON).
fn dyn_probe() -> Option<()> {
    let mut f = parts_fixture();
    set_attrs(&mut f, &fill_attrs());
    let src_id = f.src.clone();
    let mut copy_id = String::new();
    f.model
        .change("copy", |m| {
            let sd = m.def(&src_id).ok_or(cc_m3d::Error::Type)?.clone();
            let mut values = OMap::new();
            values.set("W".into(), "1.5".into());
            copy_id = build_param(m, &sd, Some(&values), &m.unique_name("Parts"))?;
            Ok(())
        })
        .ok()?;
    let text = f.model.to_json_string(false);
    let j: Value = serde_json::from_str(&text).ok()?;
    let mut m2 = Model::new();
    m2.load(&j, false).ok()?;
    let a = def_value(m2.def(&src_id)?);
    let b = def_value(m2.def(&copy_id)?);
    assert_eq!(a["attrs"]["list"][0]["name"], "W");
    assert_eq!(b["dyn"]["values"]["W"], "1.5");
    Some(())
}

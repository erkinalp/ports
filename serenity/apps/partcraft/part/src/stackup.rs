//! stackup.js — tolerance stack-ups of an assembly (0.6 LC.18, 0.8 STACK-DIR; DOM-free).
//! Ported so far: `LIMITS`, `SOURCES`, `unit`, `isVector` and `readStackups(raw, instIds)` (the clean list kept on an
//! assembly, `asm.stackups`). The analysis (`analyze`, `normalTail`, `fromPicks`, `fromGdt`, …) is still open.

use crate::js;
use crate::jv;
use crate::vec::V3;
use serde_json::Value;
use std::collections::HashSet;

pub const LIMITS_STACKS: usize = 50;
pub const LIMITS_LINKS: usize = 100;
pub const LIMITS_MM: f64 = 1e6;
pub const LIMITS_TOL: f64 = 1e4;
pub const LIMITS_LABEL: usize = 80;
pub const LIMITS_NAME: usize = 60;
pub const LIMITS_OUTPUTS: usize = 8;
pub const SOURCES: [&str; 5] = ["typed", "gdt", "general", "interface", "measured"];

/// `unit(v)`: the direction of a vector, or +X for a zero-length one.
pub fn unit(v: V3) -> V3 {
    let l = js::hypot3(v[0], v[1], v[2]);
    if l > 1e-12 { [v[0] / l, v[1] / l, v[2] / l] } else { [1.0, 0.0, 0.0] }
}

/// `isVector(stack)`: a stack-up with output directions (or links that carry one).
pub fn is_vector(stack: &Value) -> bool {
    !jv::arr(stack.get("outputs")).is_empty() || jv::arr(stack.get("links")).iter().any(|l| jv::truthy(l.get("dir")))
}

fn num(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    jv::finite(v).filter(|x| *x >= lo && *x <= hi)
}

fn text(v: Option<&Value>, max: usize) -> String {
    match v.and_then(Value::as_str) {
        Some(s) => js::slice16(&js::strip_ctrl(s), max),
        None => String::new(),
    }
}

fn vec3(v: Option<&Value>) -> Option<V3> {
    let a = v.and_then(Value::as_array)?;
    if a.len() != 3 || !a.iter().all(|q| num(Some(q), -LIMITS_MM, LIMITS_MM).is_some()) {
        return None;
    }
    let g = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let out = [g(0), g(1), g(2)];
    if js::hypot3(out[0], out[1], out[2]) >= 1e-9 { Some(out) } else { None }
}

fn id6(prefix: char, s: &str) -> bool {
    s.strip_prefix(prefix).is_some_and(|r| (1..=6).contains(&r.len()) && r.bytes().all(|c| c.is_ascii_digit()))
}

#[derive(Clone, Copy)]
struct Spec {
    min: Option<f64>,
    max: Option<f64>,
}

fn read_spec(raw: Option<&Value>) -> Option<Spec> {
    let v = raw.filter(|v| jv::truthy(Some(v)) && v.is_object())?;
    Some(Spec { min: num(v.get("min"), -LIMITS_MM, LIMITS_MM), max: num(v.get("max"), -LIMITS_MM, LIMITS_MM) })
}

fn spec_bad(sp: Option<Spec>) -> bool {
    sp.is_some_and(|s| match (s.min, s.max) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    })
}

fn spec_json(sp: Option<Spec>) -> Value {
    match sp {
        Some(s) if s.min.is_some() || s.max.is_some() => {
            let mut o = jv::Obj::new();
            if let Some(m) = s.min {
                o.insert("min".into(), jv::num(m));
            }
            if let Some(m) = s.max {
                o.insert("max".into(), jv::num(m));
            }
            Value::Object(o)
        }
        _ => Value::Null,
    }
}

/// `readStackups(raw, instIds)`: the stack-ups of an untrusted file; bad stacks and links are left out.
pub fn read_stackups(raw: Option<&Value>, inst_ids: &[String]) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let ids: HashSet<String> = inst_ids.iter().cloned().collect();
    let mut out: Vec<Value> = Vec::new();
    for s in arr.iter().take(LIMITS_STACKS) {
        if !s.is_object() {
            continue;
        }
        let outs_raw: Vec<&Value> =
            s.get("outputs").and_then(Value::as_array).map(|a| a.iter().take(LIMITS_OUTPUTS).collect()).unwrap_or_default();
        let sdir = vec3(s.get("dir"));
        if sdir.is_none() && outs_raw.is_empty() {
            continue;
        }
        let mut links: Vec<Value> = Vec::new();
        for l in jv::arr(s.get("links")).iter().take(LIMITS_LINKS) {
            if !l.is_object() {
                continue;
            }
            let (Some(nominal), Some(up), Some(lo)) = (
                num(l.get("nominal"), 0.0, LIMITS_MM),
                num(l.get("up"), -LIMITS_TOL, LIMITS_TOL),
                num(l.get("lo"), -LIMITS_TOL, LIMITS_TOL),
            ) else {
                continue;
            };
            if up < lo {
                continue;
            }
            let sens = match l.get("sens") {
                None => Some(1.0),
                Some(_) => num(l.get("sens"), -100.0, 100.0),
            };
            let Some(sens) = sens else { continue };
            let ang = l.get("ang").filter(|a| a.is_object()).and_then(|a| {
                let au = num(a.get("up"), -180.0, 180.0)?;
                let al = num(a.get("lo"), -180.0, 180.0)?;
                if au < al {
                    return None;
                }
                let axis = vec3(a.get("axis")).map(unit).unwrap_or([0.0, 0.0, 1.0]);
                Some(jv::obj(vec![("axis", jv::nums(&axis)), ("up", jv::num(au)), ("lo", jv::num(al))]))
            });
            let lid = match l.get("id").and_then(Value::as_str).filter(|s| id6('l', s)) {
                Some(_) => l.get("id").cloned().unwrap_or(Value::Null),
                None => format!("l{}", links.len() + 1).into(),
            };
            let inst = match l.get("inst").and_then(Value::as_str).filter(|s| ids.contains(*s)) {
                Some(_) => l.get("inst").cloned().unwrap_or(Value::Null),
                None => Value::Null,
            };
            let sign = if l.get("sign").and_then(Value::as_f64) == Some(-1.0) { -1.0 } else { 1.0 };
            let source = match l.get("source").and_then(Value::as_str).filter(|s| SOURCES.contains(s)) {
                Some(_) => l.get("source").cloned().unwrap_or(Value::Null),
                None => "typed".into(),
            };
            let mut link = jv::obj(vec![
                ("id", lid),
                ("label", text(l.get("label"), LIMITS_LABEL).into()),
                ("inst", inst),
                ("sign", jv::num(sign)),
                ("nominal", jv::num(nominal)),
                ("up", jv::num(up)),
                ("lo", jv::num(lo)),
                ("sens", jv::num(sens)),
                ("source", source),
            ]);
            if let Some(_r) = l.get("ref").and_then(Value::as_str) {
                jv::set(&mut link, "ref", text(l.get("ref"), 60).into());
            }
            if let Some(d) = vec3(l.get("dir")) {
                jv::set(&mut link, "dir", jv::nums(&unit(d)));
            }
            if let Some(a) = ang {
                jv::set(&mut link, "ang", a);
            }
            links.push(link);
        }
        let spec = read_spec(s.get("spec"));
        if spec_bad(spec) {
            continue;
        }
        let mut outputs: Vec<Value> = Vec::new();
        for o in &outs_raw {
            if !o.is_object() {
                continue;
            }
            let Some(odir) = vec3(o.get("dir")) else { continue };
            let sp = read_spec(o.get("spec"));
            if spec_bad(sp) {
                continue;
            }
            let oid = match o.get("id").and_then(Value::as_str) {
                Some(id) if id6('o', id) || id == "gap" => o.get("id").cloned().unwrap_or(Value::Null),
                _ => format!("o{}", outputs.len() + 1).into(),
            };
            let name = match text(o.get("name"), LIMITS_NAME) {
                n if n.is_empty() => format!("Direction {}", outputs.len() + 1),
                n => n,
            };
            outputs.push(jv::obj(vec![("id", oid), ("name", name.into()), ("dir", jv::nums(&unit(odir))), ("spec", spec_json(sp))]));
        }
        if sdir.is_none() && outputs.is_empty() {
            continue;
        }
        let sid = match s.get("id").and_then(Value::as_str).filter(|s| id6('s', s)) {
            Some(_) => s.get("id").cloned().unwrap_or(Value::Null),
            None => format!("s{}", out.len() + 1).into(),
        };
        let name = match text(s.get("name"), LIMITS_NAME) {
            n if n.is_empty() => format!("Stack-up {}", out.len() + 1),
            n => n,
        };
        let dir = match sdir {
            Some(d) => jv::nums(&unit(d)),
            None => outputs.first().and_then(|o| o.get("dir")).cloned().unwrap_or(Value::Null),
        };
        let mut stack = jv::obj(vec![("id", sid), ("name", name.into()), ("dir", dir)]);
        if !outputs.is_empty() {
            jv::set(&mut stack, "outputs", Value::Array(outputs));
        }
        jv::set(&mut stack, "spec", spec_json(spec));
        jv::set(&mut stack, "links", Value::Array(links));
        out.push(stack);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    #[test]
    fn stackups_match_the_js_under_node() {
        // the hashes of `node tests/asm_stackups_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let limits = jv::obj(vec![
            ("stacks", jv::unum(LIMITS_STACKS)),
            ("links", jv::unum(LIMITS_LINKS)),
            ("mm", jv::unum(LIMITS_MM as usize)),
            ("tol", jv::unum(LIMITS_TOL as usize)),
            ("label", jv::unum(LIMITS_LABEL)),
            ("name", jv::unum(LIMITS_NAME)),
            ("outputs", jv::unum(LIMITS_OUTPUTS)),
        ]);
        check(
            "consts",
            &jv::obj(vec![("LIMITS", limits), ("SOURCES", Value::Array(SOURCES.iter().map(|s| (*s).into()).collect()))]),
            "06fe43514a5b1665",
        );
        check(
            "unit",
            &Value::Array(vec![
                jv::nums(&unit([1.0, 2.0, 2.0])),
                jv::nums(&unit([0.0, 0.0, 0.0])),
                jv::nums(&unit([1e-13, 0.0, 0.0])),
                jv::nums(&unit([-3.0, 0.0, 4.0])),
            ]),
            "93691fb7be6a9924",
        );
        check(
            "isVector",
            &Value::Array(vec![
                is_vector(&json!({"outputs": [{}]})).into(),
                is_vector(&json!({"links": [{"dir": [1, 0, 0]}]})).into(),
                is_vector(&json!({})).into(),
                is_vector(&json!({"outputs": []})).into(),
                is_vector(&json!({"links": [{}]})).into(),
                is_vector(&json!({"outputs": [], "links": [{"dir": null}]})).into(),
            ]),
            "bc3383ce15b2d815",
        );

        let inst = vec!["i1".to_string(), "i2".to_string()];
        let link1 = json!({"id": "l1", "label": "A\u{1}B", "inst": "i2", "sign": -1, "nominal": 10, "up": 0.1, "lo": -0.1, "sens": 2, "source": "gdt", "ref": "D1"});
        let link2 = json!({"id": "bad", "label": "x".repeat(100), "inst": "i9", "sign": 1, "nominal": 0, "up": 0, "lo": 0, "sens": 0, "source": "other", "dir": [3, 0, 4]});
        let link3 = json!({"id": "l3", "nominal": 5, "up": 1, "lo": -2, "sens": -2, "ang": {"axis": [0, 2, 0], "up": 45, "lo": -45}});
        let link4 = json!({"id": "l4", "nominal": 1, "up": 0, "lo": 0, "ang": {"up": 10, "lo": 20}});
        let links = json!([
            link1, link2, link3, link4,
            {"id": "l5", "nominal": -1}, {"id": "l6", "nominal": 1, "up": 0, "lo": 1}, {"id": "l7", "nominal": 1, "up": 2e4, "lo": 0},
            {"id": "l8", "nominal": 1, "up": 1, "lo": 0, "sens": 101}, {"id": "l9", "nominal": 1, "up": 1, "lo": 0, "sens": null},
            {"id": "l10", "nominal": 1, "up": 1, "lo": 0, "ang": {"up": 5, "lo": 6}}, null, "x"
        ]);
        let stack1 = json!({"id": "s1", "name": "Stack A", "dir": [1, 0, 0], "spec": {"min": 0, "max": 50}, "links": links, "outputs": [
            {"id": "o1", "name": "Gap", "dir": [0, 3, 4], "spec": {"min": 1}},
            {"id": "gap", "name": "", "dir": [0, 0, 2], "spec": {"max": 2}},
            {"id": "bad", "name": "x".repeat(100), "dir": [1, 1, 1], "spec": {"min": 3, "max": 2}},
            {"id": "o4", "dir": [0, 0, 0]},
            {"id": "o5", "name": "Y", "dir": [0, 1, 0], "spec": {"min": 1, "max": 4}},
            "notobj"
        ]});
        let many: Vec<Value> = (0..110).map(|n| json!({"id": format!("l{}", n + 1), "nominal": n, "up": 1, "lo": 0})).collect();
        let read = Value::Array(vec![
            Value::Array(read_stackups(None, &inst)),
            Value::Array(read_stackups(Some(&json!({})), &inst)),
            Value::Array(read_stackups(Some(&json!([])), &inst)),
            Value::Array(read_stackups(Some(&json!([stack1])), &inst)),
            Value::Array(read_stackups(Some(&json!([{"id": "s2", "name": "", "outputs": [{"id": "gap", "dir": [0, 0, 1]}]}])), &inst)),
            Value::Array(read_stackups(
                Some(&json!([
                    {"id": "s3", "name": "NoDir", "links": [link1]},
                    {"id": "s4", "name": "BadSpec", "dir": [1, 0, 0], "spec": {"min": 5, "max": 2}, "links": []},
                    {"id": "s5", "name": "SpecPartial", "dir": [1, 0, 0], "spec": {"min": 5}, "links": []},
                    {"id": "s6", "name": "SpecNull", "dir": [1, 0, 0], "spec": {}, "links": []},
                    null, "x", {"id": "s7", "name": "NoDirNoOut", "links": []},
                    {"id": "s8", "name": "OutOnlyBadDir", "outputs": [{"dir": [0, 0, 0]}], "dir": [0, 0, 1]}
                ])),
                &inst,
            )),
            Value::Array(read_stackups(Some(&json!([{"id": "s9", "dir": [0, 0, 1], "links": many}])), &inst)),
        ]);
        check("read", &read, "d8102df791e6781d");
        assert!(bad.is_empty(), "{bad:?}");
    }
}

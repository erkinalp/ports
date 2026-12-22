//! sewer.js: sanitary sewer design — the placeholders and their cleaning, the peaking factor, the flows down a network
//! (domestic per person, infiltration per area, the Harmon / Babbitt peaking factor) and the pipe sizing. The flows
//! come from the network's own pipe order (`flowOrder`), domestic flow running downstream.

use crate::hydro::{manning_full, normal_depth, part_full};
use crate::i18n::{F, t};
use crate::js::{hypot, jnum, max, min, round, to_fixed};
use crate::pipes::{flow_order, per_unit, read_network};
use serde_json::{Map, Value, json};

/// One US gallon in cubic feet.
pub const GAL_FT3: f64 = 0.133680556;

/// `SEWER_SIZES[units]`: the diameters the design may pick (inches for ft projects, millimetres for m).
pub fn sewer_sizes(units: &str) -> Vec<f64> {
    if units == "m" {
        vec![200.0, 250.0, 300.0, 375.0, 450.0, 525.0, 600.0, 675.0, 750.0, 825.0, 900.0, 1050.0, 1200.0, 1350.0, 1500.0]
    } else {
        vec![8.0, 10.0, 12.0, 15.0, 18.0, 21.0, 24.0, 27.0, 30.0, 36.0, 42.0, 48.0, 54.0, 60.0]
    }
}

/// `SEWER_DEFAULTS(units)`: the placeholders to start from.
pub fn sewer_defaults(units: &str) -> Value {
    if units == "m" {
        json!({ "perCap": 350, "infil": 0.2, "peak": "harmon", "pfMin": 1.5, "pfMax": 4, "n": 0.013, "vMin": 0.6, "vMax": 3, "maxFull": 0.8 })
    } else {
        json!({ "perCap": 100, "infil": 200, "peak": "harmon", "pfMin": 1.5, "pfMax": 4, "n": 0.013, "vMin": 2, "vMax": 10, "maxFull": 0.8 })
    }
}

fn fin(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

/// `cleanSewer(o, units)`: the sewer settings of an untrusted object (the network's `sewer`), or the defaults.
pub fn clean_sewer(o: Option<&Value>, units: &str) -> Value {
    let d = sewer_defaults(units);
    let Some(o) = o.filter(|v| v.is_object()) else { return d };
    let dn = |k: &str| d[k].as_f64().unwrap_or(f64::NAN);
    let pos = |v: Option<f64>, dv: f64, big: f64| match fin(v) {
        Some(x) if x > 0.0 && x < big => x,
        _ => dv,
    };
    let non = |v: Option<f64>, dv: f64, big: f64| match fin(v) {
        Some(x) if x >= 0.0 && x < big => x,
        _ => dv,
    };
    let g = |k: &str| o.get(k).and_then(Value::as_f64);
    let pf_min = pos(g("pfMin"), dn("pfMin"), 100.0);
    let pf_max = pos(g("pfMax"), dn("pfMax"), 100.0);
    json!({
        "perCap": jnum(non(g("perCap"), dn("perCap"), 1e5)),
        "infil": jnum(non(g("infil"), dn("infil"), 1e6)),
        "peak": if o.get("peak").and_then(Value::as_str) == Some("babbitt") { "babbitt" } else { "harmon" },
        "pfMin": jnum(min(pf_min, pf_max)),
        "pfMax": jnum(max(pf_min, pf_max)),
        "n": jnum(pos(g("n"), dn("n"), 1.0)),
        "vMin": jnum(non(g("vMin"), dn("vMin"), 100.0)),
        "vMax": jnum(pos(g("vMax"), dn("vMax"), 100.0)),
        "maxFull": jnum(match g("maxFull") {
            Some(x) if x.is_finite() && x > 0.0 && x <= 1.0 => x,
            _ => dn("maxFull"),
        })
    })
}

/// `cleanSewLoad(o)`: a structure's sanitary load `{ pop, area }`, or null (nothing enters there).
pub fn clean_sew_load(o: Option<&Value>) -> Value {
    let Some(o) = o.filter(|v| v.is_object()) else { return Value::Null };
    let pop = match o.get("pop").and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= 0.0 && x < 1e9 => x,
        _ => 0.0,
    };
    let area = match o.get("area").and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= 0.0 && x < 1e9 => x,
        _ => 0.0,
    };
    if pop != 0.0 || area != 0.0 { json!({ "pop": jnum(pop), "area": jnum(area) }) } else { Value::Null }
}

/// `peakingFactor(pop, sw)`: the peaking factor for a population (people), held between pfMin and pfMax; zero people:
/// pfMax. Harmon: 1 + 14 / (4 + √(P/1000)); Babbitt: 5 / (P/1000)^0.2.
pub fn peaking_factor(pop: f64, sw: &Value) -> f64 {
    let p = max(0.0, pop) / 1000.0;
    let pf_max = sw["pfMax"].as_f64().unwrap_or(f64::NAN);
    let pf_min = sw["pfMin"].as_f64().unwrap_or(f64::NAN);
    let f = if !(p > 0.0) {
        pf_max
    } else if sw["peak"].as_str() == Some("babbitt") {
        5.0 / p.powf(0.2)
    } else {
        1.0 + 14.0 / (4.0 + p.sqrt())
    };
    min(pf_max, max(pf_min, f))
}

fn dom_flow(pop: f64, sw: &Value, units: &str) -> f64 {
    let per_cap = sw["perCap"].as_f64().unwrap_or(f64::NAN);
    if units == "m" { (pop * per_cap) / 1000.0 / 86400.0 } else { (pop * per_cap * GAL_FT3) / 86400.0 }
}

fn inf_flow(area: f64, sw: &Value, units: &str) -> f64 {
    let infil = sw["infil"].as_f64().unwrap_or(f64::NAN);
    if units == "m" { (area * infil) / 1000.0 } else { (area * infil * GAL_FT3) / 86400.0 }
}

/// `flowText(q, units)`: a flow for people — L/s (metre projects) or gpm and cfs (feet projects).
pub fn flow_text(q: f64, units: &str) -> String {
    if units == "m" {
        format!("{} L/s", to_fixed(q * 1000.0, 1))
    } else {
        format!("{} gpm ({} cfs)", to_fixed(q / GAL_FT3 * 60.0, 0), to_fixed(q, 3))
    }
}

fn problem(id: &Value, kind: &str, msg: String) -> Value {
    json!({ "id": id.clone(), "kind": kind, "msg": msg })
}

/// `sewerFlows(net, units)`: the sanitary flows down the network — each structure's accumulated population and area
/// (`structs`), each pipe's flow (`pipes`: population, area, peaking factor, domestic and infiltration flows, total,
/// slope, length, full capacity and velocity, the ratio, normal depth and velocity) and the problems (`san.p.flat`,
/// `san.p.over`, `san.p.slow`, `san.p.fast`, `hy.loop` when the network loops).
pub fn sewer_flows(net: Option<&Value>, units: &str) -> Value {
    let net_owned = json!({ "pipes": [] });
    let net = match net.filter(|v| v.is_object()) {
        Some(n) => n,
        None => &net_owned,
    };
    let sw = clean_sewer(net.get("sewer"), units);
    let mut problems: Vec<Value> = Vec::new();
    let struct_list: &[Value] = net.get("structures").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let mut struct_order: Vec<String> = Vec::new();
    let mut structs: Map<String, Value> = Map::new();
    let mut by_id: Map<String, Value> = Map::new();
    for s in struct_list {
        let id = s.get("id").map(|v| crate::js::to_js_string(v)).unwrap_or_default();
        let l = clean_sew_load(s.get("sew"));
        let (p0, a0) = if l.is_object() { (l["pop"].as_f64().unwrap_or(0.0), l["area"].as_f64().unwrap_or(0.0)) } else { (0.0, 0.0) };
        if !structs.contains_key(&id) {
            struct_order.push(id.clone());
        }
        structs.insert(id.clone(), json!({ "P": jnum(p0), "area": jnum(a0) }));
        by_id.insert(id, s.clone());
    }
    let mut pipes: Map<String, Value> = Map::new();
    let parsed = read_network(net);
    let ord = match flow_order(&parsed) {
        Some(o) => o,
        None => {
            problems.push(problem(&Value::Null, "network", t("hy.loop", &[])));
            return json!({ "structs": Value::Object(structs), "pipes": Value::Object(pipes), "problems": problems, "sewer": sw });
        }
    };
    let pipe_list: &[Value] = net.get("pipes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let n = sw["n"].as_f64().unwrap_or(f64::NAN);
    let per = per_unit(units);
    for idx in ord {
        let Some(p) = pipe_list.get(idx) else { continue };
        let id_of = |k: &str| p.get(k).map(|v| crate::js::to_js_string(v)).unwrap_or_default();
        let from = id_of("from");
        let to = id_of("to");
        let (Some(upv), Some(dnv)) = (structs.get(&from).cloned(), structs.get(&to).cloned()) else { continue };
        let up_p = upv["P"].as_f64().unwrap_or(0.0);
        let up_a = upv["area"].as_f64().unwrap_or(0.0);
        let (Some(a), Some(b)) = (by_id.get(&from), by_id.get(&to)) else { continue };
        let gxy = |s: &Value, k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let len = hypot(gxy(b, "x") - gxy(a, "x"), gxy(b, "y") - gxy(a, "y"));
        let inv_up = fin(p.get("invUp").and_then(Value::as_f64));
        let inv_dn = fin(p.get("invDn").and_then(Value::as_f64));
        let s_val = match (inv_up, inv_dn) {
            (Some(u), Some(dn)) if len > 0.0 => (u - dn) / len,
            _ => 0.0,
        };
        let pf = peaking_factor(up_p, &sw);
        let q_dom = dom_flow(up_p, &sw, units) * pf;
        let q_inf = inf_flow(up_a, &sw, units);
        let q = q_dom + q_inf;
        let dia_raw = match p.get("dia").and_then(Value::as_f64) {
            Some(x) if x.is_finite() && x != 0.0 => x,
            _ => 0.0,
        };
        let dia = dia_raw / per;
        let (cap, v_full, _) = manning_full(dia, s_val, n, units);
        let ratio = if cap > 0.0 { Some(q / cap) } else { None };
        let mut r_yn: Option<f64> = None;
        let mut r_v: Option<f64> = None;
        let name = match p.get("name").filter(|v| crate::js::truthy(Some(v))) {
            Some(v) => crate::js::to_js_string(v),
            None => id_of("id"),
        };
        let pid = p.get("id").cloned().unwrap_or(Value::Null);
        let over = || {
            let pct = round(ratio.unwrap_or(0.0) * 100.0);
            let mxf = round(sw["maxFull"].as_f64().unwrap_or(f64::NAN) * 100.0);
            problem(&pid, "pipe", t("san.p.over", &[("name", F::from(name.as_str())), ("pct", F::from(pct)), ("max", F::from(mxf))]))
        };
        if !(s_val > 0.0) {
            problems.push(problem(&pid, "pipe", t("san.p.flat", &[("name", F::from(name.as_str()))])));
        } else if q > 0.0 {
            let yn = normal_depth(q, dia, s_val, n, units);
            match yn {
                None => problems.push(over()),
                Some(y) => {
                    r_yn = Some(y);
                    let v = q / part_full(y, dia).0;
                    r_v = Some(v);
                    if q > sw["maxFull"].as_f64().unwrap_or(f64::NAN) * cap + 1e-12 {
                        problems.push(over());
                    }
                    let v_min = sw["vMin"].as_f64().unwrap_or(f64::NAN);
                    let v_max = sw["vMax"].as_f64().unwrap_or(f64::NAN);
                    if v < v_min {
                        problems.push(problem(
                            &pid,
                            "pipe",
                            t("san.p.slow", &[("name", F::from(name.as_str())), ("v", F::from(to_fixed(v, 2))), ("min", F::from(v_min))]),
                        ));
                    }
                    if v > v_max {
                        problems.push(problem(
                            &pid,
                            "pipe",
                            t("san.p.fast", &[("name", F::from(name.as_str())), ("v", F::from(to_fixed(v, 2))), ("max", F::from(v_max))]),
                        ));
                    }
                }
            }
        }
        let row = json!({
            "P": jnum(up_p), "area": jnum(up_a), "pf": jnum(pf), "qDom": jnum(q_dom), "qInf": jnum(q_inf), "Q": jnum(q),
            "S": jnum(s_val), "len": jnum(len), "cap": jnum(cap), "vFull": jnum(v_full),
            "ratio": ratio.map_or(Value::Null, jnum), "yn": r_yn.map_or(Value::Null, jnum), "V": r_v.map_or(Value::Null, jnum)
        });
        pipes.insert(id_of("id"), row);
        if let Some(dn) = structs.get_mut(&to) {
            dn["P"] = jnum(dn["P"].as_f64().unwrap_or(0.0) + up_p);
            dn["area"] = jnum(dn["area"].as_f64().unwrap_or(0.0) + up_a);
        }
    }
    let _ = struct_order;
    json!({ "structs": Value::Object(structs), "pipes": Value::Object(pipes), "problems": problems, "sewer": sw })
}

/// `sizeSewers(net, flows, units, { sizes })`: the least diameter on the sizes list that carries the pipe's flow at
/// `maxFull` (the list's largest, refused, when none does; refused too when the pipe has no flow or no slope) —
/// `[{ id, dia, ok }]` per pipe of the network.
pub fn size_sewers(net: &Value, flows: &Value, units: &str, sizes: Option<&[f64]>) -> Value {
    let own = sewer_sizes(units);
    let sizes: &[f64] = sizes.unwrap_or(&own);
    let per = per_unit(units);
    let sw = match flows.get("sewer").filter(|v| crate::js::truthy(Some(v))) {
        Some(s) => s.clone(),
        None => clean_sewer(net.get("sewer"), units),
    };
    let n = sw["n"].as_f64().unwrap_or(f64::NAN);
    let max_full = sw["maxFull"].as_f64().unwrap_or(f64::NAN);
    let mut out: Vec<Value> = Vec::new();
    let pipes: &[Value] = net.get("pipes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for p in pipes {
        let id = p.get("id").map(|v| crate::js::to_js_string(v)).unwrap_or_default();
        let f = flows.get("pipes").and_then(|ps| ps.get(&id));
        let (s_val, q) = match f {
            Some(f) => (f["S"].as_f64().unwrap_or(f64::NAN), f["Q"].as_f64().unwrap_or(f64::NAN)),
            None => (f64::NAN, f64::NAN),
        };
        if f.is_none() || !(s_val > 0.0) {
            out.push(json!({ "id": p.get("id").cloned().unwrap_or(Value::Null), "dia": p.get("dia").cloned().unwrap_or(Value::Null), "ok": false }));
            continue;
        }
        let pick = sizes.iter().copied().find(|x| manning_full(x / per, s_val, n, units).0 * max_full >= q);
        match pick {
            Some(d) => out.push(json!({ "id": p.get("id").cloned().unwrap_or(Value::Null), "dia": jnum(d), "ok": true })),
            None => out.push(json!({ "id": p.get("id").cloned().unwrap_or(Value::Null), "dia": jnum(sizes.last().copied().unwrap_or(f64::NAN)), "ok": false })),
        }
    }
    Value::Array(out)
}

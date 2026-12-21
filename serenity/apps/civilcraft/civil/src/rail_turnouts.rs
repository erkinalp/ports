//! rail-turnouts.js (CV.1, 2026-11-12): turnouts and crossovers placed ON a railway alignment — the geometry of one
//! turnout (turnout.js) put at a station in project units and coordinates (`placeTurnout`), every turnout on an
//! alignment (`placeAll`), the checks (`turnoutChecks`), the plan items (`turnoutSceneItems`) and the 3D lines
//! (`turnoutLines3d`). Placeholder geometry: the railway's standard and the maker's drawing govern a built turnout.

use crate::i18n::{self, F};
use crate::js::{hypot, jnum, max, min, num_to_string, round, to_js_string, truthy};
use crate::profile::Profile;
use crate::rail::{base_of, cant_at, to_m};
use crate::rail_clearance::RailAlign;
use crate::turnout::{crossover, diverging_speed, turnout};
use serde_json::{Map, Value, json};

/// The default label of a placed turnout: `1:` + its frog number.
pub fn default_label(p: &Value) -> String {
    format!("1:{}", num_to_string(p["n"].as_f64().unwrap_or(f64::NAN)))
}

/// `placeTurnout(al, t, { units, rail, tail })`: the turnout item `t` (`{ id, name, n, gauge (m), side, switchLength (m),
/// switchAngle (rad), station, spacing (m; > 0 = a crossover), show }`) placed at its station (clamped to the
/// alignment; `al.start` without one) — the toe, the frog point, the diverging centreline from the toe (past the frog
/// by `tail`, default half the lead, or 0 for a crossover), the stations abreast of its points, its two rails, the
/// diverging speed (from the closure radius and the rail's cant deficiency limit), the crossover (the second turnout
/// turned half a turn about the middle, the straight between) and the branch (the diverging route as the PIs of an
/// alignment: the switch straight, the closure curve of radius R, on at the frog angle). `{ ok: false, ... }` without an
/// alignment (`tur.noalignment`) or when the turnout does not build.
pub fn place_turnout(al: &RailAlign, t: Option<&Value>, units: &str, rail: Option<&Value>, tail: Option<f64>) -> Value {
    let t_obj = t.filter(|v| v.is_object());
    if !al.ok || t_obj.is_none() {
        let mut m = Map::new();
        m.insert("ok".into(), json!(false));
        if let Some(t) = t_obj {
            if let Some(id) = t.get("id") {
                m.insert("id".into(), id.clone());
            }
            if let Some(nm) = t.get("name") {
                m.insert("name".into(), nm.clone());
            }
        }
        m.insert("problems".into(), json!([{ "code": "tur.noalignment" }]));
        return Value::Object(m);
    }
    let t = t_obj.unwrap_or(&Value::Null);
    let k = to_m(1.0, units);
    let mut g = Map::new();
    for key in ["n", "gauge", "switchLength", "switchAngle"] {
        if let Some(v) = t.get(key) {
            g.insert(key.to_string(), v.clone());
        }
    }
    let spacing = t.get("spacing").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let (x_opt, tt): (Option<Value>, Value) = if spacing > 0.0 {
        let mut cx = g.clone();
        if let Some(s) = t.get("side") {
            cx.insert("side".into(), s.clone());
        }
        cx.insert("spacing".into(), jnum(spacing));
        let x = crossover(&Value::Object(cx));
        let tt = x.get("turnout").cloned().unwrap_or(Value::Null);
        (Some(x), tt)
    } else {
        let mut ty = g.clone();
        if let Some(s) = t.get("side") {
            ty.insert("side".into(), s.clone());
        }
        (None, turnout(&Value::Object(ty)))
    };
    if tt.get("ok") != Some(&Value::Bool(true)) {
        let mut m = Map::new();
        m.insert("ok".into(), json!(false));
        if let Some(id) = t.get("id") {
            m.insert("id".into(), id.clone());
        }
        if let Some(nm) = t.get("name") {
            m.insert("name".into(), nm.clone());
        }
        if let Some(st) = t.get("station") {
            m.insert("station".into(), st.clone());
        }
        m.insert("problems".into(), tt.get("problems").cloned().unwrap_or_else(|| json!([])));
        return Value::Object(m);
    }
    let theta = tt["theta"].as_f64().unwrap_or(f64::NAN);
    let beta = tt["beta"].as_f64().unwrap_or(f64::NAN);
    let lead_raw = tt["lead"].as_f64().unwrap_or(f64::NAN);
    let r_raw = tt["R"].as_f64().unwrap_or(f64::NAN);
    let lead = lead_raw / k;
    let sta = match t.get("station").and_then(Value::as_f64).filter(|x| x.is_finite()) {
        Some(v) => v,
        None => al.start,
    };
    let at_sta = min(al.end, max(al.start, sta));
    let (ax, ay, adir) = (al.point_at)(at_sta);
    let (c, s) = (adir.cos(), adir.sin());
    let w = |x: f64, y: f64| -> (f64, f64) { (ax + (c * x - s * y) / k, ay + (s * x + c * y) / k) };
    let sg = if t.get("side").and_then(Value::as_str) == Some("R") { -1.0 } else { 1.0 };
    let x_ok = x_opt.as_ref().is_some_and(|x| x.get("ok") == Some(&Value::Bool(true)));
    let tl = match tail {
        Some(v) => v,
        None => {
            if x_ok {
                0.0
            } else {
                lead_raw * 0.5
            }
        }
    };
    let centre_raw: Vec<(f64, f64)> = tt["centre"]
        .as_array()
        .map(|a| a.iter().map(|p| (p["x"].as_f64().unwrap_or(f64::NAN), p["y"].as_f64().unwrap_or(f64::NAN))).collect())
        .unwrap_or_default();
    let mut local = centre_raw.clone();
    if tl > 0.0 {
        let tfp = &tt["tfp"];
        local.push((
            tfp["x"].as_f64().unwrap_or(f64::NAN) + tl * theta.cos(),
            tfp["y"].as_f64().unwrap_or(f64::NAN) + sg * tl * theta.sin(),
        ));
    }
    let g_t = t.get("gauge").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let h = g_t / 2.0;
    let off = |d: f64| -> Vec<Value> {
        local
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let a = local[i.saturating_sub(1)];
                let b = local[(i + 1).min(local.len() - 1)];
                let l0 = hypot(b.0 - a.0, b.1 - a.1);
                let l = if l0.is_finite() && l0 != 0.0 { l0 } else { 1.0 };
                let (px, py) = w(p.0 - ((b.1 - a.1) / l) * d, p.1 + ((b.0 - a.0) / l) * d);
                json!({ "x": jnum(px), "y": jnum(py) })
            })
            .collect()
    };
    let rail_on = rail.filter(|r| truthy(Some(r)));
    let base = if rail_on.is_some() { base_of(rail_on) } else { 1500.0 };
    let def_lim = rail_on
        .and_then(|r| r.get("limits"))
        .and_then(|l| l.get("deficiency"))
        .and_then(Value::as_f64)
        .unwrap_or(100.0);
    let speed = diverging_speed(r_raw, Some(&json!({ "cant": 0, "deficiency": jnum(def_lim), "rail": jnum(base) })));
    let mut out = Map::new();
    out.insert("ok".into(), json!(true));
    for key in ["id", "name", "n", "side"] {
        if let Some(v) = t.get(key) {
            out.insert(key.to_string(), v.clone());
        }
    }
    out.insert("gauge".into(), jnum(g_t / k));
    out.insert("theta".into(), jnum(theta));
    out.insert("beta".into(), jnum(beta));
    out.insert("R".into(), jnum(r_raw / k));
    out.insert("lead".into(), jnum(lead));
    out.insert("toeSta".into(), jnum(sta));
    out.insert("frogSta".into(), jnum(sta + lead));
    out.insert("endSta".into(), jnum(sta + lead));
    out.insert("toe".into(), json!({ "x": jnum(ax), "y": jnum(ay), "dir": jnum(adir) }));
    let (fx, fy) = w(tt["tfp"]["x"].as_f64().unwrap_or(f64::NAN), tt["tfp"]["y"].as_f64().unwrap_or(f64::NAN));
    out.insert("frog".into(), json!({ "x": jnum(fx), "y": jnum(fy) }));
    let centre_pts: Vec<Value> = local
        .iter()
        .map(|p| {
            let (x, y) = w(p.0, p.1);
            json!({ "x": jnum(x), "y": jnum(y) })
        })
        .collect();
    out.insert("centre".into(), Value::Array(centre_pts));
    out.insert("stas".into(), Value::Array(local.iter().map(|p| jnum(sta + p.0 / k)).collect()));
    out.insert("rails".into(), Value::Array(vec![Value::Array(off(h)), Value::Array(off(-h))]));
    out.insert("speed".into(), jnum(speed));
    out.insert("crossover".into(), Value::Null);
    out.insert("problems".into(), json!([]));
    out.insert("show".into(), json!(t.get("show").and_then(Value::as_str) != Some("no")));
    // the diverging route as an alignment: the switch straight at β, the closure curve of radius R, then straight on at θ
    let tt_tan = r_raw * ((theta - beta) / 2.0).tan();
    let sw_len = t.get("switchLength").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let d1 = sw_len + tt_tan;
    let run = max(tl, lead_raw);
    let (pix, piy) = (d1 * beta.cos(), sg * d1 * beta.sin());
    let (endx, endy) = (pix + (tt_tan + run) * theta.cos(), piy + sg * (tt_tan + run) * theta.sin());
    let (wpx, wpy) = w(pix, piy);
    let (wex, wey) = w(endx, endy);
    out.insert(
        "branch".into(),
        json!({
            "pis": [
                { "x": jnum(ax), "y": jnum(ay) },
                { "x": jnum(wpx), "y": jnum(wpy), "r": jnum(r_raw / k) },
                { "x": jnum(wex), "y": jnum(wey) }
            ]
        }),
    );
    if let Some(x) = &x_opt {
        let x_ok = x.get("ok") == Some(&Value::Bool(true));
        if !x_ok {
            let mut probs = out.get("problems").and_then(Value::as_array).cloned().unwrap_or_default();
            if let Some(p) = x.get("problems").and_then(Value::as_array) {
                probs.extend(p.iter().cloned());
            }
            out.insert("problems".into(), Value::Array(probs));
        } else {
            let xlen = x["length"].as_f64().unwrap_or(f64::NAN);
            let xsp = x["spacing"].as_f64().unwrap_or(f64::NAN);
            let xstr = x["straight"].as_f64().unwrap_or(f64::NAN);
            // the second turnout is the first turned half a turn about the crossover's middle: (x, y) → (length − x, side·spacing − y)
            let far: Vec<(f64, f64)> = centre_raw.iter().map(|p| (xlen - p.0, sg * xsp - p.1)).rev().collect();
            let full: Vec<(f64, f64)> = centre_raw.iter().chain(far.iter()).copied().collect();
            let cpts: Vec<Value> = full
                .iter()
                .map(|p| {
                    let (x, y) = w(p.0, p.1);
                    json!({ "x": jnum(x), "y": jnum(y) })
                })
                .collect();
            let (tx, ty) = w(xlen, sg * xsp);
            let far_toe = sta + xlen / k;
            out.insert(
                "crossover".into(),
                json!({
                    "spacing": jnum(xsp / k), "straight": jnum(xstr / k), "length": jnum(xlen / k),
                    "centre": Value::Array(cpts.clone()),
                    "far": { "toeSta": jnum(far_toe), "x": jnum(tx), "y": jnum(ty) }
                }),
            );
            let rails2: Vec<Value> = [h, -h]
                .iter()
                .map(|&d| {
                    Value::Array(
                        full.iter()
                            .enumerate()
                            .map(|(i, p)| {
                                let a = full[i.saturating_sub(1)];
                                let b = full[(i + 1).min(full.len() - 1)];
                                let l0 = hypot(b.0 - a.0, b.1 - a.1);
                                let l = if l0.is_finite() && l0 != 0.0 { l0 } else { 1.0 };
                                let (px, py) = w(p.0 - ((b.1 - a.1) / l) * d, p.1 + ((b.0 - a.0) / l) * d);
                                json!({ "x": jnum(px), "y": jnum(py) })
                            })
                            .collect(),
                    )
                })
                .collect();
            out.insert("rails".into(), Value::Array(rails2));
            out.insert("centre".into(), Value::Array(cpts));
            out.insert("stas".into(), Value::Array(full.iter().map(|p| jnum(sta + p.0 / k)).collect()));
            out.insert("endSta".into(), jnum(far_toe));
        }
    }
    Value::Object(out)
}

/// `placeAll(al, list, alignmentId, o)`: every turnout of `list` on that alignment (show 'no' ones too: the checks still
/// read them).
pub fn place_all(al: &RailAlign, list: Option<&Value>, alignment_id: &str, units: &str, rail: Option<&Value>, tail: Option<f64>) -> Value {
    let list: &[Value] = list.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    Value::Array(
        list.iter()
            .filter(|t| t.is_object() && t.get("alignment").and_then(Value::as_str) == Some(alignment_id))
            .map(|t| place_turnout(al, Some(t), units, rail, tail))
            .collect(),
    )
}

fn f_of(v: &Value) -> F {
    match v {
        Value::String(s) => F::from(s.as_str()),
        Value::Number(n) => F::from(n.as_f64().unwrap_or(f64::NAN)),
        Value::Bool(b) => F::from(if *b { "true" } else { "false" }),
        _ => F::from(to_js_string(v).as_str()),
    }
}

/// `turnoutChecks(al, prof, plan, placed, { id, name, speed })`: the turnouts placed on an alignment — `rail.turnout.geometry`
/// (a turnout that did not build), `.spacing` (a crossover without room), `.range` (outside the alignment), `.curve`
/// (on a curve, from the alignment's non-line elements `arcs`: (sta, len)), `.cant` (where the cant plan has cant at the
/// toe, the middle or the end), `.vertical` (under one of the profile's vertical curves), the note `.speed` (the
/// diverging speed under the line's by more than 0.5 km/h) and `.overlap` (two turnouts one after the other).
pub fn turnout_checks(
    al_ok: bool,
    al_start: f64,
    al_end: f64,
    arcs: &[(f64, f64)],
    prof: Option<&Profile>,
    plan: Option<&Value>,
    placed: Option<&Value>,
    speed: Option<f64>,
    id: &str,
    name: &str,
) -> Value {
    let mut warnings: Vec<Value> = Vec::new();
    if !al_ok {
        return json!([]);
    }
    let n1s = |x: f64| num_to_string(round(x * 10.0) / 10.0);
    let n0s = |x: f64| num_to_string(round(x));
    let warn = |warnings: &mut Vec<Value>, code: &str, severity: &str, part: &str, vars: Vec<(&str, Value)>, value: Option<f64>| {
        let mut fills: Vec<(&str, F)> = vec![("name", F::from(name))];
        for (k2, v) in &vars {
            fills.push((k2, f_of(v)));
        }
        let text = i18n::t(code, &fills);
        let mut vm = Map::new();
        vm.insert("name".into(), json!(name));
        for (k2, v) in vars {
            vm.insert(k2.to_string(), v);
        }
        let mut m = Map::new();
        m.insert("code".into(), json!(code));
        m.insert("severity".into(), json!(severity));
        m.insert("text".into(), json!(text));
        m.insert("hard".into(), json!(false));
        m.insert("msg".into(), json!({ "key": code, "vars": Value::Object(vm) }));
        m.insert("ref".into(), json!(id));
        m.insert("about".into(), json!({ "kind": "alignment", "id": id }));
        m.insert("part".into(), json!(part));
        if let Some(v) = value {
            m.insert("value".into(), jnum(v));
            m.insert("unit".into(), json!("km/h"));
        }
        warnings.push(Value::Object(m));
    };
    let tn_of = |p: &Value| -> String {
        p.get("name")
            .filter(|v| truthy(Some(v)))
            .or_else(|| p.get("id").filter(|v| truthy(Some(v))))
            .map(to_js_string)
            .unwrap_or_default()
    };
    let id_of = |p: &Value| -> String { p.get("id").map(to_js_string).unwrap_or_else(|| "undefined".into()) };
    let list: &[Value] = placed.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let mut good: Vec<Value> = Vec::new();
    for p in list {
        let tn = tn_of(p);
        let pid = id_of(p);
        if p.get("ok") != Some(&Value::Bool(true)) {
            warn(&mut warnings, "rail.turnout.geometry", "warning", &format!("tu-{}", pid), vec![("turnout", json!(tn))], None);
            continue;
        }
        if let Some(ps) = p.get("problems").and_then(Value::as_array) {
            for q in ps {
                if q.get("code").and_then(Value::as_str) == Some("tur.spacing") {
                    warn(&mut warnings, "rail.turnout.spacing", "warning", &format!("tu-{}-sp", pid), vec![("turnout", json!(tn))], None);
                }
            }
        }
        let a = p["toeSta"].as_f64().unwrap_or(f64::NAN);
        let b = p["endSta"].as_f64().unwrap_or(f64::NAN);
        if a < al_start - 1e-6 || b > al_end + 1e-6 {
            warn(
                &mut warnings,
                "rail.turnout.range",
                "warning",
                &format!("tu-{}-range", pid),
                vec![("turnout", json!(tn)), ("from", json!(n0s(a))), ("to", json!(n0s(b)))],
                None,
            );
            continue;
        }
        good.push(p.clone());
        let bent = arcs.iter().any(|(sta, len)| min(sta + len, b) - max(*sta, a) > 1e-6);
        if bent {
            warn(
                &mut warnings,
                "rail.turnout.curve",
                "warning",
                &format!("tu-{}-curve", pid),
                vec![("turnout", json!(tn)), ("sta", json!(n0s(a)))],
                None,
            );
        } else if let Some(pl) = plan.filter(|v| truthy(Some(v))) {
            let any = [a, (a + b) / 2.0, b].iter().any(|&s| cant_at(pl, s)["E"].as_f64().unwrap_or(0.0).abs() > 1e-6);
            if any {
                warn(
                    &mut warnings,
                    "rail.turnout.cant",
                    "warning",
                    &format!("tu-{}-cant", pid),
                    vec![("turnout", json!(tn)), ("sta", json!(n0s(a)))],
                    None,
                );
            }
        }
        if let Some(pr) = prof.filter(|p| p.ok())
            && let Some(c) = pr.curves.iter().find(|c| min(c.evc, b) - max(c.bvc, a) > 1e-6)
        {
            warn(
                &mut warnings,
                "rail.turnout.vertical",
                "warning",
                &format!("tu-{}-vert", pid),
                vec![("turnout", json!(tn)), ("pvi", jnum((c.i + 1) as f64))],
                None,
            );
        }
        if let Some(v) = speed.filter(|v| *v > 0.0) {
            let ps = p["speed"].as_f64().unwrap_or(f64::NAN);
            if ps < v - 0.5 {
                warn(
                    &mut warnings,
                    "rail.turnout.speed",
                    "note",
                    &format!("tu-{}-speed", pid),
                    vec![
                        ("turnout", json!(tn)),
                        ("v", json!(n0s(ps))),
                        ("line", json!(n0s(v))),
                        ("r", json!(n1s(p["R"].as_f64().unwrap_or(f64::NAN)))),
                    ],
                    Some(ps),
                );
            }
        }
    }
    good.sort_by(|x, y| {
        x["toeSta"].as_f64().unwrap_or(0.0).partial_cmp(&y["toeSta"].as_f64().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal)
    });
    for i in 1..good.len() {
        let (p0, p1) = (&good[i - 1], &good[i]);
        let e0 = p0["endSta"].as_f64().unwrap_or(f64::NAN);
        let t1 = p1["toeSta"].as_f64().unwrap_or(f64::NAN);
        if t1 < e0 - 1e-6 {
            let nm = |p: &Value| -> Value {
                p.get("name").filter(|v| truthy(Some(v))).or_else(|| p.get("id").filter(|v| truthy(Some(v)))).cloned().unwrap_or(Value::Null)
            };
            warn(
                &mut warnings,
                "rail.turnout.overlap",
                "warning",
                &format!("tu-{}-{}", id_of(p0), id_of(p1)),
                vec![("a", nm(p0)), ("b", nm(p1))],
                None,
            );
        }
    }
    Value::Array(warnings)
}

/// `turnoutSceneItems(placed, { unitPerMm, label })`: the plan items on `C-RAIL-TURN` — the diverging rails, its
/// centreline (dashed), a tick across the track at the switch toe and at the frog, and the label beside the toe.
pub fn turnout_scene_items(placed: Option<&Value>, unit_per_mm: f64, label: &dyn Fn(&Value) -> String) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let list: &[Value] = placed.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for p in list {
        if p.get("ok") != Some(&Value::Bool(true)) || !truthy(p.get("show")) {
            continue;
        }
        let of = p.get("id").cloned().unwrap_or(Value::Null);
        if let Some(rails) = p.get("rails").and_then(Value::as_array) {
            for r in rails {
                out.push(json!({ "layer": "C-RAIL-TURN", "kind": "poly", "pts": r, "of": of }));
            }
        }
        out.push(json!({ "layer": "C-RAIL-TURN", "kind": "poly", "dashed": true, "pts": p["centre"].clone(), "of": of }));
        let dir = p["toe"]["dir"].as_f64().unwrap_or(f64::NAN);
        let nx = -dir.sin();
        let ny = dir.cos();
        let w = p["gauge"].as_f64().unwrap_or(f64::NAN);
        for q in [&p["toe"], &p["frog"]] {
            let (qx, qy) = (q["x"].as_f64().unwrap_or(f64::NAN), q["y"].as_f64().unwrap_or(f64::NAN));
            out.push(json!({
                "layer": "C-RAIL-TURN", "kind": "poly",
                "pts": [{ "x": jnum(qx - nx * w), "y": jnum(qy - ny * w) }, { "x": jnum(qx + nx * w), "y": jnum(qy + ny * w) }],
                "of": of
            }));
        }
        let sg = if p.get("side").and_then(Value::as_str) == Some("R") { -1.0 } else { 1.0 };
        let off = 3.0 * unit_per_mm + w;
        let (tx, ty) = (p["toe"]["x"].as_f64().unwrap_or(f64::NAN), p["toe"]["y"].as_f64().unwrap_or(f64::NAN));
        out.push(json!({
            "layer": "C-RAIL-TURN", "kind": "text", "x": jnum(tx - sg * nx * off), "y": jnum(ty - sg * ny * off),
            "mm": 2, "rot": jnum(dir), "text": label(p), "align": "left", "of": of
        }));
    }
    Value::Array(out)
}

/// `turnoutLines3d(placed, zAt)`: the diverging rails at the main track's top of rail (`z_at(station)` → Some(z) or None
/// — stations the profile has no elevation for are left out); `[{ id, pts }]` with more than one point.
pub fn turnout_lines_3d(placed: Option<&Value>, z_at: &dyn Fn(f64) -> Option<f64>) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let list: &[Value] = placed.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for p in list {
        if p.get("ok") != Some(&Value::Bool(true)) || !truthy(p.get("show")) {
            continue;
        }
        let stas = p["stas"].as_array().cloned().unwrap_or_default();
        if let Some(rails) = p.get("rails").and_then(Value::as_array) {
            for r in rails {
                let mut pts: Vec<Value> = Vec::new();
                if let Some(ra) = r.as_array() {
                    for (i, q) in ra.iter().enumerate() {
                        let sta = stas.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
                        if let Some(z) = z_at(sta).filter(|z| z.is_finite()) {
                            pts.push(json!({ "x": q["x"].clone(), "y": q["y"].clone(), "z": jnum(z) }));
                        }
                    }
                }
                if pts.len() > 1 {
                    out.push(json!({ "id": p["id"].clone(), "pts": pts }));
                }
            }
        }
    }
    Value::Array(out)
}

//! field-details.js — the connections made on site, one of each kind, for the erection drawings. No DOM. Millimeters.
//!
//!   field_types(state, built, marks) → [{ type, conn, count, places: [{ a, b, n }], o, main, side, solids, bolts, plates, fieldWelds }]
//!     like connections are one type: the same parts, bolts and plates in the same places seen from the joint
//!     main, side  the two views { R, U, N, near, win } for solidview.js; side is null when one view says it all
//!     places      which marks they join and how many times
//!
//! The base plates have their own sheet (the anchor bolt plan) and are not repeated here.

use crate::build::{Built, Part};
use crate::geom::{V3, add, cross, dot, len, mul, norm, sub, to_world};
use crate::marks::Marks;
use crate::solidview::{Solid, bolt_solids, part_solid};
use crate::state::{is_beam_end_v, members_of_v};
use serde_json::{Value, json};

const Z: V3 = [0.0, 0.0, 1.0];
/// `flat(v, n)`: v made square to n.
fn flat(v: V3, n: V3) -> V3 {
    norm(sub(v, mul(n, dot(v, n))))
}

/// Where a connection's bolts are (their middle), else its plates.
fn middle(built: &Built, bolts: &[usize], plates: &[usize]) -> V3 {
    let mut acc: V3 = [0.0, 0.0, 0.0];
    let pts: Vec<V3> = if !bolts.is_empty() {
        bolts
            .iter()
            .map(|&i| {
                let b = &built.bolts[i];
                add(b.head, mul(b.axis, b.grip / 2.0))
            })
            .collect()
    } else {
        plates
            .iter()
            .map(|&i| {
                let p = &built.parts[i];
                mul(add(p.start, p.end), 0.5)
            })
            .collect()
    };
    for p in &pts {
        acc = add(acc, *p);
    }
    mul(acc, 1.0 / pts.len() as f64)
}

/// A view of a connection detail: axes, cutting plane and window.
#[derive(Clone, Debug)]
pub struct FieldView {
    pub r: V3,
    pub u: V3,
    pub n: V3,
    pub near: f64,
    pub win: [f64; 4],
    pub cut: bool,
}

/// Where the same connection stands: the two assembly marks and the count.
#[derive(Clone, Debug)]
pub struct FieldPlace {
    pub a: String,
    pub b: Option<String>,
    pub n: f64,
}

/// One kind of field connection.
#[derive(Clone, Debug)]
pub struct FieldGroup {
    pub kind: String,
    pub conn: Value,
    pub count: f64,
    /// place key (marks joined by `|`) → count, in insertion order
    pub at: Vec<(String, f64)>,
    pub places: Vec<FieldPlace>,
    pub o: V3,
    pub main: FieldView,
    pub side: Option<FieldView>,
    pub parts: Vec<usize>,
    pub plates: Vec<usize>,
    pub bolts: Vec<usize>,
    pub field_welds: Vec<usize>,
    pub solids: Vec<Solid>,
}

fn fs(v: f64) -> Value {
    if v.is_finite() { Value::from(v) } else { Value::Null }
}
fn num(v: f64) -> Value {
    let r = crate::js::round(v) + 0.0;
    if r.is_finite() { Value::from(r) } else { Value::Null }
}
fn r1(v: f64) -> f64 {
    crate::js::round(v) + 0.0
}
fn rt(v: f64, t: f64) -> f64 {
    crate::js::round(v / t) * t + 0.0
}

/// `mainView(c, parts, plates, o)`: both members' axes in the sheet's plane, the member that is carried to the right,
/// up is up.
fn main_view(built: &Built, c: &Value, parts: &[usize], plates: &[usize], o: V3) -> FieldView {
    let away = |pi: usize| -> V3 {
        let p = &built.parts[pi];
        norm(sub(mul(add(p.start, p.end), 0.5), o))
    };
    let ctype = crate::js::s(c.get("type")).to_string();
    if is_beam_end_v(c) {
        let col_id = crate::js::s(c.get("column")).to_string();
        let first = &built.parts[parts[0]];
        let pick = if first.kind == "column" || first.id == col_id { parts[1] } else { parts[0] };
        let r = flat(away(pick), Z);
        let u = Z;
        let n = cross(r, Z);
        return FieldView { r, u, n, near: f64::INFINITY, win: [0.0; 4], cut: false };
    }
    let a = built.parts[parts[0]].frame.x;
    let b = built.parts[parts[1]].frame.x;
    let mut n = if ctype == "gusset" {
        built.parts[plates[0]].frame.v
    } else if ctype == "splice" {
        built.parts[parts[0]].frame.u
    } else {
        norm(cross(a, b))
    };
    if !(len(n) > 0.5) {
        n = built.parts[parts[0]].frame.u;
    }
    let u = if n[2].abs() < 0.9 {
        flat(Z, n)
    } else if ctype == "splice" {
        flat(built.parts[parts[0]].frame.v, n)
    } else {
        flat(away(parts[1]), n)
    };
    if n[2].abs() >= 0.9 && n[2] < 0.0 {
        n = mul(n, -1.0);
    }
    let mut r = cross(u, n);
    let brace_id = crate::js::s(c.get("brace")).to_string();
    let toward =
        if ctype == "splice" { parts[1] } else { parts.iter().copied().find(|&i| built.parts[i].id == brace_id).unwrap_or(parts[1]) };
    if dot(away(toward), r) < -1e-6 && n[2].abs() < 0.9 {
        n = mul(n, -1.0);
        r = cross(u, n);
    }
    FieldView { r, u, n, near: f64::INFINITY, win: [0.0; 4], cut: false }
}

fn loc(p: V3, o: V3, v: &FieldView) -> [f64; 3] {
    let q = sub(p, o);
    [dot(q, v.r), dot(q, v.u), dot(q, v.n)]
}

fn fmt2(v: f64) -> String {
    crate::js::num_to_string(rt(v, 2.0))
}
fn fmt1(v: f64) -> String {
    crate::js::num_to_string(r1(v))
}
fn join2(a: f64, b: f64, c: f64) -> String {
    format!("{},{},{}", fmt2(a), fmt2(b), fmt2(c))
}

/// `fieldTypes(state, built, marks)`.
pub fn field_types(state: &crate::store::State, built: &Built, marks: &Marks) -> Vec<FieldGroup> {
    let mut groups: Vec<(String, FieldGroup)> = Vec::new();
    let conns: Vec<Value> = state
        .field_value("connections")
        .map(|c| match c.as_ref() {
            Value::Array(a) => a.clone(),
            _ => Vec::new(),
        })
        .unwrap_or_default();
    for c in &conns {
        if crate::js::s(c.get("type")) == "baseplate" {
            continue;
        }
        let ids: Vec<Option<String>> = members_of_v(c).into_iter().map(|v| v.map(crate::js::to_js_string)).collect();
        let mut parts: Vec<usize> = Vec::new();
        let mut missing = false;
        for id in &ids {
            match id.as_deref().and_then(|s| built.by_id.get(s).copied()) {
                Some(i) => parts.push(i),
                None => missing = true,
            }
        }
        if missing {
            continue;
        }
        let cid = crate::js::s(c.get("id")).to_string();
        let plates: Vec<usize> =
            built.parts.iter().enumerate().filter(|(_, p)| p.conn.as_deref() == Some(cid.as_str())).map(|(i, _)| i).collect();
        let bolts: Vec<usize> =
            built.bolts.iter().enumerate().filter(|(_, b)| b.conn.as_deref() == Some(cid.as_str())).map(|(i, _)| i).collect();
        if parts.iter().any(|&i| built.parts.get(i).is_none()) || (bolts.is_empty() && plates.is_empty()) {
            continue;
        }
        let field_welds: Vec<usize> = built
            .welds
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                if w.conn.as_deref() != Some(cid.as_str()) {
                    return false;
                }
                let mut seen: Vec<Option<String>> = Vec::new();
                for id in &w.between {
                    let a = marks.asm_of(id).map(str::to_string);
                    if !seen.contains(&a) {
                        seen.push(a);
                    }
                }
                seen.len() > 1
            })
            .map(|(i, _)| i)
            .collect();
        if bolts.is_empty() && field_welds.is_empty() {
            continue;
        }
        let o = middle(built, &bolts, &plates);
        let main = main_view(built, c, &parts, &plates, o);
        let axes = [main.r, main.u, main.n];
        // the key: the same parts, plates, bolts and field welds as seen from the joint
        let pv: Vec<Value> = parts
            .iter()
            .map(|&pi| {
                let p: &Part = &built.parts[pi];
                let proj = |v: V3| -> Vec<Value> { axes.iter().map(|e| fs(rt(dot(v, *e).abs(), 0.02))).collect() };
                let l = loc(p.frame.o, o, &main);
                let loc_key: Vec<Value> =
                    (0..3).map(|i| if dot(p.frame.x, axes[i]).abs() > 0.02 { Value::from(0) } else { num(l[i]) }).collect();
                json!([p.profile_name.as_str(), Value::Array(proj(p.frame.x)), Value::Array(proj(p.frame.u)), Value::Array(loc_key)])
            })
            .collect();
        let plv: Vec<Value> = plates
            .iter()
            .map(|&i| {
                let p = &built.parts[i];
                let mut corners: Vec<String> = crate::plate_shape::world_corners(&crate::solidview::part_value(p))
                    .into_iter()
                    .map(|q| {
                        let l = loc(q, o, &main);
                        join2(l[0], l[1], l[2])
                    })
                    .collect();
                corners.sort();
                let mut e: Vec<Value> = vec![Value::from(p.profile_name.as_str()), Value::from(p.material.as_str())];
                e.extend(corners.into_iter().map(Value::from));
                Value::Array(e)
            })
            .collect();
        let mut bv: Vec<String> = bolts
            .iter()
            .map(|&i| {
                let b = &built.bolts[i];
                let l = loc(b.head, o, &main);
                format!(
                    "{},{},{},{},{},{}",
                    crate::js::num_to_string(b.d),
                    crate::js::num_to_string(b.length),
                    b.grade.as_str(),
                    fmt2(l[0]),
                    fmt2(l[1]),
                    fmt2(l[2])
                )
            })
            .collect();
        bv.sort();
        let bv: Vec<Value> = bv.into_iter().map(Value::from).collect();
        let fwv: Vec<Value> = field_welds.iter().map(|&i| fs(built.welds[i].size)).collect();
        let key = crate::js::stringify(&json!([
            crate::js::s(c.get("type")),
            Value::Array(pv),
            Value::Array(plv),
            Value::Array(bv),
            Value::Array(fwv)
        ]));
        let ab: Vec<String> = parts
            .iter()
            .map(|&pi| {
                let p = &built.parts[pi];
                let asm = marks.asm_of(&p.id).and_then(|m| marks.asm_mark(m)).filter(|s| !s.is_empty());
                asm.map(str::to_string).or_else(|| marks.part_mark(&p.id).filter(|s| !s.is_empty()).map(str::to_string)).unwrap_or_default()
            })
            .collect();
        let place = ab.join("|");
        if let Some(g) = groups.iter_mut().find(|x| x.0 == key) {
            g.1.count += 1.0;
            match g.1.at.iter_mut().find(|x| x.0 == place) {
                Some(e) => e.1 += 1.0,
                None => g.1.at.push((place, 1.0)),
            }
            continue;
        }
        groups.push((
            key,
            FieldGroup {
                kind: crate::js::s(c.get("type")).to_string(),
                conn: c.clone(),
                count: 1.0,
                at: vec![(place, 1.0)],
                places: Vec::new(),
                o,
                main,
                side: None,
                parts,
                plates,
                bolts,
                field_welds,
                solids: Vec::new(),
            },
        ));
    }
    let order = ["endplate", "sheartab", "splice", "mitre", "gusset"];
    let idx = |t: &str| -> f64 { order.iter().position(|x| *x == t).map_or(-1.0, |i| i as f64) };
    let mut out: Vec<FieldGroup> = groups.into_iter().map(|x| finish(x.1, built)).collect();
    out.sort_by(|p, q| {
        let c = idx(&p.kind) - idx(&q.kind);
        if c == 0.0 || c.is_nan() { crate::js::ord(q.count - p.count) } else { crate::js::ord(c) }
    });
    out
}

/// The windows of the two views and the solids to draw.
fn finish(mut g: FieldGroup, built: &Built) -> FieldGroup {
    let mut solids: Vec<Solid> = Vec::new();
    for &i in &g.parts {
        solids.push(part_solid(&built.parts[i]));
    }
    for &i in &g.plates {
        solids.push(part_solid(&built.parts[i]));
    }
    for &i in &g.bolts {
        solids.extend(bolt_solids(&built.bolts[i]));
    }
    let mut joint: Vec<V3> = Vec::new();
    for &i in &g.plates {
        joint.extend(crate::plate_shape::world_corners(&crate::solidview::part_value(&built.parts[i])));
    }
    for &i in &g.bolts {
        let b = &built.bolts[i];
        joint.push(b.head);
        joint.push(add(b.head, mul(b.axis, b.length)));
    }
    let mut pts: Vec<V3> = joint.clone();
    let deep = g
        .parts
        .iter()
        .map(|&i| {
            let p = &built.parts[i];
            p.profile.depth.max(p.profile.width)
        })
        .fold(f64::NEG_INFINITY, f64::max);
    for &pi in &g.parts {
        let p = &built.parts[pi];
        let x = max0min(p.length, dot(sub(g.o, p.frame.o), p.frame.x));
        for u in [-1.0f64, 1.0] {
            for v in [-1.0f64, 1.0] {
                pts.push(to_world(&p.frame, x, u * p.profile.width / 2.0, v * p.profile.depth / 2.0, p.voff));
            }
        }
    }
    let win = |v: &FieldView| -> [f64; 4] {
        let m = if g.kind == "splice" { 60.0 } else { 60.0f64.max(0.3 * deep) };
        let xs: Vec<f64> = pts.iter().map(|p| dot(sub(*p, g.o), v.r)).collect();
        let ys: Vec<f64> = pts.iter().map(|p| dot(sub(*p, g.o), v.u)).collect();
        let xmin = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let xmax = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let ymin = ys.iter().copied().fold(f64::INFINITY, f64::min);
        let ymax = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        [xmin - m, xmax + m, ymin - m, ymax + m]
    };
    let (r, u, n) = (g.main.r, g.main.u, g.main.n);
    let mut side: Option<FieldView> = None;
    if g.kind == "endplate" || g.kind == "mitre" {
        let mut out = f64::NEG_INFINITY;
        for &i in &g.bolts {
            let b = &built.bolts[i];
            let e = add(b.head, mul(b.axis, b.length));
            out = out.max(dot(sub(b.head, g.o), r)).max(dot(sub(e, g.o), r));
        }
        if g.kind == "endplate" {
            side = Some(FieldView { r: mul(n, -1.0), u, n: r, near: out + 25.0, win: [0.0; 4], cut: true });
        }
    } else if g.kind == "sheartab" {
        let near = g.bolts.iter().map(|&i| built.bolts[i].d).fold(f64::NEG_INFINITY, f64::max);
        side = Some(FieldView { r, u: mul(n, -1.0), n: u, near, win: [0.0; 4], cut: true });
    } else if g.kind == "splice" {
        side = Some(FieldView { r, u: mul(n, -1.0), n: u, near: f64::INFINITY, win: [0.0; 4], cut: false });
    }
    // a beam on a column's web: the column's near flange would hide the joint, so it is cut away
    let near = if is_beam_end_v(&g.conn) {
        let col = crate::js::s(g.conn.get("column")).to_string();
        built
            .get(&col)
            .filter(|p| dot(p.frame.u, r).abs() > 0.7)
            .map(|_| joint.iter().map(|p| dot(sub(*p, g.o), n)).fold(f64::NEG_INFINITY, f64::max) + 10.0)
            .unwrap_or(f64::INFINITY)
    } else {
        f64::INFINITY
    };
    let mut main = g.main.clone();
    main.near = near;
    main.win = win(&main);
    let side = side.map(|mut s| {
        s.win = win(&s);
        s
    });
    g.solids = solids;
    g.side = side;
    // places: sorted by count, descending (stable)
    let at = g.at.clone();
    let mut places: Vec<FieldPlace> = at
        .iter()
        .map(|(k, n)| {
            let mut it = k.split('|');
            let a = it.next().unwrap_or("").to_string();
            let b = it.next().map(str::to_string);
            FieldPlace { a, b, n: *n }
        })
        .collect();
    places.sort_by(|a, b| crate::js::ord(b.n - a.n));
    g.places = places;
    g.main = main;
    g
}

fn max0min(a: f64, b: f64) -> f64 {
    crate::js::max(0.0, crate::js::min(a, b))
}

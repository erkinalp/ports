//! family-edit.js — what the family editor does to a recipe (0.6 DC.114, session bim-families_PART_2; the JavaScript
//! 0.16.0 `app/family-edit.js`). No DOM.
//!
//! Every function takes a recipe (family-model.js format) and returns { ok, fam } with a changed copy, or { ok: false,
//! error: { key, fill } }; the recipe passed in is never changed. Nothing here writes IFC: the editor saves through
//! family-ops.js saveFamily (one undo step).
//!
//! Ported in this slice (BIM-003, 1/2): `names`, `usesOf`, the parameter editor (`addParam`, `freeParamKey`,
//! `removeParam`, `renameParam`, `setParam`), the reference-plane editor (`planeUses`, `freePlaneName`, `addPlane`,
//! `setPlane`, `removePlane`), the solid editor (`addSolid`, `removeSolid`, `duplicateSolid`, `setSolid`,
//! `setSolidArray`), the Boolean editor (`operands`, `addBoolean`, `removeBoolean`, `setBoolean`) and the connector
//! editor (`addConnector`, `setFixture`, `removeConnector`, `setConnector`).
//!
//! Remaining for slice 2/2 (BIM-004): the hotspots (`addHotspot`, `removeHotspot`, `setHotspot`, `dragHotspot`), the
//! nested parts (`addPart`, `removePart`, `setPart`), the 2D symbol editor (`addSymbolPart`, `addHexagon`,
//! `removeSymbolPart`, `duplicateSymbolPart`, `setSymbolPart`, `setSymbolArray`, `setSymbolMode`, `moveSymbolPoint`),
//! the sketch points (`pointsOf`, `snap`, `cycleArc`, `movePoint`, `insertPoint`, `removePoint`, `setBulge`) and the
//! handles / drag solver (`boundsOf`, `sizeHandles`, `solidHandles`, `inputsOf`, `solve1`, `hotspotHandles`, `dragHandle`,
//! `fieldValue`).
//!
//! Deviations from the JavaScript: on a `checked` refusal the JavaScript result carries `fam` (the mutated recipe that
//! no longer reads); here `fam` is `None` on any failure, because an unreadable recipe is not a `Family`. On
//! `setParam`'s cycle refusal and `setSolidArray`'s array-count refusal the recipe still reads, so `fam` is kept.
//! `setSolid` applies its patch to the recipe's JSON and reads it back, so a key the reader does not know is dropped
//! rather than kept as the JavaScript copy keeps it. `freeParamKey` / `freePlaneName` stop after 1,000,000 tries where
//! the JavaScript loop would not end for a base that can never make a name.

use serde_json::{Map, Value as J};

use cc_cad::expr;

use crate::family_model as fm;
use crate::family_model::{
    Connector, EvalCtx, FamErr, Family, Param, ParamValue, Plane, ProfilePt, Solid, SolidArray, clean_value, connector_dir,
    evaluate_family, field_axis, is_word_kind, plane_names, read_family, style_of,
};
use crate::family_symbol::SymPart;
use crate::js;

/// The `{ ok, fam, error, id, name }` an editor function returns. On a failure the error is the first `{ key, fill }`.
#[derive(Clone, Debug, Default)]
pub struct EditResult {
    pub ok: bool,
    pub fam: Option<Family>,
    pub error: Option<FamErr>,
    pub id: Option<String>,
    pub name: Option<String>,
}
impl EditResult {
    /// The result as the JavaScript object (`{ ok, fam }`, `{ ok: false, error }`, plus `id` / `name` where the
    /// function returns one).
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("ok".into(), J::Bool(self.ok));
        if self.ok {
            if let Some(f) = &self.fam {
                m.insert("fam".into(), f.to_json());
            }
        } else {
            if let Some(e) = &self.error {
                m.insert("error".into(), e.to_json());
            }
            if let Some(f) = &self.fam {
                m.insert("fam".into(), f.to_json());
            }
        }
        if let Some(i) = &self.id {
            m.insert("id".into(), J::String(i.clone()));
        }
        if let Some(n) = &self.name {
            m.insert("name".into(), J::String(n.clone()));
        }
        J::Object(m)
    }
}

fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn mk_err(key: &str, kv: &[(&str, J)]) -> FamErr {
    let mut m = Map::new();
    for (k, v) in kv {
        m.insert((*k).into(), v.clone());
    }
    FamErr { key: key.into(), fill: J::Object(m) }
}
fn err(key: &str) -> EditResult {
    EditResult { ok: false, error: Some(mk_err(key, &[])), ..EditResult::default() }
}
fn err_fill(key: &str, kv: &[(&str, J)]) -> EditResult {
    EditResult { ok: false, error: Some(mk_err(key, kv)), ..EditResult::default() }
}
fn done(f: Family) -> EditResult {
    EditResult { ok: true, fam: Some(f), error: None, id: None, name: None }
}

/// `String(v ?? '')`
fn js_string(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(x) => cc_cad::js::to_js_string(x),
    }
}
fn truthy(v: &J) -> bool {
    cc_cad::js::truthy(Some(v))
}
fn is_js_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | '\u{20}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
/// `s.replace(/\s+/g, ' ').trim()`
fn collapse_ws(s: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    let mut started = false;
    for c in s.chars() {
        if is_js_space(c) {
            if started {
                pending = true;
            }
        } else {
            if pending {
                out.push(' ');
                pending = false;
            }
            out.push(c);
            started = true;
        }
    }
    out
}
fn where3(list: &[String]) -> String {
    list.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
}
fn who(name: Option<&str>, id: &str) -> String {
    match name {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => id.to_string(),
    }
}
fn solid_who(s: &Solid) -> String {
    who(s.name.as_deref(), &s.id)
}
fn conn_who(c: &Connector) -> String {
    who(c.name.as_deref(), &c.id)
}
/// `MATERIAL_RE` = /^[A-Za-z0-9][A-Za-z0-9_.:-]{0,63}$/.
fn material_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b.first().is_some_and(u8::is_ascii_alphanumeric)
        && b.get(1..).is_some_and(|r| r.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'-')))
}

/// `checked(f)`: the copy read back by the untrusted reader (`readFamily`, without its `sizes`), so the editor never
/// keeps a recipe the model would refuse.
fn checked(f: Family) -> EditResult {
    let r = read_back(&f);
    match r {
        Ok(()) => done(f),
        Err(er) => EditResult { ok: false, fam: None, error: Some(er), id: None, name: None },
    }
}
fn read_back(f: &Family) -> Result<(), FamErr> {
    let mut j = f.to_json();
    if let Some(m) = j.as_object_mut() {
        m.remove("sizes");
    }
    let r = read_family(&j);
    if r.ok { Ok(()) } else { Err(r.errors.into_iter().next().unwrap_or_else(|| mk_err("fam.err.notfamily", &[]))) }
}

// ======================================================================================================== names
/// `names(fam)`: the names an expression may use — the parameters (words are not in expressions), then
/// `WallThickness` / `Face` on a hosted family.
pub fn names(fam: &Family) -> Vec<String> {
    let mut out: Vec<String> = fam.params.iter().filter(|p| !is_word_kind(&p.kind)).map(|p| p.key.clone()).collect();
    if fam.host == "wall" {
        out.extend(fm::CONTEXT_NAMES.iter().map(|s| (*s).to_string()));
    }
    out
}

/// Every expression field of a solid as `[field label, text]` (the labels of a profile point's u and v repeat, as
/// `exprFields` does).
fn expr_fields(s: &Solid) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if let Some(v) = &s.visible {
        out.push(("visible".into(), v.clone()));
    }
    if let Some(a) = &s.array {
        for (k, v) in [("count", &a.count), ("dx", &a.dx), ("dy", &a.dy), ("dz", &a.dz)] {
            out.push((format!("array {k}"), v.clone()));
        }
    }
    if s.op == "box" {
        if let Some(b) = &s.box_ {
            for (i, k) in ["x0", "y0", "z0", "x1", "y1", "z1"].iter().enumerate() {
                out.push(((*k).to_string(), b.get(i).cloned().unwrap_or_default()));
            }
        }
    } else if s.op == "extrude" || s.op == "revolve" {
        out.push(("at".into(), s.at.clone().unwrap_or_default()));
        if let Some(pr) = &s.profile {
            for (i, p) in pr.iter().enumerate() {
                out.push((format!("profile {}", i + 1), p.u.clone()));
                out.push((format!("profile {}", i + 1), p.v.clone()));
            }
        }
        if s.op == "extrude" {
            out.push(("depth".into(), s.depth.clone().unwrap_or_default()));
        } else {
            if let Some(ax) = &s.axis {
                for (i, a) in ax.iter().enumerate() {
                    out.push((format!("axis {}", i + 1), a.clone()));
                }
            }
            out.push(("angle".into(), s.angle.clone().unwrap_or_default()));
        }
    } else {
        if let Some(pa) = &s.path {
            for (i, p) in pa.iter().enumerate() {
                for x in p.iter() {
                    out.push((format!("path {}", i + 1), x.clone()));
                }
            }
        }
        out.push(("radius".into(), s.radius.clone().unwrap_or_default()));
    }
    out
}

/// Apply `f` to every expression text of a solid, in `exprFields` order.
fn for_each_solid_expr(s: &mut Solid, f: &mut dyn FnMut(&mut String)) {
    if let Some(v) = &mut s.visible {
        f(v);
    }
    if let Some(a) = &mut s.array {
        f(&mut a.count);
        f(&mut a.dx);
        f(&mut a.dy);
        f(&mut a.dz);
    }
    if s.op == "box" {
        if let Some(b) = &mut s.box_ {
            for x in b.iter_mut() {
                f(x);
            }
        }
    } else if s.op == "extrude" || s.op == "revolve" {
        if let Some(a) = &mut s.at {
            f(a);
        }
        if let Some(pr) = &mut s.profile {
            for p in pr.iter_mut() {
                f(&mut p.u);
                f(&mut p.v);
            }
        }
        if s.op == "extrude" {
            if let Some(d) = &mut s.depth {
                f(d);
            }
        } else {
            if let Some(ax) = &mut s.axis {
                for a in ax.iter_mut() {
                    f(a);
                }
            }
            if let Some(a) = &mut s.angle {
                f(a);
            }
        }
    } else {
        if let Some(pa) = &mut s.path {
            for p in pa.iter_mut() {
                for x in p.iter_mut() {
                    f(x);
                }
            }
        }
        if let Some(r) = &mut s.radius {
            f(r);
        }
    }
}

/// Every expression field of a symbol part as `[label, text]` (`symFields`).
fn sym_fields(p: &SymPart) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (k, v) in [("visible", &p.visible), ("pen", &p.pen), ("zmin", &p.zmin), ("zmax", &p.zmax), ("rot", &p.rot)] {
        if let Some(x) = v {
            out.push((k.to_string(), x.clone()));
        }
    }
    for (k, v) in &p.nums {
        out.push((k.clone(), v.clone()));
    }
    if let Some(a) = &p.array {
        out.push(("array count".into(), a.count.clone()));
        out.push(("array dx".into(), a.dx.clone()));
        out.push(("array dy".into(), a.dy.clone()));
    }
    if p.kind == "poly" {
        if let Some(pts) = &p.pts {
            for (i, pt) in pts.iter().enumerate() {
                out.push((format!("point {}", i + 1), pt[0].clone()));
                out.push((format!("point {}", i + 1), pt[1].clone()));
            }
        }
    }
    out
}

/// Apply `f` to every expression text of a symbol part, in `symFields` order.
fn for_each_sym_expr(p: &mut SymPart, f: &mut dyn FnMut(&mut String)) {
    for x in [&mut p.visible, &mut p.pen, &mut p.zmin, &mut p.zmax, &mut p.rot].into_iter().flatten() {
        f(x);
    }
    for (_, v) in p.nums.iter_mut() {
        f(v);
    }
    if let Some(a) = &mut p.array {
        f(&mut a.count);
        f(&mut a.dx);
        f(&mut a.dy);
    }
    if p.kind == "poly" {
        if let Some(pts) = &mut p.pts {
            for pt in pts.iter_mut() {
                f(&mut pt[0]);
                f(&mut pt[1]);
            }
        }
    }
}

fn uses_name(src: &str, key: &str) -> bool {
    expr::parse(src, None).is_ok_and(|p| p.uses.iter().any(|u| u == key))
}

/// `usesOf(fam, key)`: every field that names a parameter, as the editor lists it (`"s1 x0"`, `"plane Top"`,
/// `"symbol y1 pen"`, `"hotspot h1 at x"`, `"hotspot h1 drives"`, `"part p1 at x"`, `"part p1 a"`, `"Drain x"`).
pub fn uses_of(fam: &Family, key: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in &fam.params {
        if let Some(f) = &p.formula {
            if uses_name(f, key) {
                out.push(p.key.clone());
            }
        }
    }
    for s in &fam.solids {
        let w = solid_who(s);
        for (label, v) in expr_fields(s) {
            if uses_name(&v, key) {
                out.push(format!("{w} {label}"));
            }
        }
    }
    for p in &fam.planes {
        if uses_name(&p.offset, key) {
            out.push(format!("plane {}", p.name));
        }
    }
    if let Some(symbol) = &fam.symbol {
        for p in &symbol.parts {
            for (label, v) in sym_fields(p) {
                if uses_name(&v, key) {
                    out.push(format!("symbol {} {label}", p.id));
                }
            }
        }
    }
    for h in &fam.hotspots {
        for (label, src) in fm::hotspot_exprs(h) {
            if uses_name(&src, key) {
                out.push(format!("hotspot {} {label}", h.id));
            }
        }
        if h.drives == key {
            out.push(format!("hotspot {} drives", h.id));
        }
    }
    for p in &fam.parts {
        for (label, src) in fm::part_exprs(p) {
            if uses_name(&src, key) {
                out.push(format!("part {} {label}", p.id));
            }
        }
        if let Some(vals) = &p.values {
            for (k, v) in vals {
                if uses_name(v, key) || v == key {
                    out.push(format!("part {} {k}", p.id));
                }
            }
        }
    }
    for c in &fam.connectors {
        let w = conn_who(c);
        for k in fm::CONNECTOR_FIELDS {
            let src = match k {
                "x" => &c.x,
                "y" => &c.y,
                "z" => &c.z,
                _ => &c.size,
            };
            if uses_name(src, key) {
                out.push(format!("{w} {k}"));
            }
        }
    }
    out
}

// ======================================================================================================== parameters
fn key_problem(fam: &Family, raw: Option<&J>, except: Option<&str>) -> Option<EditResult> {
    let is_str = matches!(raw, Some(J::String(_)));
    let name = js_string(raw);
    if !is_str || !expr::name_ok(&name) || expr::reserved(&name) || fm::CONTEXT_NAMES.contains(&name.as_str()) {
        return Some(err_fill("fam.err.param", &[("name", jstr(&js::slice16(&name, 40)))]));
    }
    if fam.params.iter().any(|p| p.key == name && Some(p.key.as_str()) != except) {
        return Some(err_fill("fam.err.param", &[("name", jstr(&name))]));
    }
    if fam.planes.iter().any(|p| p.name == name) {
        return Some(err_fill("fam.err.param", &[("name", jstr(&name))]));
    }
    None
}

/// `addParam(fam, { key, kind, value, label })`.
pub fn add_param(fam: &Family, opts: &J) -> EditResult {
    if fam.params.len() >= fm::LIMIT_PARAMS {
        return err_fill("fam.err.toomany", &[("what", jstr("params")), ("n", js::ju(fm::LIMIT_PARAMS))]);
    }
    if let Some(bad) = key_problem(fam, opts.get("key"), None) {
        return bad;
    }
    let key = js_string(opts.get("key"));
    let k = match opts.get("kind") {
        None => "length".to_string(),
        Some(J::String(s)) if fm::PARAM_KINDS.contains(&s.as_str()) => s.clone(),
        _ => "number".to_string(),
    };
    let value = opts.get("value").cloned().unwrap_or_else(|| J::from(0));
    let cv_in: J = if is_word_kind(&k) {
        match &value {
            J::String(_) => value.clone(),
            _ => J::String(if k == "fill" { "none" } else { "" }.to_string()),
        }
    } else {
        value
    };
    let pv = clean_value(&k, Some(&cv_in));
    let mut q = Param { key, kind: k, value: pv, instance: false, label: None, formula: None, min: None, max: None, choices: None };
    let label = opts.get("label").cloned().unwrap_or_else(|| J::String(String::new()));
    if truthy(&label) {
        q.label = Some(js::slice16(&js_string(Some(&label)), fm::LIMIT_NAME));
    }
    let mut f = fam.clone();
    f.params.push(q);
    done(f)
}

/// `freeParamKey(fam, base)`: a free parameter name ("P1", "P2", …).
pub fn free_param_key(fam: &Family, base: &str) -> String {
    for i in 1..=1_000_000u32 {
        let k = format!("{base}{i}");
        if key_problem(fam, Some(&J::String(k.clone())), None).is_none() {
            return k;
        }
    }
    format!("{base}1000001")
}
/// A free parameter name "P1", "P2", … (the default base).
pub fn free_param_key_default(fam: &Family) -> String {
    free_param_key(fam, "P")
}

/// `removeParam(fam, key)`: refused while anything names it; Width / Height on a wall family are its size.
pub fn remove_param(fam: &Family, key: &str) -> EditResult {
    if !fam.params.iter().any(|p| p.key == key) {
        return err_fill("fam.err.noparam", &[("name", jstr(key))]);
    }
    if fam.host == "wall" && (key == "Width" || key == "Height") {
        return err_fill("fam.err.needs", &[("name", jstr(key))]);
    }
    let used = uses_of(fam, key);
    if !used.is_empty() {
        return err_fill("fam.err.paramused", &[("name", jstr(key)), ("where", jstr(&where3(&used)))]);
    }
    let mut f = fam.clone();
    f.params.retain(|p| p.key != key);
    done(f)
}

/// `renameParam(fam, from, to)`: every expression follows (through symbols, hotspots, parts, connectors and sizes).
pub fn rename_param(fam: &Family, from: &str, to: &str) -> EditResult {
    if from == to {
        return done(fam.clone());
    }
    if !fam.params.iter().any(|p| p.key == from) {
        return err_fill("fam.err.noparam", &[("name", jstr(from))]);
    }
    if fam.host == "wall" && (from == "Width" || from == "Height") {
        return err_fill("fam.err.needs", &[("name", jstr(from))]);
    }
    if let Some(bad) = key_problem(fam, Some(&J::String(to.to_string())), Some(from)) {
        return bad;
    }
    let mut f = fam.clone();
    for p in &mut f.params {
        if p.key == from {
            p.key = to.to_string();
        }
        if let Some(formula) = &mut p.formula {
            *formula = expr::rename_in(formula, from, to);
        }
    }
    for s in &mut f.solids {
        for_each_solid_expr(s, &mut |x| *x = expr::rename_in(x, from, to));
    }
    for p in &mut f.planes {
        p.offset = expr::rename_in(&p.offset, from, to);
    }
    if let Some(symbol) = &mut f.symbol {
        for p in &mut symbol.parts {
            for_each_sym_expr(p, &mut |x| *x = expr::rename_in(x, from, to));
            if p.fill.as_deref() == Some(from) {
                p.fill = Some(to.to_string());
            }
            if p.kind == "text" {
                if let Some(t) = &p.text {
                    p.text = Some(t.replace(&format!("{{{from}}}"), &format!("{{{to}}}")));
                }
            }
        }
    }
    for s in &mut f.solids {
        if s.material.as_deref() == Some(from) {
            s.material = Some(to.to_string());
        }
    }
    for h in &mut f.hotspots {
        for x in h.at.iter_mut() {
            *x = expr::rename_in(x, from, to);
        }
        if let Some(t) = &mut h.to {
            for x in t.iter_mut() {
                *x = expr::rename_in(x, from, to);
            }
        }
        if h.drives == from {
            h.drives = to.to_string();
        }
    }
    for p in &mut f.parts {
        for x in p.at.iter_mut() {
            *x = expr::rename_in(x, from, to);
        }
        if let Some(r) = &p.rot {
            p.rot = Some(expr::rename_in(r, from, to));
        }
        if let Some(v) = &p.visible {
            p.visible = Some(expr::rename_in(v, from, to));
        }
        if let Some(vals) = &mut p.values {
            for (_, v) in vals.iter_mut() {
                if v == from {
                    *v = to.to_string();
                } else if expr::parses(v) {
                    *v = expr::rename_in(v, from, to);
                }
            }
        }
    }
    for c in &mut f.connectors {
        for x in [&mut c.x, &mut c.y, &mut c.z, &mut c.size] {
            *x = expr::rename_in(x, from, to);
        }
    }
    if let Some(sizes) = &mut f.sizes {
        for z in sizes.iter_mut() {
            if let Some(i) = z.values.iter().position(|(k, _)| k == from) {
                let (_, v) = z.values.remove(i);
                // z.values[to] = z.values[from]; delete z.values[from] — the new key lands at the end
                z.values.push((to.to_string(), v));
            }
        }
    }
    done(f)
}

/// `setParam(fam, key, { kind, value, instance, label, formula })`.
pub fn set_param(fam: &Family, key: &str, patch: &J) -> EditResult {
    let patch_obj: Map<String, J> = match patch {
        J::Object(m) => m.clone(),
        _ => Map::new(),
    };
    let mut f = fam.clone();
    let Some(pidx) = f.params.iter().position(|p| p.key == key) else {
        return err_fill("fam.err.noparam", &[("name", jstr(key))]);
    };
    if let Some(J::String(nk)) = patch_obj.get("kind") {
        if fm::PARAM_KINDS.contains(&nk.as_str()) {
            let was_word = is_word_kind(&f.params[pidx].kind);
            let now_word = is_word_kind(nk);
            if was_word != now_word {
                let used = uses_of(fam, key);
                let has_formula = f.params[pidx].formula.is_some();
                if now_word && (!used.is_empty() || has_formula) {
                    let list = if used.is_empty() { vec![key.to_string()] } else { used };
                    return err_fill("fam.err.paramused", &[("name", jstr(key)), ("where", jstr(&where3(&list)))]);
                }
                let pv = if nk == "fill" {
                    ParamValue::Word("none".into())
                } else if now_word {
                    ParamValue::Word(String::new())
                } else {
                    ParamValue::Num(0.0)
                };
                f.params[pidx].value = pv;
                f.params[pidx].formula = None;
            }
            f.params[pidx].kind = nk.clone();
            let cur = f.params[pidx].value.to_json();
            f.params[pidx].value = clean_value(nk, Some(&cur));
        }
    }
    if let Some(vv) = patch_obj.get("value") {
        let kind = f.params[pidx].kind.clone();
        if is_word_kind(&kind) {
            f.params[pidx].value = clean_value(&kind, Some(vv));
            let empty = matches!(&f.params[pidx].value, ParamValue::Word(s) if s.is_empty());
            if kind == "material" && truthy(vv) && empty {
                return err_fill("fam.err.value", &[("name", jstr(key))]);
            }
        } else {
            let v = cc_cad::js::to_number(vv);
            if !v.is_finite() || v.abs() > fm::LIMIT_VALUE {
                return err_fill("fam.err.value", &[("name", jstr(key))]);
            }
            f.params[pidx].value = clean_value(&kind, Some(&js::jn(v)));
        }
    }
    if let Some(iv) = patch_obj.get("instance") {
        if truthy(iv) {
            let has_formula = f.params[pidx].formula.is_some();
            if has_formula || (f.host == "wall" && (key == "Width" || key == "Height")) {
                return err_fill("fam.err.instance", &[("name", jstr(key))]);
            }
            f.params[pidx].instance = true;
        } else {
            f.params[pidx].instance = false;
        }
    }
    if let Some(lv) = patch_obj.get("label") {
        let raw = if matches!(lv, J::Null) { String::new() } else { js_string(Some(lv)) };
        let l = js::slice16(&collapse_ws(&raw), fm::LIMIT_NAME);
        if l.is_empty() {
            f.params[pidx].label = None;
        } else {
            f.params[pidx].label = Some(l);
        }
    }
    if let Some(fv) = patch_obj.get("formula") {
        let src = if matches!(fv, J::Null) { String::new() } else { js::trim(&js_string(Some(fv))).to_string() };
        if src.is_empty() {
            f.params[pidx].formula = None;
        } else {
            if fam.host == "wall" && (key == "Width" || key == "Height") {
                return err_fill("fam.err.needs", &[("name", jstr(key))]);
            }
            let allowed: Vec<String> = names(&f).into_iter().filter(|n| n != key).collect();
            match expr::parse(&src, Some(&allowed)) {
                Ok(_) => f.params[pidx].formula = Some(src),
                Err(er) => return err_fill("fam.err.unknown", &[("where", jstr(key)), ("why", jstr(&er.message))]),
            }
        }
    }
    let r = checked(f);
    if r.ok && patch_obj.contains_key("formula") {
        if let Some(fam2) = &r.fam {
            let ctx = EvalCtx { wall_thickness: Some(140.0), ..EvalCtx::default() };
            if let Err(er) = evaluate_family(fam2, None, &ctx) {
                // a formula that depends on itself is refused at once (other problems show in the preview)
                if er.key == "fam.err.cycle" {
                    return EditResult { ok: false, fam: r.fam.clone(), error: Some(er), id: None, name: None };
                }
            }
        }
    }
    r
}

// ======================================================================================================== reference planes
/// Where a plane is used: `"Top z1"`, as `usesOf` says it.
pub fn plane_uses(fam: &Family, name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in &fam.solids {
        let w = solid_who(s);
        for (label, v) in expr_fields(s) {
            if uses_name(&v, name) {
                out.push(format!("{w} {label}"));
            }
        }
    }
    out
}

/// A free plane name: "Plane1", "Plane2", …
pub fn free_plane_name(fam: &Family) -> String {
    for i in 1..=1_000_000u32 {
        let k = format!("Plane{i}");
        if key_problem(fam, Some(&J::String(k.clone())), None).is_none() {
            return k;
        }
    }
    "Plane1000001".into()
}

fn plane_name_problem(fam: &Family, name: &str, except: Option<&str>) -> Option<EditResult> {
    if !expr::name_ok(name) || js::len16(name) > 40 || expr::reserved(name) || fm::CONTEXT_NAMES.contains(&name) {
        return Some(err_fill("fam.err.plane", &[("name", jstr(&js::slice16(name, 40)))]));
    }
    if fam.params.iter().any(|p| p.key == name) {
        return Some(err_fill("fam.err.planetaken", &[("name", jstr(name))]));
    }
    if fam.planes.iter().any(|p| p.name == name && Some(p.name.as_str()) != except) {
        return Some(err_fill("fam.err.planetaken", &[("name", jstr(name))]));
    }
    None
}

/// `addPlane(fam, { name, axis, offset })`: a reference plane; the result carries the plane's name.
pub fn add_plane(fam: &Family, opts: &J) -> EditResult {
    if fam.planes.len() >= fm::LIMIT_PLANES {
        return err_fill("fam.err.toomany", &[("what", jstr("planes")), ("n", js::ju(fm::LIMIT_PLANES))]);
    }
    let raw_name = opts.get("name");
    let name_str = if raw_name.is_some_and(truthy) { js_string(raw_name) } else { String::new() };
    let trimmed = js::trim(&name_str).to_string();
    let n = if trimmed.is_empty() { free_plane_name(fam) } else { trimmed };
    if let Some(bad) = plane_name_problem(fam, &n, None) {
        return bad;
    }
    let axis = match opts.get("axis") {
        Some(J::String(s)) if matches!(s.as_str(), "x" | "y" | "z") => s.clone(),
        _ => "z".to_string(),
    };
    let off_raw = match opts.get("offset") {
        None => String::new(),
        Some(v) => js::trim(&js_string(Some(v))).to_string(),
    };
    let offset = if off_raw.is_empty() { "0".to_string() } else { off_raw };
    let mut f = fam.clone();
    f.planes.push(Plane { name: n.clone(), axis, offset });
    let mut r = checked(f);
    r.name = Some(n);
    r
}

/// `setPlane(fam, name, { name, axis, offset })`: rename (its uses follow), axis (refused while used), offset.
pub fn set_plane(fam: &Family, name: &str, patch: &J) -> EditResult {
    let patch_obj: Map<String, J> = match patch {
        J::Object(m) => m.clone(),
        _ => Map::new(),
    };
    let mut f = fam.clone();
    let Some(pidx) = f.planes.iter().position(|p| p.name == name) else {
        return err_fill("fam.err.noplane", &[("name", jstr(name))]);
    };
    if let Some(ov) = patch_obj.get("offset") {
        let src = js::trim(&js_string(Some(ov))).to_string();
        let ns = names(&f);
        match expr::parse(&src, Some(&ns)) {
            Ok(_) => f.planes[pidx].offset = src,
            Err(er) => return err_fill("fam.err.unknown", &[("where", jstr(name)), ("why", jstr(&er.message))]),
        }
    }
    if let Some(J::String(av)) = patch_obj.get("axis") {
        if matches!(av.as_str(), "x" | "y" | "z") && av != &f.planes[pidx].axis {
            let used = plane_uses(&f, name);
            if !used.is_empty() {
                return err_fill("fam.err.planeused", &[("name", jstr(name)), ("where", jstr(&where3(&used)))]);
            }
            f.planes[pidx].axis = av.clone();
        }
    }
    if let Some(nv) = patch_obj.get("name") {
        let to = js::trim(&js_string(Some(nv))).to_string();
        if to != name {
            if let Some(bad) = plane_name_problem(&f, &to, Some(name)) {
                return bad;
            }
            for s in &mut f.solids {
                for_each_solid_expr(s, &mut |x| *x = expr::rename_in(x, name, &to));
            }
            f.planes[pidx].name = to;
        }
    }
    checked(f)
}

/// `removePlane(fam, name)`: refused while a solid names it.
pub fn remove_plane(fam: &Family, name: &str) -> EditResult {
    if !fam.planes.iter().any(|p| p.name == name) {
        return err_fill("fam.err.noplane", &[("name", jstr(name))]);
    }
    let used = plane_uses(fam, name);
    if !used.is_empty() {
        return err_fill("fam.err.planeused", &[("name", jstr(name)), ("where", jstr(&where3(&used)))]);
    }
    let mut f = fam.clone();
    f.planes.retain(|p| p.name != name);
    checked(f)
}

// ======================================================================================================== solids
fn free_id(fam: &Family, prefix: &str) -> String {
    let have: Vec<String> = fam.solids.iter().map(|s| s.id.clone()).chain(fam.booleans.iter().map(|b| b.id.clone())).collect();
    for i in 1..=1_000_000u32 {
        let k = format!("{prefix}{i}");
        if !have.contains(&k) {
            return k;
        }
    }
    format!("{prefix}1000001")
}

struct Frame {
    w: String,
    d: String,
    h: String,
    hosted: bool,
}
/// Where a new solid starts: inside the family's size when it has Width / Depth / Height, else a 300 mm block.
fn frame_of(fam: &Family) -> Frame {
    let has = |k: &str| fam.params.iter().any(|p| p.key == k);
    Frame {
        w: if has("Width") { "Width".into() } else { "300".into() },
        d: if has("Depth") {
            "Depth".into()
        } else if fam.host == "wall" {
            "WallThickness".into()
        } else {
            "300".into()
        },
        h: if has("Height") { "Height".into() } else { "300".into() },
        hosted: fam.host == "wall",
    }
}
fn pt(u: &str, v: &str) -> ProfilePt {
    ProfilePt { u: u.to_string(), v: v.to_string(), bulge: 0.0 }
}

/// `addSolid(fam, op)`: a new box / extrusion / revolve / sweep; the result carries its id.
pub fn add_solid(fam: &Family, op: &str) -> EditResult {
    if !fm::SOLID_OPS.contains(&op) {
        return err_fill("fam.err.solid", &[("id", jstr(op))]);
    }
    if fam.solids.len() >= fm::LIMIT_SOLIDS {
        return err_fill("fam.err.toomany", &[("what", jstr("solids")), ("n", js::ju(fm::LIMIT_SOLIDS))]);
    }
    let mut f = fam.clone();
    let id = free_id(&f, "s");
    let fr = frame_of(&f);
    let half = |x: &str| format!("({x} / 2)");
    let style = if op == "sweep" { "metal" } else { "solid" };
    let s = if op == "box" {
        let box_ = if fr.hosted {
            ["0".into(), format!("(-{} / 2)", fr.d), "0".into(), fr.w.clone(), half(&fr.d), fr.h.clone()]
        } else {
            [format!("(-{} / 2)", fr.w), "0".into(), "0".into(), half(&fr.w), fr.d.clone(), fr.h.clone()]
        };
        Solid { id: id.clone(), op: "box".into(), style: style.into(), box_: Some(box_), ..Solid::default() }
    } else if op == "extrude" {
        Solid {
            id: id.clone(),
            op: "extrude".into(),
            style: style.into(),
            plane: Some("xy".into()),
            at: Some("0".into()),
            profile: Some(vec![pt("0", "0"), pt("200", "0"), pt("200", "200"), pt("0", "200")]),
            depth: Some("100".into()),
            ..Solid::default()
        }
    } else if op == "revolve" {
        Solid {
            id: id.clone(),
            op: "revolve".into(),
            style: style.into(),
            plane: Some("xz".into()),
            at: Some("0".into()),
            profile: Some(vec![pt("0", "0"), pt("150", "0"), pt("100", "300"), pt("0", "300")]),
            axis: Some(["0".into(), "0".into(), "0".into(), "1".into()]),
            angle: Some("360".into()),
            ..Solid::default()
        }
    } else {
        Solid {
            id: id.clone(),
            op: "sweep".into(),
            style: style.into(),
            path: Some(vec![
                ["0".into(), "0".into(), "0".into()],
                ["0".into(), "0".into(), "300".into()],
                ["300".into(), "0".into(), "300".into()],
            ]),
            radius: Some("15".into()),
            ..Solid::default()
        }
    };
    f.solids.push(s);
    let mut r = checked(f);
    r.id = Some(id);
    r
}

/// `removeSolid(fam, id)`: its Booleans go too, and the Booleans that used them; the last solid is kept.
pub fn remove_solid(fam: &Family, id: &str) -> EditResult {
    if !fam.solids.iter().any(|s| s.id == id) {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    }
    if fam.solids.len() == 1 {
        return err("fam.err.nosolids");
    }
    let mut f = fam.clone();
    f.solids.retain(|s| s.id != id);
    let mut gone: Vec<String> = vec![id.to_string()];
    loop {
        let mut more = false;
        for b in &f.booleans {
            if !gone.contains(&b.id) && (gone.contains(&b.a) || gone.contains(&b.b)) {
                gone.push(b.id.clone());
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    f.booleans.retain(|b| !gone.contains(&b.id));
    checked(f)
}

/// `duplicateSolid(fam, id)`: the copy lands right after the solid, with a free id.
pub fn duplicate_solid(fam: &Family, id: &str) -> EditResult {
    let Some(s) = fam.solids.iter().find(|s| s.id == id) else {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    };
    if fam.solids.len() >= fm::LIMIT_SOLIDS {
        return err_fill("fam.err.toomany", &[("what", jstr("solids")), ("n", js::ju(fm::LIMIT_SOLIDS))]);
    }
    let mut f = fam.clone();
    let nid = free_id(&f, "s");
    let mut c = s.clone();
    c.id = nid.clone();
    match f.solids.iter().position(|x| x.id == id) {
        Some(idx) => f.solids.insert(idx + 1, c),
        None => return err_fill("fam.err.solid", &[("id", jstr(id))]),
    }
    let mut r = checked(f);
    r.id = Some(nid);
    r
}

/// `setSolid(fam, id, patch)`: name, style, detail, material, plane, visible and the op's fields (numbers or
/// expressions). A field that does not read is refused, naming it.
pub fn set_solid(fam: &Family, id: &str, patch: &J) -> EditResult {
    let Some(raw_solid) = fam.solids.iter().find(|s| s.id == id) else {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    };
    let patch_obj = match patch {
        J::Object(m) => m.clone(),
        _ => return checked(fam.clone()),
    };
    let mut j = fam.to_json();
    let idx =
        j.get("solids").and_then(|v| v.as_array()).and_then(|a| a.iter().position(|s| s.get("id").and_then(|v| v.as_str()) == Some(id)));
    let Some(idx) = idx else {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    };
    // the patch mutates the recipe's solid object, as Object.entries(patch) does in the JavaScript
    let mut so = match j.get_mut("solids").and_then(|v| v.as_array_mut()).and_then(|a| a.get_mut(idx)).and_then(|s| s.as_object_mut()) {
        Some(so) => so.clone(),
        None => return err_fill("fam.err.solid", &[("id", jstr(id))]),
    };
    let allowed_base = names(fam);
    for (k, v) in &patch_obj {
        if k == "name" {
            let n = js::slice16(&collapse_ws(&js_string(Some(v))), 60);
            if n.is_empty() {
                so.remove("name");
            } else {
                so.insert("name".into(), J::String(n));
            }
            continue;
        }
        if k == "style" {
            if let J::String(s) = v {
                if style_of(s).is_some() {
                    so.insert("style".into(), J::String(s.clone()));
                }
            }
            continue;
        }
        if k == "detail" {
            if let J::String(s) = v {
                if s == "medium" || s == "fine" {
                    so.insert("detail".into(), J::String(s.clone()));
                } else {
                    so.remove("detail");
                }
            } else {
                so.remove("detail");
            }
            continue;
        }
        if k == "material" {
            let m = js::trim(&js_string(Some(v))).to_string();
            if m.is_empty() {
                so.remove("material");
            } else if !material_ok(&m) {
                return err_fill("fam.err.field", &[("id", jstr(id)), ("field", jstr(k))]);
            } else {
                so.insert("material".into(), J::String(m));
            }
            continue;
        }
        if k == "plane" {
            if let J::String(s) = v {
                if matches!(s.as_str(), "xy" | "xz" | "yz") {
                    so.insert("plane".into(), J::String(s.clone()));
                }
            }
            continue;
        }
        if k == "visible" {
            let src = js::trim(&js_string(Some(v))).to_string();
            if src.is_empty() {
                so.remove("visible");
                continue;
            }
        }
        if k == "profile" || k == "path" || k == "axis" {
            so.insert(k.clone(), v.clone());
            continue;
        }
        if let J::Number(n) = v {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if !x.is_finite() {
                return err_fill("fam.err.field", &[("id", jstr(id)), ("field", jstr(k))]);
            }
            so.insert(k.clone(), J::String(expr::format_number(x)));
            continue;
        }
        let src = js::trim(&js_string(Some(v))).to_string();
        if src.is_empty() {
            return err_fill("fam.err.field", &[("id", jstr(id)), ("field", jstr(k))]);
        }
        let mut allowed = allowed_base.clone();
        allowed.extend(plane_names(fam, field_axis(raw_solid, k)));
        match expr::parse(&src, Some(&allowed)) {
            Ok(_) => {
                so.insert(k.clone(), J::String(src));
            }
            Err(er) => {
                return err_fill(
                    "fam.err.unknown",
                    &[("where", jstr(&format!("{} {k}", solid_who(raw_solid)))), ("why", jstr(&er.message))],
                );
            }
        }
    }
    let mut j2 = j;
    if let Some(arr) = j2.get_mut("solids").and_then(|v| v.as_array_mut()) {
        if let Some(slot) = arr.get_mut(idx) {
            *slot = J::Object(so);
        }
    }
    if let Some(m) = j2.as_object_mut() {
        m.remove("sizes");
    }
    let r = read_family(&j2);
    if !r.ok {
        let error = r.errors.into_iter().next().unwrap_or_else(|| mk_err("fam.err.notfamily", &[]));
        return EditResult { ok: false, fam: None, error: Some(error), id: None, name: None };
    }
    match r.family {
        Some(mut f) => {
            // `checked` returns the copy `f` (with its sizes), not the reader's result (read without sizes)
            f.sizes = fam.sizes.clone();
            done(f)
        }
        None => err("fam.err.notfamily"),
    }
}

/// `setSolidArray(fam, id, spec)`: repeat a solid ({ count, dx, dy, dz } or null for one solid); the result carries no
/// id. A count that is not a whole number from 1 to 200 is refused by the evaluator at once.
pub fn set_solid_array(fam: &Family, id: &str, spec: Option<&J>) -> EditResult {
    let mut f = fam.clone();
    let Some(sidx) = f.solids.iter().position(|s| s.id == id) else {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    };
    if matches!(spec, None | Some(J::Null)) {
        f.solids[sidx].array = None;
        return checked(f);
    }
    let spec_v = spec.unwrap_or(&J::Null);
    let get = |k: &str, dflt: &str| -> String {
        match spec_v.get(k) {
            Some(J::Number(n)) => expr::format_number(n.as_f64().unwrap_or(f64::NAN)),
            None | Some(J::Null) => dflt.to_string(),
            Some(x) => {
                let s = js::trim(&js_string(Some(x))).to_string();
                if s.is_empty() { dflt.to_string() } else { s }
            }
        }
    };
    let ns = names(&f);
    let mut a = SolidArray { count: String::new(), dx: String::new(), dy: String::new(), dz: String::new() };
    for k in ["count", "dx", "dy", "dz"] {
        let dflt = if k == "count" { "" } else { "0" };
        let src = get(k, dflt);
        if src.is_empty() {
            return err_fill("fam.err.field", &[("id", jstr(id)), ("field", jstr(&format!("array {k}")))]);
        }
        if let Err(er) = expr::parse(&src, Some(&ns)) {
            let w = solid_who(&f.solids[sidx]);
            return err_fill("fam.err.unknown", &[("where", jstr(&format!("{w} array {k}"))), ("why", jstr(&er.message))]);
        }
        match k {
            "count" => a.count = src,
            "dx" => a.dx = src,
            "dy" => a.dy = src,
            _ => a.dz = src,
        }
    }
    f.solids[sidx].array = Some(a);
    let r = checked(f.clone());
    if r.ok {
        let ctx = EvalCtx { wall_thickness: Some(140.0), ..EvalCtx::default() };
        if let Some(fam2) = &r.fam {
            if let Err(er) = evaluate_family(fam2, None, &ctx) {
                if er.key == "fam.err.arraycount" {
                    return EditResult { ok: false, fam: Some(f), error: Some(er), id: None, name: None };
                }
            }
        }
    }
    r
}

// ======================================================================================================== Booleans
/// Solids and Booleans not yet used as an operand (what a new Boolean may take), in the recipe's order.
pub fn operands(fam: &Family, except_id: Option<&str>) -> Vec<String> {
    let except_id = except_id.filter(|s| !s.is_empty());
    let mut used: Vec<String> = Vec::new();
    for b in &fam.booleans {
        if Some(b.id.as_str()) != except_id {
            used.push(b.a.clone());
            used.push(b.b.clone());
        }
    }
    let before: Vec<String> = match except_id {
        Some(ex) => {
            let ids: Vec<String> = fam.booleans.iter().map(|b| b.id.clone()).collect();
            match ids.iter().position(|x| x == ex) {
                Some(i) => ids.into_iter().take(i).collect(),
                None => {
                    // slice(0, -1): every Boolean but the last
                    let mut v = ids;
                    v.pop();
                    v
                }
            }
        }
        None => fam.booleans.iter().map(|b| b.id.clone()).collect(),
    };
    let mut out: Vec<String> = Vec::new();
    for x in fam.solids.iter().map(|s| s.id.clone()).chain(before) {
        if !used.contains(&x) && !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// `addBoolean(fam, { op, a, b })`: a difference or union of two free operands; the result carries its id.
pub fn add_boolean(fam: &Family, opts: &J) -> EditResult {
    if fam.booleans.len() >= fm::LIMIT_BOOLEANS {
        return err_fill("fam.err.toomany", &[("what", jstr("booleans")), ("n", js::ju(fm::LIMIT_BOOLEANS))]);
    }
    let free = operands(fam, None);
    let a_opt = opts.get("a");
    let a = if matches!(a_opt, None | Some(J::Null)) {
        free.first().cloned()
    } else {
        match a_opt {
            Some(J::String(s)) => Some(s.clone()),
            _ => None,
        }
    };
    let b_opt = opts.get("b");
    let b = if matches!(b_opt, None | Some(J::Null)) {
        match &a {
            Some(av) => free.iter().find(|x| *x != av).cloned(),
            None => None,
        }
    } else {
        match b_opt {
            Some(J::String(s)) => Some(s.clone()),
            _ => None,
        }
    };
    let (Some(a), Some(b)) = (a, b) else {
        return err("fam.err.nooperand");
    };
    if a.is_empty() || b.is_empty() || a == b || !free.contains(&a) || !free.contains(&b) {
        return err("fam.err.nooperand");
    }
    let op = match opts.get("op") {
        Some(J::String(s)) if s == "union" => "union",
        _ => "difference",
    };
    let mut f = fam.clone();
    let id = free_id(&f, "b");
    f.booleans.push(fm::BoolOp { id: id.clone(), op: op.to_string(), a, b });
    let mut r = checked(f);
    r.id = Some(id);
    r
}

/// `removeBoolean(fam, id)`: a Boolean another one takes as its operand goes with it.
pub fn remove_boolean(fam: &Family, id: &str) -> EditResult {
    if !fam.booleans.iter().any(|b| b.id == id) {
        return err_fill("fam.err.boolean", &[("id", jstr(id))]);
    }
    let mut f = fam.clone();
    let mut gone: Vec<String> = vec![id.to_string()];
    loop {
        let mut more = false;
        for b in &f.booleans {
            if !gone.contains(&b.id) && (gone.contains(&b.a) || gone.contains(&b.b)) {
                gone.push(b.id.clone());
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    f.booleans.retain(|b| !gone.contains(&b.id));
    checked(f)
}

/// `setBoolean(fam, id, { op, a, b })`: operands are free ones (or the operand it already has).
pub fn set_boolean(fam: &Family, id: &str, patch: &J) -> EditResult {
    let patch_obj: Map<String, J> = match patch {
        J::Object(m) => m.clone(),
        _ => Map::new(),
    };
    let mut f = fam.clone();
    let Some(bidx) = f.booleans.iter().position(|b| b.id == id) else {
        return err_fill("fam.err.boolean", &[("id", jstr(id))]);
    };
    if let Some(ov) = patch_obj.get("op") {
        if truthy(ov) {
            f.booleans[bidx].op = if matches!(ov, J::String(s) if s == "union") { "union".into() } else { "difference".into() };
        }
    }
    let free = operands(fam, Some(id));
    for k in ["a", "b"] {
        let Some(pv) = patch_obj.get(k) else { continue };
        let J::String(s) = pv else {
            return err_fill("fam.err.boolean", &[("id", jstr(id))]);
        };
        let cur = if k == "a" { f.booleans[bidx].a.clone() } else { f.booleans[bidx].b.clone() };
        if !free.contains(s) && *s != cur {
            return err_fill("fam.err.boolean", &[("id", jstr(id))]);
        }
        if k == "a" {
            f.booleans[bidx].a = s.clone();
        } else {
            f.booleans[bidx].b = s.clone();
        }
    }
    if f.booleans[bidx].a == f.booleans[bidx].b {
        return err_fill("fam.err.boolean", &[("id", jstr(id))]);
    }
    checked(f)
}

// ======================================================================================================== connectors
fn free_connector_id(fam: &Family) -> String {
    let have: Vec<String> = fam.connectors.iter().map(|c| c.id.clone()).collect();
    for i in 1..=1_000_000u32 {
        let k = format!("c{i}");
        if !have.contains(&k) {
            return k;
        }
    }
    "c1000001".into()
}

/// `addConnector(fam, { domain, system })`: a new connector at the family's origin, pointing down (a drain) for a
/// pipe, up for a duct; hosted families have none. The result carries its id.
pub fn add_connector(fam: &Family, opts: &J) -> EditResult {
    if fam.host == "wall" {
        return err("fam.err.connhosted");
    }
    let domain = match opts.get("domain") {
        None => "pipe".to_string(),
        Some(J::String(s)) if fm::CONNECTOR_DOMAINS.contains(&s.as_str()) => s.clone(),
        Some(J::String(s)) => return err_fill("fam.err.connector", &[("id", jstr(s))]),
        Some(other) => return err_fill("fam.err.connector", &[("id", jstr(&cc_cad::js::to_js_string(other)))]),
    };
    if fam.connectors.len() >= fm::LIMIT_CONNECTORS {
        return err_fill("fam.err.toomany", &[("what", jstr("connectors")), ("n", js::ju(fm::LIMIT_CONNECTORS))]);
    }
    let mut f = fam.clone();
    let id = free_connector_id(&f);
    let (dflt_sys, dir, size) = if domain == "pipe" { ("cw", "-z", "20") } else { ("supply", "+z", "150") };
    let system = match opts.get("system") {
        Some(J::String(s)) if !s.is_empty() => s.clone(),
        None | Some(J::Null) | Some(J::Bool(false)) | Some(J::String(_)) => dflt_sys.to_string(),
        Some(J::Number(n)) if n.as_f64() == Some(0.0) => dflt_sys.to_string(),
        // a truthy non-string reaches readFamily's connector check and fails there
        Some(_) => return err_fill("fam.err.connfield", &[("id", jstr(&id)), ("field", jstr("system"))]),
    };
    f.connectors.push(Connector {
        id: id.clone(),
        domain,
        name: None,
        system,
        x: "0".into(),
        y: "0".into(),
        z: "0".into(),
        size: size.into(),
        dir: dir.into(),
        flow: "in".into(),
        mat: None,
    });
    let mut r = checked(f);
    r.id = Some(id);
    r
}

/// `setFixture(fam, kind)`: '' (or no kind) = not a plumbing fixture.
pub fn set_fixture(fam: &Family, kind: Option<&str>) -> EditResult {
    let mut f = fam.clone();
    match kind {
        Some(k) if !k.is_empty() => f.fixture = Some(k.to_string()),
        _ => f.fixture = None,
    }
    checked(f)
}

/// `removeConnector(fam, id)`.
pub fn remove_connector(fam: &Family, id: &str) -> EditResult {
    if !fam.connectors.iter().any(|c| c.id == id) {
        return err_fill("fam.err.connector", &[("id", jstr(id))]);
    }
    let mut f = fam.clone();
    f.connectors.retain(|c| c.id != id);
    checked(f)
}

fn set_conn_field(c: &mut Connector, k: &str, s: String) {
    match k {
        "x" => c.x = s,
        "y" => c.y = s,
        "z" => c.z = s,
        _ => c.size = s,
    }
}
/// `^[a-z0-9:_-]{1,64}$/i` (the optional pipe material a run started here takes).
fn pipe_mat_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 64 && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b':' | b'-'))
}

/// `setConnector(fam, id, patch)`: name, domain, mat, system, dir, flow and x, y, z, size (numbers or expressions).
pub fn set_connector(fam: &Family, id: &str, patch: &J) -> EditResult {
    let patch_obj: Map<String, J> = match patch {
        J::Object(m) => m.clone(),
        _ => Map::new(),
    };
    let mut f = fam.clone();
    let Some(cidx) = f.connectors.iter().position(|c| c.id == id) else {
        return err_fill("fam.err.connector", &[("id", jstr(id))]);
    };
    for (k, v) in &patch_obj {
        match k.as_str() {
            "name" => {
                let n = js::slice16(&collapse_ws(&js_string(Some(v))), 60);
                if n.is_empty() {
                    f.connectors[cidx].name = None;
                } else {
                    f.connectors[cidx].name = Some(n);
                }
                continue;
            }
            "domain" => {
                let J::String(s) = v else {
                    return err_fill("fam.err.connfield", &[("id", jstr(id)), ("field", jstr(k))]);
                };
                if !fm::CONNECTOR_DOMAINS.contains(&s.as_str()) {
                    return err_fill("fam.err.connfield", &[("id", jstr(id)), ("field", jstr(k))]);
                }
                f.connectors[cidx].domain = s.clone();
                if s != "pipe" {
                    f.connectors[cidx].mat = None;
                }
                continue;
            }
            "mat" => {
                let m = js::trim(&js_string(Some(v))).to_string();
                if !m.is_empty() && pipe_mat_ok(&m) && f.connectors[cidx].domain == "pipe" {
                    f.connectors[cidx].mat = Some(m);
                } else {
                    f.connectors[cidx].mat = None;
                }
                continue;
            }
            "dir" => {
                let J::String(s) = v else {
                    return err_fill("fam.err.connfield", &[("id", jstr(id)), ("field", jstr(k))]);
                };
                if connector_dir(s).is_none() {
                    return err_fill("fam.err.connfield", &[("id", jstr(id)), ("field", jstr(k))]);
                }
                f.connectors[cidx].dir = s.clone();
                continue;
            }
            "flow" => {
                f.connectors[cidx].flow = if matches!(v, J::String(s) if s == "out") { "out".into() } else { "in".into() };
                continue;
            }
            "system" => {
                f.connectors[cidx].system = js_string(Some(v));
                continue;
            }
            _ => {}
        }
        if !fm::CONNECTOR_FIELDS.contains(&k.as_str()) {
            continue;
        }
        if let J::Number(n) = v {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if !x.is_finite() {
                return err_fill("fam.err.connfield", &[("id", jstr(id)), ("field", jstr(k))]);
            }
            set_conn_field(&mut f.connectors[cidx], k, expr::format_number(x));
            continue;
        }
        let src = js::trim(&js_string(Some(v))).to_string();
        if src.is_empty() {
            return err_fill("fam.err.connfield", &[("id", jstr(id)), ("field", jstr(k))]);
        }
        let ns = names(&f);
        match expr::parse(&src, Some(&ns)) {
            Ok(_) => set_conn_field(&mut f.connectors[cidx], k, src),
            Err(er) => {
                let w = conn_who(&f.connectors[cidx]);
                return err_fill("fam.err.unknown", &[("where", jstr(&format!("{w} {k}"))), ("why", jstr(&er.message))]);
            }
        }
    }
    checked(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Equality with a float tolerance; the Node oracle's expression errors carry i18n keys (`expr.…`, no space),
    /// the Rust expression engine its English text.
    fn same(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Null, J::Null) => true,
            (J::Bool(x), J::Bool(y)) => x == y,
            (J::Number(x), J::Number(y)) => {
                let x = x.as_f64().unwrap_or(f64::NAN);
                let y = y.as_f64().unwrap_or(f64::NAN);
                x == y || (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
            }
            (J::String(x), J::String(y)) => x == y,
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (J::Object(x), J::Object(y)) => {
                x.len() == y.len()
                    && x.iter().all(|(k, v)| {
                        y.get(k).is_some_and(|w| {
                            if k == "why" && matches!(w, J::String(sw) if !sw.contains(' ') && sw.contains('.')) {
                                matches!(v, J::String(gv) if !gv.is_empty())
                            } else {
                                same(v, w)
                            }
                        })
                    })
            }
            _ => false,
        }
    }
    fn clip(s: &str) -> String {
        s.chars().take(900).collect()
    }
    fn check(name: &str, got: &J, want: &J) {
        if !same(got, want) {
            panic!("{name}\n got: {}\nwant: {}", clip(&got.to_string()), clip(&want.to_string()));
        }
    }
    /// Compare an editor result: `ok`, then everything on success; on failure the error and any `id` / `name` (the
    /// JavaScript result also carries the mutated recipe as `fam` on a `checked` refusal, which a `Family` cannot hold).
    fn check_edit(name: &str, got: &J, want: &J) {
        let ok = got["ok"].as_bool().unwrap_or(false);
        if ok != want["ok"].as_bool().unwrap_or(false) {
            panic!("{name}: ok {ok}, want {}", clip(&want.to_string()));
        }
        if ok {
            check(name, got, want);
            return;
        }
        check(&format!("{name} error"), &got["error"], &want["error"]);
        for k in ["id", "name"] {
            if let Some(w) = want.get(k) {
                check(&format!("{name} {k}"), got.get(k).unwrap_or(&J::Null), w);
            }
        }
        if want.get("fam").is_some_and(|x| x.is_object()) && got.get("fam").is_some_and(|x| x.is_object()) {
            check(&format!("{name} fam"), &got["fam"], &want["fam"]);
        }
    }
    fn oracle() -> J {
        serde_json::from_str(include_str!("family_edit_oracle.json")).expect("oracle json")
    }
    fn fam_of(o: &J, c: &J) -> Family {
        let name = c["fam"].as_str().expect("family name");
        let r = read_family(&o["families"][name]);
        r.family.expect("the oracle's family reads")
    }
    fn args(c: &J) -> Vec<J> {
        c["args"].as_array().cloned().unwrap_or_default()
    }
    fn arg_s(a: &[J], i: usize) -> String {
        a.get(i).and_then(|v| v.as_str()).map(str::to_string).unwrap_or_default()
    }
    fn arg_j(a: &[J], i: usize) -> J {
        a.get(i).cloned().unwrap_or(J::Object(Map::new()))
    }
    fn str_list(v: Vec<String>) -> J {
        J::Array(v.into_iter().map(J::String).collect())
    }

    #[test]
    fn family_edit_parameters_match_the_js_oracle() {
        let o = oracle();
        for c in o["names"].as_array().unwrap() {
            check(&format!("names {}", c["name"]), &str_list(names(&fam_of(&o, c))), &c["out"]);
        }
        for c in o["usesOf"].as_array().unwrap() {
            let a = args(c);
            check(&format!("usesOf {}", c["name"]), &str_list(uses_of(&fam_of(&o, c), &arg_s(&a, 0))), &c["out"]);
        }
        for c in o["freeParamKey"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let base = if a.is_empty() { "P".to_string() } else { arg_s(&a, 0) };
            check(&format!("freeParamKey {}", c["name"]), &J::String(free_param_key(&fam, &base)), &c["out"]);
        }
        for c in o["addParam"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let out = if a.is_empty() { add_param(&fam, &J::Object(Map::new())) } else { add_param(&fam, &arg_j(&a, 0)) };
            check_edit(&format!("addParam {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removeParam"].as_array().unwrap() {
            let a = args(c);
            let out = remove_param(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("removeParam {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["renameParam"].as_array().unwrap() {
            let a = args(c);
            let out = rename_param(&fam_of(&o, c), &arg_s(&a, 0), &arg_s(&a, 1));
            check_edit(&format!("renameParam {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setParam"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let patch = if a.len() > 1 { arg_j(&a, 1) } else { J::Object(Map::new()) };
            let out = set_param(&fam, &arg_s(&a, 0), &patch);
            check_edit(&format!("setParam {}", c["name"]), &out.to_json(), &c["out"]);
        }
    }

    #[test]
    fn family_edit_planes_solids_booleans_and_connectors_match_the_js_oracle() {
        let o = oracle();
        for c in o["planeUses"].as_array().unwrap() {
            let a = args(c);
            check(&format!("planeUses {}", c["name"]), &str_list(plane_uses(&fam_of(&o, c), &arg_s(&a, 0))), &c["out"]);
        }
        for c in o["freePlaneName"].as_array().unwrap() {
            check(&format!("freePlaneName {}", c["name"]), &J::String(free_plane_name(&fam_of(&o, c))), &c["out"]);
        }
        for c in o["addPlane"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let out = if a.is_empty() { add_plane(&fam, &J::Object(Map::new())) } else { add_plane(&fam, &arg_j(&a, 0)) };
            check_edit(&format!("addPlane {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setPlane"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let patch = if a.len() > 1 { arg_j(&a, 1) } else { J::Object(Map::new()) };
            let out = set_plane(&fam, &arg_s(&a, 0), &patch);
            check_edit(&format!("setPlane {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removePlane"].as_array().unwrap() {
            let a = args(c);
            let out = remove_plane(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("removePlane {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["addSolid"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let op = if a.is_empty() {
                "box".to_string()
            } else {
                match &a[0] {
                    J::String(s) => s.clone(),
                    other => cc_cad::js::to_js_string(other),
                }
            };
            let out = add_solid(&fam, &op);
            check_edit(&format!("addSolid {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removeSolid"].as_array().unwrap() {
            let a = args(c);
            let out = remove_solid(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("removeSolid {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["duplicateSolid"].as_array().unwrap() {
            let a = args(c);
            let out = duplicate_solid(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("duplicateSolid {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setSolid"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let patch = if a.len() > 1 { arg_j(&a, 1) } else { J::Object(Map::new()) };
            let out = set_solid(&fam, &arg_s(&a, 0), &patch);
            check_edit(&format!("setSolid {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setSolidArray"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let spec = a.get(1);
            let out = set_solid_array(&fam, &arg_s(&a, 0), spec);
            check_edit(&format!("setSolidArray {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["operands"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let out = if a.is_empty() { operands(&fam, None) } else { operands(&fam, Some(&arg_s(&a, 0))) };
            check(&format!("operands {}", c["name"]), &str_list(out), &c["out"]);
        }
        for c in o["addBoolean"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let out = if a.is_empty() { add_boolean(&fam, &J::Object(Map::new())) } else { add_boolean(&fam, &arg_j(&a, 0)) };
            check_edit(&format!("addBoolean {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removeBoolean"].as_array().unwrap() {
            let a = args(c);
            let out = remove_boolean(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("removeBoolean {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setBoolean"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let patch = if a.len() > 1 { arg_j(&a, 1) } else { J::Object(Map::new()) };
            let out = set_boolean(&fam, &arg_s(&a, 0), &patch);
            check_edit(&format!("setBoolean {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["addConnector"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let out = if a.is_empty() { add_connector(&fam, &J::Object(Map::new())) } else { add_connector(&fam, &arg_j(&a, 0)) };
            check_edit(&format!("addConnector {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setFixture"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let kind = a.first().and_then(|v| v.as_str()).map(str::to_string);
            let out = set_fixture(&fam, kind.as_deref());
            check_edit(&format!("setFixture {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removeConnector"].as_array().unwrap() {
            let a = args(c);
            let out = remove_connector(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("removeConnector {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setConnector"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let patch = if a.len() > 1 { arg_j(&a, 1) } else { J::Object(Map::new()) };
            let out = set_connector(&fam, &arg_s(&a, 0), &patch);
            check_edit(&format!("setConnector {}", c["name"]), &out.to_json(), &c["out"]);
        }
    }
}

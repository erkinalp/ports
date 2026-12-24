//! family-edit.js — what the family editor does to a recipe (0.6 DC.114, session bim-families_PART_2; the JavaScript
//! 0.16.0 `app/family-edit.js`). No DOM.
//!
//! Every function takes a recipe (family-model.js format) and returns { ok, fam } with a changed copy, or { ok: false,
//! error: { key, fill } }; the recipe passed in is never changed. Nothing here writes IFC: the editor saves through
//! family-ops.js saveFamily (one undo step).
//!
//! Ported in slice 1/2 (BIM-003): `names`, `usesOf`, the parameter editor (`addParam`, `freeParamKey`, `removeParam`,
//! `renameParam`, `setParam`), the reference-plane editor (`planeUses`, `freePlaneName`, `addPlane`, `setPlane`,
//! `removePlane`), the solid editor (`addSolid`, `removeSolid`, `duplicateSolid`, `setSolid`, `setSolidArray`), the
//! Boolean editor (`operands`, `addBoolean`, `removeBoolean`, `setBoolean`) and the connector editor (`addConnector`,
//! `setFixture`, `removeConnector`, `setConnector`).
//!
//! Ported in slice 2/2 (BIM-004): the hotspots (`addHotspot`, `removeHotspot`, `setHotspot`, `dragHotspot`), the
//! nested parts (`addPart`, `removePart`, `setPart`), the 2D symbol editor (`addSymbolPart`, `addHexagon`,
//! `removeSymbolPart`, `duplicateSymbolPart`, `setSymbolPart`, `setSymbolArray`, `setSymbolMode`, `moveSymbolPoint`),
//! the sketch points (`pointsOf`, `snap`, `cycleArc`, `movePoint`, `insertPoint`, `removePoint`, `setBulge`) and the
//! handles / drag solver (`boundsOf`, `sizeHandles`, `solidHandles`, `inputsOf`, `solve1`, `hotspotHandles`,
//! `dragHandle`, `fieldValue`).
//!
//! Deviations from the JavaScript: on a `checked` refusal the JavaScript result carries `fam` (the mutated recipe that
//! no longer reads); here `fam` is `None` on any failure, because an unreadable recipe is not a `Family`. On
//! `setParam`'s cycle refusal and `setSolidArray`'s array-count refusal the recipe still reads, so `fam` is kept.
//! `setSolid` applies its patch to the recipe's JSON and reads it back, so a key the reader does not know is dropped
//! rather than kept as the JavaScript copy keeps it. `freeParamKey` / `freePlaneName` stop after 1,000,000 tries where
//! the JavaScript loop would not end for a base that can never make a name. `setSymbolPart` keeps `pts` as expression
//! text, so a numeric point the JavaScript keeps as a number comes back as its text; a non-string/number element is
//! kept as a marker the reader refuses (as the JavaScript's reader refuses it). A plain recipe's parameter `min` is
//! dropped by `readFamily` (as in the JavaScript: only a script's declared inputs carry a range), so `dragHotspot`'s
//! `clampInput` only clamps a script family's input; `dragHandle` results keep the size values as `sizeValues`.

use serde_json::{Map, Value as J};

use cc_cad::expr;

use crate::family_categories::is_paper_category;
use crate::family_model as fm;
use crate::family_model::{
    Connector, EvalCtx, FamErr, Family, Hotspot, Param, ParamValue, Part, Plane, ProfilePt, Solid, SolidArray, clean_value, connector_dir,
    evaluate_family, field_axis, full_values, input_params, is_word_kind, plan_bounds, plane_names, read_family, size_values, style_of,
};
use crate::family_script::{ScriptVal, clamp_input};
use crate::family_symbol::{FILL_KEYS, SYMBOL_KINDS, SYMBOL_PARTS, SYMBOL_TEXT, SYMBOL_VALUE, SymArray, SymPart, Symbol, symbol_fields};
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

// ======================================================================================================== shared helpers
fn round12(x: f64) -> f64 {
    js::round(x * 1e12) / 1e12
}
fn round3(x: f64) -> f64 {
    js::round(x * 1e3) / 1e3
}
/// `typeof v === 'number' ? formatNumber(v) : String(v ?? '').trim()`.
fn expr_src_of(v: Option<&J>) -> String {
    match v {
        Some(J::Number(n)) => expr::format_number(n.as_f64().unwrap_or(f64::NAN)),
        None | Some(J::Null) => String::new(),
        Some(x) => js::trim(&js_string(Some(x))).to_string(),
    }
}
fn err_json(key: &str, kv: &[(&str, J)]) -> J {
    let mut m = Map::new();
    m.insert("ok".into(), J::Bool(false));
    m.insert("error".into(), mk_err(key, kv).to_json());
    J::Object(m)
}
/// `sizeValues(fam, values)` as a JSON object (the values a size is made of).
fn size_values_j(fam: &Family, values: Option<&Map<String, J>>) -> Map<String, J> {
    let mut m = Map::new();
    for (k, v) in size_values(fam, values) {
        m.insert(k, v.to_json());
    }
    m
}
/// `fullValues(fam, values)` as a JSON object (size values and instance values).
fn full_values_j(fam: &Family, values: Option<&Map<String, J>>) -> Map<String, J> {
    let mut m = Map::new();
    for (k, v) in full_values(fam, values) {
        m.insert(k, v.to_json());
    }
    m
}
fn script_val(v: &ParamValue) -> ScriptVal {
    match v {
        ParamValue::Num(n) => ScriptVal::Num(*n),
        ParamValue::Word(s) => ScriptVal::Str(s.clone()),
    }
}

// ======================================================================================================== hotspots
fn free_hot_id(fam: &Family) -> String {
    let mut have: Vec<String> = Vec::new();
    have.extend(fam.solids.iter().map(|s| s.id.clone()));
    have.extend(fam.booleans.iter().map(|b| b.id.clone()));
    have.extend(fam.parts.iter().map(|p| p.id.clone()));
    have.extend(fam.hotspots.iter().map(|h| h.id.clone()));
    let mut i = 1usize;
    loop {
        let id = format!("h{i}");
        if !have.iter().any(|x| *x == id) {
            return id;
        }
        i += 1;
    }
}
fn dragable(p: &Param) -> bool {
    p.formula.is_none() && !is_word_kind(&p.kind) && p.kind != "yesno" && !p.instance
}
/// `addHotspot(fam, { kind, axis, drives, at, to, name })`: a point (or an edge) that drags the number parameter
/// `drives` along `axis`.
pub fn add_hotspot(fam: &Family, opts: &J) -> EditResult {
    if fam.hotspots.len() >= fm::LIMIT_HOTSPOTS {
        return err_fill("fam.err.toomany", &[("what", jstr("hotspots")), ("n", J::from(fm::LIMIT_HOTSPOTS as i64))]);
    }
    let drives = match opts.get("drives") {
        Some(J::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let cand =
        drives.and_then(|d| fam.params.iter().find(|p| p.key == d && dragable(p))).or_else(|| fam.params.iter().find(|p| dragable(p)));
    let Some(cand) = cand else {
        return err_fill("fam.err.hotspot", &[("id", jstr(""))]);
    };
    let has = |k: &str| fam.params.iter().any(|p| p.key == k && !is_word_kind(&p.kind));
    let w = if has("Width") { "Width".to_string() } else { "300".to_string() };
    let d = if has("Depth") { "Depth".to_string() } else { "300".to_string() };
    let h = if has("Height") { "Height".to_string() } else { "300".to_string() };
    let centred = fam.host != "wall";
    let axis_is_x = match opts.get("axis") {
        None => true,
        Some(J::String(s)) => s == "x",
        _ => false,
    };
    let axis_is_y = matches!(opts.get("axis"), Some(J::String(s)) if s == "y");
    let axis_is_z = matches!(opts.get("axis"), Some(J::String(s)) if s == "z");
    let axis = if axis_is_x {
        "x"
    } else if axis_is_y {
        "y"
    } else if axis_is_z {
        "z"
    } else {
        "x"
    };
    let dflt: Vec<String> = if axis_is_x {
        vec![if centred { format!("({w} / 2)") } else { w.clone() }, format!("({d} / 2)"), format!("({h} / 2)")]
    } else if axis_is_y {
        vec!["0".into(), d.clone(), format!("({h} / 2)")]
    } else {
        vec!["0".into(), format!("({d} / 2)"), h.clone()]
    };
    let map3 = |v: &J| -> Vec<String> {
        match v {
            J::Array(a) => a.iter().map(cc_cad::js::to_js_string).collect(),
            other => vec![cc_cad::js::to_js_string(other)],
        }
    };
    let at_vec: Vec<String> = match opts.get("at") {
        Some(v) if truthy(v) => map3(v),
        _ => dflt,
    };
    let mut at = [String::new(), String::new(), String::new()];
    for (i, x) in at_vec.iter().take(3).enumerate() {
        at[i] = x.clone();
    }
    let kind = if matches!(opts.get("kind"), Some(J::String(s)) if s == "edge") { "edge" } else { "point" };
    let mut f = fam.clone();
    let id = free_hot_id(&f);
    let mut hh =
        Hotspot { id: id.clone(), kind: kind.to_string(), axis: axis.to_string(), drives: cand.key.clone(), name: None, at, to: None };
    if opts.get("name").is_some_and(|v| truthy(v)) {
        hh.name = Some(js::slice16(&cc_cad::js::to_js_string(opts.get("name").unwrap_or(&J::Null)), 60));
    }
    if kind == "edge" {
        let to_vec: Vec<String> = match opts.get("to") {
            Some(v) if truthy(v) => map3(v),
            _ => vec![
                hh.at[0].clone(),
                if axis_is_y { "0".into() } else { hh.at[1].clone() },
                if axis_is_z { "0".into() } else { hh.at[2].clone() },
            ],
        };
        let mut to = [String::new(), String::new(), String::new()];
        for (i, x) in to_vec.iter().take(3).enumerate() {
            to[i] = x.clone();
        }
        hh.to = Some(to);
    }
    f.hotspots.push(hh);
    let mut r = checked(f);
    r.id = Some(id);
    r
}
/// `removeHotspot(fam, id)`.
pub fn remove_hotspot(fam: &Family, id: &str) -> EditResult {
    if !fam.hotspots.iter().any(|h| h.id == id) {
        return err_fill("fam.err.hotspot", &[("id", jstr(id))]);
    }
    let mut f = fam.clone();
    f.hotspots.retain(|h| h.id != id);
    checked(f)
}
/// `setHotspot(fam, id, patch)`: name, kind (edge drops/adds `to`), axis, drives, at, to (expressions).
pub fn set_hotspot(fam: &Family, id: &str, patch: &J) -> EditResult {
    let mut f = fam.clone();
    let Some(idx) = f.hotspots.iter().position(|x| x.id == id) else {
        return err_fill("fam.err.hotspot", &[("id", jstr(id))]);
    };
    if let Some(v) = patch.get("name") {
        let n = js::slice16(&collapse_ws(&js_string(Some(v))), 60);
        if !n.is_empty() {
            f.hotspots[idx].name = Some(n);
        } else {
            f.hotspots[idx].name = None;
        }
    }
    if let Some(v) = patch.get("kind") {
        let k = if matches!(v, J::String(s) if s == "edge") { "edge" } else { "point" };
        f.hotspots[idx].kind = k.to_string();
        if k == "point" {
            f.hotspots[idx].to = None;
        } else if f.hotspots[idx].to.is_none() {
            f.hotspots[idx].to = Some(f.hotspots[idx].at.clone());
        }
    }
    if let Some(J::String(s)) = patch.get("axis")
        && matches!(s.as_str(), "x" | "y" | "z")
    {
        f.hotspots[idx].axis = s.clone();
    }
    if let Some(v) = patch.get("drives") {
        f.hotspots[idx].drives = cc_cad::js::to_js_string(v);
    }
    let ns = names(&f);
    for k in ["at", "to"] {
        let Some(v) = patch.get(k) else {
            continue;
        };
        if k == "to" && f.hotspots[idx].kind != "edge" {
            continue;
        }
        let mut out = [String::new(), String::new(), String::new()];
        for i in 0..3 {
            let elem = match v {
                J::Array(a) => a.get(i),
                _ => None,
            };
            let src = expr_src_of(elem);
            if src.is_empty() {
                return err_fill("fam.err.field", &[("id", jstr(id)), ("field", jstr(k))]);
            }
            match expr::parse(&src, Some(&ns)) {
                Ok(_) => out[i] = src,
                Err(er) => {
                    return err_fill("fam.err.unknown", &[("where", jstr(&format!("hotspot {id} {k}"))), ("why", jstr(&er.message))]);
                }
            }
        }
        if k == "at" {
            f.hotspots[idx].at = out;
        } else {
            f.hotspots[idx].to = Some(out);
        }
    }
    checked(f)
}
/// `dragHotspot(fam, values, id, to, ctx)`: solve the number parameter a hotspot drives so its position along its axis
/// is where it was dragged; → `{ ok, values, key }` or the error.
pub fn drag_hotspot(fam: &Family, values: Option<&Map<String, J>>, id: &str, to: &[f64; 3], ctx: &EvalCtx) -> J {
    let Some(h) = fam.hotspots.iter().find(|x| x.id == id) else {
        return err_json("fam.err.hotspot", &[("id", jstr(id))]);
    };
    let v = size_values_j(fam, values);
    let key = h.drives.clone();
    let Some(p) = fam.params.iter().find(|x| x.key == key) else {
        return err_json("fam.err.hotspot", &[("id", jstr(id))]);
    };
    let axis = match h.axis.as_str() {
        "x" => 0usize,
        "y" => 1,
        "z" => 2,
        _ => return err_json("fam.err.handle", &[]),
    };
    let src = h.at[axis].clone();
    let want = to[axis];
    if !want.is_finite() {
        return err_json("fam.err.handle", &[]);
    }
    let vkey = v.get(&key).and_then(J::as_f64).unwrap_or(f64::NAN);
    let g = |x: f64| -> f64 {
        let mut v2 = v.clone();
        v2.insert(key.clone(), js::jn(x));
        field_value(fam, Some(&v2), ctx, &src)
    };
    let Some(mut x) = solve1(g, vkey, want) else {
        return err_json("fam.err.handle", &[]);
    };
    if p.kind == "integer" {
        x = js::round(x);
    }
    if p.kind == "pen" {
        x = js::min(16.0, js::max(1.0, js::round(x)));
    }
    if p.min.is_some() {
        let r = clamp_input(&p.kind, p.choices.as_deref(), &script_val(&p.value), p.min, p.max, &ScriptVal::Num(x));
        x = match r {
            ScriptVal::Num(n) => n,
            ScriptVal::Str(s) => js::str_num(&s),
        };
    }
    if p.kind == "length" && !(x > 0.0) {
        return err_json("fam.err.handle", &[]);
    }
    let mut out = v.clone();
    out.insert(key.clone(), js::jn(round3(x)));
    let mut m = Map::new();
    m.insert("ok".into(), J::Bool(true));
    m.insert("values".into(), J::Object(out));
    m.insert("key".into(), J::String(key));
    J::Object(m)
}

// ======================================================================================================== families inside
fn free_part_id(fam: &Family) -> String {
    let mut have: Vec<String> = Vec::new();
    have.extend(fam.solids.iter().map(|s| s.id.clone()));
    have.extend(fam.booleans.iter().map(|b| b.id.clone()));
    have.extend(fam.parts.iter().map(|p| p.id.clone()));
    let mut i = 1usize;
    loop {
        let id = format!("p{i}");
        if !have.iter().any(|x| *x == id) {
            return id;
        }
        i += 1;
    }
}
/// `addPart(fam, familyKey, { at, rot, values })`: a family put inside this one.
pub fn add_part(fam: &Family, family_key: Option<&J>, opts: &J) -> EditResult {
    if fam.parts.len() >= fm::LIMIT_PARTS {
        return err_fill("fam.err.toomany", &[("what", jstr("parts")), ("n", J::from(fm::LIMIT_PARTS as i64))]);
    }
    let fk = match family_key {
        Some(J::String(s)) => Some(s.clone()),
        _ => None,
    };
    if fk.is_none() || fk.as_deref() == Some(fam.key.as_str()) {
        let name = js_string(family_key);
        return err_fill("fam.err.nestcycle", &[("name", jstr(&name))]);
    }
    let fk = fk.unwrap_or_default();
    let mut f = fam.clone();
    let id = free_part_id(&f);
    let at: [String; 3] = match opts.get("at") {
        None => ["0".into(), "0".into(), "0".into()],
        Some(J::Array(a)) => {
            let mut out = [String::new(), String::new(), String::new()];
            for (i, x) in a.iter().take(3).enumerate() {
                out[i] = cc_cad::js::to_js_string(x);
            }
            out
        }
        Some(other) => [cc_cad::js::to_js_string(other), String::new(), String::new()],
    };
    let mut p = Part { id: id.clone(), family: fk, at, rot: None, visible: None, values: None };
    if let Some(v) = opts.get("rot")
        && !matches!(v, J::String(s) if s.is_empty())
    {
        p.rot = Some(cc_cad::js::to_js_string(v));
    }
    if let Some(J::Object(vm)) = opts.get("values")
        && !vm.is_empty()
    {
        let mut vals: Vec<(String, String)> = Vec::new();
        for (k, v) in vm {
            vals.push((k.clone(), cc_cad::js::to_js_string(v)));
        }
        p.values = Some(vals);
    }
    f.parts.push(p);
    let mut r = checked(f);
    r.id = Some(id);
    r
}
/// `removePart(fam, id)`; the last solid and the last part may not both go.
pub fn remove_part(fam: &Family, id: &str) -> EditResult {
    if !fam.parts.iter().any(|p| p.id == id) {
        return err_fill("fam.err.part", &[("id", jstr(id))]);
    }
    let mut f = fam.clone();
    f.parts.retain(|p| p.id != id);
    if f.solids.is_empty() && f.parts.is_empty() {
        return err("fam.err.nosolids");
    }
    checked(f)
}
/// `setPart(fam, id, patch)`: family, at, rot, visible, values.
pub fn set_part(fam: &Family, id: &str, patch: &J) -> EditResult {
    let mut f = fam.clone();
    let Some(idx) = f.parts.iter().position(|x| x.id == id) else {
        return err_fill("fam.err.part", &[("id", jstr(id))]);
    };
    if let Some(v) = patch.get("family") {
        if !matches!(v, J::String(_)) || matches!(v, J::String(s) if *s == f.key) {
            return err_fill("fam.err.nestcycle", &[("name", jstr(id))]);
        }
        if let J::String(s) = v {
            f.parts[idx].family = s.clone();
        }
    }
    let ns = names(&f);
    if let Some(jat) = patch.get("at") {
        let mut at = [String::new(), String::new(), String::new()];
        for i in 0..3 {
            let elem = match jat {
                J::Array(a) => a.get(i),
                _ => None,
            };
            let src = expr_src_of(elem);
            if src.is_empty() {
                return err_fill("fam.err.field", &[("id", jstr(id)), ("field", jstr("at"))]);
            }
            match expr::parse(&src, Some(&ns)) {
                Ok(_) => at[i] = src,
                Err(er) => {
                    return err_fill(
                        "fam.err.unknown",
                        &[("where", jstr(&format!("part {id} at {}", ["x", "y", "z"][i]))), ("why", jstr(&er.message))],
                    );
                }
            }
        }
        f.parts[idx].at = at;
    }
    for k in ["rot", "visible"] {
        let Some(v) = patch.get(k) else {
            continue;
        };
        let src = expr_src_of(Some(v));
        if src.is_empty() {
            if k == "rot" {
                f.parts[idx].rot = None;
            } else {
                f.parts[idx].visible = None;
            }
            continue;
        }
        if let Err(er) = expr::parse(&src, Some(&ns)) {
            return err_fill("fam.err.unknown", &[("where", jstr(&format!("part {id} {k}"))), ("why", jstr(&er.message))]);
        }
        if k == "rot" {
            f.parts[idx].rot = Some(src);
        } else {
            f.parts[idx].visible = Some(src);
        }
    }
    if let Some(J::Object(pv)) = patch.get("values") {
        for (name, v) in pv {
            let src = expr_src_of(Some(v));
            if src.is_empty() {
                if let Some(vals) = &mut f.parts[idx].values {
                    vals.retain(|(k, _)| k != name);
                }
                continue;
            }
            if !expr::name_ok(name) {
                return err_fill("fam.err.param", &[("name", jstr(name))]);
            }
            if f.parts[idx].values.is_none() {
                f.parts[idx].values = Some(Vec::new());
            }
            if let Some(vals) = &mut f.parts[idx].values {
                if let Some(slot) = vals.iter_mut().find(|(k, _)| k == name) {
                    slot.1 = src;
                } else {
                    vals.push((name.clone(), src));
                }
            }
        }
        if f.parts[idx].values.as_ref().is_some_and(Vec::is_empty) {
            f.parts[idx].values = None;
        }
    }
    checked(f)
}

// ======================================================================================================== the 2D symbol
fn free_sym_id(fam: &Family) -> String {
    let have: Vec<String> = fam.symbol.as_ref().map(|s| s.parts.iter().map(|p| p.id.clone()).collect()).unwrap_or_default();
    let mut i = 1usize;
    loop {
        let id = format!("y{i}");
        if !have.iter().any(|x| *x == id) {
            return id;
        }
        i += 1;
    }
}
/// Where a new symbol part starts: inside the family's footprint (Width × Depth when it has them, else 300 mm; 8 mm on
/// a paper category).
fn sym_frame(fam: &Family) -> (String, String) {
    let has = |k: &str| fam.params.iter().any(|p| p.key == k && !is_word_kind(&p.kind));
    let own = if is_paper_category(fam.category.as_deref()) { "8" } else { "300" };
    (if has("Width") { "Width".into() } else { own.into() }, if has("Depth") { "Depth".into() } else { own.into() })
}
/// `addSymbolPart(fam, kind)`: add a part with the defaults of its kind.
pub fn add_symbol_part(fam: &Family, kind: &str) -> EditResult {
    if !SYMBOL_KINDS.contains(&kind) {
        return err_fill("fam.err.sympart", &[("id", jstr(kind))]);
    }
    let existing = fam.symbol.as_ref().map(|s| s.parts.len()).unwrap_or(0);
    if existing >= SYMBOL_PARTS {
        return err_fill("fam.err.toomany", &[("what", jstr("symbols")), ("n", J::from(SYMBOL_PARTS as i64))]);
    }
    let mut f = fam.clone();
    let id = free_sym_id(&f);
    let (w, d) = sym_frame(&f);
    let half = format!("(-{w} / 2)");
    let halfp = format!("({w} / 2)");
    let paper = is_paper_category(fam.category.as_deref());
    let mut p = SymPart { id: id.clone(), kind: kind.to_string(), ..SymPart::default() };
    let x0 = (half.clone(), "0".to_string(), halfp.clone(), d.clone());
    match kind {
        "rect" => {
            p.nums = vec![("x0".into(), x0.0), ("y0".into(), x0.1), ("x1".into(), x0.2), ("y1".into(), x0.3)];
            p.fill = Some("none".into());
        }
        "line" => {
            p.nums = vec![("x0".into(), x0.0), ("y0".into(), x0.1), ("x1".into(), x0.2), ("y1".into(), x0.3)];
        }
        "circle" => {
            p.nums = vec![("cx".into(), "0".into()), ("cy".into(), format!("({d} / 2)")), ("r".into(), format!("({d} / 4)"))];
            p.fill = Some("none".into());
        }
        "arc" => {
            p.nums = vec![
                ("cx".into(), "0".into()),
                ("cy".into(), "0".into()),
                ("r".into(), format!("({d} / 2)")),
                ("a0".into(), "0".into()),
                ("a1".into(), "90".into()),
            ];
        }
        "poly" => {
            p.pts = Some(vec![[half.clone(), "0".into()], [halfp.clone(), "0".into()], ["0".into(), d.clone()]]);
            p.closed = true;
            p.fill = Some("none".into());
        }
        _ => {
            let hh = if paper { "3" } else { "100" };
            p.nums = vec![("x".into(), "0".into()), ("y".into(), format!("({d} / 2)")), ("h".into(), hh.into())];
            p.text = Some("Text".into());
        }
    }
    let mode = fam.symbol.as_ref().map(|s| s.mode.clone()).filter(|m| !m.is_empty()).unwrap_or_else(|| "symbol".into());
    let mut parts = fam.symbol.as_ref().map(|s| s.parts.clone()).unwrap_or_default();
    parts.push(p);
    f.symbol = Some(Symbol { mode, parts });
    let mut r = checked(f);
    r.id = Some(id);
    r
}
/// `addHexagon(fam)`: a regular hexagon round the origin, `r` to its corners (paper mm on a head, family mm elsewhere).
pub fn add_hexagon(fam: &Family) -> EditResult {
    let r = add_symbol_part(fam, "poly");
    if !r.ok {
        return r;
    }
    let rid = r.id.clone().unwrap_or_default();
    let k = if is_paper_category(fam.category.as_deref()) { 4.0 } else { 300.0 };
    let h = js::round(k * 3.0f64.sqrt() / 2.0 * 1000.0) / 1000.0;
    let pts_f = [[k, 0.0], [k / 2.0, h], [-k / 2.0, h], [-k, 0.0], [-k / 2.0, -h], [k / 2.0, -h]];
    let pts: Vec<J> = pts_f.iter().map(|p| J::Array(vec![J::String(js::num_str(p[0])), J::String(js::num_str(p[1]))])).collect();
    let mut pm = Map::new();
    pm.insert("pts".into(), J::Array(pts));
    let f = r.fam.clone().unwrap_or_else(|| fam.clone());
    let mut set = set_symbol_part(&f, &rid, &J::Object(pm));
    set.id = Some(rid);
    set
}
/// `removeSymbolPart(fam, id)`.
pub fn remove_symbol_part(fam: &Family, id: &str) -> EditResult {
    if !fam.symbol.as_ref().is_some_and(|s| s.parts.iter().any(|p| p.id == id)) {
        return err_fill("fam.err.sympart", &[("id", jstr(id))]);
    }
    let mut f = fam.clone();
    let mut empty = false;
    if let Some(s) = &mut f.symbol {
        s.parts.retain(|p| p.id != id);
        empty = s.parts.is_empty();
    }
    if empty {
        f.symbol = None;
    }
    checked(f)
}
/// `duplicateSymbolPart(fam, id)`: put a copy right after the part.
pub fn duplicate_symbol_part(fam: &Family, id: &str) -> EditResult {
    let Some(pos) = fam.symbol.as_ref().and_then(|s| s.parts.iter().position(|x| x.id == id)) else {
        return err_fill("fam.err.sympart", &[("id", jstr(id))]);
    };
    let len = fam.symbol.as_ref().map(|s| s.parts.len()).unwrap_or(0);
    if len >= SYMBOL_PARTS {
        return err_fill("fam.err.toomany", &[("what", jstr("symbols")), ("n", J::from(SYMBOL_PARTS as i64))]);
    }
    let mut f = fam.clone();
    let nid = free_sym_id(&f);
    if let Some(s) = &mut f.symbol {
        let mut copy = s.parts[pos].clone();
        copy.id = nid.clone();
        s.parts.insert(pos + 1, copy);
    }
    let mut r = checked(f);
    r.id = Some(nid);
    r
}
/// Raw `pts` of a patch, as `setSymbolPart` copies them: numbers become their text (out of bounds or non-expression
/// elements become a marker the reader refuses).
fn sym_raw_expr(v: Option<&J>) -> String {
    match v {
        Some(J::Number(n)) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() && x.abs() <= SYMBOL_VALUE { js::num_str(x) } else { "(".into() }
        }
        Some(J::String(s)) => s.clone(),
        _ => "(".into(),
    }
}
fn sym_pts_raw(v: &J) -> Vec<[String; 2]> {
    match v {
        J::Array(a) => a
            .iter()
            .map(|pt| match pt {
                J::Array(pair) if pair.len() >= 2 => [sym_raw_expr(pair.first()), sym_raw_expr(pair.get(1))],
                _ => ["(".into(), "(".into()],
            })
            .collect(),
        _ => Vec::new(),
    }
}
/// `setSymbolPart(fam, id, patch)`: fill, text, closed, detail, pts, and the part's expression fields.
pub fn set_symbol_part(fam: &Family, id: &str, patch: &J) -> EditResult {
    let mut f = fam.clone();
    let Some(pidx) = f.symbol.as_ref().and_then(|s| s.parts.iter().position(|x| x.id == id)) else {
        return err_fill("fam.err.sympart", &[("id", jstr(id))]);
    };
    let entries: Vec<(String, J)> = match patch {
        J::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        _ => Vec::new(),
    };
    let ns = names(&f);
    for (k, v) in entries {
        let p = &mut f.symbol.as_mut().unwrap().parts[pidx];
        match k.as_str() {
            "fill" => {
                let s = js::trim(&js_string(Some(&v))).to_string();
                if s.is_empty() || s == "none" {
                    p.fill = Some("none".into());
                    continue;
                }
                if !FILL_KEYS.contains(&s.as_str()) && !expr::name_ok(&s) {
                    return err_fill("fam.err.symfield", &[("id", jstr(id)), ("field", jstr(&k))]);
                }
                p.fill = Some(s);
                continue;
            }
            "text" => {
                let raw = js_string(Some(&v));
                let cleaned: String = raw.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
                let s = js::slice16(&cleaned, SYMBOL_TEXT);
                if js::trim(&s).is_empty() {
                    return err_fill("fam.err.symfield", &[("id", jstr(id)), ("field", jstr(&k))]);
                }
                p.text = Some(s);
                continue;
            }
            "closed" => {
                p.closed = truthy(&v);
                continue;
            }
            "detail" => {
                p.detail = match &v {
                    J::String(s) if s == "medium" || s == "fine" => Some(s.clone()),
                    _ => None,
                };
                continue;
            }
            "pts" => {
                p.pts = Some(sym_pts_raw(&v));
                continue;
            }
            _ => {}
        }
        let optional = matches!(k.as_str(), "visible" | "pen" | "zmin" | "zmax" | "rot");
        let src = expr_src_of(Some(&v));
        if src.is_empty() {
            if optional {
                match k.as_str() {
                    "visible" => p.visible = None,
                    "pen" => p.pen = None,
                    "zmin" => p.zmin = None,
                    "zmax" => p.zmax = None,
                    _ => p.rot = None,
                }
                continue;
            }
            return err_fill("fam.err.symfield", &[("id", jstr(id)), ("field", jstr(&k))]);
        }
        if !optional && !symbol_fields(&p.kind).contains(&k.as_str()) {
            return err_fill("fam.err.symfield", &[("id", jstr(id)), ("field", jstr(&k))]);
        }
        if let Err(er) = expr::parse(&src, Some(&ns)) {
            return err_fill("fam.err.unknown", &[("where", jstr(&format!("symbol {id} {k}"))), ("why", jstr(&er.message))]);
        }
        match k.as_str() {
            "visible" => p.visible = Some(src),
            "pen" => p.pen = Some(src),
            "zmin" => p.zmin = Some(src),
            "zmax" => p.zmax = Some(src),
            "rot" => p.rot = Some(src),
            _ => {
                if let Some(slot) = p.nums.iter_mut().find(|(n, _)| *n == k) {
                    slot.1 = src;
                } else {
                    p.nums.push((k.clone(), src));
                }
            }
        }
    }
    checked(f)
}
/// `setSymbolArray(fam, id, spec)`: repeat a symbol part ({ count, dx, dy } or null).
pub fn set_symbol_array(fam: &Family, id: &str, spec: Option<&J>) -> EditResult {
    let mut f = fam.clone();
    let Some(pidx) = f.symbol.as_ref().and_then(|s| s.parts.iter().position(|x| x.id == id)) else {
        return err_fill("fam.err.sympart", &[("id", jstr(id))]);
    };
    if matches!(spec, None | Some(J::Null)) {
        f.symbol.as_mut().unwrap().parts[pidx].array = None;
        return checked(f);
    }
    let spec_v = spec.unwrap();
    let ns = names(&f);
    let mut arr = SymArray { count: String::new(), dx: "0".into(), dy: "0".into() };
    for k in ["count", "dx", "dy"] {
        let v = spec_v.get(k);
        let src = match v {
            Some(J::Number(n)) => expr::format_number(n.as_f64().unwrap_or(f64::NAN)),
            _ => {
                let raw = match v {
                    None | Some(J::Null) => {
                        if k == "count" {
                            String::new()
                        } else {
                            "0".to_string()
                        }
                    }
                    Some(x) => cc_cad::js::to_js_string(x),
                };
                let t = js::trim(&raw).to_string();
                if t.is_empty() { if k == "count" { String::new() } else { "0".into() } } else { t }
            }
        };
        if src.is_empty() {
            return err_fill("fam.err.symfield", &[("id", jstr(id)), ("field", jstr(&format!("array {k}")))]);
        }
        if let Err(er) = expr::parse(&src, Some(&ns)) {
            return err_fill("fam.err.unknown", &[("where", jstr(&format!("symbol {id} array {k}"))), ("why", jstr(&er.message))]);
        }
        match k {
            "count" => arr.count = src,
            "dx" => arr.dx = src,
            _ => arr.dy = src,
        }
    }
    f.symbol.as_mut().unwrap().parts[pidx].array = Some(arr);
    checked(f)
}
/// `setSymbolMode(fam, mode)`: the symbol drawn in the plan (`symbol`) or the cut of the solids (`cut`).
pub fn set_symbol_mode(fam: &Family, mode: Option<&str>) -> EditResult {
    if fam.symbol.is_none() {
        return err_fill("fam.err.sympart", &[("id", jstr(""))]);
    }
    let mut f = fam.clone();
    let m = if mode == Some("cut") { "cut" } else { "symbol" };
    if let Some(s) = &mut f.symbol {
        s.mode = m.to_string();
    }
    checked(f)
}
/// `moveSymbolPoint(fam, id, i, [x, y])`: move a point of a poly part.
pub fn move_symbol_point(fam: &Family, id: &str, i: i64, x: f64, y: f64) -> EditResult {
    let mut f = fam.clone();
    let Some(pidx) = f.symbol.as_ref().and_then(|s| s.parts.iter().position(|q| q.id == id)) else {
        return err_fill("fam.err.sympart", &[("id", jstr(id))]);
    };
    let p = &mut f.symbol.as_mut().unwrap().parts[pidx];
    if p.kind != "poly" {
        return err_fill("fam.err.sympart", &[("id", jstr(id))]);
    }
    let Some(pts) = &mut p.pts else {
        return err_fill("fam.err.sympart", &[("id", jstr(id))]);
    };
    if i < 0 || (i as usize) >= pts.len() {
        return err_fill("fam.err.sympart", &[("id", jstr(id))]);
    }
    let idx = i as usize;
    pts[idx] = [expr::format_number(x), expr::format_number(y)];
    checked(f)
}

// ======================================================================================================== profiles and paths
fn profile_pt_json(p: &ProfilePt) -> J {
    let mut a = vec![J::String(p.u.clone()), J::String(p.v.clone())];
    if p.bulge != 0.0 {
        a.push(js::jn(p.bulge));
    }
    J::Array(a)
}
/// `pointsOf(s)`: a profile's `[u, v, bulge?]` or a path's `[x, y, z]`.
pub fn points_of(s: &Solid) -> J {
    if s.op == "sweep" {
        match &s.path {
            Some(p) => J::Array(
                p.iter().map(|x| J::Array(vec![J::String(x[0].clone()), J::String(x[1].clone()), J::String(x[2].clone())])).collect(),
            ),
            None => J::Array(Vec::new()),
        }
    } else {
        match &s.profile {
            Some(pr) => J::Array(pr.iter().map(profile_pt_json).collect()),
            None => J::Array(Vec::new()),
        }
    }
}
/// `snap(v, step)`: round to a step (unchanged when the step is not positive).
pub fn snap(v: f64, step: f64) -> f64 {
    if step > 0.0 { js::round(v / step) * step } else { v }
}
/// `QUARTER` = tan(90° / 4): the bulge of a quarter arc.
pub fn quarter() -> f64 {
    (std::f64::consts::PI / 8.0).tan()
}
/// `cycleArc(b)`: straight → quarter arc left → quarter arc right → straight.
pub fn cycle_arc(b: f64) -> f64 {
    let x = if b == 0.0 || b.is_nan() { 0.0 } else { b };
    if x == 0.0 {
        round12(quarter())
    } else if x > 0.0 {
        round12(-quarter())
    } else {
        0.0
    }
}
/// `movePoint(fam, id, i, [u, v])`: a point moved to (u, v) (a path point keeps its z); bound points are refused.
pub fn move_point(fam: &Family, id: &str, i: i64, u: f64, v: f64) -> EditResult {
    let mut f = fam.clone();
    let Some(sidx) = f.solids.iter().position(|x| x.id == id) else {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    };
    if f.solids[sidx].op == "box" {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    }
    if f.solids[sidx].op == "sweep" {
        let Some(pts) = f.solids[sidx].path.as_mut() else {
            return err_fill("fam.err.points", &[("id", jstr(id))]);
        };
        if i < 0 || (i as usize) >= pts.len() {
            return err_fill("fam.err.points", &[("id", jstr(id))]);
        }
        let idx = i as usize;
        if expr::literal(&pts[idx][0]).is_none() || expr::literal(&pts[idx][1]).is_none() {
            return err("fam.err.bound");
        }
        pts[idx][0] = expr::format_number(u);
        pts[idx][1] = expr::format_number(v);
    } else {
        let Some(pts) = f.solids[sidx].profile.as_mut() else {
            return err_fill("fam.err.points", &[("id", jstr(id))]);
        };
        if i < 0 || (i as usize) >= pts.len() {
            return err_fill("fam.err.points", &[("id", jstr(id))]);
        }
        let idx = i as usize;
        if expr::literal(&pts[idx].u).is_none() || expr::literal(&pts[idx].v).is_none() {
            return err("fam.err.bound");
        }
        pts[idx].u = expr::format_number(u);
        pts[idx].v = expr::format_number(v);
    }
    checked(f)
}
fn js_splice_start(start_in: i64, len: usize) -> usize {
    let mut start = start_in;
    if start < 0 {
        start += len as i64;
        if start < 0 {
            start = 0;
        }
    }
    if start as usize > len { len } else { start as usize }
}
/// `insertPoint(fam, id, i, [u, v])`: a point put after point i (−1 = first).
pub fn insert_point(fam: &Family, id: &str, i: i64, u: f64, v: f64) -> EditResult {
    let mut f = fam.clone();
    let Some(sidx) = f.solids.iter().position(|x| x.id == id) else {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    };
    if f.solids[sidx].op == "box" {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    }
    let sweep = f.solids[sidx].op == "sweep";
    let len = if sweep {
        f.solids[sidx].path.as_ref().map(Vec::len).unwrap_or(0)
    } else {
        f.solids[sidx].profile.as_ref().map(Vec::len).unwrap_or(0)
    };
    if len >= fm::LIMIT_POINTS {
        return err_fill("fam.err.toomany", &[("what", jstr("points")), ("n", J::from(fm::LIMIT_POINTS as i64))]);
    }
    let start = js_splice_start(i + 1, len);
    if sweep {
        let z = {
            let base = i.max(0) as usize;
            f.solids[sidx].path.as_ref().and_then(|p| p.get(base)).map(|p| p[2].clone()).unwrap_or_else(|| "0".into())
        };
        if let Some(pts) = f.solids[sidx].path.as_mut() {
            pts.insert(start, [expr::format_number(u), expr::format_number(v), z]);
        }
    } else if let Some(pts) = f.solids[sidx].profile.as_mut() {
        pts.insert(start, ProfilePt { u: expr::format_number(u), v: expr::format_number(v), bulge: 0.0 });
    }
    checked(f)
}
/// `removePoint(fam, id, i)`.
pub fn remove_point(fam: &Family, id: &str, i: i64) -> EditResult {
    let mut f = fam.clone();
    let Some(sidx) = f.solids.iter().position(|x| x.id == id) else {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    };
    if f.solids[sidx].op == "box" {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    }
    let sweep = f.solids[sidx].op == "sweep";
    let len = if sweep {
        f.solids[sidx].path.as_ref().map(Vec::len).unwrap_or(0)
    } else {
        f.solids[sidx].profile.as_ref().map(Vec::len).unwrap_or(0)
    };
    if i < 0 || (i as usize) >= len || len <= if sweep { 2 } else { 3 } {
        return err_fill("fam.err.points", &[("id", jstr(id))]);
    }
    let idx = i as usize;
    if sweep {
        if let Some(pts) = f.solids[sidx].path.as_mut() {
            pts.remove(idx);
        }
    } else if let Some(pts) = f.solids[sidx].profile.as_mut() {
        pts.remove(idx);
    }
    checked(f)
}
/// `setBulge(fam, id, i, b)`: the segment from point i to the next: straight (0) or an arc (bulge).
pub fn set_bulge(fam: &Family, id: &str, i: i64, b: f64) -> EditResult {
    let mut f = fam.clone();
    let Some(sidx) = f.solids.iter().position(|x| x.id == id) else {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    };
    if f.solids[sidx].op == "box" {
        return err_fill("fam.err.solid", &[("id", jstr(id))]);
    }
    if f.solids[sidx].op == "sweep" {
        return err_fill("fam.err.points", &[("id", jstr(id))]);
    }
    let Some(pts) = f.solids[sidx].profile.as_ref() else {
        return err_fill("fam.err.points", &[("id", jstr(id))]);
    };
    if i < 0 || (i as usize) >= pts.len() {
        return err_fill("fam.err.points", &[("id", jstr(id))]);
    }
    let x = round12(if b == 0.0 || b.is_nan() { 0.0 } else { b });
    if x.abs() > 10.0 {
        return err_fill("fam.err.points", &[("id", jstr(id))]);
    }
    let idx = i as usize;
    if let Some(pts) = f.solids[sidx].profile.as_mut() {
        pts[idx].bulge = if x != 0.0 { x } else { 0.0 };
    }
    checked(f)
}

// ======================================================================================================== handles
const AX: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// `boundsOf(ev)`: the family's visible solids' bounds `[x0, y0, z0, x1, y1, z1]`, or None.
pub fn bounds_of(ev: &fm::Eval) -> Option<[f64; 6]> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for (_, s) in &ev.solids {
        if !s.visible {
            continue;
        }
        let z = solid_z(s);
        let Some(p) = plan_bounds(s) else {
            continue;
        };
        b[0] = js::min(b[0], p[0]);
        b[1] = js::min(b[1], p[1]);
        b[3] = js::max(b[3], p[2]);
        b[4] = js::max(b[4], p[3]);
        b[2] = js::min(b[2], z[0]);
        b[5] = js::max(b[5], z[1]);
    }
    if b[0].is_finite() { Some(b) } else { None }
}
/// A solid's height range `(z0, z1)`.
fn solid_z(s: &fm::ESolid) -> [f64; 2] {
    if s.op == "box" {
        let b = s.box_.unwrap_or([0.0; 6]);
        return [b[2], b[5]];
    }
    if s.op == "sweep" {
        let path = s.path.clone().unwrap_or_default();
        let r = s.radius.unwrap_or(0.0);
        let zs: Vec<f64> = path.iter().map(|p| p[2]).collect();
        return [cc_cad::js::min_of(zs.clone()) - r, cc_cad::js::max_of(zs) + r];
    }
    let plane = s.plane.as_deref().unwrap_or("xy");
    let at = s.at.unwrap_or(0.0);
    let prof = s.profile.clone().unwrap_or_default();
    let vs: Vec<f64> = prof.iter().map(|p| if plane == "xy" { at } else { p[1] }).collect();
    if s.op == "extrude" && plane == "xy" {
        return [at, at + s.depth.unwrap_or(0.0)];
    }
    if s.op == "revolve" && plane == "xy" {
        let r = cc_cad::js::max_of(prof.iter().map(|p| cc_cad::js::hypot(p[0], p[1])));
        return [at - r, at + r];
    }
    [cc_cad::js::min_of(vs.clone()), cc_cad::js::max_of(vs)]
}
fn handle_json(p: [f64; 3], axis: [f64; 3], label: &str, target: J) -> J {
    let mut m = Map::new();
    m.insert("p".into(), J::Array(p.iter().map(|x| js::jn(*x)).collect()));
    m.insert("axis".into(), J::Array(axis.iter().map(|x| js::jn(*x)).collect()));
    m.insert("label".into(), J::String(label.to_string()));
    m.insert("target".into(), target);
    J::Object(m)
}
fn rank(k: &str) -> i64 {
    match k {
        "Width" => 0,
        "Depth" => 1,
        "Height" => 2,
        _ => 3,
    }
}
fn solid_field_expr(raw: &Solid, field: &str) -> Option<String> {
    match field {
        "x0" | "y0" | "z0" | "x1" | "y1" | "z1" => {
            let idx = ["x0", "y0", "z0", "x1", "y1", "z1"].iter().position(|k| *k == field)?;
            raw.box_.as_ref().map(|b| b[idx].clone())
        }
        "visible" => raw.visible.clone(),
        "at" => raw.at.clone(),
        "depth" => raw.depth.clone(),
        "angle" => raw.angle.clone(),
        "radius" => raw.radius.clone(),
        _ => None,
    }
}
/// `sizeHandles(fam, values, ctx)`: one handle per input length parameter that pushes a face of the family out.
pub fn size_handles(fam: &Family, values: Option<&Map<String, J>>, ctx: &EvalCtx) -> J {
    let Ok(ev) = evaluate_family(fam, values, ctx) else {
        return J::Array(Vec::new());
    };
    let Some(b) = bounds_of(&ev) else {
        return J::Array(Vec::new());
    };
    let mut out: Vec<J> = Vec::new();
    let mut taken: Vec<usize> = Vec::new();
    let mut order: Vec<&Param> = input_params(fam).into_iter().filter(|p| p.kind == "length").collect();
    order.sort_by_key(|p| rank(&p.key));
    for p in order {
        let v = size_values_j(fam, values);
        let cur = v.get(&p.key).and_then(J::as_f64).unwrap_or(f64::NAN);
        let mut v2 = v.clone();
        v2.insert(p.key.clone(), js::jn(cur + 10.0));
        let Ok(e2) = evaluate_family(fam, Some(&v2), ctx) else {
            continue;
        };
        let Some(b2) = bounds_of(&e2) else {
            continue;
        };
        let mut best: Option<usize> = None;
        let mut bd = 0.5;
        for a in 0..3 {
            let d = b2[a + 3] - b[a + 3];
            if d > bd && !taken.contains(&a) {
                bd = d;
                best = Some(a);
            }
        }
        let Some(best) = best else {
            continue;
        };
        taken.push(best);
        let mut c = [(b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0, (b[2] + b[5]) / 2.0];
        c[best] = b[best + 3];
        let label = match &p.label {
            Some(l) if !l.is_empty() => l.clone(),
            _ => p.key.clone(),
        };
        let mut tm = Map::new();
        tm.insert("kind".into(), J::String("size".into()));
        tm.insert("key".into(), J::String(p.key.clone()));
        tm.insert("axis".into(), js::jn(best as f64));
        out.push(handle_json(c, AX[best], &label, J::Object(tm)));
        if taken.len() == 3 {
            break;
        }
    }
    J::Array(out)
}
/// `solidHandles(fam, values, id, ctx)`: a box's six faces; an extrusion's far end (depth) and start (at).
pub fn solid_handles(fam: &Family, values: Option<&Map<String, J>>, id: &str, ctx: &EvalCtx) -> J {
    let Ok(ev) = evaluate_family(fam, values, ctx) else {
        return J::Array(Vec::new());
    };
    let Some(s) = ev.solids.iter().find(|(k, _)| k == id).map(|(_, s)| s) else {
        return J::Array(Vec::new());
    };
    let Some(raw) = fam.solids.iter().find(|x| x.id == id) else {
        return J::Array(Vec::new());
    };
    if !s.visible {
        return J::Array(Vec::new());
    }
    let mut out: Vec<J> = Vec::new();
    let who = solid_who(raw);
    if s.op == "box" {
        let b = s.box_.unwrap_or([0.0; 6]);
        let c = [(b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0, (b[2] + b[5]) / 2.0];
        for a in 0..3 {
            for hi in 0..2 {
                let mut p = c;
                p[a] = b[a + hi * 3];
                let k0 = format!("{}0", ["x", "y", "z"][a]);
                let k1 = format!("{}1", ["x", "y", "z"][a]);
                let v0 = field_value(fam, values, ctx, &solid_field_expr(raw, &k0).unwrap_or_default());
                let field = if (v0 - b[a + hi * 3]).abs() < 1e-6 { k0 } else { k1 };
                let axis = if hi == 0 { [-AX[a][0], -AX[a][1], -AX[a][2]] } else { AX[a] };
                let mut tm = Map::new();
                tm.insert("kind".into(), J::String("field".into()));
                tm.insert("id".into(), J::String(id.to_string()));
                tm.insert("field".into(), J::String(field.clone()));
                tm.insert("axis".into(), js::jn(a as f64));
                out.push(handle_json(p, axis, &format!("{who} {field}"), J::Object(tm)));
            }
        }
    } else if s.op == "extrude" {
        let n = match s.plane.as_deref().unwrap_or("xy") {
            "xy" => 2usize,
            "xz" => 1,
            _ => 0,
        };
        let pb = plan_bounds(s).unwrap_or([0.0; 4]);
        let z = solid_z(s);
        let c = [(pb[0] + pb[2]) / 2.0, (pb[1] + pb[3]) / 2.0, (z[0] + z[1]) / 2.0];
        let at = s.at.unwrap_or(0.0);
        let depth = s.depth.unwrap_or(0.0);
        let mut end = c;
        end[n] = at + depth;
        let mut start = c;
        start[n] = at;
        let mut t1 = Map::new();
        t1.insert("kind".into(), J::String("field".into()));
        t1.insert("id".into(), J::String(id.to_string()));
        t1.insert("field".into(), J::String("depth".into()));
        t1.insert("axis".into(), js::jn(n as f64));
        t1.insert("base".into(), js::jn(at));
        out.push(handle_json(end, AX[n], &format!("{who} depth"), J::Object(t1)));
        let mut t2 = Map::new();
        t2.insert("kind".into(), J::String("field".into()));
        t2.insert("id".into(), J::String(id.to_string()));
        t2.insert("field".into(), J::String("at".into()));
        t2.insert("axis".into(), js::jn(n as f64));
        out.push(handle_json(start, [-AX[n][0], -AX[n][1], -AX[n][2]], &format!("{who} at"), J::Object(t2)));
    }
    J::Array(out)
}
/// A field's value for these values (NaN when it does not evaluate).
pub fn field_value(fam: &Family, values: Option<&Map<String, J>>, ctx: &EvalCtx, src: &str) -> f64 {
    if fam.script.is_some() {
        let Ok(p) = expr::parse(src, None) else {
            return f64::NAN;
        };
        let mut env: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
        for (k, v) in size_values(fam, None) {
            if let ParamValue::Num(n) = v {
                env.insert(k, n);
            }
        }
        if let Some(vals) = values {
            for (k, v) in vals {
                let n = match v {
                    J::Number(n) => n.as_f64().unwrap_or(f64::NAN),
                    J::Null => 0.0,
                    J::Bool(b) => f64::from(u8::from(*b)),
                    _ => f64::NAN,
                };
                env.insert(k.clone(), n);
            }
        }
        return expr::evaluate(&p.ast, &env).unwrap_or(f64::NAN);
    }
    let Ok(ev) = evaluate_family(fam, values, ctx) else {
        return f64::NAN;
    };
    let Ok(p) = expr::parse(src, None) else {
        return f64::NAN;
    };
    let mut env: std::collections::HashMap<String, f64> = ev.values.clone();
    for q in &ev.planes {
        env.insert(q.name.clone(), q.at);
    }
    expr::evaluate(&p.ast, &env).unwrap_or(f64::NAN)
}
/// The input parameters a field depends on, through the formulas of driven ones.
pub fn inputs_of(fam: &Family, src: &str) -> Vec<String> {
    let Ok(p) = expr::parse(src, None) else {
        return Vec::new();
    };
    let inputs: Vec<String> = input_params(fam).iter().map(|q| q.key.clone()).collect();
    let mut out: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    fn walk(nm: &str, fam: &Family, inputs: &[String], out: &mut Vec<String>, seen: &mut Vec<String>) {
        if seen.iter().any(|s| s == nm) {
            return;
        }
        seen.push(nm.to_string());
        if inputs.iter().any(|s| s == nm) {
            if !out.iter().any(|s| s == nm) {
                out.push(nm.to_string());
            }
            return;
        }
        let q = fam.params.iter().find(|x| x.key == nm);
        let from: Option<String> = match q {
            Some(q) => q.formula.clone(),
            None => fam.planes.iter().find(|x| x.name == nm).map(|x| x.offset.clone()),
        };
        if let Some(from) = from
            && let Ok(r) = expr::parse(&from, None)
        {
            for u in r.uses {
                walk(&u, fam, inputs, out, seen);
            }
        }
    }
    for u in &p.uses {
        walk(u, fam, &inputs, &mut out, &mut seen);
    }
    out
}
/// `solve1(g, x0, target)`: solve g(x) = target for x near x0 (secant, then a bracket and bisection).
pub fn solve1(mut g: impl FnMut(f64) -> f64, x0: f64, target: f64) -> Option<f64> {
    let mut f = |x: f64| -> f64 {
        let y = g(x);
        if y.is_finite() { y - target } else { f64::NAN }
    };
    let mut a = x0;
    let mut fa = f(a);
    if fa.is_finite() && fa.abs() < 1e-7 {
        return Some(a);
    }
    let mut b = x0 + js::max(1.0, x0.abs() * 0.01);
    let mut fb = f(b);
    let mut k = 0;
    while k < 40 && fa.is_finite() && fb.is_finite() && fb != fa {
        let c = b - fb * (b - a) / (fb - fa);
        let fc = f(c);
        if fc.is_finite() && fc.abs() < 1e-7 {
            return Some(c);
        }
        a = b;
        fa = fb;
        b = c;
        fb = fc;
        k += 1;
    }
    let g0 = f(x0);
    let mut step = 1.0f64;
    while step < 1e7 {
        for s in [x0 + step, x0 - step] {
            let gs = f(s);
            if g0.is_finite() && gs.is_finite() && cc_cad::js::sign(gs) != cc_cad::js::sign(g0) {
                let mut lo = x0;
                let mut hi = s;
                let mut glo = g0;
                for _ in 0..200 {
                    let mid = (lo + hi) / 2.0;
                    let gm = f(mid);
                    if !gm.is_finite() {
                        break;
                    }
                    if gm.abs() < 1e-7 || (hi - lo).abs() < 1e-9 {
                        return Some(mid);
                    }
                    if cc_cad::js::sign(gm) == cc_cad::js::sign(glo) {
                        lo = mid;
                        glo = gm;
                    } else {
                        hi = mid;
                    }
                }
            }
        }
        step *= 2.0;
    }
    None
}
/// `hotspotHandles(fam, values, ctx)`: the hotspots as handles for the preview (an edge's handle at its middle).
pub fn hotspot_handles(fam: &Family, values: Option<&Map<String, J>>, ctx: &EvalCtx) -> J {
    let Ok(ev) = evaluate_family(fam, values, ctx) else {
        return J::Array(Vec::new());
    };
    let out: Vec<J> = ev
        .hotspots
        .iter()
        .map(|h| {
            let mut p = h.p;
            if h.kind == "edge"
                && let Some(q) = h.q
            {
                for i in 0..3 {
                    p[i] = (p[i] + q[i]) / 2.0;
                }
            }
            let ax = match h.axis.as_str() {
                "x" => 0usize,
                "y" => 1,
                "z" => 2,
                _ => 0,
            };
            let label = if h.name.is_empty() { h.id.clone() } else { h.name.clone() };
            let mut tm = Map::new();
            tm.insert("kind".into(), J::String("hotspot".into()));
            tm.insert("id".into(), J::String(h.id.clone()));
            handle_json(p, AX[ax], &label, J::Object(tm))
        })
        .collect();
    J::Array(out)
}
fn pick_for_axis(cands: &[String], axis: f64) -> Option<String> {
    if let Some(k) = cands.iter().find(|k| rank(k) as f64 == axis) {
        return Some(k.clone());
    }
    let mut sorted = cands.to_vec();
    sorted.sort_by_key(|k| rank(k));
    sorted.first().cloned()
}
/// `dragHandle(fam, values, h, to, ctx)`: drag a handle (size, field or hotspot) to `to`.
pub fn drag_handle(fam: &Family, values: Option<&Map<String, J>>, h: &J, to: f64, ctx: &EvalCtx) -> J {
    let v = size_values_j(fam, values);
    let empty = J::Object(Map::new());
    let target = h.get("target").unwrap_or(&empty);
    let kind = target.get("kind").and_then(J::as_str).unwrap_or("");
    if kind == "hotspot" {
        let tid = target.get("id").and_then(J::as_str).unwrap_or("");
        let Some(hs) = fam.hotspots.iter().find(|x| x.id == tid) else {
            return err_json("fam.err.hotspot", &[("id", jstr(tid))]);
        };
        let ax = match hs.axis.as_str() {
            "x" => 0usize,
            "y" => 1,
            "z" => 2,
            _ => return err_json("fam.err.handle", &[]),
        };
        let mut vec = [0.0f64; 3];
        vec[ax] = to;
        let r = drag_hotspot(fam, values, tid, &vec, ctx);
        if r.get("ok").and_then(J::as_bool) == Some(true) {
            let mut vals = full_values_j(fam, values);
            if let Some(J::Object(rv)) = r.get("values") {
                for (k, x) in rv {
                    vals.insert(k.clone(), x.clone());
                }
            }
            let mut m = Map::new();
            m.insert("ok".into(), J::Bool(true));
            m.insert("fam".into(), fam.to_json());
            m.insert("values".into(), J::Object(vals));
            return J::Object(m);
        }
        return r;
    }
    let axis = target.get("axis").and_then(J::as_f64).unwrap_or(f64::NAN);
    if kind == "size" {
        let key = target.get("key").and_then(J::as_str).unwrap_or("").to_string();
        let vkey = v.get(&key).and_then(J::as_f64).unwrap_or(f64::NAN);
        let g = |x: f64| -> f64 {
            let mut v2 = v.clone();
            v2.insert(key.clone(), js::jn(x));
            match evaluate_family(fam, Some(&v2), ctx) {
                Ok(ev) => bounds_of(&ev).and_then(|b| b.get(axis as usize + 3).copied()).unwrap_or(f64::NAN),
                Err(_) => f64::NAN,
            }
        };
        let Some(x) = solve1(g, vkey, to) else {
            return err_json("fam.err.handle", &[]);
        };
        if !(x > 0.0) {
            return err_json("fam.err.handle", &[]);
        }
        let mut out = v.clone();
        out.insert(key.clone(), js::jn(round3(x)));
        let mut m = Map::new();
        m.insert("ok".into(), J::Bool(true));
        m.insert("fam".into(), fam.to_json());
        m.insert("values".into(), J::Object(out));
        return J::Object(m);
    }
    let id = target.get("id").and_then(J::as_str).unwrap_or("").to_string();
    let Some(raw) = fam.solids.iter().find(|s| s.id == id) else {
        return err_json("fam.err.solid", &[("id", jstr(&id))]);
    };
    let field = target.get("field").and_then(J::as_str).unwrap_or("").to_string();
    let base = target.get("base").and_then(J::as_f64);
    let want = if field == "depth" { to - base.unwrap_or(0.0) } else { to };
    let src = solid_field_expr(raw, &field).unwrap_or_default();
    if expr::literal(&src).is_some() {
        let mut pm = Map::new();
        pm.insert(field.clone(), js::jn(round3(want)));
        let r = set_solid(fam, &id, &J::Object(pm));
        if r.ok {
            let f = r.fam.clone().unwrap();
            let mut m = Map::new();
            m.insert("ok".into(), J::Bool(true));
            m.insert("fam".into(), f.to_json());
            m.insert("values".into(), J::Object(v));
            return J::Object(m);
        }
        return r.to_json();
    }
    let src_trim = js::trim(&src).to_string();
    let plane = fam.planes.iter().find(|q| q.name == src_trim && expr::literal(&q.offset).is_some()).cloned();
    if let Some(plane) = plane {
        let mut pm = Map::new();
        pm.insert("offset".into(), J::String(expr::format_number(round3(want))));
        let r = set_plane(fam, &plane.name, &J::Object(pm));
        if r.ok {
            let f = r.fam.clone().unwrap();
            let mut m = Map::new();
            m.insert("ok".into(), J::Bool(true));
            m.insert("fam".into(), f.to_json());
            m.insert("values".into(), J::Object(v));
            return J::Object(m);
        }
        return r.to_json();
    }
    let ins = inputs_of(fam, &src);
    if ins.is_empty() {
        return err_json("fam.err.handle", &[]);
    }
    let Some(key) = pick_for_axis(&ins, axis) else {
        return err_json("fam.err.handle", &[]);
    };
    let vkey = v.get(&key).and_then(J::as_f64).unwrap_or(f64::NAN);
    let g = |x: f64| -> f64 {
        let mut v2 = v.clone();
        v2.insert(key.clone(), js::jn(x));
        field_value(fam, Some(&v2), ctx, &src)
    };
    let Some(x) = solve1(g, vkey, want) else {
        return err_json("fam.err.handle", &[]);
    };
    if let Some(p) = fam.params.iter().find(|q| q.key == key)
        && p.kind == "length"
        && !(x > 0.0)
    {
        return err_json("fam.err.handle", &[]);
    }
    let mut out = v.clone();
    out.insert(key.clone(), js::jn(round3(x)));
    let mut m = Map::new();
    m.insert("ok".into(), J::Bool(true));
    m.insert("fam".into(), fam.to_json());
    m.insert("values".into(), J::Object(out));
    J::Object(m)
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

    fn arg_any_s(a: &[J], i: usize) -> String {
        match a.get(i) {
            Some(J::String(s)) => s.clone(),
            Some(x) => cc_cad::js::to_js_string(x),
            None => String::new(),
        }
    }
    fn arg_n(a: &[J], i: usize) -> f64 {
        cc_cad::js::to_number_opt(a.get(i))
    }
    fn arg_idx(a: &[J], i: usize) -> i64 {
        let x = arg_n(a, i);
        if x.is_finite() { x.trunc() as i64 } else { 0 }
    }
    fn arg_map(a: &[J], i: usize) -> Option<Map<String, J>> {
        a.get(i).and_then(|v| v.as_object()).cloned()
    }
    fn arr_num(x: Option<&J>) -> f64 {
        match x {
            Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
            _ => f64::NAN,
        }
    }
    fn arg_point(a: &[J], i: usize) -> (f64, f64) {
        let p = a.get(i);
        (arr_num(p.and_then(|x| x.get(0))), arr_num(p.and_then(|x| x.get(1))))
    }
    fn arg_vec3(a: &[J], i: usize) -> [f64; 3] {
        let p = a.get(i);
        [arr_num(p.and_then(|x| x.get(0))), arr_num(p.and_then(|x| x.get(1))), arr_num(p.and_then(|x| x.get(2)))]
    }
    fn ctx_of(a: &[J], i: usize) -> EvalCtx<'static> {
        let mut ctx = EvalCtx::default();
        if let Some(o) = a.get(i).and_then(|v| v.as_object()) {
            if let Some(d) = o.get("detail") {
                match d {
                    J::String(s) => ctx.detail = Some(crate::family_model::Detail::Named(s.clone())),
                    J::Number(n) => ctx.detail = Some(crate::family_model::Detail::Int(n.as_f64().unwrap_or(0.0) as i64)),
                    _ => {}
                }
            }
            if let Some(w) = o.get("wallThickness").and_then(J::as_f64) {
                ctx.wall_thickness = Some(w);
            }
            if let Some(f) = o.get("face").and_then(J::as_f64) {
                ctx.face = Some(f);
            }
        }
        ctx
    }
    fn resolver(o: &J) -> impl Fn(&str) -> Option<Family> + '_ {
        move |key: &str| o.get("families").and_then(|f| f.get(key)).map(read_family).and_then(|r| r.family)
    }

    #[test]
    fn family_edit_hotspots_parts_symbol_and_points_match_the_js_oracle() {
        let o = oracle();
        for c in o["addHotspot"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let opts = arg_j(&a, 0);
            let out = add_hotspot(&fam, &opts);
            check_edit(&format!("addHotspot {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removeHotspot"].as_array().unwrap() {
            let a = args(c);
            let out = remove_hotspot(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("removeHotspot {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setHotspot"].as_array().unwrap() {
            let a = args(c);
            let patch = if a.len() > 1 { arg_j(&a, 1) } else { J::Object(Map::new()) };
            let out = set_hotspot(&fam_of(&o, c), &arg_s(&a, 0), &patch);
            check_edit(&format!("setHotspot {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["addPart"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let opts = arg_j(&a, 1);
            let out = add_part(&fam, a.first(), &opts);
            check_edit(&format!("addPart {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removePart"].as_array().unwrap() {
            let a = args(c);
            let out = remove_part(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("removePart {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setPart"].as_array().unwrap() {
            let a = args(c);
            let patch = if a.len() > 1 { arg_j(&a, 1) } else { J::Object(Map::new()) };
            let out = set_part(&fam_of(&o, c), &arg_s(&a, 0), &patch);
            check_edit(&format!("setPart {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["addSymbolPart"].as_array().unwrap() {
            let a = args(c);
            let kind = if a.is_empty() { "rect".to_string() } else { arg_any_s(&a, 0) };
            let out = add_symbol_part(&fam_of(&o, c), &kind);
            check_edit(&format!("addSymbolPart {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["addHexagon"].as_array().unwrap() {
            let out = add_hexagon(&fam_of(&o, c));
            check_edit(&format!("addHexagon {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removeSymbolPart"].as_array().unwrap() {
            let a = args(c);
            let out = remove_symbol_part(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("removeSymbolPart {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["duplicateSymbolPart"].as_array().unwrap() {
            let a = args(c);
            let out = duplicate_symbol_part(&fam_of(&o, c), &arg_s(&a, 0));
            check_edit(&format!("duplicateSymbolPart {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setSymbolPart"].as_array().unwrap() {
            let a = args(c);
            let patch = if a.len() > 1 { arg_j(&a, 1) } else { J::Object(Map::new()) };
            let out = set_symbol_part(&fam_of(&o, c), &arg_s(&a, 0), &patch);
            check_edit(&format!("setSymbolPart {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setSymbolArray"].as_array().unwrap() {
            let a = args(c);
            let out = set_symbol_array(&fam_of(&o, c), &arg_s(&a, 0), a.get(1));
            check_edit(&format!("setSymbolArray {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setSymbolMode"].as_array().unwrap() {
            let a = args(c);
            let mode = match a.first() {
                Some(J::String(s)) => Some(s.clone()),
                _ => None,
            };
            let out = set_symbol_mode(&fam_of(&o, c), mode.as_deref());
            check_edit(&format!("setSymbolMode {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["moveSymbolPoint"].as_array().unwrap() {
            let a = args(c);
            let (x, y) = arg_point(&a, 2);
            let out = move_symbol_point(&fam_of(&o, c), &arg_s(&a, 0), arg_idx(&a, 1), x, y);
            check_edit(&format!("moveSymbolPoint {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["pointsOf"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let id = arg_s(&a, 0);
            let out = fam.solids.iter().find(|s| s.id == id).map(points_of).unwrap_or(J::Array(Vec::new()));
            check(&format!("pointsOf {}", c["name"]), &out, &c["out"]);
        }
        for c in o["snap"].as_array().unwrap() {
            let a = args(c);
            check(&format!("snap {}", c["name"]), &js::jn(snap(arg_n(&a, 0), arg_n(&a, 1))), &c["out"]);
        }
        for c in o["cycleArc"].as_array().unwrap() {
            let a = args(c);
            check(&format!("cycleArc {}", c["name"]), &js::jn(cycle_arc(arg_n(&a, 0))), &c["out"]);
        }
        for c in o["movePoint"].as_array().unwrap() {
            let a = args(c);
            let (u, v) = arg_point(&a, 2);
            let out = move_point(&fam_of(&o, c), &arg_s(&a, 0), arg_idx(&a, 1), u, v);
            check_edit(&format!("movePoint {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["insertPoint"].as_array().unwrap() {
            let a = args(c);
            let (u, v) = arg_point(&a, 2);
            let out = insert_point(&fam_of(&o, c), &arg_s(&a, 0), arg_idx(&a, 1), u, v);
            check_edit(&format!("insertPoint {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["removePoint"].as_array().unwrap() {
            let a = args(c);
            let out = remove_point(&fam_of(&o, c), &arg_s(&a, 0), arg_idx(&a, 1));
            check_edit(&format!("removePoint {}", c["name"]), &out.to_json(), &c["out"]);
        }
        for c in o["setBulge"].as_array().unwrap() {
            let a = args(c);
            let out = set_bulge(&fam_of(&o, c), &arg_s(&a, 0), arg_idx(&a, 1), arg_n(&a, 2));
            check_edit(&format!("setBulge {}", c["name"]), &out.to_json(), &c["out"]);
        }
    }

    #[test]
    fn family_edit_handles_and_drag_match_the_js_oracle() {
        let o = oracle();
        let resolve = resolver(&o);
        for c in o["boundsOf"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let vals = arg_map(&a, 0);
            let mut ctx = ctx_of(&a, 1);
            ctx.resolve = Some(&resolve);
            let out = match evaluate_family(&fam, vals.as_ref(), &ctx) {
                Ok(ev) => match bounds_of(&ev) {
                    Some(b) => J::Array(b.iter().map(|x| js::jn(*x)).collect()),
                    None => J::Null,
                },
                Err(_) => J::Null,
            };
            check(&format!("boundsOf {}", c["name"]), &out, &c["out"]);
        }
        for c in o["sizeHandles"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let vals = arg_map(&a, 0);
            let mut ctx = ctx_of(&a, 1);
            ctx.resolve = Some(&resolve);
            let out = size_handles(&fam, vals.as_ref(), &ctx);
            check(&format!("sizeHandles {}", c["name"]), &out, &c["out"]);
        }
        for c in o["solidHandles"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let vals = arg_map(&a, 0);
            let mut ctx = ctx_of(&a, 2);
            ctx.resolve = Some(&resolve);
            let out = solid_handles(&fam, vals.as_ref(), &arg_s(&a, 1), &ctx);
            check(&format!("solidHandles {}", c["name"]), &out, &c["out"]);
        }
        for c in o["hotspotHandles"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let vals = arg_map(&a, 0);
            let mut ctx = ctx_of(&a, 1);
            ctx.resolve = Some(&resolve);
            let out = hotspot_handles(&fam, vals.as_ref(), &ctx);
            check(&format!("hotspotHandles {}", c["name"]), &out, &c["out"]);
        }
        for c in o["inputsOf"].as_array().unwrap() {
            let a = args(c);
            let out = str_list(inputs_of(&fam_of(&o, c), &arg_s(&a, 0)));
            check(&format!("inputsOf {}", c["name"]), &out, &c["out"]);
        }
        for c in o["solve1"].as_array().unwrap() {
            let a = args(c);
            let gexpr = arg_s(&a, 0);
            let p = expr::parse(&gexpr, None).ok();
            let g = |x: f64| -> f64 {
                let Some(p) = &p else {
                    return f64::NAN;
                };
                let env: Vec<(String, f64)> = vec![("x".to_string(), x)];
                expr::evaluate(&p.ast, &env).unwrap_or(f64::NAN)
            };
            let out = match solve1(g, arg_n(&a, 1), arg_n(&a, 2)) {
                Some(v) => js::jn(v),
                None => J::Null,
            };
            check(&format!("solve1 {}", c["name"]), &out, &c["out"]);
        }
        for c in o["dragHotspot"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let vals = arg_map(&a, 0);
            let to = arg_vec3(&a, 2);
            let mut ctx = ctx_of(&a, 3);
            ctx.resolve = Some(&resolve);
            let out = drag_hotspot(&fam, vals.as_ref(), &arg_s(&a, 1), &to, &ctx);
            check(&format!("dragHotspot {}", c["name"]), &out, &c["out"]);
        }
        for c in o["dragHandle"].as_array().unwrap() {
            let a = args(c);
            let fam = fam_of(&o, c);
            let vals = arg_map(&a, 0);
            let handle = arg_j(&a, 1);
            let mut ctx = ctx_of(&a, 3);
            ctx.resolve = Some(&resolve);
            let out = drag_handle(&fam, vals.as_ref(), &handle, arg_n(&a, 2), &ctx);
            check(&format!("dragHandle {}", c["name"]), &out, &c["out"]);
        }
    }
}

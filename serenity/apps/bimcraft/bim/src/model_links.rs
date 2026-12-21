//! link-look.js + model-links.js — linked models for coordination (0.6 DF.21, session `bim-draw`; link looks MW.322):
//! another IFC shown beside the model by reference (never merged), where it goes, and the link written into the model.
//! In the file: an IfcDocumentReference (Location = the linked file's name or path, Identification "link-<n>", Name =
//! its file name; IFC2X3: Location, ItemReference, Name) associated with the project by IfcRelAssociatesDocument, and
//! its placement in the project's property set `CadCraft_Links`: one IfcText per link, named by its Identification,
//! holding JSON `{ mode: 'file' | 'map' | 'points', m: 4 × 4 (column-major), look? }`. A link's default look (pale, one
//! colour, one pen, see-through, hidden, line weights) travels in that JSON; a view's own entry is kept per view in the
//! project's `CadCraft_LinkLooks`, one IfcText per view key. No DOM (the JavaScript 0.14.0 `app/link-look.js` and
//! `app/model-links.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::api::R;
use crate::doc_view_looks::is_look_view_key;
use crate::draw::writer::{W, row};
use crate::js::{self, num_str, slice16, str_num};
use crate::util::{M4, apply4, inv4, mul4};
use crate::wapi::{JV, P};

pub const LINKLOOKS_PSET: &str = "CadCraft_LinkLooks";
pub const LINK_STYLES: [&str; 4] = ["asis", "pale", "color", "pen"];
pub const LINK_KINDS: [&str; 7] = ["wall", "slab", "column", "door", "stair", "service", "other"];
pub const FADE_GREY: &str = "#c9cdd2";
pub const LINKS_PSET: &str = "CadCraft_Links";
pub const I4: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
const ASIS_COLOR: &str = "#2563eb";
const ASIS_PEN: f64 = 0.13;

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn jobj(pairs: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn truthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(J::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}
/// JS `Math.round(x)`: halves round toward +∞.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    (x + 0.5).floor()
}

fn hex_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

/// `num(v, lo, hi)`: a finite number clamped, else None.
fn clamp_num(v: f64, lo: f64, hi: f64) -> Option<f64> {
    if v.is_finite() { Some(v.max(lo).min(hi)) } else { None }
}
/// `mm(v)`: a pen weight in mm (0.05–2, two decimals), else None.
fn mm(v: f64) -> Option<f64> {
    clamp_num(v, 0.05, 2.0).map(|n| js_round(n * 100.0) / 100.0)
}

/// `cleanTable(t)`: line weights per kind, each `{ cut, view }` in mm.
pub fn clean_table(t: Option<&J>) -> J {
    let mut out = Map::new();
    let Some(J::Object(obj)) = t else { return J::Object(out) };
    for k in LINK_KINDS {
        let Some(r) = obj.get(k) else { continue };
        if r.is_null() {
            continue;
        }
        let scalar = match r {
            J::Number(_) | J::String(_) => Some(js_number(Some(r))),
            _ => None,
        };
        if let Some(n) = scalar {
            if let Some(v) = mm(n) {
                out.insert(k.to_string(), jobj(vec![("cut", jnum(v)), ("view", jnum(v))]));
            }
            continue;
        }
        let cut = mm(js_number(r.get("cut")));
        let view = mm(js_number(r.get("view")));
        if cut.is_some() || view.is_some() {
            let c = cut.or(view).unwrap_or(0.0);
            let v = view.or(cut).unwrap_or(0.0);
            out.insert(k.to_string(), jobj(vec![("cut", jnum(c)), ("view", jnum(v))]));
        }
    }
    J::Object(out)
}

/// `ASIS`: the look a link has without one of its own.
pub fn asis() -> J {
    jobj(vec![
        ("show", J::Bool(true)),
        ("style", jstr("asis")),
        ("color", jstr(ASIS_COLOR)),
        ("pen", jnum(ASIS_PEN)),
        ("seeThrough", jnum(0.0)),
        ("weights", jstr("model")),
        ("table", J::Object(Map::new())),
    ])
}

/// `cleanLook(o)`: a look as kept, made safe; None when it is not a look at all.
pub fn clean_look(o: Option<&J>) -> Option<J> {
    let Some(J::Object(obj)) = o else { return None };
    let style = obj.get("style").and_then(J::as_str).filter(|s| LINK_STYLES.contains(s)).unwrap_or("asis");
    let show = !matches!(obj.get("show"), Some(J::Bool(false)));
    let color =
        obj.get("color").and_then(J::as_str).filter(|s| hex_ok(s)).map(|s| s.to_lowercase()).unwrap_or_else(|| ASIS_COLOR.to_string());
    let pen = mm(js_number(obj.get("pen"))).unwrap_or(ASIS_PEN);
    let see_through = js_round(clamp_num(js_number(obj.get("seeThrough")), 0.0, 100.0).unwrap_or(0.0));
    let weights = if obj.get("weights").and_then(J::as_str) == Some("table") { "table" } else { "model" };
    let table = clean_table(obj.get("table"));
    Some(jobj(vec![
        ("show", J::Bool(show)),
        ("style", jstr(style)),
        ("color", jstr(&color)),
        ("pen", jnum(pen)),
        ("seeThrough", jnum(see_through)),
        ("weights", jstr(weights)),
        ("table", table),
    ]))
}

/// `lookFor(link, perView)`: the view's own entry, else the link's default, else as is.
pub fn look_for(link: Option<&J>, per_view: Option<&J>) -> J {
    if let Some(l) = clean_look(per_view) {
        return l;
    }
    if let Some(l) = clean_look(link.and_then(|l| l.get("look"))) {
        return l;
    }
    asis()
}

/// `isAsIs(l)`: shown as the model itself draws it.
pub fn is_as_is(l: &J) -> bool {
    truthy(l.get("show"))
        && l.get("style").and_then(J::as_str) == Some("asis")
        && l.get("weights").and_then(J::as_str) == Some("model")
        && !truthy(l.get("seeThrough"))
}

/// `kindOfClass(cls)`: the draw kind of an IFC class name.
pub fn kind_of_class(cls: &str) -> &'static str {
    let c = cls.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|p| c.starts_with(p));
    if has(&["ifcwall", "ifccurtainwall"]) {
        return "wall";
    }
    if has(&["ifcslab", "ifcfooting", "ifcroof", "ifccovering", "ifcplate"]) {
        return "slab";
    }
    if has(&["ifccolumn", "ifcbeam", "ifcmember"]) {
        return "column";
    }
    if has(&["ifcdoor", "ifcwindow"]) {
        return "door";
    }
    if has(&["ifcstair", "ifcramp", "ifcrailing"]) {
        return "stair";
    }
    if has(&[
        "ifcflow",
        "ifcdistribution",
        "ifcpipe",
        "ifcduct",
        "ifccable",
        "ifcenergy",
        "ifcelectric",
        "ifclightfixture",
        "ifcsanitary",
        "ifcsensor",
        "ifcactuator",
        "ifcalarm",
        "ifcfire",
        "ifcunitary",
        "ifcboiler",
        "ifcchiller",
        "ifcpump",
        "ifcfan",
        "ifcvalve",
        "ifcoutlet",
        "ifcswitch",
        "ifcjunction",
        "ifcprotective",
        "ifctransformer",
        "ifcmotor",
    ]) {
        return "service";
    }
    "other"
}

fn rgb(h: &str) -> Option<[f64; 3]> {
    if !hex_ok(h) {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).ok().map(f64::from);
    Some([p(1)?, p(3)?, p(5)?])
}

fn hex(a: [f64; 3]) -> String {
    let mut s = String::from("#");
    for v in a {
        let n = v.clamp(0.0, 255.0).round() as u8;
        s.push_str(&format!("{n:02x}"));
    }
    s
}

/// `paleMix(color, paper, t)`: t = 0 gives the color, 1 the paper.
pub fn pale_mix(color: &str, paper: &str, t: f64) -> String {
    let a = rgb(color).or_else(|| rgb(FADE_GREY)).unwrap_or([0.0; 3]);
    let b = rgb(paper).or_else(|| rgb("#ffffff")).unwrap_or([255.0; 3]);
    hex([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t])
}

/// `penOf(look, kind, cut, paper, inkHex)`: the colour, mm (null = the model's own pen) and alpha of one line.
pub fn pen_of(look: &J, kind: &str, cut: bool, paper: &str, ink_hex: &str) -> J {
    let style = sval(look.get("style"));
    let mut color: Option<String> = None;
    let alpha = 1.0;
    if style == "pale" {
        color = Some(pale_mix(ink_hex, paper, 0.7));
    } else if style == "color" || style == "pen" {
        color = look.get("color").and_then(J::as_str).map(str::to_string);
    }
    let mut w: Option<f64> = None;
    if style == "pen" {
        let p = js_number(look.get("pen"));
        if p.is_finite() {
            w = Some(p);
        }
    } else if look.get("weights").and_then(J::as_str) == Some("table") {
        if let Some(r) = look.get("table").and_then(|t| t.get(kind)) {
            let v = js_number(if cut { r.get("cut") } else { r.get("view") });
            if v.is_finite() {
                w = Some(v);
            }
        }
    }
    jobj(vec![("color", color.map_or(J::Null, |c| jstr(&c))), ("mm", w.map_or(J::Null, jnum)), ("alpha", jnum(alpha))])
}

/// An IFC line's attribute value as `val(v)` (`None` when it is null / undefined).
fn val_or(line: &crate::wapi::Line, name: &str) -> Option<P> {
    match line.get(name) {
        None | Some(JV::Null) => None,
        Some(v) => Some(v.val()),
    }
}

fn m4_of_j(v: Option<&J>) -> Option<M4> {
    let a = v?.as_array()?;
    if a.len() != 16 {
        return None;
    }
    let mut m = [0.0; 16];
    for (i, x) in a.iter().enumerate() {
        let n = x.as_f64()?;
        if !n.is_finite() {
            return None;
        }
        m[i] = n;
    }
    Some(m)
}

fn m4_j(m: &M4) -> J {
    J::Array(m.iter().map(|v| jnum(*v)).collect())
}

/// `mapMatrix(hostGeo, linkGeo, hostUnitMm, linkUnitMm)`: the link's file mm → the model's file mm through both files'
/// map conversions; None unless both are `map` georeferences.
pub fn map_matrix(hg: Option<&J>, lg: Option<&J>, host_unit_mm: f64, link_unit_mm: f64) -> Option<M4> {
    let (hg, lg) = (hg?, lg?);
    if hg.get("kind").and_then(J::as_str) != Some("map") || lg.get("kind").and_then(J::as_str) != Some("map") {
        return None;
    }
    let scale = |k: f64| -> M4 { [k, 0.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 0.0, 1.0] };
    let lm = m4_of_j(lg.get("matrix"))?;
    let hm = m4_of_j(hg.get("matrix"))?;
    let lg_u = js_number(lg.get("mapUnitM"));
    let hg_u = js_number(hg.get("mapUnitM"));
    if !lg_u.is_finite() || !hg_u.is_finite() || link_unit_mm == 0.0 || host_unit_mm == 0.0 {
        return None;
    }
    let link_to_metres = mul4(&scale(lg_u), &mul4(&lm, &scale(1.0 / link_unit_mm)));
    let inv_hm = inv4(&hm).unwrap_or([f64::NAN; 16]);
    let metres_to_host = mul4(&scale(host_unit_mm), &mul4(&inv_hm, &scale(1.0 / hg_u)));
    Some(mul4(&metres_to_host, &link_to_metres))
}

fn pt3(v: Option<&J>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    let g = |i: usize| a.get(i).and_then(J::as_f64).or_else(|| if i >= 2 { Some(0.0) } else { None });
    Some([g(0)?, g(1)?, g(2).unwrap_or(0.0)])
}

/// `pairsMatrix(pairs)`: [[link0, host0], [link1, host1]] (file mm, Z up) → the turn about Z that carries the first pair's
/// direction onto the second's, then the move of the first point.
pub fn pairs_matrix(pairs: &J) -> Option<M4> {
    let a = pairs.as_array()?;
    let l0 = pt3(a.first()?.get(0))?;
    let h0 = pt3(a.first()?.get(1))?;
    let l1 = pt3(a.get(1)?.get(0))?;
    let h1 = pt3(a.get(1)?.get(1))?;
    let ang = (h1[1] - h0[1]).atan2(h1[0] - h0[0]) - (l1[1] - l0[1]).atan2(l1[0] - l0[0]);
    let c = ang.cos();
    let s = ang.sin();
    let r = [c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let r0 = apply4(&r, l0[0], l0[1], l0[2]);
    Some([c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, h0[0] - r0[0], h0[1] - r0[1], h0[2] - r0[2], 1.0])
}

/// `sceneAdjust(m, F)`: the same change in the scene (F = file mm → scene).
pub fn scene_adjust(m: &M4, f: &M4) -> M4 {
    mul4(f, &mul4(m, &inv4(f).unwrap_or([f64::NAN; 16])))
}

/// `fileOfScene(A, F)`: a change made in the scene, back to file mm.
pub fn file_of_scene(a: &M4, f: &M4) -> M4 {
    mul4(&inv4(f).unwrap_or([f64::NAN; 16]), &mul4(a, f))
}

fn project_id(w: &W<'_>) -> Option<Id> {
    w.api.ids("IFCPROJECT", false).into_iter().next()
}

fn is_link_id(id: &str) -> bool {
    match id.strip_prefix("link-") {
        Some(rest) => !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

/// `readLinkLooks(w)`: view key → { link id → look } from the project's `CadCraft_LinkLooks`.
pub fn read_link_looks(w: &mut W<'_>) -> R<J> {
    let mut out = Map::new();
    let Some(pj) = project_id(w) else { return Ok(J::Object(out)) };
    let ps = w.read_pset(pj, LINKLOOKS_PSET)?;
    let Some(ps) = ps else { return Ok(J::Object(out)) };
    let mut keys: Vec<(String, P)> = ps.into_iter().collect();
    keys.sort_by(|a, b| a.0.cmp(&b.0));
    for (k, v) in keys {
        if !is_look_view_key(&k) || !v.truthy() {
            continue;
        }
        let Ok(o) = serde_json::from_str::<J>(&v.string()) else { continue };
        if o.get("format").and_then(J::as_str) != Some("cadcraft-linklooks") {
            continue;
        }
        let Some(links) = o.get("links").and_then(J::as_object) else { continue };
        let mut m = Map::new();
        for (id, l) in links {
            if !is_link_id(id) {
                continue;
            }
            if let Some(c) = clean_look(Some(l)) {
                m.insert(id.clone(), c);
            }
        }
        if !m.is_empty() {
            out.insert(k, J::Object(m));
        }
    }
    Ok(J::Object(out))
}

fn link_looks_text(links: &Map<String, J>) -> String {
    serde_json::to_string(&jobj(vec![("format", jstr("cadcraft-linklooks")), ("version", jnum(1.0)), ("links", J::Object(links.clone()))]))
        .unwrap_or_default()
}

/// `setLinkLookIn(w, key, id, look)`: one link's look in one view; a falsy look takes the view's entry away.
pub fn set_link_look_in(w: &mut W<'_>, key: &str, id: &str, look: Option<&J>) -> Result<(), String> {
    if !is_look_view_key(key) {
        return Err("model.err.look.view".into());
    }
    if !is_link_id(id) {
        return Err("model.err.link.none".into());
    }
    let some_look = look.filter(|l| truthy(Some(l)));
    let c = some_look.and_then(|v| clean_look(Some(v)));
    if some_look.is_some() && c.is_none() {
        return Err("model.err.look.value".into());
    }
    let cur_j = read_link_looks(w).map_err(|e| e.0)?;
    let mut cur: Map<String, J> = cur_j.get(key).and_then(J::as_object).cloned().unwrap_or_default();
    match c {
        Some(l) => {
            cur.insert(id.to_string(), l);
        }
        None => {
            cur.remove(id);
        }
    }
    let Some(pj) = project_id(w) else { return Err("model.err.link.noproject".into()) };
    let text = if cur.is_empty() { String::new() } else { link_looks_text(&cur) };
    w.upsert_pset(pj, LINKLOOKS_PSET, &[row(key, "IFCTEXT", P::s(&text))]).map_err(|e| e.0)?;
    Ok(())
}

/// `setLinkLook(key, id, look)`: the operation around [`set_link_look_in`].
pub fn set_link_look(w: &mut W<'_>, key: &str, id: &str, look: Option<&J>) -> Result<J, String> {
    set_link_look_in(w, key, id, look)?;
    let Some(pj) = project_id(w) else { return Err("model.err.link.noproject".into()) };
    Ok(jobj(vec![("id", jnum(pj)), ("ids", J::Array(Vec::new()))]))
}

/// `copyLinkLookIn(w, id, from, to)`: a duplicated view takes the look along → 1, or 0 when nothing was kept.
pub fn copy_link_look_in(w: &mut W<'_>, id: &str, from: &str, to: &str) -> R<usize> {
    let all = read_link_looks(w)?;
    let Some(l) = all.get(from).and_then(|m| m.get(id)).cloned() else { return Ok(0) };
    set_link_look_in(w, to, id, Some(&l)).map_err(crate::api::JsErr)?;
    Ok(1)
}

/// One linked model as read from the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub ref_id: Id,
    pub rel: Id,
    pub id: String,
    pub name: String,
    pub location: String,
    pub mode: String,
    pub m: M4,
    pub look: Option<J>,
}

impl Link {
    /// The JS record's JSON shape.
    pub fn to_json(&self) -> J {
        jobj(vec![
            ("ref", jnum(self.ref_id)),
            ("rel", jnum(self.rel)),
            ("id", jstr(&self.id)),
            ("name", jstr(&self.name)),
            ("location", jstr(&self.location)),
            ("mode", jstr(&self.mode)),
            ("m", m4_j(&self.m)),
            ("look", self.look.clone().unwrap_or(J::Null)),
        ])
    }
}

/// `readLinks(w)`: linked models written into the model (ours only: `link-<n>` document references associated with the
/// project).
pub fn read_links(w: &mut W<'_>) -> R<Vec<Link>> {
    let mut out = Vec::new();
    let Some(pj) = project_id(w) else { return Ok(out) };
    let ps = w.read_pset(pj, LINKS_PSET)?.unwrap_or_default();
    for rid in w.ids("IFCRELASSOCIATESDOCUMENT") {
        let Some(r) = w.line(rid)? else { continue };
        if !r.a("RelatedObjects").hrefs().iter().any(|h| *h == pj) {
            continue;
        }
        let Some(did) = r.a("RelatingDocument").href() else { continue };
        let Some(d) = w.line(did)? else { continue };
        if !d.class.to_ascii_lowercase().contains("documentreference") {
            continue;
        }
        let ident = match val_or(&d, "Identification") {
            Some(p) => p,
            None => val_or(&d, "ItemReference").unwrap_or(P::Undef),
        };
        let id = if ident.truthy() { ident.string() } else { String::new() };
        if !is_link_id(&id) {
            continue;
        }
        let meta_txt = ps.get(&id).map(|p| p.string()).unwrap_or_default();
        let meta = serde_json::from_str::<J>(&meta_txt).ok().filter(|v| v.is_object()).unwrap_or_else(|| J::Object(Map::new()));
        let mode = match meta.get("mode").and_then(J::as_str) {
            Some(m @ ("file" | "map" | "points")) => m.to_string(),
            _ => "file".to_string(),
        };
        let m = m4_of_j(meta.get("m")).unwrap_or(I4);
        let look = clean_look(meta.get("look"));
        out.push(Link {
            ref_id: did,
            rel: rid,
            id,
            name: d.a("Name").text_or_empty(),
            location: d.a("Location").text_or_empty(),
            mode,
            m,
            look,
        });
    }
    Ok(out)
}

/// `metaText(mode, m, look)`: the JSON kept per link in `CadCraft_Links`.
fn meta_text(mode: &J, m: &M4, look: Option<&J>) -> String {
    let rounded: Vec<J> = m.iter().map(|v| jnum(js_round(v * 1e9) / 1e9)).collect();
    let mut o = Map::new();
    o.insert("mode".into(), mode.clone());
    o.insert("m".into(), J::Array(rounded));
    if let Some(l) = look {
        o.insert("look".into(), l.clone());
    }
    serde_json::to_string(&J::Object(o)).unwrap_or_default()
}

/// `addLink({ name, location, mode, m, look })`: one document reference for the linked file, related to the project,
/// its placement in `CadCraft_Links` under the next free `link-<n>`.
pub fn add_link(w: &mut W<'_>, spec: &J) -> Result<J, String> {
    let Some(pj) = project_id(w) else { return Err("model.err.link.noproject".into()) };
    let have = read_links(w).map_err(|e| e.0)?;
    let mut n = 1usize;
    while have.iter().any(|x| x.id == format!("link-{n}")) {
        n += 1;
    }
    let fixed_id = format!("link-{n}");
    let m_new = m4_of_j(spec.get("m")).unwrap_or(I4);
    let name = sval(spec.get("name"));
    let location = sval(spec.get("location"));
    let loc_src = if location.is_empty() { name.clone() } else { location.clone() };
    let loc_s = slice16(&loc_src, 255);
    let name_jv = w.l(&name);
    let ident = w.t("IFCIDENTIFIER", P::s(&fixed_id));
    let ref_id = if w.v4 {
        let loc = w.t("IFCURIREFERENCE", P::s(&loc_s));
        w.make("IFCDOCUMENTREFERENCE", vec![loc, ident, name_jv, JV::Null, JV::Null]).map_err(|e| e.0)?
    } else {
        let loc = w.t("IFCLABEL", P::s(&loc_s));
        w.make("IFCDOCUMENTREFERENCE", vec![loc, ident, name_jv]).map_err(|e| e.0)?
    };
    let g = w.guid();
    let oh = w.owner_history();
    let _rel =
        w.make("IFCRELASSOCIATESDOCUMENT", vec![g, oh, JV::Null, JV::Null, JV::L(vec![JV::H(pj)]), JV::H(ref_id)]).map_err(|e| e.0)?;
    let mode_j = spec.get("mode").cloned().unwrap_or_else(|| jstr("file"));
    let look = clean_look(spec.get("look"));
    let text = meta_text(&mode_j, &m_new, look.as_ref());
    w.upsert_pset(pj, LINKS_PSET, &[row(&fixed_id, "IFCTEXT", P::s(&text))]).map_err(|e| e.0)?;
    Ok(jobj(vec![("id", jnum(ref_id)), ("ids", J::Array(Vec::new())), ("link", jstr(&fixed_id))]))
}

/// `changeLink(id, { mode, m, location, look })`: the link's placement (mode, matrix, default look; `look: null` takes
/// the look away, left out keeps it) and/or its location.
pub fn change_link(w: &mut W<'_>, id: &str, ch: &J) -> Result<J, String> {
    let l = read_links(w).map_err(|e| e.0)?.into_iter().find(|x| x.id == id).ok_or_else(|| "model.err.link.none".to_string())?;
    let look_present = ch.get("look").is_some();
    let look_val = ch.get("look");
    if look_present && !matches!(look_val, Some(J::Null)) && clean_look(look_val).is_none() {
        return Err("model.err.look.value".into());
    }
    let mode_given = ch.get("mode").filter(|v| truthy(Some(v)));
    let m_given = ch.get("m").filter(|v| truthy(Some(v)));
    if mode_given.is_some() || m_given.is_some() || look_present {
        let mode_j = match mode_given {
            Some(v) => v.clone(),
            None => jstr(&l.mode),
        };
        let m_new = m_given.and_then(|v| m4_of_j(Some(v))).unwrap_or(l.m);
        let look_new = if look_present { look_val.and_then(|v| clean_look(Some(v))) } else { l.look.clone() };
        let Some(pj) = project_id(w) else { return Err("model.err.link.noproject".into()) };
        let text = meta_text(&mode_j, &m_new, look_new.as_ref());
        w.upsert_pset(pj, LINKS_PSET, &[row(id, "IFCTEXT", P::s(&text))]).map_err(|e| e.0)?;
    }
    if let Some(loc) = ch.get("location").filter(|v| truthy(Some(v))) {
        let loc_s = slice16(&sval(Some(loc)), 255);
        let loc = if w.v4 { w.t("IFCURIREFERENCE", P::s(&loc_s)) } else { w.t("IFCLABEL", P::s(&loc_s)) };
        let mut d = w.touch(l.ref_id).map_err(|e| e.0)?;
        d.set("Location", loc);
        w.write(&mut d).map_err(|e| e.0)?;
    }
    Ok(jobj(vec![("id", jnum(l.ref_id)), ("ids", J::Array(Vec::new()))]))
}

/// `removeLink(id)`: the relation and the document reference go, and the link's `CadCraft_Links` text is emptied.
pub fn remove_link(w: &mut W<'_>, id: &str) -> Result<J, String> {
    let l = read_links(w).map_err(|e| e.0)?.into_iter().find(|x| x.id == id).ok_or_else(|| "model.err.link.none".to_string())?;
    w.touch_only(l.rel).map_err(|e| e.0)?;
    w.api.delete(l.rel);
    w.touch_only(l.ref_id).map_err(|e| e.0)?;
    w.api.delete(l.ref_id);
    let Some(pj) = project_id(w) else { return Err("model.err.link.noproject".into()) };
    w.upsert_pset(pj, LINKS_PSET, &[row(id, "IFCTEXT", P::s(""))]).map_err(|e| e.0)?;
    Ok(jobj(vec![("id", J::Null), ("ids", J::Array(Vec::new()))]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    fn near(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Number(x), J::Number(y)) => {
                (x.as_f64().unwrap_or(f64::NAN) - y.as_f64().unwrap_or(f64::NAN)).abs() <= 1e-6 * y.as_f64().unwrap_or(0.0).abs().max(1.0)
            }
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| near(p, q)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map(|w| near(v, w)).unwrap_or(false)),
            _ => a == b,
        }
    }
    fn arr(m: &M4) -> J {
        m4_j(m)
    }

    #[test]
    fn link_look_and_link_maths_match_the_js_oracle() {
        let o = j(include_str!("model_links_oracle.json"));
        assert_eq!(
            json!({"LINKLOOKS_PSET": LINKLOOKS_PSET, "LINK_STYLES": LINK_STYLES, "LINK_KINDS": LINK_KINDS, "ASIS": asis(), "LINKS_PSET": LINKS_PSET, "I4": arr(&I4)}),
            o["consts"]
        );
        let ct = [
            clean_table(None),
            clean_table(Some(&json!({"wall": 0.3, "slab": {"cut": 0.5, "view": 0.2}, "column": {"cut": 9}, "door": "0.4"}))),
            clean_table(Some(&json!({"wall": null, "slab": {"cut": "x", "view": 0.01}, "column": 5, "door": {"view": 1.5}}))),
            clean_table(Some(&json!({"bad": 0.2, "wall": {"cut": null, "view": null}}))),
        ];
        assert_eq!(J::Array(ct.to_vec()), o["cleanTable"]);
        let looks = [
            J::Null,
            json!({}),
            json!({"show": false, "style": "pale", "color": "#AABBCC", "pen": 0.5, "seeThrough": 20, "weights": "table", "table": {"wall": 0.3}}),
            json!({"style": "color", "color": "bad", "pen": 9, "seeThrough": -5, "weights": "other"}),
            json!({"style": "pen", "pen": 0.034, "seeThrough": 150}),
            json!({"style": "nope", "color": "#112233", "pen": "0.2"}),
        ];
        let cl: Vec<J> = looks.iter().map(|l| clean_look(Some(l)).unwrap_or(J::Null)).collect();
        assert_eq!(J::Array(cl), o["cleanLook"]);
        let lf = [
            look_for(None, None),
            look_for(Some(&json!({"look": {"style": "pale"}})), None),
            look_for(Some(&json!({"look": {"style": "pale"}})), Some(&json!({"style": "color", "color": "#123456"}))),
            look_for(Some(&json!({"look": null})), Some(&json!({"style": "evil"}))),
        ];
        assert_eq!(J::Array(lf.to_vec()), o["lookFor"]);
        let asis_look = asis();
        let ia = [
            is_as_is(&asis_look),
            is_as_is(&json!({"show": false, "style": "asis", "weights": "model", "seeThrough": 0})),
            is_as_is(&json!({"show": true, "style": "pale", "weights": "model", "seeThrough": 0})),
            is_as_is(&json!({"show": true, "style": "asis", "weights": "model", "seeThrough": 10})),
            is_as_is(&json!({"show": true, "style": "asis", "weights": "table", "seeThrough": 0})),
        ];
        assert_eq!(json!(ia), o["isAsIs"]);
        let kid: Vec<J> = o["kindOfClass"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|p| {
                let inp = p.get(0).cloned().unwrap_or(J::Null);
                let s = match &inp {
                    J::Null => String::new(),
                    J::String(x) => x.clone(),
                    _ => sval(Some(&inp)),
                };
                json!([inp, kind_of_class(&s)])
            })
            .collect();
        assert_eq!(J::Array(kid), o["kindOfClass"]);
        let pm = [
            pale_mix("#2563eb", "#ffffff", 0.7),
            pale_mix("#2563eb", "#ffffff", 0.7),
            pale_mix("#2563eb", "#f0f0f0", 0.5),
            pale_mix("bad", "#ffffff", 0.7),
            pale_mix("#2563eb", "bad", 0.7),
        ];
        assert_eq!(json!(pm), o["paleMix"]);
        let look_a =
            json!({"show": true, "style": "pale", "color": "#2563eb", "pen": 0.13, "seeThrough": 0, "weights": "model", "table": {}});
        let look_b =
            json!({"show": true, "style": "color", "color": "#ff0000", "pen": 0.4, "seeThrough": 0, "weights": "model", "table": {}});
        let look_c = json!({"show": true, "style": "pen", "color": "#336699", "pen": 0.3, "seeThrough": 0, "weights": "table", "table": {"wall": {"cut": 0.5, "view": 0.25}}});
        let look_d = json!({"show": true, "style": "asis", "color": "#2563eb", "pen": 0.13, "seeThrough": 0, "weights": "table", "table": {"door": {"cut": 0.2, "view": 0.1}}});
        let po = vec![
            pen_of(&look_a, "wall", true, "#ffffff", "#555555"),
            pen_of(&look_a, "wall", false, "#eeeeee", "#111111"),
            pen_of(&look_b, "door", true, "#ffffff", "#555555"),
            pen_of(&look_c, "wall", true, "#ffffff", "#555555"),
            pen_of(&look_c, "wall", false, "#ffffff", "#555555"),
            pen_of(&look_c, "door", true, "#ffffff", "#555555"),
            pen_of(&look_d, "door", true, "#ffffff", "#555555"),
            pen_of(&look_d, "door", false, "#ffffff", "#555555"),
            pen_of(&look_d, "wall", true, "#ffffff", "#555555"),
        ];
        assert_eq!(J::Array(po), o["penOf"]);
        let s = |k: f64| -> J { json!([k, 0, 0, 0, 0, k, 0, 0, 0, 0, k, 0, 0, 0, 0, 1]) };
        let mm = map_matrix(None, None, 1.0, 1.0);
        assert!(mm.is_none());
        let mm = map_matrix(Some(&json!({"kind": "pset"})), Some(&json!({"kind": "map"})), 1.0, 1.0);
        assert!(mm.is_none());
        let mm = map_matrix(
            Some(&json!({"kind": "map", "mapUnitM": 1, "matrix": s(1.0)})),
            Some(&json!({"kind": "map", "mapUnitM": 1, "matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 100, 200, 5, 1]})),
            1.0,
            1.0,
        );
        assert!(near(&mm.map(|m| arr(&m)).unwrap_or(J::Null), &o["mapMatrix"][2]));
        let mm = map_matrix(
            Some(&json!({"kind": "map", "mapUnitM": 0.3048, "matrix": s(2.0)})),
            Some(&json!({"kind": "map", "mapUnitM": 1, "matrix": [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 10, 20, 0, 1]})),
            1000.0,
            1.0,
        );
        assert!(near(&mm.map(|m| arr(&m)).unwrap_or(J::Null), &o["mapMatrix"][3]));
        let p1 = pairs_matrix(&json!([[[0, 0, 0], [1000, 0, 0]], [[1000, 0, 0], [1000, 1000, 0]]]));
        assert!(near(&p1.map(|m| arr(&m)).unwrap_or(J::Null), &o["pairsMatrix"][0]));
        let p2 = pairs_matrix(&json!([[[100, 100, 0], [0, 0, 0]], [[200, 100, 10], [50, 50, 10]]]));
        assert!(near(&p2.map(|m| arr(&m)).unwrap_or(J::Null), &o["pairsMatrix"][1]));
        let m: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 30.0, 1.0];
        let f: M4 = [2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 2.0, 4.0, 6.0, 1.0];
        let sa = scene_adjust(&m, &f);
        assert!(near(&arr(&sa), &o["sceneAdjust"]));
        assert!(near(&arr(&file_of_scene(&sa, &f)), &o["fileOfScene"]));
    }

    #[test]
    fn links_and_link_looks_pset_round_trip() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = crate::draw::editor::Editor::open(std::sync::Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            assert!(read_links(&mut w).unwrap().is_empty());
            assert_eq!(read_link_looks(&mut w).unwrap(), json!({}));
            w.begin();
            assert_eq!(change_link(&mut w, "link-9", &json!({})).unwrap_err(), "model.err.link.none");
            assert_eq!(remove_link(&mut w, "link-9").unwrap_err(), "model.err.link.none");
            let r =
                add_link(&mut w, &json!({"name": "arch.ifc", "location": "links/arch.ifc", "look": {"style": "pale", "color": "#AABBCC"}}))
                    .unwrap();
            assert_eq!(r["link"], json!("link-1"));
            let r2 = add_link(&mut w, &json!({"name": "mep.ifc", "look": {"style": "evil"}})).unwrap();
            assert_eq!(r2["link"], json!("link-2"));
            let ls = read_links(&mut w).unwrap();
            assert_eq!(ls.len(), 2);
            let l1 = ls.iter().find(|x| x.id == "link-1").unwrap();
            assert_eq!((l1.name.as_str(), l1.location.as_str(), l1.mode.as_str()), ("arch.ifc", "links/arch.ifc", "file"));
            assert_eq!(l1.m, I4);
            assert_eq!(l1.look.as_ref().unwrap()["style"], json!("pale"));
            assert_eq!(l1.look.as_ref().unwrap()["color"], json!("#aabbcc"));
            // a look that is not a look is refused when changed; stored cleaned when added
            assert_eq!(change_link(&mut w, "link-1", &json!({"look": "bad"})).unwrap_err(), "model.err.look.value");
            let m = pairs_matrix(&json!([[[0, 0, 0], [0, 0, 0]], [[100, 0, 0], [0, 100, 0]]])).unwrap();
            change_link(&mut w, "link-1", &json!({"mode": "points", "m": arr(&m), "location": "links/arch-v2.ifc", "look": null})).unwrap();
            let l1 = read_links(&mut w).unwrap().into_iter().find(|x| x.id == "link-1").unwrap();
            assert_eq!(l1.mode, "points");
            assert_eq!(l1.location, "links/arch-v2.ifc");
            assert!(l1.look.is_none());
            assert!(near(&arr(&l1.m), &arr(&m)));
            // link looks per view
            assert_eq!(set_link_look(&mut w, "bad", "link-1", Some(&json!({"style": "pale"}))).unwrap_err(), "model.err.look.view");
            assert_eq!(set_link_look(&mut w, "3d", "nope", Some(&json!({"style": "pale"}))).unwrap_err(), "model.err.link.none");
            assert_eq!(set_link_look(&mut w, "3d", "link-1", Some(&json!("bad"))).unwrap_err(), "model.err.look.value");
            set_link_look(&mut w, "3d", "link-1", Some(&json!({"style": "color", "color": "#123456"}))).unwrap();
            set_link_look(&mut w, "3d", "link-2", Some(&json!({"style": "pen", "pen": 0.4}))).unwrap();
            let looks = read_link_looks(&mut w).unwrap();
            assert_eq!(looks["3d"]["link-1"]["style"], json!("color"));
            assert_eq!(looks["3d"]["link-1"]["color"], json!("#123456"));
            assert_eq!(looks["3d"]["link-2"]["pen"], json!(0.4));
            assert_eq!(copy_link_look_in(&mut w, "link-1", "3d", "elevation:north").unwrap(), 1);
            assert_eq!(read_link_looks(&mut w).unwrap()["elevation:north"]["link-1"]["color"], json!("#123456"));
            assert_eq!(copy_link_look_in(&mut w, "link-1", "missing", "elevation:south").unwrap(), 0);
            // remove one entry, then the other empties the text
            set_link_look(&mut w, "3d", "link-2", None).unwrap();
            assert!(read_link_looks(&mut w).unwrap()["3d"].get("link-2").is_none());
            set_link_look(&mut w, "3d", "link-1", None).unwrap();
            assert!(read_link_looks(&mut w).unwrap().get("3d").is_none());
            // removing a link drops the document reference and empties its placement
            remove_link(&mut w, "link-2").unwrap();
            assert_eq!(read_links(&mut w).unwrap().len(), 1);
            assert_eq!(read_links(&mut w).unwrap()[0].id, "link-1");
        }
    }
}

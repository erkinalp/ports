//! mep/oem-families.js — manufacturers' valve/equipment models as MEP families (0.9.1 #1499; the JavaScript 0.14.0
//! `app/mep/oem-families.js`). Import-free: family cleaning, the model registry, inline frames/placement, mesh box and
//! plan hull, size fit and the LibraryCraft item form. Nothing is measured from the mesh but its box; ports are the person's.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value as J, json};

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::W;
use crate::wapi::P;

use crate::js::{round, str_num};

pub const FAMILY_FORMAT: &str = "cadcraft-mep-family";
pub const FAMILY_LIMITS_FAMILIES: usize = 40;
pub const FAMILY_LIMITS_TRIANGLES: usize = 40000;
pub const FAMILY_LIMITS_PORTS: usize = 12;
pub const FAMILY_LIMITS_NAME: usize = 80;
pub const FAMILY_LIMITS_COORD: f64 = 1e6;
pub const PORT_DIRECTIONS: [&str; 3] = ["in", "out", "both"];

/// What an equipment family is written as: [IFC4 occurrence, type, PredefinedType, IFC2X3 occurrence, type, PredefinedType].
pub fn equip_classes(base: &str) -> Option<[&'static str; 6]> {
    Some(match base {
        "valve" => ["IFCVALVE", "IFCVALVETYPE", "NOTDEFINED", "IFCFLOWCONTROLLER", "IFCVALVETYPE", "NOTDEFINED"],
        "pump" => ["IFCPUMP", "IFCPUMPTYPE", "NOTDEFINED", "IFCFLOWMOVINGDEVICE", "IFCPUMPTYPE", "NOTDEFINED"],
        "tank" => ["IFCTANK", "IFCTANKTYPE", "NOTDEFINED", "IFCFLOWSTORAGEDEVICE", "IFCTANKTYPE", "NOTDEFINED"],
        "unitary" => [
            "IFCUNITARYEQUIPMENT",
            "IFCUNITARYEQUIPMENTTYPE",
            "NOTDEFINED",
            "IFCENERGYCONVERSIONDEVICE",
            "IFCUNITARYEQUIPMENTTYPE",
            "NOTDEFINED",
        ],
        "heater" => ["IFCSPACEHEATER", "IFCSPACEHEATERTYPE", "NOTDEFINED", "IFCENERGYCONVERSIONDEVICE", "IFCSPACEHEATERTYPE", "NOTDEFINED"],
        "boiler" => ["IFCBOILER", "IFCBOILERTYPE", "NOTDEFINED", "IFCENERGYCONVERSIONDEVICE", "IFCBOILERTYPE", "NOTDEFINED"],
        "fan" => ["IFCFAN", "IFCFANTYPE", "NOTDEFINED", "IFCFLOWMOVINGDEVICE", "IFCFANTYPE", "NOTDEFINED"],
        "terminal" => ["IFCAIRTERMINAL", "IFCAIRTERMINALTYPE", "NOTDEFINED", "IFCFLOWTERMINAL", "IFCAIRTERMINALTYPE", "NOTDEFINED"],
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct OemPort {
    pub name: String,
    pub kind: String,
    pub system: String,
    pub direction: String,
    pub shape: String,
    pub size: f64,
    pub h: Option<f64>,
    pub nominal: String,
    pub end: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub axis: [f64; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Body {
    pub positions: Vec<f64>,
    pub indices: Vec<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Source {
    pub file: String,
    pub format: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Family {
    pub format: String,
    pub version: i64,
    pub id: String,
    pub name: String,
    pub maker: String,
    pub model: String,
    pub role: String,
    pub base: String,
    pub note: String,
    pub rev: i64,
    pub source: Source,
    pub ports: Vec<OemPort>,
    pub body: Body,
    pub purchase: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OemError {
    pub error: &'static str,
    pub fill: BTreeMap<String, String>,
}

impl OemError {
    fn new(error: &'static str) -> OemError {
        OemError { error, fill: BTreeMap::new() }
    }
    fn with(error: &'static str, k: &str, v: String) -> OemError {
        OemError { error, fill: BTreeMap::from([(k.to_string(), v)]) }
    }
}

fn text(v: Option<&J>, n: usize) -> String {
    let s = match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    };
    let mut out = String::new();
    let mut ws = false;
    for c in s.chars() {
        let u = c as u32;
        if (0x00..=0x1f).contains(&u) || u == 0x7f || c.is_whitespace() {
            if !ws {
                out.push(' ');
                ws = true;
            }
        } else {
            ws = false;
            out.push(c);
        }
    }
    out.trim().chars().take(n).collect()
}

fn num(v: Option<&J>) -> f64 {
    match v {
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(J::Null) | None => 0.0,
        _ => f64::NAN,
    }
}

fn r2(v: f64) -> f64 {
    round(v * 100.0) / 100.0
}

fn fold_char(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        _ => c,
    }
}

/// `familySlug(name)`: lowercase, accents folded, non-alphanumerics to hyphens, max 32; `family` when empty.
pub fn family_slug(name: &str) -> String {
    let low: String = name.chars().flat_map(|c| c.to_lowercase()).map(fold_char).collect();
    let mut out = String::new();
    let mut dash = false;
    for c in low.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c);
        } else {
            dash = true;
        }
    }
    let trimmed = out.trim_matches('-').chars().take(32).collect::<String>();
    if trimmed.is_empty() { "family".into() } else { trimmed }
}

/// `freeFamilyId(name, taken)`: the slug, then slug-2, slug-3 … until unused.
pub fn free_family_id(name: &str, taken: &[String]) -> String {
    let base = family_slug(name);
    if !taken.contains(&base) {
        return base;
    }
    let mut n = 2usize;
    loop {
        let id = format!("{}-{n}", base.chars().take(36).collect::<String>());
        if !taken.contains(&id) {
            return id;
        }
        n += 1;
    }
}

fn clean_port(raw: Option<&J>, i: usize, seen: &mut BTreeSet<String>) -> Result<OemPort, OemError> {
    let n = (i + 1).to_string();
    let Some(o) = raw.and_then(J::as_object) else { return Err(OemError::with("mep.oem.err.port", "n", n)) };
    let name = {
        let t = text(o.get("name"), 40);
        if t.is_empty() { format!("port-{}", i + 1) } else { t }
    };
    if seen.contains(&name) {
        return Err(OemError::with("mep.oem.err.portname", "n", n));
    }
    let at = [num(o.get("x")), num(o.get("y")), num(o.get("z"))];
    if at.iter().any(|v| !v.is_finite() || v.abs() > FAMILY_LIMITS_COORD) {
        return Err(OemError::with("mep.oem.err.portat", "n", n));
    }
    let ax: Vec<f64> = match o.get("axis").and_then(J::as_array) {
        Some(a) if a.len() == 3 => a.iter().map(|v| num(Some(v))).collect(),
        Some(a) => vec![f64::NAN; a.len()],
        None => vec![f64::NAN],
    };
    let l = if ax.len() == 3 { ax[0].hypot(ax[1]).hypot(ax[2]) } else { f64::NAN };
    if ax.len() != 3 || ax.iter().any(|v| !v.is_finite()) || !(l > 1e-9) {
        return Err(OemError::with("mep.oem.err.portaxis", "n", n));
    }
    let kind = if o.get("kind").and_then(J::as_str) == Some("duct") { "duct" } else { "pipe" };
    let shape = if kind == "duct" && matches!(o.get("shape").and_then(J::as_str), Some("rect" | "oval")) {
        o.get("shape").and_then(J::as_str).unwrap_or("round")
    } else {
        "round"
    };
    let size = num(o.get("size"));
    let h = num(o.get("h"));
    if !(size > 0.0 && size <= 5000.0) || (shape != "round" && !(h > 0.0 && h <= 5000.0)) {
        return Err(OemError::with("mep.oem.err.portsize", "n", n));
    }
    let sys_raw = o.get("system").and_then(J::as_str).unwrap_or("");
    let sys = regex::Regex::new(r"^[a-z]{1,12}$").is_ok_and(|rx| rx.is_match(sys_raw));
    let nominal = text(o.get("nominal"), 20);
    let end = text(o.get("end"), 40);
    let norm = [ax[0] / l, ax[1] / l, ax[2] / l];
    Ok(OemPort {
        name: name.clone(),
        kind: kind.into(),
        system: if sys {
            sys_raw.to_string()
        } else if kind == "duct" {
            "supply".into()
        } else {
            "chw".into()
        },
        direction: o.get("direction").and_then(J::as_str).filter(|d| PORT_DIRECTIONS.contains(d)).unwrap_or("both").to_string(),
        shape: shape.into(),
        size: r2(size),
        h: if shape != "round" { Some(r2(h)) } else { None },
        nominal,
        end,
        x: r2(at[0]),
        y: r2(at[1]),
        z: r2(at[2]),
        axis: [round(norm[0] * 1e6) / 1e6, round(norm[1] * 1e6) / 1e6, round(norm[2] * 1e6) / 1e6],
    })
}

/// `cleanFamily(raw)`: a family from untrusted data; the mesh keeps two decimals of a millimetre.
pub fn clean_family(raw: &J) -> Result<Family, OemError> {
    if !raw.is_object() {
        return Err(OemError::new("mep.oem.err.format"));
    }
    let name = text(raw.get("name"), FAMILY_LIMITS_NAME);
    if name.is_empty() {
        return Err(OemError::new("mep.oem.err.name"));
    }
    let Some(b) = raw.get("body").and_then(J::as_object) else { return Err(OemError::new("mep.oem.err.body")) };
    let (Some(pos), Some(idx)) = (b.get("positions").and_then(J::as_array), b.get("indices").and_then(J::as_array)) else {
        return Err(OemError::new("mep.oem.err.body"));
    };
    if pos.len() < 9 || pos.len() % 3 != 0 || idx.len() < 3 || idx.len() % 3 != 0 {
        return Err(OemError::new("mep.oem.err.body"));
    }
    let tris = idx.len() / 3;
    if tris > FAMILY_LIMITS_TRIANGLES {
        return Err(OemError {
            error: "mep.oem.err.big",
            fill: BTreeMap::from([("n".to_string(), FAMILY_LIMITS_TRIANGLES.to_string()), ("have".to_string(), tris.to_string())]),
        });
    }
    let nv = pos.len() / 3;
    let positions: Vec<f64> = pos.iter().map(|v| num(Some(v))).collect();
    if positions.iter().any(|v| !v.is_finite() || v.abs() > FAMILY_LIMITS_COORD) {
        return Err(OemError::new("mep.oem.err.body"));
    }
    let indices: Vec<f64> = idx.iter().map(|v| num(Some(v))).collect();
    if indices.iter().any(|v| !v.is_finite() || *v < 0.0 || *v >= nv as f64 || v.fract() != 0.0) {
        return Err(OemError::new("mep.oem.err.body"));
    }
    let list = raw.get("ports").and_then(J::as_array).cloned().unwrap_or_default();
    if list.len() > FAMILY_LIMITS_PORTS {
        return Err(OemError::with("mep.oem.err.ports", "n", FAMILY_LIMITS_PORTS.to_string()));
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut ports: Vec<OemPort> = Vec::new();
    for (i, p) in list.iter().enumerate() {
        let c = clean_port(Some(p), i, &mut seen)?;
        seen.insert(c.name.clone());
        ports.push(c);
    }
    let role = if raw.get("role").and_then(J::as_str) == Some("equipment") { "equipment" } else { "inline" };
    let src = raw.get("source").and_then(J::as_object);
    let id_raw = raw.get("id").and_then(J::as_str).unwrap_or("");
    let id = if regex::Regex::new(r"^[a-z0-9][a-z0-9-]{0,39}$").is_ok_and(|rx| rx.is_match(id_raw)) {
        id_raw.to_string()
    } else {
        family_slug(&name)
    };
    let base_raw = text(raw.get("base"), 20);
    let base = if base_raw.is_empty() { if role == "inline" { "gate".into() } else { "valve".into() } } else { base_raw };
    let rev = raw.get("rev").and_then(J::as_i64).filter(|v| *v > 0).unwrap_or(1);
    // purchase data: short text only (purchase.js cleans what a person types)
    let pb =
        [("supplier", 120), ("partNo", 80), ("price", 24), ("currency", 3), ("leadDays", 6), ("link", 500), ("quoted", 10), ("note", 300)];
    let mut buy: BTreeMap<String, String> = BTreeMap::new();
    if let Some(o) = raw.get("purchase").and_then(J::as_object) {
        for (k, lim) in pb {
            let t = text(o.get(k), lim);
            if !t.is_empty() {
                buy.insert(k.to_string(), t);
            }
        }
    }
    Ok(Family {
        format: FAMILY_FORMAT.into(),
        version: 1,
        id,
        name,
        maker: text(raw.get("maker"), 80),
        model: text(raw.get("model"), 80),
        role: role.into(),
        base,
        note: text(raw.get("note"), 200),
        rev,
        source: Source { file: text(src.and_then(|o| o.get("file")), 120), format: text(src.and_then(|o| o.get("format")), 20) },
        ports,
        body: Body { positions: positions.iter().map(|v| r2(*v)).collect(), indices },
        purchase: if buy.is_empty() { None } else { Some(buy) },
    })
}

/// The built family registry (the JS module-level `FAMS`/`BY_ID`/`VER` state).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OemRegistry {
    pub families: Vec<Family>,
    pub version: u64,
}

impl OemRegistry {
    /// `setModelFamilies(list)`: the already-cleaned families of the open model (format/body checked, capped at 40).
    pub fn set_model_families(&mut self, list: &[Family]) -> Vec<Family> {
        self.families = list
            .iter()
            .filter(|f| f.format == FAMILY_FORMAT && !f.body.positions.is_empty())
            .take(FAMILY_LIMITS_FAMILIES)
            .cloned()
            .collect();
        self.version += 1;
        self.families.clone()
    }
    pub fn model_families(&self) -> Vec<Family> {
        self.families.clone()
    }
    pub fn family_by_id(&self, id: &str) -> Option<&Family> {
        self.families.iter().find(|f| f.id == id)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MeshBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// `meshBox(body)`: the mesh's bounding box.
pub fn mesh_box(body: &Body) -> MeshBox {
    let p = &body.positions;
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut i = 0usize;
    while i + 2 < p.len() {
        for k in 0..3 {
            min[k] = min[k].min(p[i + k]);
            max[k] = max[k].max(p[i + k]);
        }
        i += 3;
    }
    MeshBox { min, max }
}

fn hull_cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// `planHull(body)`: the convex outline seen from above (Andrew's monotone chain), rounded to 0.01 mm.
pub fn plan_hull(body: &Body) -> Vec<[f64; 2]> {
    let p = &body.positions;
    let mut seen: BTreeSet<(i64, i64)> = BTreeSet::new();
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let mut i = 0usize;
    while i + 1 < p.len() {
        let k = (round(p[i]) as i64, round(p[i + 1]) as i64);
        if seen.insert(k) {
            pts.push([p[i], p[i + 1]]);
        }
        i += 3;
    }
    pts.sort_by(|a, b| {
        a[0].partial_cmp(&b[0])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a[1].partial_cmp(&b[1]).unwrap_or(std::cmp::Ordering::Equal))
    });
    if pts.len() < 3 {
        return pts;
    }
    let mut lo: Vec<[f64; 2]> = Vec::new();
    for p in &pts {
        while lo.len() >= 2 && hull_cross(lo[lo.len() - 2], lo[lo.len() - 1], *p) <= 0.0 {
            lo.pop();
        }
        lo.push(*p);
    }
    let mut up: Vec<[f64; 2]> = Vec::new();
    for p in pts.iter().rev() {
        while up.len() >= 2 && hull_cross(up[up.len() - 2], up[up.len() - 1], *p) <= 0.0 {
            up.pop();
        }
        up.push(*p);
    }
    let mut out: Vec<[f64; 2]> = lo.into_iter().take_while(|_| true).collect();
    out.pop();
    up.pop();
    out.extend(up);
    out.into_iter().map(|q| [r2(q[0]), r2(q[1])]).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InlineFrame {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub ex: [f64; 3],
    pub l: f64,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn vlen(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn norm(a: [f64; 3]) -> [f64; 3] {
    let l = vlen(a);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// `inlineFrame(family)`: its two ports must be of one kind, face away from each other and sit on one line.
pub fn inline_frame(fam: &Family) -> Result<InlineFrame, &'static str> {
    if fam.ports.len() != 2 {
        return Err("mep.oem.err.twoports");
    }
    let (p, q) = (&fam.ports[0], &fam.ports[1]);
    if p.kind != q.kind {
        return Err("mep.oem.err.samekind");
    }
    let (a, b) = ([p.x, p.y, p.z], [q.x, q.y, q.z]);
    let l = vlen(sub(b, a));
    if !(l >= 1.0) {
        return Err("mep.oem.err.apart");
    }
    let ex = norm(sub(b, a));
    if dot(p.axis, ex) > -0.9986 || dot(q.axis, ex) < 0.9986 {
        return Err("mep.oem.err.inline");
    }
    Ok(InlineFrame { a, b, ex, l })
}

/// The map/dir of `placeInline(family, at, d, up)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaceInline {
    pub l: f64,
    pub at: [f64; 3],
    pub a: [f64; 3],
    pub d: [f64; 3],
    pub ex: [f64; 3],
    pub ey: [f64; 3],
    pub ez: [f64; 3],
    pub ty: [f64; 3],
    pub tz: [f64; 3],
}

impl PlaceInline {
    pub fn dir(&self, v: [f64; 3]) -> [f64; 3] {
        add(add(mul(self.d, dot(v, self.ex)), mul(self.ty, dot(v, self.ey))), mul(self.tz, dot(v, self.ez)))
    }
    pub fn map_point(&self, q: [f64; 3]) -> [f64; 3] {
        add(self.at, self.dir(sub(q, self.a)))
    }
}

/// `placeInline(family, at, d, up)`: the family's first port at `at`, its line along `d`, its own Z as near `up` as it can be.
pub fn place_inline(fam: &Family, at: [f64; 3], d: [f64; 3], up: [f64; 3]) -> Option<PlaceInline> {
    let f = inline_frame(fam).ok()?;
    let perp = |axis: [f64; 3], want: [f64; 3], alt: [f64; 3]| -> [f64; 3] {
        let mut v = sub(want, mul(axis, dot(want, axis)));
        if vlen(v) < 1e-6 {
            v = sub(alt, mul(axis, dot(alt, axis)));
        }
        norm(v)
    };
    let ez = perp(f.ex, [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
    let ey = cross(ez, f.ex);
    let tz = perp(d, up, if d[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] });
    let ty = cross(tz, d);
    Some(PlaceInline { l: f.l, at, a: f.a, d, ex: f.ex, ey, ez, ty, tz })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FitSection {
    /// "pipe" | "duct"
    pub kind: String,
    pub od: f64,
    pub w: f64,
    pub h: f64,
    pub round: bool,
    /// the pipe section's nominal size name / label
    pub p_nominal: String,
    pub p_size: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SizeFit {
    pub ok: bool,
    pub port: Option<String>,
    pub want: Option<f64>,
    pub have: Option<f64>,
    pub nominal: Option<String>,
}

/// `sizeFits(family, sec)`: a pipe OD within 1 mm or the same nominal name; duct sides within 2 mm and round/rect same.
pub fn size_fits(fam: &Family, sec: &FitSection) -> SizeFit {
    for p in &fam.ports {
        if sec.kind == "pipe" {
            let same_nominal = !p.nominal.is_empty() && !sec.p_nominal.is_empty() && (p.nominal == sec.p_size || p.nominal == sec.label);
            let same = same_nominal || (p.size - sec.od).abs() <= 1.0;
            if !same {
                return SizeFit {
                    ok: false,
                    port: Some(p.name.clone()),
                    want: Some(r2(sec.od)),
                    have: Some(p.size),
                    nominal: Some(p.nominal.clone()),
                };
            }
        } else {
            let ph = if p.shape == "round" { p.size } else { p.h.unwrap_or(0.0) };
            if (p.size - sec.w).abs() > 2.0 || (ph - sec.h).abs() > 2.0 || (p.shape == "round") != sec.round {
                return SizeFit { ok: false, port: Some(p.name.clone()), want: Some(round(sec.w)), have: Some(p.size), nominal: None };
            }
        }
    }
    SizeFit { ok: true, port: None, want: None, have: None, nominal: None }
}

/// `familyToLibraryItem(family)`: the LibraryCraft item (format 1, partial) with its ports.
pub fn family_to_library_item(fam: &Family) -> J {
    let b = mesh_box(&fam.body);
    let lib_sys = ["cw", "hw", "hwr", "san", "vent", "storm", "chw", "hhw", "gas", "fire", "supply", "return", "exhaust", "outside"];
    let ifc_class = if fam.role == "inline" {
        if fam.base == "strainer" {
            "IfcFilter"
        } else if fam.base.starts_with("damper") {
            "IfcDamper"
        } else {
            "IfcValve"
        }
    } else {
        let first = equip_classes(&fam.base).or_else(|| equip_classes("valve")).map(|c| c[0]).unwrap_or("IFCVALVE");
        match first {
            "IFCUNITARYEQUIPMENT" => "IfcUnitaryEquipment",
            "IFCSPACEHEATER" => "IfcSpaceHeater",
            "IFCBOILER" => "IfcBoiler",
            "IFCFAN" => "IfcFan",
            "IFCAIRTERMINAL" => "IfcAirTerminal",
            "IFCPUMP" => "IfcPump",
            "IFCTANK" => "IfcTank",
            _ => "IfcValve",
        }
    };
    let hull: Vec<J> = plan_hull(&fam.body).into_iter().map(|q| json!([q[0], q[1]])).collect();
    let ports: Vec<J> = fam
        .ports
        .iter()
        .map(|p| {
            let mut o = Map::new();
            o.insert("name".into(), J::String(p.name.clone()));
            o.insert("system".into(), J::String(if lib_sys.contains(&p.system.as_str()) { p.system.clone() } else { "other".into() }));
            o.insert("direction".into(), J::String(p.direction.clone()));
            o.insert("shape".into(), J::String(p.shape.clone()));
            o.insert("size".into(), json!(p.size));
            o.insert("x".into(), json!(p.x));
            o.insert("y".into(), json!(p.y));
            o.insert("z".into(), json!(p.z));
            o.insert("axis".into(), json!(p.axis));
            if let Some(h) = p.h {
                o.insert("h".into(), json!(h));
            }
            if !p.nominal.is_empty() {
                o.insert("nominal".into(), J::String(p.nominal.clone()));
            }
            J::Object(o)
        })
        .collect();
    let mut root = Map::new();
    root.insert("format".into(), J::String("cadcraft-library-item".into()));
    root.insert("format_version".into(), json!(1));
    root.insert("name".into(), J::String(fam.name.clone()));
    root.insert("kind".into(), J::String("equipment".into()));
    root.insert("category".into(), J::String(if fam.role == "inline" { "piping/valves".into() } else { "mechanical/equipment".into() }));
    if !fam.maker.is_empty() {
        root.insert("maker".into(), J::String(fam.maker.clone()));
    }
    if !fam.model.is_empty() {
        root.insert("model".into(), J::String(fam.model.clone()));
    }
    if !fam.note.is_empty() {
        root.insert("description".into(), J::String(fam.note.clone()));
    }
    root.insert("ifc".into(), json!({ "class": ifc_class }));
    root.insert(
        "plan".into(),
        json!({ "layers": [{"name":"0"}], "entities": [{"type":"poly","layer":"0","color":null,"pts":hull,"closed":true}] }),
    );
    root.insert("body".into(), json!({ "type":"mesh","positions":fam.body.positions,"indices":fam.body.indices }));
    root.insert("clearances".into(), J::Array(Vec::new()));
    root.insert(
        "params".into(),
        json!({ "width": r2(b.max[0]-b.min[0]), "depth": r2(b.max[1]-b.min[1]), "height": r2(b.max[2]-b.min[2]) }),
    );
    root.insert("source_attrs".into(), json!({ "CC-MEP-FAMILY": fam.id, "CC-MEP-ROLE": fam.role, "CC-MEP-BASE": fam.base }));
    root.insert("ports".into(), J::Array(ports));
    J::Object(root)
}

pub const FAM_INDEX_PSET: &str = "CadCraft_MepFamilyIndex";
pub const FAM_PSET: &str = "CadCraft_MepFamilies";

/// The JSON object of a family as the model's `CadCraft_MepFamilies.F_<id>` text stores it.
pub fn family_value(f: &Family) -> J {
    let ports: Vec<J> = f
        .ports
        .iter()
        .map(|p| {
            let mut o = Map::new();
            o.insert("name".into(), J::String(p.name.clone()));
            o.insert("kind".into(), J::String(p.kind.clone()));
            o.insert("system".into(), J::String(p.system.clone()));
            o.insert("direction".into(), J::String(p.direction.clone()));
            o.insert("shape".into(), J::String(p.shape.clone()));
            o.insert("size".into(), json!(p.size));
            if let Some(h) = p.h {
                o.insert("h".into(), json!(h));
            }
            o.insert("nominal".into(), J::String(p.nominal.clone()));
            o.insert("end".into(), J::String(p.end.clone()));
            o.insert("x".into(), json!(p.x));
            o.insert("y".into(), json!(p.y));
            o.insert("z".into(), json!(p.z));
            o.insert("axis".into(), json!(p.axis));
            J::Object(o)
        })
        .collect();
    let mut root = Map::new();
    root.insert("format".into(), J::String(f.format.clone()));
    root.insert("version".into(), json!(f.version));
    root.insert("id".into(), J::String(f.id.clone()));
    root.insert("name".into(), J::String(f.name.clone()));
    root.insert("maker".into(), J::String(f.maker.clone()));
    root.insert("model".into(), J::String(f.model.clone()));
    root.insert("role".into(), J::String(f.role.clone()));
    root.insert("base".into(), J::String(f.base.clone()));
    root.insert("note".into(), J::String(f.note.clone()));
    root.insert("rev".into(), json!(f.rev));
    root.insert("source".into(), json!({ "file": f.source.file, "format": f.source.format }));
    root.insert("ports".into(), J::Array(ports));
    root.insert("body".into(), json!({ "positions": f.body.positions, "indices": f.body.indices }));
    if let Some(p) = &f.purchase {
        root.insert("purchase".into(), J::Object(p.iter().map(|(k, v)| (k.clone(), J::String(v.clone()))).collect()));
    }
    J::Object(root)
}

fn project_of(w: &mut W) -> Option<Id> {
    w.api.ids("IFCPROJECT", false).first().copied()
}

fn pstr(v: &P) -> String {
    if v.truthy() { v.string() } else { String::new() }
}

fn index_json(fams: &[Family]) -> String {
    let rows: Vec<J> = fams.iter().map(|f| json!({ "id": f.id, "name": f.name, "rev": if f.rev > 0 { f.rev } else { 1 } })).collect();
    serde_json::to_string(&rows).unwrap_or_default()
}

/// `syncMepData`'s family half: the project's `CadCraft_MepFamilyIndex.Index` and `CadCraft_MepFamilies.F_<id>`
/// JSON are read and cleaned into the registry (indices are capped at 40).
pub fn sync_families(w: &mut W, registry: &mut OemRegistry) -> R<()> {
    let Some(pid) = project_of(w) else {
        registry.set_model_families(&[]);
        return Ok(());
    };
    let ix = w.read_pset(pid, FAM_INDEX_PSET)?;
    let all = w.read_pset(pid, FAM_PSET)?;
    let index = ix.as_ref().and_then(|m| m.get("Index")).map(pstr).and_then(|t| serde_json::from_str::<J>(&t).ok());
    let mut out: Vec<Family> = Vec::new();
    if let Some(J::Array(rows)) = index {
        for row in rows.iter().take(FAMILY_LIMITS_FAMILIES) {
            let Some(id) = row.get("id").and_then(J::as_str) else { continue };
            let key = format!("F_{id}");
            let Some(txt) = all.as_ref().and_then(|m| m.get(&key)).map(pstr) else { continue };
            if txt.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<J>(&txt)
                && let Ok(f) = clean_family(&v)
            {
                out.push(f);
            }
        }
    }
    registry.set_model_families(&out);
    Ok(())
}

/// `saveFamily(family)`'s pset writes: clean the family, bump its revision (new rows start at 1), write `F_<id>` and the
/// index on the project, and put the family in force in the registry. Refuses `mep.oem.err.many` at 40 families.
pub fn save_family_model(w: &mut W, registry: &mut OemRegistry, raw: &J) -> Result<Id, OemError> {
    let fam = clean_family(raw)?;
    let Some(pid) = project_of(w) else { return Err(OemError::new("mep.spec.err.project")) };
    let mut cur = registry.model_families();
    let old = cur.iter().find(|f| f.id == fam.id).cloned();
    if old.is_none() && cur.len() >= FAMILY_LIMITS_FAMILIES {
        return Err(OemError::with("mep.oem.err.many", "n", FAMILY_LIMITS_FAMILIES.to_string()));
    }
    let rev = old.as_ref().map(|f| f.rev).unwrap_or(0) + 1;
    let fam = Family { rev, ..fam };
    let next: Vec<Family> = if old.is_some() {
        cur.iter().map(|f| if f.id == fam.id { fam.clone() } else { f.clone() }).collect()
    } else {
        cur.push(fam.clone());
        cur
    };
    let txt = family_value(&fam).to_string();
    let ix = index_json(&next);
    if let Err(e) = w.upsert_pset(pid, FAM_PSET, &[(format!("F_{}", fam.id), "IFCTEXT".to_string(), P::s(&txt))]) {
        return Err(OemError::with("mep.spec.err.project", "detail", e.0));
    }
    if let Err(e) = w.upsert_pset(pid, FAM_INDEX_PSET, &[("Index".to_string(), "IFCTEXT".to_string(), P::s(&ix))]) {
        return Err(OemError::with("mep.spec.err.project", "detail", e.0));
    }
    registry.set_model_families(&next);
    Ok(pid)
}

/// `removeFamily(id)`'s pset writes: refused while the family is used (`mep.oem.err.inuse`, `n`); clears `F_<id>`,
/// updates the index and the registry.
pub fn remove_family_model(w: &mut W, registry: &mut OemRegistry, fam_id: &str, used: usize) -> Result<Id, OemError> {
    let Some(pid) = project_of(w) else { return Err(OemError::new("mep.spec.err.project")) };
    if used > 0 {
        return Err(OemError::with("mep.oem.err.inuse", "n", used.to_string()));
    }
    let cur = registry.model_families();
    let next: Vec<Family> = cur.iter().filter(|f| f.id != fam_id).cloned().collect();
    let ix = index_json(&next);
    if let Err(e) = w.upsert_pset(pid, FAM_PSET, &[(format!("F_{fam_id}"), "IFCTEXT".to_string(), P::s(""))]) {
        return Err(OemError::with("mep.spec.err.project", "detail", e.0));
    }
    if let Err(e) = w.upsert_pset(pid, FAM_INDEX_PSET, &[("Index".to_string(), "IFCTEXT".to_string(), P::s(&ix))]) {
        return Err(OemError::with("mep.spec.err.project", "detail", e.0));
    }
    registry.set_model_families(&next);
    Ok(pid)
}

/// The `familyFromItem` box→mesh case: a LibraryCraft box body becomes a family draft body.
pub fn box_body_to_mesh(a: [f64; 3], b: [f64; 3]) -> Body {
    let (x0, y0, z0, x1, y1, z1) = (a[0], a[1], a[2], b[0], b[1], b[2]);
    let positions = vec![x0, y0, z0, x1, y0, z0, x1, y1, z0, x0, y1, z0, x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1];
    let mut indices: Vec<f64> = Vec::new();
    for [p, q, r, s] in
        [[0.0, 3.0, 2.0, 1.0], [4.0, 5.0, 6.0, 7.0], [0.0, 1.0, 5.0, 4.0], [1.0, 2.0, 6.0, 5.0], [2.0, 3.0, 7.0, 6.0], [3.0, 0.0, 4.0, 7.0]]
    {
        indices.extend([p, q, r, p, r, s]);
    }
    Body { positions, indices }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_family() -> J {
        json!({
            "name": "My Valve", "maker": "ACME", "id": "my-valve", "base": "valve",
            "body": { "positions": [0,0,0, 100,0,0, 100,0,20, 0,0,20], "indices": [0,1,2, 0,2,3] },
            "ports": [
                {"name":"in","kind":"pipe","system":"chw","direction":"in","size":50,"nominal":"2","x":0,"y":0,"z":0,"axis":[-1,0,0]},
                {"name":"out","kind":"pipe","system":"chw","direction":"out","size":50,"nominal":"2","x":100,"y":0,"z":0,"axis":[1,0,0]}
            ]
        })
    }

    #[test]
    fn family_clean_frame_place_and_library_item() {
        assert_eq!(family_slug("My Valve!"), "my-valve");
        assert_eq!(family_slug(""), "family");
        assert_eq!(free_family_id("My Valve", &["my-valve".into()]), "my-valve-2");
        let fam = clean_family(&raw_family()).unwrap();
        assert_eq!(
            (fam.format.as_str(), fam.version, fam.id.as_str(), fam.role.as_str(), fam.base.as_str()),
            (FAMILY_FORMAT, 1, "my-valve", "inline", "valve")
        );
        assert_eq!(fam.ports.len(), 2);
        assert_eq!((fam.ports[0].system.as_str(), fam.ports[0].size, fam.ports[0].axis), ("chw", 50.0, [-1.0, 0.0, 0.0]));
        let f = inline_frame(&fam).unwrap();
        assert_eq!((f.a, f.b, f.ex, f.l), ([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0));
        let p = place_inline(&fam, [10.0, 20.0, 30.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]).unwrap();
        assert_eq!(p.l, 100.0);
        assert_eq!(p.map_point([0.0, 0.0, 0.0]), [10.0, 20.0, 30.0]);
        assert_eq!(p.map_point([100.0, 0.0, 0.0]), [10.0, 120.0, 30.0]);
        assert_eq!(p.dir([0.0, 0.0, 2.0]), [0.0, 0.0, 2.0]);
        let box_ = mesh_box(&fam.body);
        assert_eq!((box_.min, box_.max), ([0.0, 0.0, 0.0], [100.0, 0.0, 20.0]));
        assert_eq!(plan_hull(&fam.body), vec![[0.0, 0.0], [100.0, 0.0]]);
        let sec = FitSection {
            kind: "pipe".into(),
            od: 50.0,
            w: 0.0,
            h: 0.0,
            round: true,
            p_nominal: "2".into(),
            p_size: "2".into(),
            label: "DN50".into(),
        };
        assert!(size_fits(&fam, &sec).ok);
        let sec = FitSection {
            kind: "pipe".into(),
            od: 60.0,
            w: 0.0,
            h: 0.0,
            round: true,
            p_nominal: String::new(),
            p_size: String::new(),
            label: String::new(),
        };
        let fit = size_fits(&fam, &sec);
        assert!(!fit.ok);
        assert_eq!(fit.port.as_deref(), Some("in"));
        assert_eq!((fit.want, fit.have), (Some(60.0), Some(50.0)));
        let item = family_to_library_item(&fam);
        assert_eq!(item.get("format").and_then(J::as_str), Some("cadcraft-library-item"));
        assert_eq!(item.get("ifc").and_then(|v| v.get("class")).and_then(J::as_str), Some("IfcValve"));
        assert_eq!(item.get("category").and_then(J::as_str), Some("piping/valves"));
        assert_eq!(item.get("ports").and_then(J::as_array).map(Vec::len), Some(2));
        assert_eq!(item.get("body").and_then(|v| v.get("type")).and_then(J::as_str), Some("mesh"));

        let bad = json!({"name":"x","body":{"positions":[0,0,0],"indices":[0,0,0]}});
        assert_eq!(clean_family(&bad).unwrap_err().error, "mep.oem.err.body");
        let bad = json!({"name":"x","body":{"positions":[0,0,0,1,0,0,0,1,0],"indices":[0,1,2]},"ports":[{"size":50,"x":0,"y":0,"z":0,"axis":[1,0,0]},{"size":50,"x":0,"y":0,"z":0,"axis":[1,0,0]}]});
        let bad_fam = clean_family(&bad).unwrap();
        assert_eq!(bad_fam.ports.len(), 2);
        assert_eq!(inline_frame(&bad_fam).unwrap_err(), "mep.oem.err.apart");
        let one = json!({"name":"one","body":{"positions":[0,0,0,1,0,0,0,1,0],"indices":[0,1,2]},"ports":[{"name":"p","size":50,"x":0,"y":0,"z":0,"axis":[1,0,0]}]});
        assert_eq!(inline_frame(&clean_family(&one).unwrap()).unwrap_err(), "mep.oem.err.twoports");
        let boxed = box_body_to_mesh([0.0, 0.0, 0.0], [1.0, 2.0, 3.0]);
        assert_eq!((boxed.positions.len(), boxed.indices.len()), (24, 36));
        let mut reg = OemRegistry::default();
        let fv = raw_family();
        let fam2 = clean_family(&fv).unwrap();
        assert_eq!(reg.set_model_families(std::slice::from_ref(&fam2)).len(), 1);
        assert_eq!(reg.version, 1);
        assert!(reg.family_by_id("my-valve").is_some());
        assert!(reg.family_by_id("nope").is_none());
    }
    #[test]
    fn family_model_read_write_on_the_house() {
        use crate::draw::editor::Editor;
        use crate::wapi::Api;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let fv = raw_family();
        let mut reg = OemRegistry::default();
        sync_families(&mut w, &mut reg).unwrap();
        assert!(reg.families.is_empty());
        w.begin();
        let pid = save_family_model(&mut w, &mut reg, &fv).unwrap();
        assert!(pid > 0.0);
        let fam = reg.family_by_id("my-valve").expect("saved family");
        assert_eq!(fam.rev, 1);
        assert_eq!(fam.ports.len(), 2);
        assert_eq!(family_value(fam).get("format").and_then(J::as_str), Some(FAMILY_FORMAT));
        let mut reg2 = OemRegistry::default();
        sync_families(&mut w, &mut reg2).unwrap();
        assert_eq!(reg2.model_families().len(), 1);
        assert_eq!(reg2.family_by_id("my-valve").map(|f| f.rev), Some(1));
        let pid2 = save_family_model(&mut w, &mut reg2, &fv).unwrap();
        assert_eq!(pid2, pid);
        assert_eq!(reg2.family_by_id("my-valve").map(|f| f.rev), Some(2));
        let e = remove_family_model(&mut w, &mut reg2, "my-valve", 1).unwrap_err();
        assert_eq!(e.error, "mep.oem.err.inuse");
        assert_eq!(e.fill.get("n").map(String::as_str), Some("1"));
        remove_family_model(&mut w, &mut reg2, "my-valve", 0).unwrap();
        assert!(reg2.model_families().is_empty());
        let mut reg3 = OemRegistry::default();
        sync_families(&mut w, &mut reg3).unwrap();
        assert!(reg3.model_families().is_empty());
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}

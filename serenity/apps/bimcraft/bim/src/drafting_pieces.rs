//! drafting-pieces.js — detail pieces (MW.562 lane 2): a small drawing (a stud, a brick, a timber section) kept once in the
//! project and placed again and again in any plan, ceiling plan, callout or drafting view. No DOM (the JavaScript 0.16.0
//! `app/drafting-pieces.js`).
//!
//! Kept on the project in the property set CadCraft_DraftPieces, one IfcText per piece ("piece-<n>"): JSON
//! `{ v: 1, name, base: [x, y], items: [{ kind, pts, closed, holes, center, radius, a0, a1, pattern, scale, edge, ctl, mode }] }`
//! in the order they draw (hatch and masks keep it). A placed piece is ONE IfcAnnotation of the view (drafting.js kind
//! 'piece': Piece, X, Y, Angle, Mirror in CadCraft_Drafting); its shape in the file is the piece's curves for other programs.
//!
//! Stretch (lane 3): a piece may keep a stretch line, `stretch: { line: [[x, y], [x, y]] }` (piece coordinates). The line
//! counts as endless; the direction is its normal away from the base point. A place may keep a Length (the piece's size
//! along that direction): every point beyond the line moves by the difference; an arc or circle moves whole with its centre.
//!
//!   readPieces(w) → [{ id, name, base, items, stretch? }]    expandPiece(piece, { x, y, angle, mirror, plen? }) → items placed
//!   stretchOf(piece) → { n, off, length, min, far } | null   lengthTo(piece, at, p) → the Length that puts the far end at p
//!   setPieceLength(guids, len) → op: those places only
//!   savePiece({ name, base, items, id? }) → op ({ piece, replaced })   a name already there (any case) replaces that piece's items
//!   placePiece({ piece, view, level, at, angle, mirror }) → op ({ guid })
//!   explodePiece(guids, {copy}) → op ({ ids })     the placed piece becomes its plain items, in place, in their order
//!   plainItems(w, guids) → the items to save: the picked drafting items (a placed piece in the selection is expanded)
//!   Errors: model.err.dr.pname, model.err.dr.pgone, model.err.dr.pempty, model.err.dr.piece, model.err.dr.pstretch, model.err.dr.plen

use serde_json::{Map, Value as J};

use crate::api::{JsErr, R};
use crate::drafting::{self, Drafting};
use crate::drafting_path::{RepeatPlace, repeat_places};
use crate::drafting_spline::{Curve, MAX_EXACT_CTRL, MAX_SPLINE_POINTS, SPLINE_MODES, exact_curve, sample_curve, spline_curve};
use crate::draw::writer::{W, key_err, row};
use crate::js;
use crate::wapi::{JV, P};

/// `PIECE_PSET`
pub const PIECE_PSET: &str = "CadCraft_DraftPieces";
/// `MAX_PIECES`
pub const MAX_PIECES: usize = 500;
/// `MAX_NAME`
pub const MAX_NAME: usize = 80;
/// `MAX_ITEMS`
pub const MAX_ITEMS: usize = 2000;
/// `MAX_LENGTH`
pub const MAX_LENGTH: f64 = 1e6;

const D2R: f64 = std::f64::consts::PI / 180.0;

fn fail(key: &str) -> JsErr {
    key_err(key)
}

fn string_of(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => js::num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Array(a)) => a.iter().map(|x| string_of(Some(x))).collect::<Vec<_>>().join(","),
        Some(J::Object(_)) => "[object Object]".into(),
    }
}

fn number_of(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => js::str_num(s),
        Some(J::Bool(b)) => f64::from(u8::from(*b)),
        Some(J::Array(a)) => match a.as_slice() {
            [] => 0.0,
            [x] => number_of(Some(x)),
            _ => f64::NAN,
        },
        Some(J::Object(_)) => f64::NAN,
    }
}

fn jtruthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => {
            let x = n.as_f64().unwrap_or(0.0);
            x != 0.0 && !x.is_nan()
        }
        Some(J::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn num(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn fin(v: f64) -> bool {
    v.is_finite()
}

fn pt(p: Option<&J>) -> Option<[f64; 2]> {
    match p {
        Some(J::Array(a)) if a.len() >= 2 => {
            let x = number_of(a.first());
            let y = number_of(a.get(1));
            if x.is_finite() && y.is_finite() { Some([x, y]) } else { None }
        }
        _ => None,
    }
}

fn pts_of(v: Option<&J>) -> Vec<[f64; 2]> {
    match v {
        Some(J::Array(a)) => a.iter().map(|x| pt(Some(x))).collect::<Vec<_>>().into_iter().flatten().collect(),
        _ => Vec::new(),
    }
}

/// `cleanName(s)`: control characters and whitespace runs to one space, trimmed, 80 UTF-16 units at most.
pub fn clean_name(s: &str) -> String {
    let fixed: String = s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' || c.is_whitespace() { ' ' } else { c }).collect();
    js::slice16(fixed.split_whitespace().collect::<Vec<_>>().join(" ").trim(), MAX_NAME)
}

/// One saved (or expanded) item of a detail piece.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PieceItem {
    pub kind: String,
    pub pts: Option<Vec<[f64; 2]>>,
    pub closed: bool,
    pub holes: Vec<Vec<[f64; 2]>>,
    pub center: Option<[f64; 2]>,
    pub radius: f64,
    pub a0: f64,
    pub a1: f64,
    pub pattern: String,
    pub scale: f64,
    pub edge: bool,
    pub ctl: Option<Vec<[f64; 2]>>,
    pub mode: String,
    pub deg: Option<f64>,
    pub knots: Vec<f64>,
}

impl PieceItem {
    fn base(kind: &str) -> PieceItem {
        PieceItem {
            kind: kind.to_string(),
            pts: None,
            closed: false,
            holes: Vec::new(),
            center: None,
            radius: 0.0,
            a0: 0.0,
            a1: 0.0,
            pattern: "diagonal".into(),
            scale: 1.0,
            edge: true,
            ctl: None,
            mode: "control".into(),
            deg: None,
            knots: Vec::new(),
        }
    }
    /// The item as JSON (only the keys the JS cleanItem gives it).
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("kind".into(), J::String(self.kind.clone()));
        if let Some(c) = self.center {
            m.insert("center".into(), J::Array(vec![js::jn(c[0]), js::jn(c[1])]));
            m.insert("radius".into(), js::jn(self.radius));
            m.insert("a0".into(), js::jn(self.a0));
            m.insert("a1".into(), js::jn(self.a1));
        }
        if self.kind == "spline" && self.mode == "exact" {
            m.insert("mode".into(), J::String("exact".into()));
            m.insert("closed".into(), J::Bool(false));
            if let Some(ctl) = &self.ctl {
                m.insert("ctl".into(), J::Array(ctl.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect()));
            }
            if let Some(d) = self.deg {
                m.insert("deg".into(), js::jn(d));
            }
            m.insert("knots".into(), J::Array(self.knots.iter().map(|k| js::jn(*k)).collect()));
        } else if self.kind == "spline" {
            if let Some(ctl) = &self.ctl {
                m.insert("ctl".into(), J::Array(ctl.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect()));
            }
            m.insert("mode".into(), J::String(self.mode.clone()));
            m.insert("closed".into(), J::Bool(self.closed));
        }
        if self.kind == "arc" || self.kind == "circle" {
            return J::Object(m);
        }
        match &self.pts {
            Some(pts) => {
                m.insert("pts".into(), J::Array(pts.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect()));
            }
            None => {
                if self.kind == "spline" {
                    return J::Object(m);
                }
                m.insert("pts".into(), J::Array(vec![]));
            }
        }
        if self.kind == "lines" {
            m.insert("closed".into(), J::Bool(self.closed));
            return J::Object(m);
        }
        if self.kind == "spline" {
            return J::Object(m);
        }
        m.insert(
            "holes".into(),
            J::Array(self.holes.iter().map(|h| J::Array(h.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect())).collect()),
        );
        if self.kind == "hatch" {
            m.insert("pattern".into(), J::String(self.pattern.clone()));
            m.insert("scale".into(), js::jn(self.scale));
        } else {
            m.insert("edge".into(), J::Bool(self.edge));
        }
        J::Object(m)
    }
}

/// One saved item cleaned (numbers only, known kinds): None when it is nothing.
fn clean_item(it: &J) -> Option<PieceItem> {
    let kind = string_of(it.get("kind"));
    if !["lines", "arc", "circle", "spline", "hatch", "mask"].contains(&kind.as_str()) {
        return None;
    }
    let mut o = PieceItem::base(&kind);
    if kind == "arc" || kind == "circle" {
        let c = pt(it.get("center"))?;
        let radius = number_of(it.get("radius"));
        if !(radius > 0.0) {
            return None;
        }
        o.center = Some(c);
        o.radius = radius;
        o.a0 = if kind == "circle" {
            0.0
        } else {
            let v = number_of(it.get("a0"));
            if v.is_finite() { v } else { 0.0 }
        };
        o.a1 = if kind == "circle" { 360.0 } else { number_of(it.get("a1")) };
        if !o.a1.is_finite() {
            return None;
        }
        return Some(o);
    }
    if kind == "spline" && string_of(it.get("mode")) == "exact" {
        let ctl_vec: Vec<Option<[f64; 2]>> = match it.get("ctl") {
            Some(J::Array(a)) => a.iter().take(MAX_EXACT_CTRL + 1).map(|x| pt(Some(x))).collect(),
            _ => Vec::new(),
        };
        if ctl_vec.iter().any(Option::is_none) {
            return None;
        }
        let ctl: Vec<[f64; 2]> = ctl_vec.into_iter().flatten().collect();
        let knots: Vec<f64> = match it.get("knots") {
            Some(J::Array(a)) => a.iter().map(|x| number_of(Some(x))).collect(),
            _ => Vec::new(),
        };
        let c = exact_curve(number_of(it.get("deg")), &ctl, &knots)?;
        o.mode = "exact".into();
        o.closed = false;
        o.ctl = Some(c.ctrl);
        o.deg = Some(c.degree as f64);
        o.knots = c.knots;
        return Some(o);
    }
    if kind == "spline" {
        let ctl: Vec<[f64; 2]> = match it.get("ctl") {
            Some(J::Array(a)) => a.iter().take(MAX_SPLINE_POINTS).filter_map(|x| pt(Some(x))).collect(),
            _ => Vec::new(),
        };
        let raw_mode = string_of(it.get("mode"));
        o.mode = if SPLINE_MODES.contains(&raw_mode.as_str()) { raw_mode } else { "control".into() };
        o.closed = jtruthy(it.get("closed")) && ctl.len() >= 3;
        o.ctl = Some(ctl);
        if o.ctl.as_ref().is_some_and(|c| c.len() >= 2) { Some(o) } else { None }
    } else {
        let pts = pts_of(it.get("pts"));
        if pts.len() < 2 {
            return None;
        }
        o.pts = Some(pts);
        if kind == "lines" {
            o.closed = jtruthy(it.get("closed"));
            return Some(o);
        }
        if o.pts.as_ref().is_some_and(|p| p.len() < 3) {
            return None;
        }
        o.holes = match it.get("holes") {
            Some(J::Array(a)) => a.iter().map(|h| pts_of(Some(h))).filter(|h| h.len() >= 3).collect(),
            _ => Vec::new(),
        };
        if kind == "hatch" {
            let p = string_of(it.get("pattern"));
            o.pattern = if p.is_empty() { "diagonal".into() } else { p };
            let s = number_of(it.get("scale"));
            o.scale = if s > 0.0 { s } else { 1.0 };
        } else {
            o.edge = match it.get("edge") {
                Some(J::Bool(b)) => *b,
                _ => true,
            };
        }
        Some(o)
    }
}

/// A piece's stretch line: two different points in piece coordinates, or None.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub line: [[f64; 2]; 2],
}

fn clean_stretch(s: Option<&J>) -> Option<Stretch> {
    let s = s?;
    let line = s.get("line")?;
    let J::Array(l) = line else { return None };
    let a = pt(l.first())?;
    let b = pt(l.get(1))?;
    if (b[0] - a[0]).hypot(b[1] - a[1]) > 1e-3 { Some(Stretch { line: [a, b] }) } else { None }
}

/// Where a piece sits: base point, turn, mirror and the optional Length.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub mirror: bool,
    pub plen: Option<f64>,
}

/// A repeating detail place: the path and its spacing (MW.657).
#[derive(Clone, Debug, PartialEq)]
pub struct PathPlace {
    pub path: Vec<[f64; 2]>,
    pub path_closed: bool,
    pub spacing: f64,
    pub fit: bool,
    pub angle: f64,
    pub mirror: bool,
}

/// A saved detail piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub id: String,
    pub name: String,
    pub base: [f64; 2],
    pub items: Vec<PieceItem>,
    pub stretch: Option<Stretch>,
}

impl Piece {
    /// The piece as readPieces returns it.
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("name".into(), J::String(self.name.clone()));
        m.insert("base".into(), J::Array(vec![js::jn(self.base[0]), js::jn(self.base[1])]));
        m.insert("items".into(), J::Array(self.items.iter().map(PieceItem::to_json).collect()));
        if let Some(s) = &self.stretch {
            let mut sm = Map::new();
            sm.insert(
                "line".into(),
                J::Array(vec![
                    J::Array(vec![js::jn(s.line[0][0]), js::jn(s.line[0][1])]),
                    J::Array(vec![js::jn(s.line[1][0]), js::jn(s.line[1][1])]),
                ]),
            );
            m.insert("stretch".into(), J::Object(sm));
        }
        J::Object(m)
    }
}

fn json_of_str(s: &str) -> Option<J> {
    let v: J = serde_json::from_str(s).ok()?;
    if v.is_object() { Some(v) } else { None }
}

fn piece_num(id: &str) -> f64 {
    let digits: String = id.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
    if id.len() > digits.len() || digits.is_empty() {
        // /(\d+)$/ must reach the end of the id
        if digits.is_empty() {
            return 0.0;
        }
        let tail = &id[id.len() - digits.len()..];
        if tail != digits {
            return 0.0;
        }
    }
    js::str_num(&digits)
}

/// `readPieces(w)`: the project's detail pieces, sorted by their number.
pub fn read_pieces(w: &mut W<'_>) -> R<Vec<Piece>> {
    let Some(project) = w.ids("IFCPROJECT").into_iter().next() else { return Ok(Vec::new()) };
    let ps = w.read_pset(project, PIECE_PSET)?;
    let Some(ps) = ps else { return Ok(Vec::new()) };
    let mut out: Vec<Piece> = Vec::new();
    for (id, v) in &ps {
        let id = id.clone();
        if !is_piece_id(&id) {
            continue;
        }
        let raw = v.string();
        let Some(d) = json_of_str(&raw) else { continue };
        let name = clean_name(&string_of(d.get("name")));
        let Some(base) = pt(d.get("base")) else { continue };
        if name.is_empty() {
            continue;
        }
        let stretch = clean_stretch(d.get("stretch"));
        let items: Vec<PieceItem> = match d.get("items") {
            Some(J::Array(a)) => a.iter().take(MAX_ITEMS).filter_map(clean_item).collect(),
            _ => Vec::new(),
        };
        out.push(Piece { id, name, base, items, stretch });
        if out.len() >= MAX_PIECES {
            break;
        }
    }
    out.sort_by(|a, b| piece_num(&a.id).partial_cmp(&piece_num(&b.id)).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

fn is_piece_id(id: &str) -> bool {
    id.strip_prefix("piece-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

fn item_to_saved(p: &Piece) -> J {
    let mut m = Map::new();
    m.insert("v".into(), J::from(1));
    m.insert("name".into(), J::String(p.name.clone()));
    m.insert("base".into(), J::Array(vec![js::jn(p.base[0]), js::jn(p.base[1])]));
    m.insert("items".into(), J::Array(p.items.iter().map(PieceItem::to_json).collect()));
    if let Some(s) = &p.stretch {
        let mut sm = Map::new();
        sm.insert(
            "line".into(),
            J::Array(vec![
                J::Array(vec![js::jn(s.line[0][0]), js::jn(s.line[0][1])]),
                J::Array(vec![js::jn(s.line[1][0]), js::jn(s.line[1][1])]),
            ]),
        );
        m.insert("stretch".into(), J::Object(sm));
    }
    J::Object(m)
}

fn write_piece(w: &mut W<'_>, p: &Piece) -> R<()> {
    let Some(project) = w.ids("IFCPROJECT").into_iter().next() else { return Ok(()) };
    let text = item_to_saved(p).to_string();
    w.upsert_pset(project, PIECE_PSET, &[row(&p.id, "IFCTEXT", P::s(&text))])?;
    Ok(())
}

fn next_id(w: &mut W<'_>) -> R<String> {
    let Some(project) = w.ids("IFCPROJECT").into_iter().next() else { return Ok("piece-1".into()) };
    let ps = w.read_pset(project, PIECE_PSET)?.unwrap_or_default();
    let mut n = 1usize;
    while ps.contains_key(&format!("piece-{n}")) {
        n += 1;
    }
    Ok(format!("piece-{n}"))
}

/// The points that say how far a piece reaches (curves as chords).
fn spline_pts(it: &PieceItem) -> Vec<[f64; 2]> {
    let ctl = it.ctl.clone().unwrap_or_default();
    let Some(c) = spline_curve(&it.mode, &ctl, it.closed, it.deg, Some(&it.knots)) else { return Vec::new() };
    let mut out = sample_curve(&c, 0.1).pts;
    if it.closed {
        out.pop();
    }
    out
}

fn reach(it: &PieceItem) -> Vec<[f64; 2]> {
    if it.kind == "arc" || it.kind == "circle" {
        if let Some(c) = it.center {
            return drafting::arc_points(c, it.radius, it.a0, it.a1);
        }
        return Vec::new();
    }
    if it.kind == "spline" {
        return spline_pts(it);
    }
    it.pts.clone().unwrap_or_default()
}

/// The stretch direction and numbers of a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchInfo {
    pub n: [f64; 2],
    pub off: f64,
    pub length: f64,
    pub min: f64,
    pub far: f64,
}

/// `stretchOf(piece)`: the direction (unit, away from the base), the line's place along it, the saved length, the shortest
/// length, the far end from the base; None when the piece has no stretch line or the line does not cross it.
pub fn stretch_of(piece: &Piece) -> Option<StretchInfo> {
    let s = piece.stretch.as_ref()?;
    let [a, b] = s.line;
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    if !(len > 0.0) {
        return None;
    }
    let mut n = [-(b[1] - a[1]) / len, (b[0] - a[0]) / len];
    let side = (piece.base[0] - a[0]) * n[0] + (piece.base[1] - a[1]) * n[1];
    if side > 1e-6 || (side.abs() <= 1e-6 && (n[1] < -1e-9 || (n[1].abs() <= 1e-9 && n[0] < 0.0))) {
        n = [-n[0], -n[1]];
    }
    let off = a[0] * n[0] + a[1] * n[1];
    let dot = |p: [f64; 2]| p[0] * n[0] + p[1] * n[1];
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut behind = f64::NEG_INFINITY;
    let mut beyond = f64::INFINITY;
    for it in &piece.items {
        for p in reach(it) {
            let v = dot(p);
            if v < lo {
                lo = v;
            }
            if v > hi {
                hi = v;
            }
        }
        let pts: Vec<[f64; 2]> = if let Some(c) = it.center {
            vec![c]
        } else if let Some(ctl) = &it.ctl {
            ctl.clone()
        } else {
            it.pts.clone().unwrap_or_default()
        };
        for p in pts {
            let v = dot(p);
            if v > off + 1e-6 {
                if v < beyond {
                    beyond = v;
                }
            } else if v > behind {
                behind = v;
            }
        }
    }
    if !beyond.is_finite() || !behind.is_finite() {
        return None;
    }
    let length = hi - lo;
    Some(StretchInfo { n, off, length, min: (length - (beyond - behind) + 0.5).max(1.0), far: hi - dot(piece.base) })
}

/// The piece's items at a length (piece coordinates); the saved items without a stretch line or a length.
fn stretched(piece: &Piece, plen: Option<f64>) -> Vec<PieceItem> {
    let s = match plen {
        Some(v) if v > 0.0 => stretch_of(piece),
        _ => None,
    };
    let Some(s) = s else { return piece.items.clone() };
    let plen = plen.unwrap_or(0.0);
    let d = js::min(MAX_LENGTH, js::max(s.min, plen)) - s.length;
    let mv =
        |p: [f64; 2]| -> [f64; 2] { if p[0] * s.n[0] + p[1] * s.n[1] > s.off + 1e-6 { [p[0] + d * s.n[0], p[1] + d * s.n[1]] } else { p } };
    piece
        .items
        .iter()
        .map(|it| {
            let mut o = it.clone();
            if let Some(c) = o.center {
                o.center = Some(mv(c));
            }
            if let Some(ctl) = &o.ctl {
                o.ctl = Some(ctl.iter().map(|p| mv(*p)).collect());
            }
            if let Some(pts) = &o.pts {
                o.pts = Some(pts.iter().map(|p| mv(*p)).collect());
                o.holes = o.holes.iter().map(|h| h.iter().map(|p| mv(*p)).collect()).collect();
            }
            o
        })
        .collect()
}

/// `lengthTo(piece, at, p)`: the Length that puts the far end of a piece placed at `at` level with the point `p`.
pub fn length_to(piece: &Piece, at_x: f64, at_y: f64, at_angle: f64, at_mirror: bool, p: [f64; 2]) -> f64 {
    let Some(s) = stretch_of(piece) else { return 0.0 };
    let a = num(at_angle) * D2R;
    let (ca, sa) = (a.cos(), a.sin());
    let dx = p[0] - at_x;
    let dy = p[1] - at_y;
    let lx = (dx * ca + dy * sa) * if at_mirror { -1.0 } else { 1.0 };
    let ly = -dx * sa + dy * ca;
    s.length + lx * s.n[0] + ly * s.n[1] - s.far
}

fn length_ok(piece: Option<&Piece>, v: f64) -> R<f64> {
    let Some(piece) = piece else { return Err(fail("model.err.dr.plen")) };
    let Some(s) = stretch_of(piece) else { return Err(fail("model.err.dr.plen")) };
    if !(v >= s.min - 1e-6 && v <= MAX_LENGTH) {
        return Err(fail("model.err.dr.plen"));
    }
    Ok(v)
}

/// `reshape(w, d)`: a placed piece's shape in the file written again from its piece.
fn reshape(w: &mut W<'_>, d: &Drafting) -> R<()> {
    let lines = piece_shape(w, d)?;
    let lines: Vec<Vec<[f64; 2]>> = lines.into_iter().filter(|l| l.len() >= 2).take(4000).collect();
    if !lines.is_empty() {
        let mut els: Vec<JV> = Vec::with_capacity(lines.len());
        for l in &lines {
            els.push(JV::H(w.polyline2(l, false)?));
        }
        let gs = w.make("IFCGEOMETRICCURVESET", vec![JV::L(els)])?;
        let rep = w.rep("foot", "Annotation", "GeometricCurveSet", &[gs])?;
        w.set_shape(d.id, &[rep])?;
    }
    Ok(())
}

/// `setPieceLength(guids, len)`: the Length of the placed pieces named (only those), their shape written again.
pub fn set_piece_length(w: &mut W<'_>, guids: &[String], len: f64) -> R<Vec<f64>> {
    let set: std::collections::HashSet<&str> = guids.iter().map(String::as_str).collect();
    let pieces = read_pieces(w)?;
    let list: Vec<Drafting> =
        drafting::read_drafting(w)?.into_iter().filter(|d| set.contains(d.guid.as_str()) && d.kind == "piece").collect();
    if list.is_empty() {
        return Err(fail("model.err.gone"));
    }
    for d in &list {
        let piece = pieces.iter().find(|x| x.id == d.piece.clone().unwrap_or_default());
        let plen = length_ok(piece, len)?;
        let rounded = js::round(plen * 1000.0) / 1000.0;
        w.upsert_pset(d.id, drafting::DRAFT_PSET, &[row("Length", "IFCREAL", P::Num(rounded))])?;
        let mut nd = d.clone();
        nd.plen = Some(plen);
        reshape(w, &nd)?;
    }
    Ok(list.iter().map(|d| d.id).collect())
}

/// `expandPiece(piece, at)`: the piece placed: base point to (x, y), mirrored then turned counter-clockwise; a repeating
/// detail at every place along its path.
pub fn expand_piece(piece: &Piece, place: &Place, path: Option<&PathPlace>) -> Vec<PieceItem> {
    if let Some(pp) = path {
        let places = repeat_places(&pp.path, pp.path_closed, pp.spacing, pp.fit, pp.angle);
        let mut out = Vec::new();
        for RepeatPlace { x, y, angle } in places {
            let at = Place { x, y, angle, mirror: pp.mirror, plen: None };
            out.extend(expand_piece(piece, &at, None));
        }
        return out;
    }
    let [bx, by] = piece.base;
    let ang_raw = num(place.angle);
    let ang = ang_raw * D2R;
    let (ca, sa) = (ang.cos(), ang.sin());
    let m = if place.mirror { -1.0 } else { 1.0 };
    let tf = |p: [f64; 2]| -> [f64; 2] {
        let lx = (p[0] - bx) * m;
        let ly = p[1] - by;
        [place.x + lx * ca - ly * sa, place.y + lx * sa + ly * ca]
    };
    let turn = |a: f64| a + ang_raw;
    stretched(piece, place.plen)
        .iter()
        .map(|it| {
            let mut o = it.clone();
            if let Some(pts) = &o.pts {
                o.pts = Some(pts.iter().map(|p| tf(*p)).collect());
                if !o.holes.is_empty() {
                    o.holes = o.holes.iter().map(|h| h.iter().map(|p| tf(*p)).collect()).collect();
                }
            }
            if o.kind == "spline" {
                if let Some(ctl) = &o.ctl {
                    o.ctl = Some(ctl.iter().map(|p| tf(*p)).collect());
                }
                o.pts = Some(spline_pts(&o));
            }
            if let Some(c) = o.center {
                o.center = Some(tf(c));
                if o.kind == "arc" {
                    let sweep = o.a1 - o.a0;
                    let mut a0 = if m < 0.0 { 180.0 - o.a1 } else { o.a0 };
                    a0 = turn(a0);
                    a0 = ((a0 % 360.0) + 360.0) % 360.0;
                    o.a0 = a0;
                    o.a1 = a0 + sweep;
                }
            }
            o
        })
        .collect()
}

/// The curves of a placed piece as polylines (arcs and circles as chords), what other programs read.
pub fn curves(items: &[PieceItem], arc_pts: fn([f64; 2], f64, f64, f64) -> Vec<[f64; 2]>) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    for it in items {
        match it.kind.as_str() {
            "lines" => {
                let pts = it.pts.clone().unwrap_or_default();
                if it.closed && !pts.is_empty() {
                    let mut v = pts.clone();
                    v.push(pts[0]);
                    out.push(v);
                } else {
                    out.push(pts);
                }
            }
            "arc" | "circle" => {
                if let Some(c) = it.center {
                    out.push(arc_pts(c, it.radius, it.a0, it.a1));
                }
            }
            "spline" => {
                let pts = it.pts.clone().unwrap_or_default();
                if pts.len() >= 2 {
                    if it.closed {
                        let mut v = pts.clone();
                        v.push(pts[0]);
                        out.push(v);
                    } else {
                        out.push(pts);
                    }
                }
            }
            _ => {
                let pts = it.pts.clone().unwrap_or_default();
                if !pts.is_empty() {
                    let mut v = pts.clone();
                    v.push(pts[0]);
                    out.push(v);
                }
                for h in &it.holes {
                    if !h.is_empty() {
                        let mut v = h.clone();
                        v.push(h[0]);
                        out.push(v);
                    }
                }
            }
        }
    }
    out
}

/// The curves of the piece a placed piece (or repeating detail) names: `pieceHook.shape(w, d)`.
pub fn piece_shape(w: &mut W<'_>, d: &Drafting) -> R<Vec<Vec<[f64; 2]>>> {
    let id = d.piece.clone().unwrap_or_default();
    let pieces = read_pieces(w)?;
    let Some(piece) = pieces.iter().find(|p| p.id == id) else { return Ok(Vec::new()) };
    let place = Place { x: d.x, y: d.y, angle: d.angle, mirror: d.mirror, plen: d.plen };
    let pp = if d.kind == "repeat" {
        Some(PathPlace {
            path: d.path.clone().unwrap_or_default(),
            path_closed: d.path_closed,
            spacing: d.spacing,
            fit: d.fit,
            angle: d.angle,
            mirror: d.mirror,
        })
    } else {
        None
    };
    let items = expand_piece(piece, &place, pp.as_ref());
    Ok(curves(&items, drafting::arc_points))
}

/// Plain data for one drafting item read by readDrafting (what a piece keeps of it).
fn item_of(d: &Drafting) -> Option<PieceItem> {
    let mut m = Map::new();
    m.insert("kind".into(), J::String(d.kind.clone()));
    m.insert("pts".into(), J::Array(d.pts.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect()));
    m.insert("closed".into(), J::Bool(d.closed));
    m.insert(
        "holes".into(),
        J::Array(d.holes.iter().map(|h| J::Array(h.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect())).collect()),
    );
    if let Some(c) = d.center {
        m.insert("center".into(), J::Array(vec![js::jn(c[0]), js::jn(c[1])]));
        m.insert("radius".into(), js::jn(d.radius));
        m.insert("a0".into(), js::jn(d.a0));
        m.insert("a1".into(), js::jn(d.a1));
    }
    m.insert("pattern".into(), J::String(d.pattern.clone()));
    m.insert("scale".into(), js::jn(d.scale));
    m.insert("edge".into(), J::Bool(d.edge));
    if let Some(ctl) = &d.ctl {
        m.insert("ctl".into(), J::Array(ctl.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect()));
    }
    if !d.mode.is_empty() {
        m.insert("mode".into(), J::String(d.mode.clone()));
    }
    if let Some(deg) = d.deg {
        m.insert("deg".into(), js::jn(deg));
    }
    if !d.knots.is_empty() {
        m.insert("knots".into(), J::Array(d.knots.iter().map(|k| js::jn(*k)).collect()));
    }
    clean_item(&J::Object(m))
}

/// `plainItems(w, guids)`: the picked drafting items as plain items in their order; a placed piece among them is expanded.
pub fn plain_items(w: &mut W<'_>, guids: &[String]) -> R<Vec<PieceItem>> {
    let set: std::collections::HashSet<&str> = guids.iter().map(String::as_str).collect();
    let pieces = read_pieces(w)?;
    let mut out = Vec::new();
    for d in drafting::read_drafting(w)? {
        if !set.contains(d.guid.as_str()) {
            continue;
        }
        if d.kind == "piece" || d.kind == "repeat" {
            if let Some(p) = pieces.iter().find(|x| x.id == d.piece.clone().unwrap_or_default()) {
                let place = Place { x: d.x, y: d.y, angle: d.angle, mirror: d.mirror, plen: d.plen };
                let pp = if d.kind == "repeat" {
                    Some(PathPlace {
                        path: d.path.clone().unwrap_or_default(),
                        path_closed: d.path_closed,
                        spacing: d.spacing,
                        fit: d.fit,
                        angle: d.angle,
                        mirror: d.mirror,
                    })
                } else {
                    None
                };
                out.extend(expand_piece(p, &place, pp.as_ref()));
            }
        } else if d.kind == "insul" {
            let mut m = Map::new();
            m.insert("kind".into(), J::String("lines".into()));
            m.insert("pts".into(), J::Array(d.pts.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect()));
            if let Some(it) = clean_item(&J::Object(m)) {
                out.push(it);
            }
        } else if let Some(it) = item_of(&d) {
            out.push(it);
        }
    }
    Ok(out)
}

/// The result of `savePiece`: the piece id and whether it replaced one.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub piece: String,
    pub replaced: bool,
}

/// `savePiece({ name, base, items, id? })`: a name already there (any case) replaces that piece's items: every place follows.
pub fn save_piece(w: &mut W<'_>, spec: &J) -> R<Saved> {
    let name = clean_name(&string_of(spec.get("name")));
    let base = pt(spec.get("base"));
    let items: Vec<PieceItem> = match spec.get("items") {
        Some(J::Array(a)) => a.iter().take(MAX_ITEMS).filter_map(clean_item).collect(),
        _ => Vec::new(),
    };
    if name.is_empty() || base.is_none() {
        return Err(fail("model.err.dr.pname"));
    }
    if items.is_empty() {
        return Err(fail("model.err.dr.pempty"));
    }
    let all = read_pieces(w)?;
    let spec_id = spec.get("id").map(|v| string_of(Some(v))).unwrap_or_default();
    let old = all.iter().find(|p| p.id == spec_id).or_else(|| {
        let lower = name.to_lowercase();
        all.iter().find(|p| p.name.to_lowercase() == lower)
    });
    if old.is_none() && all.len() >= MAX_PIECES {
        return Err(fail("model.err.dr.pname"));
    }
    let id = match old {
        Some(o) => o.id.clone(),
        None => next_id(w)?,
    };
    let pname = match old {
        Some(o) => o.name.clone(),
        None => name.clone(),
    };
    let mut p = Piece { id: id.clone(), name: pname, base: base.unwrap_or([0.0, 0.0]), items, stretch: None };
    if jtruthy(spec.get("stretch")) {
        p.stretch = clean_stretch(spec.get("stretch"));
        if p.stretch.is_none() || stretch_of(&p).is_none() {
            return Err(fail("model.err.dr.pstretch"));
        }
    } else if let Some(o) = old
        && let Some(os) = &o.stretch
    {
        let b = p.base;
        let line = [
            [os.line[0][0] - o.base[0] + b[0], os.line[0][1] - o.base[1] + b[1]],
            [os.line[1][0] - o.base[0] + b[0], os.line[1][1] - o.base[1] + b[1]],
        ];
        p.stretch = Some(Stretch { line });
        if stretch_of(&p).is_none() {
            p.stretch = None;
        }
    }
    write_piece(w, &p)?;
    // the places follow: their shape in the file is written again
    for d in drafting::read_drafting(w)? {
        if (d.kind == "piece" || d.kind == "repeat") && d.piece.as_deref() == Some(p.id.as_str()) {
            reshape(w, &d)?;
        }
    }
    Ok(Saved { piece: p.id, replaced: old.is_some() })
}

/// `placePiece({ piece, view, level, at, angle, mirror, plen })`: one placed piece in a view.
pub fn place_piece(w: &mut W<'_>, spec: &J) -> R<drafting::Added> {
    let pid = spec.get("piece").map(|v| string_of(Some(v))).unwrap_or_default();
    let pieces = read_pieces(w)?;
    let Some(piece) = pieces.iter().find(|p| p.id == pid) else { return Err(fail("model.err.dr.pgone")) };
    let plen_val = number_of(spec.get("plen"));
    let plen = if plen_val > 0.0 || plen_val < 0.0 { length_ok(Some(piece), plen_val)? } else { 0.0 };
    let Some(at) = pt(spec.get("at")) else { return Err(fail("model.err.dr.piece")) };
    let mut sp = Map::new();
    sp.insert("kind".into(), J::String("piece".into()));
    sp.insert("piece".into(), J::String(pid));
    for k in ["view", "level"] {
        if let Some(v) = spec.get(k) {
            sp.insert(k.into(), v.clone());
        }
    }
    sp.insert("x".into(), js::jn(at[0]));
    sp.insert("y".into(), js::jn(at[1]));
    let angle = if jtruthy(spec.get("angle")) { spec.get("angle").cloned().unwrap_or(J::from(0)) } else { J::from(0) };
    sp.insert("angle".into(), angle);
    sp.insert("mirror".into(), J::Bool(jtruthy(spec.get("mirror"))));
    if plen_val > 0.0 || plen_val < 0.0 {
        sp.insert("plen".into(), js::jn(plen));
    }
    drafting::add_drafting_in(w, &J::Object(sp))
}

/// The result of `explodePiece`.
#[derive(Clone, Debug, PartialEq)]
pub struct Exploded {
    pub ids: Vec<f64>,
}

fn item_spec_json(it: &PieceItem) -> J {
    let mut m = Map::new();
    m.insert("kind".into(), J::String(it.kind.clone()));
    if it.kind == "hatch" {
        m.insert("pattern".into(), J::String(it.pattern.clone()));
    }
    if let Some(pts) = &it.pts {
        m.insert("pts".into(), J::Array(pts.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect()));
    }
    m.insert("closed".into(), J::Bool(it.closed));
    if !it.holes.is_empty() {
        m.insert(
            "holes".into(),
            J::Array(it.holes.iter().map(|h| J::Array(h.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect())).collect()),
        );
    }
    if let Some(c) = it.center {
        m.insert("center".into(), J::Array(vec![js::jn(c[0]), js::jn(c[1])]));
        m.insert("radius".into(), js::jn(it.radius));
        m.insert("a0".into(), js::jn(it.a0));
        m.insert("a1".into(), js::jn(it.a1));
    }
    m.insert("scale".into(), js::jn(it.scale));
    m.insert("edge".into(), J::Bool(it.edge));
    if let Some(ctl) = &it.ctl {
        m.insert("ctl".into(), J::Array(ctl.iter().map(|q| J::Array(vec![js::jn(q[0]), js::jn(q[1])])).collect()));
    }
    m.insert("mode".into(), J::String(it.mode.clone()));
    if let Some(d) = it.deg {
        m.insert("deg".into(), js::jn(d));
    }
    if !it.knots.is_empty() {
        m.insert("knots".into(), J::Array(it.knots.iter().map(|k| js::jn(*k)).collect()));
    }
    J::Object(m)
}

/// `explodePiece(guids, {copy})`: the placed piece becomes its plain items, in place, in their order.
pub fn explode_piece(w: &mut W<'_>, guids: &[String], copy: bool) -> R<Exploded> {
    let set: std::collections::HashSet<&str> = guids.iter().map(String::as_str).collect();
    let list: Vec<Drafting> =
        drafting::read_drafting(w)?.into_iter().filter(|d| set.contains(d.guid.as_str()) && d.kind == "piece").collect();
    let pieces = read_pieces(w)?;
    if list.is_empty() {
        return Err(fail("model.err.gone"));
    }
    let mut out_ids = Vec::new();
    for d in &list {
        let Some(p) = pieces.iter().find(|x| x.id == d.piece.clone().unwrap_or_default()) else { return Err(fail("model.err.dr.pgone")) };
        let place = if copy {
            Place { x: d.x, y: d.y, angle: 0.0, mirror: false, plen: None }
        } else {
            Place { x: d.x, y: d.y, angle: d.angle, mirror: d.mirror, plen: d.plen }
        };
        // the level's GlobalId (the storey the annotation is contained in)
        let level = match d.storey {
            Some(st) => w.line(st)?.and_then(|l| l.a("GlobalId").val_str()).unwrap_or_default(),
            None => String::new(),
        };
        for it in expand_piece(p, &place, None) {
            let mut sp = item_spec_json(&it);
            if let J::Object(ref mut m) = sp {
                m.insert("view".into(), J::String(d.view.clone()));
                m.insert("level".into(), J::String(level.clone()));
            }
            let r = drafting::add_drafting_in(w, &sp)?;
            out_ids.push(r.id);
        }
    }
    if !copy {
        let ids: Vec<f64> = list.iter().map(|d| d.id).collect();
        w.drop_product(&ids)?;
    }
    Ok(Exploded { ids: out_ids })
}

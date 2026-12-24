//! The view of a library item (libitem.js 0.16.0, the presentation half): its variants and ports read as one item,
//! the box a body fills, the Revit type catalog reader, the SVG preview (and its millimetre mapping) and the item's
//! words in another language. One for one with the frozen JS; nothing here validates (that is `validateItem`).
//!
//! - [`variant_list`], [`variant_of`], [`ports_of`], [`item_as_variant`], [`body_box`] (0.7 W3.19)
//! - [`parse_type_catalog`] (Revit type catalog CSV → type names and parameters), [`layer_linetype`],
//!   [`length_label`], [`preview_svg`] / [`preview_map`] (the 480×360 tile, 0.14 MW.447 mapping), the "Your data" card
//! - [`locale_chain`], [`localized`], [`localized_item`] (0.6 WL.7)
//!
//! The JS keeps the preview's mapping in a module-level `LAST_MAP` that `previewMap` reads after calling
//! `previewSvg`; here [`preview_map`] returns the tile and its mapping together (no shared mutable state — the JS
//! version is not re-entrant). A non-object item draws the empty-plan tile here where the JS throws.

use serde_json::{Map, Value as J};

use super::{LIMIT_TEXT, arc_sample, ellipse_sample, entity_points, msg, n, poly_points, pts3, r4, s};
use crate::draw::m;
use crate::js::{num_str, slice16, str_num, trim};

// ---------------------------------------------------------------------------------------------------------- JS values

/// JavaScript truthiness of a JSON value (`!!v`).
fn truthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(x)) => x.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(J::String(t)) => !t.is_empty(),
        Some(J::Array(_)) | Some(J::Object(_)) => true,
    }
}

/// `String(v)` for a JSON value (`undefined` for an absent member).
fn js_string(v: Option<&J>) -> String {
    match v {
        None => "undefined".into(),
        Some(J::Null) => "null".into(),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Number(x)) => num_str(x.as_f64().unwrap_or(f64::NAN)),
        Some(J::String(t)) => t.clone(),
        Some(J::Array(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { js_string(Some(x)) }).collect::<Vec<_>>().join(","),
        Some(J::Object(_)) => "[object Object]".into(),
    }
}

/// `Number(v)` for arithmetic (`undefined` → NaN, `null` → 0, a string as `Number(s)`).
fn to_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(J::Number(x)) => x.as_f64().unwrap_or(f64::NAN),
        Some(J::String(t)) => str_num(t),
        Some(J::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                to_number(a.first())
            } else {
                f64::NAN
            }
        }
        Some(J::Object(_)) => f64::NAN,
    }
}

/// A number member of an object as the JS reads it in arithmetic (`e.x` of a missing member is NaN).
fn num_of(o: Option<&Map<String, J>>, k: &str) -> f64 {
    to_number(o.and_then(|o| o.get(k)))
}

/// `escXml` (util.js): `&`, `<`, `>`, `"` (no apostrophe).
fn esc_xml(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------- variants

/// `variantList(item)`: `[{ id, name, values, default }]` (one default: `variants.default` when it names a row, else
/// the first); empty for an item without variants.
pub fn variant_list(item: &J) -> Vec<J> {
    let Some(v) = item.get("variants").and_then(J::as_object) else { return Vec::new() };
    let Some(rows) = v.get("rows").and_then(J::as_array) else { return Vec::new() };
    if rows.is_empty() {
        return Vec::new();
    }
    let def: Option<&J> =
        if rows.iter().any(|r| r.get("id") == v.get("default")) { v.get("default") } else { rows.first().and_then(|r| r.get("id")) };
    rows.iter()
        .map(|r| {
            let mut out = Map::new();
            if let Some(x) = r.get("id") {
                out.insert("id".into(), x.clone());
            }
            if let Some(x) = r.get("name") {
                out.insert("name".into(), x.clone());
            }
            let values = r.get("values").filter(|x| truthy(Some(x))).cloned().unwrap_or_else(|| J::Object(Map::new()));
            out.insert("values".into(), values);
            let is_def = r.get("id") == def;
            out.insert("default".into(), J::Bool(is_def));
            J::Object(out)
        })
        .collect()
}

/// `variantOf(item, id)`: the variant's own row (id absent or unknown → the default variant); `None` without variants.
pub fn variant_of<'a>(item: &'a J, id: Option<&str>) -> Option<&'a J> {
    let list = variant_list(item);
    if list.is_empty() {
        return None;
    }
    let target = match id {
        Some(x) => J::String(x.to_string()),
        None => J::Null,
    };
    let pick =
        list.iter().find(|x| x.get("id") == Some(&target)).or_else(|| list.iter().find(|x| x.get("default") == Some(&J::Bool(true))))?;
    let rows = item.get("variants").and_then(|v| v.get("rows")).and_then(J::as_array)?;
    rows.iter().find(|r| r.get("id") == pick.get("id"))
}

/// `portsOf(item, id)`: the item's ports, or its variant's own when that variant lists them.
pub fn ports_of(item: &J, id: Option<&str>) -> Vec<J> {
    if let Some(id) = id
        && let Some(row) = variant_of(item, Some(id))
        && let Some(J::Array(p)) = row.get("ports")
    {
        return p.clone();
    }
    match item.get("ports") {
        Some(J::Array(p)) => p.clone(),
        _ => Vec::new(),
    }
}

/// `itemAsVariant(item, id, named)`: a plain item (no `variants`) with that variant's body, ports and — when it gives a
/// footprint — a plan that is that rectangle (layer "0"); params width / depth / height follow the variant's box when
/// it has one. With `named`, the name is `"<item> — <variant>"`. An item without variants comes back as it is.
pub fn item_as_variant(item: &J, id: Option<&str>, named: bool) -> J {
    let Some(row) = variant_of(item, id) else { return item.clone() };
    let mut out = match item {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    out.remove("variants");
    if named {
        let base = match item.get("name") {
            Some(v) => js_string(Some(v)),
            None => "undefined".into(),
        };
        let vn = match row.get("name") {
            Some(v) => js_string(Some(v)),
            None => "undefined".into(),
        };
        let full = format!("{base} — {vn}");
        out.insert("name".into(), s(&slice16(&full, LIMIT_TEXT)));
    }
    if let Some(b) = row.get("body") {
        out.insert("body".into(), b.clone());
    }
    if let Some(J::Array(p)) = row.get("ports") {
        out.insert("ports".into(), J::Array(p.clone()));
    }
    if truthy(row.get("footprint")) {
        let fp = row.get("footprint").and_then(J::as_object);
        let (fx, fy, fw, fd) = (num_of(fp, "x"), num_of(fp, "y"), num_of(fp, "w"), num_of(fp, "d"));
        let pt = |x: f64, y: f64| -> J {
            let nx = if x.is_finite() { n(x) } else { J::Null };
            let ny = if y.is_finite() { n(y) } else { J::Null };
            J::Array(vec![nx, ny])
        };
        let pts = J::Array(vec![pt(fx, fy), pt(fx + fw, fy), pt(fx + fw, fy + fd), pt(fx, fy + fd)]);
        let old: Vec<J> = out.get("plan").and_then(|p| p.get("layers")).and_then(J::as_array).cloned().unwrap_or_default();
        let has_zero = old.iter().any(|l| l.get("name").and_then(J::as_str) == Some("0"));
        let layers: Vec<J> = if has_zero {
            old
        } else {
            let mut v = vec![serde_json::json!({ "name": "0" })];
            v.extend(old);
            v
        };
        let mut ent = Map::new();
        ent.insert("type".into(), s("poly"));
        ent.insert("layer".into(), s("0"));
        ent.insert("color".into(), J::Null);
        ent.insert("closed".into(), J::Bool(true));
        ent.insert("pts".into(), pts);
        let mut plan = Map::new();
        plan.insert("layers".into(), J::Array(layers));
        plan.insert("entities".into(), J::Array(vec![J::Object(ent)]));
        out.insert("plan".into(), J::Object(plan));
    }
    let b = body_box(out.get("body"));
    let fp = row.get("footprint").filter(|v| truthy(Some(v)));
    if b.is_some() || fp.is_some() {
        let mut params = match out.get("params") {
            Some(J::Object(p)) => p.clone(),
            _ => Map::new(),
        };
        let fp_obj = fp.and_then(J::as_object);
        let b_obj = b.as_ref().and_then(J::as_object);
        let width = if fp_obj.is_some() { fp_obj.and_then(|o| o.get("w")).cloned() } else { b_obj.and_then(|o| o.get("w")).cloned() };
        let depth = if fp_obj.is_some() { fp_obj.and_then(|o| o.get("d")).cloned() } else { b_obj.and_then(|o| o.get("d")).cloned() };
        if let Some(w) = width {
            params.insert("width".into(), w);
        }
        if let Some(d) = depth {
            params.insert("depth".into(), d);
        }
        if let Some(h) = b_obj.and_then(|o| o.get("h")) {
            params.insert("height".into(), h.clone());
        }
        out.insert("params".into(), J::Object(params));
    }
    J::Object(out)
}

/// `bodyBox(body)`: the box a body fills — a box body itself, a mesh body's extent; `None` without a body.
pub fn body_box(body: Option<&J>) -> Option<J> {
    let body = body.filter(|b| truthy(Some(b)))?;
    let o = body.as_object()?;
    match o.get("type").and_then(J::as_str) {
        Some("box") => {
            let mut out = Map::new();
            for k in ["x", "y", "z", "w", "d", "h"] {
                if let Some(v) = o.get(k) {
                    out.insert(k.into(), v.clone());
                }
            }
            Some(J::Object(out))
        }
        Some("mesh") => {
            let p = o.get("positions").and_then(J::as_array)?;
            if p.len() < 3 {
                return None;
            }
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            let mut i = 0usize;
            while i.saturating_add(2) < p.len() {
                for k in 0..3 {
                    let x = to_number(p.get(i.saturating_add(k)));
                    if x < lo[k] {
                        lo[k] = x;
                    }
                    if x > hi[k] {
                        hi[k] = x;
                    }
                }
                i = i.saturating_add(3);
            }
            let vals = [
                ("x", r4(lo[0])),
                ("y", r4(lo[1])),
                ("z", r4(lo[2])),
                ("w", r4(hi[0] - lo[0])),
                ("d", r4(hi[1] - lo[1])),
                ("h", r4(hi[2] - lo[2])),
            ];
            let mut out = Map::new();
            for (k, v) in vals {
                out.insert(k.into(), if v.is_finite() { n(v) } else { J::Null });
            }
            Some(J::Object(out))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------------------- type catalog

/// `csvRows(text)`: RFC 4180 rows; a row whose cells are all empty is dropped (whitespace cells are kept, as in the JS).
fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut q = false;
    let cs: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < cs.len() {
        let ch = cs.get(i).copied().unwrap_or('\0');
        let next = cs.get(i.saturating_add(1)).copied();
        if q {
            if ch == '"' {
                if next == Some('"') {
                    cell.push('"');
                    i = i.saturating_add(1);
                } else {
                    q = false;
                }
            } else {
                cell.push(ch);
            }
        } else if ch == '"' {
            q = true;
        } else if ch == ',' {
            row.push(std::mem::take(&mut cell));
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && next == Some('\n') {
                i = i.saturating_add(1);
            }
            row.push(std::mem::take(&mut cell));
            if row.iter().any(|c| !c.is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            cell.push(ch);
        }
        i = i.saturating_add(1);
    }
    row.push(cell);
    if row.iter().any(|c| !c.is_empty()) {
        rows.push(row);
    }
    rows
}

/// `/^-?\d+(\.\d+)?$/`
fn plain_decimal(v: &str) -> bool {
    let b = v.as_bytes();
    let mut i = 0usize;
    if b.first() == Some(&b'-') {
        i = 1;
    }
    let start = i;
    while i < b.len() && b.get(i).is_some_and(u8::is_ascii_digit) {
        i = i.saturating_add(1);
    }
    if i == start {
        return false;
    }
    if i < b.len() {
        if b.get(i) != Some(&b'.') {
            return false;
        }
        i = i.saturating_add(1);
        let frac = i;
        while i < b.len() && b.get(i).is_some_and(u8::is_ascii_digit) {
            i = i.saturating_add(1);
        }
        if i == frac {
            return false;
        }
    }
    i == b.len()
}

/// `parseTypeCatalog(text)`: a Revit type catalog CSV (a header `Name##Other##,Width##Length##inches,…` and one row
/// per type) → `[{ name, params: [{ name, value }] }]`, a length value with its unit appended when the cell is a
/// plain decimal. At most 500 types.
pub fn parse_type_catalog(text: &str) -> Vec<J> {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rows = csv_rows(t);
    if rows.len() < 2 {
        return Vec::new();
    }
    let Some(head) = rows.first() else { return Vec::new() };
    if !head.iter().skip(1).any(|c| c.contains("##")) {
        return Vec::new();
    }
    let unit_key = |u: &str| -> &'static str {
        let k = u.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("_");
        match k.as_str() {
            "millimeters" => "mm",
            "centimeters" => "cm",
            "meters" => "m",
            "inches" => "in",
            "feet" => "ft",
            "decimal_inches" => "in",
            "decimal_feet" => "ft",
            _ => "",
        }
    };
    let cols: Vec<(String, String, &'static str)> = head
        .iter()
        .skip(1)
        .map(|c| {
            let parts: Vec<&str> = c.split("##").collect();
            let name = trim(parts.first().copied().unwrap_or("")).to_string();
            let kind = trim(parts.get(1).copied().unwrap_or("")).to_lowercase();
            let unit = unit_key(parts.get(2).copied().unwrap_or(""));
            (name, kind, unit)
        })
        .collect();
    let mut out: Vec<J> = Vec::new();
    for r in rows.iter().skip(1) {
        let name = trim(r.first().map(String::as_str).unwrap_or("")).to_string();
        if name.is_empty() {
            continue;
        }
        let mut params: Vec<J> = Vec::new();
        for (i, (cname, kind, unit)) in cols.iter().enumerate() {
            let v = trim(r.get(i.saturating_add(1)).map(String::as_str).unwrap_or("")).to_string();
            if cname.is_empty() || v.is_empty() {
                continue;
            }
            let value = if kind == "length" && !unit.is_empty() && plain_decimal(&v) { format!("{v} {unit}") } else { v };
            let mut p = Map::new();
            p.insert("name".into(), s(cname));
            p.insert("value".into(), s(&value));
            params.push(J::Object(p));
        }
        let mut row = Map::new();
        row.insert("name".into(), s(&name));
        row.insert("params".into(), J::Array(params));
        out.push(J::Object(row));
        if out.len() >= 500 {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------- preview

/// `layerLinetype(name)`: the linetype of a plan layer by its name (`clear`, `hidden`, `center`, `thin` or the
/// object line `""`).
pub fn layer_linetype(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if n.contains("clear") || n.contains("swing") || n.contains("service") {
        "clear"
    } else if n.contains("hidden") || n.contains("dashed") || n.contains("above") || n.contains("below") {
        "hidden"
    } else if n.contains("center") || n.contains("centre") {
        "center"
    } else if n.contains("detail") || n.contains("thin") || n.contains("fine") {
        "thin"
    } else {
        ""
    }
}

/// `layerLinetype(e.layer)` of a plan entity (`e.layer` absent or falsy reads as "").
fn layer_of(e: &Map<String, J>) -> &'static str {
    let raw = match e.get("layer") {
        Some(v) if truthy(Some(v)) => js_string(Some(v)),
        _ => String::new(),
    };
    layer_linetype(&raw)
}

/// `lengthLabel(mm, inches)`: `72"`, `25½"` for whole / eighth inches, else mm (`762`).
pub fn length_label(mm: f64, inches: bool) -> String {
    if !inches {
        return num_str(m::round(mm));
    }
    let e = m::round(mm / 25.4 * 8.0);
    let whole = (e / 8.0).floor();
    let fracs = ["", "⅛", "¼", "⅜", "½", "⅝", "¾", "⅞"];
    let idx = (e % 8.0) as i64;
    let frac = if (0..8).contains(&idx) { fracs.get(idx as usize).copied().unwrap_or("") } else { "" };
    let prefix = if whole > 0.0 || frac.is_empty() { num_str(whole) } else { String::new() };
    format!("{prefix}{frac}\"")
}

/// `isEighths(mm)`: a length that is a whole number of eighths of an inch within 0.05 mm.
fn is_eighths(mm: f64) -> bool {
    if !(mm > 0.0) {
        return false;
    }
    let x = mm / 25.4 * 8.0;
    (x - m::round(x)).abs() * 25.4 / 8.0 < 0.05
}

/// Where an item's own millimetres fall in the preview tile (`previewMap`'s `toPx` / `toMm`).
#[derive(Clone, Debug)]
struct LastMap {
    s: f64,
    ox: f64,
    oy: f64,
    min_x: f64,
    max_y: f64,
}

/// `previewMap(item)`: the preview SVG and the mapping of the item's millimetres to the tile. For a `data` item the
/// tile is its card and the mapping is the identity on (0, 0) (`to_px` / `to_mm` answer `[0, 0]`); `w` / `h` are the
/// tile size when there is a mapping.
#[derive(Clone, Debug)]
pub struct PreviewMap {
    pub svg: String,
    pub w: Option<f64>,
    pub h: Option<f64>,
    map: Option<LastMap>,
}

impl PreviewMap {
    /// `toPx(x, y)`: millimetres → tile pixels.
    pub fn to_px(&self, x: f64, y: f64) -> [f64; 2] {
        match &self.map {
            Some(m) => [m.ox + (x - m.min_x) * m.s, m.oy + (m.max_y - y) * m.s],
            None => [0.0, 0.0],
        }
    }
    /// `toMm(px, py)`: tile pixels → millimetres.
    pub fn to_mm(&self, px: f64, py: f64) -> [f64; 2] {
        match &self.map {
            Some(m) => [m.min_x + (px - m.ox) / m.s, m.max_y - (py - m.oy) / m.s],
            None => [0.0, 0.0],
        }
    }
}

struct Prim<'a> {
    e: &'a Map<String, J>,
    style: &'static str,
    bb: [f64; 4],
    idx: usize,
}

fn union(a: Option<[f64; 4]>, b: Option<[f64; 4]>) -> Option<[f64; 4]> {
    match (a, b) {
        (Some(a), Some(b)) => Some([m::min(a[0], b[0]), m::min(a[1], b[1]), m::max(a[2], b[2]), m::max(a[3], b[3])]),
        (a, b) => a.or(b),
    }
}

/// `previewSvg(item)`: the plan as a standalone 480×360 SVG tile.
pub fn preview_svg(item: &J) -> String {
    preview_svg_map(item).0
}

fn preview_svg_map(item: &J) -> (String, Option<LastMap>) {
    if item.get("kind").and_then(J::as_str) == Some("data") {
        return (data_card_svg(item), None);
    }
    const TW: f64 = 480.0;
    const TH: f64 = 360.0;
    const MARGIN: f64 = 46.0;
    const INK: &str = "#17202B";
    let plan = item.get("plan").and_then(J::as_object);
    let ents: Vec<&Map<String, J>> = plan
        .and_then(|p| p.get("entities"))
        .and_then(J::as_array)
        .map(|a| a.iter().filter_map(J::as_object).filter(|e| e.get("type").and_then(J::as_str) != Some("text")).collect())
        .unwrap_or_default();
    let body = item.get("body").and_then(J::as_object).filter(|b| b.get("type").and_then(J::as_str) == Some("box"));
    let foot: Option<[f64; 4]> = body.map(|b| {
        let (x, y, w, d) = (num_of(Some(b), "x"), num_of(Some(b), "y"), num_of(Some(b), "w"), num_of(Some(b), "d"));
        [x, y, x + w, y + d]
    });
    let mut prims: Vec<Prim> = Vec::new();
    for (idx, e) in ents.iter().enumerate() {
        let pts: Vec<[f64; 2]> = entity_points(e).into_iter().filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
        if pts.is_empty() {
            continue;
        }
        let bb = [
            m::min_of(pts.iter().map(|p| p[0])),
            m::min_of(pts.iter().map(|p| p[1])),
            m::max_of(pts.iter().map(|p| p[0])),
            m::max_of(pts.iter().map(|p| p[1])),
        ];
        prims.push(Prim { e, style: layer_of(e), bb, idx });
    }
    let mut pb: Option<[f64; 4]> = None;
    for p in &prims {
        pb = union(pb, Some(p.bb));
    }
    let bb = union(pb, foot).unwrap_or([-50.0, -50.0, 50.0, 50.0]);
    let mut ref_prim: Option<[f64; 4]> = None;
    for p in &prims {
        if p.style != "clear" && p.style != "center" {
            ref_prim = union(ref_prim, Some(p.bb));
        }
    }
    let ref_bb = foot.or(ref_prim).unwrap_or(bb);
    let tol = m::max(1.0, 0.006 * m::max(ref_bb[2] - ref_bb[0], ref_bb[3] - ref_bb[1]));
    let closed = |e: &Map<String, J>| -> bool {
        match e.get("type").and_then(J::as_str) {
            Some("poly") => truthy(e.get("closed")),
            Some("circle") => true,
            Some("ellipse") => {
                let d = num_of(Some(e), "t1") - num_of(Some(e), "t0");
                d % 360.0 == 0.0
            }
            _ => false,
        }
    };
    let outline_idx: Option<usize> = prims
        .iter()
        .position(|p| closed(p.e) && matches!(p.style, "" | "hidden" | "thin") && (0..4).all(|i| (p.bb[i] - ref_bb[i]).abs() <= tol));
    let w = m::max(bb[2] - bb[0], 1e-6);
    let h = m::max(bb[3] - bb[1], 1e-6);
    let sc = m::min((TW - 2.0 * MARGIN) / w, (TH - 2.0 * MARGIN) / h);
    let ox = (TW - w * sc) / 2.0;
    let oy = (TH - h * sc) / 2.0;
    let fnum = |v: f64| m::round(v * 10.0) / 10.0;
    let f = |v: f64| num_str(fnum(v));
    let xnum = |x: f64| fnum(ox + (x - bb[0]) * sc);
    let ynum = |y: f64| fnum(oy + (bb[3] - y) * sc);
    let path_of = |pts: &[[f64; 2]], close: bool| -> String {
        let mut out = String::from("M");
        for (i, [x, y]) in pts.iter().enumerate() {
            if i > 0 {
                out.push('L');
            }
            out.push_str(&num_str(xnum(*x)));
            out.push(',');
            out.push_str(&num_str(ynum(*y)));
        }
        if close {
            out.push('Z');
        }
        out
    };
    let d_of = |e: &Map<String, J>| -> String {
        match e.get("type").and_then(J::as_str) {
            Some("line") => format!(
                "M{},{}L{},{}",
                num_str(xnum(num_of(Some(e), "x1"))),
                num_str(ynum(num_of(Some(e), "y1"))),
                num_str(xnum(num_of(Some(e), "x2"))),
                num_str(ynum(num_of(Some(e), "y2")))
            ),
            Some("arc") => path_of(
                &arc_sample(num_of(Some(e), "x"), num_of(Some(e), "y"), num_of(Some(e), "r"), num_of(Some(e), "a0"), num_of(Some(e), "a1")),
                false,
            ),
            Some("poly") => {
                let cl = truthy(e.get("closed"));
                path_of(&poly_points(&pts3(e.get("pts")), cl), cl)
            }
            Some("ellipse") => path_of(
                &ellipse_sample(
                    num_of(Some(e), "cx"),
                    num_of(Some(e), "cy"),
                    num_of(Some(e), "mx"),
                    num_of(Some(e), "my"),
                    num_of(Some(e), "ratio"),
                    num_of(Some(e), "t0"),
                    num_of(Some(e), "t1"),
                ),
                false,
            ),
            Some("hatch") => {
                let mut out = String::new();
                if let Some(J::Array(ls)) = e.get("loops") {
                    for lp in ls {
                        let pts: Vec<[f64; 2]> = lp
                            .as_array()
                            .map(|a| a.chunks(2).map(|c| [to_number(c.first()), to_number(c.get(1))]).collect())
                            .unwrap_or_default();
                        out.push_str(&path_of(&pts, true));
                    }
                }
                out
            }
            _ => String::new(),
        }
    };
    let cls = |p: &Prim| -> &'static str {
        let is_o = outline_idx == Some(p.idx);
        match p.style {
            "clear" => "cr",
            "hidden" => {
                if is_o {
                    "hdk"
                } else {
                    "hd"
                }
            }
            "center" => "cl",
            "thin" => "t",
            _ => {
                if is_o {
                    "k"
                } else {
                    "m"
                }
            }
        }
    };
    let order = |style: &str| -> i32 {
        match style {
            "clear" => 0,
            "center" => 1,
            "hidden" => 2,
            "thin" => 3,
            "" => 4,
            _ => 0,
        }
    };
    let mut sorted: Vec<usize> = (0..prims.len()).collect();
    sorted.sort_by(|&a, &b| {
        let ra = if outline_idx == Some(a) { 9 } else { order(prims.get(a).map(|p| p.style).unwrap_or("")) };
        let rb = if outline_idx == Some(b) { 9 } else { order(prims.get(b).map(|p| p.style).unwrap_or("")) };
        ra.cmp(&rb).then(a.cmp(&b))
    });
    let mut parts: Vec<String> = Vec::new();
    if let Some(oi) = outline_idx.filter(|&i| prims.get(i).is_some_and(|p| p.style != "hidden")) {
        if let Some(p) = prims.get(oi) {
            if p.e.get("type").and_then(J::as_str) == Some("circle") {
                parts.push(format!(
                    "<circle class=\"fl\" cx=\"{}\" cy=\"{}\" r=\"{}\"/>",
                    num_str(xnum(num_of(Some(p.e), "x"))),
                    num_str(ynum(num_of(Some(p.e), "y"))),
                    f(num_of(Some(p.e), "r") * sc)
                ));
            } else {
                parts.push(format!("<path class=\"fl\" d=\"{}\"/>", d_of(p.e)));
            }
        }
    } else if outline_idx.is_none()
        && let Some(ft) = foot
    {
        let rect = [[ft[0], ft[1]], [ft[2], ft[1]], [ft[2], ft[3]], [ft[0], ft[3]]];
        parts.push(format!("<path class=\"fl\" d=\"{}\"/>", path_of(&rect, true)));
    }
    for &i in &sorted {
        let Some(p) = prims.get(i) else { continue };
        let e = p.e;
        match e.get("type").and_then(J::as_str) {
            Some("circle") => {
                let r = m::max(0.3, num_of(Some(e), "r") * sc);
                parts.push(format!(
                    "<circle class=\"{}\" cx=\"{}\" cy=\"{}\" r=\"{}\"/>",
                    cls(p),
                    num_str(xnum(num_of(Some(e), "x"))),
                    num_str(ynum(num_of(Some(e), "y"))),
                    f(r)
                ));
            }
            Some("point") => parts.push(format!(
                "<circle class=\"f\" cx=\"{}\" cy=\"{}\" r=\"1.5\"/>",
                num_str(xnum(num_of(Some(e), "x"))),
                num_str(ynum(num_of(Some(e), "y")))
            )),
            Some("hatch") => parts.push(format!("<path class=\"f\" fill-opacity=\".25\" d=\"{}\"/>", d_of(e))),
            _ => parts.push(format!("<path class=\"{}\" d=\"{}\"/>", cls(p), d_of(e))),
        }
    }
    if let Some(ents_all) = plan.and_then(|p| p.get("entities")).and_then(J::as_array) {
        for ev in ents_all {
            let Some(e) = ev.as_object() else { continue };
            if e.get("type").and_then(J::as_str) != Some("text") {
                continue;
            }
            let (x, y) = (num_of(Some(e), "x"), num_of(Some(e), "y"));
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let hh = if truthy(e.get("h")) { to_number(e.get("h")) } else { 0.0 };
            let fs = m::max(6.0, m::min(11.0, hh * sc));
            let mut t = format!("<text x=\"{}\" y=\"{}\" font-size=\"{}\"", num_str(xnum(x)), num_str(ynum(y)), f(fs));
            if truthy(e.get("rot")) {
                let rot = to_number(e.get("rot"));
                t.push_str(&format!(" transform=\"rotate({} {} {})\"", f(-rot), num_str(xnum(x)), num_str(ynum(y))));
            }
            let value = slice16(&js_string(e.get("value")), 120);
            t.push('>');
            t.push_str(&esc_xml(&value));
            t.push_str("</text>");
            parts.push(t);
        }
    }
    let r_dim = foot.or(outline_idx.and_then(|i| prims.get(i).map(|p| p.bb))).or(pb);
    if let Some(rd) = r_dim
        && rd[2] > rd[0]
        && rd[3] > rd[1]
    {
        let inch = is_eighths(rd[2] - rd[0]) && is_eighths(rd[3] - rd[1]);
        let l = xnum(rd[0]);
        let r = xnum(rd[2]);
        let t = ynum(rd[3]);
        let b = ynum(rd[1]);
        let dy = oy - 18.0;
        let dx = ox + w * sc + 20.0;
        parts.push(format!(
            "<path class=\"t\" d=\"M{},{}V{}M{},{}V{}M{},{}H{}M{},{}H{}M{},{}H{}M{},{}V{}\"/>",
            f(l),
            f(t - 3.0),
            f(dy - 4.0),
            f(r),
            f(t - 3.0),
            f(dy - 4.0),
            f(l - 4.0),
            f(dy),
            f(r + 4.0),
            f(r + 3.0),
            f(t),
            f(dx + 4.0),
            f(r + 3.0),
            f(b),
            f(dx + 4.0),
            f(dx),
            f(t - 4.0),
            f(b + 4.0)
        ));
        parts.push(format!(
            "<path class=\"tk\" d=\"M{},{}l6,-6M{},{}l6,-6M{},{}l6,-6M{},{}l6,-6\"/>",
            f(l - 3.0),
            f(dy + 3.0),
            f(r - 3.0),
            f(dy + 3.0),
            f(dx - 3.0),
            f(t + 3.0),
            f(dx - 3.0),
            f(b + 3.0)
        ));
        parts.push(format!(
            "<text text-anchor=\"middle\" x=\"{}\" y=\"{}\">{}</text>",
            f((l + r) / 2.0),
            f(dy - 5.0),
            esc_xml(&length_label(rd[2] - rd[0], inch))
        ));
        parts.push(format!(
            "<text text-anchor=\"middle\" transform=\"translate({} {}) rotate(-90)\">{}</text>",
            f(dx + 13.0),
            f((t + b) / 2.0),
            esc_xml(&format!("{}{}", length_label(rd[3] - rd[1], inch), if inch { "" } else { " mm" }))
        ));
        let fy = oy + h * sc + 8.0;
        let fx = (l + r) / 2.0;
        parts.push(format!("<path class=\"f\" d=\"M{},{}H{}L{},{}Z\"/>", f(fx - 4.0), f(fy + 7.0), f(fx + 4.0), f(fx), f(fy)));
        parts.push(format!("<text text-anchor=\"middle\" x=\"{}\" y=\"{}\">Front</text>", f(fx), f(fy + 19.0)));
    }
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 480 360\" width=\"480\" height=\"360\">\
         <style>path,circle{{vector-effect:non-scaling-stroke}}.k,.m,.t,.hd,.hdk,.cl,.cr,.tk{{fill:none;stroke:{INK};stroke-linecap:butt;stroke-linejoin:miter}}\
         .k{{stroke-width:1.5}}.m{{stroke-width:1}}.t,.tk{{stroke-width:.6}}.hd{{stroke-width:.6;stroke-dasharray:4 2.5}}.hdk{{stroke-width:1.2;stroke-dasharray:6 3}}\
         .cl{{stroke-width:.6;stroke-dasharray:12 3 2 3}}.cr{{stroke-width:.6;stroke-dasharray:2 2.5;stroke-opacity:.65}}.fl{{fill:{INK};fill-opacity:.06;stroke:none}}\
         .f{{fill:{INK};stroke:none}}text{{fill:{INK};font-family:Helvetica,Arial,sans-serif;font-size:11px;font-weight:600;font-variant-numeric:tabular-nums}}</style>\
         <rect width=\"480\" height=\"360\" fill=\"#fff\"/>{}</svg>",
        parts.concat()
    );
    let map = LastMap { s: sc, ox, oy, min_x: bb[0], max_y: bb[3] };
    (svg, Some(map))
}

/// `previewMap(item)`: the preview and the mapping of the item's millimetres to it.
pub fn preview_map(item: &J) -> PreviewMap {
    let (svg, map) = preview_svg_map(item);
    if item.get("kind").and_then(J::as_str) == Some("data") || map.is_none() {
        PreviewMap { svg, w: None, h: None, map: None }
    } else {
        PreviewMap { svg, w: Some(480.0), h: Some(360.0), map }
    }
}

/// The card a "Your data" item shows instead of a drawing (`dataCardSvg`): its format and the title of the source
/// document, text only.
fn data_card_svg(item: &J) -> String {
    let d = item.get("data").and_then(J::as_object);
    let src = d.and_then(|o| o.get("source")).and_then(J::as_object);
    let cut = |v: Option<&J>, n: usize| -> String {
        let t0 = if truthy(v) { js_string(v) } else { String::new() };
        let a: Vec<char> = t0.chars().collect();
        if a.len() > n {
            let mut t: String = a.iter().take(n.saturating_sub(1)).collect();
            t.push('…');
            t
        } else {
            t0
        }
    };
    let lines: Vec<(String, i32, i32)> = vec![
        (msg("libitem.d.your_data", &[]), 22, 700),
        (cut(d.and_then(|o| o.get("format")), 40), 18, 600),
        (cut(src.and_then(|o| o.get("title")), 44), 15, 400),
        (cut(src.and_then(|o| o.get("edition")), 44), 13, 400),
    ]
    .into_iter()
    .filter(|(t, _, _)| !t.is_empty())
    .collect();
    let mut y = 120;
    let mut text = String::new();
    for (t, sz, wgt) in lines {
        text.push_str(&format!("<text x=\"46\" y=\"{y}\" font-size=\"{sz}\" font-weight=\"{wgt}\">{}</text>", esc_xml(&t)));
        y += sz + 16;
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 480 360\" width=\"480\" height=\"360\" font-family=\"sans-serif\" fill=\"#17202B\">\
         <rect x=\"30\" y=\"30\" width=\"420\" height=\"300\" fill=\"none\" stroke=\"#17202B\" stroke-width=\"2\"/>{text}</svg>"
    )
}

// ---------------------------------------------------------------------------------------------------------- languages

/// The most languages one item may carry (`I18N_LIMITS.locales`).
pub const I18N_MAX: usize = 40;

/// `localeChain(locale)`: the tags to try for a locale, most specific first (`'zh-Hant-TW'` → `['zh-Hant-TW',
/// 'zh-Hant', 'zh']`).
pub fn locale_chain(locale: &str) -> Vec<String> {
    let parts: Vec<&str> = locale.split('-').filter(|p| !p.is_empty()).collect();
    (1..=parts.len()).rev().map(|n: usize| parts.iter().take(n).copied().collect::<Vec<_>>().join("-")).collect()
}

/// `localized(item, locale)`: an item's words in a language, each falling back on its own: the exact tag, then the
/// shorter ones, then the item's own text. `label(key, fallback)` reads one translated parameter label.
#[derive(Clone, Debug)]
pub struct Localized<'a> {
    /// The tag that answered (`None` when no entry of `item.i18n` matched).
    pub locale: Option<String>,
    /// The name (translated, else the item's own, else `""`).
    pub name: J,
    /// The description (translated, else the item's own, else `""`).
    pub description: J,
    /// The `type` word (the item's own `type` field is not read, as in the JS): `null` when none translated it.
    pub type_: J,
    /// Whether any of the three was translated.
    pub translated: bool,
    i18n: Option<&'a Map<String, J>>,
    chain: Vec<String>,
}

impl Localized<'_> {
    /// `label(key, fallback)`: the translated parameter label, else `fallback`.
    pub fn label(&self, key: &str, fallback: &str) -> String {
        for t in &self.chain {
            if let Some(J::String(v)) = self
                .i18n
                .and_then(|o| o.get(t))
                .and_then(J::as_object)
                .and_then(|o| o.get("params"))
                .and_then(J::as_object)
                .and_then(|o| o.get(key))
                && !trim(v).is_empty()
            {
                return v.clone();
            }
        }
        fallback.to_string()
    }
    /// The JSON shape `{ locale, name, description, type, translated }` (`localized` without its `label` function).
    pub fn to_json(&self) -> J {
        let mut o = Map::new();
        o.insert(
            "locale".into(),
            match &self.locale {
                Some(t) => s(t),
                None => J::Null,
            },
        );
        o.insert("name".into(), self.name.clone());
        o.insert("description".into(), self.description.clone());
        o.insert("type".into(), self.type_.clone());
        o.insert("translated".into(), J::Bool(self.translated));
        J::Object(o)
    }
}

/// `localized(item, locale)`.
pub fn localized<'a>(item: &'a J, locale: &str) -> Localized<'a> {
    let i18n = item.get("i18n").and_then(J::as_object);
    let chain: Vec<String> =
        locale_chain(locale).into_iter().filter(|t| i18n.and_then(|o| o.get(t)).is_some_and(|v| v.is_object())).collect();
    let pick = |k: &str| -> Option<J> {
        for t in &chain {
            if let Some(J::String(v)) = i18n.and_then(|o| o.get(t)).and_then(|o| o.get(k))
                && !trim(v).is_empty()
            {
                return Some(J::String(v.clone()));
            }
        }
        None
    };
    let n_tr = pick("name");
    let d_tr = pick("description");
    let t_tr = pick("type");
    let translated = n_tr.is_some() || d_tr.is_some() || t_tr.is_some();
    let fallback = |k: &str| -> J {
        match item.get(k) {
            Some(v) if !v.is_null() => v.clone(),
            _ => s(""),
        }
    };
    Localized {
        locale: chain.first().cloned(),
        name: n_tr.unwrap_or_else(|| fallback("name")),
        description: d_tr.unwrap_or_else(|| fallback("description")),
        type_: t_tr.unwrap_or(J::Null),
        translated,
        i18n,
        chain,
    }
}

/// `localizedItem(item, locale)`: the item with its name and description in that language where it has them; the
/// same item when nothing is translated.
pub fn localized_item(item: &J, locale: &str) -> J {
    let l = localized(item, locale);
    if !l.translated {
        return item.clone();
    }
    let mut out = match item {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    out.insert("name".into(), l.name);
    out.insert("description".into(), l.description);
    J::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn oracle() -> J {
        serde_json::from_str(include_str!("../libitem_view_oracle.json")).unwrap_or(J::Null)
    }
    fn num(v: &J) -> f64 {
        v.as_f64().unwrap_or(f64::NAN)
    }
    fn approx(a: &J, b: f64, what: &str) {
        let x = num(a);
        assert!((x - b).abs() <= 1e-9, "{what}: got {x}, want {b}");
    }

    #[test]
    fn variants_ports_and_item_as_variant_match_the_js_oracle() {
        let o = oracle();
        for c in o["variants"].as_array().unwrap_or(&Vec::new()) {
            let it = &c["item"];
            assert_eq!(J::Array(variant_list(it)), c["list"], "variantList {}", c["label"]);
            assert_eq!(variant_of(it, None).cloned().unwrap_or(J::Null), c["ofNull"], "variantOf(null) {}", c["label"]);
            assert_eq!(variant_of(it, Some("l")).cloned().unwrap_or(J::Null), c["ofL"], "variantOf(l) {}", c["label"]);
            assert_eq!(variant_of(it, Some("s")).cloned().unwrap_or(J::Null), c["ofS"], "variantOf(s) {}", c["label"]);
            assert_eq!(variant_of(it, Some("zzz")).cloned().unwrap_or(J::Null), c["ofUnknown"], "variantOf(unknown) {}", c["label"]);
            let first = it
                .get("variants")
                .and_then(|v| v.get("rows"))
                .and_then(J::as_array)
                .and_then(|r| r.first())
                .and_then(|r| r.get("id"))
                .and_then(J::as_str);
            assert_eq!(variant_of(it, first).cloned().unwrap_or(J::Null), c["ofFirst"], "variantOf(first) {}", c["label"]);
        }
        for c in o["portsOf"].as_array().unwrap_or(&Vec::new()) {
            let id = c["id"].as_str();
            assert_eq!(J::Array(ports_of(&c["item"], id)), c["out"], "portsOf {}", c["label"]);
        }
        for c in o["itemAsVariant"].as_array().unwrap_or(&Vec::new()) {
            let named = c["named"].as_bool().unwrap_or(false);
            assert_eq!(item_as_variant(&c["item"], c["id"].as_str(), named), c["out"], "itemAsVariant {}", c["label"]);
        }
        for c in o["bodyBox"].as_array().unwrap_or(&Vec::new()) {
            let out = body_box(Some(&c["body"]));
            assert_eq!(out.unwrap_or(J::Null), c["out"], "bodyBox {}", c["label"]);
        }
    }

    #[test]
    fn type_catalog_layer_and_length_labels_match_the_js_oracle() {
        let o = oracle();
        for c in o["parseTypeCatalog"].as_array().unwrap_or(&Vec::new()) {
            let text = c["text"].as_str().unwrap_or("");
            assert_eq!(J::Array(parse_type_catalog(text)), c["out"], "parseTypeCatalog {}", c["label"]);
        }
        for c in o["layerLinetype"].as_array().unwrap_or(&Vec::new()) {
            let name = c["name"].as_str().unwrap_or("");
            assert_eq!(s(layer_linetype(name)), c["out"], "layerLinetype {:?}", c["name"]);
        }
        for c in o["lengthLabel"].as_array().unwrap_or(&Vec::new()) {
            let out = length_label(num(&c["mm"]), c["inches"].as_bool().unwrap_or(false));
            assert_eq!(s(&out), c["out"], "lengthLabel {} {}", c["mm"], c["inches"]);
        }
    }

    #[test]
    fn preview_svg_and_map_match_the_js_oracle() {
        let o = oracle();
        for c in o["previewSvg"].as_array().unwrap_or(&Vec::new()) {
            assert_eq!(preview_svg(&c["item"]), c["out"].as_str().unwrap_or(""), "previewSvg {}", c["label"]);
        }
        for c in o["previewMap"].as_array().unwrap_or(&Vec::new()) {
            let m = preview_map(&c["item"]);
            assert_eq!(m.svg, preview_svg(&c["item"]), "previewMap svg {}", c["label"]);
            let (w, h) = (c["w"].clone(), c["h"].clone());
            assert_eq!(m.w.map_or(J::Null, n), w, "previewMap w {}", c["label"]);
            assert_eq!(m.h.map_or(J::Null, n), h, "previewMap h {}", c["label"]);
            let px = [[0.0, 0.0], [100.0, 50.0], [240.0, 180.0], [479.0, 359.0]];
            for (i, p) in c["toPx"].as_array().unwrap_or(&Vec::new()).iter().enumerate() {
                let q = m.to_px(px[i][0], px[i][1]);
                approx(&p[0], q[0], "toPx x");
                approx(&p[1], q[1], "toPx y");
            }
            let mm = [[0.0, 0.0], [240.0, 180.0], [479.0, 359.0], [15.0, 42.0]];
            for (i, p) in c["toMm"].as_array().unwrap_or(&Vec::new()).iter().enumerate() {
                let q = m.to_mm(mm[i][0], mm[i][1]);
                approx(&p[0], q[0], "toMm x");
                approx(&p[1], q[1], "toMm y");
            }
        }
    }

    #[test]
    fn localization_matches_the_js_oracle() {
        let o = oracle();
        for c in o["localeChain"].as_array().unwrap_or(&Vec::new()) {
            let loc = c["locale"].as_str().unwrap_or("");
            assert_eq!(J::Array(locale_chain(loc).into_iter().map(|t| s(&t)).collect()), c["out"], "localeChain {:?}", c["locale"]);
        }
        for c in o["localized"].as_array().unwrap_or(&Vec::new()) {
            let loc = c["locale"].as_str().unwrap_or("");
            let l = localized(&c["item"], loc);
            assert_eq!(l.to_json(), c["out"], "localized {}", c["locale"]);
            for lab in c["labels"].as_array().unwrap_or(&Vec::new()) {
                let got = l.label(lab["key"].as_str().unwrap_or(""), lab["fallback"].as_str().unwrap_or(""));
                assert_eq!(s(&got), lab["out"], "label {} {}", c["locale"], lab["key"]);
            }
        }
        for c in o["localizedItem"].as_array().unwrap_or(&Vec::new()) {
            let loc = c["locale"].as_str().unwrap_or("");
            assert_eq!(localized_item(&c["item"], loc), c["out"], "localizedItem {}", c["locale"]);
        }
    }

    #[test]
    fn hostile_input_does_not_panic() {
        let bad = json!({
            "variants": { "rows": [null, 5, "x", { "id": 7, "values": "str" }], "columns": "no" },
            "i18n": ["de"], "plan": { "entities": ["x", 5, { "type": "poly", "pts": "no" }, { "type": "hatch", "loops": [5, null] },
                { "type": "ellipse", "t0": "a" }, { "type": "circle", "x": "NaN" }, { "type": "text", "x": 1, "y": 2, "value": null }] },
            "body": { "type": "mesh", "positions": ["a", null, true, [], {}, 12.5] },
        });
        let _ = variant_list(&bad);
        let _ = variant_of(&bad, Some("x"));
        let _ = ports_of(&bad, Some("x"));
        let _ = item_as_variant(&bad, None, true);
        let _ = body_box(Some(&bad["body"]));
        let _ = parse_type_catalog("\"unterminated,,\r\n");
        let _ = preview_svg(&bad);
        let _ = preview_map(&bad);
        let _ = localized(&bad, "de");
        let _ = localized_item(&bad, "de");
        let _ = preview_svg(&J::Null);
        let _ = body_box(None);
    }
}

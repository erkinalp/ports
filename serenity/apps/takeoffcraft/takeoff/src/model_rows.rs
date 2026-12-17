//! `modeltakeoff/rows.js` — a read model (`read.js`) as takeoff rows, and the rows as a quantities file (0.11 MT.1). DOM-free.
//!
//!   group_rows(model, by) → [row] · quantity_items(rows, t, units, pick) · quantities_file(rows, t, units, pick, project, app, made)
//!   size_text(size, units) · group_label(row, t) · row_label(row, t, units) · rows_csv(rows, t, units)
//!   openings_schedule(model) · openings_csv(list, t, units) · compare(existing, file)
//!   GROUPS, KIND_UNITS, MAX_ITEMS, BY
//!
//! by: 'class' one row per category · 'type' per category and type (the default) · 'level' per category, type and level ·
//! 'material' per category and material (a layered wall/floor/roof gives each layer's material its own row: the area is the
//! element's own face, the volume is that area times the layer's thickness) · 'layer' the same, the layer's thickness part of
//! the row ("Gypsum board, 12.5 mm") · 'size' per category and type, a door or window also per width and height.
//! row = { id, ids: [element ids], group, other, cls: [..IFC classes in it], type, storey, size ({ w, h } m or null),
//!         layer (thickness m or 0), count, boxes, open, kinds: ['length', 'side', 'volume'],
//!         q: { <kind>: { sum (SI), counted, file, shape, rough, layered } } }
//! The callback `t(key, vars)` is the app's words function (outside this module, as in the JS).

use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

pub const MAX_ITEMS: f64 = 500.0;

/// Category → what it is measured in. The first class pattern that matches wins; 'other' takes the rest (count only).
pub const GROUPS: [(&str, &[&str], &[&str]); 12] = [
    ("wall", &["IfcWall", "IfcCurtainWall"], &["length", "side", "volume"]),
    ("roof", &["IfcRoof"], &["plan", "slope", "volume"]),
    ("floor", &["IfcSlab", "IfcCovering", "IfcPlate", "IfcRamp"], &["plan", "volume"]),
    ("footing", &["IfcFooting", "IfcPile"], &["plan", "volume"]),
    ("column", &["IfcColumn"], &["length", "volume"]),
    ("beam", &["IfcBeam", "IfcMember"], &["length", "volume"]),
    ("door", &["IfcDoor"], &[]),
    ("window", &["IfcWindow"], &[]),
    ("stair", &["IfcStair"], &["volume"]),
    ("railing", &["IfcRailing"], &["length"]),
    ("pipe", &["IfcPipeSegment", "IfcDuctSegment", "IfcCableSegment", "IfcCableCarrierSegment", "IfcFlowSegment"], &["length"]),
    ("room", &["IfcSpace"], &["plan", "volume"]),
];

pub const BY: [&str; 6] = ["class", "type", "level", "material", "layer", "size"];

/// The units of each kind per system: [unit, scale] (metric m/m²/m³; imperial LF/SF/CY).
pub fn kind_units(units: &str) -> Vec<(&'static str, [(&'static str, f64); 6])> {
    if units == "imperial" {
        vec![(
            "imperial",
            [
                ("EA", 1.0),
                ("LF", 1.0 / 0.3048),
                ("SF", 1.0 / (0.3048 * 0.3048)),
                ("SF", 1.0 / (0.3048 * 0.3048)),
                ("SF", 1.0 / (0.3048 * 0.3048)),
                ("CY", 1.0 / (0.9144 * 0.9144 * 0.9144)),
            ],
        )]
    } else {
        vec![("metric", [("EA", 1.0), ("m", 1.0), ("m²", 1.0), ("m²", 1.0), ("m²", 1.0), ("m³", 1.0)])]
    }
}

fn units_of(units: &str, k: &str) -> (&'static str, f64) {
    let imp = units == "imperial";
    match k {
        "count" => ("EA", 1.0),
        "length" => {
            if imp {
                ("LF", 1.0 / 0.3048)
            } else {
                ("m", 1.0)
            }
        }
        "side" | "plan" | "slope" => {
            if imp {
                ("SF", 1.0 / (0.3048 * 0.3048))
            } else {
                ("m²", 1.0)
            }
        }
        "volume" => {
            if imp {
                ("CY", 1.0 / (0.9144 * 0.9144 * 0.9144))
            } else {
                ("m³", 1.0)
            }
        }
        _ => ("EA", 1.0),
    }
}

/// `groupOf(cls)`: the category of an IFC class.
pub fn group_of(cls: &str) -> &'static str {
    for (g, pats, _k) in GROUPS {
        if pats.iter().any(|p| cls.starts_with(p)) {
            return g;
        }
    }
    "other"
}

fn kinds_of(group: &str) -> Vec<&'static str> {
    for (g, _p, k) in GROUPS {
        if g == group {
            return k.to_vec();
        }
    }
    Vec::new()
}

fn fnv(s: &str, seed: u32) -> String {
    let mut h = seed;
    for u in s.encode_utf16() {
        h ^= u as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

fn slug(s: &str, max: usize) -> String {
    let lowered = s.nfkd().collect::<String>().to_lowercase();
    let mut out = String::new();
    let mut dash = false;
    for c in lowered.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash {
            out.push('-');
            dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let cut: String = trimmed.chars().take(max).collect();
    cut.trim_end_matches('-').to_string()
}

fn mm_of(m: f64) -> f64 {
    cc_m3d::js::round(m * 1000.0)
}

fn layer_name(l: &Value) -> String {
    let mat = l
        .get("material")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| l.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()))
        .unwrap_or("")
        .to_string();
    let th = l.get("thickness").and_then(Value::as_f64).unwrap_or(0.0);
    let mm = th * 1000.0;
    let digits = if mm >= 100.0 { 0 } else { 1 };
    let numtxt = {
        let fixed = cc_m3d::js::to_fixed(mm, digits);
        let n: f64 = fixed.parse().unwrap_or(0.0);
        cc_m3d::js::num_str(n)
    };
    format!("{mat}{}", if th > 0.0 { format!("{}{numtxt} mm", if mat.is_empty() { "" } else { ", " }) } else { String::new() })
}

fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    while i < ac.len() && j < bc.len() {
        if ac[i].is_ascii_digit() && bc[j].is_ascii_digit() {
            let si = i;
            while i < ac.len() && ac[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < bc.len() && bc[j].is_ascii_digit() {
                j += 1;
            }
            let na: u128 = ac[si..i].iter().collect::<String>().parse().unwrap_or(0);
            let nb: u128 = bc[sj..j].iter().collect::<String>().parse().unwrap_or(0);
            if na != nb {
                return na.cmp(&nb);
            }
            continue;
        }
        let ca = ac[i].to_lowercase().next().unwrap_or(ac[i]);
        let cb = bc[j].to_lowercase().next().unwrap_or(bc[j]);
        if ca != cb {
            return ca.cmp(&cb);
        }
        i += 1;
        j += 1;
    }
    (ac.len() - i).cmp(&(bc.len() - j))
}

fn field_truthy(v: Option<&Value>) -> bool {
    crate::jv::truthy(v)
}

/// `groupRows(model, { by })`: the model's elements as rows (their order: the group order, then other, type, storey, size).
pub fn group_rows(model: &Value, by: &str) -> Vec<Value> {
    let mut rows: Vec<Value> = Vec::new();
    let mut idents: Vec<String> = Vec::new();
    let order: Vec<&str> = GROUPS.iter().map(|g| g.0).chain(std::iter::once("other")).collect();
    for e in model.get("elements").and_then(Value::as_array).cloned().unwrap_or_default() {
        let cls = e.get("cls").and_then(Value::as_str).unwrap_or("").to_string();
        let group = group_of(&cls);
        let head = if group == "other" { cls.clone() } else { group.to_string() };
        let split = by == "material" || by == "layer";
        let level = if by == "level" { e.get("storey").and_then(Value::as_str).unwrap_or("").to_string() } else { String::new() };
        let e_size = e.get("size").filter(|s| s.is_object()).cloned();
        let size = if by == "size" && (group == "door" || group == "window") {
            e_size.as_ref().map(|s| json!({ "w": mm_of(s.get("w").and_then(Value::as_f64).unwrap_or(0.0)) / 1000.0, "h": mm_of(s.get("h").and_then(Value::as_f64).unwrap_or(0.0)) / 1000.0 }))
        } else {
            None
        };
        let layers: Vec<Value> = e.get("layers").and_then(Value::as_array).cloned().unwrap_or_default();
        let layered = split && matches!(group, "wall" | "floor" | "roof") && !layers.is_empty();
        let parts: Vec<(String, Option<Value>)> = if layered {
            layers
                .iter()
                .filter(|l| {
                    l.get("thickness").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
                        || l.get("material").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                })
                .map(|l| {
                    let ty = if by == "layer" {
                        layer_name(l)
                    } else {
                        l.get("material")
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                            .or_else(|| l.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()))
                            .unwrap_or("")
                            .to_string()
                    };
                    (ty, Some(l.clone()))
                })
                .collect()
        } else if split {
            let mats: Vec<String> = e
                .get("materials")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|m| crate::jv::to_string(Some(m)))
                .collect();
            vec![(mats.join(" + "), None)]
        } else {
            vec![(if by == "class" { String::new() } else { e.get("type").and_then(Value::as_str).unwrap_or("").to_string() }, None)]
        };
        let mut seen: Vec<usize> = Vec::new();
        for (ty, layer) in &parts {
            let mut ident = format!("{head}\u{1}{ty}\u{1}{level}");
            if let Some(s) = &size {
                ident.push_str(&format!(
                    "\u{1}{}x{}",
                    mm_of(s.get("w").and_then(Value::as_f64).unwrap_or(0.0)),
                    mm_of(s.get("h").and_then(Value::as_f64).unwrap_or(0.0))
                ));
            }
            if split {
                ident.push_str("\u{1}m");
            }
            let idx = match idents.iter().position(|x| *x == ident) {
                Some(i) => i,
                None => {
                    let kinds = kinds_of(group);
                    let mut q = Map::new();
                    for k in &kinds {
                        q.insert((*k).to_string(), json!({ "sum": 0, "counted": 0, "file": 0, "shape": 0, "rough": 0, "layered": 0 }));
                    }
                    let head_clean: String = head.strip_prefix("Ifc").unwrap_or(&head).to_string();
                    let slug_head = slug(&head_clean, 14);
                    let slug_head = if slug_head.is_empty() { "x".to_string() } else { slug_head };
                    let name_bits: Vec<String> = [
                        ty.clone(),
                        level.clone(),
                        size.as_ref()
                            .map(|s| {
                                format!(
                                    "{}x{}",
                                    mm_of(s.get("w").and_then(Value::as_f64).unwrap_or(0.0)) as i64,
                                    mm_of(s.get("h").and_then(Value::as_f64).unwrap_or(0.0)) as i64
                                )
                            })
                            .unwrap_or_default(),
                    ]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect();
                    let slug_name = slug(&name_bits.join(" "), 30);
                    let slug_name = if slug_name.is_empty() { "all".to_string() } else { slug_name };
                    let id = format!("mt:{slug_head}:{slug_name}:{}{}", fnv(&ident, 0x811c_9dc5), &fnv(&ident, 0x9e37_79b9)[..4]);
                    let row = json!({
                        "id": id,
                        "ids": [],
                        "group": group,
                        "other": if group == "other" { cls.clone() } else { String::new() },
                        "cls": [],
                        "type": ty,
                        "storey": level,
                        "size": size.clone().unwrap_or(Value::Null),
                        "layer": 0,
                        "count": 0,
                        "boxes": 0,
                        "open": 0,
                        "kinds": kinds,
                        "q": Value::Object(q),
                    });
                    rows.push(row);
                    idents.push(ident);
                    rows.len() - 1
                }
            };
            let r = &mut rows[idx];
            let cls_list = r.get_mut("cls").and_then(Value::as_array_mut);
            if let Some(cl) = cls_list {
                if !cl.iter().any(|x| x.as_str() == Some(cls.as_str())) {
                    cl.push(Value::from(cls.clone()));
                }
            }
            if !seen.contains(&idx) {
                if let Some(ids) = r.get_mut("ids").and_then(Value::as_array_mut) {
                    ids.push(e.get("id").cloned().unwrap_or(Value::Null));
                }
                if let Some(m) = r.as_object_mut() {
                    let c = m.get("count").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                    m.insert("count".into(), Value::from(c));
                    if field_truthy(e.get("box")) {
                        let b = m.get("boxes").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                        m.insert("boxes".into(), Value::from(b));
                    }
                }
                seen.push(idx);
            }
            let layer_th = layer.as_ref().and_then(|l| l.get("thickness")).and_then(Value::as_f64).unwrap_or(0.0);
            if layer.is_some() {
                if let Some(m) = r.as_object_mut() {
                    let cur = m.get("layer").and_then(Value::as_f64).unwrap_or(0.0);
                    if layer_th > cur {
                        m.insert("layer".into(), Value::from(layer_th));
                    }
                }
            }
            let e_q = e.get("q").cloned().unwrap_or(Value::Null);
            let kinds: Vec<String> = r
                .get("kinds")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|k| k.as_str().unwrap_or("").to_string())
                .collect();
            let has_volume_q = field_truthy(e_q.get("volume"));
            if field_truthy(e.get("open")) && kinds.iter().any(|k| k == "volume") && !has_volume_q && layer.is_none() {
                if let Some(m) = r.as_object_mut() {
                    let o = m.get("open").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                    m.insert("open".into(), Value::from(o));
                }
            }
            let face: Option<Value> = if layer.is_some() {
                let names: &[&str] = match group {
                    "wall" => &["side"],
                    "floor" => &["plan"],
                    "roof" => &["slope", "plan"],
                    _ => &[],
                };
                names.iter().find_map(|k| e_q.get(*k).filter(|v| field_truthy(Some(v))).cloned())
            } else {
                None
            };
            for k in &kinds {
                let mut v: Option<Value> = e_q.get(k).filter(|x| field_truthy(Some(x))).cloned();
                if layer.is_some() && k == "volume" {
                    v = match (&face, layer_th > 0.0) {
                        (Some(f), true) => Some(
                            json!({ "v": f.get("v").and_then(Value::as_f64).unwrap_or(0.0) * layer_th, "from": "shape", "exact": true, "layer": true }),
                        ),
                        _ => None,
                    };
                }
                let Some(v) = v else { continue };
                if let Some(a) = r.get_mut("q").and_then(|q| q.get_mut(k.as_str())).and_then(Value::as_object_mut) {
                    let sum = a.get("sum").and_then(Value::as_f64).unwrap_or(0.0) + v.get("v").and_then(Value::as_f64).unwrap_or(0.0);
                    a.insert("sum".into(), Value::from(sum));
                    let counted = a.get("counted").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                    a.insert("counted".into(), Value::from(counted));
                    let from = v.get("from").and_then(Value::as_str).unwrap_or("");
                    let fc = a.get(from).and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                    a.insert(from.to_string(), Value::from(fc));
                    if field_truthy(v.get("layer")) {
                        let l = a.get("layered").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                        a.insert("layered".into(), Value::from(l));
                    }
                    if !field_truthy(v.get("exact")) {
                        let ro = a.get("rough").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                        a.insert("rough".into(), Value::from(ro));
                    }
                }
            }
        }
    }
    rows.sort_by(|a, b| {
        let oa = order.iter().position(|g| *g == a.get("group").and_then(Value::as_str).unwrap_or("")).unwrap_or(usize::MAX);
        let ob = order.iter().position(|g| *g == b.get("group").and_then(Value::as_str).unwrap_or("")).unwrap_or(usize::MAX);
        let g = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        oa.cmp(&ob)
            .then_with(|| g(a, "other").cmp(&g(b, "other")))
            .then_with(|| natural_cmp(&g(a, "type"), &g(b, "type")))
            .then_with(|| natural_cmp(&g(a, "storey"), &g(b, "storey")))
            .then_with(|| {
                let sa = a.get("size").filter(|s| s.is_object());
                let sb = b.get("size").filter(|s| s.is_object());
                let wa = sa.and_then(|s| s.get("w")).and_then(Value::as_f64).unwrap_or(0.0);
                let wb = sb.and_then(|s| s.get("w")).and_then(Value::as_f64).unwrap_or(0.0);
                wa.partial_cmp(&wb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                let sa = a.get("size").filter(|s| s.is_object());
                let sb = b.get("size").filter(|s| s.is_object());
                let ha = sa.and_then(|s| s.get("h")).and_then(Value::as_f64).unwrap_or(0.0);
                let hb = sb.and_then(|s| s.get("h")).and_then(Value::as_f64).unwrap_or(0.0);
                ha.partial_cmp(&hb).unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    rows
}

fn thousands(n: f64) -> String {
    let v = n.round() as i64;
    let s = v.abs().to_string();
    let mut out = String::new();
    let len = s.len();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if v < 0 { format!("-{out}") } else { out }
}

/// A door or window size as words: 900 × 2,100 mm, or 3'-0" × 6'-8" (to the nearest quarter inch).
pub fn size_text(size: &Value, units: &str) -> String {
    if !field_truthy(Some(size)) {
        return String::new();
    }
    let w = size.get("w").and_then(Value::as_f64).unwrap_or(0.0);
    let h = size.get("h").and_then(Value::as_f64).unwrap_or(0.0);
    if units != "imperial" {
        return format!("{} \u{d7} {} mm", thousands(mm_of(w)), thousands(mm_of(h)));
    }
    let ft_in = |m: f64| -> String {
        let q = cc_m3d::js::round(m / 0.0254 * 4.0) / 4.0;
        let ft = (q / 12.0 + 1e-9).floor();
        let inch = q - ft * 12.0;
        let fixed = cc_m3d::js::to_fixed(inch, 2);
        let numtxt = cc_m3d::js::num_str(fixed.parse().unwrap_or(0.0));
        format!("{ft}'-{numtxt}\"")
    };
    format!("{} \u{d7} {}", ft_in(w), ft_in(h))
}

/// "Walls" (through `t`), or an unlisted class as words: IfcSanitaryTerminal → "Sanitary terminal".
pub fn group_label(row: &Value, t: &dyn Fn(&str, &Value) -> String) -> String {
    let group = row.get("group").and_then(Value::as_str).unwrap_or("");
    if group != "other" {
        return t(&format!("mt.group.{group}"), &Value::Null);
    }
    let other = row.get("other").and_then(Value::as_str).unwrap_or("");
    let w = other.strip_prefix("Ifc").unwrap_or(other);
    let mut out = String::new();
    let chars: Vec<char> = w.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        out.push(*c);
        if i + 1 < chars.len() && c.is_ascii_lowercase() && chars[i + 1].is_ascii_uppercase() {
            out.push(' ');
        }
    }
    let mut it = out.chars();
    match it.next() {
        Some(first) => format!("{}{}", first, it.as_str().to_lowercase()),
        None => String::new(),
    }
}

/// `rowLabel(row, t, units)`.
pub fn row_label(row: &Value, t: &dyn Fn(&str, &Value) -> String, units: &str) -> String {
    let mut s = group_label(row, t);
    if let Some(ty) = row.get("type").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        s.push_str(&format!(": {ty}"));
    }
    if let Some(size) = row.get("size").filter(|s| s.is_object()) {
        s.push(' ');
        s.push_str(&size_text(size, units));
    }
    if let Some(st) = row.get("storey").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        s.push_str(&format!(" ({st})"));
    }
    s
}

fn round3(v: f64) -> f64 {
    let digits = if v >= 100.0 { 2 } else { 3 };
    cc_m3d::js::to_fixed(v, digits).parse().unwrap_or(0.0)
}

fn slice16s(s: &str, n: usize) -> String {
    // JS slice(0, n) counts UTF-16 units; the texts here are ASCII/BMP so chars match
    let _ = s;
    let mut out = String::new();
    let mut units = 0usize;
    for c in s.chars() {
        let w = c.len_utf16();
        if units + w > n {
            break;
        }
        out.push(c);
        units += w;
    }
    out
}

/// `quantityItems(rows, { t, units, pick })` → [{ key, name, unit, qty, note }].
pub fn quantity_items(rows: &[Value], t: &dyn Fn(&str, &Value) -> String, units: &str, pick: Option<&dyn Fn(&str) -> bool>) -> Vec<Value> {
    let mut items: Vec<Value> = Vec::new();
    for r in rows {
        let id = r.get("id").and_then(Value::as_str).unwrap_or("");
        if let Some(p) = pick {
            if !p(id) {
                continue;
            }
        }
        let label = slice16s(&row_label(r, t, units), 170);
        let count = r.get("count").and_then(Value::as_f64).unwrap_or(0.0);
        let boxes_n = r.get("boxes").and_then(Value::as_f64).unwrap_or(0.0);
        // the JS object literal evaluates `name` before `note`: keep that order for the host's `t` calls
        let kind_label = t("mt.kind.count", &Value::Null);
        let mut note = t("mt.note.count", &json!({ "n": count }));
        if boxes_n != 0.0 {
            note.push(' ');
            note.push_str(&t("mt.note.boxes", &json!({ "n": boxes_n })));
        }
        items.push(
            json!({ "key": format!("{id}:count"), "name": format!("{label}: {kind_label}"), "unit": "EA", "qty": count, "note": note }),
        );
        let kinds: Vec<String> = r
            .get("kinds")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|k| k.as_str().unwrap_or("").to_string())
            .collect();
        for k in &kinds {
            let Some(a) = r.get("q").and_then(|q| q.get(k.as_str())).cloned() else { continue };
            let counted = a.get("counted").and_then(Value::as_f64).unwrap_or(0.0);
            if counted == 0.0 {
                continue;
            }
            let (unit, f) = units_of(units, k);
            let have = counted.min(count);
            let mut parts: Vec<String> = Vec::new();
            parts.push(if have == count {
                t("mt.note.all", &json!({ "n": count }))
            } else {
                t("mt.note.some", &json!({ "n": have, "of": count }))
            });
            let file_n = a.get("file").and_then(Value::as_f64).unwrap_or(0.0);
            let shape_n = a.get("shape").and_then(Value::as_f64).unwrap_or(0.0);
            if file_n != 0.0 && shape_n != 0.0 {
                parts.push(t("mt.note.mixed", &json!({ "file": file_n, "shape": shape_n })));
            } else {
                parts.push(t(if file_n != 0.0 { "mt.note.file" } else { "mt.note.shape" }, &Value::Null));
            }
            let rough = a.get("rough").and_then(Value::as_f64).unwrap_or(0.0);
            if rough != 0.0 {
                parts.push(t("mt.note.rough", &json!({ "n": rough })));
            }
            let layered = a.get("layered").and_then(Value::as_f64).unwrap_or(0.0);
            if layered != 0.0 {
                parts.push(t("mt.note.layer", &json!({ "n": layered })));
            }
            let open_n = r.get("open").and_then(Value::as_f64).unwrap_or(0.0);
            if k == "volume" && open_n != 0.0 {
                parts.push(t("mt.note.open", &json!({ "n": open_n })));
            }
            if boxes_n != 0.0 {
                parts.push(t("mt.note.boxes", &json!({ "n": boxes_n })));
            }
            let sum = a.get("sum").and_then(Value::as_f64).unwrap_or(0.0);
            items.push(json!({
                "key": format!("{id}:{k}"),
                "name": format!("{label}: {}", t(&format!("mt.kind.{k}"), &Value::Null)),
                "unit": unit,
                "qty": round3(sum * f),
                "note": slice16s(&parts.join(" "), 400),
            }));
        }
    }
    items
}

/// `quantitiesFile(rows, { t, units, pick, project, app, made })`: a 'cadcraft-quantities' document.
pub fn quantities_file(
    rows: &[Value],
    t: &dyn Fn(&str, &Value) -> String,
    units: &str,
    pick: Option<&dyn Fn(&str) -> bool>,
    project: &str,
    app: &str,
    made: &str,
) -> Value {
    let items = quantity_items(rows, t, units, pick);
    let proj: String = project.chars().take(200).collect();
    json!({ "format": "cadcraft-quantities", "version": 1, "app": app, "project": proj, "made": made, "items": items })
}

fn csv_cell(v: Option<&Value>) -> String {
    let mut x = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => crate::jv::to_string(Some(x)),
    };
    let first = x.chars().next().unwrap_or('\0');
    let dangerous = first == '=' || first == '+' || first == '-' || first == '@' || first == '\t' || first == '\r';
    let numeric = {
        let b = x.as_bytes();
        let mut i = 0usize;
        if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
            i += 1;
        }
        let st = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let mut ok = i > st;
        if ok && i < b.len() && (b[i] == b'.' || b[i] == b',') {
            i += 1;
            let s2 = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            ok = i > s2;
        }
        if ok && i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                i += 1;
            }
            let s3 = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            ok = i > s3;
        }
        ok && i == b.len()
    };
    if dangerous && !numeric {
        x = format!("'{x}");
    }
    if x.contains('"') || x.contains(',') || x.contains('\r') || x.contains('\n') { format!("\"{}\"", x.replace('"', "\"\"")) } else { x }
}

fn csv(lines: &[Vec<Value>]) -> String {
    let body: Vec<String> = lines.iter().map(|l| l.iter().map(|c| csv_cell(Some(c))).collect::<Vec<_>>().join(",")).collect();
    format!("{}\r\n", body.join("\r\n"))
}

/// `rowsCsv(rows, { t, units })`: the rows as CSV (one line per row, units in the heading).
pub fn rows_csv(rows: &[Value], t: &dyn Fn(&str, &Value) -> String, units: &str) -> String {
    let kinds = ["length", "side", "plan", "slope", "volume"];
    let mut head: Vec<Value> = vec![
        Value::from(t("mt.col.category", &Value::Null)),
        Value::from(t("mt.col.type", &Value::Null)),
        Value::from(t("mt.col.size", &Value::Null)),
        Value::from(t("mt.col.level", &Value::Null)),
        Value::from(t("mt.col.count", &Value::Null)),
    ];
    for k in kinds {
        let (unit, _) = units_of(units, k);
        head.push(Value::from(format!("{} ({unit})", t(&format!("mt.col.{k}"), &Value::Null))));
    }
    let mut lines: Vec<Vec<Value>> = vec![head];
    for r in rows {
        let mut line: Vec<Value> = vec![
            Value::from(group_label(r, t)),
            r.get("type").cloned().unwrap_or(Value::from("")),
            Value::from(size_text(r.get("size").unwrap_or(&Value::Null), units)),
            r.get("storey").cloned().unwrap_or(Value::from("")),
            r.get("count").cloned().unwrap_or(Value::from(0)),
        ];
        let rk: Vec<String> = r
            .get("kinds")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|k| k.as_str().unwrap_or("").to_string())
            .collect();
        for k in kinds {
            let counted = r.get("q").and_then(|q| q.get(k)).and_then(|a| a.get("counted")).and_then(Value::as_f64).unwrap_or(0.0);
            if rk.iter().any(|x| x == k) && counted != 0.0 {
                let (_, f) = units_of(units, k);
                let sum = r.get("q").and_then(|q| q.get(k)).and_then(|a| a.get("sum")).and_then(Value::as_f64).unwrap_or(0.0);
                line.push(Value::from(round3(sum * f)));
            } else {
                line.push(Value::from(""));
            }
        }
        lines.push(line);
    }
    csv(&lines)
}

/// `openingsSchedule(model)`: every door and window by type, size and level; doors before windows.
pub fn openings_schedule(model: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for e in model.get("elements").and_then(Value::as_array).cloned().unwrap_or_default() {
        let cls = e.get("cls").and_then(Value::as_str).unwrap_or("").to_string();
        let kind = group_of(&cls);
        if kind != "door" && kind != "window" {
            continue;
        }
        let ty = e.get("type").and_then(Value::as_str).unwrap_or("").to_string();
        let storey = e.get("storey").and_then(Value::as_str).unwrap_or("").to_string();
        let size = e.get("size").filter(|s| s.is_object()).map(|s| json!({ "w": mm_of(s.get("w").and_then(Value::as_f64).unwrap_or(0.0)) / 1000.0, "h": mm_of(s.get("h").and_then(Value::as_f64).unwrap_or(0.0)) / 1000.0 }));
        let size_key = size
            .as_ref()
            .map(|s| {
                format!(
                    "{}x{}",
                    mm_of(s.get("w").and_then(Value::as_f64).unwrap_or(0.0)) as i64,
                    mm_of(s.get("h").and_then(Value::as_f64).unwrap_or(0.0)) as i64
                )
            })
            .unwrap_or_default();
        let key = format!("{kind}\u{1}{ty}\u{1}{storey}\u{1}{size_key}");
        match keys.iter().position(|k| *k == key) {
            Some(i) => {
                if let Some(m) = out[i].as_object_mut() {
                    let c = m.get("count").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                    m.insert("count".into(), Value::from(c));
                }
            }
            None => {
                keys.push(key);
                out.push(
                    json!({ "kind": kind, "cls": cls, "type": ty, "storey": storey, "size": size.unwrap_or(Value::Null), "count": 1 }),
                );
            }
        }
    }
    out.sort_by(|a, b| {
        let g = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let ka = g(a, "kind");
        let kb = g(b, "kind");
        let kord = if ka == kb {
            std::cmp::Ordering::Equal
        } else if ka == "door" {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        };
        kord.then_with(|| natural_cmp(&g(a, "type"), &g(b, "type"))).then_with(|| natural_cmp(&g(a, "storey"), &g(b, "storey"))).then_with(
            || {
                let wa = a.get("size").and_then(|s| s.get("w")).and_then(Value::as_f64).unwrap_or(0.0);
                let wb = b.get("size").and_then(|s| s.get("w")).and_then(Value::as_f64).unwrap_or(0.0);
                wa.partial_cmp(&wb).unwrap_or(std::cmp::Ordering::Equal)
            },
        )
    });
    out
}

/// `openingsCsv(list, { t, units })`.
pub fn openings_csv(list: &[Value], t: &dyn Fn(&str, &Value) -> String, units: &str) -> String {
    let u = if units == "imperial" { "in" } else { "mm" };
    let head: Vec<Value> = vec![
        Value::from(t("mt.col.category", &Value::Null)),
        Value::from(t("mt.col.type", &Value::Null)),
        Value::from(t("mt.col.level", &Value::Null)),
        Value::from(format!("{} ({u})", t("mt.col.width", &Value::Null))),
        Value::from(format!("{} ({u})", t("mt.col.height", &Value::Null))),
        Value::from(t("mt.col.count", &Value::Null)),
    ];
    let d = |m: f64| -> Value {
        if units == "imperial" {
            let fixed = cc_m3d::js::to_fixed(m / 0.0254, 2);
            Value::from(fixed.parse::<f64>().unwrap_or(0.0))
        } else {
            Value::from(mm_of(m))
        }
    };
    let mut lines: Vec<Vec<Value>> = vec![head];
    for r in list {
        let kind = r.get("kind").and_then(Value::as_str).unwrap_or("");
        let size = r.get("size").filter(|s| s.is_object());
        let w = size.and_then(|s| s.get("w")).and_then(Value::as_f64).map(d).unwrap_or(Value::from(""));
        let h = size.and_then(|s| s.get("h")).and_then(Value::as_f64).map(d).unwrap_or(Value::from(""));
        lines.push(vec![
            Value::from(t(&format!("mt.group.{kind}"), &Value::Null)),
            r.get("type").cloned().unwrap_or(Value::from("")),
            r.get("storey").cloned().unwrap_or(Value::from("")),
            w,
            h,
            r.get("count").cloned().unwrap_or(Value::from(0)),
        ]);
    }
    csv(&lines)
}

/// `compare(existing, file)`: what bringing `file` in would do to the takeoff's typed quantities (same app + project).
pub fn compare(existing: &[Value], file: &Value) -> Value {
    let app = file.get("app").cloned().unwrap_or(Value::Null);
    let project = file.get("project").cloned().unwrap_or(Value::Null);
    let mine: Vec<Value> = existing
        .iter()
        .filter(|it| {
            it.get("origin").is_some_and(|o| o.is_object())
                && it.get("origin").and_then(|o| o.get("app")) == Some(&app)
                && it.get("origin").and_then(|o| o.get("project")) == Some(&project)
        })
        .cloned()
        .collect();
    let mut by_key: Vec<(String, Value)> =
        mine.iter().map(|it| (crate::jv::to_string(it.get("origin").and_then(|o| o.get("key"))).to_lowercase(), it.clone())).collect();
    let mut out = Map::new();
    let mut added = 0u64;
    let mut updated = 0u64;
    let mut same = 0u64;
    let mut gone: Vec<Value> = Vec::new();
    let mut changes: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for q in file.get("items").and_then(Value::as_array).cloned().unwrap_or_default() {
        let k = q.get("key").map(|v| crate::jv::to_string(Some(v)).to_lowercase()).unwrap_or_default();
        seen.push(k.clone());
        let old = by_key.iter_mut().find(|(kk, _)| *kk == k);
        let Some((_, old)) = old else {
            added += 1;
            continue;
        };
        let same_qty = match (old.get("qty").and_then(Value::as_f64), q.get("qty").and_then(Value::as_f64)) {
            (Some(a), Some(b)) => a == b,
            _ => old.get("qty") == q.get("qty"),
        };
        let same_unit = old.get("unit") == q.get("unit");
        if same_qty && same_unit {
            same += 1;
        } else {
            updated += 1;
            changes.push(json!({ "name": old.get("name").cloned().unwrap_or(Value::Null), "from": old.get("qty").cloned().unwrap_or(Value::Null), "to": q.get("qty").cloned().unwrap_or(Value::Null), "unit": q.get("unit").cloned().unwrap_or(Value::Null), "unitFrom": old.get("unit").cloned().unwrap_or(Value::Null) }));
        }
    }
    for (k, it) in &by_key {
        if !seen.contains(k) {
            gone.push(it.get("name").cloned().unwrap_or(Value::Null));
        }
    }
    by_key.clear();
    out.insert("added".into(), Value::from(added));
    out.insert("updated".into(), Value::from(updated));
    out.insert("same".into(), Value::from(same));
    out.insert("gone".into(), Value::Array(gone));
    out.insert("changes".into(), Value::Array(changes));
    Value::Object(out)
}

#[allow(dead_code)]
fn _unused(d: &Value) -> bool {
    d.is_object()
}

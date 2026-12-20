//! mep/pipe-specs.js — custom piping specifications (0.9.1, suggestions #1499; the JavaScript 0.14.0
//! `app/mep/pipe-specs.js`, with the starter data of `pipe-specs-data.js`). DOM-free and import-free in the JS.
//!
//! A pipe spec is a person's own size table: a name, standard, material, joint, how fittings are made and one row per
//! size (name, outside diameter, wall or inside diameter, optional DN, pressure and weight). All lengths are
//! millimetres; format `cadcraft-pipe-size-spec` version 1. The specs in force are the open model's; a run drawn in
//! `spec:<id>` reads its size from here.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value as J, json};

use crate::js::{num_str, round, str_num};

pub const SPEC_FORMAT: &str = "cadcraft-pipe-size-spec";
pub const SPEC_VERSION: i64 = 1;
pub const SPEC_PREFIX: &str = "spec:";
pub const LIMIT_SPECS: usize = 60;
pub const LIMIT_SIZES: usize = 120;
pub const LIMIT_NAME: usize = 80;
pub const LIMIT_TEXT: usize = 200;
pub const LIMIT_SIZE: usize = 20;
pub const LIMIT_BYTES: usize = 1_048_576;
pub const JOINTS: [&str; 11] =
    ["buttweld", "orbital", "socketweld", "threaded", "flanged", "clamp", "grooved", "press", "solvent", "compression", "other"];
const IN: f64 = 25.4;

/// An error (or a CSV note): the catalog key and its fill values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecError {
    pub key: &'static str,
    pub fill: BTreeMap<String, String>,
}

fn err(key: &'static str, fill: &[(&str, String)]) -> SpecError {
    let mut m = BTreeMap::new();
    for (k, v) in fill {
        m.insert((*k).to_string(), v.clone());
    }
    SpecError { key, fill: m }
}

fn spec_text(v: Option<&J>, n: usize) -> String {
    let s = match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(other) => cc_cad::js::to_js_string(other),
    };
    let cleaned: String = s.chars().map(|c| if ('\u{0000}'..='\u{001f}').contains(&c) || c == '\u{007f}' { ' ' } else { c }).collect();
    let t = cleaned.trim();
    if t.chars().count() > n { t.chars().take(n).collect() } else { t.to_string() }
}

fn num_or(v: Option<&J>, d: f64) -> f64 {
    let Some(v) = v else { return d };
    let n = match v {
        J::String(s) => str_num(&s.replacen(',', ".", 1)),
        other => cc_cad::js::to_number(other),
    };
    if n.is_finite() { n } else { d }
}

fn r4(v: f64) -> f64 {
    round(v * 10000.0) / 10000.0
}

fn nullish<'a>(o: &'a Map<String, J>, a: &str, b: &str) -> Option<&'a J> {
    match o.get(a) {
        Some(J::Null) | None => o.get(b),
        Some(v) => Some(v),
    }
}

/// A slug for a spec's id from its name (ASCII letters and digits; "spec" when nothing is left).
pub fn spec_slug(name: &str) -> String {
    // JS normalizes NFKD and drops combining marks; without a Unicode normalizer here the combining marks that are
    // already in the string are dropped and other non-ASCII separators become '-'.
    let lowered: String = name.chars().filter(|c| !('\u{0300}'..='\u{036f}').contains(c)).collect::<String>().to_lowercase();
    let mut out = String::new();
    let mut dash = false;
    for c in lowered.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let s: String = trimmed.chars().take(32).collect();
    if s.is_empty() { "spec".into() } else { s }
}

fn free_id(base: &str, taken: &[String]) -> String {
    let has = |x: &str| taken.iter().any(|t| t == x);
    let mut id = base.to_string();
    let mut n: u64 = 2;
    while has(&id) {
        let prefix: String = base.chars().take(36).collect();
        id = format!("{prefix}-{n}");
        n = n.saturating_add(1);
    }
    id
}

/// One size row, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct PipeSize {
    pub name: String,
    pub dn: Option<f64>,
    pub od: f64,
    pub wall: f64,
    pub id: f64,
    pub pn: String,
    pub weight: Option<f64>,
}

fn clean_size(raw: &J, i: usize) -> Result<PipeSize, SpecError> {
    let Some(o) = raw.as_object() else {
        return Err(err("mep.spec.err.row", &[("row", (i + 1).to_string())]));
    };
    let name = spec_text(nullish(o, "name", "size"), LIMIT_SIZE);
    if name.is_empty() || name.contains('|') || name.contains('\n') {
        return Err(err("mep.spec.err.sizename", &[("row", (i + 1).to_string())]));
    }
    let od = num_or(o.get("od"), f64::NAN);
    if !(1.0..=5000.0).contains(&od) {
        return Err(err("mep.spec.err.od", &[("row", (i + 1).to_string()), ("size", name.clone())]));
    }
    let wall_in = num_or(o.get("wall"), f64::NAN);
    let id_in = num_or(o.get("id"), f64::NAN);
    let mut wall = wall_in;
    if !(wall > 0.0) && id_in > 0.0 {
        wall = (od - id_in) / 2.0;
    }
    if !(wall > 0.0) || !(od - 2.0 * wall > 0.0) {
        return Err(err("mep.spec.err.wall", &[("row", (i + 1).to_string()), ("size", name.clone())]));
    }
    if wall_in > 0.0 && id_in > 0.0 && (od - 2.0 * wall - id_in).abs() > 0.06 {
        return Err(err("mep.spec.err.idwall", &[("row", (i + 1).to_string()), ("size", name.clone())]));
    }
    let dn = num_or(o.get("dn"), f64::NAN);
    let weight = num_or(o.get("weight"), f64::NAN);
    Ok(PipeSize {
        name,
        dn: if dn > 0.0 && dn <= 5000.0 { Some(r4(dn)) } else { None },
        od: r4(od),
        wall: r4(wall),
        id: r4(od - 2.0 * wall),
        pn: spec_text(nullish(o, "pn", "pressure"), 40),
        weight: if weight > 0.0 && weight < 100_000.0 { Some(r4(weight)) } else { None },
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpecSource {
    pub url: String,
    pub edition: String,
    pub fetched: String,
    pub url2: String,
}

/// A cleaned pipe size spec.
#[derive(Debug, Clone, PartialEq)]
pub struct PipeSpec {
    pub format: String,
    pub version: i64,
    pub id: String,
    pub name: String,
    pub standard: String,
    pub material: String,
    pub joint: String,
    pub service: String,
    pub colour: String,
    pub roughness: Option<f64>,
    pub insulation: f64,
    pub elbow: f64,
    pub tees: bool,
    pub reducers: bool,
    pub note: String,
    pub source: SpecSource,
    pub check: bool,
    pub builtin: String,
    pub template: bool,
    pub sizes: Vec<PipeSize>,
}

/// `cleanSpec(raw)`: a spec from untrusted data, or the reason it cannot be used.
pub fn clean_spec(raw: &J) -> Result<PipeSpec, SpecError> {
    let Some(o) = raw.as_object() else { return Err(err("mep.spec.err.format", &[])) };
    if let Some(f) = o.get("format")
        && f.as_str() != Some(SPEC_FORMAT)
    {
        return Err(err("mep.spec.err.format", &[]));
    }
    let name = spec_text(o.get("name"), LIMIT_NAME);
    if name.is_empty() {
        return Err(err("mep.spec.err.name", &[]));
    }
    let raw_id = if cc_cad::js::truthy(o.get("id")) { cc_cad::js::to_js_string(o.get("id").unwrap_or(&J::Null)) } else { String::new() };
    let id_ok = regex::Regex::new(r"^[a-z0-9][a-z0-9-]{0,39}$").is_ok_and(|rx| rx.is_match(&raw_id));
    let id = if id_ok { raw_id } else { spec_slug(&name) };
    let rows: &[J] = o.get("sizes").and_then(J::as_array).map_or(&[], Vec::as_slice);
    if rows.len() > LIMIT_SIZES {
        return Err(err("mep.spec.err.many", &[("n", LIMIT_SIZES.to_string())]));
    }
    let mut sizes: Vec<PipeSize> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let c = clean_size(r, i)?;
        if seen.iter().any(|n| n == &c.name) {
            return Err(err("mep.spec.err.dupsize", &[("row", (i + 1).to_string()), ("size", c.name.clone())]));
        }
        seen.push(c.name.clone());
        sizes.push(c);
    }
    sizes.sort_by(|a, b| {
        let d = a.od - b.od;
        if d != 0.0 && !d.is_nan() {
            d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            let w = a.wall - b.wall;
            if w != 0.0 && !w.is_nan() { w.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal) } else { std::cmp::Ordering::Equal }
        }
    });
    let rough = match o.get("roughness") {
        None | Some(J::Null) => None,
        Some(J::String(s)) if s.is_empty() => None,
        Some(v) => Some(num_or(Some(v), f64::NAN)),
    };
    if let Some(r) = rough
        && !(0.0..=10.0).contains(&r)
    {
        return Err(err("mep.spec.err.roughness", &[]));
    }
    let elbow = num_or(o.get("elbow"), 1.5);
    if !(0.5..=10.0).contains(&elbow) {
        return Err(err("mep.spec.err.elbow", &[]));
    }
    let ins = num_or(o.get("insulation"), 0.0);
    let src = o.get("source").filter(|v| v.is_object());
    let source = SpecSource {
        url: spec_text(src.and_then(|s| s.get("url")), 300),
        edition: spec_text(src.and_then(|s| s.get("edition")), LIMIT_TEXT),
        fetched: spec_text(src.and_then(|s| s.get("fetched")), 20),
        url2: spec_text(src.and_then(|s| s.get("url2")), 300),
    };
    let colour_raw =
        if cc_cad::js::truthy(o.get("colour")) { cc_cad::js::to_js_string(o.get("colour").unwrap_or(&J::Null)) } else { String::new() };
    let colour_ok = regex::Regex::new(r"(?i)^#[0-9a-f]{6}$").is_ok_and(|rx| rx.is_match(&colour_raw));
    let service_raw =
        if cc_cad::js::truthy(o.get("service")) { cc_cad::js::to_js_string(o.get("service").unwrap_or(&J::Null)) } else { String::new() };
    let service_ok = regex::Regex::new(r"^[a-z]{1,12}$").is_ok_and(|rx| rx.is_match(&service_raw));
    let joint = match o.get("joint").and_then(J::as_str) {
        Some(j) if JOINTS.contains(&j) => j.to_string(),
        _ => "other".to_string(),
    };
    Ok(PipeSpec {
        format: SPEC_FORMAT.into(),
        version: SPEC_VERSION,
        id,
        name,
        standard: spec_text(o.get("standard"), LIMIT_TEXT),
        material: spec_text(o.get("material"), LIMIT_NAME),
        joint,
        service: if service_ok { service_raw } else { String::new() },
        colour: if colour_ok { colour_raw.to_lowercase() } else { String::new() },
        roughness: rough.map(r4),
        insulation: if ins > 0.0 && ins <= 1000.0 { r4(ins) } else { 0.0 },
        elbow: r4(elbow),
        tees: o.get("tees") != Some(&J::Bool(false)),
        reducers: o.get("reducers") != Some(&J::Bool(false)),
        note: spec_text(o.get("note"), LIMIT_TEXT),
        source,
        check: o.get("check") != Some(&J::Bool(false)),
        builtin: spec_text(o.get("builtin"), 40),
        template: o.get("template") == Some(&J::Bool(true)) && sizes.is_empty(),
        sizes,
    })
}

/// A number as the JS `JSON.stringify` prints it (integral values without `.0`, −0 → 0, non-finite → null).
fn json_num(x: f64) -> J {
    if !x.is_finite() {
        return J::Null;
    }
    let r = if x == 0.0 { 0.0 } else { x };
    if r.fract() == 0.0 && r.abs() < 9e15 { J::from(r as i64) } else { serde_json::Number::from_f64(r).map(J::Number).unwrap_or(J::Null) }
}

/// `specToJson(spec)`'s value shape.
pub fn spec_value(spec: &PipeSpec) -> J {
    let sizes: Vec<J> = spec
        .sizes
        .iter()
        .map(|s| {
            json!({
                "name": s.name,
                "dn": s.dn.map_or(J::Null, json_num),
                "od": json_num(s.od), "wall": json_num(s.wall), "id": json_num(s.id),
                "pn": s.pn,
                "weight": s.weight.map_or(J::Null, json_num),
            })
        })
        .collect();
    json!({
        "format": spec.format, "version": spec.version, "id": spec.id, "name": spec.name,
        "standard": spec.standard, "material": spec.material, "joint": spec.joint, "service": spec.service,
        "colour": spec.colour, "roughness": spec.roughness.map_or(J::Null, json_num),
        "insulation": json_num(spec.insulation), "elbow": json_num(spec.elbow),
        "tees": spec.tees, "reducers": spec.reducers, "note": spec.note,
        "source": { "url": spec.source.url, "edition": spec.source.edition, "fetched": spec.source.fetched, "url2": spec.source.url2 },
        "check": spec.check, "builtin": spec.builtin, "template": spec.template, "sizes": sizes,
    })
}

/// `specToJson(spec)` text.
pub fn spec_to_json_text(spec: &PipeSpec) -> String {
    serde_json::to_string(&spec_value(spec)).unwrap_or_default()
}

/// `specsToJson(specs)` text.
pub fn specs_to_json_text(specs: &[PipeSpec]) -> String {
    let v = json!({
        "format": format!("{SPEC_FORMAT}-set"),
        "version": SPEC_VERSION,
        "specs": specs.iter().map(spec_value).collect::<Vec<_>>(),
    });
    serde_json::to_string(&v).unwrap_or_default()
}

/// One spec, an array of specs, or `{ specs: [...] }`: each cleaned; what fails is listed, never guessed.
pub fn specs_from_json(text: &str) -> (Vec<PipeSpec>, Vec<SpecError>) {
    if text.len() > LIMIT_BYTES {
        return (Vec::new(), vec![err("mep.spec.err.big", &[])]);
    }
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Ok(v) = serde_json::from_str::<J>(stripped) else {
        return (Vec::new(), vec![err("mep.spec.err.json", &[])]);
    };
    let list: Vec<J> = if let Some(a) = v.as_array() {
        a.clone()
    } else if let Some(a) = v.get("specs").and_then(J::as_array) {
        a.clone()
    } else {
        vec![v]
    };
    let mut specs = Vec::new();
    let mut errors = Vec::new();
    for raw in list.iter().take(LIMIT_SPECS) {
        match clean_spec(raw) {
            Ok(s) => specs.push(s),
            Err(mut e) => {
                let name = spec_text(raw.get("name"), 60);
                e.fill.insert("name".into(), name);
                errors.push(e);
            }
        }
    }
    (specs, errors)
}

/// `newSpec(name, taken)`
pub fn new_spec(name: &str, taken: &[String]) -> PipeSpec {
    let n = if name.is_empty() { "New spec" } else { name };
    let raw = json!({ "name": n, "sizes": [] });
    let mut s = clean_spec(&raw).unwrap_or_else(|_| PipeSpec {
        format: SPEC_FORMAT.into(),
        version: SPEC_VERSION,
        id: "spec".into(),
        name: "New spec".into(),
        standard: String::new(),
        material: String::new(),
        joint: "other".into(),
        service: String::new(),
        colour: String::new(),
        roughness: None,
        insulation: 0.0,
        elbow: 1.5,
        tees: true,
        reducers: true,
        note: String::new(),
        source: SpecSource::default(),
        check: true,
        builtin: String::new(),
        template: false,
        sizes: Vec::new(),
    });
    let base = s.id.clone();
    s.id = free_id(&base, taken);
    s.check = true;
    s
}

/// `duplicateSpec(spec, taken, suffix)`
pub fn duplicate_spec(spec: &PipeSpec, taken: &[String], suffix: &str) -> PipeSpec {
    let keep = LIMIT_NAME.saturating_sub(suffix.chars().count());
    let name: String = spec.name.chars().take(keep).collect::<String>() + suffix;
    let mut raw = spec_value(spec);
    if let Some(o) = raw.as_object_mut() {
        o.insert("id".into(), J::String(String::new()));
        o.insert("name".into(), J::String(name));
        o.insert("builtin".into(), J::String(String::new()));
    }
    let mut s = clean_spec(&raw).unwrap_or_else(|_| spec.clone());
    let base = s.id.clone();
    s.id = free_id(&base, taken);
    s
}

/// A numeric value as JS `String(n)` (for CSV cells).
fn num_cell(v: f64) -> String {
    num_str(v)
}

fn csv_cell(v: &str) -> String {
    let formula = v.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'));
    let special = v.contains(['"', ',', ';', '\r', '\n', '\t']);
    if special || formula {
        let inner = v.replace('"', "\"\"");
        format!("\"{}{inner}\"", if formula { "'" } else { "" })
    } else {
        v.to_string()
    }
}

/// `specToCsv(spec)`
pub fn spec_to_csv(spec: &PipeSpec) -> String {
    let mut meta: Vec<(&str, String)> = Vec::new();
    let push = |m: &mut Vec<(&str, String)>, k: &'static str, v: String| {
        if !v.is_empty() {
            m.push((k, v));
        }
    };
    push(&mut meta, "name", spec.name.clone());
    push(&mut meta, "standard", spec.standard.clone());
    push(&mut meta, "material", spec.material.clone());
    push(&mut meta, "joint", spec.joint.clone());
    push(&mut meta, "service", spec.service.clone());
    push(&mut meta, "colour", spec.colour.clone());
    if let Some(r) = spec.roughness {
        push(&mut meta, "roughness", format!("{} mm", num_str(r)));
    }
    if spec.insulation > 0.0 {
        push(&mut meta, "insulation", format!("{} mm", num_str(spec.insulation)));
    }
    push(&mut meta, "elbow", num_str(spec.elbow));
    push(&mut meta, "tees", if spec.tees { "yes" } else { "no" }.into());
    push(&mut meta, "reducers", if spec.reducers { "yes" } else { "no" }.into());
    push(&mut meta, "note", spec.note.clone());
    push(&mut meta, "source", spec.source.url.clone());
    push(&mut meta, "edition", spec.source.edition.clone());
    push(&mut meta, "fetched", spec.source.fetched.clone());
    let mut lines: Vec<String> = meta.iter().map(|(k, v)| format!("# {}: {}", k, v.replace(['\r', '\n'], " "))).collect();
    lines.push(["Size", "DN", "OD (mm)", "Wall (mm)", "ID (mm)", "Pressure", "Weight (kg/m)"].join(","));
    for s in &spec.sizes {
        let cells = [
            csv_cell(&s.name),
            csv_cell(&s.dn.map(num_cell).unwrap_or_default()),
            csv_cell(&num_cell(s.od)),
            csv_cell(&num_cell(s.wall)),
            csv_cell(&num_cell(s.id)),
            csv_cell(&s.pn),
            csv_cell(&s.weight.map(num_cell).unwrap_or_default()),
        ];
        lines.push(cells.join(","));
    }
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
}

/// A length cell → mm: "1.65", "1,65", "1.65 mm", "0.065 in", '0.065"', "1/2 in", '1-1/2"'.
pub fn length_mm(cell: &str, unit: &str) -> f64 {
    let s = cell.trim().to_lowercase();
    if s.is_empty() {
        return f64::NAN;
    }
    let Ok(rx) = regex::Regex::new(r#"^(\d+(?:[.,]\d+)?|\d+\s*-\s*\d+\s*/\s*\d+|\d+\s*/\s*\d+)\s*(mm|in|inch|inches|"|″)?$"#) else {
        return f64::NAN;
    };
    let Some(c) = rx.captures(&s) else { return f64::NAN };
    let val = c.get(1).map_or("", |m| m.as_str());
    let v = if let Ok(fr) = regex::Regex::new(r"^(?:(\d+)\s*-\s*)?(\d+)\s*/\s*(\d+)$")
        && let Some(fc) = fr.captures(val)
    {
        let a = fc.get(1).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
        let b = fc.get(2).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
        let d = fc.get(3).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
        a + b / d
    } else {
        str_num(&val.replace(',', "."))
    };
    let u = match c.get(2).map(|m| m.as_str()) {
        Some("mm") => "mm",
        Some(_) => "in",
        None => unit,
    };
    if u == "in" { v * IN } else { v }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CsvRow {
    Meta(String),
    Cells(Vec<String>),
}

fn csv_rows(src: &str) -> Vec<CsvRow> {
    let stripped = src.strip_prefix('\u{feff}').unwrap_or(src);
    let Ok(splitter) = regex::Regex::new(r"\r\n|\n|\r") else { return Vec::new() };
    let lines: Vec<&str> = splitter.split(stripped).collect();
    let head = lines.iter().find(|l| !l.trim().is_empty() && !l.trim().starts_with('#')).copied().unwrap_or("");
    let count = |d: char| -> usize {
        let mut n = 0usize;
        let mut q = false;
        for ch in head.chars() {
            if ch == '"' {
                q = !q;
            } else if ch == d && !q {
                n += 1;
            }
        }
        n
    };
    let mut delim = ',';
    let mut best = 0usize;
    for d in ['\t', ';', ','] {
        let c = count(d);
        if c > best {
            best = c;
            delim = d;
        }
    }
    let mut out = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        if line.trim().starts_with('#') {
            out.push(CsvRow::Meta(line.trim().trim_start_matches('#').trim().to_string()));
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut cells: Vec<String> = Vec::new();
        let mut cell = String::new();
        let mut q = false;
        let mut i = 0usize;
        while let Some(&ch) = chars.get(i) {
            if q {
                if ch == '"' {
                    if chars.get(i + 1) == Some(&'"') {
                        cell.push('"');
                        i += 2;
                        continue;
                    }
                    q = false;
                } else {
                    cell.push(ch);
                }
                i += 1;
                continue;
            }
            if ch == '"' && cell.trim().is_empty() {
                q = true;
                cell.clear();
                i += 1;
                continue;
            }
            if ch == delim {
                cells.push(cell.trim().to_string());
                cell.clear();
                i += 1;
                continue;
            }
            cell.push(ch);
            i += 1;
        }
        cells.push(cell.trim().to_string());
        out.push(CsvRow::Cells(cells));
    }
    out
}

const COL_NAMES: [(&str, &[&str]); 7] = [
    ("name", &["size", "name", "nominal", "nominal size", "nps", "tube size"]),
    ("dn", &["dn", "nominal diameter"]),
    ("od", &["od", "outside diameter", "outer diameter", "o.d.", "da", "d"]),
    ("wall", &["wall", "wall thickness", "wt", "t", "s", "thickness"]),
    ("id", &["id", "inside diameter", "inner diameter", "i.d.", "di"]),
    ("pn", &["pressure", "pn", "rating", "pressure rating", "class"]),
    ("weight", &["weight", "kg/m", "weight kg/m", "mass"]),
];

fn col_key(h: &str) -> Option<&'static str> {
    COL_NAMES.iter().find(|(_, list)| list.contains(&h)).map(|(k, _)| *k)
}

fn meta_key(k: &str) -> Option<&'static str> {
    Some(match k {
        "name" => "name",
        "standard" | "reference" => "standard",
        "material" => "material",
        "joint" | "end" => "joint",
        "service" => "service",
        "colour" | "color" => "colour",
        "roughness" => "roughness",
        "insulation" => "insulation",
        "elbow" => "elbow",
        "tees" => "tees",
        "reducers" => "reducers",
        "note" => "note",
        "source" => "source.url",
        "edition" => "source.edition",
        "fetched" => "source.fetched",
        "id" => "id",
        _ => return None,
    })
}

#[derive(Clone, Copy)]
enum ColUnit {
    Mm,
    In,
    Default,
}

/// `specFromCsv(src, { unit, name })`: one spec and its notes, or the reason it cannot be used.
pub fn spec_from_csv(src: &str, unit: &str, name: &str) -> Result<(PipeSpec, Vec<SpecError>), SpecError> {
    if src.len() > LIMIT_BYTES {
        return Err(err("mep.spec.err.big", &[]));
    }
    let rows = csv_rows(src);
    let mut raw: Map<String, J> = Map::new();
    raw.insert("name".into(), J::String(name.to_string()));
    raw.insert("sizes".into(), J::Array(Vec::new()));
    raw.insert("source".into(), J::Object(Map::new()));
    let mut notes: Vec<SpecError> = Vec::new();
    let mut cols: Option<HashMap<&'static str, (usize, ColUnit)>> = None;
    let meta_rx = regex::Regex::new(r"^([A-Za-z ]+?)\s*[:=]\s*(.*)$").ok();
    let false_rx = regex::Regex::new(r"^(no|false|0|n)$").ok();
    let hdr_rx = regex::Regex::new(r"\s*[\[(].*$").ok();
    let unit_rx = regex::Regex::new(r#"\b(in|inch|inches)\b|""#).ok();
    let dn_rx = regex::Regex::new(r"(?i)^dn\s*").ok();
    for row in rows {
        match row {
            CsvRow::Meta(text) => {
                let Some(rx) = meta_rx.as_ref() else { continue };
                let Some(c) = rx.captures(&text) else { continue };
                let k_raw = c.get(1).map_or("", |m| m.as_str()).trim().to_lowercase();
                let Some(k) = meta_key(&k_raw) else { continue };
                let v = c.get(2).map_or("", |m| m.as_str()).trim().to_string();
                if let Some(rest) = k.strip_prefix("source.") {
                    let src_obj = raw.entry("source").or_insert_with(|| J::Object(Map::new()));
                    if let Some(o) = src_obj.as_object_mut() {
                        o.insert(rest.to_string(), J::String(v));
                    }
                } else if k == "tees" || k == "reducers" {
                    let low = v.to_lowercase();
                    let off = false_rx.as_ref().is_some_and(|rx| rx.is_match(&low));
                    raw.insert(k.to_string(), J::Bool(!off));
                } else if k == "roughness" || k == "insulation" {
                    if v.is_empty() {
                        raw.insert(k.to_string(), J::Null);
                    } else {
                        raw.insert(k.to_string(), crate::js::jn(length_mm(&v, "mm")));
                    }
                } else {
                    raw.insert(k.to_string(), J::String(v));
                }
            }
            CsvRow::Cells(cells) => {
                if cols.is_none() {
                    let mut map: HashMap<&'static str, (usize, ColUnit)> = HashMap::new();
                    for (i, cell) in cells.iter().enumerate() {
                        let lower = cell.to_lowercase();
                        let h = hdr_rx
                            .as_ref()
                            .map(|rx| rx.replace(&lower, "").to_string())
                            .unwrap_or_else(|| lower.clone())
                            .trim()
                            .to_string();
                        let unit_in = unit_rx.as_ref().is_some_and(|rx| rx.is_match(&lower)) && !lower.contains("mm");
                        if let Some(k) = col_key(&h) {
                            if !map.contains_key(k) {
                                let u = if lower.contains("mm") {
                                    ColUnit::Mm
                                } else if unit_in {
                                    ColUnit::In
                                } else {
                                    ColUnit::Default
                                };
                                map.insert(k, (i, u));
                            }
                        } else if !cell.is_empty() {
                            let mut fill = BTreeMap::new();
                            fill.insert("column".into(), cell.clone());
                            notes.push(SpecError { key: "mep.spec.note.column", fill });
                        }
                    }
                    if !map.contains_key("name") || !map.contains_key("od") || !(map.contains_key("wall") || map.contains_key("id")) {
                        return Err(err("mep.spec.err.columns", &[]));
                    }
                    cols = Some(map);
                    continue;
                }
                let empty: HashMap<&'static str, (usize, ColUnit)> = HashMap::new();
                let map = cols.as_ref().unwrap_or(&empty);
                let cell = |k: &str| -> String { map.get(k).and_then(|(i, _)| cells.get(*i)).cloned().unwrap_or_default() };
                let len = |k: &str| -> f64 {
                    match map.get(k) {
                        Some((_, u)) => length_mm(
                            &cell(k),
                            match u {
                                ColUnit::Mm => "mm",
                                ColUnit::In => "in",
                                ColUnit::Default => unit,
                            },
                        ),
                        None => f64::NAN,
                    }
                };
                if cell("name").is_empty() && cell("od").is_empty() {
                    continue;
                }
                let dn_s = cell("dn");
                let dn_clean = dn_rx.as_ref().map(|rx| rx.replace(&dn_s, "").to_string()).unwrap_or(dn_s);
                let dn = str_num(&dn_clean.replacen(',', ".", 1));
                let weight = str_num(&cell("weight").replacen(',', ".", 1));
                let row = json!({
                    "name": cell("name"),
                    "dn": crate::js::jn(dn),
                    "od": crate::js::jn(len("od")),
                    "wall": crate::js::jn(len("wall")),
                    "id": crate::js::jn(len("id")),
                    "pn": cell("pn"),
                    "weight": crate::js::jn(weight),
                });
                if let Some(a) = raw.get_mut("sizes").and_then(J::as_array_mut) {
                    a.push(row);
                }
            }
        }
    }
    let Some(_) = cols else { return Err(err("mep.spec.err.columns", &[])) };
    let sizes_empty = raw.get("sizes").and_then(J::as_array).is_none_or(Vec::is_empty);
    if sizes_empty {
        return Err(err("mep.spec.err.norows", &[]));
    }
    let no_name = raw.get("name").and_then(J::as_str).is_none_or(str::is_empty);
    if no_name {
        raw.insert("name".into(), J::String("Imported spec".into()));
    }
    let c = clean_spec(&J::Object(raw))?;
    Ok((c, notes))
}

/// Starter spec data (`pipe-specs-data.js`), embedded as the release's JSON.
pub fn starter_specs() -> Vec<J> {
    serde_json::from_str::<Vec<J>>(include_str!("pipe_specs_data.json")).unwrap_or_default()
}

/// `starterSpec(key)`: a fresh raw spec with `check: true`.
pub fn starter_spec(key: &str) -> Option<J> {
    let list = starter_specs();
    let mut s = list.into_iter().find(|s| s.get("builtin").and_then(J::as_str) == Some(key))?;
    if let Some(o) = s.as_object_mut() {
        o.insert("check".into(), J::Bool(true));
    }
    Some(s)
}

/// A pipe size as `specPipeSize` gives it (inches for the table fields, mm for the `*Mm` ones).
#[derive(Debug, Clone, PartialEq)]
pub struct SpecPipeSize {
    pub mat: String,
    pub cls: String,
    pub size: String,
    pub od: f64,
    pub wall: f64,
    pub id: f64,
    pub od_mm: f64,
    pub wall_mm: f64,
    pub id_mm: f64,
    pub dn: f64,
    pub nps: f64,
    pub label: String,
    pub metric: bool,
    pub spec: String,
    pub roughness_mm: Option<f64>,
    pub pn: String,
    pub weight: Option<f64>,
}

/// The specs in force for one model (the JS module's `setModelSpecs` / `setSystemSpecs` state).
#[derive(Debug, Clone, Default)]
pub struct SpecRegistry {
    pub list: Vec<PipeSpec>,
    pub system_spec: BTreeMap<String, String>,
    pub version: u64,
}

impl SpecRegistry {
    pub fn new() -> SpecRegistry {
        SpecRegistry::default()
    }
    pub fn set_model_specs(&mut self, raw: &[J]) -> Vec<PipeSpec> {
        let mut next: Vec<PipeSpec> = Vec::new();
        for r in raw.iter().take(LIMIT_SPECS) {
            if let Ok(s) = clean_spec(r)
                && !next.iter().any(|x| x.id == s.id)
            {
                next.push(s);
            }
        }
        self.list = next;
        self.version = self.version.saturating_add(1);
        self.list.clone()
    }
    pub fn spec_by_id(&self, id: &str) -> Option<&PipeSpec> {
        self.list.iter().find(|s| s.id == id)
    }
    pub fn is_spec_material(mat: &str) -> bool {
        mat.starts_with(SPEC_PREFIX)
    }
    pub fn spec_material(id: &str) -> String {
        format!("{SPEC_PREFIX}{id}")
    }
    pub fn spec_of_material(&self, mat: &str) -> Option<&PipeSpec> {
        if Self::is_spec_material(mat) { self.spec_by_id(mat.strip_prefix(SPEC_PREFIX).unwrap_or("")) } else { None }
    }
    pub fn spec_sizes_for(&self, mat: &str) -> Vec<String> {
        self.spec_of_material(mat).map(|s| s.sizes.iter().map(|x| x.name.clone()).collect()).unwrap_or_default()
    }
    pub fn spec_pipe_size(&self, mat: &str, size: &str) -> Option<SpecPipeSize> {
        let spec = self.spec_of_material(mat)?;
        let s = spec.sizes.iter().find(|x| x.name == size)?;
        let dn = s.dn.unwrap_or(s.od);
        Some(SpecPipeSize {
            mat: mat.to_string(),
            cls: String::new(),
            size: s.name.clone(),
            od: s.od / IN,
            wall: s.wall / IN,
            id: s.id / IN,
            od_mm: s.od,
            wall_mm: s.wall,
            id_mm: s.id,
            dn,
            nps: dn / IN,
            label: s.name.clone(),
            metric: true,
            spec: spec.id.clone(),
            roughness_mm: spec.roughness,
            pn: s.pn.clone(),
            weight: s.weight,
        })
    }
    pub fn spec_bend_radius(&self, spec_id: &str, od_inches: f64) -> f64 {
        self.spec_by_id(spec_id).map_or(1.5, |s| s.elbow) * od_inches
    }
    pub fn spec_stamp(&self, id: &str) -> String {
        match self.spec_by_id(id) {
            Some(s) => {
                let mut parts = vec![num_str(s.elbow), s.material.clone(), s.name.clone(), s.colour.clone()];
                for x in &s.sizes {
                    parts.push(format!("{}={}/{}", x.name, num_str(x.od), num_str(x.wall)));
                }
                parts.join(";")
            }
            None => String::new(),
        }
    }
    pub fn set_system_specs(&mut self, map: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        self.version = self.version.saturating_add(1);
        let key_rx = regex::Regex::new(r"^[a-z]{1,12}$").ok();
        for (k, v) in map {
            let key_ok = key_rx.as_ref().is_some_and(|rx| rx.is_match(k));
            if key_ok && self.spec_by_id(v).is_some() {
                out.insert(k.clone(), v.clone());
            }
        }
        self.system_spec = out.clone();
        out
    }
    pub fn system_specs(&self) -> BTreeMap<String, String> {
        self.system_spec.clone()
    }
    pub fn system_spec(&self, system: &str) -> Option<&PipeSpec> {
        let id = self.system_spec.get(system)?;
        let s = self.spec_by_id(id)?;
        (!s.sizes.is_empty()).then_some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_json_round_trip_and_errors() {
        let csv = "# name: Site tube A\n# standard: Company spec PS-12 rev C\n# material: Stainless 316L\n# joint: orbital\n# roughness: 0.0008 mm\n# elbow: 1.5\nSize;DN;OD;Wall;Pressure\nDN10;10;13;1,5;PN16\nDN15;15;19;1.5;PN16\nDN25;25;29;1.5;PN16\nDN50;50;53;1.5;PN10\n";
        let (spec, notes) = spec_from_csv(csv, "mm", "").unwrap();
        assert!(notes.is_empty());
        assert_eq!(spec.id, "site-tube-a");
        assert_eq!(spec.sizes.len(), 4);
        assert_eq!(spec.standard, "Company spec PS-12 rev C");
        assert_eq!(spec.material, "Stainless 316L");
        assert_eq!(spec.joint, "orbital");
        assert_eq!(spec.roughness, Some(0.0008));
        let s15 = spec.sizes.iter().find(|z| z.name == "DN15").unwrap();
        assert_eq!((s15.od, s15.wall, s15.id, s15.dn, s15.pn.as_str()), (19.0, 1.5, 16.0, Some(15.0), "PN16"));
        let (inch, _) =
            spec_from_csv("Size,OD (in),Wall (in)\n1/2\",0.5,0.065\n1\",1,0.065\n2\",2 in,1.65 mm\n", "mm", "Inch tube").unwrap();
        let s0 = inch.sizes.first().unwrap();
        assert!((s0.od - 12.7).abs() < 1e-9 && (s0.wall - 1.651).abs() < 1e-9);
        let s2 = inch.sizes.get(2).unwrap();
        assert!((s2.od - 50.8).abs() < 1e-9 && s2.wall == 1.65);
        let (by_id, _) = spec_from_csv("Size\tOD\tID\nA\t20\t16\n", "mm", "By ID").unwrap();
        let row = by_id.sizes.first().unwrap();
        assert_eq!((row.wall, row.id), (2.0, 16.0));
        assert_eq!(spec_from_csv("Size,OD\nA,20\n", "mm", "x").unwrap_err().key, "mep.spec.err.columns");
        assert_eq!(spec_from_csv("Size,OD,Wall\n", "mm", "x").unwrap_err().key, "mep.spec.err.norows");
        assert_eq!(spec_from_csv("Size,OD,Wall\nA,20,12\n", "mm", "x").unwrap_err().key, "mep.spec.err.wall");
        assert_eq!(spec_from_csv("Size,OD,Wall\nA,20,2\nA,25,2\n", "mm", "x").unwrap_err().key, "mep.spec.err.dupsize");
        assert_eq!(spec_from_csv("Size,OD,Wall,ID\nA,20,2,10\n", "mm", "x").unwrap_err().key, "mep.spec.err.idwall");
        let (back, _) = spec_from_csv(&spec_to_csv(&spec), "mm", "").unwrap();
        assert_eq!(back, spec);
        let (js, errors) = specs_from_json(&spec_to_json_text(&spec));
        assert_eq!(errors.len(), 0);
        assert_eq!(js.first(), Some(&spec));
        let (set, errors) = specs_from_json(&specs_to_json_text(&[spec.clone(), inch.clone()]));
        assert_eq!(set.len(), 2);
        assert_eq!(errors.len(), 0);
        assert_eq!(specs_from_json("{nope").1.first().map(|e| e.key), Some("mep.spec.err.json"));
        let bad = specs_from_json(&json!({"name": "bad", "sizes": [{"name": "A", "od": -1, "wall": 1}]}).to_string());
        assert_eq!(bad.1.first().map(|e| e.key), Some("mep.spec.err.od"));
        let dup = duplicate_spec(&spec, &["site-tube-a".into(), "site-tube-a-copy".into()], " (copy)");
        assert_ne!(dup.id, spec.id);
        assert_ne!(dup.id, "site-tube-a-copy");
        assert_eq!(dup.name, "Site tube A (copy)");
        assert_eq!(dup.sizes.len(), 4);
        let ns = new_spec("", &["spec".into()]);
        assert!(ns.sizes.is_empty());
        assert_eq!(new_spec("", &["new-spec".into()]).id, "new-spec-2");
    }

    #[test]
    fn starter_data_and_registry() {
        fn clean_starter(key: &str) -> PipeSpec {
            let raw = starter_spec(key).unwrap();
            clean_spec(&raw).unwrap()
        }
        let st = starter_specs();
        assert_eq!(st.len(), 13);
        for s in &st {
            let builtin = s.get("builtin").and_then(J::as_str).unwrap_or("");
            let raw = starter_spec(builtin).unwrap();
            let clean = clean_spec(&raw).unwrap();
            assert!(clean.check);
            assert_eq!(clean.roughness, None);
            assert!(clean.sizes.len() >= 9);
            for (i, z) in clean.sizes.iter().enumerate() {
                assert!(z.od - 2.0 * z.wall > 0.0);
                if i > 0 {
                    assert!(z.od >= clean.sizes.get(i - 1).unwrap().od);
                }
            }
            let src = s.get("source").and_then(J::as_object).unwrap();
            assert!(src.get("url").and_then(J::as_str).is_some_and(|u| u.starts_with("https://")));
            assert!(src.get("fetched").and_then(J::as_str).is_some_and(|f| f.len() == 10));
        }
        let bpe = clean_starter("asme-bpe-tube");
        let row = |spec: &PipeSpec, n: &str| spec.sizes.iter().find(|z| z.name == n).map(|z| (z.od, z.wall));
        assert_eq!(bpe.sizes.len(), 11);
        assert_eq!(row(&bpe, "1/4\""), Some((6.35, 0.89)));
        assert_eq!(row(&bpe, "1\""), Some((25.4, 1.65)));
        assert_eq!(row(&bpe, "6\""), Some((152.4, 2.77)));
        let din = clean_starter("en-10357-a");
        assert_eq!(din.sizes.len(), 13);
        assert_eq!(row(&din, "DN50"), Some((53.0, 1.5)));
        let en_m = clean_starter("en-10255-m");
        assert_eq!(row(&en_m, "DN150"), Some((165.1, 5.0)));
        let sch = clean_starter("steel-sch40-nps");
        assert_eq!(row(&sch, "4\""), Some((114.3, 6.02)));
        assert!(row(&sch, "10\"").is_none());
        let pe = clean_starter("pe100-sdr11");
        assert_eq!(row(&pe, "d110"), Some((110.0, 10.0)));

        let (spec, _) = spec_from_csv("# name: Site tube A\n# standard: Company spec PS-12 rev C\n# material: Stainless 316L\n# joint: orbital\n# roughness: 0.0008 mm\nSize;DN;OD;Wall;Pressure\nDN10;10;13;1,5;PN16\nDN15;15;19;1.5;PN16\nDN25;25;29;1.5;PN16\nDN50;50;53;1.5;PN10\n", "mm", "").unwrap();
        let mut reg = SpecRegistry::new();
        let list = reg.set_model_specs(&[spec_value(&spec), starter_spec("asme-bpe-tube").unwrap()]);
        assert_eq!(list.len(), 2);
        let mat = SpecRegistry::spec_material("site-tube-a");
        assert!(SpecRegistry::is_spec_material(&mat));
        assert_eq!(reg.spec_sizes_for(&mat), vec!["DN10", "DN15", "DN25", "DN50"]);
        let p = reg.spec_pipe_size(&mat, "DN25").unwrap();
        assert!((p.od * 25.4 - 29.0).abs() < 1e-9 && (p.id_mm - 26.0).abs() < 1e-9 && p.label == "DN25" && p.spec == "site-tube-a");
        assert!(reg.spec_pipe_size(&mat, "2").is_none());
        assert!((reg.spec_bend_radius("site-tube-a", p.od) * 25.4 - 1.5 * 29.0).abs() < 1e-6);
        let mut sys = BTreeMap::new();
        sys.insert("chw".into(), "site-tube-a".into());
        sys.insert("hw".into(), "nope".into());
        let out = reg.set_system_specs(&sys);
        assert_eq!(out.len(), 1);
        assert_eq!(reg.system_spec("chw").map(|s| s.id.as_str()), Some("site-tube-a"));
        assert!(reg.system_spec("hw").is_none());
        assert!(reg.set_model_specs(&[]).is_empty());
        assert!((length_mm("1-1/2\"", "mm") - 38.1).abs() < 1e-9);
        assert_eq!(length_mm("2 in", "mm"), 50.8);
        assert!(length_mm("x", "mm").is_nan());
    }
}

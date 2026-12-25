//! hatch-patterns.js — the project's own hatch patterns (MW.658): line families read from and written to .pat files, used
//! by hatch regions (drafting.js) and material cut fills. No DOM (the JavaScript 0.16.0 `app/hatch-patterns.js`).
//! The .pat reader, writer and line clipper are CadCraft's (the draftkit `patfile.js`, `hatch-lib.js` and `hatch.js`'s
//! `clipFamilies`).
//!
//!   A pattern: { name, description, lines: [{ angle (degrees), x, y, dx, dy, dashes: [] }] }, sizes in millimetres at scale 1.
//!   readPatterns(w) / writePatterns(w, list)     property set CadCraft_HatchPatterns on IfcProject
//!   fromPat(text, unit) → { patterns, skipped }  toPat(list, unit) → text      unit 'mm' | 'in': what the file's numbers are in
//!   patKey(name) = 'pat:NAME'  isPatKey(v)  nameOfKey(v)
//!   patSegments(outer, holes, lines, scale) → [x1, y1, x2, y2, …]   clipped to the region; too dense → coarser
//!   patScale(lines, viewScale) → a pattern under 50 mm is a paper pattern (times the view's scale), a larger one is real size (1)
//!   swatchSvg(lines, size, color) → SVG text

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::{Map, Value as J};

use crate::api::{JsErr, R};
use crate::draw::writer::{Row, W, key_err, row};
use crate::js;
use crate::wapi::P;

/// `PATTERN_PSET`
pub const PATTERN_PSET: &str = "CadCraft_HatchPatterns";
/// `MAX_PATTERNS`
pub const MAX_PATTERNS: usize = 200;
const MAX_LINES: usize = 64;
const MAX_DASHES: usize = 32;
const MAX_SEGS: usize = 30000;
const MAX_FILE: usize = 4_000_000;
const MAX_PARSE_PATTERNS: usize = 2000;
const MAX_HATCH_LINES: usize = 6000;

fn fail(key: &str) -> JsErr {
    key_err(key)
}

/// One line family of a project pattern: angle in degrees, origin x / y, offset dx / dy, dashes.
#[derive(Clone, Debug, PartialEq)]
pub struct PatLine {
    pub angle: f64,
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
    pub dashes: Vec<f64>,
}

/// A project hatch pattern: `{ name, description, lines }`.
#[derive(Clone, Debug, PartialEq)]
pub struct PatPattern {
    pub name: String,
    pub description: String,
    pub lines: Vec<PatLine>,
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

fn js_trim(s: &str) -> &str {
    s.trim()
}

/// `NAME_RE`: `^[^,\s;*]{1,31}$`
fn name_re() -> &'static regex::Regex {
    static RE: OnceLock<Option<regex::Regex>> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"^[^,\s;*]{1,31}$").ok()).as_ref().expect("name regex")
}

/// `isPatName(n)`
pub fn is_pat_name(n: &str) -> bool {
    name_re().is_match(n)
}
/// `patKey(name)` = `'pat:NAME'`
pub fn pat_key(name: &str) -> String {
    format!("pat:{name}")
}
/// `isPatKey(v)`: a string `pat:NAME` with a valid name.
pub fn is_pat_key(v: &str) -> bool {
    v.strip_prefix("pat:").is_some_and(is_pat_name)
}
/// `nameOfKey(v)`: `String(v).slice(4)`
pub fn name_of_key(v: &str) -> String {
    v.chars().skip(4).collect()
}

fn space_runs(s: &str) -> String {
    static RE: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"\s+").ok());
    match re.as_ref() {
        Some(r) => r.replace_all(s, " ").into_owned(),
        None => s.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

/// `cleanPattern(p)`: name upper-cased with whitespace to `_`, 1..64 finite lines with a real spacing across.
pub fn clean_pattern(p: &J) -> R<PatPattern> {
    let name = js::slice16(&space_runs(js_trim(&string_of(p.get("name")))).to_uppercase(), 31);
    if !is_pat_name(&name) {
        return Err(fail("pat.err.name"));
    }
    let Some(J::Array(items)) = p.get("lines") else { return Err(fail("pat.err.lines")) };
    if items.is_empty() || items.len() > MAX_LINES {
        return Err(fail("pat.err.lines"));
    }
    let mut lines = Vec::with_capacity(items.len());
    for item in items {
        let angle = number_of(item.get("angle"));
        let x = number_of(item.get("x"));
        let y = number_of(item.get("y"));
        let dx = number_of(item.get("dx"));
        let dy = number_of(item.get("dy"));
        let dashes: Vec<f64> = match item.get("dashes") {
            Some(J::Array(a)) => a.iter().map(|v| number_of(Some(v))).collect(),
            Some(v) if v.is_null() => Vec::new(),
            None => Vec::new(),
            Some(_) => return Err(fail("pat.err.lines")),
        };
        if !(angle.is_finite() && x.is_finite() && y.is_finite() && dx.is_finite() && dy.is_finite())
            || !dashes.iter().all(|d| d.is_finite())
            || !(dy.abs() > 1e-9)
            || dashes.len() > MAX_DASHES
        {
            return Err(fail("pat.err.lines"));
        }
        lines.push(PatLine { angle, x, y, dx, dy, dashes });
    }
    let raw_desc = string_of(p.get("description"));
    let desc_clean: String = raw_desc.chars().map(|c| if c == '\r' || c == '\n' { ' ' } else { c }).collect();
    let desc_clean = space_runs(js_trim(&desc_clean));
    let description = js::slice16(&desc_clean, 120);
    Ok(PatPattern { name, description, lines })
}

fn pattern_to_json(p: &PatPattern) -> J {
    let mut m = Map::new();
    m.insert("name".into(), J::String(p.name.clone()));
    m.insert("description".into(), J::String(p.description.clone()));
    m.insert(
        "lines".into(),
        J::Array(
            p.lines
                .iter()
                .map(|l| {
                    let mut lm = Map::new();
                    lm.insert("angle".into(), js::jn(l.angle));
                    lm.insert("x".into(), js::jn(l.x));
                    lm.insert("y".into(), js::jn(l.y));
                    lm.insert("dx".into(), js::jn(l.dx));
                    lm.insert("dy".into(), js::jn(l.dy));
                    lm.insert("dashes".into(), J::Array(l.dashes.iter().map(|d| js::jn(*d)).collect()));
                    J::Object(lm)
                })
                .collect(),
        ),
    );
    J::Object(m)
}

/// Read the properties of a scoped record pset (`readRecordPset` of record-contract.js): one set only, one property
/// per name, or an error.
fn read_record_pset(w: &mut W<'_>, id: f64, name: &str) -> Result<Option<HashMap<String, P>>, ()> {
    let defs = w.defs(id).map_err(|_| ())?;
    let mut sets = Vec::new();
    for (def, _rel) in defs {
        if let Ok(Some(l)) = w.line(def)
            && l.a("Name").val_str().as_deref() == Some(name)
        {
            sets.push(l);
        }
    }
    if sets.len() > 1 {
        return Err(());
    }
    let Some(ps) = sets.first() else { return Ok(None) };
    let mut props: HashMap<String, P> = HashMap::new();
    for h in ps.a("HasProperties").hrefs() {
        let l = w.line(h).map_err(|_| ())?.ok_or(())?;
        let nm = l.a("Name").val();
        let Some(ns) = nm.as_str() else { return Err(()) };
        let ns = ns.into_owned();
        if props.contains_key(&ns) {
            return Err(());
        }
        props.insert(ns, l.a("NominalValue").val());
    }
    Ok(Some(props))
}

fn parse_record(raw: &str) -> Result<J, ()> {
    let Ok(value) = serde_json::from_str::<J>(raw) else { return Err(()) };
    let J::Object(ref o) = value else { return Err(()) };
    // readPatterns passes legacy = false: only version 1 is accepted.
    if o.get("version").and_then(J::as_f64) != Some(1.0) {
        return Err(());
    }
    Ok(value)
}

/// `readPatterns(w)`: the project's patterns (`CadCraft_HatchPatterns` on IfcProject); an empty list when it has none.
/// A damaged or newer record is a refusal (the caller draws the diagonal, as the JS does).
pub fn read_patterns(w: &mut W<'_>) -> R<Vec<PatPattern>> {
    let Some(project) = w.ids("IFCPROJECT").into_iter().next() else { return Ok(Vec::new()) };
    let ps = read_record_pset(w, project, PATTERN_PSET).map_err(|()| fail("contract.patterns"))?;
    let Some(ps) = ps else { return Ok(Vec::new()) };
    let raw = match ps.get("Library") {
        Some(v) => v.string(),
        None => String::new(),
    };
    let doc = parse_record(&raw).map_err(|()| fail("contract.patterns"))?;
    let Some(J::Array(items)) = doc.get("patterns") else { return Err(fail("contract.patterns")) };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(clean_pattern(item).map_err(|_| fail("contract.patterns"))?);
    }
    Ok(out)
}

/// `writePatterns(w, list)`: the project's patterns written to `CadCraft_HatchPatterns` (a duplicate name or too many
/// is refused).
pub fn write_patterns(w: &mut W<'_>, list: &[J]) -> R<()> {
    let mut clean = Vec::with_capacity(list.len());
    for p in list {
        clean.push(clean_pattern(p)?);
    }
    if clean.len() > MAX_PATTERNS {
        return Err(fail("pat.err.many"));
    }
    let mut seen = std::collections::HashSet::new();
    for p in &clean {
        if !seen.insert(p.name.clone()) {
            return Err(fail("pat.err.dup"));
        }
    }
    let Some(project) = w.ids("IFCPROJECT").into_iter().next() else { return Err(fail("pat.err.noproject")) };
    let mut doc = Map::new();
    doc.insert("version".into(), J::from(1));
    doc.insert("patterns".into(), J::Array(clean.iter().map(pattern_to_json).collect()));
    let text = J::Object(doc).to_string();
    w.upsert_pset(project, PATTERN_PSET, &[row("Library", "IFCTEXT", P::s(&text))])?;
    Ok(())
}

fn times(lines: &[PatLine], k: f64) -> Vec<PatLine> {
    if k == 1.0 {
        return lines.to_vec();
    }
    lines
        .iter()
        .map(|f| PatLine {
            angle: f.angle,
            x: f.x * k,
            y: f.y * k,
            dx: f.dx * k,
            dy: f.dy * k,
            dashes: f.dashes.iter().map(|d| d * k).collect(),
        })
        .collect()
}

/// `parsePat(text)` of `draftkit/patfile.js`: `{ patterns, skipped }`.
fn parse_pat(text: &str) -> (Vec<PatPattern>, usize) {
    let mut patterns: Vec<PatPattern> = Vec::new();
    let mut skipped = 0usize;
    if text.chars().count() > MAX_FILE {
        return (patterns, skipped);
    }
    let mut cur: Option<(String, String, Vec<PatLine>, bool)> = None;
    let close = |cur: &mut Option<(String, String, Vec<PatLine>, bool)>, patterns: &mut Vec<PatPattern>, skipped: &mut usize| {
        if let Some((name, description, lines, bad)) = cur.take() {
            if !lines.is_empty() && lines.len() <= MAX_LINES && !bad {
                patterns.push(PatPattern { name, description, lines });
            } else {
                *skipped += 1;
            }
        }
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines_iter: Vec<String> = Vec::new();
    {
        let mut start = 0usize;
        let bytes = text.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'\r' || bytes[i] == b'\n' {
                lines_iter.push(text[start..i].to_string());
                if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 1;
                }
                start = i + 1;
            }
            i += 1;
        }
        lines_iter.push(text[start..].to_string());
    }
    for raw in lines_iter {
        let no_comment = match raw.find(';') {
            Some(i) => &raw[..i],
            None => raw.as_str(),
        };
        let line = js_trim(no_comment).to_string();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('*') {
            close(&mut cur, &mut patterns, &mut skipped);
            if patterns.len() >= MAX_PARSE_PATTERNS {
                break;
            }
            // `^\*\s*([^,\s]+)\s*(?:,\s*(.*))?$`: a name without comma / whitespace, then an optional description
            static HEAD: OnceLock<Option<regex::Regex>> = OnceLock::new();
            let re = HEAD.get_or_init(|| regex::Regex::new(r"^\*\s*([^,\s]+)\s*(?:,\s*(.*))?$").ok());
            match re.as_ref().and_then(|r| r.captures(&line)) {
                Some(cap) => {
                    let name = cap.get(1).map_or("", |m| m.as_str());
                    let desc = cap.get(2).map_or("", |m| m.as_str());
                    cur = Some((js::slice16(&name.to_uppercase(), 31), js::slice16(js_trim(desc), 120), Vec::new(), false));
                }
                None => cur = Some((String::new(), String::new(), Vec::new(), true)),
            }
            continue;
        }
        let Some((_, _, ref mut lines, ref mut bad)) = cur else { continue };
        let parts: Vec<&str> = line.split(',').map(js_trim).collect();
        if parts.len() < 5 || parts.iter().any(|s| s.is_empty()) {
            *bad = true;
            continue;
        }
        let vals: Vec<f64> = parts.iter().map(|s| js::str_num(s)).collect();
        if !vals.iter().all(|v| v.is_finite()) || vals.len() - 5 > MAX_DASHES {
            *bad = true;
            continue;
        }
        let angle = vals[0];
        let x = vals[1];
        let y = vals[2];
        let dx = vals[3];
        let dy = vals[4];
        if !(dy.abs() > 1e-12) {
            *bad = true;
            continue;
        }
        lines.push(PatLine { angle, x, y, dx, dy, dashes: vals[5..].to_vec() });
    }
    close(&mut cur, &mut patterns, &mut skipped);
    (patterns, skipped)
}

/// `fromPat(text, unit)` → `{ patterns, skipped }`: `unit` is `'mm'` or `'in'` (what the file's numbers are in).
pub fn from_pat(text: &str, unit: &str) -> (Vec<PatPattern>, usize) {
    let (r, mut skipped) = parse_pat(text);
    let k = if unit == "in" { 25.4 } else { 1.0 };
    let mut patterns = Vec::new();
    for p in r {
        let scaled = PatPattern { name: p.name, description: p.description, lines: times(&p.lines, k) };
        let j = pattern_to_json(&scaled);
        match clean_pattern(&j) {
            Ok(c) => patterns.push(c),
            Err(_) => skipped += 1,
        }
    }
    (patterns, skipped)
}

fn clean_pat_text(s: &str) -> String {
    let replaced: String = s.chars().map(|c| if c == '\r' || c == '\n' || c == ',' { ' ' } else { c }).collect();
    js_trim(&replaced).to_string()
}

fn n9(v: f64) -> String {
    js::num_str(js::round(v * 1e9) / 1e9)
}

/// `toPatText(name, description, lines)`: a `.pat` text that round-trips through `fromPat`.
pub fn to_pat_text(name: &str, description: &str, lines: &[PatLine]) -> String {
    let raw = space_runs(&clean_pat_text(name).to_uppercase()).replace(' ', "_");
    let nm = {
        let s = js::slice16(&raw, 31);
        if s.is_empty() { "USER".to_string() } else { s }
    };
    let desc = clean_pat_text(description);
    let mut out = vec![format!("*{}{}", nm, if desc.is_empty() { String::new() } else { format!(", {desc}") })];
    for f in lines {
        let mut parts = vec![n9(f.angle), n9(f.x), n9(f.y), n9(f.dx), n9(f.dy)];
        parts.extend(f.dashes.iter().map(|d| n9(*d)));
        out.push(parts.join(", "));
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// `toPat(list, unit)` → text: each pattern written at `unit` (`'in'` divides the millimetre sizes by 25.4).
pub fn to_pat(list: &[PatPattern], unit: &str) -> String {
    let k = if unit == "in" { 1.0 / 25.4 } else { 1.0 };
    list.iter().map(|p| to_pat_text(&p.name, &p.description, &times(&p.lines, k))).collect::<Vec<_>>().join("\n")
}

/// `patternExtent(lines)`: the pattern's own size (the largest spacing, offset or dash cycle).
pub fn pattern_extent(lines: &[PatLine]) -> f64 {
    let mut m = 0.0f64;
    for f in lines {
        let cyc: f64 = f.dashes.iter().map(|d| d.abs()).sum();
        let dy = if f.dy.is_finite() { f.dy.abs() } else { 0.0 };
        let dx = if f.dx.is_finite() { f.dx.abs() } else { 0.0 };
        m = js::max(m, js::max(dy, js::max(dx, cyc)));
    }
    m
}

/// `patScale(lines, viewScale)`: a pattern under 50 mm is a paper pattern (times the view's scale), a larger one real size.
pub fn pat_scale(lines: &[PatLine], view_scale: f64) -> f64 {
    if pattern_extent(lines) < 50.0 { view_scale } else { 1.0 }
}

/// A hatch primitive (a line; `k` is always `'L'`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prim {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

fn seg(ox: f64, oy: f64, ux: f64, uy: f64, t0: f64, t1: f64) -> Prim {
    Prim { x1: ox + ux * t0, y1: oy + uy * t0, x2: ox + ux * t1, y2: oy + uy * t1 }
}
fn dot(ox: f64, oy: f64, ux: f64, uy: f64, t: f64, period: f64) -> Prim {
    seg(ox, oy, ux, uy, t - period * 0.02, t + period * 0.02)
}

/// `clipFamilies(fams, loops)` of draftkit/hatch.js: line families clipped even-odd to flat loops.
fn clip_families(fams: &[PatLine], loops: &[Vec<f64>]) -> Option<Vec<Prim>> {
    let mut edges: Vec<[f64; 4]> = Vec::new();
    for l in loops {
        let n = l.len() / 2;
        if n < 3 {
            continue;
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let (x1, y1, x2, y2) = (l[2 * i], l[2 * i + 1], l[2 * j], l[2 * j + 1]);
            if x1 != x2 || y1 != y2 {
                edges.push([x1, y1, x2, y2]);
            }
        }
    }
    if edges.is_empty() {
        return None;
    }
    let mut out: Vec<Prim> = Vec::new();
    let mut line_count: i64 = 0;
    for f in fams {
        let a = f.angle * std::f64::consts::PI / 180.0;
        let (ux, uy) = (a.cos(), a.sin());
        let (nx, ny) = (-uy, ux);
        let dy = f.dy;
        if !(dy.abs() > 1e-12) {
            continue;
        }
        let mut n_min = f64::INFINITY;
        let mut n_max = f64::NEG_INFINITY;
        for e in &edges {
            for (x, y) in [(e[0], e[1]), (e[2], e[3])] {
                let v = (x - f.x) * nx + (y - f.y) * ny;
                if v < n_min {
                    n_min = v;
                }
                if v > n_max {
                    n_max = v;
                }
            }
        }
        let k0 = (js::min(n_min / dy, n_max / dy) - 1e-9).ceil();
        let k1 = (js::max(n_min / dy, n_max / dy) + 1e-9).floor();
        if !k0.is_finite() || !k1.is_finite() {
            return None;
        }
        line_count += (k1 - k0 + 1.0).max(0.0) as i64;
        if line_count > MAX_HATCH_LINES as i64 {
            return None;
        }
        let period: f64 = f.dashes.iter().map(|d| d.abs()).sum();
        let mut k = k0;
        let mut k_guard = 0;
        while k <= k1 && k_guard < 2_000_000 {
            let ox = f.x + k * (f.dx * ux + dy * nx);
            let oy = f.y + k * (f.dx * uy + dy * ny);
            let mut ts: Vec<f64> = Vec::new();
            for e in &edges {
                let d1 = (e[0] - ox) * nx + (e[1] - oy) * ny;
                let d2 = (e[2] - ox) * nx + (e[3] - oy) * ny;
                if (d1 > 0.0) == (d2 > 0.0) {
                    continue;
                }
                let tt = d1 / (d1 - d2);
                let px = e[0] + (e[2] - e[0]) * tt;
                let py = e[1] + (e[3] - e[1]) * tt;
                ts.push((px - ox) * ux + (py - oy) * uy);
            }
            if ts.len() >= 2 {
                ts.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
                let mut i = 0usize;
                while i + 1 < ts.len() {
                    let t0 = ts[i];
                    let t1 = ts[i + 1];
                    if t1 - t0 >= 1e-12 {
                        if f.dashes.is_empty() || !(period > 1e-12) {
                            out.push(seg(ox, oy, ux, uy, t0, t1));
                        } else {
                            let mut start = (t0 / period).floor() * period;
                            let mut guard = 0;
                            while start < t1 && guard < 2_000_000 {
                                let mut p = start;
                                for d in &f.dashes {
                                    let len = d.abs();
                                    if *d > 0.0 || *d == 0.0 {
                                        let a0 = js::max(p, t0);
                                        let a1 = js::min(p + if *d == 0.0 { 0.0 } else { len }, t1);
                                        if if *d == 0.0 { p >= t0 && p <= t1 } else { a1 > a0 } {
                                            out.push(if *d == 0.0 { dot(ox, oy, ux, uy, p, period) } else { seg(ox, oy, ux, uy, a0, a1) });
                                        }
                                    }
                                    p += len;
                                }
                                if out.len() > MAX_SEGS {
                                    return None;
                                }
                                start += period;
                                guard += 1;
                            }
                        }
                    }
                    i += 2;
                }
            }
            if out.len() > MAX_SEGS {
                return None;
            }
            k += 1.0;
            k_guard += 1;
        }
    }
    Some(out)
}

/// The pattern's line families as hatchLines draws them: the `.pat` definition turned by `pangle` (radians) and scaled
/// by `pscale` (patternFamilies of draftkit/hatch.js for a `patdef`).
fn pattern_families(patdef: &[PatLine], pscale: f64, pangle: f64) -> Vec<PatLine> {
    let turn = pangle;
    let c = turn.cos();
    let s = turn.sin();
    let sc = if pscale > 0.0 { pscale } else { 1.0 };
    let k = sc;
    patdef
        .iter()
        .map(|f| PatLine {
            angle: f.angle + turn * 180.0 / std::f64::consts::PI,
            x: (f.x * c - f.y * s) * k,
            y: (f.x * s + f.y * c) * k,
            dx: f.dx * k,
            dy: f.dy * k,
            dashes: f.dashes.iter().map(|d| d * k).collect(),
        })
        .collect()
}

/// `patSegments(outer, holes, lines, scale)`: the pattern's strokes clipped to the region; a pattern too dense for the
/// region is drawn coarser (scale doubled up to 30 times), else empty.
pub fn pat_segments(outer: &[[f64; 2]], holes: &[Vec<[f64; 2]>], lines: &[PatLine], scale: f64) -> Vec<f64> {
    if outer.len() < 3 || lines.is_empty() {
        return Vec::new();
    }
    let mut loops: Vec<Vec<f64>> = Vec::with_capacity(1 + holes.len());
    loops.push(outer.iter().flat_map(|p| [p[0], p[1]]).collect());
    for h in holes {
        loops.push(h.iter().flat_map(|p| [p[0], p[1]]).collect());
    }
    let mut k = if scale > 0.0 { scale } else { 1.0 };
    for _ in 0..30 {
        let fams = pattern_families(lines, k, 0.0);
        if let Some(prims) = clip_families(&fams, &loops)
            && prims.len() <= MAX_SEGS
        {
            let mut out = Vec::with_capacity(prims.len() * 4);
            for p in prims {
                out.push(p.x1);
                out.push(p.y1);
                out.push(p.x2);
                out.push(p.y2);
            }
            return out;
        }
        k *= 2.0;
    }
    Vec::new()
}

/// `previewPrims(lines, size)` → `{ prims, scale, size }`: the pattern in a square of side `size`.
pub fn preview_prims(lines: &[PatLine], size: f64) -> (Vec<Prim>, f64, f64) {
    if lines.is_empty() {
        return (Vec::new(), 1.0, size);
    }
    let ext = pattern_extent(lines);
    let scale = if ext > 0.0 { ((size / 4.0) / ext).clamp(1e-6, 1e6) } else { 1.0 };
    let loop_flat = vec![0.0, 0.0, size, 0.0, size, size, 0.0, size];
    let fams = pattern_families(lines, scale, 0.0);
    let prims = clip_families(&fams, &[loop_flat]).unwrap_or_default();
    (prims, scale, size)
}

/// `swatchSvg(lines, size, color)`: the pattern in a square, a few repeats across (y turned over).
pub fn swatch_svg(lines: &[PatLine], size: f64, color: &str) -> String {
    let (prims, _, _) = preview_prims(lines, 100.0);
    let n = |v: f64| js::round(v * 100.0) / 100.0;
    let take = prims.len().min(3000);
    let d: String = prims[..take]
        .iter()
        .map(|s| {
            format!("M{} {}L{} {}", js::num_str(n(s.x1)), js::num_str(n(100.0 - s.y1)), js::num_str(n(s.x2)), js::num_str(n(100.0 - s.y2)))
        })
        .collect();
    static INK: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let re = INK.get_or_init(|| regex::Regex::new(r"(?i)^#[0-9a-f]{6}$").ok());
    let ink = if re.as_ref().is_some_and(|r| r.is_match(color)) { color } else { "#222222" };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 100 100\"><path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/></svg>",
        js::num_str(size),
        js::num_str(size),
        d,
        ink,
        js::num_str(n(100.0 / size))
    )
}

/// Re-export `Row` for callers that build pattern rows.
#[allow(dead_code)]
fn _row_ty(_r: Row) {}

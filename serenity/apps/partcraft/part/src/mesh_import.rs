//! meshimport.js — the pure readers of STL and OBJ meshes opened as solid bodies (0.7 D7.49; DOM-free).
//!
//! Ported here: [`mesh_format`], [`read_stl`] (binary and ASCII, untrusted counts/offsets checked), [`read_obj`]
//! (`v` / `f` only, polygons fanned, negative indices). The limits and the notes match the JS. `read3mf`,
//! `repair_mesh`, `planar_regions`, `encode_mesh` / `decode_mesh` are not ported yet.

use crate::i18n::{F, t};

/// Triangles in one import.
pub const MAX_TRIS: usize = 3_000_000;
/// Bytes in one import.
pub const MAX_BYTES: usize = 200 * 1024 * 1024;
/// The units an imported file may name (to millimetres).
pub const UNITS: [(&str, f64); 7] = [
    ("um", 0.001),
    ("mm", 1.0),
    ("cm", 10.0),
    ("m", 1000.0),
    ("in", 25.4),
    ("ft", 304.8),
    ("", 1.0),
];

/// A read problem: the message key and its number fills (`MeshError.key` / `.vars`).
#[derive(Clone, Debug, PartialEq)]
pub struct MeshError {
    pub key: &'static str,
    pub vars: Vec<(&'static str, f64)>,
}

impl MeshError {
    fn key(key: &'static str) -> MeshError {
        MeshError { key, vars: Vec::new() }
    }
    fn at(key: &'static str, name: &'static str, v: f64) -> MeshError {
        MeshError { key, vars: vec![(name, v)] }
    }
    /// `t(key, vars)`.
    pub fn message(&self) -> String {
        let v: Vec<(&str, F)> = self.vars.iter().map(|(k, x)| (*k, F::N(*x))).collect();
        t(self.key, &v)
    }
}

/// A note about what was skipped or ignored.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub key: &'static str,
    pub vars: Vec<(&'static str, f64)>,
}

/// What a file reader returns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub unit: Option<&'static str>,
    pub objects: usize,
    pub notes: Vec<Note>,
}

/// The file's format by name, then by its first bytes; None when it is none of `stl` / `obj` / `3mf`.
pub fn mesh_format(name: &str, bytes: &[u8]) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    for (ext, f) in [(".stl", "stl"), (".obj", "obj"), (".3mf", "3mf")] {
        if lower.ends_with(ext) {
            return Some(f);
        }
    }
    if bytes.len() >= 4 && bytes.first() == Some(&0x50) && bytes.get(1) == Some(&0x4b) {
        return Some("3mf");
    }
    None
}

fn le_f32(b: &[u8], at: usize) -> f64 {
    let arr = [b.get(at).copied().unwrap_or(0), b.get(at + 1).copied().unwrap_or(0), b.get(at + 2).copied().unwrap_or(0), b.get(at + 3).copied().unwrap_or(0)];
    f64::from(f32::from_le_bytes(arr))
}

fn le_u32(b: &[u8], at: usize) -> u32 {
    let arr = [b.get(at).copied().unwrap_or(0), b.get(at + 1).copied().unwrap_or(0), b.get(at + 2).copied().unwrap_or(0), b.get(at + 3).copied().unwrap_or(0)];
    u32::from_le_bytes(arr)
}

/// `readStl(bytes)`: binary when the size is exactly 84 + 50 n for the count it states, else ASCII.
pub fn read_stl(bytes: &[u8]) -> Result<MeshData, MeshError> {
    if bytes.len() >= 84 {
        let n = le_u32(bytes, 80) as usize;
        if 84usize.saturating_add(50usize.saturating_mul(n)) == bytes.len() {
            return stl_binary(bytes, n);
        }
    }
    let head = latin1(bytes.get(..bytes.len().min(512)).unwrap_or(&[]));
    let trimmed = head.trim_start();
    let starts_solid = trimmed.len() >= 5
        && trimmed.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("solid"))
        && trimmed.chars().nth(5).is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
    let rest = latin1(bytes.get(..bytes.len().min(4096)).unwrap_or(&[])).to_ascii_lowercase();
    let has = ["facet", "endsolid"].iter().any(|w| has_word(&rest, w));
    if starts_solid && has {
        return stl_ascii(&latin1(bytes));
    }
    if bytes.len() >= 84 {
        return Err(MeshError::key("mesh.err.stl_size"));
    }
    Err(MeshError::key("mesh.err.stl_bad"))
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

fn has_word(s: &str, w: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i + w.len() <= bytes.len() {
        if s.get(i..i + w.len()).is_some_and(|x| x.eq_ignore_ascii_case(w)) {
            let before = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let after = bytes.get(i + w.len()).is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_'));
            if before && after {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn stl_binary(bytes: &[u8], n: usize) -> Result<MeshData, MeshError> {
    if n > MAX_TRIS {
        return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
    }
    if n == 0 {
        return Err(MeshError::key("mesh.err.empty"));
    }
    let mut positions = Vec::with_capacity(n.saturating_mul(9));
    let mut indices = Vec::with_capacity(n.saturating_mul(3));
    for tr in 0..n {
        let at = 84usize.saturating_add(50usize.saturating_mul(tr)).saturating_add(12);
        for k in 0..9usize {
            positions.push(le_f32(bytes, at.saturating_add(4usize.saturating_mul(k))));
        }
        let b = (tr.saturating_mul(3)) as u32;
        indices.extend_from_slice(&[b, b.saturating_add(1), b.saturating_add(2)]);
    }
    Ok(MeshData { positions, indices, unit: None, objects: 1, notes: Vec::new() })
}

/// One word or number in the ASCII STL scan (the JS regex `\b(solid|vertex|endloop)\b` and its sticky number).
fn stl_ascii(text: &str) -> Result<MeshData, MeshError> {
    let chars: Vec<char> = text.chars().collect();
    let mut pos: Vec<f64> = Vec::new();
    let mut solids = 0usize;
    let mut facets = 0usize;
    let mut bad = 0usize;
    let mut loopv: Vec<f64> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while chars.get(i).is_some_and(|x| x.is_ascii_alphanumeric() || *x == '_') {
                i += 1;
            }
            let w: String = chars.get(start..i).unwrap_or(&[]).iter().collect::<String>().to_ascii_lowercase();
            if w == "solid" {
                solids += 1;
            } else if w == "endloop" {
                if loopv.len() == 9 {
                    pos.extend_from_slice(&loopv);
                    facets += 1;
                    if facets > MAX_TRIS {
                        return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
                    }
                } else {
                    bad += 1;
                }
                loopv.clear();
            } else if w == "vertex" {
                for _ in 0..3 {
                    while chars.get(i).is_some_and(|x| x.is_whitespace()) {
                        i += 1;
                    }
                    match scan_num(&chars, i) {
                        Some((v, next)) => {
                            loopv.push(v);
                            i = next;
                        }
                        None => {
                            bad += 1;
                            break;
                        }
                    }
                }
            }
            continue;
        }
        i += 1;
    }
    if facets == 0 {
        return Err(MeshError::key(if bad > 0 { "mesh.err.stl_bad" } else { "mesh.err.empty" }));
    }
    let mut notes = Vec::new();
    if bad > 0 {
        notes.push(Note { key: "mesh.note.skipped_facets", vars: vec![("n", bad as f64)] });
    }
    let indices: Vec<u32> = (0..facets.saturating_mul(3)).map(|x| x as u32).collect();
    Ok(MeshData { positions: pos, indices, unit: None, objects: solids.max(1), notes })
}

fn scan_num(c: &[char], mut i: usize) -> Option<(f64, usize)> {
    let start = i;
    if c.get(i).is_some_and(|x| *x == '+' || *x == '-') {
        i += 1;
    }
    let mut digits = 0usize;
    while c.get(i).is_some_and(|x| x.is_ascii_digit()) {
        i += 1;
        digits += 1;
    }
    if c.get(i).is_some_and(|x| *x == '.') {
        i += 1;
        while c.get(i).is_some_and(|x| x.is_ascii_digit()) {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if c.get(i).is_some_and(|x| *x == 'e' || *x == 'E') {
        let save = i;
        i += 1;
        if c.get(i).is_some_and(|x| *x == '+' || *x == '-') {
            i += 1;
        }
        let mut ed = 0usize;
        while c.get(i).is_some_and(|x| x.is_ascii_digit()) {
            i += 1;
            ed += 1;
        }
        if ed == 0 {
            i = save;
        }
    }
    let s: String = c.get(start..i)?.iter().collect();
    s.parse::<f64>().ok().map(|v| (v, i))
}

fn parse_leading_int(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut neg = false;
    if let Some(&c) = b.first() {
        if c == b'+' || c == b'-' {
            neg = c == b'-';
            i = 1;
        }
    }
    let start = i;
    while b.get(i).is_some_and(|x| x.is_ascii_digit()) {
        i += 1;
    }
    if i == start {
        return None;
    }
    let body: String = b.get(start..i)?.iter().map(|&c| c as char).collect();
    let v: i64 = body.parse().ok()?;
    Some(if neg { -v } else { v })
}

/// `readObj(bytes)`: `v` / `f` only (polygons fanned from their first corner; negative indices count back); texture,
/// normals and curves are ignored.
pub fn read_obj(bytes: &[u8]) -> Result<MeshData, MeshError> {
    let text = String::from_utf8_lossy(bytes);
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut objects = 0usize;
    let mut bad = 0usize;
    let mut curves = 0usize;
    for raw in text.split('\n') {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sp: Vec<&str> = line.split_whitespace().collect();
        let Some(&k) = sp.first() else { continue };
        if k == "v" {
            let x = sp.get(1).and_then(|s| s.parse::<f64>().ok());
            let y = sp.get(2).and_then(|s| s.parse::<f64>().ok());
            let z = sp.get(3).and_then(|s| s.parse::<f64>().ok());
            match (x, y, z) {
                (Some(a), Some(b), Some(c)) if a.is_finite() && b.is_finite() && c.is_finite() => {
                    pos.extend_from_slice(&[a, b, c]);
                    if pos.len() / 3 > MAX_TRIS.saturating_mul(3) {
                        return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
                    }
                }
                _ => {
                    bad += 1;
                    pos.extend_from_slice(&[f64::NAN, f64::NAN, f64::NAN]);
                }
            }
        } else if k == "f" {
            let nv = (pos.len() / 3) as i64;
            let mut c: Vec<i64> = Vec::new();
            for s in sp.iter().skip(1) {
                let Some(q0) = parse_leading_int(s) else { c.clear(); break };
                if q0 == 0 {
                    c.clear();
                    break;
                }
                let q = if q0 < 0 { nv.saturating_add(q0) } else { q0.saturating_sub(1) };
                if q < 0 || q >= nv {
                    c.clear();
                    break;
                }
                c.push(q);
            }
            if c.len() < 3 {
                bad += 1;
                continue;
            }
            for i in 1..c.len().saturating_sub(1) {
                if let (Some(a), Some(b), Some(d)) = (c.first(), c.get(i), c.get(i + 1)) {
                    idx.extend_from_slice(&[*a as u32, *b as u32, *d as u32]);
                }
            }
            if idx.len() / 3 > MAX_TRIS {
                return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
            }
        } else if k == "o" || k == "g" {
            objects += 1;
        } else if matches!(k, "curv" | "surf" | "cstype") {
            curves += 1;
        }
    }
    if idx.is_empty() {
        return Err(MeshError::key(if pos.is_empty() { "mesh.err.empty" } else { "mesh.err.no_faces" }));
    }
    let mut notes = Vec::new();
    if bad > 0 {
        notes.push(Note { key: "mesh.note.skipped_faces", vars: vec![("n", bad as f64)] });
    }
    if curves > 0 {
        notes.push(Note { key: "mesh.note.obj_curves", vars: Vec::new() });
    }
    Ok(MeshData { positions: pos, indices: idx, unit: None, objects: objects.max(1), notes })
}

/// The repair report's number keys (`REPORT_KEYS`).
pub const REPORT_KEYS: [&str; 12] = [
    "vertices",
    "triangles",
    "welded",
    "degenerate",
    "duplicates",
    "gapsClosed",
    "holesFilled",
    "holesLeft",
    "openEdges",
    "nonManifold",
    "flipped",
    "shells",
];

/// The repair report as it is kept beside the mesh: the 12 counts and `closed`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub vertices: i64,
    pub triangles: i64,
    pub welded: i64,
    pub degenerate: i64,
    pub duplicates: i64,
    pub gaps_closed: i64,
    pub holes_filled: i64,
    pub holes_left: i64,
    pub open_edges: i64,
    pub non_manifold: i64,
    pub flipped: i64,
    pub shells: i64,
    pub closed: bool,
}

fn count_of(r: &serde_json::Value, k: &str) -> i64 {
    match r.get(k).and_then(|x| x.as_f64()) {
        Some(x) if x.is_finite() && x.fract() == 0.0 && (0.0..=1e9).contains(&x) => x as i64,
        _ => 0,
    }
}

/// `readReport(r)`: the numbers only, checked when read; anything wrong is 0 (and `closed` only on `true`).
pub fn read_report(r: &serde_json::Value) -> Option<Report> {
    if !r.is_object() {
        return None;
    }
    Some(Report {
        vertices: count_of(r, "vertices"),
        triangles: count_of(r, "triangles"),
        welded: count_of(r, "welded"),
        degenerate: count_of(r, "degenerate"),
        duplicates: count_of(r, "duplicates"),
        gaps_closed: count_of(r, "gapsClosed"),
        holes_filled: count_of(r, "holesFilled"),
        holes_left: count_of(r, "holesLeft"),
        open_edges: count_of(r, "openEdges"),
        non_manifold: count_of(r, "nonManifold"),
        flipped: count_of(r, "flipped"),
        shells: count_of(r, "shells"),
        closed: r.get("closed").is_some_and(|x| x == &serde_json::Value::Bool(true)),
    })
}

/// `reportLines(report, notes)`: what the import says about a file, as catalog keys and their fills.
pub fn report_lines(report: &Report, notes: &[Note]) -> Vec<Note> {
    let mut out: Vec<Note> = notes.to_vec();
    let mut add = |key: &'static str, n: i64| {
        if n != 0 {
            out.push(Note { key, vars: vec![("n", n as f64)] });
        }
    };
    add("mesh.rep.welded", report.welded);
    add("mesh.rep.degenerate", report.degenerate);
    add("mesh.rep.duplicates", report.duplicates);
    add("mesh.rep.gaps", report.gaps_closed);
    add("mesh.rep.holes", report.holes_filled);
    add("mesh.rep.flipped", report.flipped);
    if report.shells > 1 {
        out.push(Note { key: "mesh.rep.shells", vars: vec![("n", report.shells as f64)] });
    }
    if !report.closed {
        if report.holes_left != 0 {
            out.push(Note { key: "mesh.rep.holes_left", vars: vec![("n", report.holes_left as f64), ("edges", report.open_edges as f64)] });
        } else if report.open_edges != 0 {
            out.push(Note { key: "mesh.rep.open_edges", vars: vec![("n", report.open_edges as f64)] });
        }
        if report.non_manifold != 0 {
            out.push(Note { key: "mesh.rep.non_manifold", vars: vec![("n", report.non_manifold as f64)] });
        }
    }
    out
}

/// `sealedMesh({positions, indices})`: a mesh that arrives closed is checked, not repaired — every directed edge must
/// run back along a neighbour once, and the report counts open edges, edges used twice the same way (non-manifold)
/// and connected shells (by shared points).
pub fn sealed_mesh(positions: &[f64], indices: &[u32]) -> Result<Report, MeshError> {
    let nt = indices.len() / 3;
    let nv = positions.len() / 3;
    if nt == 0 {
        return Err(MeshError::key("mesh.err.empty"));
    }
    let nvf = nv as f64;
    let mut fwd = Vec::with_capacity(nt.saturating_mul(3));
    let mut rev = Vec::with_capacity(nt.saturating_mul(3));
    for t in 0..nt {
        for k in 0..3usize {
            let a = indices.get(t * 3 + k).copied().unwrap_or(0) as f64;
            let b = indices.get(t * 3 + (k + 1) % 3).copied().unwrap_or(0) as f64;
            fwd.push(a * nvf + b);
            rev.push(b * nvf + a);
        }
    }
    fwd.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    rev.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut open = 0i64;
    let mut non_manifold = 0i64;
    let mut j = 0usize;
    for i in 0..fwd.len() {
        let cur = fwd.get(i).copied().unwrap_or(f64::NAN);
        if i > 0 && fwd.get(i - 1).copied() == Some(cur) {
            non_manifold += 1;
            continue;
        }
        while rev.get(j).copied().is_some_and(|x| x < cur) {
            j += 1;
        }
        if rev.get(j).copied() != Some(cur) {
            open += 1;
        }
    }
    // connected pieces by shared points (union-find over the vertices)
    let mut up: Vec<usize> = (0..nv).collect();
    fn find(up: &mut [usize], mut x: usize) -> usize {
        while up.get(x).copied() != Some(x) {
            let p = up.get(x).copied().unwrap_or(x);
            let pp = up.get(p).copied().unwrap_or(p);
            if let Some(slot) = up.get_mut(x) {
                *slot = pp;
            }
            x = pp;
        }
        x
    }
    for t in 0..nt {
        let a = find(&mut up, indices.get(t * 3).copied().unwrap_or(0) as usize);
        for k in 1..3usize {
            let b = find(&mut up, indices.get(t * 3 + k).copied().unwrap_or(0) as usize);
            if a != b {
                if let Some(slot) = up.get_mut(b) {
                    *slot = a;
                }
            }
        }
    }
    let mut roots: Vec<usize> = Vec::new();
    for t in 0..nt {
        let r = find(&mut up, indices.get(t * 3).copied().unwrap_or(0) as usize);
        if !roots.contains(&r) {
            roots.push(r);
        }
    }
    Ok(Report {
        vertices: nv as i64,
        triangles: nt as i64,
        open_edges: open,
        non_manifold,
        shells: roots.len() as i64,
        closed: open == 0 && non_manifold == 0,
        ..Report::default()
    })
}

/// `cleanSolidName(s)`: control characters out, trimmed, at most 60 UTF-16 units (a STEP solid's name).
pub fn clean_solid_name(s: &str) -> String {
    let v: String = s.chars().filter(|c| !((*c as u32) <= 0x1f || *c as u32 == 0x7f)).collect();
    crate::js::slice16(crate::js::trim(&v), 60)
}

/// `readMeshFile(bytes, name)`: the size cap, then the format by name / magic, then STL or OBJ. A 3MF (a zip) is
/// refused with its own wording until the 3MF reader is ported. The file's units and axes stay as they are.
pub fn read_mesh_file(bytes: &[u8], name: &str) -> Result<MeshData, MeshError> {
    if bytes.len() > MAX_BYTES {
        return Err(MeshError::at("mesh.err.too_big", "mb", ((MAX_BYTES / 1048576) as f64).round()));
    }
    match mesh_format(name, bytes) {
        Some("stl") => read_stl(bytes),
        Some("obj") => read_obj(bytes),
        Some("3mf") => Err(MeshError::key("mesh.err.3mf_unbuilt")),
        _ => Err(MeshError::key("mesh.err.unknown_kind")),
    }
}

/// Exact surfaces kept with one imported body (`MAX_ROUND`).
pub const MAX_ROUND: usize = 200_000;

fn vec3_ok(v: Option<&serde_json::Value>) -> bool {
    let a = crate::jv::arr(v);
    a.len() == 3 && a.iter().all(|x| x.as_f64().is_some_and(|n| n.is_finite() && n.abs() < 1e12))
}

fn dir_ok(v: Option<&serde_json::Value>) -> bool {
    let a = crate::jv::arr(v);
    vec3_ok(v) && {
        let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
        ((g(0) * g(0) + g(1) * g(1) + g(2) * g(2)).sqrt() - 1.0).abs() < 1e-6
    }
}

fn pos_ok(v: Option<&serde_json::Value>) -> bool {
    v.and_then(|x| x.as_f64()).is_some_and(|n| n.is_finite() && n > 0.0 && n < 1e12)
}

/// One exact surface (`readSurf`): the kind's fields checked; None when it is not one we know.
pub fn read_surf(q: &serde_json::Value) -> Option<serde_json::Value> {
    if !q.is_object() {
        return None;
    }
    let ty = crate::jv::s(q, "type");
    let ok = match ty {
        "plane" => dir_ok(q.get("n")) && vec3_ok(q.get("o")),
        "cylinder" => vec3_ok(q.get("o")) && dir_ok(q.get("d")) && pos_ok(q.get("r")),
        "cone" => vec3_ok(q.get("o")) && dir_ok(q.get("d")) && pos_ok(q.get("k")),
        "sphere" => vec3_ok(q.get("c")) && pos_ok(q.get("r")),
        "torus" => vec3_ok(q.get("c")) && dir_ok(q.get("d")) && pos_ok(q.get("R")) && pos_ok(q.get("r")),
        _ => false,
    };
    ok.then(|| q.clone())
}

/// `readRound({s, n}, triSurf)`: the surfaces checked and kept as they came; any unknown surface or out-of-range
/// triangle number gives None (the body is then its triangles alone, never an error).
pub fn read_round(surfs: &[serde_json::Value], n: usize, tri_surf: &[i64]) -> Option<(Vec<serde_json::Value>, Vec<i64>)> {
    if surfs.is_empty() || surfs.len() > MAX_ROUND || tri_surf.len() != n {
        return None;
    }
    let mut out = Vec::with_capacity(surfs.len());
    for q in surfs {
        out.push(read_surf(q)?);
    }
    let len = out.len() as i64;
    if tri_surf.iter().any(|&k| k < -1 || k >= len) {
        return None;
    }
    Some((out, tri_surf.to_vec()))
}

fn b64_decode(s: &str) -> Result<Vec<u8>, ()> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0u32;
    for ch in s.bytes() {
        let v = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return Err(()),
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// `encodeMesh({positions, indices, round})`: the repaired mesh as the part file keeps it — counts, base64 float32
/// vertices, base64 uint32 indices, and with a round the checked surfaces `s` and per-triangle numbers `f`.
pub fn encode_mesh(positions: &[f64], indices: &[u32], round: Option<(&[serde_json::Value], &[i64])>) -> serde_json::Value {
    let nv = positions.len() / 3;
    let nt = indices.len() / 3;
    let vb: Vec<u8> = positions.iter().flat_map(|x| (*x as f32).to_le_bytes()).collect();
    let ib: Vec<u8> = indices.iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut out = serde_json::json!({
        "nv": nv, "nt": nt, "v": crate::script5::base64(&vb), "i": crate::script5::base64(&ib)
    });
    if let Some((surfs, tri)) = round
        && let Some((s, f)) = read_round(surfs, nt, tri)
    {
        let fb: Vec<u8> = f.iter().flat_map(|x| (*x as i32).to_le_bytes()).collect();
        crate::jv::set(&mut out, "s", serde_json::Value::Array(s));
        crate::jv::set(&mut out, "f", crate::script5::base64(&fb).into());
    }
    out
}

/// A kept mesh, read back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DecodedMesh {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub round: Option<(Vec<serde_json::Value>, Vec<i64>)>,
}

/// `decodeMesh(m)`: the mesh a part file keeps, checked as untrusted — counts against the data, every index in
/// range, every number finite; anything wrong is `mesh.err.kept_bad`.
pub fn decode_mesh(m: &serde_json::Value) -> Result<DecodedMesh, MeshError> {
    let bad = || MeshError::key("mesh.err.kept_bad");
    let int = |k: &str| m.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite() && x.fract() == 0.0);
    let nv = int("nv").filter(|x| *x >= 3.0 && *x <= (3 * MAX_TRIS) as f64).ok_or_else(bad)? as usize;
    let nt = int("nt").filter(|x| *x >= 1.0 && *x <= MAX_TRIS as f64).ok_or_else(bad)? as usize;
    let vs = m.get("v").and_then(|x| x.as_str()).ok_or_else(bad)?;
    let is = m.get("i").and_then(|x| x.as_str()).ok_or_else(bad)?;
    let blen = |bytes: usize, groups: usize| 4usize.saturating_mul((bytes.saturating_add(groups - 1)) / groups);
    if vs.len() != blen(nv * 12, 3) || is.len() != blen(nt * 12, 3) {
        return Err(bad());
    }
    let vb = b64_decode(vs).map_err(|_| bad())?;
    let ib = b64_decode(is).map_err(|_| bad())?;
    if vb.len() != nv * 12 || ib.len() != nt * 12 {
        return Err(bad());
    }
    let mut positions = Vec::with_capacity(nv * 3);
    for k in 0..nv * 3 {
        let x = f64::from(f32::from_le_bytes([vb[k * 4], vb[k * 4 + 1], vb[k * 4 + 2], vb[k * 4 + 3]]));
        if !x.is_finite() {
            return Err(bad());
        }
        positions.push(x);
    }
    let mut indices = Vec::with_capacity(nt * 3);
    for k in 0..nt * 3 {
        let x = u32::from_le_bytes([ib[k * 4], ib[k * 4 + 1], ib[k * 4 + 2], ib[k * 4 + 3]]);
        if x as usize >= nv {
            return Err(bad());
        }
        indices.push(x);
    }
    let mut round = None;
    if let (Some(sv), Some(fs)) = (m.get("s").and_then(|x| x.as_array()), m.get("f").and_then(|x| x.as_str()))
        && fs.len() == blen(nt * 4, 3)
        && let Ok(fb) = b64_decode(fs)
        && fb.len() == nt * 4
    {
        let tf: Vec<i64> = (0..nt)
            .map(|k| i64::from(i32::from_le_bytes([fb[k * 4], fb[k * 4 + 1], fb[k * 4 + 2], fb[k * 4 + 3]])))
            .collect();
        round = read_round(sv, nt, &tf);
    }
    Ok(DecodedMesh { positions, indices, round })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_format_comes_from_the_name_then_the_bytes() {
        assert_eq!(mesh_format("a.STL", &[]), Some("stl"));
        assert_eq!(mesh_format("dir/b.obj", &[]), Some("obj"));
        assert_eq!(mesh_format("", &[0x50, 0x4b, 3, 4]), Some("3mf"));
        assert_eq!(mesh_format("", &[0x50, 0x4b]), None);
        assert_eq!(mesh_format("c.txt", &[]), None);
    }

    #[test]
    fn ascii_and_binary_stl_read_as_triangles() {
        let ascii = "solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid t\n";
        let m = read_stl(ascii.as_bytes()).unwrap_or_default();
        assert_eq!(m.indices, vec![0, 1, 2]);
        assert_eq!(m.positions, vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        assert_eq!(m.objects, 1);
        // one binary triangle: 80 header bytes, count, normal + 3 corners (12 floats), attribute
        let mut b = vec![0u8; 84];
        b.get_mut(80..84).map(|s| s.copy_from_slice(&1u32.to_le_bytes()));
        for _ in 0..12 {
            b.extend_from_slice(&1.5f32.to_le_bytes());
        }
        b.extend_from_slice(&0u16.to_le_bytes());
        let m = read_stl(&b).unwrap_or_default();
        assert_eq!(m.indices, vec![0, 1, 2]);
        assert_eq!(m.positions.len(), 9);
        // a cut-off binary file keeps the size message; junk says it is neither
        let mut cut = b.clone();
        cut.truncate(100);
        assert_eq!(read_stl(&cut).err().map(|e| e.key), Some("mesh.err.stl_size"));
        assert_eq!(read_stl(b"hello").err().map(|e| e.key), Some("mesh.err.stl_bad"));
    }

    #[test]
    fn obj_reads_points_and_fans_faces() {
        let obj = "o one\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n# comment\nf -4 -2 -1\n";
        let m = read_obj(obj.as_bytes()).unwrap_or_default();
        assert_eq!(m.positions.len(), 12);
        assert_eq!(m.indices.len(), 9);
        assert_eq!(m.indices.get(..6).map(|s| s.to_vec()), Some(vec![0, 1, 2, 0, 2, 3]));
        assert_eq!(m.objects, 1);
        assert_eq!(read_obj(b"v 0 0 0\n").err().map(|e| e.key), Some("mesh.err.no_faces"));
        assert_eq!(read_obj(b"f 1 2 3\n").err().map(|e| e.key), Some("mesh.err.empty"));
        let bad = read_obj(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\nf 1 2 3\n");
        let m = bad.unwrap_or_default();
        assert_eq!(m.notes.first().map(|n| n.key), Some("mesh.note.skipped_faces"));
    }

    #[test]
    fn mesh_errors_carry_their_words() {
        let e = MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64);
        assert!(e.message().contains("3000000"));
    }

    #[test]
    fn the_report_reads_numbers_and_lists_its_lines() {
        let r = read_report(&serde_json::json!({"vertices": 8, "triangles": 12, "welded": 3, "closed": true, "shells": 2, "bad": 4}));
        let r = r.unwrap_or_default();
        assert_eq!((r.vertices, r.triangles, r.welded, r.shells, r.closed), (8, 12, 3, 2, true));
        assert_eq!(read_report(&serde_json::json!({})).map(|x| x.vertices), Some(0));
        assert!(read_report(&serde_json::json!([])).is_none());
        let lines = report_lines(&r, &[]);
        let keys: Vec<&str> = lines.iter().map(|n| n.key).collect();
        assert_eq!(keys, vec!["mesh.rep.welded", "mesh.rep.shells"]);
        let open = Report { vertices: 4, triangles: 2, holes_left: 1, open_edges: 3, non_manifold: 2, closed: false, ..Report::default() };
        let ls = report_lines(&open, &[Note { key: "mesh.note.skipped_faces", vars: vec![("n", 1.0)] }]);
        let keys: Vec<&str> = ls.iter().map(|n| n.key).collect();
        assert_eq!(keys, vec!["mesh.note.skipped_faces", "mesh.rep.holes_left", "mesh.rep.non_manifold"]);
        assert_eq!(ls.get(1).map(|n| n.vars.clone()), Some(vec![("n", 1.0), ("edges", 3.0)]));
    }

    #[test]
    fn a_sealed_mesh_is_checked_not_repaired() {
        let pos = vec![0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0];
        let closed_idx = vec![0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3];
        let r = sealed_mesh(&pos, &closed_idx).unwrap_or_default();
        assert_eq!((r.vertices, r.triangles, r.open_edges, r.non_manifold, r.shells, r.closed), (4, 4, 0, 0, 1, true));
        let open_idx = vec![0, 2, 1, 0, 1, 3];
        let r = sealed_mesh(&pos, &open_idx).unwrap_or_default();
        assert!(!r.closed && r.open_edges > 0 && r.shells == 1);
        assert_eq!(sealed_mesh(&pos, &[]).err().map(|e| e.key), Some("mesh.err.empty"));
        // two separate closed tetrahedra: two shells
        let mut two = closed_idx.clone();
        for &i in &closed_idx {
            two.push(i + 4);
        }
        let mut pos2 = pos.clone();
        pos2.extend(pos.iter().map(|x| x + 1.0));
        let r = sealed_mesh(&pos2, &two).unwrap_or_default();
        assert_eq!((r.shells, r.closed), (2, true));
    }

    #[test]
    fn solid_names_lose_control_characters_and_stop_at_60() {
        assert_eq!(clean_solid_name("  a\u{0}b\u{7f}c  "), "abc");
        assert_eq!(clean_solid_name(&"x".repeat(80)).len(), 60);
        assert_eq!(clean_solid_name(""), "");
    }

    #[test]
    fn read_mesh_file_checks_the_size_and_dispatches() {
        let m = read_mesh_file(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n", "a.obj").unwrap_or_default();
        assert_eq!(m.indices, vec![0, 1, 2]);
        assert_eq!(read_mesh_file(b"x", "a.txt").err().map(|e| e.key), Some("mesh.err.unknown_kind"));
        assert_eq!(read_mesh_file(&[0x50, 0x4b, 3, 4], "").err().map(|e| e.key), Some("mesh.err.3mf_unbuilt"));
    }

    #[test]
    fn exact_surfaces_are_checked_before_they_are_kept() {
        let plane = serde_json::json!({"type": "plane", "n": [0, 0, 1], "o": [0, 0, 0]});
        let cyl = serde_json::json!({"type": "cylinder", "o": [0, 0, 0], "d": [0, 0, 1], "r": 2});
        let (s, f) = read_round(&[plane.clone(), cyl], 2, &[0, -1]).unwrap_or_default();
        assert_eq!(s.len(), 2);
        assert_eq!(f, vec![0, -1]);
        assert!(read_round(&[serde_json::json!({"type": "nope"})], 1, &[-1]).is_none());
        assert!(read_round(&[plane.clone()], 1, &[1]).is_none());
        assert!(read_round(&[], 0, &[]).is_none());
        assert!(read_surf(&serde_json::json!({"type": "sphere", "c": [0, 0, 0], "r": -1})).is_none());
    }

    #[test]
    fn a_kept_mesh_round_trips_and_bad_data_is_refused() {
        let pos = vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let idx = vec![0, 1, 2];
        let surf = serde_json::json!({"type": "plane", "n": [0, 0, 1], "o": [0, 0, 0]});
        let m = encode_mesh(&pos, &idx, Some((&[surf], &[0])));
        let d = decode_mesh(&m).unwrap_or_default();
        assert_eq!(d.positions, pos);
        assert_eq!(d.indices, idx);
        assert!(d.round.is_some());
        let plain = encode_mesh(&pos, &idx, None);
        assert!(decode_mesh(&plain).unwrap_or_default().round.is_none());
        assert_eq!(decode_mesh(&serde_json::json!({"nv": 1, "nt": 1, "v": "", "i": ""})).err().map(|e| e.key), Some("mesh.err.kept_bad"));
        let mut bad = plain.clone();
        crate::jv::set(&mut bad, "i", crate::script5::base64(&[9u32.to_le_bytes(), 0u32.to_le_bytes(), 0u32.to_le_bytes()].concat()).into());
        assert_eq!(decode_mesh(&bad).err().map(|e| e.key), Some("mesh.err.kept_bad"));
    }
}

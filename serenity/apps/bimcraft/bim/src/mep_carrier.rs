//! mep/carrier.js — cable trays and conduits: fill, routing of cables through them and the cable schedule (0.8 round 2;
//! the JavaScript 0.14.0 `app/mep/carrier.js`). DOM-free; lengths in mm (geometry) and cable outside diameters in mm.
//! The fill limits are inputs (NEC Chapter 9 Table 1 defaults 53 / 31 / 40 %, tray 50 %), labelled as defaults.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::{BTreeMap, HashSet};

use crate::js::{max, min, round, str_num};
use crate::mep_network::Graph;

const PI4: f64 = std::f64::consts::PI / 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConduitLimits {
    pub one: f64,
    pub two: f64,
    pub many: f64,
}

impl Default for ConduitLimits {
    fn default() -> Self {
        ConduitLimits { one: 53.0, two: 31.0, many: 40.0 }
    }
}

/// Default conduit limits and tray percentage (the JS `FILL_DEFAULTS`).
pub const FILL_DEFAULTS: ConduitLimits = ConduitLimits { one: 53.0, two: 31.0, many: 40.0 };
pub const TRAY_DEFAULT_PCT: f64 = 50.0;
pub const FILL_DEFAULTS_LABEL: &str =
    "Default fill limits (53 % / 31 % / 40 % for 1 / 2 / more than 2 cables; tray 50 %) — type the limits of the code in force";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConduitSize {
    pub id: f64,
    pub od: f64,
}

/// Conduit trade sizes (inches as the trade writes them) → { id, od } mm. EMT: ANSI C80.3; PVC: Schedule 40 pipe.
pub fn conduit_sizes_table(kind: &str) -> &'static [(&'static str, ConduitSize)] {
    if kind == "pvc40" {
        &[
            ("1/2", ConduitSize { id: 15.3, od: 21.3 }),
            ("3/4", ConduitSize { id: 20.4, od: 26.7 }),
            ("1", ConduitSize { id: 26.1, od: 33.4 }),
            ("1-1/4", ConduitSize { id: 34.5, od: 42.2 }),
            ("1-1/2", ConduitSize { id: 40.4, od: 48.3 }),
            ("2", ConduitSize { id: 52.0, od: 60.3 }),
            ("2-1/2", ConduitSize { id: 62.1, od: 73.0 }),
            ("3", ConduitSize { id: 77.3, od: 88.9 }),
            ("4", ConduitSize { id: 101.6, od: 114.3 }),
        ]
    } else {
        &[
            ("1/2", ConduitSize { id: 15.8, od: 17.9 }),
            ("3/4", ConduitSize { id: 20.9, od: 23.4 }),
            ("1", ConduitSize { id: 26.6, od: 29.5 }),
            ("1-1/4", ConduitSize { id: 35.1, od: 38.4 }),
            ("1-1/2", ConduitSize { id: 40.9, od: 44.2 }),
            ("2", ConduitSize { id: 52.5, od: 55.8 }),
            ("2-1/2", ConduitSize { id: 69.3, od: 73.0 }),
            ("3", ConduitSize { id: 85.2, od: 88.9 }),
            ("3-1/2", ConduitSize { id: 97.4, od: 101.6 }),
            ("4", ConduitSize { id: 110.1, od: 114.3 }),
        ]
    }
}

const TRADE_ORDER: [&str; 10] = ["1/2", "3/4", "1", "1-1/4", "1-1/2", "2", "2-1/2", "3", "3-1/2", "4"];

/// The trade sizes a conduit type offers, in trade order.
pub fn conduit_sizes(kind: &str) -> Vec<&'static str> {
    TRADE_ORDER.iter().copied().filter(|k| conduit_sizes_table(kind).iter().any(|(s, _)| s == k)).collect()
}

pub fn conduit_size(kind: &str, size: &str) -> Option<ConduitSize> {
    conduit_sizes_table(kind).iter().find(|(s, _)| *s == size).map(|(_, d)| *d)
}

/// A cable row (as parsed from the cable CSV or the electrical model).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cable {
    pub tag: String,
    pub circuit: String,
    pub type_: String,
    pub size: String,
    pub od_mm: f64,
    pub n: f64,
    pub from: String,
    pub to: String,
    pub fixed_runs: Vec<String>,
}

fn count_of(c: &Cable) -> f64 {
    let raw = if c.n.is_finite() && c.n != 0.0 { c.n } else { 1.0 };
    max(1.0, round(raw))
}

fn od_of(c: &Cable) -> f64 {
    if c.od_mm.is_finite() && c.od_mm != 0.0 { c.od_mm } else { 0.0 }
}

fn cable_count(cables: &[Cable]) -> f64 {
    cables.iter().map(count_of).sum()
}

fn cable_area(cables: &[Cable]) -> f64 {
    cables.iter().map(|c| PI4 * od_of(c).powi(2) * count_of(c)).sum()
}

fn biggest(cables: &[Cable]) -> f64 {
    cables.iter().map(od_of).fold(0.0, max)
}

/// The limit percentage for a number of cables (1 / 2 / more).
pub fn limit_for(count: f64, limits: ConduitLimits) -> f64 {
    if count <= 1.0 {
        limits.one
    } else if count == 2.0 {
        limits.two
    } else {
        limits.many
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConduitFill {
    pub area_mm2: f64,
    pub used_mm2: f64,
    pub pct: f64,
    pub count: f64,
    pub limit_pct: f64,
    pub ok: bool,
    pub free: f64,
    pub too_wide: bool,
}

/// `conduitFill({ idMm, cables, limits })`
pub fn conduit_fill(id_mm: f64, cables: &[Cable], limits: ConduitLimits) -> ConduitFill {
    let count = cable_count(cables);
    let area = PI4 * id_mm * id_mm;
    let used = cable_area(cables);
    let limit = limit_for(count, limits);
    let pct = if area > 0.0 { 100.0 * used / area } else { 0.0 };
    let big = biggest(cables);
    ConduitFill {
        area_mm2: area,
        used_mm2: used,
        pct,
        count,
        limit_pct: limit,
        ok: count == 0.0 || (pct <= limit + 1e-9 && big <= id_mm),
        free: area * limit / 100.0 - used,
        too_wide: big > id_mm,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConduitChoice {
    pub size: &'static str,
    pub id: f64,
    pub od: f64,
}

/// `conduitFor(type, cables, limits)`: the smallest trade size that holds them, or None.
pub fn conduit_for(kind: &str, cables: &[Cable], limits: ConduitLimits) -> Option<ConduitChoice> {
    for size in conduit_sizes(kind) {
        let d = conduit_size(kind, size)?;
        if conduit_fill(d.id, cables, limits).ok {
            return Some(ConduitChoice { size, id: d.id, od: d.od });
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayFill {
    pub mode: String,
    pub count: f64,
    pub used_mm2: f64,
    pub area_mm2: Option<f64>,
    pub sum_od_mm: Option<f64>,
    pub width_mm: f64,
    pub pct: f64,
    pub limit_pct: f64,
    pub layer_mm: Option<f64>,
    pub ok: bool,
    pub too_deep: bool,
    pub free: Option<f64>,
}

/// `trayFill({ widthMm, depthMm, cables, mode, maxPct })`: area mode or single-layer mode.
pub fn tray_fill(width_mm: f64, depth_mm: f64, cables: &[Cable], mode: &str, max_pct: f64) -> TrayFill {
    let used = cable_area(cables);
    let area = width_mm * depth_mm;
    let count = cable_count(cables);
    let big = biggest(cables);
    if mode == "layer" {
        let sum_od: f64 = cables.iter().map(|c| od_of(c) * count_of(c)).sum();
        return TrayFill {
            mode: "layer".into(),
            count,
            used_mm2: used,
            area_mm2: None,
            sum_od_mm: Some(sum_od),
            width_mm,
            pct: if width_mm > 0.0 { 100.0 * sum_od / width_mm } else { 0.0 },
            limit_pct: 100.0,
            layer_mm: Some(big),
            ok: sum_od <= width_mm + 1e-9 && big <= depth_mm + 1e-9,
            too_deep: big > depth_mm,
            free: None,
        };
    }
    let pct = if area > 0.0 { 100.0 * used / area } else { 0.0 };
    TrayFill {
        mode: "area".into(),
        count,
        used_mm2: used,
        area_mm2: Some(area),
        sum_od_mm: None,
        width_mm,
        pct,
        limit_pct: max_pct,
        layer_mm: None,
        ok: pct <= max_pct + 1e-9 && big <= depth_mm + 1e-9,
        too_deep: big > depth_mm,
        free: Some(area * max_pct / 100.0 - used),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunLength {
    pub run: String,
    pub mm: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Route {
    pub found: bool,
    pub length_mm: f64,
    pub runs: Vec<RunLength>,
    pub segs: Vec<String>,
    pub why: Option<&'static str>,
}

fn shortest(graph: &Graph, from: &str, to: &str) -> Option<(Vec<String>, f64)> {
    if from == to {
        return Some((Vec::new(), 0.0));
    }
    let mut dist: BTreeMap<String, f64> = BTreeMap::new();
    let mut prev: BTreeMap<String, (String, String)> = BTreeMap::new();
    dist.insert(from.to_string(), 0.0);
    let mut todo: HashSet<String> = HashSet::new();
    todo.insert(from.to_string());
    while !todo.is_empty() {
        let mut u: Option<String> = None;
        for n in &todo {
            if u.as_ref().is_none_or(|x| dist.get(n).copied().unwrap_or(f64::INFINITY) < dist.get(x).copied().unwrap_or(f64::INFINITY)) {
                u = Some(n.clone());
            }
        }
        let Some(u) = u else { break };
        todo.remove(&u);
        if u == to {
            break;
        }
        let d_u = dist.get(&u).copied().unwrap_or(0.0);
        for s in &graph.segs {
            let v = if s.a == u {
                Some(s.b.clone())
            } else if s.b == u {
                Some(s.a.clone())
            } else {
                None
            };
            let Some(v) = v else { continue };
            let d = d_u + s.length * 1000.0;
            if d < dist.get(&v).copied().unwrap_or(f64::INFINITY) {
                dist.insert(v.clone(), d);
                prev.insert(v.clone(), (u.clone(), s.id.clone()));
                todo.insert(v);
            }
        }
    }
    if !dist.contains_key(to) {
        return None;
    }
    let mut ids: Vec<String> = Vec::new();
    let mut n = to.to_string();
    while let Some((u, sid)) = prev.get(&n) {
        ids.insert(0, sid.clone());
        n = u.clone();
    }
    Some((ids, dist.get(to).copied().unwrap_or(0.0)))
}

/// `routeCables(graph, cables, nodeOf)`: per cable the runs and length it takes through the carriers.
pub fn route_cables(graph: &Graph, cables: &[Cable], node_of: Option<&BTreeMap<String, String>>) -> BTreeMap<String, Route> {
    let mut out: BTreeMap<String, Route> = BTreeMap::new();
    let node_of = node_of.unwrap_or(&graph.node_of);
    for c in cables {
        if !c.fixed_runs.is_empty() {
            let segs: Vec<&crate::mep_network::Seg> = graph.segs.iter().filter(|s| c.fixed_runs.contains(&s.run)).collect();
            let runs: Vec<RunLength> = c
                .fixed_runs
                .iter()
                .map(|r| RunLength { run: r.clone(), mm: segs.iter().filter(|s| s.run == *r).map(|s| s.length * 1000.0).sum() })
                .collect();
            let length_mm: f64 = runs.iter().map(|r| r.mm).sum();
            out.insert(c.tag.clone(), Route { found: true, length_mm, runs, segs: segs.iter().map(|s| s.id.clone()).collect(), why: None });
            continue;
        }
        let a = node_of.get(&c.from);
        let b = node_of.get(&c.to);
        let p = match (a, b) {
            (Some(a), Some(b)) => shortest(graph, a, b),
            _ => None,
        };
        match p {
            None => {
                out.insert(
                    c.tag.clone(),
                    Route {
                        found: false,
                        length_mm: 0.0,
                        runs: Vec::new(),
                        segs: Vec::new(),
                        why: Some(if a.is_none() || b.is_none() { "ends" } else { "gap" }),
                    },
                );
            }
            Some((ids, length)) => {
                let mut by_run: Vec<(String, f64)> = Vec::new();
                for sid in &ids {
                    if let Some(s) = graph.segs.iter().find(|s| s.id == *sid) {
                        if let Some((_, mm)) = by_run.iter_mut().find(|(r, _)| *r == s.run) {
                            *mm += s.length * 1000.0;
                        } else {
                            by_run.push((s.run.clone(), s.length * 1000.0));
                        }
                    }
                }
                out.insert(
                    c.tag.clone(),
                    Route {
                        found: true,
                        length_mm: length,
                        runs: by_run.into_iter().map(|(run, mm)| RunLength { run, mm }).collect(),
                        segs: ids,
                        why: None,
                    },
                );
            }
        }
    }
    out
}

pub const SCHEDULE_COLUMNS: [&str; 11] = ["tag", "circuit", "type", "size", "odMm", "n", "from", "to", "lengthM", "carriers", "note"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScheduleRow {
    pub tag: String,
    pub circuit: String,
    pub type_: String,
    pub size: String,
    pub od_mm: f64,
    pub n: f64,
    pub from: String,
    pub to: String,
    pub length_m: f64,
    pub carriers: String,
    pub note: String,
}

/// `scheduleRows(cables, routes, { slack, endsMm })`
pub fn schedule_rows(cables: &[Cable], routes: &BTreeMap<String, Route>, slack: f64, ends_mm: f64) -> Vec<ScheduleRow> {
    cables
        .iter()
        .map(|c| {
            let r = routes.get(&c.tag);
            let found = r.is_some_and(|x| x.found);
            let len = if found {
                let l = r.map_or(0.0, |x| x.length_mm);
                (l * (1.0 + slack) + 2.0 * ends_mm) / 1000.0
            } else {
                0.0
            };
            let carriers = r.map(|x| x.runs.iter().map(|y| y.run.clone()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
            let note = if found || !c.fixed_runs.is_empty() {
                String::new()
            } else if r.and_then(|x| x.why) == Some("ends") {
                "end not on a carrier".to_string()
            } else {
                "no continuous route".to_string()
            };
            ScheduleRow {
                tag: c.tag.clone(),
                circuit: c.circuit.clone(),
                type_: c.type_.clone(),
                size: c.size.clone(),
                od_mm: if c.od_mm.is_finite() && c.od_mm != 0.0 { c.od_mm } else { 0.0 },
                n: if c.n.is_finite() && c.n != 0.0 { c.n } else { 1.0 },
                from: c.from.clone(),
                to: c.to.clone(),
                length_m: round(len * 10.0) / 10.0,
                carriers,
                note,
            }
        })
        .collect()
}

fn csv_cell(v: &str) -> String {
    let first = v.chars().next();
    let mut s = if matches!(first, Some('=' | '+' | '-' | '@' | '\t' | '\r')) { format!("'{v}") } else { v.to_string() };
    if s.contains(['"', ',', '\r', '\n']) {
        s = format!("\"{}\"", s.replace('"', "\"\""));
    }
    s
}

/// `scheduleCsv(rows)`
pub fn schedule_csv(rows: &[ScheduleRow]) -> String {
    let mut lines: Vec<String> = vec![SCHEDULE_COLUMNS.join(",")];
    for r in rows {
        let cells = [
            r.tag.clone(),
            r.circuit.clone(),
            r.type_.clone(),
            r.size.clone(),
            crate::js::num_str(r.od_mm),
            crate::js::num_str(r.n),
            r.from.clone(),
            r.to.clone(),
            crate::js::num_str(r.length_m),
            r.carriers.clone(),
            r.note.clone(),
        ];
        lines.push(cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
    }
    format!("{}\n", lines.join("\n"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CableError {
    pub line: usize,
    pub key: &'static str,
    pub tag: Option<String>,
}

/// A parsed cable list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedCables {
    pub cables: Vec<Cable>,
    pub errors: Vec<CableError>,
}

fn split_csv_line(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut i = 0usize;
    while let Some(&ch) = chars.get(i) {
        if q {
            if ch == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    cur.push('"');
                    i += 1;
                } else {
                    q = false;
                }
            } else {
                cur.push(ch);
            }
        } else if ch == '"' {
            q = true;
        } else if ch == ',' {
            out.push(cur.clone());
            cur.clear();
        } else {
            cur.push(ch);
        }
        i += 1;
    }
    out.push(cur);
    out
}

/// `parseCablesCsv(text)`: a cable list with tag, circuit, type, size, od (mm), n, from, to; bad rows are errors.
pub fn parse_cables_csv(text: &str) -> ParsedCables {
    let mut out = ParsedCables::default();
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return out;
    }
    let clean_head = |h: &str| -> String { h.trim().to_lowercase().chars().filter(|c| c.is_ascii_lowercase()).collect() };
    let head: Vec<String> = split_csv_line(lines.first().copied().unwrap_or("")).iter().map(|h| clean_head(h)).collect();
    let col = |name: &str| head.iter().position(|h| h == name);
    let pick = |a: Option<usize>, b: Option<usize>| match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (Some(_), None) => a,
        (None, y) => y,
    };
    let ix = [
        ("tag", col("tag")),
        ("circuit", col("circuit")),
        ("type", col("type")),
        ("size", col("size")),
        ("od", pick(col("od"), col("odmm"))),
        ("n", pick(col("n"), col("count"))),
        ("from", col("from")),
        ("to", col("to")),
    ];
    let get_ix = |k: &str| ix.iter().find(|(name, _)| *name == k).and_then(|(_, i)| *i);
    if get_ix("tag").is_none() || get_ix("od").is_none() {
        out.errors.push(CableError { line: 1, key: "columns", tag: None });
        return out;
    }
    let mut seen: HashSet<String> = HashSet::new();
    for (i, line) in lines.iter().enumerate().skip(1) {
        if i > 5000 {
            break;
        }
        let f = split_csv_line(line);
        let g = |k: &str| -> String { get_ix(k).and_then(|idx| f.get(idx)).map(|s| s.trim().to_string()).unwrap_or_default() };
        let tag = g("tag");
        if tag.is_empty() {
            out.errors.push(CableError { line: i + 1, key: "tag", tag: None });
            continue;
        }
        if seen.contains(&tag) {
            out.errors.push(CableError { line: i + 1, key: "duplicate", tag: Some(tag) });
            continue;
        }
        let od = str_num(&g("od"));
        let n_s = g("n");
        let n = if n_s.is_empty() { 1.0 } else { str_num(&n_s) };
        if !(od > 0.0 && od < 200.0) {
            out.errors.push(CableError { line: i + 1, key: "od", tag: Some(tag) });
            continue;
        }
        if !(n.is_finite() && n.fract() == 0.0 && (1.0..=1000.0).contains(&n)) {
            out.errors.push(CableError { line: i + 1, key: "n", tag: Some(tag) });
            continue;
        }
        seen.insert(tag.clone());
        let cut = |s: String, n: usize| -> String { s.chars().take(n).collect() };
        out.cables.push(Cable {
            tag: cut(tag, 40),
            circuit: cut(g("circuit"), 40),
            type_: cut(g("type"), 60),
            size: cut(g("size"), 30),
            od_mm: od,
            n,
            from: cut(g("from"), 60),
            to: cut(g("to"), 60),
            fixed_runs: Vec::new(),
        });
    }
    out
}

/// `min` is used only by helpers/tests; kept re-exported for parity of the module's public surface.
pub fn fill_min(a: f64, b: f64) -> f64 {
    min(a, b)
}

/// `runInfo[run]` for `fillByRun`: what kind of carrier a run is and its size.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunInfo {
    /// "tray" | "conduit"
    pub kind: String,
    pub width_mm: f64,
    pub depth_mm: f64,
    pub r#type: String,
    pub size: String,
    pub label: String,
    pub mode: Option<String>,
    pub max_pct: Option<f64>,
    pub id_mm: Option<f64>,
}

/// The fill of one carrier run, in one shape for both a conduit and a tray.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FillOut {
    /// "area" | "layer" for a tray; empty for a conduit
    pub mode: String,
    pub ok: bool,
    pub pct: f64,
    pub limit_pct: f64,
    pub count: f64,
    pub too_wide: bool,
    pub sum_od_mm: Option<f64>,
    pub width_mm: f64,
}

/// `fillByRun`'s row: the run, its kind and label, the cables on it, its fill and (for a conduit) the next size that holds
/// them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FillByRun {
    pub run: String,
    pub kind: &'static str,
    pub label: String,
    pub cables: Vec<String>,
    pub fill: FillOut,
    pub bigger: Option<ConduitChoice>,
}

/// `fillByRun(cables, routes, runInfo, { limits, trayPct })`: the fill of every carrier run that a routed cable passes
/// through, in the order the cables name the runs. A run with no `runInfo`, or a cable with no route, adds nothing.
pub fn fill_by_run(
    cables: &[Cable],
    routes: &BTreeMap<String, Route>,
    run_info: &BTreeMap<String, RunInfo>,
    limits: ConduitLimits,
    tray_pct: f64,
) -> Vec<FillByRun> {
    let mut per: Vec<(String, Vec<&Cable>)> = Vec::new();
    for c in cables {
        let Some(r) = routes.get(&c.tag) else { continue };
        for rl in &r.runs {
            match per.iter_mut().find(|(k, _)| *k == rl.run) {
                Some((_, list)) => list.push(c),
                None => per.push((rl.run.clone(), vec![c])),
            }
        }
    }
    let mut out: Vec<FillByRun> = Vec::new();
    for (run, list) in &per {
        let Some(info) = run_info.get(run) else { continue };
        let list: Vec<Cable> = list.iter().map(|c| (*c).clone()).collect();
        let tags: Vec<String> = list.iter().map(|c| c.tag.clone()).collect();
        if info.kind == "conduit" {
            let d = conduit_size(&info.r#type, &info.size);
            let id_mm = d.map(|d| d.id).unwrap_or(info.id_mm.unwrap_or(0.0));
            let cf = conduit_fill(id_mm, &list, limits);
            let label = if info.label.is_empty() { info.size.clone() } else { info.label.clone() };
            out.push(FillByRun {
                run: run.clone(),
                kind: "conduit",
                label,
                cables: tags,
                fill: FillOut {
                    mode: String::new(),
                    ok: cf.ok,
                    pct: cf.pct,
                    limit_pct: cf.limit_pct,
                    count: cf.count,
                    too_wide: cf.too_wide,
                    sum_od_mm: None,
                    width_mm: 0.0,
                },
                bigger: conduit_for(&info.r#type, &list, limits),
            });
        } else {
            let mode = info.mode.clone().filter(|m| !m.is_empty()).unwrap_or_else(|| "area".to_string());
            let max_pct = info.max_pct.unwrap_or(tray_pct);
            let tf = tray_fill(info.width_mm, info.depth_mm, &list, &mode, max_pct);
            out.push(FillByRun {
                run: run.clone(),
                kind: "tray",
                label: info.label.clone(),
                cables: tags,
                fill: FillOut {
                    mode: tf.mode,
                    ok: tf.ok,
                    pct: tf.pct,
                    limit_pct: tf.limit_pct,
                    count: tf.count,
                    too_wide: false,
                    sum_od_mm: tf.sum_od_mm,
                    width_mm: tf.width_mm,
                },
                bigger: None,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cab(od: f64, n: f64) -> Cable {
        Cable { od_mm: od, n, ..Cable::default() }
    }

    #[test]
    fn conduit_tray_and_parse_as_the_js() {
        let f = conduit_fill(15.8, &[cab(5.0, 3.0)], FILL_DEFAULTS);
        assert!((f.area_mm2 - 196.066797510539).abs() < 1e-9);
        assert!((f.used_mm2 - 58.90486225480862).abs() < 1e-9);
        assert!((f.pct - 30.043262297708697).abs() < 1e-9);
        assert_eq!((f.count, f.limit_pct, f.ok, f.too_wide), (3.0, 40.0, true, false));
        assert!((f.free - 19.52185674940698).abs() < 1e-9);
        let f2 = conduit_fill(15.8, &[cab(9.0, 1.0)], FILL_DEFAULTS);
        assert_eq!((f2.count, f2.limit_pct, f2.ok), (1.0, 53.0, true));
        let f3 = conduit_fill(15.8, &[cab(20.0, 1.0)], FILL_DEFAULTS);
        assert_eq!((f3.ok, f3.too_wide), (false, true));
        let c = conduit_for("emt", &[cab(6.0, 9.0)], FILL_DEFAULTS).unwrap();
        assert_eq!((c.size, c.id, c.od), ("1-1/4", 35.1, 38.4));
        assert_eq!(conduit_sizes("emt"), ["1/2", "3/4", "1", "1-1/4", "1-1/2", "2", "2-1/2", "3", "3-1/2", "4"]);
        assert_eq!(conduit_sizes("pvc40"), ["1/2", "3/4", "1", "1-1/4", "1-1/2", "2", "2-1/2", "3", "4"]);
        let t = tray_fill(300.0, 100.0, &[cab(20.0, 10.0)], "area", TRAY_DEFAULT_PCT);
        assert!((t.used_mm2 - 3141.5926535897934).abs() < 1e-9);
        assert!((t.pct - 10.471975511965978).abs() < 1e-9);
        assert_eq!((t.count, t.limit_pct, t.ok, t.too_deep), (10.0, 50.0, true, false));
        assert!((t.free.unwrap() - 11858.407346410208).abs() < 1e-9);
        let l = tray_fill(300.0, 100.0, &[cab(30.0, 10.0)], "layer", TRAY_DEFAULT_PCT);
        assert_eq!((l.sum_od_mm, l.pct, l.limit_pct, l.layer_mm, l.ok, l.too_deep), (Some(300.0), 100.0, 100.0, Some(30.0), true, false));
        let l2 = tray_fill(300.0, 100.0, &[cab(30.0, 11.0)], "layer", TRAY_DEFAULT_PCT);
        assert_eq!((l2.ok, l2.sum_od_mm), (false, Some(330.0)));
        let parsed = parse_cables_csv(
            "Tag,Circuit,Type,Size,OD,N,From,To\nC1,L1,THHN,12,6,1,A,B\nC2,L1,THHN,12,x,1,A,B\nC1,L2,THHN,12,6,1,A,B\n,L2,x,1,6,1,A,B",
        );
        assert_eq!(parsed.cables.len(), 1);
        assert_eq!(parsed.errors.len(), 3);
        assert_eq!(parsed.errors.iter().map(|e| e.key).collect::<Vec<_>>(), vec!["od", "duplicate", "tag"]);
        let c0 = parsed.cables.first().unwrap();
        assert_eq!(
            (c0.tag.as_str(), c0.circuit.as_str(), c0.od_mm, c0.n, c0.from.as_str(), c0.to.as_str()),
            ("C1", "L1", 6.0, 1.0, "A", "B")
        );
        assert_eq!(parse_cables_csv("NoTag,OD\nA,5\n").errors.first().map(|e| e.key), Some("columns"));
        assert_eq!(parse_cables_csv("Tag,OD\nA,5\nB,5\nC,5\n").cables.len(), 3);
    }
}

//! PCF piping component files in and out of BimCraft's pipe runs (`app/mep/pcf-bim.js`). No DOM.
//!
//! The file format is the shared `interop/pcf` library (`cc_interop::pcf`); this file knows the runs:
//!
//! - `export_pcf(runs, header)` → `{ text, model, problems }`: every part the model draws (`plan_layout`) becomes a
//!   component: straight pipe → PIPE, a turn → ELBOW (90° ±1°) or BEND, a tee → TEE with its branch point, a size change
//!   → REDUCER-CONCENTRIC, a valve → VALVE. Bores are nominal diameters in mm; an elbow's CENTRE-POINT is the corner (where
//!   its two legs meet).
//! - `import_pcf(model)` → `{ runs, problems }`: `runs` are pipe run specs (`kind`, `mat`, `cls`, `size` as an NPS label,
//!   `points`, `valves`, `line`, `system`, `pipeline`, `bore`). Straight chains through elbows, bends, valves, flanges and
//!   the run-through of a tee become one run; a size change (reducer) starts a new run; a tee's branch is its own run that
//!   starts at the tee's centre. PIPE with no neighbours still becomes a run of its own.

use cc_interop::pcf::{PcfComponent, PcfEnd, PcfModel, PcfPipeline, PcfProblem, PcfUnits, connect, write_pcf};

use crate::mep_layout::LayoutPart;
use crate::mep_model::{Run, RunValve, section_of};
use crate::mep_oem::OemRegistry;
use crate::pipe_specs::SpecRegistry;

/// The NPS → DN table (mm): the sizes a bore is named by.
pub const NPS_DN: [(&str, f64); 24] = [
    ("1/2", 15.0),
    ("3/4", 20.0),
    ("1", 25.0),
    ("1-1/4", 32.0),
    ("1 1/4", 32.0),
    ("1-1/2", 40.0),
    ("1 1/2", 40.0),
    ("2", 50.0),
    ("2-1/2", 65.0),
    ("2 1/2", 65.0),
    ("3", 80.0),
    ("3-1/2", 90.0),
    ("3 1/2", 90.0),
    ("4", 100.0),
    ("5", 125.0),
    ("6", 150.0),
    ("8", 200.0),
    ("10", 250.0),
    ("12", 300.0),
    ("14", 350.0),
    ("16", 400.0),
    ("18", 450.0),
    ("20", 500.0),
    ("24", 600.0),
];

/// `dnOfNps(label)`: the DN (mm) of an NPS label, or None.
pub fn dn_of_nps(label: &str) -> Option<f64> {
    NPS_DN.iter().find(|(k, _)| *k == label).map(|(_, v)| *v)
}

/// `npsOfDn(dn)`: the NPS label of a DN (mm) — the first of the table whose DN rounds to it, the dashed spelling.
pub fn nps_of_dn(dn: f64) -> Option<&'static str> {
    let r = crate::js::round(dn);
    NPS_DN.iter().find(|(k, v)| *v == r && !k.contains(' ')).map(|(k, _)| *k)
}

fn nearest_dn(dn: f64) -> f64 {
    NPS_DN.iter().map(|(_, v)| *v).fold(50.0_f64, |b, v| if (v - dn).abs() < (b - dn).abs() { v } else { b })
}

/// `bore(sec)`: the nominal diameter (mm) of a section — its NPS as a DN when the NPS names one, else its OD (or
/// width/height) to 0.1 mm.
fn bore(sec: Option<&crate::mep_model::Section>) -> f64 {
    let Some(sec) = sec else { return 0.0 };
    let nps = sec.nps.unwrap_or(0.0);
    if let Some(dn) = dn_of_nps(&crate::js::num_str(nps)) {
        return dn;
    }
    let v = sec.od.unwrap_or(sec.w);
    format!("{:.1}", v).parse::<f64>().unwrap_or(v)
}

fn valve_skey(kind: &str) -> &'static str {
    match kind {
        "gate" => "VVFL",
        "ball" => "VBFL",
        "globe" => "VGFL",
        "check" => "VCFL",
        _ => "VVFL",
    }
}

fn kind_of_skey(k: &str) -> &'static str {
    let s = k.to_uppercase();
    if s.starts_with("VB") {
        "ball"
    } else if s.starts_with("VC") {
        "check"
    } else if s.starts_with("VG") || s.starts_with("VL") {
        "globe"
    } else {
        "gate"
    }
}

fn end_at(p: [f64; 3], bore: f64) -> PcfEnd {
    PcfEnd { x: p[0], y: p[1], z: p[2], bore, end: String::new() }
}

fn to_fixed(x: f64, d: usize) -> f64 {
    let mut s = format!("{:.*}", d, x);
    s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    s.parse::<f64>().unwrap_or(x)
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn len(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = len(a);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// The point where line (p, d) passes nearest to line (q, e) — their meeting point for legs that lie in one plane.
fn line_meet(p: [f64; 3], d: [f64; 3], q: [f64; 3], e: [f64; 3]) -> Option<[f64; 3]> {
    let w = sub(p, q);
    let (a, b, c) = (dot(d, d), dot(d, e), dot(e, e));
    let (dd, ee) = (dot(d, w), dot(e, w));
    let den = a * c - b * b;
    if den.abs() < 1e-9 {
        return None;
    }
    let s = (b * ee - c * dd) / den;
    let t = (a * ee - b * dd) / den;
    let p1 = [p[0] + d[0] * s, p[1] + d[1] * s, p[2] + d[2] * s];
    let p2 = [q[0] + e[0] * t, q[1] + e[1] * t, q[2] + e[2] * t];
    if len(sub(p1, p2)) < 2.0 { Some([(p1[0] + p2[0]) / 2.0, (p1[1] + p2[1]) / 2.0, (p1[2] + p2[2]) / 2.0]) } else { None }
}

/// `along(pts, p)`: mm along a polyline of the place nearest to p, to 0.1 mm.
fn along(pts: &[[f64; 3]], p: [f64; 3]) -> f64 {
    let mut off = f64::INFINITY;
    let mut s = 0.0_f64;
    let mut run = 0.0_f64;
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        let l = len(sub(b, a));
        let d = unit(sub(b, a));
        let t = crate::js::max(0.0, crate::js::min(l, dot(sub(p, a), d)));
        let q = [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t];
        let o = len(sub(p, q));
        if o < off {
            off = o;
            s = run + t;
        }
        run += l;
    }
    to_fixed(s, 1)
}

fn problem(code: &'static str, severity: &'static str, vars: Vec<(String, String)>, text: String) -> PcfProblem {
    PcfProblem { code, severity, vars: vars.into_iter().collect(), text }
}

fn counted(code: &'static str, severity: &'static str, n: usize, text: &str) -> Option<PcfProblem> {
    if n == 0 {
        return None;
    }
    let ns = crate::js::num_str(n as f64);
    Some(problem(code, severity, vec![("n".to_string(), ns.clone())], format!("{ns} {text}")))
}

/// `exportPcf`'s answer: the text, the model it wrote and the problems.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExportPcf {
    pub text: String,
    pub model: PcfModel,
    pub problems: Vec<PcfProblem>,
}

fn base_model() -> PcfModel {
    PcfModel {
        format: cc_interop::pcf::FORMAT.into(),
        units: PcfUnits::default(),
        header: Vec::new(),
        pipelines: Vec::new(),
        problems: Vec::new(),
    }
}

/// `exportPcf(runs, { header })`: the pipe runs as a PCF model and text. Every part the model draws becomes a component
/// (straight lengths PIPE, turns ELBOW within 1° of 90° else BEND with the corner at the leg meeting point, tees TEE with
/// the branch point, size changes REDUCER-CONCENTRIC, valves VALVE with their SKEY and TAG); runs are grouped into
/// pipelines by their spool prefix (the system code and line) with a `-<guid4>` suffix when the prefix repeats.
pub fn export_pcf(runs: &[Run], reg: Option<&SpecRegistry>, _oems: Option<&OemRegistry>, header: bool) -> ExportPcf {
    let mut problems: Vec<PcfProblem> = Vec::new();
    let mut model = base_model();
    let pipes: Vec<&Run> = runs.iter().filter(|r| r.kind == "pipe").collect();
    if pipes.is_empty() {
        problems.push(problem("pcf.export.none", "error", Vec::new(), "There are no pipe runs to export.".into()));
        return ExportPcf { text: String::new(), model, problems };
    }
    // planLayout writes weld cuts on its copies, never on the model's runs
    let mut prs: Vec<crate::mep_write::PlannedRun> = pipes.iter().map(|r| crate::mep_write::plan_run(r, reg)).collect();
    let l = match crate::mep_write::plan_layout(&mut prs) {
        Ok(l) => l,
        Err(e) => {
            let key = e.key.to_string();
            problems.push(problem(
                "pcf.export.layout",
                "error",
                vec![("key".to_string(), key.clone())],
                format!("The runs cannot be laid out as parts, so there is nothing to write ({key})."),
            ));
            return ExportPcf { text: String::new(), model, problems };
        }
    };
    let mut by_line: Vec<(String, PcfPipeline)> = Vec::new();
    let (mut not_steel, mut skipped) = (0usize, 0usize);
    for r in &pipes {
        let lay = l.runs.iter().find(|(g, _)| *g == r.guid).map(|(_, ps)| ps.clone());
        let Some(parts) = lay else {
            skipped += 1;
            continue;
        };
        if r.mat != "steel" {
            not_steel += 1;
        }
        let prefix = crate::mep_spools::spool_prefix(&crate::mep_write::spool_run(r));
        let ref_ = if by_line.iter().any(|(k, _)| *k == prefix) {
            format!("{prefix}-{}", r.guid.chars().take(4).collect::<String>())
        } else {
            prefix.clone()
        };
        let sec = section_of(r, reg);
        let br = bore(sec.as_ref());
        let mut comps: Vec<PcfComponent> = Vec::new();
        for part in &parts {
            match part {
                LayoutPart::Segment { a, b, .. } => comps.push(PcfComponent {
                    r#type: "PIPE".into(),
                    ends: vec![end_at(*a, br), end_at(*b, br)],
                    ..PcfComponent::default()
                }),
                LayoutPart::Bend { b: g, .. } => {
                    let t = g.r * (g.th / 2.0).tan();
                    let corner = [g.p0[0] + g.d1[0] * t, g.p0[1] + g.d1[1] * t, g.p0[2] + g.d1[2] * t];
                    let deg = g.th * 180.0 / std::f64::consts::PI;
                    comps.push(PcfComponent {
                        r#type: if (deg - 90.0).abs() < 1.0 { "ELBOW".into() } else { "BEND".into() },
                        ends: vec![end_at(g.p0, br), end_at(g.p1, br)],
                        centre: Some(corner),
                        skey: "ELBW".into(),
                        angle: Some(to_fixed(deg, 2)),
                        ..PcfComponent::default()
                    });
                }
                LayoutPart::Tee { at, d, m, bd, mb, branch_sec, .. } => {
                    let e0 = [at[0] - d[0] * m, at[1] - d[1] * m, at[2] - d[2] * m];
                    let e1 = [at[0] + d[0] * m, at[1] + d[1] * m, at[2] + d[2] * m];
                    let bpt = [at[0] + bd[0] * mb, at[1] + bd[1] * mb, at[2] + bd[2] * mb];
                    let bb = {
                        let s = Some(branch_sec);
                        let nps = s.and_then(|x| x.nps).unwrap_or(0.0);
                        match dn_of_nps(&crate::js::num_str(nps)) {
                            Some(dn) => dn,
                            None => {
                                let v = s.and_then(|x| x.od).unwrap_or_else(|| s.map(|x| x.w).unwrap_or(0.0));
                                format!("{:.1}", v).parse::<f64>().unwrap_or(v)
                            }
                        }
                    };
                    comps.push(PcfComponent {
                        r#type: "TEE".into(),
                        ends: vec![end_at(e0, br), end_at(e1, br)],
                        centre: Some(*at),
                        branch: Some(end_at(bpt, bb)),
                        skey: "TEBW".into(),
                        ..PcfComponent::default()
                    });
                }
                LayoutPart::Reducer { a, b: b2, from, to, .. } => {
                    let bf = bore(Some(from));
                    let bt = bore(Some(to));
                    comps.push(PcfComponent {
                        r#type: "REDUCER-CONCENTRIC".into(),
                        ends: vec![end_at(*a, bf), end_at(*b2, bt)],
                        skey: "RCBW".into(),
                        ..PcfComponent::default()
                    });
                }
                LayoutPart::Valve { a, b: b2, valve, .. } => comps.push(PcfComponent {
                    r#type: "VALVE".into(),
                    ends: vec![end_at(*a, br), end_at(*b2, br)],
                    skey: valve_skey(&valve.kind).into(),
                    attrs: vec![("TAG".to_string(), if valve.kind.is_empty() { "valve".to_string() } else { valve.kind.clone() })],
                    ..PcfComponent::default()
                }),
            }
        }
        let pl = match by_line.iter_mut().find(|(k, _)| *k == ref_) {
            Some((_, pl)) => pl,
            None => {
                let spec: String = [r.mat.as_str(), r.cls.as_str(), r.size.as_str()]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join("-")
                    .to_uppercase();
                by_line.push((
                    ref_.clone(),
                    PcfPipeline {
                        r#ref: ref_.clone(),
                        attrs: vec![("PIPING-SPEC".to_string(), spec), ("FLUID".to_string(), r.system.to_uppercase())],
                        components: Vec::new(),
                    },
                ));
                &mut by_line.last_mut().map(|(_, p)| p).expect("just pushed")
            }
        };
        pl.components.extend(comps);
    }
    model.pipelines = by_line.into_iter().map(|(_, p)| p).collect();
    if let Some(p) = counted(
        "pcf.export.material",
        "note",
        not_steel,
        "run(s) are not steel; PCF is written for butt-weld pipe, so their fittings carry steel component keys.",
    ) {
        problems.push(p);
    }
    if let Some(p) = counted("pcf.export.skipped", "warning", skipped, "run(s) have no size the tables make and were left out.") {
        problems.push(p);
    }
    let text = write_pcf(&model, header);
    ExportPcf { text, model, problems }
}

/// A run spec `importPcf` produces — the shape `placeRun` takes, with the pipeline it came from and its bore (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PcfRun {
    pub kind: &'static str,
    pub mat: &'static str,
    /// the default steel class (`DEFAULT_CLASS.steel`)
    pub cls: &'static str,
    pub size: String,
    pub points: Vec<[f64; 3]>,
    pub valves: Vec<RunValve>,
    pub line: String,
    pub system: &'static str,
    pub pipeline: String,
    pub bore: f64,
}

/// `importPcf`'s answer: the runs and the problems.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImportPcf {
    pub runs: Vec<PcfRun>,
    pub problems: Vec<PcfProblem>,
}

#[derive(Debug, Clone)]
struct ChainItem {
    c: usize,
    from: usize,
    valve_at: Option<[f64; 3]>,
}

fn through(ty: &str) -> bool {
    matches!(
        ty,
        "PIPE"
            | "TEE"
            | "CROSS"
            | "ELBOW"
            | "BEND"
            | "VALVE"
            | "FLANGE"
            | "COUPLING"
            | "UNION"
            | "GASKET"
            | "FILTER"
            | "INSTRUMENT"
            | "PIPE-FIXED"
            | "MISC-COMPONENT"
    )
}

fn point_of(e: &PcfEnd) -> [f64; 3] {
    [e.x, e.y, e.z]
}

/// Walking along a chain: the polyline (first start, each elbow's corner, the last end) with repeated points dropped, the
/// valves at their middles in mm along it, and the bore.
fn spec_of(comps: &[&PcfComponent], chain: &mut [ChainItem]) -> (Vec<[f64; 3]>, Vec<RunValve>, f64) {
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut dn: Option<f64> = None;
    let n = chain.len();
    for i in 0..n {
        let c = comps[chain[i].c];
        let in_end = c.ends.get(chain[i].from).cloned().unwrap_or_default();
        let out_end = c.ends.get(1 - chain[i].from).cloned().unwrap_or_default();
        if i == 0 {
            pts.push(point_of(&in_end));
        }
        if dn.is_none() {
            dn = Some(if in_end.bore != 0.0 { in_end.bore } else { out_end.bore });
        }
        if c.r#type == "ELBOW" || c.r#type == "BEND" {
            // the corner: from the neighbouring legs when both are known; otherwise the file's centre point
            let prev = if i > 0 { Some(&chain[i - 1]) } else { None };
            let next = if i + 1 < n { Some(&chain[i + 1]) } else { None };
            let dir_in = prev.map(|pv| {
                let pc = comps[pv.c];
                let e = pc.ends.get(pv.from).cloned().unwrap_or_default();
                unit(sub(point_of(&in_end), point_of(&e)))
            });
            let dir_out = next.map(|nx| {
                let nc = comps[nx.c];
                let e = nc.ends.get(1 - nx.from).cloned().unwrap_or_default();
                unit(sub(point_of(&e), point_of(&out_end)))
            });
            let mut corner = c.centre;
            if let (Some(di), Some(do_)) = (dir_in, dir_out)
                && let Some(q) = line_meet(point_of(&in_end), di, point_of(&out_end), do_)
            {
                corner = Some(q);
            }
            pts.push(corner.unwrap_or_else(|| point_of(&in_end)));
        } else if c.r#type == "VALVE" || c.r#type == "FLANGE" {
            if c.r#type == "VALVE" {
                chain[i].valve_at = Some([(in_end.x + out_end.x) / 2.0, (in_end.y + out_end.y) / 2.0, (in_end.z + out_end.z) / 2.0]);
            }
        }
        if i == n - 1 {
            pts.push(point_of(&out_end));
        }
    }
    // drop repeated points (against the previous point as given)
    let mut clean: Vec<[f64; 3]> = Vec::new();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 || len(sub(*p, pts[i - 1])) > 0.5 {
            clean.push(*p);
        }
    }
    let mut valves: Vec<RunValve> = Vec::new();
    for s in chain.iter() {
        if let Some(at) = s.valve_at {
            valves.push(RunValve { s: along(&clean, at), kind: kind_of_skey(&comps[s.c].skey).into(), fam: None, kpa: None });
        }
    }
    (clean, valves, dn.unwrap_or(0.0))
}

/// `importPcf(model)`: straight chains through elbows, bends, valves, flanges and the run-through of a tee become one pipe
/// run each (steel schedule 40, chilled water); a reducer starts a new run; a tee's branch is its own run from the tee's
/// centre. Problems: reducers not carried, tees as branch runs, unknown types left out, non-standard bores sized to the
/// nearest, and no pipe at all.
pub fn import_pcf(model: &PcfModel) -> ImportPcf {
    let mut problems: Vec<PcfProblem> = Vec::new();
    let mut runs: Vec<PcfRun> = Vec::new();
    let (mut reduced, mut tees, mut unk, mut sizes, mut _coarse) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for pl in &model.pipelines {
        let comps: Vec<&PcfComponent> = pl.components.iter().filter(|c| c.ends.len() >= 2 || c.r#type == "SUPPORT").collect();
        let cr = connect(&pl.components.iter().filter(|c| c.ends.len() >= 2 || c.r#type == "SUPPORT").cloned().collect::<Vec<_>>(), 0.6);
        let joins = cr.joins;
        let mut adj: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); comps.len()];
        for &(a, ka, b, kb) in &joins {
            adj[a].push((ka, b, kb));
            adj[b].push((kb, a, ka));
        }
        let mut done: Vec<bool> = vec![false; comps.len()];
        let mut nruns_before = runs.len();
        let emit = |chain: &mut [ChainItem], _tag: Option<&str>, runs: &mut Vec<PcfRun>, sizes: &mut usize| {
            let (clean, valves, dn) = spec_of(&comps, chain);
            if clean.len() < 2 {
                return;
            }
            let nps = if dn != 0.0 { nps_of_dn(dn) } else { None };
            if dn != 0.0 && nps.is_none() {
                *sizes += 1;
            }
            let size = nps.or_else(|| nps_of_dn(nearest_dn(dn))).unwrap_or("2").to_string();
            runs.push(PcfRun {
                kind: "pipe",
                mat: "steel",
                cls: "40",
                size,
                points: clean,
                valves,
                line: pl.r#ref.clone(),
                system: "chw",
                pipeline: pl.r#ref.clone(),
                bore: dn,
            });
        };
        // walk: repeat from any unused pipe-ish component with at least two ends
        for ci in 0..comps.len() {
            if done[ci] || !through(&comps[ci].r#type) || comps[ci].ends.len() < 2 {
                continue;
            }
            // extend backwards to the start of the chain
            let mut start_c = ci;
            let mut start_from = 0usize;
            let mut guard = 0usize;
            loop {
                let back = adj[start_c]
                    .iter()
                    .find(|&&(k, to, k_to)| k == start_from && through(&comps[to].r#type) && k_to < 2 && !done[to])
                    .map(|&(_, to, k_to)| (to, k_to));
                let Some((to, k_to)) = back else { break };
                guard += 1;
                if guard > comps.len() {
                    break;
                }
                start_c = to;
                start_from = 1 - k_to;
            }
            let mut chain: Vec<ChainItem> = Vec::new();
            let mut cur = start_c;
            let mut from = start_from;
            let mut g2 = 0usize;
            loop {
                done[cur] = true;
                chain.push(ChainItem { c: cur, from, valve_at: None });
                let nx = adj[cur].iter().find(|&&(k, _, _)| k == 1 - from).map(|&(_, to, k_to)| (to, k_to));
                let Some((to, k_to)) = nx else { break };
                if done[to] || !through(&comps[to].r#type) || k_to > 1 {
                    break;
                }
                g2 += 1;
                if g2 > comps.len() {
                    break;
                }
                cur = to;
                from = k_to;
            }
            emit(&mut chain, None, &mut runs, &mut sizes);
        }
        // tees: the run through is split by it; the branch starts at the centre
        for (i, c) in comps.iter().enumerate() {
            if !matches!(c.r#type.as_str(), "TEE" | "CROSS" | "OLET") {
                continue;
            }
            tees += 1;
            let (Some(b), Some(centre)) = (c.branch.clone(), c.centre) else { continue };
            let nb = adj[i].iter().find(|&&(k, _, _)| k == 2).map(|&(_, to, k_to)| (to, k_to));
            if let Some((to, _)) = nb {
                if through(&comps[to].r#type) && !done[to] {
                    // handled by the chain walk above
                }
            } else {
                runs.push(PcfRun {
                    kind: "pipe",
                    mat: "steel",
                    cls: "40",
                    size: nps_of_dn(b.bore).unwrap_or("2").to_string(),
                    points: vec![centre, point_of(&b)],
                    valves: Vec::new(),
                    line: pl.r#ref.clone(),
                    system: "chw",
                    pipeline: pl.r#ref.clone(),
                    bore: b.bore,
                });
            }
        }
        // the branch run's first point is the tee centre: put it in front of runs that start at a tee's branch point
        let pl_runs: Vec<usize> = (nruns_before..runs.len()).collect();
        for ri in pl_runs {
            for c in &comps {
                if c.r#type == "TEE"
                    && let (Some(b), Some(centre)) = (c.branch.clone(), c.centre)
                    && !runs[ri].points.is_empty()
                    && len(sub(runs[ri].points[0], point_of(&b))) < 0.6
                {
                    runs[ri].points.insert(0, centre);
                }
            }
        }
        reduced += comps.iter().filter(|c| c.r#type.starts_with("REDUCER")).count();
        unk += comps
            .iter()
            .filter(|c| {
                !through(&c.r#type)
                    && !matches!(c.r#type.as_str(), "TEE" | "CROSS" | "OLET" | "SUPPORT" | "WELD" | "CAP" | "FLANGE-BLIND")
                    && !c.r#type.starts_with("REDUCER")
            })
            .count();
        _coarse += comps.iter().filter(|c| c.r#type == "BEND" && c.angle.is_some_and(|a| (a - 90.0).abs() > 5.0 && a < 175.0)).count();
        let _ = &mut nruns_before;
    }
    if let Some(p) = counted(
        "pcf.import.reducer",
        "note",
        reduced,
        "reducer(s) are not carried: a size change starts a new run and the model lays its own reducer where two runs of different sizes meet.",
    ) {
        problems.push(p);
    }
    if let Some(p) = counted(
        "pcf.import.tee",
        "note",
        tees,
        "tee(s) or branch connection(s) became a branch run starting at the tee center; the model lays its own tee.",
    ) {
        problems.push(p);
    }
    if let Some(p) =
        counted("pcf.import.type", "warning", unk, "component(s) of a type this step does not turn into pipe runs were left out.")
    {
        problems.push(p);
    }
    if let Some(p) =
        counted("pcf.import.size", "warning", sizes, "run(s) have a bore that is not a standard pipe size; the nearest size was used.")
    {
        problems.push(p);
    }
    if runs.is_empty() {
        problems.push(problem("pcf.import.none", "error", Vec::new(), "No straight pipe was found to build runs from.".into()));
    }
    ImportPcf { runs, problems }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    #[test]
    fn pcf_export_import_dn_and_nps_as_the_js() {
        // dnOfNps / npsOfDn
        assert_eq!(dn_of_nps("3/4"), Some(20.0));
        assert_eq!(dn_of_nps("1-1/4"), Some(32.0));
        assert_eq!(dn_of_nps("1 1/4"), Some(32.0));
        assert_eq!(dn_of_nps("2"), Some(50.0));
        assert_eq!(dn_of_nps("zzz"), None);
        assert_eq!(nps_of_dn(20.0), Some("3/4"));
        assert_eq!(nps_of_dn(32.0), Some("1-1/4"));
        assert_eq!(nps_of_dn(25.0), Some("1"));
        assert_eq!(nps_of_dn(999.0), None);

        // exportPcf: an L-shaped steel hw 2" run with a gate valve, a second run on the same line, a copper chw run
        use crate::draw::editor::Editor;
        use crate::draw::writer::W;
        use crate::mep_model::{RunValve, read_runs};
        use crate::mep_write::{WriteCtx, add_valve, place_run_in};
        use serde_json::json;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let p1 = place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "pipe", "system": "hw", "mat": "steel", "cls": "40", "size": "2", "shape": "round",
                "points": [[0, 0, 0], [6000, 0, 0], [6000, 7000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null], "line": "L01"}),
            None,
            None,
        )
        .unwrap();
        add_valve(&mut w, &mut ctx, &p1.guid, 2000.0, "gate", None, None, None, None).unwrap();
        let p2 = place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "pipe", "system": "hw", "mat": "steel", "cls": "40", "size": "2", "shape": "round",
                "points": [[0, 9000, 0], [3000, 9000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null], "line": "L01"}),
            None,
            None,
        )
        .unwrap();
        let p3 = place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "pipe", "system": "chw", "mat": "copper", "cls": "L", "size": "1", "shape": "round",
                "points": [[0, 12000, 0], [2000, 12000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            None,
            None,
        )
        .unwrap();
        let all = read_runs(&mut w).unwrap();
        let pick = |g: &str| all.iter().find(|r| r.guid == g).unwrap().clone();
        let (r1, r2, r3) = (pick(&p1.guid), pick(&p2.guid), pick(&p3.guid));
        let out = export_pcf(&[r1.clone(), r2.clone(), r3.clone()], None, None, true);
        assert_eq!(out.model.format, "cadcraft-pcf");
        assert_eq!((out.model.units.coords.as_str(), out.model.units.bore.as_str(), out.model.units.weight.as_str()), ("MM", "MM", "KGS"));
        assert_eq!(out.model.pipelines.len(), 3);
        let g2 = &p2.guid[..4];
        let refs: Vec<&str> = out.model.pipelines.iter().map(|p| p.r#ref.as_str()).collect();
        assert_eq!(refs, vec!["HW-L01", format!("HW-L01-{g2}").as_str(), "CHW-0"]);
        assert_eq!(
            out.model.pipelines[0].attrs,
            vec![("PIPING-SPEC".to_string(), "STEEL-40-2".to_string()), ("FLUID".to_string(), "HW".to_string())]
        );
        assert_eq!(
            out.model.pipelines[2].attrs,
            vec![("PIPING-SPEC".to_string(), "COPPER-L-1".to_string()), ("FLUID".to_string(), "CHW".to_string())]
        );
        // the parts of the first run: PIPE, VALVE, PIPE, ELBOW, PIPE
        let types: Vec<&str> = out.model.pipelines[0].components.iter().map(|c| c.r#type.as_str()).collect();
        assert_eq!(types, vec!["PIPE", "VALVE", "PIPE", "ELBOW", "PIPE"]);
        let valve = &out.model.pipelines[0].components[1];
        assert_eq!((valve.skey.as_str(), valve.attrs.clone()), ("VVFL", vec![("TAG".to_string(), "gate".to_string())]));
        close(valve.ends[0].bore, 50.0);
        let elbow = &out.model.pipelines[0].components[3];
        assert_eq!(elbow.skey, "ELBW");
        assert_eq!(elbow.angle, Some(90.0));
        close(elbow.centre.unwrap()[0], 6000.0);
        close(elbow.centre.unwrap()[1], 0.0);
        // the text: the header, the pipelines and the component lines
        assert!(out.text.starts_with("ISOGEN-FILES ISOGEN.FLS\r\nUNITS-BORE MM\r\nUNITS-CO-ORDS MM\r\nUNITS-WEIGHT KGS\r\n"));
        assert!(out.text.contains("PIPELINE-REFERENCE HW-L01\r\n    PIPING-SPEC STEEL-40-2\r\n    FLUID HW\r\nPIPE\r\n"));
        assert!(out.text.contains("    END-POINT 0 0 0 50\r\n"));
        assert!(out.text.contains("VALVE\r\n"));
        assert!(out.text.contains("    SKEY VVFL\r\n    TAG gate\r\n"));
        assert!(out.text.contains("    ANGLE 9000\r\n"));
        assert!(out.text.contains("    CENTRE-POINT 6000 0 0\r\n"));
        assert!(out.text.contains(&format!("PIPELINE-REFERENCE HW-L01-{g2}\r\n")));
        assert!(out.text.contains("PIPELINE-REFERENCE CHW-0\r\n"));
        // the copper run: the material note
        assert_eq!(out.problems.len(), 1);
        assert_eq!((out.problems[0].code, out.problems[0].severity), ("pcf.export.material", "note"));
        assert_eq!(out.problems[0].vars.get("n").map(String::as_str), Some("1"));
        assert_eq!(
            out.problems[0].text,
            "1 run(s) are not steel; PCF is written for butt-weld pipe, so their fittings carry steel component keys."
        );
        // header=false leaves the header out
        let bare = export_pcf(&[r1.clone()], None, None, false);
        assert!(bare.text.starts_with("PIPELINE-REFERENCE HW-L01\r\n"));
        // no pipe runs at all
        let none = export_pcf(&[], None, None, true);
        assert_eq!(none.text, "");
        assert_eq!((none.problems[0].code, none.problems[0].severity), ("pcf.export.none", "error"));
        assert_eq!(none.problems[0].text, "There are no pipe runs to export.");
        // a layout refusal: a valve too close to the run's start
        let mut short = r2.clone();
        short.valves = vec![RunValve { s: 10.0, kind: "gate".into(), fam: None, kpa: None }];
        let refused = export_pcf(&[short], None, None, true);
        assert_eq!(refused.text, "");
        assert_eq!((refused.problems[0].code, refused.problems[0].severity), ("pcf.export.layout", "error"));
        assert_eq!(refused.problems[0].vars.get("key").map(String::as_str), Some("mep.err.short.at"));
        assert_eq!(refused.problems[0].text, "The runs cannot be laid out as parts, so there is nothing to write (mep.err.short.at).");

        // importPcf: a pipeline of PIPE, ELBOW, VALVE; a tee with a branch pipe; a reducer; an unknown type; a non-standard bore
        let pcf_text = [
            "PIPELINE-REFERENCE PL1",
            "PIPE",
            "    END-POINT 0 0 0 50",
            "    END-POINT 1000 0 0 50",
            "ELBOW",
            "    END-POINT 1000 0 0 50",
            "    END-POINT 1000 500 0 50",
            "    CENTRE-POINT 1000 0 400",
            "VALVE",
            "    END-POINT 1000 500 0 50",
            "    END-POINT 1000 700 0 50",
            "    SKEY VBFL",
            "PIPELINE-REFERENCE PL2",
            "TEE",
            "    END-POINT 0 0 0 50",
            "    END-POINT 2000 0 0 50",
            "    CENTRE-POINT 1000 0 0",
            "    BRANCH1-POINT 1000 500 0 40",
            "PIPE",
            "    END-POINT 1000 500 0 40",
            "    END-POINT 1000 1500 0 40",
            "PIPELINE-REFERENCE PL3",
            "PIPE",
            "    END-POINT 0 0 0 50",
            "    END-POINT 500 0 0 50",
            "REDUCER-CONCENTRIC",
            "    END-POINT 500 0 0 50",
            "    END-POINT 600 0 0 40",
            "PIPE",
            "    END-POINT 600 0 0 40",
            "    END-POINT 1000 0 0 40",
            "PIPELINE-REFERENCE PL4",
            "MYSTERY",
            "    END-POINT 0 0 0 50",
            "    END-POINT 10 0 0 50",
            "PIPELINE-REFERENCE PL5",
            "PIPE",
            "    END-POINT 0 0 0 55",
            "    END-POINT 100 0 0 55",
        ]
        .join("\r\n");
        let model = cc_interop::pcf::read_pcf(&pcf_text).unwrap();
        assert_eq!(model.problems.len(), 1); // the ELBOW's centre point is not equidistant: it reads with a warning
        assert_eq!(model.problems[0].code, "pcf.elbow.centre");
        let imp = import_pcf(&model);
        // PL1: one run through the elbow and the valve, the corner taken from the legs (1000, 0), the ball valve at 1600 mm
        let r1i = imp.runs.iter().find(|r| r.pipeline == "PL1").unwrap();
        assert_eq!(
            (r1i.kind, r1i.mat, r1i.cls, r1i.size.as_str(), r1i.line.as_str(), r1i.system),
            ("pipe", "steel", "40", "2", "PL1", "chw")
        );
        assert_eq!(r1i.points, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 700.0, 0.0]]);
        assert_eq!(r1i.valves.len(), 1);
        assert_eq!(r1i.valves[0].kind, "ball");
        close(r1i.valves[0].s, 1600.0);
        close(r1i.bore, 50.0);
        // PL2: the run through the tee, and the branch run with the tee's centre put in front of its start
        let pl2: Vec<&PcfRun> = imp.runs.iter().filter(|r| r.pipeline == "PL2").collect();
        assert_eq!(pl2.len(), 2);
        assert_eq!(pl2[0].points, vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
        assert_eq!(pl2[0].size, "2");
        assert_eq!(pl2[1].points, vec![[1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0], [1000.0, 1500.0, 0.0]]);
        assert_eq!(pl2[1].size, "1-1/2");
        // PL3: the reducer starts a new run
        let pl3: Vec<&PcfRun> = imp.runs.iter().filter(|r| r.pipeline == "PL3").collect();
        assert_eq!(pl3.len(), 2);
        assert_eq!(pl3[0].points, vec![[0.0, 0.0, 0.0], [500.0, 0.0, 0.0]]);
        assert_eq!((pl3[0].size.as_str(), pl3[0].bore), ("2", 50.0));
        assert_eq!(pl3[1].points, vec![[600.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        assert_eq!((pl3[1].size.as_str(), pl3[1].bore), ("1-1/2", 40.0));
        // PL5: a bore that is no standard size runs at the nearest (50 → NPS 2) with a warning
        let pl5 = imp.runs.iter().find(|r| r.pipeline == "PL5").unwrap();
        assert_eq!(pl5.size, "2");
        close(pl5.bore, 55.0);
        // the problems, in order
        let codes: Vec<&str> = imp.problems.iter().map(|p| p.code).collect();
        assert_eq!(codes, vec!["pcf.import.reducer", "pcf.import.tee", "pcf.import.type", "pcf.import.size"], "{:?}", imp.problems);
        assert_eq!(imp.problems[0].vars.get("n").map(String::as_str), Some("1"));
        assert_eq!(imp.problems[2].text, "1 component(s) of a type this step does not turn into pipe runs were left out.");
        // nothing to build runs from
        let empty = import_pcf(&cc_interop::pcf::read_pcf("PIPELINE-REFERENCE P\r\n").unwrap());
        assert!(empty.runs.is_empty());
        assert_eq!((empty.problems[0].code, empty.problems[0].severity), ("pcf.import.none", "error"));
        assert_eq!(empty.problems[0].text, "No straight pipe was found to build runs from.");

        // the round trip: export → read → import gives the run's corners and the valve back
        let exp = export_pcf(&[r1.clone()], None, None, true);
        let rd = cc_interop::pcf::read_pcf(&exp.text).unwrap();
        assert!(rd.problems.is_empty(), "{:?}", rd.problems);
        let back = import_pcf(&rd);
        assert!(back.problems.is_empty(), "{:?}", back.problems);
        assert_eq!(back.runs.len(), 1);
        let b = &back.runs[0];
        assert_eq!((b.mat, b.cls, b.size.as_str(), b.line.as_str(), b.pipeline.as_str()), ("steel", "40", "2", "HW-L01", "HW-L01"));
        close(b.points[0][0], 0.0);
        close(b.points[1][0], 6000.0);
        close(b.points[1][1], 0.0);
        close(b.points[2][0], 6000.0);
        close(b.points[2][1], 7000.0);
        assert_eq!(b.points.len(), 3);
        assert_eq!(b.valves.len(), 1);
        assert_eq!(b.valves[0].kind, "gate");
        close(b.valves[0].s, 2000.0);
    }
}

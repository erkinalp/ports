//! PCF piping component files: the plain-text file that pipe-stress and isometric programs read and write (a keyword
//! per component at column 0, its END-POINT / CENTRE-POINT / BRANCH1-POINT / SKEY lines indented under it). DOM-free,
//! import-free. Written from the format as the tools document it (keywords, layout, units); no program's source was read.
//!
//! ```text
//! model = { format: 'cadcraft-pcf', units: { coords, bore, weight }, header: [[key, value]], problems: [problem],
//!           pipelines: [{ ref, attrs: [[key, value]], components: [component] }] }
//! component = { type, ends: [{ x, y, z, bore, end }], centre: [x, y, z] | null, branch: { x, y, z, bore, end } | null,
//!               at: [x, y, z] | null (CO-ORDS), skey, angle (degrees) | null, attrs: [[key, value]], line }
//! ```
//!
//! Everything inside the model is millimetres (coordinates AND bores); the reader converts what the file says in
//! UNITS-CO-ORDS / UNITS-BORE, the writer says MM. Problems are plain data: one per kind of loss.

use std::collections::BTreeMap;

/// The format name in a model.
pub const FORMAT: &str = "cadcraft-pcf";
/// The reader's caps: bytes (UTF-16 units of the text) and lines.
pub const LIMITS: (usize, usize) = (32 * 1024 * 1024, 400_000);

fn js_num(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

fn num_str(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.fract() == 0.0 && x.abs() < 9e15 {
        return format!("{:.0}", x);
    }
    format!("{}", x)
}

/// `Math.round(x)`: the nearest integer, ties toward +∞.
fn round_js(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

fn mm_unit(u: &str) -> Option<f64> {
    Some(match u {
        "MM" | "MILLIMETER" | "MILLIMETERS" => 1.0,
        "METER" | "METERS" | "METRE" | "METRES" | "M" => 1000.0,
        "CM" => 10.0,
        "INCH" | "INCHES" | "IN" => 25.4,
        "FEET" | "FOOT" | "FT" => 304.8,
        _ => return None,
    })
}

fn kg_unit(u: &str) -> bool {
    matches!(u, "KGS" | "KG" | "LBS" | "LB" | "POUNDS" | "TONNES")
}

const HEADER_KEYS: [&str; 9] = [
    "ISOGEN-FILES",
    "UNITS-BORE",
    "UNITS-CO-ORDS",
    "UNITS-WEIGHT",
    "UNITS-BOLT-DIA",
    "UNITS-BOLT-LENGTH",
    "UNITS-WEIGHT-LENGTH",
    "MESSAGE-SQUARE",
    "PIPELINE-REFERENCE",
];

/// What a component type must have: the count of END-POINTs, a CENTRE-POINT, a BRANCH1-POINT. Unknown types are kept as
/// they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentRule {
    pub ends: usize,
    pub centre: bool,
    pub branch: bool,
}

/// `COMPONENTS[type]`: the rule for a known component type, None for an unknown one.
pub fn component_rule(ty: &str) -> Option<ComponentRule> {
    let r = |ends, centre, branch| Some(ComponentRule { ends, centre, branch });
    match ty {
        "PIPE" => r(2, false, false),
        "ELBOW" | "BEND" => r(2, true, false),
        "TEE" | "CROSS" => r(2, true, true),
        "REDUCER-CONCENTRIC" | "REDUCER-ECCENTRIC" => r(2, false, false),
        "FLANGE" => r(2, false, false),
        "FLANGE-BLIND" => r(1, false, false),
        "VALVE" => r(2, false, false),
        "VALVE-ANGLE" => r(2, true, false),
        "OLET" => r(1, true, true),
        "CAP" => r(1, false, false),
        "COUPLING" | "UNION" | "GASKET" | "FILTER" | "INSTRUMENT" | "PIPE-FIXED" => r(2, false, false),
        "WELD" | "SUPPORT" => r(0, false, false),
        "MISC-COMPONENT" => r(2, false, false),
        _ => None,
    }
}

/// `clean(s)`: control characters become spaces, then trimmed.
pub fn clean(s: &str) -> String {
    let t: String = s.chars().map(|c| if (c as u32) < 0x20 || c as u32 == 0x7f { ' ' } else { c }).collect();
    t.trim().to_string()
}

/// `fmt(n)`: the number as PCF writes it — `String(+Number(n).toFixed(4))`.
pub fn fmt(n: f64) -> String {
    let v = format!("{:.4}", n).parse::<f64>().unwrap_or(n);
    num_str(v)
}

/// A problem in the Problems store's plain shape: its code, severity, numeric or text variables and its English text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PcfProblem {
    pub code: &'static str,
    pub severity: &'static str,
    pub vars: BTreeMap<String, String>,
    pub text: String,
}

impl PcfProblem {
    /// A problem with `{ n }` (a count) in its variables.
    fn counted(code: &'static str, severity: &'static str, n: usize, text: &str) -> PcfProblem {
        let mut vars = BTreeMap::new();
        vars.insert("n".to_string(), num_str(n as f64));
        PcfProblem { code, severity, vars, text: format!("{} {text}", num_str(n as f64)) }
    }
}

/// An end point (or a branch point) of a component: its place (mm in the model) and its bore (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PcfEnd {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub bore: f64,
    pub end: String,
}

/// A component of a pipeline.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PcfComponent {
    pub r#type: String,
    pub ends: Vec<PcfEnd>,
    pub centre: Option<[f64; 3]>,
    pub branch: Option<PcfEnd>,
    pub at: Option<[f64; 3]>,
    pub skey: String,
    pub angle: Option<f64>,
    pub attrs: Vec<(String, String)>,
    pub line: usize,
}

/// A pipeline: its reference, its attributes and its components.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PcfPipeline {
    pub r#ref: String,
    pub attrs: Vec<(String, String)>,
    pub components: Vec<PcfComponent>,
}

/// The units a model is in (everything in the model is mm; the units say what the file said).
#[derive(Debug, Clone, PartialEq)]
pub struct PcfUnits {
    pub coords: String,
    pub bore: String,
    pub weight: String,
}

impl Default for PcfUnits {
    fn default() -> Self {
        PcfUnits { coords: "MM".into(), bore: "MM".into(), weight: "KGS".into() }
    }
}

/// `readPcf`'s model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PcfModel {
    pub format: String,
    pub units: PcfUnits,
    pub header: Vec<(String, String)>,
    pub pipelines: Vec<PcfPipeline>,
    pub problems: Vec<PcfProblem>,
}

/// A refused file: its code (`too_big`) and message.
#[derive(Debug, Clone, PartialEq)]
pub struct PcfError {
    pub code: &'static str,
    pub message: String,
}

fn nums(parts: &[String], n: usize) -> Option<Vec<f64>> {
    if parts.len() < n {
        return None;
    }
    let v: Vec<f64> = parts[..n].iter().map(|s| js_num(s)).collect();
    if v.iter().all(|x| x.is_finite()) { Some(v) } else { None }
}

fn split_lines(text: &str) -> Vec<String> {
    let s = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push(std::mem::take(&mut cur));
        } else if c == '\n' {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

/// `lengthOf(c)`: the straight distance between the ends of a component (mm; 0 when it has fewer than two).
pub fn length_of(c: &PcfComponent) -> f64 {
    if c.ends.len() < 2 {
        return 0.0;
    }
    let (a, b) = (&c.ends[0], &c.ends[1]);
    (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z)
}

/// `readPcf(text)`: a PCF file → its model (everything in mm) with the problems found; a file over the reader's caps is
/// refused with code `too_big`.
pub fn read_pcf(text: &str) -> Result<PcfModel, PcfError> {
    if text.encode_utf16().count() > LIMITS.0 {
        return Err(PcfError { code: "too_big", message: "The file is larger than the reader accepts".into() });
    }
    let lines = split_lines(text);
    if lines.len() > LIMITS.1 {
        return Err(PcfError { code: "too_big", message: "The file has more lines than the reader accepts".into() });
    }
    let mut model =
        PcfModel { format: FORMAT.into(), units: PcfUnits::default(), header: Vec::new(), pipelines: Vec::new(), problems: Vec::new() };
    let (mut bad_numbers, mut unit_unknown, mut shape, mut elbow_centre, mut zero, mut bore_mismatch, mut no_pipeline) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut raw_units: BTreeMap<String, String> = BTreeMap::new();
    let mut pl: Option<usize> = None;
    let mut comp: Option<PcfComponent> = None;
    let finish_comp = |model: &mut PcfModel, pl: &mut Option<usize>, comp: &mut Option<PcfComponent>, no_pipeline: &mut usize| {
        if let Some(c) = comp.take() {
            if let Some(i) = *pl {
                model.pipelines[i].components.push(c);
            } else {
                *no_pipeline += 1;
                model.pipelines.push(PcfPipeline { r#ref: String::new(), attrs: Vec::new(), components: vec![c] });
                *pl = Some(model.pipelines.len() - 1);
            }
        }
    };
    for (ln, raw) in lines.iter().enumerate() {
        if raw.trim().is_empty() {
            continue;
        }
        let indented = raw.chars().next().is_some_and(|c| c.is_whitespace());
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let key = parts[0].to_uppercase();
        let rest = clean(&trimmed[parts[0].len()..]);
        if !indented {
            finish_comp(&mut model, &mut pl, &mut comp, &mut no_pipeline);
            if key == "PIPELINE-REFERENCE" {
                model.pipelines.push(PcfPipeline { r#ref: rest, attrs: Vec::new(), components: Vec::new() });
                pl = Some(model.pipelines.len() - 1);
            } else if pl.is_none() && (HEADER_KEYS.contains(&key.as_str()) || key.starts_with("UNITS-")) {
                model.header.push((key.clone(), rest.clone()));
                if key.starts_with("UNITS-") {
                    raw_units.insert(key.clone(), rest.to_uppercase());
                }
            } else if HEADER_KEYS.contains(&key.as_str()) && component_rule(&key).is_none() {
                model.header.push((key.clone(), rest));
            } else {
                comp = Some(PcfComponent { r#type: key, line: ln + 1, ..PcfComponent::default() });
            }
            continue;
        }
        // indented: an attribute of the component (or of the pipeline before its first component)
        if comp.is_none() {
            if let Some(i) = pl {
                model.pipelines[i].attrs.push((key, rest));
            }
            continue;
        }
        let p: Vec<String> = parts.iter().map(|s| s.to_string()).collect();
        let Some(c) = comp.as_mut() else { continue };
        if key == "END-POINT" {
            let v = nums(p.get(1..).unwrap_or(&[]), 3);
            let bore = if p.len() > 4 { js_num(p.get(4).map(String::as_str).unwrap_or("")) } else { f64::NAN };
            if let Some(v) = v
                && bore.is_finite()
            {
                c.ends.push(PcfEnd { x: v[0], y: v[1], z: v[2], bore, end: clean(p.get(5).map(String::as_str).unwrap_or("")) });
            } else {
                bad_numbers += 1;
            }
        } else if key == "CENTRE-POINT" || key == "CENTER-POINT" {
            if let Some(v) = nums(p.get(1..).unwrap_or(&[]), 3) {
                c.centre = Some([v[0], v[1], v[2]]);
            } else {
                bad_numbers += 1;
            }
        } else if key == "BRANCH1-POINT" {
            if let Some(v) = nums(p.get(1..).unwrap_or(&[]), 3) {
                let bore = if p.len() > 4 { js_num(p.get(4).map(String::as_str).unwrap_or("")) } else { f64::NAN };
                c.branch = Some(PcfEnd {
                    x: v[0],
                    y: v[1],
                    z: v[2],
                    bore: if bore.is_finite() { bore } else { 0.0 },
                    end: clean(p.get(5).map(String::as_str).unwrap_or("")),
                });
            } else {
                bad_numbers += 1;
            }
        } else if key == "CO-ORDS" {
            if let Some(v) = nums(p.get(1..).unwrap_or(&[]), 3) {
                c.at = Some([v[0], v[1], v[2]]);
            } else {
                bad_numbers += 1;
            }
        } else if key == "SKEY" {
            c.skey = clean(p.get(1).map(String::as_str).unwrap_or(""));
        } else if key == "ANGLE" {
            let a = if p.len() > 1 { js_num(p.get(1).map(String::as_str).unwrap_or("")) } else { f64::NAN };
            c.angle = if a.is_finite() { Some(a / 100.0) } else { None };
        } else {
            c.attrs.push((key, rest));
        }
    }
    finish_comp(&mut model, &mut pl, &mut comp, &mut no_pipeline);
    // ---- units → everything in millimetres
    let cu = raw_units.get("UNITS-CO-ORDS").cloned();
    let bu = raw_units.get("UNITS-BORE").cloned();
    let wu = raw_units.get("UNITS-WEIGHT").cloned();
    let kc: Option<f64> = match &cu {
        None => Some(1.0),
        Some(u) => mm_unit(u),
    };
    let kb: Option<f64> = match &bu {
        None => Some(1.0),
        Some(u) => mm_unit(u),
    };
    if kc.is_none() || kb.is_none() {
        unit_unknown += 1;
    }
    let fc = kc.unwrap_or(1.0);
    let fb = kb.unwrap_or(1.0);
    if let Some(w) = &wu
        && !kg_unit(w)
    {
        unit_unknown += 1;
    }
    for p in &mut model.pipelines {
        for c in &mut p.components {
            for e in &mut c.ends {
                e.x *= fc;
                e.y *= fc;
                e.z *= fc;
                e.bore *= fb;
            }
            if let Some(cn) = &mut c.centre {
                cn[0] *= fc;
                cn[1] *= fc;
                cn[2] *= fc;
            }
            if let Some(at) = &mut c.at {
                at[0] *= fc;
                at[1] *= fc;
                at[2] *= fc;
            }
            if let Some(b) = &mut c.branch {
                b.x *= fc;
                b.y *= fc;
                b.z *= fc;
                b.bore *= fb;
            }
        }
    }
    // ---- checks (once per kind)
    let mut about: Vec<String> = Vec::new();
    for p in &model.pipelines {
        for c in &p.components {
            if let Some(rule) = component_rule(&c.r#type) {
                if c.ends.len() != rule.ends || (rule.centre && c.centre.is_none()) || (rule.branch && c.branch.is_none()) {
                    shape += 1;
                    if about.len() < 8 {
                        about.push(format!("{} (line {})", c.r#type, c.line));
                    }
                }
            }
            if c.r#type == "PIPE" && c.ends.len() == 2 {
                let l = length_of(c);
                if !(l > 0.01) {
                    zero += 1;
                }
            }
            if (c.r#type == "ELBOW" || c.r#type == "BEND")
                && let Some(ct) = c.centre
                && c.ends.len() == 2
            {
                let d = |e: &PcfEnd| (e.x - ct[0]).hypot(e.y - ct[1]).hypot(e.z - ct[2]);
                let (d0, d1) = (d(&c.ends[0]), d(&c.ends[1]));
                if (d0 - d1).abs() > 0.01 * d0.max(d1).max(1.0) {
                    elbow_centre += 1;
                }
            }
            if (c.r#type == "PIPE" || c.r#type == "FLANGE" || c.r#type == "VALVE")
                && c.ends.len() == 2
                && (c.ends[0].bore - c.ends[1].bore).abs() > 0.01
                && c.ends[0].bore > 0.0
                && c.ends[1].bore > 0.0
            {
                bore_mismatch += 1;
            }
        }
    }
    let mut problems: Vec<PcfProblem> = Vec::new();
    if bad_numbers != 0 {
        problems.push(PcfProblem::counted(
            "pcf.number.bad",
            "warning",
            bad_numbers,
            "coordinate line(s) did not hold three numbers and were left out.",
        ));
    }
    if unit_unknown != 0 {
        problems.push(PcfProblem::counted(
            "pcf.units.unknown",
            "warning",
            unit_unknown,
            "unit name(s) in the header are not known; millimeters were assumed.",
        ));
    }
    if shape != 0 {
        let text = if about.is_empty() {
            "component(s) lack end points, a center point or a branch point their type needs.".to_string()
        } else {
            format!("component(s) lack end points, a center point or a branch point their type needs ({}).", about.join(", "))
        };
        problems.push(PcfProblem::counted("pcf.component.shape", "warning", shape, &text));
    }
    if zero != 0 {
        problems.push(PcfProblem::counted("pcf.pipe.zero", "warning", zero, "pipe(s) have no length."));
    }
    if elbow_centre != 0 {
        problems.push(PcfProblem::counted(
            "pcf.elbow.centre",
            "warning",
            elbow_centre,
            "elbow(s) or bend(s) have a center point that is not the same distance from both ends.",
        ));
    }
    if bore_mismatch != 0 {
        problems.push(PcfProblem::counted(
            "pcf.bore.mismatch",
            "note",
            bore_mismatch,
            "straight part(s) change bore between their two ends.",
        ));
    }
    if no_pipeline != 0 {
        problems.push(PcfProblem::counted(
            "pcf.pipeline.missing",
            "note",
            no_pipeline,
            "component(s) came before any PIPELINE-REFERENCE and were put in an unnamed line.",
        ));
    }
    if !model.pipelines.iter().any(|p| p.components.iter().any(|c| component_rule(&c.r#type).is_some())) {
        problems.push(PcfProblem {
            code: "pcf.empty",
            severity: "error",
            vars: BTreeMap::new(),
            text: "The file holds no piping components.".into(),
        });
    }
    model.problems = problems;
    Ok(model)
}

/// Where components meet: every end point within `tol` mm of another joins them. Joins are `(component a, its end,
/// component b, its end)` by component index (a branch point is end 2); open ends are the ones nothing joined.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConnectResult {
    pub joins: Vec<(usize, usize, usize, usize)>,
    pub open: Vec<(usize, usize)>,
}

/// `connect(pipeline, tol)`: the joins and open ends of a pipeline's components.
pub fn connect(components: &[PcfComponent], tol: f64) -> ConnectResult {
    let mut pts: Vec<(usize, usize, f64, f64, f64)> = Vec::new();
    for (i, c) in components.iter().enumerate() {
        for (k, e) in c.ends.iter().enumerate() {
            pts.push((i, k, e.x, e.y, e.z));
        }
        if let Some(b) = &c.branch {
            pts.push((i, 2, b.x, b.y, b.z));
        }
    }
    let step = if tol > 1e-6 { tol } else { 1e-6 };
    let cell = |v: f64| -> i64 { (v / step).floor() as i64 };
    let mut grid: BTreeMap<(i64, i64, i64), Vec<usize>> = BTreeMap::new();
    for (idx, p) in pts.iter().enumerate() {
        grid.entry((cell(p.2), cell(p.3), cell(p.4))).or_default().push(idx);
    }
    let mut joins: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut touched: BTreeMap<(usize, usize), bool> = BTreeMap::new();
    for p in &pts {
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let key = (cell(p.2) + dx, cell(p.3) + dy, cell(p.4) + dz);
                    for &qi in grid.get(&key).into_iter().flatten() {
                        let q = &pts[qi];
                        if q.0 <= p.0 || (p.2 - q.2).hypot(p.3 - q.3).hypot(p.4 - q.4) > tol {
                            continue;
                        }
                        joins.push((p.0, p.1, q.0, q.1));
                        touched.insert((p.0, p.1), true);
                        touched.insert((q.0, q.1), true);
                    }
                }
            }
        }
    }
    let open: Vec<(usize, usize)> = pts.iter().filter(|p| !touched.contains_key(&(p.0, p.1))).map(|p| (p.0, p.1)).collect();
    ConnectResult { joins, open }
}

/// `writePcf(model, {header})`: the model as PCF text (millimetres), `\r\n` line endings, ending with `\r\n`.
pub fn write_pcf(model: &PcfModel, header: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    if header {
        out.push("ISOGEN-FILES ISOGEN.FLS".into());
        out.push("UNITS-BORE MM".into());
        out.push("UNITS-CO-ORDS MM".into());
        out.push("UNITS-WEIGHT KGS".into());
        out.push("UNITS-BOLT-DIA MM".into());
        out.push("UNITS-BOLT-LENGTH MM".into());
        for (k, v) in &model.header {
            if !k.starts_with("UNITS-") && k != "ISOGEN-FILES" {
                out.push(format!("{k}{}", if v.is_empty() { String::new() } else { format!(" {}", clean(v)) }));
            }
        }
    }
    let pt = |k: &str, x: f64, y: f64, z: f64, bore: Option<f64>, end: &str| -> String {
        let cells: Vec<String> =
            [Some(fmt(x)), Some(fmt(y)), Some(fmt(z)), bore.map(fmt), Some(if end.is_empty() { String::new() } else { end.to_string() })]
                .into_iter()
                .enumerate()
                .filter(|(i, s)| *i < 3 || s.as_deref().is_some_and(|x| !x.is_empty()))
                .map(|(_, s)| s.unwrap_or_default())
                .collect();
        format!("    {k} {}", cells.join(" "))
    };
    for p in &model.pipelines {
        out.push(format!("PIPELINE-REFERENCE {}", clean(&p.r#ref)));
        for (k, v) in &p.attrs {
            out.push(format!("    {k}{}", if v.is_empty() { String::new() } else { format!(" {}", clean(v)) }));
        }
        for c in &p.components {
            out.push(clean(&c.r#type));
            for e in &c.ends {
                out.push(pt("END-POINT", e.x, e.y, e.z, Some(e.bore), &e.end));
            }
            if let Some(ct) = &c.centre {
                out.push(format!("    CENTRE-POINT {}", ct.iter().map(|v| fmt(*v)).collect::<Vec<_>>().join(" ")));
            }
            if let Some(b) = &c.branch {
                out.push(pt("BRANCH1-POINT", b.x, b.y, b.z, Some(b.bore), &b.end));
            }
            if let Some(at) = &c.at {
                out.push(format!("    CO-ORDS {}", at.iter().map(|v| fmt(*v)).collect::<Vec<_>>().join(" ")));
            }
            if !c.skey.is_empty() {
                out.push(format!("    SKEY {}", clean(&c.skey)));
            }
            if let Some(a) = c.angle {
                out.push(format!("    ANGLE {}", num_str(round_js(a * 100.0))));
            }
            for (k, v) in &c.attrs {
                out.push(format!("    {k}{}", if v.is_empty() { String::new() } else { format!(" {}", clean(v)) }));
            }
        }
    }
    format!("{}\r\n", out.join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    fn end(x: f64, y: f64, z: f64, bore: f64) -> PcfEnd {
        PcfEnd { x, y, z, bore, end: String::new() }
    }

    fn comp(ty: &str, ends: Vec<PcfEnd>) -> PcfComponent {
        PcfComponent { r#type: ty.into(), ends, ..PcfComponent::default() }
    }

    #[test]
    fn pcf_read_write_connect_and_fmt_as_the_js() {
        // fmt: toFixed(4), then the number as JS prints it
        assert_eq!(fmt(1.23456), "1.2346");
        assert_eq!(fmt(1000.0), "1000");
        assert_eq!(fmt(0.5), "0.5");
        assert_eq!(fmt(22.224999999999998), "22.225");
        assert_eq!(fmt(-0.00001), "0");

        // lengthOf
        close(length_of(&comp("PIPE", vec![end(0.0, 0.0, 0.0, 100.0), end(3000.0, 0.0, 0.0, 100.0)])), 3000.0);
        assert_eq!(length_of(&comp("CAP", vec![end(0.0, 0.0, 0.0, 100.0)])), 0.0);

        // writePcf: the header, the pipeline, and every component with its lines
        let mut pipe = comp("PIPE", vec![end(0.0, 0.0, 0.0, 100.0), end(1000.0, 0.0, 0.0, 100.0)]);
        pipe.ends[0].end = "FL".into();
        let mut elbow = comp("ELBOW", vec![end(1000.0, 0.0, 0.0, 100.0), end(1000.0, 500.0, 0.0, 100.0)]);
        elbow.centre = Some([1000.0, 250.0, 300.0]); // equidistant from both ends of the bend
        elbow.skey = "ELBW".into();
        elbow.angle = Some(90.0);
        let mut valve = comp("VALVE", vec![end(1000.0, 500.0, 0.0, 100.0), end(1200.0, 500.0, 0.0, 100.0)]);
        valve.skey = "VVFL".into();
        valve.attrs = vec![("TAG".into(), "gate".into())];
        let mut tee = comp("TEE", vec![end(1200.0, 500.0, 0.0, 100.0), end(1500.0, 500.0, 0.0, 100.0)]);
        tee.centre = Some([1350.0, 500.0, 0.0]);
        tee.branch = Some(end(1350.0, 900.0, 0.0, 80.0));
        let mut sup = comp("SUPPORT", vec![]);
        sup.at = Some([1400.0, 500.0, 0.0]);
        let model = PcfModel {
            format: FORMAT.into(),
            units: PcfUnits::default(),
            header: vec![("UNITS-CO-ORDS".into(), "IN".into()), ("MESSAGE-SQUARE".into(), "A note".into())],
            pipelines: vec![PcfPipeline {
                r#ref: "CW-1".into(),
                attrs: vec![("PIPING-SPEC".into(), "STEEL-40-2".into()), ("FLUID".into(), "CHW".into())],
                components: vec![pipe, elbow, valve, tee, sup],
            }],
            problems: Vec::new(),
        };
        let text = write_pcf(&model, true);
        let ls: Vec<&str> = text.split("\r\n").collect();
        assert!(text.ends_with("\r\n"));
        assert_eq!(
            &ls[..8],
            &[
                "ISOGEN-FILES ISOGEN.FLS",
                "UNITS-BORE MM",
                "UNITS-CO-ORDS MM",
                "UNITS-WEIGHT KGS",
                "UNITS-BOLT-DIA MM",
                "UNITS-BOLT-LENGTH MM",
                "MESSAGE-SQUARE A note",
                "PIPELINE-REFERENCE CW-1"
            ]
        );
        assert!(ls.contains(&"    PIPING-SPEC STEEL-40-2"));
        assert!(ls.contains(&"    FLUID CHW"));
        assert!(ls.contains(&"PIPE"));
        assert!(ls.contains(&"    END-POINT 0 0 0 100 FL"));
        assert!(ls.contains(&"    END-POINT 1000 0 0 100"));
        assert!(ls.contains(&"ELBOW"));
        assert!(ls.contains(&"    CENTRE-POINT 1000 250 300"));
        assert!(ls.contains(&"    SKEY ELBW"));
        assert!(ls.contains(&"    ANGLE 9000"));
        assert!(ls.contains(&"VALVE"));
        assert!(ls.contains(&"    SKEY VVFL"));
        assert!(ls.contains(&"    TAG gate"));
        assert!(ls.contains(&"TEE"));
        assert!(ls.contains(&"    BRANCH1-POINT 1350 900 0 80"));
        assert!(ls.contains(&"SUPPORT"));
        assert!(ls.contains(&"    CO-ORDS 1400 500 0"));
        // no header: the pipelines alone
        let bare = write_pcf(&model, false);
        assert!(bare.starts_with("PIPELINE-REFERENCE CW-1\r\n"));
        assert!(!bare.contains("ISOGEN-FILES"));

        // readPcf: a file in inches and pounds comes back in millimetres
        let file = [
            "ISOGEN-FILES ISOGEN.FLS",
            "UNITS-BORE IN",
            "UNITS-CO-ORDS IN",
            "UNITS-WEIGHT LBS",
            "PIPELINE-REFERENCE CW-1",
            "    P-TAG P1",
            "PIPE",
            "    END-POINT 0 0 0 1.5",
            "    END-POINT 10 0 0 1.5",
            "ELBOW",
            "    END-POINT 10 0 0 1.5",
            "    END-POINT 20 0 0 1.5",
            "    CENTRE-POINT 15 0 4",
            "VALVE",
            "    END-POINT 20 0 0 1.5",
            "    END-POINT 24 0 0 1.5",
            "    SKEY VBFL",
            "    TAG V1",
            "    ANGLE 9000",
            "CAP",
            "    END-POINT 24 0 0 1.5",
        ]
        .join("\r\n");
        let m = read_pcf(&file).unwrap();
        assert_eq!(m.format, "cadcraft-pcf");
        assert_eq!((m.units.coords.as_str(), m.units.bore.as_str(), m.units.weight.as_str()), ("MM", "MM", "KGS"));
        assert_eq!(m.header.len(), 4);
        assert_eq!(m.header[0], ("ISOGEN-FILES".to_string(), "ISOGEN.FLS".to_string()));
        assert_eq!(m.header[1], ("UNITS-BORE".to_string(), "IN".to_string()));
        assert!(m.problems.is_empty(), "{:?}", m.problems);
        assert_eq!(m.pipelines.len(), 1);
        let pl = &m.pipelines[0];
        assert_eq!(pl.r#ref, "CW-1");
        assert_eq!(pl.attrs, vec![("P-TAG".to_string(), "P1".to_string())]);
        assert_eq!(pl.components.len(), 4);
        let types: Vec<&str> = pl.components.iter().map(|c| c.r#type.as_str()).collect();
        assert_eq!(types, vec!["PIPE", "ELBOW", "VALVE", "CAP"]);
        let p0 = &pl.components[0];
        assert_eq!(p0.line, 7);
        close(p0.ends[0].x, 0.0);
        close(p0.ends[1].x, 254.0);
        close(p0.ends[1].bore, 38.1);
        assert_eq!(p0.ends[1].end, "");
        let el = &pl.components[1];
        close(el.centre.unwrap()[0], 381.0);
        close(el.centre.unwrap()[2], 101.6);
        let v = &pl.components[2];
        assert_eq!(v.skey, "VBFL");
        assert_eq!(v.attrs, vec![("TAG".to_string(), "V1".to_string())]);
        close(v.angle.unwrap(), 90.0);
        close(v.ends[1].x, 609.6);
        assert_eq!(pl.components[3].ends.len(), 1);
        close(pl.components[3].ends[0].x, 609.6);

        // connect: the elbows, the valve and the cap meet at their ends; the pipe's start is open
        let cr = connect(&pl.components, 0.6);
        assert_eq!(cr.joins, vec![(0, 1, 1, 0), (1, 1, 2, 0), (2, 1, 3, 0)]);
        assert_eq!(cr.open, vec![(0, 0)]);
        // a tee's branch joins the pipe that starts on it (branch point is end 2)
        let tee = PcfComponent {
            branch: Some(end(150.0, 100.0, 0.0, 50.0)),
            ..comp("TEE", vec![end(100.0, 0.0, 0.0, 50.0), end(200.0, 0.0, 0.0, 50.0)])
        };
        let parts = vec![
            comp("PIPE", vec![end(0.0, 0.0, 0.0, 50.0), end(100.0, 0.0, 0.0, 50.0)]),
            tee,
            comp("PIPE", vec![end(150.0, 100.0, 0.0, 50.0), end(150.0, 200.0, 0.0, 50.0)]),
        ];
        let cr = connect(&parts, 0.6);
        assert_eq!(cr.joins, vec![(0, 1, 1, 0), (1, 2, 2, 0)]);
        assert_eq!(cr.open, vec![(0, 0), (1, 1), (2, 1)]);

        // round trip: what writePcf writes, readPcf reads back (the header lines come back, the components too)
        let back = read_pcf(&write_pcf(&model, true)).unwrap();
        assert!(back.problems.is_empty(), "{:?}", back.problems);
        assert_eq!(back.header.len(), 7); // the six writer lines + the kept MESSAGE-SQUARE
        let bpl = &back.pipelines[0];
        assert_eq!(bpl.r#ref, "CW-1");
        assert_eq!(bpl.attrs, model.pipelines[0].attrs);
        let btypes: Vec<&str> = bpl.components.iter().map(|c| c.r#type.as_str()).collect();
        assert_eq!(btypes, vec!["PIPE", "ELBOW", "VALVE", "TEE", "SUPPORT"]);
        let p_rt = &bpl.components[0];
        assert_eq!(p_rt.ends.len(), 2);
        close(p_rt.ends[0].x, 0.0);
        close(p_rt.ends[1].x, 1000.0);
        assert_eq!(p_rt.ends[0].end, "FL");
        assert_eq!(bpl.components[1].skey, "ELBW");
        close(bpl.components[1].angle.unwrap(), 90.0);
        close(bpl.components[1].centre.unwrap()[2], 300.0);
        assert_eq!(bpl.components[2].attrs, vec![("TAG".to_string(), "gate".to_string())]);
        close(bpl.components[3].branch.as_ref().unwrap().bore, 80.0);
        assert_eq!(bpl.components[4].at, Some([1400.0, 500.0, 0.0]));

        // problems: a pipe with no length before any pipeline (unnamed), bad numbers, an unknown unit, a shape loss
        let t1 = "PIPE\r\n    END-POINT 0 0 0 1\r\n    END-POINT 0 0 0 1\r\n";
        let m1 = read_pcf(t1).unwrap();
        let codes: Vec<&str> = m1.problems.iter().map(|p| p.code).collect();
        assert_eq!(codes, vec!["pcf.pipe.zero", "pcf.pipeline.missing"], "{:?}", m1.problems);
        assert_eq!(m1.problems[0].vars.get("n").map(String::as_str), Some("1"));
        assert_eq!(m1.problems[0].text, "1 pipe(s) have no length.");
        assert_eq!(m1.pipelines[0].r#ref, "");
        let t2 = "UNITS-CO-ORDS FURLONGS\r\nTEE\r\n    END-POINT 0 0 0 1\r\n    END-POINT 10 0 0 1\r\n    END-POINT 2 3 4\r\n";
        let m2 = read_pcf(t2).unwrap();
        let codes: Vec<&str> = m2.problems.iter().map(|p| p.code).collect();
        assert_eq!(codes, vec!["pcf.number.bad", "pcf.units.unknown", "pcf.component.shape", "pcf.pipeline.missing"], "{:?}", m2.problems);
        assert_eq!(
            m2.problems[2].text,
            "1 component(s) lack end points, a center point or a branch point their type needs (TEE (line 2))."
        );
        let t3 = "PIPELINE-REFERENCE P\r\nPIPE\r\n    END-POINT 0 0 0 1\r\n    END-POINT 100 0 0 2\r\n";
        let m3 = read_pcf(t3).unwrap();
        assert_eq!(m3.problems.len(), 1);
        assert_eq!((m3.problems[0].code, m3.problems[0].severity), ("pcf.bore.mismatch", "note"));
        assert_eq!(m3.problems[0].text, "1 straight part(s) change bore between their two ends.");
        // an elbow whose centre point is not the same distance from both ends
        let t4 = "PIPELINE-REFERENCE P\r\nBEND\r\n    END-POINT 0 0 0 1\r\n    END-POINT 100 0 0 1\r\n    CENTRE-POINT 10 0 0\r\n";
        let m4 = read_pcf(t4).unwrap();
        assert_eq!(m4.problems.len(), 1);
        assert_eq!(m4.problems[0].code, "pcf.elbow.centre");
        // a file with no components at all
        let m5 = read_pcf("PIPELINE-REFERENCE P\r\n").unwrap();
        assert_eq!(m5.problems.len(), 1);
        assert_eq!((m5.problems[0].code, m5.problems[0].severity), ("pcf.empty", "error"));
        // a leading BOM and lone CRs split into lines all the same
        let m6 = read_pcf("\u{feff}PIPELINE-REFERENCE P\rPIPE\r    END-POINT 0 0 0 1\r    END-POINT 10 0 0 1\r").unwrap();
        assert_eq!(m6.pipelines[0].components.len(), 1);
        assert!(m6.problems.is_empty(), "{:?}", m6.problems);
    }
}

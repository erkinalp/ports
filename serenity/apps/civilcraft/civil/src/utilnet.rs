//! utilnet.js: underground utility networks from OpenStreetMap — the services and layer table, the placeholder depths,
//! sizes and clearances, the untrusted cleaner, the Overpass reader, where runs cross, trenches, the plan items and
//! the IFC model. Depths, sizes and clearances here are the person's: the defaults are placeholders.

use crate::js::{hypot, jnum, max, min, slice16_range, str_to_number, strip_controls, to_js_string, trim, truthy};
use serde_json::{Map, Value, json};

/// The OpenStreetMap attribution text.
pub const ATTRIBUTION: &str = "© OpenStreetMap contributors (ODbL)";

/// `NODE_KINDS`.
pub const NODE_KINDS: [&str; 5] = ["hydrant", "manhole", "valve", "chamber", "cabinet"];

/// `SERVICES`: each service's layer, colour and whether it is a cable.
pub fn services() -> Value {
    json!({
        "water": { "cable": false, "aci": 5, "layer": "U-WATR" },
        "sewer": { "cable": false, "aci": 3, "layer": "U-SEWR" },
        "storm": { "cable": false, "aci": 4, "layer": "U-STRM" },
        "gas": { "cable": false, "aci": 2, "layer": "U-GASS" },
        "power": { "cable": true, "aci": 1, "layer": "U-POWR" },
        "telecom": { "cable": true, "aci": 6, "layer": "U-TELC" }
    })
}

fn service_info(service: &str) -> Option<(&'static str, i64, bool)> {
    Some(match service {
        "water" => ("U-WATR", 5, false),
        "sewer" => ("U-SEWR", 3, false),
        "storm" => ("U-STRM", 4, false),
        "gas" => ("U-GASS", 2, false),
        "power" => ("U-POWR", 1, true),
        "telecom" => ("U-TELC", 6, true),
        _ => return None,
    })
}

/// `LAYER_DEFS`: the run layers, then the node layers, then the attribution text layer.
pub fn layer_defs() -> Value {
    let order = ["water", "sewer", "storm", "gas", "power", "telecom"];
    let mut out: Vec<Value> = Vec::new();
    for s in order {
        if let Some((layer, aci, _)) = service_info(s) {
            out.push(json!([format!("{layer}-RUN"), format!("un.layer.{s}"), aci]));
        }
    }
    for s in order {
        if let Some((layer, aci, _)) = service_info(s) {
            out.push(json!([format!("{layer}-NODE"), format!("un.layer.{s}.node"), aci]));
        }
    }
    out.push(json!(["U-OSM-TEXT", "un.layer.attr", 8]));
    Value::Array(out)
}

/// `DEFAULTS`: the placeholders the person replaces.
pub fn defaults() -> Value {
    json!({ "depth": { "ft": 3.5, "m": 1.0 }, "size": 100, "clearance": { "ft": 0.5, "m": 0.15 }, "minClear": { "ft": 1, "m": 0.3 } })
}

/// `emptyUtilities()`.
pub fn empty_utilities() -> Value {
    json!({ "runs": [], "nodes": [] })
}

fn mm_per_unit(units: &str) -> f64 {
    if units == "m" { 1000.0 } else { 304.8 }
}

/// `str(v, n)`: the string of v with the control characters as spaces, trimmed and cut to n UTF-16 units.
fn str_of(v: Option<&Value>, n: i64) -> String {
    let raw = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    };
    let cleaned = strip_controls(&raw, " ");
    slice16_range(trim(&cleaned), 0, Some(n))
}

fn fin_v(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn first_truthy<'a>(tags: &'a Value, a: &str, b: &str) -> Option<&'a Value> {
    tags.get(a).filter(|v| truthy(Some(v))).or_else(|| tags.get(b))
}

/// `cleanUtilities(raw, units)`: the utility network of a project file (untrusted) — the runs with a service and a
/// `ur…` id of two points or more, the nodes with a service, a kind and an `un…` id, the ids unique across both, every
/// text cleaned and bounded, the depths / sizes defaulted, and the OSM attribution block when it was imported.
pub fn clean_utilities(raw: Option<&Value>, units: &str) -> Value {
    let mut runs: Vec<Value> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let Some(raw) = raw.filter(|v| v.is_object()) else {
        return json!({ "runs": runs, "nodes": nodes });
    };
    let depth_default = if units == "m" { 1.0 } else { 3.5 };
    let mut seen: Vec<String> = Vec::new();
    let ur_re = crate::re!(r"^ur\d{1,16}$");
    let un_re = crate::re!(r"^un\d{1,16}$");
    let raw_runs: &[Value] = raw.get("runs").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for r in raw_runs.iter().take(20000) {
        if !r.is_object() {
            continue;
        }
        let Some(service) = r.get("service").and_then(Value::as_str).filter(|s| service_info(s).is_some()) else { continue };
        let id_s = to_js_string(r.get("id").unwrap_or(&Value::Null));
        if !crate::js::test(ur_re, &id_s) || seen.iter().any(|x| x == &id_s) {
            continue;
        }
        let pts_arr: &[Value] = r.get("pts").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
        let pts: Vec<Value> = pts_arr
            .iter()
            .take(5000)
            .filter(|p| fin_v(p.get("x")).is_some() && fin_v(p.get("y")).is_some())
            .map(|p| json!({ "x": jnum(fin_v(p.get("x")).unwrap_or(f64::NAN)), "y": jnum(fin_v(p.get("y")).unwrap_or(f64::NAN)) }))
            .collect();
        if pts.len() < 2 {
            continue;
        }
        seen.push(id_s);
        let mut m = Map::new();
        m.insert("id".into(), r.get("id").cloned().unwrap_or(Value::Null));
        m.insert("service".into(), json!(service));
        m.insert("name".into(), json!(str_of(r.get("name"), 80)));
        m.insert("pts".into(), Value::Array(pts));
        m.insert("material".into(), json!(str_of(r.get("material"), 40)));
        let size = match fin_v(r.get("size")) {
            Some(x) if x > 0.0 && x < 5000.0 => x,
            _ => 0.0,
        };
        m.insert("size".into(), jnum(size));
        let depth = match fin_v(r.get("depth")) {
            Some(x) if x >= 0.0 && x < 200.0 => x,
            _ => depth_default,
        };
        m.insert("depth".into(), jnum(depth));
        m.insert("owner".into(), json!(str_of(r.get("owner"), 80)));
        m.insert("source".into(), json!(if r.get("source").and_then(Value::as_str) == Some("osm") { "osm" } else { "drawn" }));
        if let Some(o) = r.get("osm").filter(|v| truthy(Some(v))) {
            m.insert("osm".into(), json!(str_of(Some(o), 40)));
        }
        runs.push(Value::Object(m));
    }
    let raw_nodes: &[Value] = raw.get("nodes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for n in raw_nodes.iter().take(20000) {
        if !n.is_object() {
            continue;
        }
        let Some(service) = n.get("service").and_then(Value::as_str).filter(|s| service_info(s).is_some()) else { continue };
        let Some(kind) = n.get("kind").and_then(Value::as_str).filter(|k| NODE_KINDS.contains(k)) else { continue };
        let id_s = to_js_string(n.get("id").unwrap_or(&Value::Null));
        if !crate::js::test(un_re, &id_s) || seen.iter().any(|x| x == &id_s) {
            continue;
        }
        let (Some(x), Some(y)) = (fin_v(n.get("x")), fin_v(n.get("y"))) else { continue };
        seen.push(id_s);
        let mut m = Map::new();
        m.insert("id".into(), n.get("id").cloned().unwrap_or(Value::Null));
        m.insert("service".into(), json!(service));
        m.insert("kind".into(), json!(kind));
        m.insert("name".into(), json!(str_of(n.get("name"), 80)));
        m.insert("x".into(), jnum(x));
        m.insert("y".into(), jnum(y));
        let depth = match fin_v(n.get("depth")) {
            Some(v) if v >= 0.0 && v < 200.0 => v,
            _ => 0.0,
        };
        m.insert("depth".into(), jnum(depth));
        m.insert("owner".into(), json!(str_of(n.get("owner"), 80)));
        m.insert("source".into(), json!(if n.get("source").and_then(Value::as_str) == Some("osm") { "osm" } else { "drawn" }));
        if let Some(o) = n.get("osm").filter(|v| truthy(Some(v))) {
            m.insert("osm".into(), json!(str_of(Some(o), 40)));
        }
        nodes.push(Value::Object(m));
    }
    let mut out = Map::new();
    out.insert("runs".into(), Value::Array(runs));
    out.insert("nodes".into(), Value::Array(nodes));
    if let Some(osm) = raw.get("osm").filter(|v| v.is_object()) {
        let count = fin_v(osm.get("count")).unwrap_or(0.0);
        out.insert(
            "osm".into(),
            json!({ "attribution": ATTRIBUTION, "importedAt": str_of(osm.get("importedAt"), 40), "count": jnum(count) }),
        );
    }
    Value::Object(out)
}

/// `runLength(run)`: the run's length along its points.
pub fn run_length(run: &Value) -> f64 {
    let pts: &[Value] = run.get("pts").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let mut l = 0.0f64;
    for i in 1..pts.len() {
        let (a, b) = (&pts[i - 1], &pts[i]);
        l += hypot(
            fin_v(b.get("x")).unwrap_or(f64::NAN) - fin_v(a.get("x")).unwrap_or(f64::NAN),
            fin_v(b.get("y")).unwrap_or(f64::NAN) - fin_v(a.get("y")).unwrap_or(f64::NAN),
        );
    }
    l
}

fn js_str(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    }
}

/// `diameterMm(v)`: an OSM diameter — millimetres unless it says otherwise ("4 in", "0.3 m") → mm | 0.
pub fn diameter_mm(v: Option<&Value>) -> f64 {
    let s = js_str(v);
    let re = crate::re!(r#"^\s*([0-9]+(?:[.,][0-9]+)?)\s*(mm|cm|m|in|"|ft|')?\s*$"#, i);
    let Some(g) = crate::js::exec(re, &s) else { return 0.0 };
    let n = str_to_number(&g.get(1).cloned().flatten().unwrap_or_default().replace(',', "."));
    let u = g.get(2).cloned().flatten().unwrap_or_else(|| "mm".into()).to_lowercase();
    let mult = match u.as_str() {
        "mm" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "in" | "\"" => 25.4,
        "ft" | "'" => 304.8,
        _ => f64::NAN,
    };
    n * mult
}

/// `depthOf(v, units)`: an OSM depth in the project's units (metres unless it says ft / ') or None.
fn depth_of(v: Option<&Value>, units: &str) -> Option<f64> {
    let s = js_str(v);
    let re = crate::re!(r#"^\s*([0-9]+(?:[.,][0-9]+)?)\s*(m|ft|')?\s*$"#, i);
    let g = crate::js::exec(re, &s)?;
    let n = str_to_number(&g.get(1).cloned().flatten().unwrap_or_default().replace(',', "."));
    let u = g.get(2).cloned().flatten().unwrap_or_else(|| "m".into()).to_lowercase();
    let metres = if u == "m" { n } else { n * 0.3048 };
    Some(if units == "m" { metres } else { metres / 0.3048 })
}

/// The service of a `substance` tag: some → its service, oil → None (not imported), unknown → water.
fn substance_service(s: Option<&str>) -> Option<&'static str> {
    match s {
        Some("water") | Some("drinking_water") => Some("water"),
        Some("sewage") | Some("wastewater") => Some("sewer"),
        Some("rainwater") => Some("storm"),
        Some("gas") | Some("natural_gas") => Some("gas"),
        Some("oil") => None,
        _ => Some("water"),
    }
}

/// The service of a way's tags: None = not a utility way (skip `way-kind`), Some(None) = no buried service (`substance`).
fn service_of(tags: &Value) -> Option<Option<&'static str>> {
    let g = |k: &str| tags.get(k).and_then(Value::as_str);
    if g("man_made") == Some("pipeline") {
        return Some(substance_service(g("substance")));
    }
    if matches!(g("power"), Some("line") | Some("minor_line") | Some("cable")) {
        return Some(Some("power"));
    }
    if matches!(g("telecom"), Some("line") | Some("cable")) || g("communication") == Some("line") {
        return Some(Some("telecom"));
    }
    if matches!(g("waterway"), Some("drain") | Some("culvert")) {
        return Some(Some("storm"));
    }
    None
}

/// `fromOverpass(json, { toProject, units, nextId })`: the runs and nodes of an Overpass answer — nodes that are a
/// hydrant, a manhole (by its `manhole` tag) or a pipeline valve; ways that are a pipeline, a power / telecom line or a
/// drain (overhead ones are not buried, so not imported) with their diameter and depth read from the tags; the
/// `skipped` counter per reason and the attribution. `to_project(lon, lat)` → Some((x, y)) or None.
pub fn from_overpass(
    json_in: Option<&Value>,
    to_project: &dyn Fn(f64, f64) -> Option<(f64, f64)>,
    units: &str,
    next_id: Option<&dyn Fn(&str) -> String>,
) -> Value {
    let mut runs: Vec<Value> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut skipped: Map<String, Value> = Map::new();
    let skip = |skipped: &mut Map<String, Value>, why: &str| {
        let c = skipped.get(why).and_then(Value::as_f64).unwrap_or(0.0);
        skipped.insert(why.to_string(), jnum(c + 1.0));
    };
    let mut n1 = 1.0f64;
    let mut n2 = 1.0f64;
    let depth_default = if units == "m" { 1.0 } else { 3.5 };
    let elements: &[Value] = json_in.and_then(|j| j.get("elements")).and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for e in elements.iter().take(200000) {
        let tags = match e.get("tags").filter(|t| t.is_object()) {
            Some(t) => t,
            None => {
                skip(&mut skipped, "notags");
                continue;
            }
        };
        let osm = format!("{}/{}", to_js_string(e.get("type").unwrap_or(&Value::Null)), to_js_string(e.get("id").unwrap_or(&Value::Null)));
        let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
        let tstr = |k: &str| tags.get(k).and_then(Value::as_str);
        if ty == "node" {
            if let (Some(lat), Some(lon)) = (fin_v(e.get("lat")), fin_v(e.get("lon"))) {
                let (service, kind): (Option<&'static str>, Option<&'static str>) = if tstr("emergency") == Some("fire_hydrant") {
                    (Some("water"), Some("hydrant"))
                } else if truthy(tags.get("manhole")) {
                    let s = match tstr("manhole") {
                        Some("drain") | Some("storm") => "storm",
                        Some("telecom") => "telecom",
                        Some("gas") => "gas",
                        Some("power") => "power",
                        Some("water") => "water",
                        _ => "sewer",
                    };
                    (Some(s), Some("manhole"))
                } else if tstr("man_made") == Some("pipeline") && tstr("pipeline") == Some("valve") {
                    (Some(substance_service(tstr("substance")).unwrap_or("water")), Some("valve"))
                } else {
                    (None, None)
                };
                let Some(service) = service else {
                    skip(&mut skipped, "node-kind");
                    continue;
                };
                let p = to_project(lon, lat).filter(|(x, y)| x.is_finite() && y.is_finite());
                let Some((px, py)) = p else {
                    skip(&mut skipped, "no-position");
                    continue;
                };
                let id = match next_id {
                    Some(f) => f("un"),
                    None => {
                        let id = format!("un{}", n2 as i64);
                        n2 += 1.0;
                        id
                    }
                };
                let mut m = Map::new();
                m.insert("id".into(), Value::String(id));
                m.insert("service".into(), json!(service));
                m.insert("kind".into(), json!(kind.unwrap_or("")));
                m.insert("name".into(), json!(str_of(first_truthy(tags, "name", "ref"), 80)));
                m.insert("x".into(), jnum(px));
                m.insert("y".into(), jnum(py));
                m.insert("depth".into(), json!(0));
                m.insert("owner".into(), json!(str_of(tags.get("operator"), 80)));
                m.insert("source".into(), json!("osm"));
                m.insert("osm".into(), Value::String(osm));
                nodes.push(Value::Object(m));
                continue;
            }
        }
        if ty == "way" && e.get("geometry").is_some_and(|g| g.is_array()) {
            let service = match service_of(tags) {
                None => {
                    skip(&mut skipped, "way-kind");
                    continue;
                }
                Some(None) => {
                    skip(&mut skipped, "substance");
                    continue;
                }
                Some(Some(s)) => s,
            };
            if tstr("location") == Some("overground") || tstr("location") == Some("overhead") || tstr("power") == Some("line") {
                skip(&mut skipped, "overground");
                continue;
            }
            let geometry: &[Value] = e.get("geometry").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
            let pts: Vec<Value> = geometry
                .iter()
                .filter(|g| fin_v(g.get("lat")).is_some() && fin_v(g.get("lon")).is_some())
                .filter_map(|g| to_project(fin_v(g.get("lon")).unwrap_or(f64::NAN), fin_v(g.get("lat")).unwrap_or(f64::NAN)))
                .filter(|(x, y)| x.is_finite() && y.is_finite())
                .map(|(x, y)| json!({ "x": jnum(x), "y": jnum(y) }))
                .collect();
            if pts.len() < 2 {
                skip(&mut skipped, "geometry");
                continue;
            }
            let d = depth_of(tags.get("depth"), units);
            let id = match next_id {
                Some(f) => f("ur"),
                None => {
                    let id = format!("ur{}", n1 as i64);
                    n1 += 1.0;
                    id
                }
            };
            let mut m = Map::new();
            m.insert("id".into(), Value::String(id));
            m.insert("service".into(), json!(service));
            m.insert("name".into(), json!(str_of(first_truthy(tags, "name", "ref"), 80)));
            m.insert("pts".into(), Value::Array(pts));
            m.insert("material".into(), json!(str_of(tags.get("material"), 40)));
            m.insert("size".into(), jnum(diameter_mm(tags.get("diameter"))));
            m.insert("depth".into(), jnum(d.unwrap_or(depth_default)));
            m.insert("owner".into(), json!(str_of(tags.get("operator"), 80)));
            m.insert("source".into(), json!("osm"));
            m.insert("osm".into(), Value::String(osm));
            runs.push(Value::Object(m));
            continue;
        }
        skip(&mut skipped, "element");
    }
    json!({ "runs": runs, "nodes": nodes, "skipped": Value::Object(skipped), "attribution": ATTRIBUTION })
}

// ---------------------------------------------------------------------------- geometry
fn pt_xy(p: &Value) -> (f64, f64) {
    (fin_v(p.get("x")).unwrap_or(f64::NAN), fin_v(p.get("y")).unwrap_or(f64::NAN))
}

/// `segHit(a, b, c, d)` → Some((t, u, x, y)) where the segments cross.
fn seg_hit(a: &Value, b: &Value, c: &Value, d: &Value) -> Option<(f64, f64, f64, f64)> {
    let ((ax, ay), (bx, by), (cx, cy), (dx, dy)) = (pt_xy(a), pt_xy(b), pt_xy(c), pt_xy(d));
    let (rx, ry, sx, sy) = (bx - ax, by - ay, dx - cx, dy - cy);
    let den = rx * sy - ry * sx;
    if den.abs() < 1e-12 {
        return None;
    }
    let t = ((cx - ax) * sy - (cy - ay) * sx) / den;
    let u = ((cx - ax) * ry - (cy - ay) * rx) / den;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) { Some((t, u, ax + t * rx, ay + t * ry)) } else { None }
}

fn size_or_default(run: &Value) -> f64 {
    match fin_v(run.get("size")) {
        Some(x) if x != 0.0 => x,
        _ => 100.0,
    }
}

/// `level(run, g, units)`: the run's top at ground g, its bottom (a diameter down), its size.
fn level(run: &Value, g: f64, units: &str) -> (f64, f64, f64) {
    let depth = fin_v(run.get("depth")).unwrap_or(f64::NAN);
    let top = g - depth;
    let size = size_or_default(run);
    let od = size / mm_per_unit(units);
    (top, top - od, size)
}

fn level_json(l: (f64, f64, f64)) -> Value {
    json!({ "top": jnum(l.0), "bottom": jnum(l.1), "size": jnum(l.2) })
}

/// `crossings(runs, units, { zAt, minClear })`: where two runs of different services (or ids) cross in plan, and the
/// clear height between the lower one's top and the upper one's bottom when the ground is known (`flag` under minClear).
pub fn crossings(runs: &Value, units: &str, z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>, min_clear: Option<f64>) -> Value {
    let lim = min_clear.unwrap_or(if units == "m" { 0.3 } else { 1.0 });
    let list: &[Value] = runs.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let mut out: Vec<Value> = Vec::new();
    for i in 0..list.len() {
        for j in (i + 1)..list.len() {
            let (a, b) = (&list[i], &list[j]);
            let same = a.get("service") == b.get("service") && a.get("id") == b.get("id");
            if same {
                continue;
            }
            let pa: &[Value] = a.get("pts").and_then(Value::as_array).map(|x| x.as_slice()).unwrap_or(&[]);
            let pb: &[Value] = b.get("pts").and_then(Value::as_array).map(|x| x.as_slice()).unwrap_or(&[]);
            for p in 1..pa.len() {
                for q in 1..pb.len() {
                    let Some((_, _, x, y)) = seg_hit(&pa[p - 1], &pa[p], &pb[q - 1], &pb[q]) else { continue };
                    let g = z_at.and_then(|f| f(x, y)).filter(|v| v.is_finite());
                    let (mut clear, mut flag, mut la, mut lb) = (Value::Null, false, None, None);
                    if let Some(g) = g {
                        let la_v = level(a, g, units);
                        let lb_v = level(b, g, units);
                        let c = if la_v.1 > lb_v.1 { la_v.1 - lb_v.0 } else { lb_v.1 - la_v.0 };
                        clear = jnum(c);
                        flag = c < lim;
                        la = Some(la_v);
                        lb = Some(lb_v);
                    }
                    let levels = match (la, lb) {
                        (Some(la), Some(lb)) => json!({ "a": level_json(la), "b": level_json(lb) }),
                        _ => Value::Null,
                    };
                    out.push(json!({
                        "a": a.get("id").cloned().unwrap_or(Value::Null), "b": b.get("id").cloned().unwrap_or(Value::Null),
                        "x": jnum(x), "y": jnum(y), "clear": clear, "flag": flag, "levels": levels
                    }));
                }
            }
        }
    }
    Value::Array(out)
}

/// `crossingsAlong(line, runs, units, { zAt })`: the runs crossing an alignment's centreline — station, the run's top
/// and bottom there, its size and depth — sorted by station.
pub fn crossings_along(line: &Value, runs: &Value, units: &str, z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>) -> Value {
    let ln: &[Value] = line.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let list: &[Value] = runs.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let mut out: Vec<(f64, Value)> = Vec::new();
    for i in 1..ln.len() {
        let (sa, sb) = (fin_v(ln[i - 1].get("sta")).unwrap_or(f64::NAN), fin_v(ln[i].get("sta")).unwrap_or(f64::NAN));
        for r in list {
            let rp: &[Value] = r.get("pts").and_then(Value::as_array).map(|x| x.as_slice()).unwrap_or(&[]);
            for q in 1..rp.len() {
                let Some((t, _, x, y)) = seg_hit(&ln[i - 1], &ln[i], &rp[q - 1], &rp[q]) else { continue };
                let sta = sa + t * (sb - sa);
                let g = z_at.and_then(|f| f(x, y)).filter(|v| v.is_finite());
                let l = g.map(|g| level(r, g, units));
                out.push((
                    sta,
                    json!({
                        "sta": jnum(sta), "run": r.get("id").cloned().unwrap_or(Value::Null),
                        "service": r.get("service").cloned().unwrap_or(Value::Null), "name": r.get("name").cloned().unwrap_or(Value::Null),
                        "x": jnum(x), "y": jnum(y),
                        "top": l.map_or(Value::Null, |l| jnum(l.0)), "bottom": l.map_or(Value::Null, |l| jnum(l.1)),
                        "size": jnum(size_or_default(r)), "depth": r.get("depth").cloned().unwrap_or(Value::Null)
                    }),
                ));
            }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    Value::Array(out.into_iter().map(|(_, v)| v).collect())
}

/// `trench(run, units, { bedding, clearance, slope })`: the trench for one run — the pipe's diameter plus a clearance
/// each side at the bottom, side slope `slope` (horizontal per vertical; 0 = vertical sides), the cross-section's area
/// and the volume over the run's length.
pub fn trench(run: &Value, units: &str, bedding: Option<f64>, clearance: Option<f64>, slope: f64) -> Value {
    let od = size_or_default(run) / mm_per_unit(units);
    let c = clearance.unwrap_or(if units == "m" { 0.15 } else { 0.5 });
    let b = bedding.unwrap_or(c);
    let depth = fin_v(run.get("depth")).unwrap_or(f64::NAN);
    let depth_to_invert = depth + od + b;
    let width = od + 2.0 * c;
    let top_width = width + 2.0 * slope * depth_to_invert;
    let area = ((width + top_width) / 2.0) * depth_to_invert;
    let length = run_length(run);
    json!({
        "width": jnum(width), "topWidth": jnum(top_width), "depthToInvert": jnum(depth_to_invert),
        "area": jnum(area), "length": jnum(length), "volume": jnum(area * length)
    })
}

fn run_service(r: &Value) -> Option<&'static str> {
    let s = r.get("service").and_then(Value::as_str)?;
    Some(match s {
        "water" => "water",
        "sewer" => "sewer",
        "storm" => "storm",
        "gas" => "gas",
        "power" => "power",
        "telecom" => "telecom",
        _ => return None,
    })
}

fn layer_of(service: Option<&str>, suffix: &str) -> String {
    let layer = service.and_then(service_info).map(|x| x.0).unwrap_or("U-?");
    format!("{layer}-{suffix}")
}

/// `sceneItems(u, { mmPerUnit })`: the plan items of a utility network — each run a polyline on its service's run
/// layer, each node a 1.4 mm square on its node layer with its name beside it (2 mm right) and, when anything came
/// from OpenStreetMap, the attribution text below the network's least corner.
pub fn scene_items(u: &Value, mm_per_unit: f64) -> Value {
    let mut items: Vec<Value> = Vec::new();
    let k = 1.0 / mm_per_unit;
    let runs: &[Value] = u.get("runs").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let nodes: &[Value] = u.get("nodes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for r in runs {
        items
            .push(json!({ "layer": layer_of(run_service(r), "RUN"), "kind": "poly", "pts": r.get("pts").cloned().unwrap_or(Value::Null) }));
    }
    for n in nodes {
        let s = 1.4 * k;
        let (x, y) = (fin_v(n.get("x")).unwrap_or(f64::NAN), fin_v(n.get("y")).unwrap_or(f64::NAN));
        let layer = layer_of(run_service(n), "NODE");
        items.push(json!({
            "layer": layer, "kind": "poly",
            "pts": [{ "x": jnum(x - s), "y": jnum(y - s) }, { "x": jnum(x + s), "y": jnum(y - s) }, { "x": jnum(x + s), "y": jnum(y + s) }, { "x": jnum(x - s), "y": jnum(y + s) }],
            "closed": true
        }));
        if let Some(nm) = n.get("name").filter(|v| truthy(Some(v))) {
            items.push(json!({
                "layer": layer, "kind": "text", "x": jnum(x + 2.0 * k), "y": jnum(y), "rot": 0, "mm": 1.6,
                "align": "left", "text": nm
            }));
        }
    }
    let has_osm = runs.iter().any(|r| r.get("source").and_then(Value::as_str) == Some("osm"))
        || nodes.iter().any(|n| n.get("source").and_then(Value::as_str) == Some("osm"));
    if u.get("osm").filter(|v| truthy(Some(v))).is_some() && has_osm {
        let mut xs: Vec<f64> = Vec::new();
        let mut ys: Vec<f64> = Vec::new();
        for r in runs {
            if let Some(ps) = r.get("pts").and_then(Value::as_array) {
                for p in ps {
                    xs.push(fin_v(p.get("x")).unwrap_or(f64::NAN));
                    ys.push(fin_v(p.get("y")).unwrap_or(f64::NAN));
                }
            }
        }
        for n in nodes {
            xs.push(fin_v(n.get("x")).unwrap_or(f64::NAN));
            ys.push(fin_v(n.get("y")).unwrap_or(f64::NAN));
        }
        if !xs.is_empty() {
            let min_x = xs.iter().cloned().fold(f64::INFINITY, min);
            let min_y = ys.iter().cloned().fold(f64::INFINITY, min);
            items.push(json!({
                "layer": "U-OSM-TEXT", "kind": "text", "x": jnum(min_x), "y": jnum(min_y - 4.0 * k), "rot": 0, "mm": 1.8,
                "align": "left", "text": ATTRIBUTION
            }));
        }
    }
    Value::Array(items)
}

fn name_or_id(v: &Value, key: &str) -> Value {
    v.get(key).filter(|x| truthy(Some(x))).cloned().unwrap_or_else(|| v.get("id").cloned().unwrap_or(Value::Null))
}

/// `ifcModel(u, units, { zAt })`: the runs and nodes of a utility network as the IFC model's records — each run split
/// into segments between its points at the centre of the pipe below ground, each node at its depth; null when there
/// is nothing with an elevation.
pub fn ifc_model(u: &Value, units: &str, z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>) -> Value {
    let per = mm_per_unit(units);
    let mut runs_out: Vec<Value> = Vec::new();
    let mut nodes_out: Vec<Value> = Vec::new();
    let runs: &[Value] = u.get("runs").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let nodes: &[Value] = u.get("nodes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for r in runs {
        let pts: &[Value] = r.get("pts").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
        let depth = fin_v(r.get("depth")).unwrap_or(f64::NAN);
        let size = size_or_default(r);
        let mut ptsz: Vec<Option<(f64, f64, f64)>> = Vec::new();
        for p in pts {
            let (x, y) = pt_xy(p);
            let g = z_at.and_then(|f| f(x, y)).filter(|v| v.is_finite());
            ptsz.push(g.map(|g| (x, y, g - depth - (size / per) / 2.0)));
        }
        if ptsz.iter().any(|p| p.is_none()) {
            continue;
        }
        let service = run_service(r);
        let cable = service.and_then(service_info).map(|x| x.2).unwrap_or(false);
        let id_base = r.get("id").cloned().unwrap_or(Value::Null);
        for i in 1..ptsz.len() {
            let (a, b) = (ptsz[i - 1].unwrap_or((f64::NAN, f64::NAN, f64::NAN)), ptsz[i].unwrap_or((f64::NAN, f64::NAN, f64::NAN)));
            let id = format!("{}-{}", to_js_string(&id_base), i);
            let osm = match r.get("osm").filter(|v| truthy(Some(v))) {
                Some(v) => v.clone(),
                None => json!(""),
            };
            runs_out.push(json!({
                "id": id, "run": id_base, "service": r.get("service").cloned().unwrap_or(Value::Null), "cable": cable,
                "name": name_or_id(r, "name"),
                "a": { "x": jnum(a.0), "y": jnum(a.1), "z": jnum(a.2) },
                "b": { "x": jnum(b.0), "y": jnum(b.1), "z": jnum(b.2) },
                "dia": jnum(size / per), "material": r.get("material").cloned().unwrap_or(Value::Null),
                "owner": r.get("owner").cloned().unwrap_or(Value::Null), "depth": jnum(depth), "osm": osm,
                "source": r.get("source").cloned().unwrap_or(Value::Null)
            }));
        }
    }
    for n in nodes {
        let (x, y) = pt_xy(n);
        let g = z_at.and_then(|f| f(x, y)).filter(|v| v.is_finite());
        let Some(g) = g else { continue };
        let osm = match n.get("osm").filter(|v| truthy(Some(v))) {
            Some(v) => v.clone(),
            None => json!(""),
        };
        nodes_out.push(json!({
            "id": n.get("id").cloned().unwrap_or(Value::Null), "service": n.get("service").cloned().unwrap_or(Value::Null),
            "kind": n.get("kind").cloned().unwrap_or(Value::Null), "name": name_or_id(n, "name"),
            "x": jnum(x), "y": jnum(y), "z": jnum(g - fin_v(n.get("depth")).unwrap_or(f64::NAN)),
            "owner": n.get("owner").cloned().unwrap_or(Value::Null), "osm": osm, "source": n.get("source").cloned().unwrap_or(Value::Null)
        }));
    }
    if runs_out.is_empty() && nodes_out.is_empty() {
        return Value::Null;
    }
    let attr = if u.get("osm").filter(|v| truthy(Some(v))).is_some() { ATTRIBUTION } else { "" };
    json!({ "runs": runs_out, "nodes": nodes_out, "attribution": attr })
}

//! measure-tools.js (0.16.0) against the 0.16.0 JS module run under Node (`fixtures/measure_tools/scenario.json`
//! holds the inputs + project states, `fixtures/measure_tools/oracle.json` the oracle's output): the two-point 3D
//! measure and its text, the lines a station can be measured along (`linearElements`, `findElement`), station /
//! offset along each kind of line (`stationOffset`, `nearestElement`), the untrusted label cleaner (`cleanLabels`),
//! the straight / circular pieces of a line (`segmentOf`, `straightPieces`, `nearestPiece`, `curveOf`,
//! `curvePieces`, `nearestCurve`), and the label text and plan items (`labelStation`, `labelLines`, `labelItems`).
//!
//! Plus known answers worked out here independently of the module: the 3-4-12 two-point triangle, the flat / vertical
//! cases, the ratio and grade text, the polyline station / offset on a square and an open line, the alignment station
//! / offset, the label sanitising and id rules, the text lines of point / soe / slope / bearing / curve labels, the
//! slope arrow pointing downhill, the crosses and text block of the plan items, and the survey-tools helpers (bearing
//! / azimuth text, line label text, line placement, curve facts, stacked placement, field cleaning).

use cc_civil::alignment::{Alignment, build_alignment};
use cc_civil::js::{J, string_of};
use cc_civil::measure_tools::*;
use cc_civil::survey_tools::*;
use serde_json::{Value, json};
use std::f64::consts::PI;

type AlFn = dyn Fn(&Value) -> Option<Alignment>;
type IdCb = dyn Fn(Option<&Value>, &str) -> String;

fn fixture() -> (Value, Value) {
    let sc: Value = serde_json::from_str(include_str!("fixtures/measure_tools/scenario.json")).expect("scenario fixture");
    let or: Value = serde_json::from_str(include_str!("fixtures/measure_tools/oracle.json")).expect("oracle fixture");
    (sc, or)
}

/// JSON equality ignoring object key order, numbers within a relative tolerance.
fn same(got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            let tol = 1e-7 * y.abs().max(1.0);
            assert!((x - y).abs() <= tol, "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                same(x, y, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut ka: Vec<&String> = a.keys().collect();
            let mut kb: Vec<&String> = b.keys().collect();
            ka.sort();
            kb.sort();
            assert_eq!(ka, kb, "{path}: keys");
            for (k, v) in a {
                same(v, &b[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn pairs<'a>(sc: &'a Value, or: &'a Value, key: &str) -> Vec<(&'a Value, &'a Value)> {
    let s = sc.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let o = or.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    assert_eq!(s.len(), o.len(), "{key}: case count");
    s.iter().zip(o).collect()
}

fn name_of(c: &Value) -> &str {
    c.get("name").and_then(Value::as_str).unwrap_or("")
}

fn state_of<'a>(sc: &'a Value, case: &Value) -> Option<&'a Value> {
    match case.get("stateKey") {
        Some(Value::Null) => None,
        Some(Value::String(k)) => sc.get("states").and_then(|s| s.get(k)),
        None => sc.get("states").and_then(|s| s.get("main")),
        _ => None,
    }
}

fn al_opt<'a>(case: &Value, al: &'a AlFn) -> Option<&'a AlFn> {
    if case.get("alOf") == Some(&Value::Bool(false)) { None } else { Some(al) }
}

fn read_ref(v: Option<&Value>) -> Option<RefKey> {
    v.filter(|v| !v.is_null()).and_then(RefKey::read)
}

fn pt_json(p: &Pt) -> Value {
    match p.z {
        Some(z) => json!({ "x": p.x, "y": p.y, "z": z }),
        None => json!({ "x": p.x, "y": p.y }),
    }
}

fn sum_el(e: &LinearElement) -> Value {
    json!({
        "kind": e.kind,
        "ref": e.r#ref.j(),
        "name": e.name,
        "pts": Value::Array(e.pts.iter().map(pt_json).collect()),
        "closed": e.closed,
        "hasAl": e.al.is_some()
    })
}

/// Build the label environment the page hands measure-tools (`envOf` in the oracle driver) and run `f` with it.
fn with_env<T>(state: &Value, env_opts: &Value, al: &dyn Fn(&Value) -> Option<Alignment>, f: &dyn Fn(&Env) -> T) -> T {
    let els = linear_elements(state, Some(al));
    let zs: Vec<[f64; 3]> = env_opts
        .get("zPoints")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let arr = p.as_array()?;
                    Some([arr.first()?.as_f64()?, arr.get(1)?.as_f64()?, arr.get(2)?.as_f64()?])
                })
                .collect()
        })
        .unwrap_or_default();
    let resolve = |r: &RefKey| find_element(&els, Some(r)).cloned();
    let zfn = |x: f64, y: f64| zs.iter().find(|p| (p[0] - x).abs() < 1e-9 && (p[1] - y).abs() < 1e-9).map(|p| p[2]);
    let segfn = |r: &RefKey, seg: i64| segment_of(state, Some(r), seg, Some(al));
    let curvefn = |r: &RefKey, seg: i64| curve_of(state, Some(r), seg, Some(al));
    let resolve_dyn: &dyn Fn(&RefKey) -> Option<LinearElement> = &resolve;
    let z_dyn: &dyn Fn(f64, f64) -> Option<f64> = &zfn;
    let seg_dyn: &dyn Fn(&RefKey, i64) -> Option<Segment> = &segfn;
    let curve_dyn: &dyn Fn(&RefKey, i64) -> Option<Curve> = &curvefn;
    let units = env_opts.get("units").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("ft");
    let fmt = env_opts.get("angleFmt").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("dms");
    let env = Env { units, angle_fmt: fmt, resolve: Some(resolve_dyn), z_at: Some(z_dyn), segment: Some(seg_dyn), curve: Some(curve_dyn) };
    f(&env)
}

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (tol {tol})");
}

#[test]
fn two_point_matches_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "twoPoint") {
        let a = s.get("a").filter(|v| !v.is_null()).and_then(Pt::read);
        let b = s.get("b").filter(|v| !v.is_null()).and_then(Pt::read);
        let got = two_point(a.as_ref(), b.as_ref()).map_or(Value::Null, |m| m.j());
        same(&got, &o["out"], &format!("twoPoint/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 12, "twoPoint cases: {n}");
}

#[test]
fn text_and_ratio_grade_match_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "ratioGrade") {
        let r = match s.get("r") {
            Some(Value::String(x)) if x == "inf" => Some(f64::INFINITY),
            Some(Value::Number(x)) => x.as_f64(),
            _ => None,
        };
        let g = s.get("g").and_then(Value::as_f64);
        let dec = s.get("dec").and_then(Value::as_u64).unwrap_or(2) as usize;
        let got = json!({ "ratio": ratio_text(r, dec), "grade": grade_text(g, dec) });
        same(&got, &o["out"], &format!("ratioGrade/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 7, "ratioGrade cases: {n}");
    let mut m = 0;
    for (s, o) in pairs(&sc, &or, "twoPointText") {
        let a = s.get("a").filter(|v| !v.is_null()).and_then(Pt::read);
        let b = s.get("b").filter(|v| !v.is_null()).and_then(Pt::read);
        let units = s.get("units").and_then(Value::as_str).unwrap_or("ft");
        let dec = s.get("dec").and_then(Value::as_u64).unwrap_or(2) as usize;
        let m3 = two_point(a.as_ref(), b.as_ref());
        let got = json!(two_point_text(m3.as_ref(), units, dec));
        same(&got, &o["out"], &format!("twoPointText/{}", name_of(s)));
        m += 1;
    }
    assert!(m >= 8, "twoPointText cases: {m}");
}

#[test]
fn linear_elements_and_find_element_match_the_node_oracle() {
    let (sc, or) = fixture();
    let al_fn: fn(&Value) -> Option<Alignment> = alignment_of;
    let al_ref: &dyn Fn(&Value) -> Option<Alignment> = &al_fn;
    let null = Value::Null;
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "linearElements") {
        let state = state_of(&sc, s).unwrap_or(&null);
        let els = linear_elements(state, al_opt(s, al_ref));
        let got = Value::Array(els.iter().map(sum_el).collect());
        same(&got, &o["out"], &format!("linearElements/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 5, "linearElements cases: {n}");
    let state = &sc["states"]["main"];
    let els = linear_elements(state, Some(al_ref));
    let mut m = 0;
    for (s, o) in pairs(&sc, &or, "findElement") {
        let r = read_ref(s.get("ref"));
        let got = find_element(&els, r.as_ref()).map_or(Value::Null, sum_el);
        same(&got, &o["out"], &format!("findElement/{}", name_of(s)));
        m += 1;
    }
    assert!(m >= 16, "findElement cases: {m}");
}

#[test]
fn station_offset_and_nearest_element_match_the_node_oracle() {
    let (sc, or) = fixture();
    let al_fn: fn(&Value) -> Option<Alignment> = alignment_of;
    let al_ref: &dyn Fn(&Value) -> Option<Alignment> = &al_fn;
    let state = &sc["states"]["main"];
    let els = linear_elements(state, Some(al_ref));
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "stationOffset") {
        let r = read_ref(s.get("ref"));
        let x = s["x"].as_f64().unwrap_or(f64::NAN);
        let y = s["y"].as_f64().unwrap_or(f64::NAN);
        let got = find_element(&els, r.as_ref()).and_then(|el| station_offset(el, x, y)).map_or(Value::Null, |so| so.j());
        same(&got, &o["out"], &format!("stationOffset/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 34, "stationOffset cases: {n}");
    let null = Value::Null;
    let mut m = 0;
    for (s, o) in pairs(&sc, &or, "nearestElement") {
        let st = state_of(&sc, s).unwrap_or(&null);
        let els = linear_elements(st, Some(al_ref));
        let p = s.get("p").and_then(Pt::read).unwrap_or_default();
        let tol = s.get("tol").and_then(Value::as_f64).unwrap_or(f64::INFINITY);
        let got = nearest_element(&els, &p, tol)
            .map_or(Value::Null, |(el, d)| json!({ "kind": el.kind, "ref": el.r#ref.j(), "name": el.name, "d": d }));
        same(&got, &o["out"], &format!("nearestElement/{}", name_of(s)));
        m += 1;
    }
    assert!(m >= 11, "nearestElement cases: {m}");
}

#[test]
fn clean_labels_matches_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "cleanLabels") {
        let raw = s.get("raw");
        let custom = |v: Option<&Value>, pre: &str| format!("{pre}-{}", string_of(v));
        let cb: Option<&IdCb> = if s.get("idMode") == Some(&json!("custom")) { Some(&custom) } else { None };
        let labels = clean_labels(raw, cb);
        let got = Value::Array(labels.iter().map(|l| l.j()).collect());
        same(&got, &o["out"], &format!("cleanLabels/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 6, "cleanLabels cases: {n}");
}

#[test]
fn segments_curves_and_pieces_match_the_node_oracle() {
    let (sc, or) = fixture();
    let al_fn: fn(&Value) -> Option<Alignment> = alignment_of;
    let al_ref: &dyn Fn(&Value) -> Option<Alignment> = &al_fn;
    let state = &sc["states"]["main"];
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "segmentOf") {
        let r = read_ref(s.get("ref"));
        let seg = s["seg"].as_i64().unwrap_or(-1);
        let got = segment_of(state, r.as_ref(), seg, Some(al_ref)).map_or(Value::Null, |x| x.j());
        same(&got, &o["out"], &format!("segmentOf/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 43, "segmentOf cases: {n}");
    let null = Value::Null;
    for (s, o) in pairs(&sc, &or, "straightPieces") {
        let st = state_of(&sc, s).unwrap_or(&null);
        let pieces = straight_pieces(st, al_opt(s, al_ref));
        let got = Value::Array(pieces.iter().map(|p| p.j()).collect());
        same(&got, &o["out"], &format!("straightPieces/{}", name_of(s)));
    }
    let pieces = straight_pieces(state, Some(al_ref));
    for (s, o) in pairs(&sc, &or, "nearestPiece") {
        let p = s.get("p").and_then(Pt::read).unwrap_or_default();
        let p2 = p.xy();
        let tol = s.get("tol").and_then(Value::as_f64).unwrap_or(f64::INFINITY);
        let got = nearest_piece(&pieces, &p2, tol).map_or(Value::Null, |(piece, d)| {
            let mut v = piece.j();
            if let Value::Object(m) = &mut v {
                m.insert("d".into(), json!(d));
            }
            v
        });
        same(&got, &o["out"], &format!("nearestPiece/{}", name_of(s)));
    }
    for (s, o) in pairs(&sc, &or, "curveOf") {
        let r = read_ref(s.get("ref"));
        let seg = s["seg"].as_i64().unwrap_or(-1);
        let got = curve_of(state, r.as_ref(), seg, Some(al_ref)).map_or(Value::Null, |c| c.j());
        same(&got, &o["out"], &format!("curveOf/{}", name_of(s)));
    }
    for (s, o) in pairs(&sc, &or, "curvePieces") {
        let st = state_of(&sc, s).unwrap_or(&null);
        let cps = curve_pieces(st, al_opt(s, al_ref));
        let got = Value::Array(cps.iter().map(|c| c.j()).collect());
        same(&got, &o["out"], &format!("curvePieces/{}", name_of(s)));
    }
    for (s, o) in pairs(&sc, &or, "nearestCurve") {
        let st = state_of(&sc, s).unwrap_or(&null);
        let cps = curve_pieces(st, al_opt(s, al_ref));
        let p = s.get("p").and_then(Pt::read).unwrap_or_default();
        let p2 = p.xy();
        let tol = s.get("tol").and_then(Value::as_f64).unwrap_or(f64::INFINITY);
        let got = nearest_curve(&cps, &p2, tol).map_or(Value::Null, |(piece, d)| {
            let mut v = piece.j();
            if let Value::Object(m) = &mut v {
                m.insert("d".into(), json!(d));
            }
            v
        });
        same(&got, &o["out"], &format!("nearestCurve/{}", name_of(s)));
    }
}

#[test]
fn label_station_matches_the_node_oracle() {
    let (sc, or) = fixture();
    let al_fn: fn(&Value) -> Option<Alignment> = alignment_of;
    let al_ref: &dyn Fn(&Value) -> Option<Alignment> = &al_fn;
    let state = &sc["states"]["main"];
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "labelStation") {
        let c = clean_labels(Some(&json!([s["label"].clone()])), None);
        let got = match c.first() {
            Some(l) => with_env(state, &json!({}), al_ref, &|env| label_station(l, env).map_or(Value::Null, |st| st.j())),
            None => Value::Null,
        };
        same(&got, &o["out"], &format!("labelStation/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 11, "labelStation cases: {n}");
}

#[test]
fn label_lines_match_the_node_oracle() {
    let (sc, or) = fixture();
    let al_fn: fn(&Value) -> Option<Alignment> = alignment_of;
    let al_ref: &dyn Fn(&Value) -> Option<Alignment> = &al_fn;
    let state = &sc["states"]["main"];
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "labelLines") {
        let c = clean_labels(Some(&json!([s["label"].clone()])), None);
        let env_opts = s.get("env").cloned().unwrap_or_else(|| json!({}));
        let got = match c.first() {
            Some(l) => {
                with_env(state, &env_opts, al_ref, &|env| Value::Array(label_lines(l, env).into_iter().map(Value::String).collect()))
            }
            None => Value::Null,
        };
        same(&got, &o["out"], &format!("labelLines/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 91, "labelLines cases: {n}");
}

#[test]
fn label_items_match_the_node_oracle() {
    let (sc, or) = fixture();
    let al_fn: fn(&Value) -> Option<Alignment> = alignment_of;
    let al_ref: &dyn Fn(&Value) -> Option<Alignment> = &al_fn;
    let state = &sc["states"]["main"];
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "labelItems") {
        let labels = clean_labels(s.get("labels"), None);
        let env_opts = s.get("env").cloned().unwrap_or_else(|| json!({}));
        let mm = s.get("mmPerUnit").and_then(Value::as_f64).unwrap_or(1.0);
        let got = with_env(state, &env_opts, al_ref, &|env| Value::Array(label_items(&labels, env, mm)));
        same(&got, &o["out"], &format!("labelItems/{}", name_of(s)));
        n += 1;
    }
    assert!(n >= 6, "labelItems cases: {n}");
}

// ---------------------------------------------------------------------------------------------------------------
// Known answers worked out independently of the module

#[test]
fn two_point_known_answers() {
    let a = Pt { x: 0.0, y: 0.0, z: Some(0.0) };
    let b = Pt { x: 3.0, y: 4.0, z: Some(12.0) };
    let m = two_point(Some(&a), Some(&b)).expect("3-4-12");
    near(m.h, 5.0, 1e-12, "h");
    near(m.dx, 3.0, 0.0, "dx");
    near(m.dy, 4.0, 0.0, "dy");
    near(m.dz.unwrap_or(0.0), 12.0, 0.0, "dz");
    near(m.slope.unwrap_or(0.0), 13.0, 1e-12, "slope");
    near(m.grade.unwrap_or(0.0), 240.0, 1e-12, "grade");
    near(m.ratio.unwrap_or(0.0), 5.0 / 12.0, 1e-12, "ratio");
    near(m.dir, (4.0f64).atan2(3.0), 1e-12, "dir");

    // flat: dz 0, grade 0, ratio Infinity, slope = horizontal
    let flat = two_point(Some(&Pt { x: 0.0, y: 0.0, z: Some(7.0) }), Some(&Pt { x: 3.0, y: 4.0, z: Some(7.0) })).expect("flat");
    near(flat.slope.unwrap_or(0.0), 5.0, 1e-12, "flat slope");
    assert_eq!(flat.grade, Some(0.0));
    assert_eq!(flat.ratio, Some(f64::INFINITY));

    // vertical: h 0, slope |dz|, grade / ratio null
    let v = two_point(Some(&Pt { x: 5.0, y: 5.0, z: Some(0.0) }), Some(&Pt { x: 5.0, y: 5.0, z: Some(10.0) })).expect("vertical");
    assert_eq!(v.h, 0.0);
    assert_eq!(v.grade, None);
    assert_eq!(v.ratio, None);
    near(v.slope.unwrap_or(0.0), 10.0, 1e-12, "vertical slope");

    // one end without an elevation: no slope / grade / ratio
    let nz = two_point(Some(&Pt { x: 0.0, y: 0.0, z: Some(5.0) }), Some(&Pt { x: 10.0, y: 0.0, z: None })).expect("no z");
    assert_eq!(nz.dz, None);
    assert_eq!(nz.slope, None);
    assert_eq!(nz.grade, None);
    assert_eq!(nz.ratio, None);
    assert_eq!(nz.b.z, None);

    // unusable endpoints give no measure
    assert!(two_point(None, Some(&b)).is_none());
    assert!(two_point(Some(&Pt { x: f64::NAN, y: 0.0, z: None }), Some(&b)).is_none());

    // text
    assert_eq!(ratio_text(Some(40.0), 2), "40.00:1");
    assert_eq!(ratio_text(Some(f64::INFINITY), 2), "flat");
    assert_eq!(ratio_text(None, 2), "");
    assert_eq!(grade_text(Some(2.5), 2), "+2.50%");
    assert_eq!(grade_text(Some(-2.5), 2), "-2.50%");
    assert_eq!(grade_text(None, 2), "");
    let txt = two_point_text(Some(&m), "ft", 2);
    let lines: Vec<&str> = txt.lines().collect();
    assert_eq!(lines.first().copied(), Some("3D measure (ft)"));
    assert!(txt.contains("Horizontal distance\t5.00 ft"));
    assert!(txt.contains("Slope distance\t13.00 ft"));
    assert!(txt.contains("Slope (H:1)\t0.42:1"));
    assert!(txt.contains("Grade\t+240.00%"));
    assert!(txt.contains("Elevation difference\t12.00 ft"));
    assert!(txt.contains("Start\tN 0.00, E 0.00, El 0.00"));
    assert!(txt.contains("End\tN 4.00, E 3.00, El 12.00"));
    assert_eq!(two_point_text(None, "ft", 2), "");
}

#[test]
fn station_offset_and_cleaning_known_answers() {
    let square = LinearElement {
        kind: "pad",
        r#ref: RefKey::id("pad", json!("p")),
        name: "P".into(),
        pts: vec![
            Pt { x: 0.0, y: 0.0, z: None },
            Pt { x: 10.0, y: 0.0, z: None },
            Pt { x: 10.0, y: 10.0, z: None },
            Pt { x: 0.0, y: 10.0, z: None },
        ],
        closed: true,
        al: None,
    };
    // on the first edge, 2 north (left) of it: + stations, negative offsets
    let so = station_offset(&square, 5.0, -2.0).expect("square");
    near(so.sta, 5.0, 1e-12, "sta");
    near(so.off, 2.0, 1e-12, "off right");
    near(so.dist, 2.0, 1e-12, "dist");
    assert!(!so.outside);
    near(so.x, 5.0, 1e-12, "foot x");
    near(so.y, 0.0, 1e-12, "foot y");
    // beside the second edge: station 10 + 5, 2 east of it
    let so2 = station_offset(&square, 12.0, 5.0).expect("square 2");
    near(so2.sta, 15.0, 1e-12, "sta2");
    near(so2.off, 2.0, 1e-12, "off2");
    assert!(!so2.outside);

    // an open line: beyond its start is outside
    let line = LinearElement {
        kind: "feature",
        r#ref: RefKey::id("feature", json!("f")),
        name: "F".into(),
        pts: vec![Pt { x: 0.0, y: 0.0, z: None }, Pt { x: 10.0, y: 0.0, z: None }],
        closed: false,
        al: None,
    };
    let o = station_offset(&line, -5.0, 0.0).expect("line");
    assert!(o.outside);
    near(o.sta, 0.0, 1e-12, "clamped sta");
    near(o.dist, 5.0, 1e-12, "end dist");
    let inb = station_offset(&line, 4.0, 3.0).expect("line in");
    assert!(!inb.outside);
    near(inb.sta, 4.0, 1e-12, "sta in");
    near(inb.off, -3.0, 1e-12, "off north is left");

    // an alignment carries its own stations and offsets
    let al = alignment_of(&json!({
        "start": 100,
        "pis": [{ "x": 0, "y": 0 }, { "x": 100, "y": 0 }, { "x": 100, "y": 100 }]
    }))
    .expect("alignment");
    assert!(al.ok());
    let el = LinearElement {
        kind: "alignment",
        r#ref: RefKey::id("alignment", json!("a")),
        name: "A".into(),
        pts: Vec::new(),
        closed: false,
        al: Some(al),
    };
    let aso = station_offset(&el, 50.0, 5.0).expect("alignment point");
    near(aso.sta, 150.0, 1e-9, "alignment sta (start 100 + 50)");
    near(aso.off, -5.0, 1e-9, "alignment off north is left");
    // build_alignment directly agrees
    let al2 = build_alignment(&[], 0.0);
    assert!(!al2.ok());

    // label cleaning: defaults, the show flags, ids and duplicates, the cap
    let raw = json!([
        { "kind": "point", "x": 1, "y": 2 },
        { "id": "AB", "kind": "point", "x": 1, "y": 2 },
        { "id": "lb3", "kind": "point", "x": 1, "y": 2, "show": { "n": false, "e": 0, "z": null }, "dec": 0.5, "mm": 0.5 },
        { "id": "lb3", "kind": "point", "x": 9, "y": 9 },
        { "id": "lb4", "kind": "slope", "x": 0, "y": 0, "x2": 0, "y2": 0 },
        { "id": "lb5", "kind": "curve", "x": 0, "y": 0, "x2": 1, "y2": 0, "cx": 0, "cy": 0, "r": 0 },
        { "id": "lb6", "kind": "soe", "x": 0, "y": 0, "ref": { "kind": "breakline", "i": -2, "name": "a\u{0001}b " }, "sta": 3, "off": -1 }
    ]);
    let ls = clean_labels(Some(&raw), None);
    assert_eq!(ls.len(), 3);
    assert_eq!(ls.first().map(|l| l.id.as_str()), Some("lb0"));
    assert_eq!(ls.get(1).map(|l| l.id.as_str()), Some("lb3"));
    let l1 = ls.get(1).expect("lb3");
    assert_eq!(l1.show, Show { n: false, e: true, z: true });
    assert_eq!(l1.dec, 1);
    assert_eq!(l1.mm, 2.0);
    let l2 = ls.get(2).expect("lb6");
    assert_eq!(l2.x, 0.0);
    assert_eq!(l2.r#ref, Some(RefKey::breakline(0, "a b")));
    assert_eq!(l2.seg, None);
    assert_eq!(default_label_id(Some(&json!("abc123")), "lb"), "abc123");
    assert_eq!(default_label_id(Some(&json!("ABC")), "lb"), "lb0");
    assert_eq!(default_label_id(None, "lb"), "lb0");
    // the 5000 cap happens before the validity filter
    let mut capped: Vec<Value> = vec![Value::Null; 5000];
    capped.push(json!({ "id": "lb1", "kind": "point", "x": 1, "y": 2 }));
    assert!(clean_labels(Some(&Value::Array(capped)), None).is_empty());
}

#[test]
fn label_text_and_plan_items_known_answers() {
    let state = json!({
        "features": [{ "id": "f1", "name": "Edge", "closed": false, "pts": [{ "x": 0, "y": 10, "z": 5 }, { "x": 40, "y": 10, "z": 7 }] }]
    });
    let al_fn: fn(&Value) -> Option<Alignment> = alignment_of;
    let al_ref: &dyn Fn(&Value) -> Option<Alignment> = &al_fn;

    // point: northing, easting, elevation
    let raw = json!([{ "id": "lb1", "kind": "point", "x": 10.5, "y": 20.25, "z": 5.5 }]);
    let c = clean_labels(Some(&raw), None);
    let pt = c.first().expect("point");
    let lines = with_env(&state, &json!({}), al_ref, &|env| label_lines(pt, env));
    assert_eq!(lines, vec!["N 20.25", "E 10.50", "EL 5.50"]);
    // z from the surface when none is snapped
    let r2 = json!([{ "id": "lb1", "kind": "point", "x": 10.5, "y": 20.25 }]);
    let c2 = clean_labels(Some(&r2), None);
    let lines2 = with_env(&state, &json!({ "zPoints": [[10.5, 20.25, 3.5]] }), al_ref, &|env| label_lines(c2.first().expect("pt"), env));
    assert_eq!(lines2, vec!["N 20.25", "E 10.50", "EL 3.50"]);
    let lines3 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c2.first().expect("pt"), env));
    assert_eq!(lines3, vec!["N 20.25", "E 10.50", "EL —"]);

    // soe as placed: STA 1+23.45, 12.50 LT; live: follows the feature line
    let r3 = json!([{ "id": "lb1", "kind": "soe", "x": 20, "y": 20, "z": 5.5, "ref": { "kind": "feature", "id": "f1" } }]);
    let c3 = clean_labels(Some(&r3), None);
    let lines4 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c3.first().expect("soe"), env));
    assert_eq!(lines4, vec!["STA 0+20.00", "10.00 LT", "EL 5.50"]);
    let r4 = json!([{ "id": "lb1", "kind": "soe", "x": 1, "y": 2, "ref": { "kind": "feature", "id": "gone" }, "sta": 123.45, "off": -12.5, "show": { "n": false, "e": false, "z": false } }]);
    let c4 = clean_labels(Some(&r4), None);
    let lines5 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c4.first().expect("soe"), env));
    assert_eq!(lines5, vec!["STA 1+23.45", "12.50 LT"]);
    let r5 = json!([{ "id": "lb1", "kind": "soe", "x": 1, "y": 2 }]);
    let c5 = clean_labels(Some(&r5), None);
    let lines6 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c5.first().expect("soe"), env));
    assert_eq!(lines6, vec!["The line this label measured along is gone."]);

    // slope: 10 % over 10 at 1 ft = 10.00% (10.0:1); flat = flat; no elevation
    let r6 = json!([{ "id": "lb1", "kind": "slope", "x": 0, "y": 0, "z": 10, "x2": 10, "y2": 0, "z2": 11 }]);
    let c6 = clean_labels(Some(&r6), None);
    let lines7 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c6.first().expect("slope"), env));
    assert_eq!(lines7, vec!["10.00% (10.0:1)"]);
    let r7 = json!([{ "id": "lb1", "kind": "slope", "x": 0, "y": 0, "z": 5, "x2": 10, "y2": 0, "z2": 5 }]);
    let c7 = clean_labels(Some(&r7), None);
    let lines8 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c7.first().expect("slope"), env));
    assert_eq!(lines8, vec!["0.00% (flat)"]);
    let r8 = json!([{ "id": "lb1", "kind": "slope", "x": 0, "y": 0, "x2": 10, "y2": 0 }]);
    let c8 = clean_labels(Some(&r8), None);
    let lines9 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c8.first().expect("slope"), env));
    assert_eq!(lines9, vec!["slope: no elevation"]);

    // bearing: the direction and the length
    let r9 = json!([{ "id": "lb1", "kind": "bearing", "x": 0, "y": 0, "x2": 3, "y2": 4 }]);
    let c9 = clean_labels(Some(&r9), None);
    let lines10 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c9.first().expect("bearing"), env));
    assert_eq!(lines10, vec!["N 36°52'12\" E  5.00'"]);
    let r10 = json!([{ "id": "lb1", "kind": "bearing", "x": 0, "y": 0, "x2": 3, "y2": 4, "fields": ["dir", "dist"] }]);
    let c10 = clean_labels(Some(&r10), None);
    let lines11 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c10.first().expect("bearing"), env));
    assert_eq!(lines11, vec!["N 36°52'12\" E", "5.00'"]);

    // curve: quarter arc, default fields (radius, length, delta)
    let r11 = json!([{ "id": "lb1", "kind": "curve", "x": 10, "y": 0, "x2": 0, "y2": 10, "cx": 0, "cy": 0, "r": 10, "turn": 1 }]);
    let c11 = clean_labels(Some(&r11), None);
    let lines12 = with_env(&state, &json!({}), al_ref, &|env| label_lines(c11.first().expect("curve"), env));
    assert_eq!(lines12, vec!["R=10.00'", "L=15.71'", "Delta=90°00'00\""]);

    // plan items: a point is two crosses and its text stack
    let r12 = json!([{ "id": "lb1", "kind": "point", "x": 10.5, "y": 20.25, "z": 5.5 }]);
    let c12 = clean_labels(Some(&r12), None);
    let items = with_env(&state, &json!({}), al_ref, &|env| label_items(&c12, env, 1.0));
    assert_eq!(items.len(), 5);
    assert_eq!(items.first().and_then(|i| i.get("kind")).and_then(Value::as_str), Some("poly"));
    assert_eq!(items.first().and_then(|i| i.get("layer")).and_then(Value::as_str), Some(LAYER));
    let texts: Vec<&Value> = items.iter().filter(|i| i.get("kind").and_then(Value::as_str) == Some("text")).collect();
    assert_eq!(texts.len(), 3);
    assert_eq!(texts.first().and_then(|t| t.get("text")).and_then(Value::as_str), Some("N 20.25"));
    near(texts.first().and_then(|t| t.get("x")).and_then(Value::as_f64).unwrap_or(0.0), 12.1, 1e-12, "text x");
    near(texts.first().and_then(|t| t.get("y")).and_then(Value::as_f64).unwrap_or(0.0), 27.85, 1e-12, "text y");

    // plan items: a slope label's arrow points downhill
    let r13 = json!([{ "id": "lb1", "kind": "slope", "x": 0, "y": 0, "z": 10, "x2": 10, "y2": 0, "z2": 11 }]);
    let c13 = clean_labels(Some(&r13), None);
    let items2 = with_env(&state, &json!({}), al_ref, &|env| label_items(&c13, env, 1.0));
    // 2 crosses = 4 polys, the line, the arrow head, the text
    assert_eq!(items2.len(), 7);
    let arrow = items2.get(5).expect("arrow head");
    let pts = arrow.get("pts").and_then(Value::as_array).expect("arrow pts");
    assert_eq!(pts.len(), 3);
    let tip = pts.get(1).expect("tip");
    // from z 10 to z 11: downhill is toward the start (west), so the tip sits left of the middle (x 5)
    near(tip.get("x").and_then(Value::as_f64).unwrap_or(0.0), 1.0, 1e-12, "arrow tip x");
    near(tip.get("y").and_then(Value::as_f64).unwrap_or(0.0), 0.0, 1e-12, "arrow tip y");
    let text = items2.last().expect("slope text");
    assert_eq!(text.get("text").and_then(Value::as_str), Some("10.00% (10.0:1)"));
    assert_eq!(text.get("mask"), Some(&Value::Bool(true)));
    near(text.get("x").and_then(Value::as_f64).unwrap_or(0.0), 5.0, 1e-12, "slope text x");
    near(text.get("y").and_then(Value::as_f64).unwrap_or(0.0), 1.2, 1e-12, "slope text y");
}

#[test]
fn survey_tools_helpers_known_answers() {
    // direction text: bearing and azimuth in the angle formats
    assert_eq!(direction_text(0.0, "bearing", "dms", 2), "N 90°00'00\" E");
    assert_eq!(direction_text(0.0, "azimuth", "dms", 2), "Az 90°00'00\"");
    assert_eq!(direction_text(PI / 2.0, "azimuth", "deg", 2), "Az 0.00°");
    assert_eq!(direction_text(0.0, "bearing", "gon", 2), "N 100.00 gon E");
    assert_eq!(direction_text(PI / 2.0, "bearing", "rad", 2), "N 0.0000 rad E");
    assert_eq!(angle_format("gon"), "gon");
    assert_eq!(angle_format("weird"), "dms");

    // line label text and placement
    let a = cc_civil::geo::P2 { x: 0.0, y: 0.0 };
    let b = cc_civil::geo::P2 { x: 3.0, y: 4.0 };
    assert_eq!(line_label_text(&a, &b, "bearing", true, "dms", 2, "ft"), "N 36°52'12\" E  5.00'");
    assert_eq!(line_label_text(&a, &b, "bearing", false, "dms", 2, "ft"), "N 36°52'12\" E");
    assert_eq!(line_label_text(&a, &b, "bearing", true, "dms", 2, "m"), "N 36°52'12\" E  5.00 m");
    let (x, y, rot) = line_placement(&cc_civil::geo::P2 { x: 0.0, y: 0.0 }, &cc_civil::geo::P2 { x: 10.0, y: 0.0 }, 2.0);
    near(x, 5.0, 1e-12, "placement x");
    near(y, 2.0, 1e-12, "placement y");
    near(rot, 0.0, 1e-12, "placement rot");
    // reading from the right to the left turns it round (rot = dir + PI = 2 PI, not normalised)
    let (x2, y2, rot2) = line_placement(&cc_civil::geo::P2 { x: 10.0, y: 0.0 }, &cc_civil::geo::P2 { x: 0.0, y: 0.0 }, 2.0);
    near(x2, 5.0, 1e-12, "placement x2");
    near(y2, 2.0, 1e-12, "placement y2");
    near(rot2, 2.0 * PI, 1e-12, "placement rot2");

    // curve facts: a quarter circle of radius 10
    let f = curve_facts(
        cc_civil::geo::P2 { x: 10.0, y: 0.0 },
        cc_civil::geo::P2 { x: 0.0, y: 10.0 },
        cc_civil::geo::P2 { x: 0.0, y: 0.0 },
        10.0,
        1,
        PI / 2.0,
    )
    .expect("quarter arc");
    near(f.l, 10.0 * PI / 2.0, 1e-12, "L");
    near(f.t.unwrap_or(0.0), 10.0, 1e-12, "T");
    near(f.chord, 10.0 * 2.0_f64.sqrt(), 1e-12, "chord");
    near(f.chord_dir, 3.0 * PI / 4.0, 1e-12, "chord dir");
    near(f.mid.x, 10.0 * (PI / 4.0).cos(), 1e-12, "mid x");
    near(f.mid.y, 10.0 * (PI / 4.0).sin(), 1e-12, "mid y");
    near(f.m, 10.0 * (1.0 - (PI / 4.0).cos()), 1e-12, "M");
    // a half circle has no tangent length or external
    let half = curve_facts(
        cc_civil::geo::P2 { x: 10.0, y: 0.0 },
        cc_civil::geo::P2 { x: -10.0, y: 0.0 },
        cc_civil::geo::P2 { x: 0.0, y: 0.0 },
        10.0,
        1,
        PI,
    )
    .expect("half");
    assert_eq!(half.t, None);
    assert_eq!(half.e, None);

    // stacked placement: three lines, above the line, first line on top
    let (srot, pos) = stack_placement(cc_civil::geo::P2 { x: 0.0, y: 0.0 }, 0.0, PI / 2.0, 3, 1.0, 2.0, false);
    near(srot, 0.0, 1e-12, "stack rot");
    assert_eq!(pos.len(), 3);
    near(pos.first().map(|p| p.y).unwrap_or(0.0), 5.0, 1e-12, "stack first y");
    near(pos.get(1).map(|p| p.y).unwrap_or(0.0), 3.0, 1e-12, "stack second y");
    near(pos.get(2).map(|p| p.y).unwrap_or(0.0), 1.0, 1e-12, "stack third y");

    // field cleaning: known fields only, order kept, duplicates dropped
    let fields = clean_fields(Some(&json!(["radius", "bogus", "length", "radius", 3, null])), "curve");
    assert_eq!(fields, Some(vec!["radius".to_string(), "length".to_string()]));
    assert_eq!(clean_fields(Some(&json!([])), "curve"), Some(Vec::new()));
    assert_eq!(clean_fields(Some(&json!(["dir"])), "line"), Some(vec!["dir".to_string()]));
    assert_eq!(clean_fields(Some(&json!("dir")), "line"), None);
    assert_eq!(clean_fields(None, "line"), None);
    assert_eq!(DEFAULT_CURVE_FIELDS, ["radius", "length", "delta"]);
}

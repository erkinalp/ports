//! landxml.js's coordinate-geometry reading: fitting a printed `CoordGeom` (Line / Curve elements) to the
//! alignment model within the rounding of the numbers the file prints (0.14 `lx.al.precision` / `lx.al.gap` /
//! `lx.al.joinFit` / `lx.al.rounded` / `lx.al.adjusted`).
//!
//! A writer prints coordinates, lengths, stations, radii, sweep angles and PIs independently, each rounded. The
//! reader checks that every redundant declaration can hold at once and searches, bounded by the printed decimals,
//! for one alignment model (PI positions, radii, start station) that fits the printed cells. The functions are
//! straight ports of `coordGeomMeasure`, `coordGeomStep`, `writtenCoordGeomMeasure`, `coordGeomJoins`,
//! `coordGeomDeclarationsAgree`, `coordGeomBound`, `standaloneCurveIndex`, `coordGeomResidual`, `refineCoordGeom`,
//! `fitRoundedCoordGeom`, `refineSourceCells`, `solveCoordGeomFit`, `coordGeomFits` and `readCoordGeom`.
//!
//! Slice CIV-001 reads Line and Curve elements. Spiral elements (alignment.js's transitions, `PI.ls1` / `PI.ls2` /
//! `PI.tr`, and the spiral branches of `readCoordGeom` / `coordGeomFits` / `coordGeomResidual`) are CIV-002.

use crate::xml::{El, kid, text_of};
use cc_civil::alignment::{Alignment, Element, Pi, build_alignment, cubic_param_for, spiral_constants};
use cc_civil::geo::P2;
use cc_civil::i18n::{F, t};
use cc_civil::js::{JsMath, hypot, log10, max, max_of, min, pow, round, sign, str_to_number, to_fixed, trim, usize_of};
use cc_civil::tr;
use cc_civil::units::metres_per;
use std::collections::{BTreeMap, HashMap, HashSet};

/// In source units. This floor covers floating-point reconstruction without scaling with the coordinate origin.
const ALIGNMENT_FIT_FLOOR: f64 = 1e-7;
/// Equality at the nominal limit after floating-point subtraction.
const ALIGNMENT_FIT_EPSILON: f64 = 1e-9;
/// `ALIGNMENT_DECIMALS`: the decimals the writer prints alignment coordinates and lengths with.
pub(crate) const ALIGNMENT_DECIMALS: usize = 10;

/// A PI of a read alignment (`{x, y, r, ls1?, ls2?, tr?}`; a line's PI has r = 0). `ls1` / `ls2` are the
/// transition lengths at the curve's in / out ends and `tr` the transition kind (absent = clothoid).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FitPi {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub ls1: f64,
    pub ls2: f64,
    pub tr: &'static str,
}
impl Default for FitPi {
    fn default() -> FitPi {
        FitPi { x: 0.0, y: 0.0, r: 0.0, ls1: 0.0, ls2: 0.0, tr: "clothoid" }
    }
}

/// What reading one alignment's `CoordGeom` gives: its PIs and starting station (plus a note when the reader
/// adjusted the geometry), or the note that skipped it.
pub(crate) enum AlignOutcome {
    Ok { pis: Vec<FitPi>, start: f64, note: Option<String> },
    Note(String),
}

// ---- the printed numbers -----------------------------------------------------------------------------------------

/// `writtenCoordGeomMeasure(token, maxStep)`: the value and half its printed decimal step (plus the fit floor).
#[derive(Clone, Copy, Debug)]
struct Wm {
    value: f64,
    rounding: f64,
    step: f64,
}
/// A rounded measure (`roundedCoordGeomMeasure`): value and half the last-place rounding at most 0.5e-6.
#[derive(Clone, Copy, Debug)]
struct Cm {
    value: f64,
    rounding: f64,
}
impl From<Wm> for Cm {
    fn from(w: Wm) -> Cm {
        Cm { value: w.value, rounding: w.rounding }
    }
}

/// A printed point cell: the easting and northing measures of a `<Start>` / `<End>` / `<Center>` / `<PI>`.
#[derive(Clone, Copy, Debug)]
struct PtCells {
    x: Option<Wm>,
    y: Option<Wm>,
}

/// `COORD_GEOM_NUMBER.test(t.trim())` then `Number.isFinite(Number(t))`: (value, fraction digits, exponent).
fn coord_geom_parse(token: &str) -> Option<(f64, usize, f64)> {
    let t = trim(token);
    let b = t.as_bytes();
    let mut i = 0usize;
    if matches!(b.get(i), Some(b'+' | b'-')) {
        i = i.saturating_add(1);
    }
    let mut int_digits = 0usize;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i = i.saturating_add(1);
        int_digits = int_digits.saturating_add(1);
    }
    let mut frac_digits = 0usize;
    if b.get(i) == Some(&b'.') {
        i = i.saturating_add(1);
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i = i.saturating_add(1);
            frac_digits = frac_digits.saturating_add(1);
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return None;
    }
    let mut exp = 0.0f64;
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let sign_at = i.saturating_add(1);
        i = sign_at;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i = i.saturating_add(1);
        }
        let dstart = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i = i.saturating_add(1);
        }
        if i == dstart {
            return None;
        }
        exp = str_to_number(t.get(sign_at..i).unwrap_or(""));
        if exp.is_nan() {
            return None;
        }
    }
    if i != b.len() {
        return None;
    }
    let value = str_to_number(t);
    value.is_finite().then_some((value, frac_digits, exp))
}

/// `coordGeomMeasure(v)`: the number a LandXML measure token prints, or None.
fn coord_geom_measure(token: Option<&str>) -> Option<f64> {
    coord_geom_parse(token?).map(|(v, _, _)| v)
}

/// `coordGeomStep(token)`: the decimal step of a token (`10 ** (exponent - fraction digits)`), or ∞.
fn coord_geom_step(token: Option<&str>) -> f64 {
    match token.and_then(coord_geom_parse) {
        Some((_, frac, exp)) => pow(10.0, exp - frac as f64),
        None => f64::INFINITY,
    }
}

/// `roundedCoordGeomMeasure(token)`.
fn rounded_measure(token: Option<&str>) -> Option<Cm> {
    let value = coord_geom_measure(token)?;
    let step = coord_geom_step(token);
    let rounding = if step.is_finite() { min(step, 1e-6) / 2.0 } else { 0.0 };
    Some(Cm { value, rounding })
}

/// `writtenCoordGeomMeasure(token, maxStep)`.
fn written_measure(token: Option<&str>, max_step: f64) -> Option<Wm> {
    let value = coord_geom_measure(token)?;
    let step = coord_geom_step(token);
    let rounding = (if step > 0.0 && step <= max_step * (1.0 + ALIGNMENT_FIT_EPSILON) { step } else { min(step, 1e-6) }) / 2.0;
    Some(Wm { value, rounding: rounding + ALIGNMENT_FIT_FLOOR, step })
}

/// The measure function a check uses: `roundedCoordGeomMeasure` (default) or `writtenCoordGeomMeasure(maxStep)`.
#[derive(Clone, Copy)]
enum Measures {
    Rounded,
    Written(f64),
}
impl Measures {
    fn get(self, token: Option<&str>) -> Option<Cm> {
        match self {
            Measures::Rounded => rounded_measure(token),
            Measures::Written(max_step) => written_measure(token, max_step).map(|w| Cm { value: w.value, rounding: w.rounding }),
        }
    }
}

/// `s.split(/[\s,]+/)` (runs of white space and commas).
fn split_sep(s: &str) -> Vec<&str> {
    if s.is_empty() {
        return vec![""];
    }
    let mut out: Vec<&str> = Vec::new();
    let mut seg_start = 0usize;
    let mut it = s.char_indices();
    while let Some((i, c)) = it.next() {
        if cc_civil::js::is_ws(c) || c == ',' {
            out.push(&s[seg_start..i]);
            let mut end = i.saturating_add(c.len_utf8());
            while let Some((j, d)) = it.clone().next() {
                if cc_civil::js::is_ws(d) || d == ',' {
                    end = j.saturating_add(d.len_utf8());
                    it.next();
                } else {
                    break;
                }
            }
            seg_start = end;
        }
    }
    out.push(&s[seg_start..]);
    out
}

/// `coordGeomPointCells(el, tag, measure)`: None when the element has no such child or it is empty.
fn point_cells(el: &El, tag: &str, max_step: f64) -> Option<PtCells> {
    let text = text_of(kid(Some(el), tag));
    if text.is_empty() {
        return None;
    }
    let fields = split_sep(&text);
    Some(PtCells { x: written_measure(fields.get(1).copied(), max_step), y: written_measure(fields.first().copied(), max_step) })
}

/// `printedPoint(el, tag)`: the two numbers of `<tag>` as a point (easting = second, northing = first).
fn printed_point(el: &El, tag: &str) -> Option<P2> {
    let v = crate::landxml::nums(&text_of(kid(Some(el), tag)));
    match (v.first(), v.get(1)) {
        (Some(y), Some(x)) if y.is_finite() && x.is_finite() => Some(P2 { x: *x, y: *y }),
        _ => None,
    }
}

// ---- joins, bounds and declarations -----------------------------------------------------------------------------

/// The set key of a number (`Set` of JS numbers: -0 and 0 are the same).
fn num_bits(v: f64) -> u64 {
    (if v == 0.0 { 0.0 } else { v }).to_bits()
}

/// `coordGeomBound(els)`: the alignment's fit bound in source units.
fn coord_geom_bound(els: &[&El]) -> f64 {
    let mut step = f64::INFINITY;
    let mut points: HashSet<(u64, u64)> = HashSet::new();
    let mut values: HashSet<u64> = HashSet::new();
    for e in els {
        for tag in ["Start", "End"] {
            let text = text_of(kid(Some(e), tag));
            let fields: Vec<&str> = split_sep(&text).into_iter().take(2).collect();
            if fields.len() != 2 || fields.iter().any(|f| coord_geom_measure(Some(f)).is_none()) {
                continue;
            }
            let pair: Vec<f64> = fields.iter().map(|f| str_to_number(f)).collect();
            for (i, field) in fields.iter().enumerate() {
                let quantum = coord_geom_step(Some(field));
                if !(quantum > 0.0 && quantum < 1.0 && quantum <= step) {
                    continue;
                }
                if quantum < step {
                    step = quantum;
                    points.clear();
                    values.clear();
                }
                let p0 = pair.first().copied().unwrap_or(f64::NAN);
                let p1 = pair.get(1).copied().unwrap_or(f64::NAN);
                points.insert((num_bits(p0), num_bits(p1)));
                values.insert(num_bits(pair.get(i).copied().unwrap_or(f64::NAN)));
            }
        }
    }
    if step > 0.01 && (points.len() < 2 || values.len() < 2) {
        return ALIGNMENT_FIT_FLOOR;
    }
    max(ALIGNMENT_FIT_FLOOR, 2.5 * step)
}

/// One printed join: End of the element before, Start of the next.
#[derive(Clone, Default)]
struct Joined {
    start: Option<P2>,
    end: Option<P2>,
}

struct JoinGap {
    n: usize,
    d: f64,
    at: P2,
}

struct JoinResult {
    gap: Option<JoinGap>,
    joined: HashMap<usize, Joined>,
    shared_line_repair: bool,
}

/// `coordGeomJoins(els, printedPoint, bound, maxStep, repairLimit)`: reconcile printed joins within rounding.
fn coord_geom_joins(els: &[&El], bound: f64, max_step: f64, repair_limit: f64) -> JoinResult {
    let mut joined: HashMap<usize, Joined> = HashMap::new();
    let mut shared_line_repair = false;
    let disjoint = |a: Option<Wm>, b: Option<Wm>, delta: f64| -> bool {
        delta.abs() > a.map_or(0.0, |x| x.rounding) + b.map_or(0.0, |x| x.rounding) + ALIGNMENT_FIT_EPSILON
    };
    let shared = |a: Option<Wm>, b: Option<Wm>, delta: f64| -> Option<f64> {
        let (a, b) = (a?, b?);
        // `if (!delta) return a.value;` (!NaN is true in JS too)
        if delta == 0.0 || delta.is_nan() {
            return Some(a.value);
        }
        let (fine, other) = if a.step <= b.step { (a, b) } else { (b, a) };
        // Use the written decimals here. Integer formatting and the arithmetic floor give no extra room to move a join.
        if !(fine.step > 0.0 && other.step <= max_step * (1.0 + ALIGNMENT_FIT_EPSILON))
            || delta.abs() > (a.step + b.step) / 2.0 + ALIGNMENT_FIT_EPSILON
        {
            return None;
        }
        Some(min(other.value + other.step / 2.0, max(other.value - other.step / 2.0, fine.value)))
    };
    for i in 1..els.len() {
        let previous = els.get(i.saturating_sub(1)).copied();
        let next = els.get(i).copied();
        let (Some(previous), Some(next)) = (previous, next) else {
            continue;
        };
        let (Some(end), Some(start)) = (printed_point(previous, "End"), printed_point(next, "Start")) else {
            continue;
        };
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let d = hypot(dx, dy);
        // `if (!d) continue;` (0 or NaN)
        if d == 0.0 || d.is_nan() {
            continue;
        }
        let conflict = |joined: HashMap<usize, Joined>| JoinResult {
            gap: Some(JoinGap { n: i.saturating_add(1), d, at: end }),
            joined,
            shared_line_repair: false,
        };
        let line_join = previous.name == "Line" && next.name == "Line";
        if d > bound && (d > repair_limit || !line_join) {
            return conflict(joined);
        }
        let a = point_cells(previous, "End", max_step);
        let b = point_cells(next, "Start", max_step);
        if disjoint(a.and_then(|c| c.x), b.and_then(|c| c.x), dx) || disjoint(a.and_then(|c| c.y), b.and_then(|c| c.y), dy) {
            return conflict(joined);
        }
        // The general fit also snaps a straight join to one point, even without a coordinate override.
        if line_join {
            shared_line_repair = true;
        }
        if d <= bound {
            continue;
        }
        let x = shared(a.and_then(|c| c.x), b.and_then(|c| c.x), dx);
        let y = shared(a.and_then(|c| c.y), b.and_then(|c| c.y), dy);
        let (Some(x), Some(y)) = (x, y) else {
            return conflict(joined);
        };
        // Reconcile just this interior point. The raw measurements still bound segment lengths and stations.
        let point = P2 { x, y };
        if let Some(prev) = i.checked_sub(1) {
            joined.entry(prev).or_default().end = Some(point);
        }
        joined.entry(i).or_default().start = Some(point);
    }
    JoinResult { gap: None, joined, shared_line_repair }
}

/// `intersectCoordGeomAxis(a, b)`: the overlap of two rounding cells on one axis.
fn intersect_axis(a: Cm, b: Cm) -> Option<Cm> {
    let delta = b.value - a.value;
    let low = max(-a.rounding, delta - b.rounding);
    let high = min(a.rounding, delta + b.rounding);
    if low - high > ALIGNMENT_FIT_EPSILON {
        return None;
    }
    Some(Cm { value: a.value + (low + high) / 2.0, rounding: max(0.0, (high - low) / 2.0) })
}

/// `coordGeomDistanceRange(start, end)`: near and far separations on each axis bound the distance.
fn coord_geom_distance_range(start: Option<&PtCells>, end: Option<&PtCells>) -> Option<[f64; 2]> {
    let (s, e) = (start?, end?);
    let (sx, sy, ex, ey) = (s.x?, s.y?, e.x?, e.y?);
    let axis = |a: Wm, b: Wm| -> [f64; 2] {
        let distance = (a.value - b.value).abs();
        let allowance = a.rounding + b.rounding;
        [max(0.0, distance - allowance), distance + allowance]
    };
    let [near_x, far_x] = axis(sx, ex);
    let [near_y, far_y] = axis(sy, ey);
    Some([hypot(near_x, near_y), hypot(far_x, far_y)])
}

/// `coordGeomTotalReachesEndpoints(length, els, maxStep)`: the total cannot be shorter than the outer chord.
fn coord_geom_total_reaches_endpoints(length: Option<&str>, els: &[&El], max_step: f64) -> bool {
    let Some(total) = written_measure(length, max_step) else {
        return true;
    };
    let start = els.first().and_then(|e| point_cells(e, "Start", max_step));
    let end = els.last().and_then(|e| point_cells(e, "End", max_step));
    let min_chord = coord_geom_distance_range(start.as_ref(), end.as_ref()).map_or(0.0, |r| r[0]);
    total.value + total.rounding + ALIGNMENT_FIT_EPSILON >= min_chord
}

/// `RADIANS_PER_LANDXML_ANGLE` (LandXML `angularUnit` tokens).
fn radians_per_angle(unit: &str) -> Option<f64> {
    Some(match unit {
        "radians" => 1.0,
        "grads" => std::f64::consts::PI / 200.0,
        "decimal degrees" | "decimal dd.mm.ss" => std::f64::consts::PI / 180.0,
        _ => return None,
    })
}

/// `arcSweepRange(token, angularUnit)`: the radians a printed arc `delta` can stand for.
fn arc_sweep_range(token: &str, angular_unit: &str) -> Option<[f64; 2]> {
    let angle = coord_geom_measure(Some(token))?;
    let step = coord_geom_step(Some(token));
    if !step.is_finite() {
        return None;
    }
    let mut magnitude = angle.abs();
    let mut quantum = step;
    if angular_unit == "decimal dd.mm.ss" {
        if magnitude > 360.0 {
            return None;
        }
        let digits_f = min(100.0, max(0.0, -round(log10(step))));
        let digits = usize_of(digits_f).unwrap_or(0);
        let fixed = to_fixed(magnitude, digits);
        let (degrees, fraction) = fixed.split_once('.').unwrap_or((fixed.as_str(), ""));
        let fc: Vec<char> = fraction.chars().collect();
        let seg = |a: usize, b: usize| -> String {
            let end = b.min(fc.len());
            if a >= end { String::new() } else { fc.get(a..end).map(|s| s.iter().collect()).unwrap_or_default() }
        };
        let minutes = str_to_number(&cc_civil::js::pad_start(&seg(0, 2), 2, '0'));
        let seconds = str_to_number(&format!("{}.{}", cc_civil::js::pad_start(&seg(2, 4), 2, '0'), seg(4, usize::MAX)));
        if minutes > 60.0 || seconds > 60.0 {
            return None;
        }
        magnitude = str_to_number(degrees) + minutes / 60.0 + seconds / 3600.0;
        quantum = match digits {
            0 => 1.0,
            1 => 10.0 / 60.0,
            2 => 1.0 / 60.0,
            d => pow(10.0, 4.0 - d as f64) / 3600.0,
        };
    }
    let factor = radians_per_angle(angular_unit)?;
    magnitude *= factor;
    let rounding = quantum * factor / 2.0 + f64::EPSILON * max(1.0, magnitude);
    let low = max(0.0, magnitude - rounding);
    let high = min(2.0 * std::f64::consts::PI, magnitude + rounding);
    if low <= high { Some([low, high]) } else { None }
}

/// What `sourceLengthRange` allows: no constraint (null), a conflict (false), or the [low, high] length.
enum LengthRange {
    Null,
    Conflict,
    Range(f64, f64),
}

/// `sourceLengthRange(el, start, end, measure, angularUnit)`.
fn source_length_range(el: &El, start: &Option<PtCells>, end: &Option<PtCells>, max_step: f64, angular_unit: &str) -> LengthRange {
    if el.name == "Line" {
        return match coord_geom_distance_range(start.as_ref(), end.as_ref()) {
            Some([a, b]) => LengthRange::Range(a, b),
            None => LengthRange::Null,
        };
    }
    let crv = el.attr("crvType");
    if el.name != "Curve" || crv.is_some_and(|c| !trim(c).eq_ignore_ascii_case("arc")) {
        return LengthRange::Null;
    }
    let delta = el.attr("delta");
    let sweep = delta.and_then(|d| arc_sweep_range(d, angular_unit));
    if delta.is_some() && sweep.is_none() {
        return LengthRange::Conflict;
    }
    let r = written_measure(el.attr("radius"), max_step);
    if let Some(r) = r
        && r.value > 0.0
    {
        return match sweep {
            Some([s0, s1]) => LengthRange::Range(max(0.0, r.value - r.rounding) * s0, (r.value + r.rounding) * s1),
            None => LengthRange::Null,
        };
    }
    // An omitted radius (or the reader's zero sentinel) must fit both endpoint-to-center distances.
    let center = point_cells(el, "Center", max_step);
    let start_radius = coord_geom_distance_range(start.as_ref(), center.as_ref());
    let end_radius = coord_geom_distance_range(end.as_ref(), center.as_ref());
    let (Some(sr), Some(er)) = (start_radius, end_radius) else {
        return LengthRange::Null;
    };
    let low = max(sr[0], er[0]);
    let high = min(sr[1], er[1]);
    if low - high > ALIGNMENT_FIT_EPSILON {
        return LengthRange::Conflict;
    }
    match sweep {
        Some([s0, s1]) => LengthRange::Range(min(low, high) * s0, high * s1),
        None => LengthRange::Null,
    }
}

/// `coordGeomDeclarationsAgree(attrs, els, maxStep, angularUnit)`: stations, lengths and geometry can hold at once.
fn coord_geom_declarations_agree(
    sta_start: Option<&str>,
    total_length: Option<&str>,
    els: &[&El],
    max_step: f64,
    angular_unit: &str,
) -> bool {
    let origin = written_measure(sta_start, max_step);
    let mut start_min = origin.map_or(f64::NEG_INFINITY, |o| o.value - o.rounding);
    let mut start_max = origin.map_or(f64::INFINITY, |o| o.value + o.rounding);
    let mut station_min = start_min;
    let mut station_max = start_max;
    let mut length_min = 0.0f64;
    let mut length_max = 0.0f64;
    let mut start = els.first().and_then(|e| point_cells(e, "Start", max_step));
    for (i, el) in els.iter().enumerate() {
        let station = written_measure(el.attr("staStart"), max_step);
        if let Some(st) = station {
            let low = st.value - st.rounding;
            let high = st.value + st.rounding;
            station_min = max(station_min, low);
            station_max = min(station_max, high);
            start_min = max(start_min, low - length_max);
            start_max = min(start_max, high - length_min);
            if station_min - station_max > ALIGNMENT_FIT_EPSILON || start_min - start_max > ALIGNMENT_FIT_EPSILON {
                return false;
            }
        }
        let length = written_measure(el.attr("length"), max_step);
        let mut end = point_cells(el, "End", max_step);
        let mut next = els.get(i.saturating_add(1)).and_then(|e| point_cells(e, "Start", max_step));
        // Both segments must use the same position at their join, even when the printed values coincide.
        if let (Some(e), Some(n)) = (&end, &next)
            && let (Some(ex), Some(ey), Some(nx), Some(ny)) = (e.x, e.y, n.x, n.y)
        {
            let (Some(x), Some(y)) = (intersect_axis(ex.into(), nx.into()), intersect_axis(ey.into(), ny.into())) else {
                return false;
            };
            let cell = |m: Cm| Wm { value: m.value, rounding: m.rounding, step: 0.0 };
            let cells = Some(PtCells { x: Some(cell(x)), y: Some(cell(y)) });
            end = cells;
            next = cells;
        }
        let geometry = source_length_range(el, &start, &end, max_step, angular_unit);
        start = next;
        let (geo_low, geo_high) = match geometry {
            LengthRange::Conflict => return false,
            LengthRange::Null => (0.0, f64::INFINITY),
            LengthRange::Range(a, b) => (a, b),
        };
        let low = max(length.map_or(0.0, |l| l.value - l.rounding), geo_low);
        let high = min(length.map_or(f64::INFINITY, |l| l.value + l.rounding), geo_high);
        if low - high > ALIGNMENT_FIT_EPSILON {
            return false;
        }
        length_min += low;
        length_max += high;
        station_min += low;
        station_max += high;
    }
    let Some(total) = written_measure(total_length, max_step) else {
        return true;
    };
    total.value + total.rounding + ALIGNMENT_FIT_EPSILON >= max(length_min, station_min - start_max)
        && total.value - total.rounding - ALIGNMENT_FIT_EPSILON <= min(length_max, station_max - start_min)
}

/// `badCoordGeomMeasure({ name, attrs })`: a supplied measurement that is malformed is a conflict.
pub(crate) fn bad_coord_geom_measure(el: &El) -> bool {
    let bad_radius = |v: Option<&str>| -> bool {
        v.is_some_and(|s| {
            !(coord_geom_measure(Some(s)).is_some_and(|x| x >= 0.0)) && !(el.name == "Spiral" && trim(s).eq_ignore_ascii_case("inf"))
        })
    };
    (el.attr("staStart").is_some() && coord_geom_measure(el.attr("staStart")).is_none())
        || (el.attr("length").is_some() && !coord_geom_measure(el.attr("length")).is_some_and(|x| x >= 0.0))
        || (el.name == "Curve" && bad_radius(el.attr("radius")))
        || (el.name == "Spiral" && (bad_radius(el.attr("radiusStart")) || bad_radius(el.attr("radiusEnd"))))
}

/// `SPI_READ`: the `spiType` values `alignment.js`'s transitions have.
pub(crate) fn spi_type_known(spi_type: Option<&str>) -> bool {
    let t = spi_type.unwrap_or("clothoid").to_ascii_lowercase();
    matches!(t.as_str(), "clothoid" | "cubicparabola" | "bloss" | "biquadratic" | "cosine" | "sinusoid")
}

/// `standaloneCurveIndex(els, pt)`: a lone arc, optically flanked by straight lines whose printed length is zero.
fn standalone_curve_index(els: &[&El], pt: &dyn Fn(usize, &str) -> Option<P2>) -> i32 {
    let Some(first) = els.first() else {
        return -1;
    };
    let i = if first.name == "Curve" { 0usize } else { 1usize };
    let Some(cv) = els.get(i) else {
        return -1;
    };
    if cv.name != "Curve" || els.len() > i.saturating_add(2) {
        return -1;
    }
    let rounding_line = |line_idx: usize, outer: &str, join: &str, arc_join: &str| -> bool {
        let Some(line) = els.get(line_idx) else {
            return false;
        };
        let Some(length) = rounded_measure(line.attr("length")) else {
            return false;
        };
        if line.name != "Line" || length.value > ALIGNMENT_FIT_FLOOR {
            return false;
        }
        let (Some(a), Some(b), Some(c)) = (pt(line_idx, outer), pt(line_idx, join), pt(i, arc_join)) else {
            return false;
        };
        if b.x != c.x || b.y != c.y {
            return false;
        }
        let span = hypot(a.x - b.x, a.y - b.y);
        span <= ALIGNMENT_FIT_FLOOR && (length.value == 0.0 || (length.value - span).abs() <= length.rounding + ALIGNMENT_FIT_EPSILON)
    };
    if i == 1 && !rounding_line(0, "Start", "End", "Start") {
        return -1;
    }
    if els.get(i.saturating_add(1)).is_some() && !rounding_line(i.saturating_add(1), "End", "Start", "End") {
        return -1;
    }
    i32::try_from(i).unwrap_or(i32::MAX)
}

// ---- the residual -----------------------------------------------------------------------------------------------

/// The reading context the residual and the fits share.
struct FitCtx<'a> {
    els: &'a [&'a El],
    pt: &'a dyn Fn(usize, &str) -> Option<P2>,
    declared: Option<&'a str>,
    bound: f64,
    standalone: i32,
}

fn built_kind(e: &Element) -> &'static str {
    match e {
        Element::Line { .. } => "line",
        Element::Arc(_) => "arc",
        Element::Spiral(_) => "spiral",
    }
}
fn built_ccw(e: &Element) -> bool {
    match e {
        Element::Arc(a) => a.ccw,
        Element::Spiral(s) => s.ccw,
        Element::Line { .. } => false,
    }
}
fn built_c(e: &Element) -> Option<P2> {
    match e {
        Element::Arc(a) => Some(a.c),
        Element::Line { .. } | Element::Spiral(_) => None,
    }
}
fn built_pi(e: &Element) -> Option<P2> {
    match e {
        Element::Arc(a) => Some(a.pi),
        Element::Line { .. } | Element::Spiral(_) => None,
    }
}
fn built_r(e: &Element) -> Option<f64> {
    match e {
        Element::Arc(a) => Some(a.r),
        Element::Spiral(s) => Some(s.r),
        Element::Line { .. } => None,
    }
}
fn built_dir_in(e: &Element) -> f64 {
    match e {
        Element::Arc(a) => a.dir_in,
        Element::Spiral(s) => s.dir_in,
        Element::Line { dir, .. } => *dir,
    }
}
fn built_dir_out(e: &Element) -> f64 {
    match e {
        Element::Arc(a) => a.dir_out,
        Element::Spiral(s) => s.dir1,
        Element::Line { dir, .. } => *dir,
    }
}

/// `COORD_GEOM_KINDS` for the elements this slice reads.
fn coord_geom_kind(name: &str) -> Option<&'static str> {
    match name {
        "Line" => Some("line"),
        "Curve" => Some("arc"),
        "Spiral" => Some("spiral"),
        _ => None,
    }
}

/// `SPI_READ`: a LandXML `spiType` (lower-cased) to the alignment.js transition kind; plain `clothoid` for anything else.
fn spi_read_kind(spi_type: Option<&str>) -> &'static str {
    match trim(spi_type.unwrap_or("clothoid")).to_lowercase().as_str() {
        "cubicparabola" => "cubic",
        "bloss" => "bloss",
        "biquadratic" => "helmert",
        "cosine" => "sinehalf",
        "sinusoid" => "sine",
        _ => "clothoid",
    }
}

/// `SPI_TYPES`: an alignment.js transition kind to the LandXML `spiType` the writer prints.
pub(crate) fn spi_type_of(kind: &str) -> &'static str {
    match kind {
        "cubic" => "cubicParabola",
        "bloss" => "bloss",
        "helmert" => "biquadratic",
        "sinehalf" => "cosine",
        "sine" => "sinusoid",
        _ => "clothoid",
    }
}

fn push_opt(observations: &mut Option<&mut Vec<f64>>, v: f64) {
    if let Some(obs) = observations.as_deref_mut() {
        obs.push(v);
    }
}

/// The residual of one built alignment against the printed cells, optionally recording the observations the
/// linearized fits work on (`coordGeomResidual`).
fn coord_geom_residual(ctx: &FitCtx, geo: &Alignment, measures: Measures, mut observations: Option<&mut Vec<f64>>) -> f64 {
    if !geo.ok() || !geo.end.is_finite() {
        return f64::INFINITY;
    }
    let distance = |a: Option<P2>, b: Option<P2>, obs: &mut Option<&mut Vec<f64>>| -> f64 {
        let (Some(a), Some(b)) = (a, b) else {
            return 0.0;
        };
        let dx = a.x - b.x;
        let dy = a.y - b.y;
        push_opt(obs, dx);
        push_opt(obs, dy);
        hypot(dx, dy)
    };
    let tangent_distance = |p: P2, at: P2, heading: f64, obs: &mut Option<&mut Vec<f64>>| -> f64 {
        let d = (p.x - at.x) * heading.jsin() - (p.y - at.y) * heading.jcos();
        push_opt(obs, d);
        d.abs()
    };
    let measured = |m: Option<Cm>, actual: f64, obs: &mut Option<&mut Vec<f64>>| -> f64 {
        let Some(m) = m else {
            return 0.0;
        };
        let d = m.value - actual;
        push_opt(obs, d);
        max(0.0, d.abs() - m.rounding)
    };
    let small_tangent =
        |built: &Element, supplied: &El| -> bool { built_kind(built) == "line" && supplied.name != "Line" && built.len() <= ctx.bound };
    let built_elements = &geo.elements;
    let checked: Vec<usize> = if ctx.standalone >= 0 {
        usize_of(f64::from(ctx.standalone)).map(|i| vec![i]).unwrap_or_default()
    } else {
        (0..ctx.els.len()).collect()
    };
    let (Some(&checked_first), Some(&checked_last)) = (checked.first(), checked.last()) else {
        return f64::INFINITY;
    };
    let first = usize::from(
        built_elements.len() > checked.len()
            && ctx.els.get(checked_first).is_some_and(|e| built_elements.first().is_some_and(|b| small_tangent(b, e))),
    );
    let last_tail = built_elements.len().saturating_sub(first) > checked.len()
        && ctx.els.get(checked_last).is_some_and(|e| built_elements.last().is_some_and(|b| small_tangent(b, e)));
    let last = built_elements.len().saturating_sub(usize::from(last_tail));
    if last.checked_sub(first) != Some(checked.len()) {
        return f64::INFINITY;
    }
    let mut residual = measured(measures.get(ctx.declared), geo.length, &mut observations);
    // A lone arc's microscopic source lines can disappear in the model, but still constrain the endpoints and stationing.
    if ctx.standalone == 1
        && let Some(e0) = ctx.els.first()
        && let Some(b0) = built_elements.first()
    {
        residual = max_of([
            residual,
            distance((ctx.pt)(0, "Start"), Some(b0.p0()), &mut observations),
            measured(measures.get(e0.attr("staStart")), geo.start, &mut observations),
        ]);
    }
    if ctx.standalone >= 0
        && usize_of(f64::from(ctx.standalone)).is_some_and(|s| s.saturating_add(1) < ctx.els.len())
        && let Some(end_idx) = ctx.els.len().checked_sub(1)
        && let Some(e) = ctx.els.get(end_idx)
        && let Some(b) = built_elements.last()
    {
        residual = max_of([
            residual,
            distance((ctx.pt)(end_idx, "End"), Some(b.p1()), &mut observations),
            measured(measures.get(e.attr("staStart")), geo.end, &mut observations),
        ]);
    }
    let mut prior_end: Option<P2> = None;
    let mut next_station: Option<Cm> = Some(Cm { value: geo.start, rounding: 0.0 });
    for (ci, &e_idx) in checked.iter().enumerate() {
        let Some(e) = ctx.els.get(e_idx) else {
            return f64::INFINITY;
        };
        let Some(built) = built_elements.get(ci.saturating_add(first)) else {
            return f64::INFINITY;
        };
        let start = (ctx.pt)(e_idx, "Start");
        let end = (ctx.pt)(e_idx, "End");
        if coord_geom_kind(&e.name) != Some(built_kind(built)) {
            return f64::INFINITY;
        }
        if built_kind(built) != "line"
            && let Some(rot) = e.attr("rot")
        {
            let rot = trim(rot).to_lowercase();
            if (rot == "cw" && built_ccw(built)) || (rot == "ccw" && !built_ccw(built)) {
                return f64::INFINITY;
            }
        }
        if built_kind(built) == "arc" {
            residual = max(residual, distance((ctx.pt)(e_idx, "Center"), built_c(built), &mut observations));
            if let Some(pi) = (ctx.pt)(e_idx, "PI") {
                residual = max_of([
                    residual,
                    tangent_distance(pi, built.p0(), built_dir_in(built), &mut observations),
                    tangent_distance(pi, built.p1(), built_dir_out(built), &mut observations),
                ]);
            }
        }
        if let Element::Spiral(sp) = built {
            let radius = measures.get(e.attr(if sp.io == "in" { "radiusEnd" } else { "radiusStart" }));
            residual = max(residual, measured(radius, sp.r, &mut observations));
        }
        residual = max_of([
            residual,
            distance(start, Some(built.p0()), &mut observations),
            distance(end, Some(built.p1()), &mut observations),
            distance(prior_end, start, &mut observations),
        ]);
        let station = measures.get(e.attr("staStart")).or(next_station);
        let length = measures.get(e.attr("length"));
        residual = max_of([residual, measured(station, built.sta(), &mut observations), measured(length, built.len(), &mut observations)]);
        next_station = match (station, length) {
            (Some(s), Some(l)) => Some(Cm { value: s.value + l.value, rounding: s.rounding + l.rounding }),
            _ => None,
        };
        // Where the next element carries a station, it is compared directly. Otherwise the sum gives a station interval.
        let next_has_station =
            checked.get(ci.saturating_add(1)).and_then(|&j| ctx.els.get(j)).is_some_and(|n| n.attr("staStart").is_some());
        if !next_has_station {
            residual = max(residual, measured(next_station, built.sta() + built.len(), &mut observations));
        }
        prior_end = end;
    }
    residual
}

// ---- the fits ---------------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Fit {
    pis: Vec<FitPi>,
    geo: Alignment,
    residual: f64,
    observations: Vec<f64>,
}

fn to_pi(p: &FitPi) -> Pi {
    Pi { x: p.x, y: p.y, r: p.r, ls1: p.ls1, ls2: p.ls2, tr: p.tr, ..Default::default() }
}
fn build_fit(pis: &[FitPi], start: f64) -> Alignment {
    let cs: Vec<Pi> = pis.iter().map(to_pi).collect();
    build_alignment(&cs, start)
}

/// `solveCoordGeomFit(system)`: Gauss-Jordan with partial pivoting, in place.
fn solve_coord_geom_fit(system: &mut [Vec<f64>]) -> bool {
    let n = system.len();
    for i in 0..n {
        let mut pivot = i;
        for j in i.saturating_add(1)..n {
            let a = system.get(j).and_then(|r| r.get(i)).copied().unwrap_or(f64::NAN);
            let b = system.get(pivot).and_then(|r| r.get(i)).copied().unwrap_or(f64::NAN);
            if a.abs() > b.abs() {
                pivot = j;
            }
        }
        if pivot != i {
            system.swap(i, pivot);
        }
        let scale = system.get(i).and_then(|r| r.get(i)).copied().unwrap_or(f64::NAN);
        if !(scale.abs() > 1e-12) {
            return false;
        }
        if let Some(row) = system.get_mut(i) {
            let row_len = row.len();
            for k in i..row_len {
                if let Some(v) = row.get_mut(k) {
                    *v /= scale;
                }
            }
        }
        let row = system.get(i).cloned().unwrap_or_default();
        for j in 0..n {
            if j == i {
                continue;
            }
            let factor = system.get(j).and_then(|r| r.get(i)).copied().unwrap_or(f64::NAN);
            if let Some(target) = system.get_mut(j) {
                let tlen = target.len();
                for k in i..tlen {
                    let rk = row.get(k).copied().unwrap_or(f64::NAN);
                    if let Some(t) = target.get_mut(k) {
                        *t -= factor * rk;
                    }
                }
            }
        }
    }
    true
}

/// `refineCoordGeom(pis, alternatives, assess, bound, searchScale)`: linearize around the nearest fit, moving only
/// the interior curve PIs at the scale of coordinate rounding.
fn refine_coord_geom(
    pis: &[FitPi],
    alternatives: &BTreeMap<usize, Vec<Option<FitPi>>>,
    assess: &dyn Fn(&[FitPi]) -> Fit,
    bound: f64,
    search_scale: f64,
) -> Fit {
    let pick = |kind: usize| -> Vec<FitPi> {
        pis.iter().enumerate().map(|(i, p)| alternatives.get(&i).and_then(|fits| fits.get(kind)).and_then(|o| *o).unwrap_or(*p)).collect()
    };
    let mut best = assess(pis);
    for kind in 0..3usize {
        let trial = pick(kind);
        let fit = assess(&trial);
        if fit.residual < best.residual {
            best = fit;
        }
    }
    if !(best.residual <= 24.0 * search_scale) {
        return best;
    }
    let step = 1e-4; // Sample the derivative above coordinate arithmetic noise.
    let seed = best.pis.clone();
    let mut variables: Vec<(usize, u8)> = Vec::new();
    for &i in alternatives.keys() {
        variables.push((i, 0));
        variables.push((i, 1));
    }
    for power in [0usize, 4, 8] {
        if best.residual <= bound {
            break;
        }
        let cur_pis = best.pis.clone();
        let observations = best.observations.clone();
        let cur_residual = best.residual;
        let dot = |a: &[f64], b: &[f64], weights: &[f64]| -> f64 {
            let mut sum = 0.0f64;
            for (i, v) in a.iter().enumerate() {
                let bv = b.get(i).copied().unwrap_or(f64::NAN);
                let w = weights.get(i).copied().unwrap_or(f64::NAN);
                sum += v * bv * w;
            }
            sum
        };
        let mut derivatives: Vec<Vec<f64>> = Vec::new();
        for &(i, axis) in &variables {
            let mut trial = cur_pis.clone();
            if let Some(p) = trial.get_mut(i) {
                if axis == 0 {
                    p.x = cur_pis.get(i).map_or(f64::NAN, |p| p.x) + step;
                } else {
                    p.y = cur_pis.get(i).map_or(f64::NAN, |p| p.y) + step;
                }
            }
            let obs_new = assess(&trial).observations;
            let col: Vec<f64> =
                obs_new.iter().enumerate().map(|(j, v)| (v - observations.get(j).copied().unwrap_or(f64::NAN)) / step).collect();
            derivatives.push(col);
        }
        if derivatives.iter().any(|col| col.len() != observations.len()) {
            break;
        }
        let weights: Vec<f64> = observations.iter().map(|v| max(0.01, pow(v.abs() / (cur_residual + 0.000_000_5), power as f64))).collect();
        let mut system: Vec<Vec<f64>> = Vec::new();
        for (i, col) in derivatives.iter().enumerate() {
            let mut row: Vec<f64> = Vec::new();
            for other in &derivatives {
                row.push(dot(col, other, &weights));
            }
            for j in 0..derivatives.len() {
                row.push(if i == j { 1.0 } else { 0.0 });
            }
            row.push(-dot(col, &observations, &weights));
            system.push(row);
        }
        if !solve_coord_geom_fit(&mut system) {
            return best;
        }
        for fraction in [1.0, 0.5, 0.25] {
            let mut trial = cur_pis.clone();
            for (j, &(i, axis)) in variables.iter().enumerate() {
                let rhs = system.get(j).and_then(|r| r.last()).copied().unwrap_or(f64::NAN);
                if let Some(p) = trial.get_mut(i) {
                    if axis == 0 {
                        p.x += fraction * rhs;
                    } else {
                        p.y += fraction * rhs;
                    }
                }
            }
            let too_far = trial.iter().enumerate().any(|(i, p)| {
                let s = seed.get(i).copied().unwrap_or_default();
                hypot(p.x - s.x, p.y - s.y) > 32.0 * search_scale
            });
            if too_far {
                continue;
            }
            let fit = assess(&trial);
            if fit.residual < best.residual {
                best = fit;
            }
        }
    }
    best
}

/// What `assessSource` measures: the normalized field errors (None when the model cannot be built at all).
#[derive(Clone)]
struct SourceFit {
    score: f64,
    deltas: Option<Vec<f64>>,
    offsets: Vec<f64>,
}
impl SourceFit {
    fn bad(offsets: &[f64]) -> SourceFit {
        SourceFit { score: f64::INFINITY, deltas: None, offsets: offsets.to_vec() }
    }
}

/// One source element of `fitRoundedCoordGeom`, in coordinates relative to the anchor.
struct SourceEl {
    kind: Option<&'static str>,
    rot: Option<String>,
    start: Option<PtCells>,
    end: Option<PtCells>,
    center: Option<PtCells>,
    pi: Option<PtCells>,
    length: Option<Wm>,
    station: Option<Wm>,
    radii: Vec<Wm>,
}

/// The variables a fit may move: a PI's x, y, r or transition length (ls1 / ls2).
#[derive(Clone, Copy, PartialEq, Eq)]
enum VarKey {
    X,
    Y,
    R,
    Ls1,
    Ls2,
}

/// `fitRoundedCoordGeom`: find a single model that fits the independently printed positions and dimensions.
struct FitInput<'a> {
    pis: &'a [FitPi],
    start: f64,
    alternatives: &'a BTreeMap<usize, Vec<Option<FitPi>>>,
    pt: &'a dyn Fn(usize, &str) -> Option<P2>,
    bound: f64,
    standalone: i32,
    line_join_pis: Option<&'a [(usize, usize)]>,
    max_step: f64,
    physical_limit: f64,
}

/// `refineSourceCells(assess, best)`: linearize the normalized field errors and project onto the most violated
/// rounding-cell constraint.
fn refine_source_cells(assess: &dyn Fn(&[f64]) -> SourceFit, mut best: SourceFit) -> SourceFit {
    if !best.score.is_finite() || best.offsets.is_empty() {
        return best;
    }
    let dot = |a: &[f64], b: &[f64]| -> f64 {
        let mut sum = 0.0f64;
        for (i, v) in a.iter().enumerate() {
            sum += v * b.get(i).copied().unwrap_or(f64::NAN);
        }
        sum
    };
    let step = 1e-4;
    for pass in 0..4usize {
        if !(best.score > 1.0) {
            break;
        }
        let offsets = best.offsets.clone();
        let deltas = best.deltas.clone().unwrap_or_default();
        let mut columns: Vec<Vec<f64>> = Vec::new();
        for i in 0..offsets.len() {
            let mut plus = offsets.clone();
            let mut minus = offsets.clone();
            if let Some(v) = plus.get_mut(i) {
                *v += step;
            }
            if let Some(v) = minus.get_mut(i) {
                *v -= step;
            }
            let a = assess(&plus).deltas;
            let b = assess(&minus).deltas;
            match (a, b) {
                (Some(a), Some(b)) => {
                    columns.push(a.iter().enumerate().map(|(j, v)| (v - b.get(j).copied().unwrap_or(f64::NAN)) / (2.0 * step)).collect())
                }
                _ => columns.push(Vec::new()),
            }
        }
        if columns.iter().any(|col| col.len() != deltas.len() || col.iter().any(|v| !v.is_finite())) {
            break;
        }
        let size = columns.len();
        let mut system: Vec<Vec<f64>> = Vec::new();
        for (i, col) in columns.iter().enumerate() {
            let mut row: Vec<f64> = Vec::new();
            for other in &columns {
                row.push(dot(col, other));
            }
            for j in 0..size {
                row.push(if i == j { 1.0 } else { 0.0 });
            }
            row.push(-dot(col, &deltas));
            system.push(row);
        }
        if !solve_coord_geom_fit(&mut system) {
            break;
        }
        if pass == 0 {
            for fraction in [1.0, 0.5, 0.25, 0.125] {
                let trial_offsets: Vec<f64> = offsets
                    .iter()
                    .enumerate()
                    .map(|(i, v)| v + fraction * system.get(i).and_then(|r| r.last()).copied().unwrap_or(f64::NAN))
                    .collect();
                let trial = assess(&trial_offsets);
                if trial.score < best.score {
                    best = trial;
                }
            }
            continue;
        }
        // Scale projection directions with the least-squares metric so that constraints on near-parallel tangents
        // and radii can make progress together.
        let inverse: Vec<Vec<f64>> = system
            .iter()
            .map(|row| {
                let end = size.saturating_mul(2).min(row.len());
                if size <= end { row.get(size..end).map(<[f64]>::to_vec).unwrap_or_default() } else { Vec::new() }
            })
            .collect();
        let rows: Vec<Vec<f64>> =
            (0..deltas.len()).map(|i| columns.iter().map(|col| col.get(i).copied().unwrap_or(f64::NAN)).collect()).collect();
        let directions: Vec<Option<Vec<f64>>> = rows
            .iter()
            .map(|row| {
                let vector: Vec<f64> = inverse.iter().map(|col| dot(col, row)).collect();
                let scale = dot(row, &vector);
                (scale > 0.0).then(|| vector.iter().map(|v| v / scale).collect())
            })
            .collect();
        let mut change: Vec<f64> = vec![0.0; offsets.len()];
        let mut linear: Vec<f64> = deltas.clone();
        for _sweep in 0..450usize {
            let mut index = 0usize;
            for (i, v) in linear.iter().enumerate() {
                let worst = linear.get(index).copied().unwrap_or(f64::NAN);
                if v.abs() > worst.abs() {
                    index = i;
                }
            }
            let error = linear.get(index).copied().unwrap_or(f64::NAN);
            let direction = directions.get(index).and_then(|d| d.as_ref());
            if error.abs() <= 0.997 || direction.is_none() {
                break;
            }
            if let Some(direction) = direction {
                // Over-relax the projection to converge on shallow curves, then check the real model.
                let amount = 1.6 * (sign(error) * 0.996 - error);
                for (i, v) in direction.iter().enumerate() {
                    if let Some(c) = change.get_mut(i) {
                        *c += amount * v;
                    }
                }
                for (i, row) in rows.iter().enumerate() {
                    if let Some(l) = linear.get_mut(i) {
                        *l += amount * dot(row, direction);
                    }
                }
            }
        }
        let trial_offsets: Vec<f64> = offsets.iter().enumerate().map(|(i, v)| v + change.get(i).copied().unwrap_or(f64::NAN)).collect();
        let trial = assess(&trial_offsets);
        if !(trial.score < best.score) {
            break;
        }
        best = trial;
    }
    best
}

fn fit_rounded_coord_geom(
    els: &[&El],
    sta_start: Option<&str>,
    total_length: Option<&str>,
    input: &FitInput,
) -> Option<(Vec<FitPi>, Alignment)> {
    let max_step = input.max_step;
    let measure = |token: Option<&str>| written_measure(token, max_step);
    let shared_line_repair = input.line_join_pis.is_some();
    let anchor = *input.pis.first()?;
    let local_pis: Vec<FitPi> = input.pis.iter().map(|p| FitPi { x: p.x - anchor.x, y: p.y - anchor.y, ..*p }).collect();
    let point = |el: &El, tag: &str| -> Option<PtCells> {
        let position = point_cells(el, tag, max_step)?;
        let adjust = |c: Option<Wm>| {
            c.map(|mut w| {
                w.value -= anchor.x;
                w
            })
        };
        let adjust_y = |c: Option<Wm>| {
            c.map(|mut w| {
                w.value -= anchor.y;
                w
            })
        };
        Some(PtCells { x: adjust(position.x), y: adjust_y(position.y) })
    };
    let source: Vec<SourceEl> = els
        .iter()
        .map(|el| SourceEl {
            kind: coord_geom_kind(&el.name),
            rot: el.attr("rot").map(|r| trim(r).to_lowercase()),
            start: point(el, "Start"),
            end: point(el, "End"),
            center: point(el, "Center"),
            pi: point(el, "PI"),
            length: measure(el.attr("length")),
            station: measure(el.attr("staStart")),
            radii: [el.attr("radius"), el.attr("radiusStart"), el.attr("radiusEnd")]
                .into_iter()
                .filter_map(measure)
                .filter(|m| m.value > 0.0)
                .collect(),
        })
        .collect();
    let bad_point = |p: &Option<PtCells>| p.as_ref().is_some_and(|c| c.x.is_none() || c.y.is_none());
    if source.iter().any(|e| e.start.is_none() || e.end.is_none() || [&e.start, &e.end, &e.center, &e.pi].into_iter().any(bad_point)) {
        return None;
    }
    let origin = measure(sta_start);
    let total = measure(total_length);
    let mut shifts: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
    for &(pi_index, source_index) in input.line_join_pis.unwrap_or(&[]) {
        let a = source.get(source_index).and_then(|s| s.end.as_ref())?;
        let b = source.get(source_index.saturating_add(1)).and_then(|s| s.start.as_ref())?;
        let (ax, ay, bx, by) = (a.x?, a.y?, b.x?, b.y?);
        if ax.value == bx.value && ay.value == by.value {
            continue;
        }
        let x = intersect_axis(ax.into(), bx.into());
        let y = intersect_axis(ay.into(), by.into());
        if let (Some(x), Some(y)) = (x, y) {
            let lp = local_pis.get(pi_index).copied().unwrap_or_default();
            shifts.insert(pi_index, (x.value - lp.x, y.value - lp.y));
        }
    }
    let mut variables: Vec<(usize, VarKey)> = Vec::new();
    if shared_line_repair {
        for &i in shifts.keys() {
            variables.push((i, VarKey::X));
            variables.push((i, VarKey::Y));
        }
    } else {
        for &i in input.alternatives.keys() {
            variables.push((i, VarKey::X));
            variables.push((i, VarKey::Y));
            if input.pis.get(i).is_some_and(|p| p.r > 0.0) {
                variables.push((i, VarKey::R));
            }
            if input.pis.get(i).is_some_and(|p| p.ls1 > 0.0) {
                variables.push((i, VarKey::Ls1));
            }
            if input.pis.get(i).is_some_and(|p| p.ls2 > 0.0) {
                variables.push((i, VarKey::Ls2));
            }
        }
    }
    // A repaired pair may need to move its common point for the proof. For longer or mixed alignments, check the
    // original reconstruction and the shared cell centers directly.
    let search_join = shared_line_repair && els.len() == 2;
    let last = input.pis.len().saturating_sub(1);
    variables.push((0, VarKey::X));
    variables.push((0, VarKey::Y));
    variables.push((last, VarKey::X));
    variables.push((last, VarKey::Y));
    let station_index = variables.len();
    let build = |offsets: &[f64]| -> (Vec<FitPi>, Alignment) {
        let mut trial = local_pis.clone();
        for (k, &(i, key)) in variables.iter().enumerate() {
            let off = offsets.get(k).copied().unwrap_or(f64::NAN);
            if let Some(p) = trial.get_mut(i) {
                match key {
                    VarKey::X => p.x += off,
                    VarKey::Y => p.y += off,
                    VarKey::R => p.r += off,
                    VarKey::Ls1 => p.ls1 += off,
                    VarKey::Ls2 => p.ls2 += off,
                }
            }
        }
        let station = input.start + offsets.get(station_index).copied().unwrap_or(0.0);
        let geo = build_fit(&trial, station);
        (trial, geo)
    };
    let record = |deltas: &mut Vec<f64>, m: Option<Wm>, v: f64| {
        if let Some(m) = m {
            deltas.push((v - m.value) / m.rounding);
        }
    };
    let xy = |deltas: &mut Vec<f64>, p: &Option<PtCells>, q: Option<P2>| {
        if let Some(p) = p {
            record(deltas, p.x, q.map_or(f64::NAN, |q| q.x));
            record(deltas, p.y, q.map_or(f64::NAN, |q| q.y));
        }
    };
    let assess_source = |offsets: &[f64]| -> SourceFit {
        let (_trial, geo) = build(offsets);
        if !geo.ok() || !geo.end.is_finite() || geo.elements.len() != source.len() {
            return SourceFit::bad(offsets);
        }
        let mut deltas: Vec<f64> = Vec::new();
        record(&mut deltas, origin, geo.start);
        record(&mut deltas, total, geo.length);
        for (i, e) in source.iter().enumerate() {
            let Some(g) = geo.elements.get(i) else {
                return SourceFit::bad(offsets);
            };
            let kind_ok = e.kind == Some(built_kind(g));
            let rot_ok = built_kind(g) == "line"
                || match &e.rot {
                    Some(rot) if !rot.is_empty() => *rot == if built_ccw(g) { "ccw" } else { "cw" },
                    _ => true,
                };
            if !kind_ok || !rot_ok {
                return SourceFit::bad(offsets);
            }
            xy(&mut deltas, &e.start, Some(g.p0()));
            xy(&mut deltas, &e.end, Some(g.p1()));
            xy(&mut deltas, &e.center, built_c(g));
            xy(&mut deltas, &e.pi, built_pi(g));
            record(&mut deltas, e.station, g.sta());
            record(&mut deltas, e.length, g.len());
            for radius in &e.radii {
                record(&mut deltas, Some(*radius), built_r(g).unwrap_or(f64::NAN));
            }
        }
        let mut score = 0.0f64;
        for d in &deltas {
            score = max(score, d.abs());
        }
        SourceFit { score: if score.is_finite() { score } else { f64::INFINITY }, deltas: Some(deltas), offsets: offsets.to_vec() }
    };
    let assess_seed = |mut offsets: Vec<f64>| -> SourceFit {
        if origin.is_some() {
            offsets.push(0.0);
        }
        assess_source(&offsets)
    };
    let kinds: &[i32] = if shared_line_repair { &[-1] } else { &[-1, 0, 1, 2] };
    let mut seeds: Vec<SourceFit> = Vec::new();
    for &kind in kinds {
        let offsets: Vec<f64> = variables
            .iter()
            .map(|&(i, key)| {
                let guide = if matches!(key, VarKey::X | VarKey::Y) && kind >= 0 {
                    input.alternatives.get(&i).and_then(|fits| fits.get(kind as usize)).and_then(|o| *o)
                } else {
                    None
                };
                match guide {
                    Some(g) => {
                        let gv = match key {
                            VarKey::X => g.x,
                            VarKey::Y => g.y,
                            VarKey::R => g.r,
                            VarKey::Ls1 => g.ls1,
                            VarKey::Ls2 => g.ls2,
                        };
                        let pv = input.pis.get(i).copied().unwrap_or_default();
                        let pv = match key {
                            VarKey::X => pv.x,
                            VarKey::Y => pv.y,
                            VarKey::R => pv.r,
                            VarKey::Ls1 => pv.ls1,
                            VarKey::Ls2 => pv.ls2,
                        };
                        gv - pv
                    }
                    None => 0.0,
                }
            })
            .collect();
        seeds.push(assess_seed(offsets));
    }
    if !shifts.is_empty() {
        let offsets: Vec<f64> = variables
            .iter()
            .map(|&(i, key)| {
                shifts.get(&i).map_or(0.0, |&(x, y)| match key {
                    VarKey::X => x,
                    VarKey::Y => y,
                    VarKey::R | VarKey::Ls1 | VarKey::Ls2 => 0.0,
                })
            })
            .collect();
        seeds.push(assess_seed(offsets));
    }
    // Translation preserves both lengths when the cells touch at their rounding limits.
    let translation = if search_join { shifts.get(&1).copied() } else { None };
    if let Some(tr) = translation {
        let offsets: Vec<f64> = variables
            .iter()
            .map(|&(_, key)| match key {
                VarKey::X => tr.0,
                VarKey::Y => tr.1,
                VarKey::R | VarKey::Ls1 | VarKey::Ls2 => 0.0,
            })
            .collect();
        seeds.push(assess_seed(offsets));
    }
    let seed = seeds.into_iter().reduce(|a, b| if a.score < b.score { a } else { b })?;
    let source_fit = if shared_line_repair && !search_join { seed } else { refine_source_cells(&assess_source, seed) };
    if !(source_fit.score <= 1.0) {
        return None;
    }
    if shared_line_repair {
        // The witness validates the declarations. Save the original bounded snap and printed anchors.
        let geo = build_fit(input.pis, input.start);
        let ctx = FitCtx { els, pt: input.pt, declared: total_length, bound: input.bound, standalone: input.standalone };
        return (coord_geom_residual(&ctx, &geo, Measures::Rounded, None) <= input.bound).then(|| (input.pis.to_vec(), geo));
    }
    // Restore the printed anchors while retaining the validated radii and spiral lengths.
    let (witness_pis, witness_geo) = build(&source_fit.offsets);
    let fitted_pis: Vec<FitPi> = witness_pis.iter().map(|p| FitPi { x: p.x + anchor.x, y: p.y + anchor.y, ..*p }).collect();
    let mut anchored: Vec<FitPi> = Vec::new();
    if let Some(p) = input.pis.first() {
        anchored.push(*p);
    }
    for i in 1..last {
        if let Some(p) = fitted_pis.get(i) {
            anchored.push(*p);
        }
    }
    if last >= 1
        && let Some(p) = input.pis.get(last)
    {
        anchored.push(*p);
    }
    let endpoint_shift = max_of([0.0].into_iter().chain([0usize, last].into_iter().map(|i| {
        let f = fitted_pis.get(i).copied().unwrap_or_default();
        let p = input.pis.get(i).copied().unwrap_or_default();
        hypot(f.x - p.x, f.y - p.y)
    })));
    let fitted_geo = build_fit(&fitted_pis, witness_geo.start);
    let ctx = FitCtx { els, pt: input.pt, declared: total_length, bound: input.bound, standalone: input.standalone };
    let written = Measures::Written(max_step);
    let source_error = coord_geom_residual(&ctx, &fitted_geo, written, None);
    if !source_error.is_finite() {
        return None;
    }
    let fit_scale = max_of([input.bound, source_error, endpoint_shift]);
    // guides: the alternative PIs rebuilt on the anchored radii.
    let guides: BTreeMap<usize, Vec<Option<FitPi>>> = input
        .alternatives
        .iter()
        .map(|(&i, fits)| {
            let base = anchored.get(i).copied().unwrap_or_default();
            (i, fits.iter().map(|p| p.map(|p| FitPi { x: p.x, y: p.y, ..base })).collect())
        })
        .collect();
    let assess_anchors = |trial: &[FitPi]| -> Fit {
        let geo = build_fit(trial, witness_geo.start);
        let mut observations: Vec<f64> = Vec::new();
        let residual = coord_geom_residual(&ctx, &geo, written, Some(&mut observations));
        Fit { pis: trial.to_vec(), geo, residual, observations }
    };
    // A shallow curve can amplify the anchor shift. Rebuild the proven shape with just the anchors replaced to
    // measure that effect, then minimize it within the physical ceiling.
    let direct = assess_anchors(&anchored);
    let anchor_effect = if direct.residual.is_finite() { direct.residual } else { 0.0 };
    let search_scale = max(fit_scale, min(anchor_effect, input.physical_limit));
    let result = if guides.is_empty() { direct } else { refine_coord_geom(&anchored, &guides, &assess_anchors, fit_scale, search_scale) };
    if !(result.residual <= min(max_of([8.0 * fit_scale, anchor_effect]), input.physical_limit)) {
        return None;
    }
    let geo = build_fit(&result.pis, input.start);
    if geo.ok() && geo.end.is_finite() { Some((result.pis, geo)) } else { None }
}

// ---- PIs from the printed CoordGeom -----------------------------------------------------------------------------

/// `meet(p1, d1, p2, d2)`: where two directions meet, or None when near parallel.
fn meet(p1: P2, d1: P2, p2: P2, d2: P2) -> Option<P2> {
    let den = d1.x * d2.y - d1.y * d2.x;
    if den.abs() <= 1e-12 * hypot(d1.x, d1.y) * hypot(d2.x, d2.y) {
        return None;
    }
    let a = ((p2.x - p1.x) * d2.y - (p2.y - p1.y) * d2.x) / den;
    Some(P2 { x: p1.x + d1.x * a, y: p1.y + d1.y * a })
}

fn angle(p: P2, q: P2) -> f64 {
    (q.y - p.y).jatan2(q.x - p.x)
}
fn direction(h: f64) -> P2 {
    P2 { x: h.jcos(), y: h.jsin() }
}

/// `coordGeomFits(cv, rec, left, right, pt, meet)`: alternative PIs for a supported arc flanked by straight lines.
fn coord_geom_fits(
    els: &[&El],
    cv_idx: usize,
    rec: &FitPi,
    left_idx: Option<usize>,
    right_idx: Option<usize>,
    pt: &dyn Fn(usize, &str) -> Option<P2>,
) -> Vec<Option<P2>> {
    let Some(cv) = els.get(cv_idx) else {
        return Vec::new();
    };
    let (Some(left_idx), Some(right_idx)) = (left_idx, right_idx) else {
        return Vec::new();
    };
    let (Some(left), Some(right)) = (els.get(left_idx), els.get(right_idx)) else {
        return Vec::new();
    };
    if left.name != "Line" || right.name != "Line" {
        return Vec::new();
    }
    let (Some(a), Some(b), Some(c), Some(d)) = (pt(left_idx, "Start"), pt(left_idx, "End"), pt(right_idx, "Start"), pt(right_idx, "End"))
    else {
        return Vec::new();
    };
    if (a.x == b.x && a.y == b.y) || (c.x == d.x && c.y == d.y) {
        return Vec::new();
    }
    let fit = |entry: f64, exit: f64| meet(a, direction(entry), d, direction(exit));
    let mut fits: Vec<Option<P2>> = vec![fit(angle(a, b), angle(c, d))];
    let center = pt(cv_idx, "Center");
    let rot = cv.attr("rot").map(|r| trim(r).to_lowercase());
    let Some(center) = center else {
        return fits;
    };
    if !(rec.r > 0.0) || !matches!(rot.as_deref(), Some("cw" | "ccw")) {
        return fits;
    }
    let sign = if rot.as_deref() == Some("cw") { -1.0 } else { 1.0 };
    let r = rec.r;
    let entry = spiral_constants(r, rec.ls1, rec.tr);
    let exit = spiral_constants(r, rec.ls2, rec.tr);
    let (entry_th, entry_p, exit_th, exit_p) = (entry.th, entry.p, exit.th, exit.p);
    let arc_start = pt(cv_idx, "Start");
    let arc_end = pt(cv_idx, "End");
    // The arc radii give the headings at its joins. Unwind the adjacent spiral turns for the outer tangents.
    fits.push(match (arc_start, arc_end) {
        (Some(arc_start), Some(arc_end)) => fit(
            angle(center, arc_start) + sign * (std::f64::consts::FRAC_PI_2 - entry_th),
            angle(center, arc_end) + sign * (std::f64::consts::FRAC_PI_2 + exit_th),
        ),
        _ => None,
    });
    let length = coord_geom_measure(cv.attr("length")).unwrap_or(f64::NAN);
    let turn = sign * (length / r + entry_th + exit_th);
    if !(length > 0.0 && turn.abs() < std::f64::consts::PI) {
        return fits;
    }
    // The arc centre is a radius plus spiral shift from each tangent. Weight the two heading estimates by their
    // squared lever arms, keeping the total turn implied by the declared arc length and the spirals.
    let tangent = |p: P2, offset: f64, back: bool| -> (f64, f64) {
        let dist = hypot(center.x - p.x, center.y - p.y);
        let along = ((dist - offset.abs()) * (dist + offset.abs())).sqrt();
        let heading = angle(p, center) - offset.jatan2(if back { -along } else { along });
        (heading, pow(along, 2.0))
    };
    let (in_heading, in_weight) = tangent(a, sign * (r + entry_p), false);
    let (out_heading, out_weight) = tangent(d, sign * (r + exit_p), true);
    let correction = out_heading - turn - in_heading;
    let wrap = correction.jsin().jatan2(correction.jcos());
    let heading = in_heading + wrap * out_weight / (in_weight + out_weight);
    fits.push(fit(heading, heading + turn));
    fits
}

/// `readCoordGeom(els, pt, alternatives, standalone, lineJoinPIs)`: the PI record of every element group
/// (Line, Curve, Spiral). A curve with a spiral either side (or one side) becomes one PI with a radius and
/// ls1 / ls2: tangent - spiral - curve - spiral - tangent, the PI being where the first and last tangents meet.
/// None for what is not that shape (a spiral between two curves, a spiral that does not start or end in a straight).
fn read_coord_geom(
    els: &[&El],
    pt: &dyn Fn(usize, &str) -> Option<P2>,
    alternatives: &mut BTreeMap<usize, Vec<Option<FitPi>>>,
    standalone: i32,
    mut line_join_pis: Option<&mut Vec<(usize, usize)>>,
) -> Option<Vec<FitPi>> {
    if els.is_empty() {
        return None;
    }
    let inf = |v: Option<&str>| -> bool {
        let t = trim(v.unwrap_or("")).to_uppercase();
        let n = str_to_number(v.unwrap_or(""));
        t == "INF" || !n.is_finite() || n == 0.0
    };
    let is_in = |e: &El| e.name == "Spiral" && inf(e.attr("radiusStart")) && !inf(e.attr("radiusEnd"));
    let is_out = |e: &El| e.name == "Spiral" && !inf(e.attr("radiusStart")) && inf(e.attr("radiusEnd"));
    let tangent = |p: P2, c: P2, rot: Option<&str>| -> P2 {
        let vx = p.x - c.x;
        let vy = p.y - c.y;
        if rot == Some("cw") { P2 { x: vy, y: -vx } } else { P2 { x: -vy, y: vx } }
    };
    let s0 = pt(0, "Start")?;
    let last_idx = els.len().saturating_sub(1);
    let last = pt(last_idx, "End")?;
    let mut pis: Vec<FitPi> = vec![FitPi { x: s0.x, y: s0.y, ..Default::default() }];
    let mut i = 0usize;
    while i < els.len() {
        let e = els.get(i)?;
        if e.name == "Line" {
            let en = pt(i, "End")?;
            if els.get(i.saturating_add(1)).is_some_and(|n| n.name == "Line") {
                if let Some(lj) = line_join_pis.as_deref_mut() {
                    lj.push((pis.len(), i));
                }
                pis.push(FitPi { x: en.x, y: en.y, ..Default::default() });
            }
            i = i.saturating_add(1);
            continue;
        }
        let mut j = i;
        let mut s_in: Option<usize> = None;
        let mut cv: Option<usize> = None;
        let mut s_out: Option<usize> = None;
        if e.name == "Spiral" {
            if !is_in(e) {
                return None;
            }
            s_in = Some(i);
            j = j.saturating_add(1);
        }
        if els.get(j).is_some_and(|x| x.name == "Curve") {
            cv = Some(j);
            j = j.saturating_add(1);
        }
        if els.get(j).is_some_and(|x| is_out(x)) {
            s_out = Some(j);
            j = j.saturating_add(1);
        }
        if cv.is_none() && !(s_in.is_some() && s_out.is_some()) {
            return None; // a lone spiral, or a spiral that does not end in a curve or another spiral
        }
        if s_in.is_none() && s_out.is_none() {
            // a plain curve: its own PI, or where the tangents at its ends meet
            let cvi = cv?;
            let s = pt(cvi, "Start")?;
            let en = pt(cvi, "End")?;
            let c = pt(cvi, "Center");
            let mut pi = pt(cvi, "PI");
            let rv = str_to_number(els.get(cvi)?.attr("radius").unwrap_or(""));
            let r = if rv != 0.0 && !rv.is_nan() {
                rv
            } else if let Some(c) = c {
                hypot(s.x - c.x, s.y - c.y)
            } else {
                0.0
            };
            if pi.is_none()
                && let Some(c) = c
            {
                pi = crate::landxml::tangents_meet(s, en, c);
            }
            let pi = pi?;
            pis.push(FitPi { x: pi.x, y: pi.y, r, ..Default::default() });
            if standalone == i32::try_from(i).unwrap_or(i32::MAX) && c.is_some() {
                let radius_attr = str_to_number(els.get(cvi)?.attr("radius").unwrap_or(""));
                if radius_attr > 0.0 && r.is_finite() {
                    // A rounded PI can make the tangent longer than its leg. Fit the minor arc through the fixed ends.
                    let rot = els.get(cvi).and_then(|e| e.attr("rot")).map(|s| trim(s).to_lowercase());
                    let dx = last.x - s0.x;
                    let dy = last.y - s0.y;
                    let chord = hypot(dx, dy);
                    if matches!(rot.as_deref(), Some("ccw" | "cw")) && chord > 0.0 && chord / 2.0 < r {
                        // Intersect the tangents in the chord frame. A rounded projected centre can move the PI off the arc.
                        let half = chord / 2.0;
                        let height = ((r - half) * (r + half)).sqrt();
                        let normal = (half / height) / 2.0;
                        let sign = if rot.as_deref() == Some("ccw") { 1.0 } else { -1.0 };
                        let fit_at =
                            |offset: f64| P2 { x: s0.x + (dx / 2.0 + sign * offset * dy), y: s0.y + (dy / 2.0 - sign * offset * dx) };
                        let fit = fit_at(normal);
                        if fit.x.is_finite() && fit.y.is_finite() {
                            // A rounded PI can overrun a tangent by a coordinate-scale rounding step. Try just inside the chord fit.
                            let scale = max_of([s0.x.abs(), s0.y.abs(), last.x.abs(), last.y.abs()]);
                            let inward = fit_at(max(0.0, normal - f64::EPSILON * scale / chord));
                            if let Some(idx) = pis.len().checked_sub(1) {
                                alternatives.insert(
                                    idx,
                                    vec![
                                        Some(FitPi { x: fit.x, y: fit.y, r, ..Default::default() }),
                                        Some(FitPi { x: inward.x, y: inward.y, r, ..Default::default() }),
                                    ],
                                );
                            }
                        }
                    }
                }
            }
        } else {
            let cv_el = cv.and_then(|k| els.get(k).copied());
            let c = cv.and_then(|k| pt(k, "Center"));
            let rot = cv_el.and_then(|x| x.attr("rot")).map(|s| trim(s).to_lowercase());
            let (p1, d1);
            if let Some(si) = s_in {
                let s = pt(si, "Start")?;
                let pi = pt(si, "PI")?;
                p1 = s;
                d1 = P2 { x: pi.x - s.x, y: pi.y - s.y };
            } else {
                let cvi = cv?;
                let s = pt(cvi, "Start")?;
                let c = c?;
                p1 = s;
                d1 = tangent(s, c, rot.as_deref());
            }
            let (p2, d2);
            if let Some(so) = s_out {
                let en = pt(so, "End")?;
                let pi = pt(so, "PI")?;
                p2 = en;
                d2 = P2 { x: en.x - pi.x, y: en.y - pi.y };
            } else {
                let cvi = cv?;
                let en = pt(cvi, "End")?;
                let c = c?;
                p2 = en;
                d2 = tangent(en, c, rot.as_deref());
            }
            let pi = meet(p1, d1, p2, d2)?;
            let num_of = |e: Option<&El>, k: &str| -> f64 { str_to_number(e.and_then(|e| e.attr(k)).unwrap_or("")) };
            let mut r = num_of(cv_el, "radius");
            if r == 0.0 || r.is_nan() {
                r = num_of(s_in.or(s_out).and_then(|k| els.get(k).copied()), "radiusEnd");
            }
            if r == 0.0 || r.is_nan() {
                r = num_of(s_out.and_then(|k| els.get(k).copied()), "radiusStart");
            }
            if !(r > 0.0) {
                return None;
            }
            // 0.7.1 71.26: the kind (the first spiral's when the two differ: one PI has one kind); a cubic
            // parabola's length is its curve's
            let tr = spi_read_kind(s_in.or(s_out).and_then(|k| els.get(k)).and_then(|e| e.attr("spiType")));
            let ls_of = |k: Option<usize>| -> f64 {
                let v = k.and_then(|k| els.get(k)).map_or(0.0, |e| {
                    let x = str_to_number(e.attr("length").unwrap_or(""));
                    if x.is_finite() { x } else { 0.0 }
                });
                if tr == "cubic" && v > 0.0 { cubic_param_for(r, v) } else { v }
            };
            let mut rec = FitPi { x: pi.x, y: pi.y, r, ..Default::default() };
            if s_in.is_some() {
                rec.ls1 = ls_of(s_in);
            }
            if s_out.is_some() {
                rec.ls2 = ls_of(s_out);
            }
            if tr != "clothoid" {
                rec.tr = tr;
            }
            pis.push(rec);
        }
        let rec = *pis.last()?;
        let fits: Vec<Option<FitPi>> = match cv {
            Some(cvi) => coord_geom_fits(els, cvi, &rec, i.checked_sub(1), if j < els.len() { Some(j) } else { None }, pt)
                .into_iter()
                .map(|p| p.filter(|p| p.x.is_finite() && p.y.is_finite()).map(|p| FitPi { x: p.x, y: p.y, ..rec }))
                .collect(),
            None => Vec::new(),
        };
        if fits.iter().any(Option::is_some)
            && let Some(idx) = pis.len().checked_sub(1)
        {
            alternatives.insert(idx, fits);
        }
        i = j;
    }
    pis.push(FitPi { x: last.x, y: last.y, ..Default::default() });
    Some(pis)
}

// ---- reading one alignment --------------------------------------------------------------------------------------

/// `readLandXml`'s alignment geometry: the printed `CoordGeom` (Line / Curve) fitted within its rounding.
#[allow(clippy::too_many_arguments)]
pub(crate) fn read_alignment_geom(
    a: &El,
    els: &[&El],
    name: &str,
    angular_unit: &str,
    mpsu: f64,
    units_flag: &str,
    linear_unit: Option<&str>,
) -> AlignOutcome {
    let source_bound = coord_geom_bound(els);
    let material_limit = if mpsu.is_finite() { hypot(0.1, 0.1) / mpsu } else { f64::INFINITY };
    let declaration_step = 0.1 / (if mpsu.is_finite() { max(1.0, mpsu) } else { 1.0 });
    // Extend refinement through a written hundredth of a source unit, capped at 25 mm on the ground.
    let refinement_limit = max(3e-6, 0.025 / max(1.0, mpsu) + ALIGNMENT_FIT_EPSILON);
    let bound = min(source_bound, material_limit) + ALIGNMENT_FIT_EPSILON;
    let decimetre = source_bound > material_limit && source_bound <= 2.5 * declaration_step + ALIGNMENT_FIT_EPSILON;
    // Limit the additional straight-line join repair to 20 mm on the ground.
    let repair_limit = if mpsu.is_finite() { 0.02 / mpsu + ALIGNMENT_FIT_EPSILON } else { bound };
    let joins = coord_geom_joins(els, bound, declaration_step, repair_limit);
    if let Some(gap) = joins.gap {
        let known_unit = mpsu.is_finite();
        let unit: String = if known_unit { units_flag.to_string() } else { linear_unit.unwrap_or("null").to_string() };
        let distance = if known_unit { gap.d * (mpsu / metres_per(units_flag).unwrap_or(f64::NAN)) } else { gap.d };
        let at = format!("{}, {}", to_fixed(gap.at.x, 3), to_fixed(gap.at.y, 3));
        let gap_text = if distance < 0.001 { crate::landxml::num(distance, ALIGNMENT_DECIMALS) } else { to_fixed(distance, 3) };
        return AlignOutcome::Note(t(
            "lx.al.gap",
            &[("name", F::S(name.to_string())), ("n", F::N(gap.n as f64)), ("at", F::S(at)), ("gap", F::S(gap_text)), ("unit", F::S(unit))],
        ));
    }
    let joined = joins.joined;
    let shared_line_repair = joins.shared_line_repair;
    let pt = |idx: usize, tag: &str| -> Option<P2> {
        let from_join = joined.get(&idx).and_then(|j| match tag {
            "Start" => j.start,
            "End" => j.end,
            _ => None,
        });
        from_join.or_else(|| els.get(idx).and_then(|e| printed_point(e, tag)))
    };
    let mut alternatives: BTreeMap<usize, Vec<Option<FitPi>>> = BTreeMap::new();
    let standalone = standalone_curve_index(els, &pt);
    let mut line_join_pis: Option<Vec<(usize, usize)>> = shared_line_repair.then(Vec::new);
    let Some(mut pis) = read_coord_geom(els, &pt, &mut alternatives, standalone, line_join_pis.as_mut()) else {
        return AlignOutcome::Note(tr!("lx.al.unread", name = name));
    };
    if pis.len() < 2 {
        return AlignOutcome::Note(tr!("lx.al.unread", name = name));
    }
    if !coord_geom_declarations_agree(a.attr("staStart"), a.attr("length"), els, declaration_step, angular_unit) {
        return AlignOutcome::Note(tr!("lx.al.precision", name = name));
    }
    let length = a.attr("length");
    if !coord_geom_total_reaches_endpoints(length, els, declaration_step) {
        return AlignOutcome::Note(if shared_line_repair {
            tr!("lx.al.joinFit", name = name)
        } else {
            tr!("lx.al.precision", name = name)
        });
    }
    let start = coord_geom_measure(a.attr("staStart")).unwrap_or(0.0);
    let ctx = FitCtx { els, pt: &pt, declared: length, bound, standalone };
    let mut geo = build_fit(&pis, start);
    let mut residual = coord_geom_residual(&ctx, &geo, Measures::Rounded, None);
    if residual > ALIGNMENT_FIT_FLOOR && !alternatives.is_empty() {
        for kind in 0..3usize {
            if kind > 0 && residual <= bound {
                break; // Try the extra arc-based fits only when the usual reconstruction does not fit.
            }
            let trial: Vec<FitPi> = pis
                .iter()
                .enumerate()
                .map(|(i, p)| alternatives.get(&i).and_then(|fits| fits.get(kind)).and_then(|o| *o).unwrap_or(*p))
                .collect();
            if trial == pis {
                continue;
            }
            let fitted = build_fit(&trial, start);
            let error = coord_geom_residual(&ctx, &fitted, Measures::Rounded, None);
            if error <= bound && error < residual {
                pis = trial;
                geo = fitted;
                residual = error;
            }
        }
    }
    if residual > bound && bound <= refinement_limit && !alternatives.is_empty() && alternatives.len() <= 4 {
        let assess = |trial: &[FitPi]| -> Fit {
            let fitted = build_fit(trial, start);
            let mut observations: Vec<f64> = Vec::new();
            let error = coord_geom_residual(&ctx, &fitted, Measures::Rounded, Some(&mut observations));
            Fit { pis: trial.to_vec(), geo: fitted, residual: error, observations }
        };
        let result = refine_coord_geom(&pis, &alternatives, &assess, bound, bound);
        if result.residual <= bound {
            pis = result.pis.clone();
            geo = result.geo.clone();
            residual = result.residual;
        }
    }
    let can_fit = alternatives.len() <= 4 && mpsu.is_finite();
    // Check a common source fit for decimetre curves within the bounded solver's scope.
    let needs_source_fit = can_fit && decimetre && !alternatives.is_empty() && residual > ALIGNMENT_FIT_FLOOR;
    let try_rounded_fit = can_fit && (needs_source_fit || (!(residual <= bound) && bound <= refinement_limit));
    let rounded = if shared_line_repair || try_rounded_fit {
        let input = FitInput {
            pis: &pis,
            start,
            alternatives: &alternatives,
            pt: &pt,
            bound,
            standalone,
            line_join_pis: line_join_pis.as_deref(),
            max_step: if shared_line_repair || decimetre { declaration_step } else { declaration_step / 10.0 },
            physical_limit: if decimetre { material_limit } else { 0.025 / mpsu },
        };
        fit_rounded_coord_geom(els, a.attr("staStart"), length, &input)
    } else {
        None
    };
    if let Some((rp, rg)) = &rounded {
        pis = rp.clone();
        geo = rg.clone();
    }
    if shared_line_repair && rounded.is_none() {
        return AlignOutcome::Note(tr!("lx.al.joinFit", name = name));
    }
    if !geo.ok() {
        return AlignOutcome::Note(tr!("lx.al.unread", name = name));
    }
    if rounded.is_some() {
        let note = if shared_line_repair { tr!("lx.al.adjusted", name = name) } else { tr!("lx.al.rounded", name = name) };
        return AlignOutcome::Ok { pis, start, note: Some(note) };
    }
    if needs_source_fit || !(residual <= bound) {
        return AlignOutcome::Note(tr!("lx.al.precision", name = name));
    }
    let note = (residual > ALIGNMENT_FIT_FLOOR).then(|| tr!("lx.al.adjusted", name = name));
    AlignOutcome::Ok { pis, start, note }
}

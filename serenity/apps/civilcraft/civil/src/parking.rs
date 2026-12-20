//! parking.js (0.10 SU.1815): the parking lot generator — the default stall / aisle sizes (`defaults`, from
//! parking-tables.js and landscape/parking-regions.js), the accessible-space count (`accessibleCount`, `vanCount`), the
//! polygon area (`polyArea`). The layout, drains, dish grading, scene items and schedule follow in later slices.

use crate::js::{jnum, max, min, round, to_number, truthy};
use serde_json::{Map, Value, json};

pub const ANGLES: [i64; 6] = [90, 75, 60, 45, 30, 0];
pub const FT: f64 = 0.3048;

/// `parking-tables.js` (the default export): the reference tables for the United States, custom and (converted) the
/// other regions — every value unverified until a person reads it against the standard (`verified: false`).
pub fn tables() -> Value {
    json!({
        "format": "cadcraft-parking-tables",
        "version": 1,
        "note": "Reference values for the parking layout tool. The accessible-space numbers are the 2010 ADA Standards for Accessible Design as the session remembered them; the stall and aisle values are typical design values from parking design guides. NOTHING HERE WAS CHECKED AGAINST THE PRINTED SOURCE: every table carries verified:false until a person reads it against the standard and local code. Local code and the owner of the lot decide; the person can overwrite every number in the tool.",
        "units": "feet and inches as the sources print them; the tool converts for a metric project",
        "regions": {
            "us": {
                "name": "United States (ADA 2010 for accessible spaces; typical design values for stalls)",
                "accessible": {
                    "source": "2010 ADA Standards for Accessible Design, section 208.2 Table 208.2 (number of accessible spaces), 208.2.4 (van spaces), 502.2 (space width), 502.3 (access aisle), 502.4 (floor slope), 208.3.1 (route to an entrance); U.S. Department of Justice, 28 CFR part 36, Appendix D",
                    "verified": false,
                    "total": [[25, 1], [50, 2], [75, 3], [100, 4], [150, 5], [200, 6], [300, 7], [400, 8], [500, 9]],
                    "over500": { "to": 1000, "percent": 2, "rule": "2 percent of the total, rounded up" },
                    "over1000": { "base": 20, "per": 100, "rule": "20, plus 1 for each 100, or fraction thereof, over 1000" },
                    "vanOneIn": 6,
                    "carWidthIn": 96, "vanWidthIn": 132, "vanWidthNarrowIn": 96, "aisleWidthIn": 60, "aisleWidthVanNarrowIn": 96,
                    "maxSlope": 0.0208333,
                    "maxSlopeText": "1:48 in any direction (502.4)"
                },
                "stall": {
                    "source": "Typical design values (for example the stall and aisle dimensions tabulated in ITE and Urban Land Institute parking design guides); local zoning sets the real minimums",
                    "verified": false,
                    "wFt": 9, "lFt": 18, "parallelWFt": 8, "parallelLFt": 22
                },
                "aisle": {
                    "source": "Typical design values, same as the stall row above; one-way aisles for angled stalls",
                    "verified": false,
                    "ftByAngle": { "90": { "one": 22, "two": 24 }, "75": { "one": 20, "two": 24 }, "60": { "one": 18, "two": 22 }, "45": { "one": 13, "two": 22 }, "30": { "one": 12, "two": 20 }, "0": { "one": 12, "two": 20 } }
                }
            },
            "custom": {
                "name": "Custom (the person enters the accessible count rule and every dimension)",
                "accessible": { "source": "the person's own code", "verified": false, "percent": 5, "min": 1, "vanOneIn": 6, "carWidthIn": 96, "vanWidthIn": 132, "vanWidthNarrowIn": 96, "aisleWidthIn": 60, "aisleWidthVanNarrowIn": 96, "maxSlope": 0.0208333, "maxSlopeText": "set by the person" },
                "stall": { "source": "the person's own code", "verified": false, "wFt": 9, "lFt": 18, "parallelWFt": 8, "parallelLFt": 22 },
                "aisle": { "source": "the person's own code", "verified": false, "ftByAngle": { "90": { "one": 22, "two": 24 }, "75": { "one": 20, "two": 24 }, "60": { "one": 18, "two": 22 }, "45": { "one": 13, "two": 22 }, "30": { "one": 12, "two": 20 }, "0": { "one": 12, "two": 20 } } }
            }
        }
    })
}

/// `REGION_IDS`: the region ids a lot can use — `us`, `custom` and the other regions (`uk`, `uk-surrey`, `uk-bucks`,
/// `au`, `eu`).
pub fn region_ids() -> Vec<String> {
    let mut out: Vec<String> = vec!["us".into(), "custom".into()];
    out.extend(crate::parking_regions::ids().into_iter().map(str::to_string));
    out
}

/// `conv(ft, units)`: metres rounded to 5 cm when the project is metric, feet as typed.
fn conv(ft: f64, units: &str) -> f64 {
    if units == "m" { round(ft * FT * 20.0) / 20.0 } else { ft }
}

fn ft_of(m: f64) -> f64 {
    round(m * (1.0 / 0.3048) * 1000.0) / 1000.0
}

/// `otherRegion(id)`: a region from landscape/parking-regions.js in feet (stall / aisle / accessible sizes), built on
/// the custom accessible block (percent 0, min 0: nothing entered until the local code is read), `unread: true`.
fn other_region(id: &str) -> Option<Value> {
    let regs = crate::parking_regions::regions();
    let r = regs.get(id)?;
    if !r.is_object() {
        return None;
    }
    let source = r.get("source").cloned().unwrap_or(Value::Null);
    let st = r.get("stall").cloned().unwrap_or_else(|| json!({}));
    let aisle = r.get("aisle").cloned().unwrap_or_else(|| json!({}));
    let one = ft_of(aisle.get("one").and_then(Value::as_f64).unwrap_or(f64::NAN));
    let two = ft_of(aisle.get("two").and_then(Value::as_f64).unwrap_or(f64::NAN));
    let t = tables();
    let base = t.get("regions").and_then(|x| x.get("custom")).cloned().unwrap_or_else(|| json!({}));
    let base_acc = base.get("accessible").and_then(Value::as_object).cloned().unwrap_or_default();
    let ft_per_m = 1.0 / 0.3048;
    let ast = r.get("accessibleStall").filter(|v| truthy(Some(v)));
    let mut acc = base_acc.clone();
    acc.insert("source".into(), source.clone());
    acc.insert("verified".into(), json!(false));
    acc.insert("percent".into(), json!(0));
    acc.insert("min".into(), json!(0));
    let car_w = match ast.and_then(|x| x.get("w")).and_then(Value::as_f64) {
        Some(w) => jnum(round(w * ft_per_m * 12.0)),
        None => base_acc.get("carWidthIn").cloned().unwrap_or(Value::Null),
    };
    let van_w = match ast.and_then(|x| x.get("w")).and_then(Value::as_f64) {
        Some(w) => jnum(round(w * ft_per_m * 12.0)),
        None => base_acc.get("vanWidthIn").cloned().unwrap_or(Value::Null),
    };
    let van_narrow = match ast.and_then(|x| x.get("w")).and_then(Value::as_f64) {
        Some(w) => jnum(round(w * ft_per_m * 12.0)),
        None => base_acc.get("vanWidthNarrowIn").cloned().unwrap_or(Value::Null),
    };
    let aisle_w = match ast.and_then(|x| x.get("aisleW")).and_then(Value::as_f64) {
        Some(w) => jnum(round(w * ft_per_m * 12.0)),
        None => jnum(0.0),
    };
    acc.insert("carWidthIn".into(), car_w);
    acc.insert("vanWidthIn".into(), van_w);
    acc.insert("vanWidthNarrowIn".into(), van_narrow);
    acc.insert("aisleWidthIn".into(), aisle_w.clone());
    acc.insert("aisleWidthVanNarrowIn".into(), aisle_w);
    let mut by_angle = Map::new();
    for a in ANGLES {
        by_angle.insert(a.to_string(), json!({ "one": jnum(one), "two": jnum(two) }));
    }
    let sf = |k: &str| ft_of(st.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN));
    Some(json!({
        "name": r.get("name").cloned().unwrap_or(Value::Null),
        "unread": true,
        "source": source,
        "accessible": Value::Object(acc),
        "stall": {
            "source": r.get("source").cloned().unwrap_or(Value::Null), "verified": false,
            "wFt": jnum(sf("w")), "lFt": jnum(sf("l")), "parallelWFt": jnum(sf("parallelW")), "parallelLFt": jnum(sf("parallelL"))
        },
        "aisle": {
            "source": r.get("source").cloned().unwrap_or(Value::Null), "verified": false,
            "ftByAngle": Value::Object(by_angle)
        }
    }))
}

/// `regionOf(region)`: the table of a region — the other regions converted to feet, else the US / custom tables (an
/// unknown region falls back to the US table).
pub fn region_of(region: &str) -> Value {
    if crate::parking_regions::ids().contains(&region)
        && let Some(r) = other_region(region)
    {
        return r;
    }
    let t = tables();
    if let Some(r) = t.get("regions").and_then(|rs| rs.get(region)).filter(|v| truthy(Some(v))) {
        return r.clone();
    }
    t.get("regions").and_then(|rs| rs.get("us")).cloned().unwrap_or(Value::Null)
}

/// `defaults(units, { region, angle, traffic })`: the default stall / aisle sizes in project units (metres rounded to
/// 5 cm), angle from the list (else 90), traffic `two` at 90° else `one` unless typed.
pub fn defaults(units: &str, opts: Option<&Value>) -> Value {
    let o = opts.filter(|v| v.is_object());
    let region = o.and_then(|x| x.get("region")).and_then(Value::as_str).unwrap_or("us");
    let angle_in = o.and_then(|x| x.get("angle")).and_then(Value::as_f64);
    let a = match angle_in {
        Some(v) if ANGLES.iter().any(|&x| (x as f64) == v) => v,
        _ => 90.0,
    };
    let r = region_of(region);
    let tr = match o.and_then(|x| x.get("traffic")) {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => json!(if a == 90.0 { "two" } else { "one" }),
    };
    let row = r
        .get("aisle")
        .and_then(|x| x.get("ftByAngle"))
        .and_then(|x| x.get(format!("{}", a as i64)))
        .cloned()
        .unwrap_or_else(|| json!({ "one": f64::NAN, "two": f64::NAN }));
    let st = r.get("stall").cloned().unwrap_or_else(|| json!({}));
    let num = |v: Option<&Value>| v.and_then(Value::as_f64).unwrap_or(f64::NAN);
    let (w_ft, l_ft) =
        if a == 0.0 { (num(st.get("parallelWFt")), num(st.get("parallelLFt"))) } else { (num(st.get("wFt")), num(st.get("lFt"))) };
    let aisle_ft = if tr == json!("two") { num(row.get("two")) } else { num(row.get("one")) };
    json!({
        "angle": jnum(a), "traffic": tr,
        "stallW": jnum(conv(w_ft, units)), "stallL": jnum(conv(l_ft, units)), "aisleW": jnum(conv(aisle_ft, units)),
        "islandW": jnum(conv(6.0, units)), "maxRun": jnum(10.0), "endIslands": true, "fallPct": jnum(1.5),
        "drainSpacing": jnum(conv(100.0, units)), "setback": jnum(0.0)
    })
}

/// `accessibleCount(total, region, custom)`: the accessible spaces a lot of `total` spaces needs (US: ADA 2010
/// Table 208.2; custom / the unread regions: percent and minimum, the custom values overriding the block).
pub fn accessible_count(total: f64, region: &str, custom: Option<&Value>) -> f64 {
    if !(total > 0.0) {
        return 0.0;
    }
    let reg = region_of(region);
    let a = reg.get("accessible").cloned().unwrap_or_else(|| json!({}));
    let has_total = a.get("total").is_some_and(|v| truthy(Some(v)));
    if region == "custom" || !has_total {
        let mut c = a.clone();
        if let (Some(cm), Some(o)) = (custom.and_then(Value::as_object), c.as_object_mut()) {
            for (k, v) in cm {
                o.insert(k.clone(), v.clone());
            }
        }
        let c_min = match c.get("min") {
            Some(v) if truthy(Some(v)) => to_number(v),
            _ => 0.0,
        };
        let c_pct = match c.get("percent") {
            Some(v) if truthy(Some(v)) => to_number(v),
            _ => 0.0,
        };
        return max(c_min, (total * c_pct / 100.0).ceil());
    }
    for pair in crate::js::arr(a.get("total")) {
        let arr = crate::js::arr(Some(pair));
        if let (Some(up), Some(n)) = (arr.first().and_then(Value::as_f64), arr.get(1).and_then(Value::as_f64))
            && total <= up
        {
            return n;
        }
    }
    let over500 = a.get("over500").cloned().unwrap_or_else(|| json!({}));
    let to = over500.get("to").and_then(Value::as_f64).unwrap_or(f64::NAN);
    if total <= to {
        let pct = over500.get("percent").and_then(Value::as_f64).unwrap_or(f64::NAN);
        return (total * pct / 100.0).ceil();
    }
    let over1000 = a.get("over1000").cloned().unwrap_or_else(|| json!({}));
    let base = over1000.get("base").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let per = over1000.get("per").and_then(Value::as_f64).unwrap_or(f64::NAN);
    base + ((total - 1000.0) / per).ceil()
}

/// `vanCount(n, region)`: one in `vanOneIn` of the accessible spaces is a van space (rounded up).
pub fn van_count(n: f64, region: &str) -> f64 {
    if n > 0.0 {
        let reg = region_of(region);
        let one_in = reg.get("accessible").and_then(|x| x.get("vanOneIn")).and_then(Value::as_f64).unwrap_or(f64::NAN);
        (n / one_in).ceil()
    } else {
        0.0
    }
}

/// `area2(P)`: the signed shoelace area (positive for counter-clockwise `{x, y}` points, as the JS computes it).
fn area2(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    if n == 0 {
        return 0.0;
    }
    let mut a = 0.0;
    let mut j = n - 1;
    for (i, pi) in p.iter().enumerate() {
        let pj = p[j];
        a += (pj.0 + pi.0) * (pj.1 - pi.1);
        j = i;
    }
    -a / 2.0
}

/// `polyArea(P)`: the absolute polygon area.
pub fn poly_area(p: &[(f64, f64)]) -> f64 {
    area2(p).abs()
}

// ------------------------------------------------------------------ the layout search (parking.js `layout`)
const EPS: f64 = 1e-9;
type P = (f64, f64);

fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0
}
fn rad(d: f64) -> f64 {
    d * std::f64::consts::PI / 180.0
}

fn in_poly(x: f64, y: f64, poly: &[P]) -> bool {
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let p = poly[i];
        let q = poly[j];
        if (p.1 > y) != (q.1 > y) && x < ((q.0 - p.0) * (y - p.1)) / (q.1 - p.1) + p.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn seg_cross(a: P, b: P, c: P, d: P) -> bool {
    let (d1x, d1y, d2x, d2y) = (b.0 - a.0, b.1 - a.1, d.0 - c.0, d.1 - c.1);
    let den = d1x * d2y - d1y * d2x;
    if den.abs() < EPS {
        return false;
    }
    let t = ((c.0 - a.0) * d2y - (c.1 - a.1) * d2x) / den;
    let u = ((c.0 - a.0) * d1y - (c.1 - a.1) * d1x) / den;
    t > 1e-7 && t < 1.0 - 1e-7 && u > 1e-7 && u < 1.0 - 1e-7
}

fn dist_seg(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < EPS { 0.0 } else { max(0.0, min(1.0, ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2)) };
    crate::js::hypot(p.0 - (a.0 + t * dx), p.1 - (a.1 + t * dy))
}

fn centroid(p: &[P]) -> P {
    let n = p.len() as f64;
    let mut sx = 0.0;
    let mut sy = 0.0;
    for q in p {
        sx += q.0;
        sy += q.1;
    }
    (sx / n, sy / n)
}

fn shrink(p: &[P], f: f64) -> Vec<P> {
    let c = centroid(p);
    p.iter().map(|q| (c.0 + (q.0 - c.0) * f, c.1 + (q.1 - c.1) * f)).collect()
}

fn to_frame(p: P, ph: f64) -> P {
    (p.0 * ph.cos() + p.1 * ph.sin(), -p.0 * ph.sin() + p.1 * ph.cos())
}
fn from_frame(p: P, ph: f64) -> P {
    (p.0 * ph.cos() - p.1 * ph.sin(), p.0 * ph.sin() + p.1 * ph.cos())
}

/// Is the convex polygon `q` (4 points) wholly inside `b` and clear of `holes`, at least `setback` from the outline?
fn fits(q: &[P], b: &[P], holes: &[Vec<P>], setback: f64) -> bool {
    let qs = shrink(q, 0.999);
    for p in &qs {
        if !in_poly(p.0, p.1, b) {
            return false;
        }
    }
    for i in 0..b.len() {
        let a = b[i];
        let bb = b[(i + 1) % b.len()];
        for k in 0..4 {
            if seg_cross(a, bb, qs[k], qs[(k + 1) % 4]) {
                return false;
            }
        }
        if in_poly(a.0, a.1, &qs) {
            return false;
        }
        if setback > 0.0 {
            for p in q {
                if dist_seg(*p, a, bb) < setback - 1e-9 {
                    return false;
                }
            }
            for k in 0..4 {
                if dist_seg(a, q[k], q[(k + 1) % 4]) < setback - 1e-9 {
                    return false;
                }
            }
        }
    }
    for h in holes {
        for p in h {
            if in_poly(p.0, p.1, &qs) {
                return false;
            }
        }
        for p in &qs {
            if in_poly(p.0, p.1, h) {
                return false;
            }
        }
        for i in 0..h.len() {
            for k in 0..4 {
                if seg_cross(h[i], h[(i + 1) % h.len()], qs[k], qs[(k + 1) % 4]) {
                    return false;
                }
            }
        }
    }
    true
}

#[derive(Clone, Copy)]
struct Geom {
    pitch: f64,
    d: f64,
    shear: f64,
}

fn geom(angle: f64, stall_w: f64, stall_l: f64) -> Geom {
    if angle == 0.0 {
        return Geom { pitch: stall_l, d: stall_w, shear: 0.0 };
    }
    if angle == 90.0 {
        return Geom { pitch: stall_w, d: stall_l, shear: 0.0 };
    }
    let s = rad(angle).sin();
    let c = rad(angle).cos();
    let d = stall_l * s + stall_w * c;
    Geom { pitch: stall_w / s, d, shear: d / rad(angle).tan() }
}

fn stall_poly(u0: f64, va: f64, g: &Geom, dir: f64) -> [P; 4] {
    [(u0, va), (u0 + g.pitch, va), (u0 + g.pitch + g.shear, va + dir * g.d), (u0 + g.shear, va + dir * g.d)]
}

#[derive(Clone)]
struct Col {
    c: i64,
    aisle: [P; 4],
    lower: Option<[P; 4]>,
    upper: Option<[P; 4]>,
}

#[derive(Clone)]
struct Band {
    a_lo: f64,
    a_hi: f64,
    cols: Vec<Col>,
    n: f64,
}

/// `place(B, holes, g, o, vStart, uStart, bb)`: bands for one frame and offsets.
fn place(
    b: &[P],
    holes: &[Vec<P>],
    g: &Geom,
    aisle_w: f64,
    setback: f64,
    v_start: f64,
    u_start: f64,
    bb_min_u: f64,
    bb_max_u: f64,
    bb_max_v: f64,
) -> (Vec<Band>, f64) {
    let h = 2.0 * g.d + aisle_w;
    let cols_for = |kind: &str, v0: f64| -> Band {
        let mut cols: Vec<Col> = Vec::new();
        let mut n = 0.0f64;
        let lower_va = if kind == "double" || kind == "singleTop" { Some(v0 + g.d) } else { None };
        let upper_va = if kind == "double" {
            Some(v0 + g.d + aisle_w)
        } else if kind == "singleBottom" {
            Some(v0 + aisle_w)
        } else {
            None
        };
        let a_lo = if kind == "double" || kind == "singleTop" { v0 + g.d } else { v0 };
        let a_hi = a_lo + aisle_w;
        let mut c = 0i64;
        let mut u0 = u_start;
        while u0 < bb_max_u + g.pitch {
            let cell = [(u0, a_lo), (u0 + g.pitch, a_lo), (u0 + g.pitch, a_hi), (u0, a_hi)];
            if u0 + g.pitch < bb_min_u - g.shear - g.pitch {
                c += 1;
                u0 += g.pitch;
                continue;
            }
            let lower = lower_va.map(|va| stall_poly(u0, va, g, -1.0));
            let upper = upper_va.map(|va| stall_poly(u0, va, g, 1.0));
            let lo = lower.as_ref().is_some_and(|q| fits(q, b, holes, setback));
            let up = upper.as_ref().is_some_and(|q| fits(q, b, holes, setback));
            if lo || up {
                if fits(&cell, b, holes, 0.0) {
                    cols.push(Col { c, aisle: cell, lower: if lo { lower } else { None }, upper: if up { upper } else { None } });
                    n += f64::from(u8::from(lo)) + f64::from(u8::from(up));
                }
            }
            c += 1;
            u0 += g.pitch;
        }
        Band { a_lo, a_hi, cols, n }
    };
    let mut bands: Vec<Band> = Vec::new();
    let mut v0 = v_start;
    let mut top: Option<f64> = None;
    let mut bottom: Option<f64> = None;
    while v0 < bb_max_v {
        let bd = cols_for("double", v0);
        if bd.n > 0.0 {
            if bottom.is_none() {
                bottom = Some(v0);
            }
            top = Some(v0 + h);
            bands.push(bd);
        }
        v0 += h;
    }
    if !bands.is_empty() {
        if let Some(bot) = bottom {
            let sb = cols_for("singleBottom", bot - g.d - aisle_w);
            if sb.n > 0.0 {
                bands.insert(0, sb);
            }
        }
        if let Some(tp) = top {
            let st = cols_for("singleTop", tp);
            if st.n > 0.0 {
                bands.push(st);
            }
        }
    }
    let count: f64 = bands.iter().map(|x| x.n).sum();
    (bands, count)
}

fn candidate_angles(b: &[P]) -> Vec<f64> {
    let mut e: Vec<(f64, f64)> = Vec::new();
    for i in 0..b.len() {
        let a = b[i];
        let bb = b[(i + 1) % b.len()];
        let l = crate::js::hypot(bb.0 - a.0, bb.1 - a.1);
        if l > EPS {
            let d = (((bb.1 - a.1).atan2(bb.0 - a.0) * 180.0 / std::f64::consts::PI) % 180.0 + 180.0) % 180.0;
            e.push((l, d));
        }
    }
    // e.sort((x, y) => y.l - x.l)
    e.sort_by(|x, y| crate::js::ord(y.0 - x.0));
    let mut out: Vec<f64> = Vec::new();
    for k in &e {
        let dup = out.iter().any(|d| (d - k.1).abs() < 1.0 || ((d - k.1).abs() - 180.0).abs() < 1.0);
        if !dup {
            out.push(k.1);
        }
    }
    if out.is_empty() {
        out.push(0.0);
    }
    out.truncate(8);
    out
}

fn parse_pts(v: Option<&Value>) -> Vec<P> {
    crate::js::arr(v)
        .iter()
        .map(|p| (p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN)))
        .collect()
}

fn merged_opts(d: &Value, opts: Option<&Value>, units: &str, region: &str) -> Value {
    let mut m = match d {
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    };
    if let Some(Value::Object(o)) = opts {
        for (k, v) in o {
            if !v.is_null() {
                m.insert(k.clone(), v.clone());
            }
        }
    }
    m.insert("units".into(), json!(units));
    m.insert("region".into(), json!(region));
    Value::Object(m)
}

struct Item {
    c: i64,
    poly: [P; 4],
    band: usize,
    side: char,
    kind: &'static str,
    aisle: bool,
    island: bool,
}

fn push_row(rows: &mut Vec<(usize, char, Vec<usize>)>, band: usize, side: char, idx: usize) {
    if let Some(g) = rows.iter_mut().find(|g| g.0 == band && g.1 == side) {
        g.2.push(idx);
    } else {
        rows.push((band, side, vec![idx]));
    }
}

fn assign(
    items: &mut [Item],
    stalls: &[usize],
    order: &[usize],
    by_row: &[(String, Vec<(i64, usize)>)],
    mut left: f64,
) -> (Vec<usize>, Vec<usize>) {
    let mut used = vec![false; items.len()];
    let mut acc: Vec<usize> = Vec::new();
    let mut aisles: Vec<usize> = Vec::new();
    for &s in stalls {
        items[s].kind = "standard";
        items[s].aisle = false;
    }
    while left > 0.0 {
        let mut done = false;
        for &si in order {
            if used[si] || items[si].aisle {
                continue;
            }
            let key = format!("{}{}", items[si].band, items[si].side);
            let row = by_row.iter().find(|g| g.0 == key).map(|g| &g.1);
            let c = items[si].c;
            let find = |col: i64| -> Option<usize> { row.and_then(|r| r.iter().find(|(cc, _)| *cc == col).map(|x| x.1)) };
            let n1 = find(c + 1);
            let n2 = find(c + 2);
            let p1 = find(c - 1);
            let free = |x: Option<usize>| -> Option<usize> {
                match x {
                    Some(i) if !used[i] && !items[i].aisle => Some(i),
                    _ => None,
                }
            };
            let f1 = free(n1);
            let f2 = free(n2);
            let fp = free(p1);
            if left >= 2.0
                && let (Some(i1), Some(i2)) = (f1, f2)
            {
                acc.push(si);
                acc.push(i2);
                aisles.push(i1);
                used[si] = true;
                used[i1] = true;
                used[i2] = true;
                left -= 2.0;
                done = true;
                break;
            }
            if let Some(i1) = f1 {
                acc.push(si);
                aisles.push(i1);
                used[si] = true;
                used[i1] = true;
                left -= 1.0;
                done = true;
                break;
            }
            if let Some(i1) = fp {
                acc.push(si);
                aisles.push(i1);
                used[si] = true;
                used[i1] = true;
                left -= 1.0;
                done = true;
                break;
            }
        }
        if !done {
            break;
        }
    }
    for &s in &acc {
        items[s].kind = "accessible";
    }
    for &s in &aisles {
        items[s].aisle = true;
        items[s].kind = "aisle";
    }
    (acc, aisles)
}

/// `layout(boundary, opts)` (parking.js): the stalls, aisles, accessible aisles, islands, counts, areas, orientation,
/// problems, notes and the table's provenance for a simple outline; the stall width, depth, aisle, orientation,
/// island, accessible, entrance, holes, setback and region options.
pub fn layout(boundary: Option<&Value>, opts: Option<&Value>) -> Value {
    let o_in = opts.filter(|v| v.is_object());
    let units = if o_in.and_then(|x| x.get("units")).and_then(Value::as_str) == Some("m") { "m" } else { "ft" };
    let region_sel = match o_in.and_then(|x| x.get("region")).and_then(Value::as_str) {
        Some(r) if region_ids().iter().any(|x| x == r) => r,
        _ => "us",
    };
    let angle_in = o_in.and_then(|x| x.get("angle")).and_then(Value::as_f64);
    let d = defaults(units, Some(&json!({ "region": region_sel, "angle": angle_in, "traffic": o_in.and_then(|x| x.get("traffic")) })));
    let o = merged_opts(&d, opts, units, region_sel);
    let angle = match o.get("angle").and_then(Value::as_f64) {
        Some(a) if ANGLES.iter().any(|&x| (x as f64) == a) => a,
        _ => 90.0,
    };
    let o = {
        let mut o2 = o;
        if let Some(m) = o2.as_object_mut() {
            m.insert("angle".into(), jnum(angle));
        }
        o2
    };
    let of = |k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let ot = |k: &str| truthy(o.get(k));
    let unread = region_of(region_sel).get("unread").is_some_and(|v| truthy(Some(v)));
    let mut stalls_out: Vec<Value> = Vec::new();
    let mut aisles_out: Vec<Value> = Vec::new();
    let mut access_out: Vec<Value> = Vec::new();
    let mut islands_out: Vec<Value> = Vec::new();
    let mut counts =
        json!({ "total": 0.0, "standard": 0.0, "accessible": 0.0, "van": 0.0, "accessAisles": 0.0, "islands": 0.0, "required": 0.0 });
    let mut area = json!({ "lot": 0.0, "stalls": 0.0, "aisles": 0.0, "islands": 0.0, "perStall": null });
    let mut problems: Vec<Value> = Vec::new();
    let mut notes: Vec<Value> = Vec::new();
    let tables = json!({ "region": region_sel, "verified": false, "unread": unread });
    let mut orientation: Value = Value::Null;
    let make = |stalls_out: &[Value],
                aisles_out: &[Value],
                access_out: &[Value],
                islands_out: &[Value],
                counts: &Value,
                area: &Value,
                orientation: &Value,
                problems: &[Value],
                notes: &[Value]| {
        json!({
            "stalls": stalls_out, "aisles": aisles_out, "accessAisles": access_out, "islands": islands_out, "counts": counts, "area": area,
            "orientation": orientation, "angle": jnum(angle), "region": region_sel, "problems": problems, "notes": notes, "tables": tables
        })
    };
    let b: Vec<P> = parse_pts(boundary).into_iter().filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
    if b.len() < 3 || poly_area(&b) < EPS {
        problems.push(json!({ "code": "boundary" }));
        return make(&stalls_out, &aisles_out, &access_out, &islands_out, &counts, &area, &orientation, &problems, &notes);
    }
    let area_lot = poly_area(&b);
    if let Some(am) = area.as_object_mut() {
        am.insert("lot".into(), jnum(area_lot));
    }
    let g = geom(angle, of("stallW"), of("stallL"));
    let aisle_w = of("aisleW");
    if !(g.pitch > 0.0 && g.d > 0.0 && aisle_w > 0.0) {
        problems.push(json!({ "code": "dims" }));
        return make(&stalls_out, &aisles_out, &access_out, &islands_out, &counts, &area, &orientation, &problems, &notes);
    }
    if angle != 90.0 && angle != 0.0 && o.get("traffic") == Some(&json!("two")) {
        let two_w = defaults(units, Some(&json!({ "region": region_sel, "angle": angle, "traffic": "two" })))["aisleW"]
            .as_f64()
            .unwrap_or(f64::NAN);
        if aisle_w < two_w - 1e-9 {
            notes.push(json!({ "code": "twoway.narrow" }));
        }
    }
    let holes_w: Vec<Vec<P>> =
        crate::js::arr(o.get("holes")).iter().filter(|h| h.as_array().is_some_and(|a| a.len() >= 3)).map(|h| parse_pts(Some(h))).collect();
    let cands: Vec<f64> =
        if of("orientation").is_finite() { vec![((of("orientation") % 180.0) + 180.0) % 180.0] } else { candidate_angles(&b) };
    let mut best: Option<(Vec<Band>, f64, f64, f64)> = None; // bands, count, deg, ph
    for &deg in &cands {
        let ph = rad(deg);
        let bf: Vec<P> = b.iter().map(|p| to_frame(*p, ph)).collect();
        let hf: Vec<Vec<P>> = holes_w.iter().map(|h| h.iter().map(|p| to_frame(*p, ph)).collect()).collect();
        let (mut min_u, mut max_u, mut min_v, mut max_v) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for p in &bf {
            min_u = min(min_u, p.0);
            max_u = max(max_u, p.0);
            min_v = min(min_v, p.1);
            max_v = max(max_v, p.1);
        }
        let h = 2.0 * g.d + aisle_w;
        for kv in 0..4 {
            for ku in 0..3 {
                let v_start = min_v - h + (kv as f64 * h) / 4.0;
                let u_start = min_u - g.pitch + (ku as f64 * g.pitch) / 3.0;
                let (bands, count) = place(&bf, &hf, &g, aisle_w, of("setback"), v_start, u_start, min_u, max_u, max_v);
                let better = match &best {
                    None => true,
                    Some(bst) => count > bst.1,
                };
                if better {
                    best = Some((bands, count, deg, ph));
                }
            }
        }
    }
    let Some((best_bands, best_count, best_deg, ph)) = best else {
        problems.push(json!({ "code": "nofit" }));
        orientation = jnum(0.0);
        return make(&stalls_out, &aisles_out, &access_out, &islands_out, &counts, &area, &orientation, &problems, &notes);
    };
    if !(best_count > 0.0) {
        problems.push(json!({ "code": "nofit" }));
        orientation = jnum(best_deg);
        return make(&stalls_out, &aisles_out, &access_out, &islands_out, &counts, &area, &orientation, &problems, &notes);
    }
    orientation = jnum(r3(best_deg));
    let poly_json = |poly: &[P]| -> Value { Value::Array(poly.iter().map(|q| json!({ "x": jnum(q.0), "y": jnum(q.1) })).collect()) };
    let world = |poly: &[P]| -> Vec<P> { poly.iter().map(|p| from_frame(*p, ph)).collect() };
    // rows: gather stalls per row (band + side) in column order
    let mut items: Vec<Item> = Vec::new();
    let mut rows: Vec<(usize, char, Vec<usize>)> = Vec::new();
    for (bi, band) in best_bands.iter().enumerate() {
        for col in &band.cols {
            if let Some(q) = col.lower {
                let idx = items.len();
                items.push(Item { c: col.c, poly: q, band: bi, side: 'l', kind: "standard", aisle: false, island: false });
                push_row(&mut rows, bi, 'l', idx);
            }
            if let Some(q) = col.upper {
                let idx = items.len();
                items.push(Item { c: col.c, poly: q, band: bi, side: 'u', kind: "standard", aisle: false, island: false });
                push_row(&mut rows, bi, 'u', idx);
            }
        }
    }
    // islands
    let icols_f = max(1.0, (of("islandW") / g.pitch - 1e-9).ceil());
    let icols = if icols_f.is_finite() && icols_f > 0.0 { (icols_f as usize).min(100_000) } else { 1 };
    let end_islands = ot("endIslands");
    let max_run = of("maxRun");
    let mut isl: Vec<(Vec<P>, usize)> = Vec::new(); // poly, cols
    // the runs and their islands
    let group_idxs: Vec<Vec<usize>> = rows.iter().map(|g| g.2.clone()).collect();
    for mut list in group_idxs {
        list.sort_by(|&ia, &ib| items[ia].c.cmp(&items[ib].c));
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for s in list {
            let contig = runs.last().and_then(|r| r.last()).is_some_and(|&last| items[s].c == items[last].c + 1);
            if contig {
                if let Some(r) = runs.last_mut() {
                    r.push(s);
                }
            } else {
                runs.push(vec![s]);
            }
        }
        for run in runs {
            let len = run.len();
            let mut mark = vec![false; len];
            if end_islands && len >= icols * 2 + 2 {
                for k in 0..icols {
                    if k < len {
                        mark[k] = true;
                    }
                    if len > k + 1 {
                        mark[len - 1 - k] = true;
                    }
                }
            }
            if max_run > 0.0 {
                let mut n = 0i64;
                let mut k = 0usize;
                while k < len {
                    if mark[k] {
                        n = 0;
                        k += 1;
                        continue;
                    }
                    n += 1;
                    let end_side = if end_islands { icols as i64 } else { 0 };
                    let rhs = len as i64 - end_side - 1;
                    if (n as f64) == max_run && (k as i64 + icols as i64) < rhs {
                        for q in 1..=icols {
                            if k + q < len {
                                mark[k + q] = true;
                            }
                        }
                        k += icols;
                        n = 0;
                    }
                    k += 1;
                }
            }
            for (k, &mk) in mark.iter().enumerate() {
                if mk {
                    items[run[k]].island = true;
                }
            }
            let mut cur: Vec<usize> = Vec::new();
            for &s in &run {
                if items[s].island {
                    cur.push(s);
                } else if !cur.is_empty() {
                    let first = &items[cur[0]];
                    let lasti = items[*cur.last().unwrap_or(&cur[0])].poly;
                    let (u0, va) = (first.poly[0].0, first.poly[0].1);
                    let u1 = lasti[1].0;
                    let vb = first.poly[3].1;
                    let poly = vec![(u0, va), (u1, va), (u1 + g.shear, vb), (u0 + g.shear, vb)];
                    isl.push((poly, cur.len()));
                    cur.clear();
                }
            }
            if !cur.is_empty() {
                let first = &items[cur[0]];
                let lasti = items[*cur.last().unwrap_or(&cur[0])].poly;
                let (u0, va) = (first.poly[0].0, first.poly[0].1);
                let u1 = lasti[1].0;
                let vb = first.poly[3].1;
                let poly = vec![(u0, va), (u1, va), (u1 + g.shear, vb), (u0 + g.shear, vb)];
                isl.push((poly, cur.len()));
            }
        }
    }
    // stalls in row order (band, then side 'l' before 'u'; the JS comparator returns ±1 within a side)
    let mut stalls: Vec<usize> = (0..items.len()).filter(|&i| !items[i].island).collect();
    stalls.sort_by(|&ia, &ib| {
        let a = &items[ia];
        let b = &items[ib];
        let c = if a.band != b.band {
            a.band as f64 - b.band as f64
        } else if a.side < b.side {
            -1.0
        } else {
            1.0
        };
        crate::js::ord(c)
    });
    // accessible spaces, nearest the entrance
    let ent = match o.get("entrance") {
        Some(e) if truthy(Some(e)) && e.get("x").and_then(Value::as_f64).is_some_and(f64::is_finite) => {
            let p = (e.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), e.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN));
            to_frame(p, ph)
        }
        _ => to_frame(b[0], ph),
    };
    let key_of = |s: &Item| format!("{}{}", s.band, s.side);
    let mut by_row: Vec<(String, Vec<(i64, usize)>)> = Vec::new();
    for &s in &stalls {
        let k = key_of(&items[s]);
        if let Some(g) = by_row.iter_mut().find(|g| g.0 == k) {
            g.1.push((items[s].c, s));
        } else {
            by_row.push((k, vec![(items[s].c, s)]));
        }
    }
    let dist = |si: usize, items: &[Item]| -> f64 {
        let c = centroid(&items[si].poly);
        crate::js::hypot(c.0 - ent.0, c.1 - ent.1)
    };
    let mut order = stalls.clone();
    order.sort_by(|&a, &b| crate::js::ord(dist(a, &items) - dist(b, &items)));
    let n_stalls = stalls.len() as f64;
    let acc_opt = o.get("accessible").and_then(Value::as_f64).filter(|v| v.is_finite() && *v >= 0.0);
    let custom = o.get("custom").cloned();
    let mut need;
    let mut picked: (Vec<usize>, Vec<usize>);
    if let Some(a) = acc_opt {
        need = a.floor();
        picked = assign(&mut items, &stalls, &order, &by_row, need);
    } else {
        need = accessible_count(n_stalls, region_sel, custom.as_ref());
        picked = assign(&mut items, &stalls, &order, &by_row, need);
        for _ in 0..4 {
            let total = n_stalls - picked.1.len() as f64;
            let n2 = accessible_count(total, region_sel, custom.as_ref());
            if n2 == need {
                break;
            }
            need = n2;
            picked = assign(&mut items, &stalls, &order, &by_row, need);
        }
    }
    let vans = van_count(picked.0.len() as f64, region_sel);
    let mut acc_sorted = picked.0.clone();
    acc_sorted.sort_by(|&a, &b| crate::js::ord(dist(a, &items) - dist(b, &items)));
    let take = if vans.is_finite() && vans > 0.0 { vans as usize } else { 0 };
    for &s in acc_sorted.iter().take(take) {
        items[s].kind = "van";
    }
    let mut id = 1i64;
    let mut area_stalls = 0.0;
    for &s in &stalls {
        let poly = items[s].poly;
        let wp = world(&poly);
        if items[s].aisle {
            access_out.push(json!({ "poly": poly_json(&wp) }));
            continue;
        }
        area_stalls += poly_area(&wp);
        let row = format!("{}{}", items[s].band, if items[s].side == 'l' { "a" } else { "b" });
        stalls_out.push(json!({
            "id": format!("s{id}"), "poly": poly_json(&wp), "kind": items[s].kind, "row": row, "col": jnum(items[s].c as f64)
        }));
        id += 1;
    }
    let mut area_islands = 0.0;
    for (poly, cols) in &isl {
        let a = poly_area(poly);
        area_islands += a;
        let c = centroid(poly);
        let q = from_frame(c, ph);
        islands_out.push(json!({
            "poly": poly_json(&world(poly)), "area": jnum(a), "center": { "x": jnum(q.0), "y": jnum(q.1) }, "width": jnum(*cols as f64 * g.pitch)
        }));
    }
    let mut area_aisles = 0.0;
    for (bi, band) in best_bands.iter().enumerate() {
        let mut runs: Vec<Vec<&Col>> = Vec::new();
        for col in &band.cols {
            let new_run = runs.last().and_then(|r| r.last()).is_some_and(|last| col.c != last.c + 1);
            if new_run || runs.is_empty() {
                runs.push(Vec::new());
            }
            if let Some(r) = runs.last_mut() {
                r.push(col);
            }
        }
        for run in runs {
            if let (Some(first), Some(last)) = (run.first(), run.last()) {
                let u0 = first.aisle[0].0;
                let u1 = last.aisle[1].0;
                let poly = vec![(u0, band.a_lo), (u1, band.a_lo), (u1, band.a_hi), (u0, band.a_hi)];
                let wp = world(&poly);
                area_aisles += poly_area(&wp);
                let mid = (band.a_lo + band.a_hi) / 2.0;
                let frm = from_frame((u0, mid), ph);
                let to = from_frame((u1, mid), ph);
                aisles_out.push(json!({
                    "band": bi, "poly": poly_json(&wp), "from": { "x": jnum(frm.0), "y": jnum(frm.1) }, "to": { "x": jnum(to.0), "y": jnum(to.1) }
                }));
            }
        }
    }
    let total = stalls_out.len() as f64;
    let accessible_cnt = stalls_out.iter().filter(|s| s["kind"] == json!("accessible") || s["kind"] == json!("van")).count() as f64;
    let van_cnt = stalls_out.iter().filter(|s| s["kind"] == json!("van")).count() as f64;
    let standard = total - accessible_cnt;
    let access_aisles = access_out.len() as f64;
    let islands = islands_out.len() as f64;
    counts = json!({
        "total": jnum(total), "standard": jnum(standard), "accessible": jnum(accessible_cnt), "van": jnum(van_cnt),
        "accessAisles": jnum(access_aisles), "islands": jnum(islands), "required": jnum(need)
    });
    area = json!({
        "lot": jnum(area_lot), "stalls": jnum(area_stalls), "aisles": jnum(area_aisles), "islands": jnum(area_islands),
        "perStall": if total > 0.0 { jnum(area_lot / total) } else { Value::Null }
    });
    // checks
    let acc = region_of(region_sel).get("accessible").cloned().unwrap_or_else(|| json!({}));
    let inch = |i: f64| (i / 12.0) * if units == "m" { FT } else { 1.0 };
    let acc_f = |k: &str| acc.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let stall_w = of("stallW");
    if accessible_cnt < need {
        problems.push(json!({ "code": "access.short", "have": jnum(accessible_cnt), "need": jnum(need) }));
    }
    if accessible_cnt > 0.0 {
        if stall_w < inch(acc_f("carWidthIn")) - 1e-6 {
            problems.push(json!({ "code": "access.width", "have": jnum(stall_w), "need": jnum(inch(acc_f("carWidthIn"))) }));
        }
        if van_cnt > 0.0
            && !(stall_w >= inch(acc_f("vanWidthIn")) - 1e-6)
            && !(stall_w >= inch(acc_f("vanWidthNarrowIn")) - 1e-6 && stall_w >= inch(acc_f("aisleWidthVanNarrowIn")) - 1e-6)
        {
            problems.push(json!({ "code": "access.van", "have": jnum(stall_w) }));
        }
        if stall_w < inch(acc_f("aisleWidthIn")) - 1e-6 {
            problems.push(json!({ "code": "access.aisle", "have": jnum(stall_w), "need": jnum(inch(acc_f("aisleWidthIn"))) }));
        }
    }
    make(&stalls_out, &aisles_out, &access_out, &islands_out, &counts, &area, &orientation, &problems, &notes)
}

// ------------------------------------------------------------------ drains and the graded dish (parking.js)
/// `pickDrains(layout, boundary, spacing)`: drains on the aisle centre lines, one per `spacing` of flow path (the
/// aisle's two ends and evenly spaced points between, then thinned so none is closer than `spacing`); the boundary's
/// centroid when there are no aisles.
pub fn pick_drains(lay: &Value, boundary: &Value, spacing: f64) -> Vec<Value> {
    let mut pts: Vec<P> = Vec::new();
    for a in crate::js::arr(lay.get("aisles")) {
        let getp = |k: &str| -> P {
            let p = a.get(k);
            (
                p.and_then(|x| x.get("x")).and_then(Value::as_f64).unwrap_or(f64::NAN),
                p.and_then(|x| x.get("y")).and_then(Value::as_f64).unwrap_or(f64::NAN),
            )
        };
        let fa = getp("from");
        let tb = getp("to");
        let l = crate::js::hypot(tb.0 - fa.0, tb.1 - fa.1);
        let n_raw = max(1.0, (l / (spacing / 2.0)).ceil());
        let n = if n_raw.is_finite() { n_raw } else { 1.0 };
        let mut k = 0i64;
        while (k as f64) <= n {
            let kf = k as f64;
            pts.push((fa.0 + ((tb.0 - fa.0) * kf) / n, fa.1 + ((tb.1 - fa.1) * kf) / n));
            k += 1;
        }
    }
    if pts.is_empty() {
        let b = parse_pts(Some(boundary));
        let c = centroid(&b);
        return vec![json!({ "x": jnum(c.0), "y": jnum(c.1) })];
    }
    let mut out: Vec<Value> = Vec::new();
    let mut kept: Vec<P> = Vec::new();
    for p in pts {
        if !kept.iter().any(|q| crate::js::hypot(q.0 - p.0, q.1 - p.1) < spacing) {
            kept.push(p);
            out.push(json!({ "x": jnum(p.0), "y": jnum(p.1) }));
        }
    }
    out
}

/// `dishGrade(boundary, drains, { zAt, fallPct, step, units, edgeTol, maxSpots, maxFallPct })`: the surface rises from
/// each drain at `fallPct` so every point falls to its nearest drain; `z0` balances the mean new surface against the
/// ground (`zAt(x, y)`, None when there is no ground), `cut` and `fill` are grid estimates, `edgeStep` the worst step
/// at the outline; `fallPct` is echoed.
pub fn dish_grade(boundary: &Value, drains: &Value, z_at: Option<&dyn Fn(f64, f64) -> f64>, opts: Option<&Value>) -> Value {
    let o = opts.filter(|v| v.is_object());
    let units = if o.and_then(|x| x.get("units")).and_then(Value::as_str) == Some("m") { "m" } else { "ft" };
    let fall_pct = o.and_then(|x| x.get("fallPct")).and_then(Value::as_f64).unwrap_or(1.5);
    let max_spots = o.and_then(|x| x.get("maxSpots")).and_then(Value::as_f64).unwrap_or(2500.0);
    let b: Vec<P> = parse_pts(Some(boundary)).into_iter().filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
    let dr: Vec<P> = parse_pts(Some(drains));
    let make = |spots: &[Value], z0: Value, cut: f64, fill: f64, edge: f64, problems: &[Value]| json!({ "spots": spots, "z0": z0, "fallPct": jnum(fall_pct), "cut": jnum(cut), "fill": jnum(fill), "edgeStep": jnum(edge), "problems": problems });
    if dr.is_empty() || b.len() < 3 {
        return make(&[], Value::Null, 0.0, 0.0, 0.0, &[json!({ "code": "nodrain" })]);
    }
    let s = fall_pct / 100.0;
    let area = poly_area(&b);
    let step_in = match o.and_then(|x| x.get("step")) {
        Some(v) if truthy(Some(v)) => to_number(v),
        _ => {
            if units == "m" {
                3.0
            } else {
                10.0
            }
        }
    };
    let st = max(step_in, (area / max_spots).sqrt());
    let dmin = |x: f64, y: f64| -> f64 {
        let mut m = f64::INFINITY;
        for d in &dr {
            m = min(m, crate::js::hypot(x - d.0, y - d.1));
        }
        m
    };
    let zg = |x: f64, y: f64| -> Option<f64> { z_at.map(|f| f(x, y)).filter(|z| z.is_finite()) };
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in &b {
        min_x = min(min_x, p.0);
        max_x = max(max_x, p.0);
        min_y = min(min_y, p.1);
        max_y = max(max_y, p.1);
    }
    let mut pts: Vec<P> = Vec::new();
    let mut x = min_x + st / 2.0;
    let mut guard = 0usize;
    while x <= max_x && guard < 4_000_000 {
        let mut y = min_y + st / 2.0;
        while y <= max_y && guard < 4_000_000 {
            guard += 1;
            if in_poly(x, y, &b) {
                pts.push((x, y));
            }
            y += st;
        }
        x += st;
    }
    for d in &dr {
        pts.push((d.0, d.1));
    }
    let cells: Vec<(f64, f64, Option<f64>, f64)> = pts.iter().map(|&(px, py)| (px, py, zg(px, py), dmin(px, py))).collect();
    let known: Vec<&(f64, f64, Option<f64>, f64)> = cells.iter().filter(|c| c.2.is_some()).collect();
    let mut problems: Vec<Value> = Vec::new();
    if z_at.is_none() || known.is_empty() {
        problems.push(json!({ "code": "noground" }));
    }
    let mean_d = cells.iter().map(|c| c.3).sum::<f64>() / cells.len() as f64;
    let mean_g = if known.is_empty() { 0.0 } else { known.iter().map(|c| c.2.unwrap_or(f64::NAN)).sum::<f64>() / known.len() as f64 };
    let known_mean_d = if known.is_empty() { mean_d } else { known.iter().map(|c| c.3).sum::<f64>() / known.len() as f64 };
    let z0v = mean_g - s * known_mean_d;
    let cell_a = st * st;
    let (mut cut, mut fill) = (0.0, 0.0);
    let mut spots: Vec<Value> = Vec::with_capacity(cells.len());
    for c in &cells {
        let z = z0v + s * c.3;
        if let Some(g) = c.2
            && !dr.iter().any(|d| d.0 == c.0 && d.1 == c.1)
        {
            if g > z {
                cut += (g - z) * cell_a;
            } else {
                fill += (z - g) * cell_a;
            }
        }
        spots.push(json!({ "x": jnum(c.0), "y": jnum(c.1), "z": jnum(z) }));
    }
    let mut worst = 0.0f64;
    for i in 0..b.len() {
        let a = b[i];
        let bb = b[(i + 1) % b.len()];
        let n = max(1.0, (crate::js::hypot(bb.0 - a.0, bb.1 - a.1) / st).ceil());
        let mut k = 0i64;
        while (k as f64) < n {
            let kf = k as f64;
            let px = a.0 + ((bb.0 - a.0) * kf) / n;
            let py = a.1 + ((bb.1 - a.1) * kf) / n;
            if let Some(g) = zg(px, py) {
                worst = max(worst, (z0v + s * dmin(px, py) - g).abs());
            }
            k += 1;
        }
    }
    let tol = match o.and_then(|x| x.get("edgeTol")).filter(|v| !v.is_null()).and_then(Value::as_f64) {
        Some(v) => v,
        None => {
            if units == "m" {
                0.3
            } else {
                1.0
            }
        }
    };
    if z_at.is_some() && worst > tol {
        problems.push(json!({ "code": "edgestep", "step": jnum(worst), "tol": jnum(tol) }));
    }
    if let Some(mf) = o.and_then(|x| x.get("maxFallPct")).filter(|v| !v.is_null()).and_then(Value::as_f64)
        && fall_pct > mf + 1e-9
    {
        problems.push(json!({ "code": "fall.steep", "have": jnum(fall_pct), "limit": jnum(mf) }));
    }
    if fall_pct < 0.5 {
        problems.push(json!({ "code": "fall.flat", "have": jnum(fall_pct) }));
    }
    make(&spots, jnum(z0v), cut, fill, worst, &problems)
}

// ------------------------------------------------------------------ drawing and schedule (parking.js)
/// `LAYER_DEFS`: the plan layers of a parking lot — `[layer, key, color]`.
pub fn layer_defs() -> Value {
    json!([
        ["C-PARK-STALL", "pk.layer.stall", 7],
        ["C-PARK-ADA", "pk.layer.ada", 5],
        ["C-PARK-ISLAND", "pk.layer.island", 3],
        ["C-PARK-AISLE", "pk.layer.aisle", 8],
        ["C-PARK-DRAIN", "pk.layer.drain", 4],
        ["C-PARK-TEXT", "pk.layer.text", 7]
    ])
}

/// `sceneItems(layout, drains, { mmPerUnit })`: the plan items — stalls (standard on `C-PARK-STALL`, accessible / van on
/// `C-PARK-ADA`), each access aisle and its three cross lines, the islands, the aisle centre lines, the two diagonals of
/// each drain mark (0.6 units / mmPerUnit) and the `V` / `A` labels.
pub fn scene_items(lay: &Value, drains: &Value, mm_per_unit: f64) -> Vec<Value> {
    let k = 1.0 / mm_per_unit;
    let mut items: Vec<Value> = Vec::new();
    let stalls = crate::js::arr(lay.get("stalls"));
    for s in stalls {
        let kind = s.get("kind").and_then(Value::as_str).unwrap_or("");
        let layer = if kind == "standard" { "C-PARK-STALL" } else { "C-PARK-ADA" };
        let poly = s.get("poly").cloned().unwrap_or_else(|| json!([]));
        items.push(json!({ "layer": layer, "kind": "poly", "closed": true, "pts": poly }));
    }
    for s in crate::js::arr(lay.get("accessAisles")) {
        let poly = s.get("poly").cloned().unwrap_or_else(|| json!([]));
        items.push(json!({ "layer": "C-PARK-ADA", "kind": "poly", "closed": true, "pts": poly.clone() }));
        let pts = crate::js::arr(Some(&poly));
        let getp = |i: usize| -> P {
            (
                pts.get(i).and_then(|p| p.get("x")).and_then(Value::as_f64).unwrap_or(f64::NAN),
                pts.get(i).and_then(|p| p.get("y")).and_then(Value::as_f64).unwrap_or(f64::NAN),
            )
        };
        let (a, b, c, d) = (getp(0), getp(1), getp(3), getp(2));
        for i in 1..4 {
            let f = i as f64 / 4.0;
            items.push(json!({
                "layer": "C-PARK-ADA", "kind": "poly",
                "pts": [
                    { "x": jnum(a.0 + (b.0 - a.0) * f), "y": jnum(a.1 + (b.1 - a.1) * f) },
                    { "x": jnum(c.0 + (d.0 - c.0) * f), "y": jnum(c.1 + (d.1 - c.1) * f) }
                ]
            }));
        }
    }
    for s in crate::js::arr(lay.get("islands")) {
        let poly = s.get("poly").cloned().unwrap_or_else(|| json!([]));
        items.push(json!({ "layer": "C-PARK-ISLAND", "kind": "poly", "closed": true, "pts": poly }));
    }
    for a in crate::js::arr(lay.get("aisles")) {
        items.push(json!({
            "layer": "C-PARK-AISLE", "kind": "poly",
            "pts": [a.get("from").cloned().unwrap_or(Value::Null), a.get("to").cloned().unwrap_or(Value::Null)]
        }));
    }
    let r = 0.6 * k;
    for d in crate::js::arr(Some(drains)) {
        let x = d.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let y = d.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
        items.push(json!({
            "layer": "C-PARK-DRAIN", "kind": "poly",
            "pts": [{ "x": jnum(x - r), "y": jnum(y - r) }, { "x": jnum(x + r), "y": jnum(y + r) }]
        }));
        items.push(json!({
            "layer": "C-PARK-DRAIN", "kind": "poly",
            "pts": [{ "x": jnum(x - r), "y": jnum(y + r) }, { "x": jnum(x + r), "y": jnum(y - r) }]
        }));
    }
    for s in stalls {
        let kind = s.get("kind").and_then(Value::as_str).unwrap_or("");
        if kind != "standard" {
            let pts: Vec<P> = crate::js::arr(s.get("poly"))
                .iter()
                .map(|p| (p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN)))
                .collect();
            let c = centroid(&pts);
            items.push(json!({
                "layer": "C-PARK-TEXT", "kind": "text", "x": jnum(c.0), "y": jnum(c.1), "rot": jnum(0.0), "mm": jnum(1.6),
                "align": "center", "text": if kind == "van" { "V" } else { "A" }
            }));
        }
    }
    items
}

/// `scheduleRows(layout)`: the schedule table — `[item, qty, area]` for stalls, standard, accessible, van,
/// accessAisles, islands, aisles and the lot.
pub fn schedule_rows(lay: &Value) -> Vec<Value> {
    let c = lay.get("counts").cloned().unwrap_or_else(|| json!({}));
    let a = lay.get("area").cloned().unwrap_or_else(|| json!({}));
    let get = |v: &Value, k: &str| v.get(k).cloned().unwrap_or(Value::Null);
    let aisles_len = crate::js::arr(lay.get("aisles")).len() as f64;
    vec![
        json!(["stalls", get(&c, "total"), get(&a, "stalls")]),
        json!(["standard", get(&c, "standard"), Value::Null]),
        json!(["accessible", get(&c, "accessible"), Value::Null]),
        json!(["van", get(&c, "van"), Value::Null]),
        json!(["accessAisles", get(&c, "accessAisles"), Value::Null]),
        json!(["islands", get(&c, "islands"), get(&a, "islands")]),
        json!(["aisles", jnum(aisles_len), get(&a, "aisles")]),
        json!(["lot", jnum(1.0), get(&a, "lot")]),
    ]
}

/// `scheduleCsv(layout, units)`: the schedule as a CSV with every cell quoted, the area to 3 decimals, a trailing
/// newline; `units` defaults to `ft`.
pub fn schedule_csv(lay: &Value, units: Option<&str>) -> String {
    let units = units.unwrap_or("ft");
    let q = |v: &str| format!("\"{}\"", v.replace('"', "\"\""));
    let mut out = ["item", "qty", &format!("area_{units}2")].map(q).join(",");
    for r in schedule_rows(lay) {
        let row = crate::js::arr(Some(&r));
        let name = row.first().map(|v| crate::js::string_or_empty(Some(v))).unwrap_or_default();
        let qty = row.get(1).map(|v| crate::js::to_js_string(v)).unwrap_or_default();
        let area = match row.get(2) {
            None | Some(Value::Null) => String::new(),
            Some(v) => crate::js::to_js_string(&jnum(r3(v.as_f64().unwrap_or(f64::NAN)))),
        };
        out.push('\n');
        out.push_str(&[q(&name), q(&qty), q(&area)].join(","));
    }
    out.push('\n');
    out
}

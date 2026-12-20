//! parking.js (0.10 SU.1815): the parking lot generator — the default stall / aisle sizes (`defaults`, from
//! parking-tables.js and landscape/parking-regions.js), the accessible-space count (`accessibleCount`, `vanCount`), the
//! polygon area (`polyArea`). The layout, drains, dish grading, scene items and schedule follow in later slices.

use crate::js::{jnum, max, round, to_number, truthy};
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
    let (w_ft, l_ft) = if a == 0.0 {
        (num(st.get("parallelWFt")), num(st.get("parallelLFt")))
    } else {
        (num(st.get("wFt")), num(st.get("lFt")))
    };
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

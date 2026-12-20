//! landscape/parking-regions.js (SU.1815): the stall and aisle sizes for regions other than the US — reference data in
//! metres with its sources (`read: false`), the cited fields of the two UK sources (0.13 FX.720), `citedFor` and
//! `forUnits` (the same in project units, `read` and `source` kept; null for an unknown id).

use crate::js::{jnum, round, truthy};
use serde_json::{Map, Value, json};

const READ: &str = "2026-12-02";
const SURREY_SOURCE: &str = "Surrey County Council, Healthy Streets for Surrey, section 10.4 Parking space dimensions";
const SURREY_URL: &str =
    "https://www.surreycc.gov.uk/land-planning-and-development/healthy-streets/requirements-and-guidance/section?id=10.4";
const BUCKS_SOURCE: &str =
    "Buckinghamshire Council, Parking guidance for new developments, Blue Badge parking, Table 13 (district standards and DfT Traffic Advisory Leaflet 5/95)";
const BUCKS_URL: &str =
    "https://www.buckinghamshire.gov.uk/planning-and-building-control/planning-policy/local-planning-guidance/parking-guidance-for-new-developments/blue-badge-parking";

fn cite(source: &str, url: &str, note: Option<&str>) -> Value {
    let mut m = Map::new();
    m.insert("source".into(), json!(source));
    m.insert("url".into(), json!(url));
    m.insert("read".into(), json!(READ));
    if let Some(n) = note {
        m.insert("note".into(), json!(n));
    }
    Value::Object(m)
}

fn cite_field(field: &str, value: Value, source: &str, url: &str, note: Option<&str>) -> Value {
    let mut c = cite(source, url, note);
    if let Some(o) = c.as_object_mut() {
        o.insert("field".into(), json!(field));
        o.insert("value".into(), value);
    }
    c
}

fn stall(w: f64, l: f64, pw: f64, pl: f64) -> Value {
    json!({ "w": jnum(w), "l": jnum(l), "parallelW": jnum(pw), "parallelL": jnum(pl) })
}

/// `REGIONS`: the regional reference tables (`uk`, `uk-surrey`, `uk-bucks`, `au`, `eu`), every entry `read: false`
/// unless a field is listed in its `cited`.
pub fn regions() -> Value {
    let uk_cited = vec![cite_field(
        "accessibleStall.l",
        jnum(5.0),
        SURREY_SOURCE,
        SURREY_URL,
        Some("the echelon figure; the generic UK table is otherwise not read"),
    )];
    let surrey_cited = vec![
        cite_field("stall.w", jnum(2.4), SURREY_SOURCE, SURREY_URL, None),
        cite_field("stall.l", jnum(4.8), SURREY_SOURCE, SURREY_URL, None),
        cite_field("stall.parallelW", jnum(2.0), SURREY_SOURCE, SURREY_URL, None),
        cite_field("stall.parallelL", jnum(6.0), SURREY_SOURCE, SURREY_URL, None),
        cite_field("accessibleStall.w", jnum(2.8), SURREY_SOURCE, SURREY_URL, None),
        cite_field("accessibleStall.l", jnum(4.8), SURREY_SOURCE, SURREY_URL, None),
        cite_field("accessibleStall.aisleW", jnum(1.2), SURREY_SOURCE, SURREY_URL, Some("between two disabled bays")),
        cite_field(
            "extra.nextToObstruction",
            jnum(0.5),
            SURREY_SOURCE,
            SURREY_URL,
            Some("added to a bay next to a wall, fence, hedge or tree"),
        ),
        cite_field("extra.echelon", json!("2.4 x 4.8; disabled 3.6 x 5.0"), SURREY_SOURCE, SURREY_URL, None),
        cite_field(
            "extra.parallelAccessible",
            json!("2.7 x 6.6 minimum, 3.6 x 6.6 preferred"),
            SURREY_SOURCE,
            SURREY_URL,
            None,
        ),
        cite_field("extra.curtilage", json!("2.6 x 4.8; disabled 3.6 x 4.8"), SURREY_SOURCE, SURREY_URL, None),
    ];
    let bucks_cited = vec![
        cite_field(
            "accessibleStall.w",
            jnum(3.8),
            BUCKS_SOURCE,
            BUCKS_URL,
            Some("off-street, adjacent; 1.2 m may be shared between two"),
        ),
        cite_field("accessibleStall.l", jnum(5.1), BUCKS_SOURCE, BUCKS_URL, Some("off-street, adjacent")),
        cite_field("extra.offStreetParallel", json!("3.8 x 6.6"), BUCKS_SOURCE, BUCKS_URL, None),
        cite_field("extra.onStreetAngled", json!("3.3 x 5.1"), BUCKS_SOURCE, BUCKS_URL, None),
        cite_field(
            "extra.onStreetParallel",
            json!("3.0 x 6.6 (3.3 if the footway cannot be reached)"),
            BUCKS_SOURCE,
            BUCKS_URL,
            None,
        ),
    ];
    let mut out = Map::new();
    out.insert(
        "uk".into(),
        json!({
            "name": "United Kingdom",
            "source": "Manual for Streets 2 and BS 8300 (accessible bays), local parking standards: read the edition you design to",
            "read": false,
            "stall": stall(2.4, 4.8, 2.0, 6.0), "aisle": { "one": jnum(3.6), "two": jnum(6.0) },
            "accessibleStall": { "w": jnum(3.6), "l": jnum(5.0), "aisleW": jnum(0.0) }, "accessibleCount": null,
            "cited": uk_cited
        }),
    );
    out.insert(
        "uk-surrey".into(),
        json!({
            "name": "United Kingdom (Surrey County Council)", "source": SURREY_SOURCE, "read": false,
            "stall": stall(2.4, 4.8, 2.0, 6.0), "aisle": { "one": jnum(3.6), "two": jnum(6.0) },
            "accessibleStall": { "w": jnum(2.8), "l": jnum(4.8), "aisleW": jnum(1.2) }, "accessibleCount": null,
            "extra": {
                "nextToObstruction": jnum(0.5),
                "echelon": { "w": jnum(2.4), "l": jnum(4.8), "accessible": { "w": jnum(3.6), "l": jnum(5.0) } },
                "parallelAccessible": { "w": jnum(2.7), "l": jnum(6.6), "preferredW": jnum(3.6) },
                "curtilage": { "w": jnum(2.6), "l": jnum(4.8), "accessible": { "w": jnum(3.6), "l": jnum(4.8) } }
            },
            "cited": surrey_cited
        }),
    );
    out.insert(
        "uk-bucks".into(),
        json!({
            "name": "United Kingdom (Buckinghamshire Council, accessible bays)", "source": BUCKS_SOURCE, "read": false,
            "stall": stall(2.4, 4.8, 2.0, 6.0), "aisle": { "one": jnum(3.6), "two": jnum(6.0) },
            "accessibleStall": { "w": jnum(3.8), "l": jnum(5.1), "aisleW": jnum(0.0) }, "accessibleCount": null,
            "extra": {
                "offStreetParallel": { "w": jnum(3.8), "l": jnum(6.6) },
                "onStreetAngled": { "w": jnum(3.3), "l": jnum(5.1) },
                "onStreetParallel": { "w": jnum(3.0), "l": jnum(6.6), "ifFootwayNotReachable": jnum(3.3) },
                "sharedZone": jnum(1.2)
            },
            "cited": bucks_cited
        }),
    );
    out.insert(
        "au".into(),
        json!({
            "name": "Australia and New Zealand",
            "source": "AS/NZS 2890.1 (off-street parking) and AS/NZS 2890.6 (accessible parking): read the edition you design to",
            "read": false,
            "stall": stall(2.4, 5.4, 2.3, 6.7), "aisle": { "one": jnum(5.8), "two": jnum(5.8) },
            "accessibleStall": { "w": jnum(2.4), "l": jnum(5.4), "aisleW": jnum(2.4) }, "accessibleCount": null
        }),
    );
    out.insert(
        "eu".into(),
        json!({
            "name": "Continental Europe (generic)",
            "source": "The national garage or parking regulation of the country (for example the German EAR / Garagenverordnung): read the one that applies",
            "read": false,
            "stall": stall(2.5, 5.0, 2.0, 6.0), "aisle": { "one": jnum(4.0), "two": jnum(6.0) },
            "accessibleStall": { "w": jnum(3.5), "l": jnum(5.0), "aisleW": jnum(0.0) }, "accessibleCount": null
        }),
    );
    Value::Object(out)
}

/// `IDS`: the region ids in their table order.
pub fn ids() -> Vec<&'static str> {
    vec!["uk", "uk-surrey", "uk-bucks", "au", "eu"]
}

/// `citedFor(id, field)`: the citation of one value (`stall.w`, `accessibleStall.aisleW`, …) as `{ source, url, read }`
/// (and `note` when there is one), or null when that value was not read against a printed source.
pub fn cited_for(id: &str, field: &str) -> Value {
    let regs = regions();
    let Some(r) = regs.get(id) else { return Value::Null };
    let Some(c) = crate::js::arr(r.get("cited")).iter().find(|x| x.get("field").and_then(Value::as_str) == Some(field)) else {
        return Value::Null;
    };
    let mut m = Map::new();
    for k in ["source", "url", "read"] {
        if let Some(v) = c.get(k) {
            m.insert(k.into(), v.clone());
        }
    }
    if let Some(n) = c.get("note").filter(|v| truthy(Some(v))) {
        m.insert("note".into(), n.clone());
    }
    Value::Object(m)
}

/// `forUnits(id, units)`: the region's sizes in project units (feet when `units == "ft"`, rounded to 3 decimals),
/// `read` and `source` kept; null for an unknown id.
pub fn for_units(id: &str, units: &str) -> Value {
    let regs = regions();
    let Some(r) = regs.get(id) else { return Value::Null };
    let f = if units == "ft" { 1.0 / 0.3048 } else { 1.0 };
    let c = |v: f64| round(v * f * 1000.0) / 1000.0;
    let scale = |x: Option<&Value>| -> Value {
        match x.and_then(Value::as_object) {
            Some(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), jnum(c(v.as_f64().unwrap_or(f64::NAN))))).collect()),
            None => Value::Null,
        }
    };
    json!({
        "id": id,
        "name": r.get("name").cloned().unwrap_or(Value::Null),
        "source": r.get("source").cloned().unwrap_or(Value::Null),
        "read": r.get("read").cloned().unwrap_or(Value::Null),
        "stall": scale(r.get("stall")),
        "aisle": scale(r.get("aisle")),
        "accessibleStall": scale(r.get("accessibleStall")),
        "accessibleCount": r.get("accessibleCount").cloned().unwrap_or(Value::Null),
        "cited": r.get("cited").cloned().unwrap_or_else(|| json!([])),
        "units": if units == "ft" { "ft" } else { "m" }
    })
}

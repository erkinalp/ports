//! landscape/parking-regions.js (SU.1815 / 0.13 FX.720): the regional stall and aisle references, the cited fields and
//! `forUnits` (metres or feet).

use cc_civil::parking_regions::{cited_for, for_units, ids, regions};
use serde_json::{Value, json};

#[test]
fn the_regional_tables_their_citations_and_units() {
    assert_eq!(ids(), vec!["uk", "uk-surrey", "uk-bucks", "au", "eu"]);
    let r = regions();
    let uk = &r["uk"];
    assert_eq!(uk["name"], json!("United Kingdom"));
    assert_eq!(uk["read"], json!(false));
    assert_eq!(uk["stall"], json!({ "w": 2.4, "l": 4.8, "parallelW": 2.0, "parallelL": 6.0 }));
    assert_eq!(uk["aisle"], json!({ "one": 3.6, "two": 6.0 }));
    assert_eq!(uk["accessibleStall"], json!({ "w": 3.6, "l": 5.0, "aisleW": 0.0 }));
    assert_eq!(uk["accessibleCount"], Value::Null);
    assert_eq!(uk["cited"].as_array().unwrap().len(), 1);
    assert_eq!(uk["cited"][0]["field"], json!("accessibleStall.l"));
    assert_eq!(uk["cited"][0]["value"].as_f64(), Some(5.0));
    assert_eq!(uk["cited"][0]["read"], json!("2026-12-02"));
    assert_eq!(uk["cited"][0]["note"], json!("the echelon figure; the generic UK table is otherwise not read"));
    // the two UK sources' extra fields
    let surrey = &r["uk-surrey"];
    assert_eq!(surrey["extra"]["nextToObstruction"].as_f64(), Some(0.5));
    assert_eq!(surrey["extra"]["parallelAccessible"]["preferredW"].as_f64(), Some(3.6));
    assert_eq!(surrey["extra"]["echelon"]["accessible"], json!({ "w": 3.6, "l": 5.0 }));
    assert_eq!(surrey["cited"].as_array().unwrap().len(), 11);
    let bucks = &r["uk-bucks"];
    assert_eq!(bucks["accessibleStall"], json!({ "w": 3.8, "l": 5.1, "aisleW": 0.0 }));
    assert_eq!(bucks["extra"]["sharedZone"].as_f64(), Some(1.2));
    assert_eq!(bucks["extra"]["onStreetParallel"]["ifFootwayNotReachable"].as_f64(), Some(3.3));
    assert_eq!(bucks["cited"].as_array().unwrap().len(), 5);
    let au = &r["au"];
    assert_eq!(au["stall"], json!({ "w": 2.4, "l": 5.4, "parallelW": 2.3, "parallelL": 6.7 }));
    assert_eq!(au["aisle"], json!({ "one": 5.8, "two": 5.8 }));
    assert_eq!(au["accessibleStall"], json!({ "w": 2.4, "l": 5.4, "aisleW": 2.4 }));
    let eu = &r["eu"];
    assert_eq!(eu["stall"], json!({ "w": 2.5, "l": 5.0, "parallelW": 2.0, "parallelL": 6.0 }));
    assert_eq!(eu["aisle"], json!({ "one": 4.0, "two": 6.0 }));
    // the citations: the value's source / url / read, with the note when there is one, else null
    let c = cited_for("uk", "accessibleStall.l");
    assert_eq!(c["read"], json!("2026-12-02"));
    assert!(c["url"].as_str().unwrap().contains("surreycc.gov.uk"));
    assert!(c["source"].as_str().unwrap().starts_with("Surrey County Council, Healthy Streets for Surrey"));
    assert_eq!(c["note"], json!("the echelon figure; the generic UK table is otherwise not read"));
    let c2 = cited_for("uk-surrey", "stall.w");
    assert_eq!(c2["source"], c["source"]);
    assert!(c2.get("note").is_none(), "no note on stall.w");
    let c3 = cited_for("uk-surrey", "accessibleStall.aisleW");
    assert_eq!(c3["note"], json!("between two disabled bays"));
    let c4 = cited_for("uk-bucks", "extra.onStreetParallel");
    assert!(c4["url"].as_str().unwrap().contains("buckinghamshire.gov.uk"));
    assert_eq!(cited_for("au", "stall.w"), Value::Null, "au has no cited fields");
    assert_eq!(cited_for("nowhere", "stall.w"), Value::Null);
    // forUnits in metres: the same numbers, the metadata kept
    let m = for_units("uk-surrey", "m");
    assert_eq!(m["id"], json!("uk-surrey"));
    assert_eq!(m["name"], json!("United Kingdom (Surrey County Council)"));
    assert_eq!(m["source"], surrey["source"]);
    assert_eq!(m["read"], json!(false));
    assert_eq!(m["stall"], json!({ "w": 2.4, "l": 4.8, "parallelW": 2.0, "parallelL": 6.0 }));
    assert_eq!(m["aisle"], json!({ "one": 3.6, "two": 6.0 }));
    assert_eq!(m["accessibleStall"], json!({ "w": 2.8, "l": 4.8, "aisleW": 1.2 }));
    assert_eq!(m["accessibleCount"], Value::Null);
    assert_eq!(m["cited"].as_array().unwrap().len(), 11);
    assert_eq!(m["units"], json!("m"));
    // forUnits in feet: metres / 0.3048 rounded to 3 decimals
    let ft = for_units("uk-surrey", "ft");
    assert_eq!(ft["stall"], json!({ "w": 7.874, "l": 15.748, "parallelW": 6.562, "parallelL": 19.685 }));
    assert_eq!(ft["aisle"], json!({ "one": 11.811, "two": 19.685 }));
    assert_eq!(ft["accessibleStall"], json!({ "w": 9.186, "l": 15.748, "aisleW": 3.937 }));
    assert_eq!(ft["units"], json!("ft"));
    // the default units are metres
    let d = for_units("au", "m");
    assert_eq!(d["stall"], json!({ "w": 2.4, "l": 5.4, "parallelW": 2.3, "parallelL": 6.7 }));
    assert_eq!(d["aisle"], json!({ "one": 5.8, "two": 5.8 }));
    assert_eq!(d["accessibleStall"], json!({ "w": 2.4, "l": 5.4, "aisleW": 2.4 }));
    assert_eq!(d["cited"], json!([]));
    assert_eq!(for_units("nowhere", "m"), Value::Null);
}

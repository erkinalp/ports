//! solar-run.js's `crsSite`: the array's place on Earth from the project's CRS at the region's middle.

use cc_civil::project::Project;
use cc_io_civil::solar_run::crs_site;
use serde_json::{Value, json};

#[test]
fn the_region_middle_is_taken_to_lon_lat() {
    let mut p = Project::new();
    // no CRS: null
    assert_eq!(crs_site(&p, Some(&json!([{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }]))), Value::Null);
    // a geographic CRS is the identity on lon / lat
    p.change("crs", &mut |s: &mut Value| {
        s["crs"] = json!({ "proj4": "+proj=longlat +datum=WGS84" });
    });
    // the mean of (-105, 40), (-104, 41), (-105, 40) = (-104.666666..., 40.333333...), rounded to 5 decimals
    let v = crs_site(&p, Some(&json!([{ "x": -105, "y": 40 }, { "x": -104, "y": 41 }, { "x": -105, "y": 40 }])));
    assert_eq!(v["lat"].as_f64(), Some(40.33333), "lat: {v}");
    assert_eq!(v["lon"].as_f64(), Some(-104.66667), "lon: {v}");
    // no polygon, an empty polygon or a non-array: null
    assert_eq!(crs_site(&p, None), Value::Null);
    assert_eq!(crs_site(&p, Some(&json!([]))), Value::Null);
    assert_eq!(crs_site(&p, Some(&json!({}))), Value::Null);
    // a single point rounds to 5 decimals
    let one = crs_site(&p, Some(&json!([{ "x": 10.1234567, "y": 45.9876543 }])));
    assert_eq!(one["lat"].as_f64(), Some(45.98765));
    assert_eq!(one["lon"].as_f64(), Some(10.12346));
    // the local frame maps project coordinates to the grid before the projection
    p.change("local", &mut |s: &mut Value| {
        s["crs"] =
            json!({ "proj4": "+proj=longlat +datum=WGS84", "local": { "from": [0, 0], "to": [-105, 40], "rotation": 0, "scale": 1 } });
    });
    let l = crs_site(&p, Some(&json!([{ "x": 0, "y": 0 }, { "x": 0, "y": 0 }, { "x": 0, "y": 0 }])));
    assert_eq!(l["lon"].as_f64(), Some(-105.0), "the local origin maps to the grid origin");
    assert_eq!(l["lat"].as_f64(), Some(40.0));
    // a CRS that cannot be framed: null (the JS catch)
    p.change("bad", &mut |s: &mut Value| {
        s["crs"] = json!({ "proj4": "+proj=nope +datum=WGS84" });
    });
    assert_eq!(crs_site(&p, Some(&json!([{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }, { "x": 2, "y": 2 }]))), Value::Null);
}

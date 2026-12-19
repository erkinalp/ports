//! C5 GIS analysis, symbology and table (gis-analysis.js, gis-symbology.js, gis-table.js) against the hand-worked values
//! of the frozen tests: class breaks and ramps, compile / clean symbology, the attribute table (coerce, sort, filter,
//! fields, calculator, CSV), geometry distance / within, measure, statistics, the attribute query language, buffers,
//! overlay, dissolve and spatial join.

use cc_civil::gis_analysis as ga;
use cc_civil::gis_symbology as gs;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn sq(x: f64, y: f64, w: f64, h: f64) -> Value {
    json!([[[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]]])
}
fn poly(x: f64, y: f64, w: f64, h: f64) -> Value {
    json!({ "t": "pg", "c": [sq(x, y, w, h)] })
}
fn pt(x: f64, y: f64) -> Value {
    json!({ "t": "pt", "c": [x, y] })
}
fn layer(name: &str, geom: &str, fields: Value, features: Vec<Value>) -> Value {
    json!({ "name": name, "geom": geom, "fields": fields, "features": features })
}
fn feat(g: Value, p: Value) -> Value {
    json!({ "g": g, "p": p })
}
fn area_of(layer: &Value) -> f64 {
    layer["features"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|f| {
            let m = ga::to_multi(&f["g"]);
            cc_civil::gis_poly::area(&m)
        })
        .sum()
}

#[test]
fn class_breaks_ramps_and_compile() {
    let v: Vec<Value> = (1..=10).map(|i| json!(i)).collect();
    assert_eq!(gs::equal_interval(&[json!(0), json!(30)], 3), vec![0.0, 10.0, 20.0, 30.0]);
    assert_eq!(gs::equal_interval(&[json!(2), json!(4), json!(11)], 3), vec![2.0, 5.0, 8.0, 11.0]);
    assert_eq!(gs::quantile(&v, 2), vec![1.0, 5.5, 10.0]);
    assert_eq!(gs::quantile(&v, 4), vec![1.0, 3.25, 5.5, 7.75, 10.0]);
    assert_eq!(gs::quantile(&[json!(5), json!(5), json!(5), json!(5), json!(9)], 4), vec![5.0, 9.0]);
    assert_eq!(
        gs::natural_breaks(&[json!(1), json!(2), json!(3), json!(10), json!(11), json!(12), json!(100), json!(101), json!(102)], 3).0,
        vec![1.0, 3.0, 12.0, 102.0]
    );
    assert_eq!(gs::natural_breaks(&[json!(1), json!(1), json!(2), json!(2), json!(50), json!(51), json!(52)], 2).0, vec![1.0, 2.0, 52.0]);
    assert_eq!(gs::natural_breaks(&[json!(5), json!(5), json!(5)], 3).0, vec![5.0, 5.0]);
    let data: Vec<Value> = [1, 2, 4, 7, 8, 15, 16, 30].iter().map(|i| json!(i)).collect();
    assert_eq!(gs::natural_breaks(&data, 3).0, vec![1.0, 8.0, 16.0, 30.0]);
    assert_eq!(
        [
            gs::class_index(Some(0.0), &[0.0, 10.0, 20.0, 30.0]),
            gs::class_index(Some(10.0), &[0.0, 10.0, 20.0, 30.0]),
            gs::class_index(Some(10.0001), &[0.0, 10.0, 20.0, 30.0]),
            gs::class_index(Some(30.0), &[0.0, 10.0, 20.0, 30.0]),
            gs::class_index(Some(31.0), &[0.0, 10.0, 20.0, 30.0]),
            gs::class_index(None, &[0.0, 10.0, 20.0, 30.0])
        ],
        [0, 0, 1, 2, -1, -1],
        "a value on a break goes to the lower class; outside and null are none"
    );
    let big: Vec<Value> = (0..4000).map(|i: i64| json!((i % 7) * 100 + (i % 13))).collect();
    let (nb, approx) = gs::classify(&big, "natural", 5);
    assert!(approx && nb.len() >= 3 && nb[0] == 0.0, "natural breaks on 4000 values use 1,500 sample values and say so");
    assert_eq!(gs::ramp_colors("viridis", 5, false), vec!["#440154", "#3b528b", "#21918c", "#5ec962", "#fde725"]);
    assert_eq!(gs::ramp_colors("viridis", 5, true)[0], "#fde725");
    assert_eq!(gs::ramp_colors("okabe", 3, false), vec!["#0072b2", "#e69f00", "#009e73"]);
    assert_eq!(gs::lerp_hex("#000000", "#ffffff", 0.5), "#808080");
    for id in ["viridis", "cividis"] {
        let lum: Vec<f64> = gs::ramp_colors(id, 9, false).iter().map(|h| gs::luminance(h)).collect();
        assert!(lum.windows(2).all(|w| w[1] > w[0]), "{id}: steadily lighter");
    }
    assert!(
        gs::ramp_colors("blues", 9, false).iter().map(|h| gs::luminance(h)).collect::<Vec<_>>().windows(2).all(|w| w[1] < w[0]),
        "blues: steadily darker"
    );
    assert_eq!(gs::cvd_simulate("#ffffff", "deutan"), "#ffffff", "white stays white");
    // compile
    let fields = json!([{ "name": "Species", "type": "text" }, { "name": "DBH", "type": "number" }]);
    let sp: Vec<Option<&str>> = vec![Some("Oak"), Some("Oak"), Some("Elm"), Some("Elm"), Some("Elm"), Some("Ash"), None, Some("Oak")];
    let feats: Vec<Value> = sp
        .iter()
        .enumerate()
        .map(|(i, s)| {
            feat(
                pt(i as f64 * 10.0, 0.0),
                json!({ "Species": s.map_or(Value::Null, |x| json!(x)), "DBH": if i == 7 { Value::Null } else { json!((i + 1) * 5) } }),
            )
        })
        .collect();
    let l = json!({ "name": "Trees", "geom": "pt", "fields": fields, "features": feats, "symbology": { "mode": "categorized", "field": "Species", "ramp": "okabe" } });
    let c = gs::compile(&l, feats.as_slice(), "#1e48c8");
    let cl = c["classes"].as_array().cloned().unwrap_or_default();
    assert_eq!(
        cl.iter().map(|k| (k["label"].as_str().unwrap_or(""), k["count"].as_u64().unwrap_or(0))).collect::<Vec<_>>(),
        vec![("Ash", 1), ("Elm", 3), ("Oak", 3), ("", 1)],
        "categorized: Ash 1, Elm 3, Oak 3 and one no-value class"
    );
    assert_eq!(c["classOf"], json!([2, 2, 1, 1, 1, 0, 3, 2]));
    assert_eq!(c["classes"][3]["kind"], json!("none"));
    let l2 = json!({ "name": "Trees", "geom": "pt", "fields": fields, "features": feats, "symbology": { "mode": "graduated", "field": "DBH", "method": "equal", "classes": 3, "ramp": "viridis" } });
    let g = gs::compile(&l2, feats.as_slice(), "#1e48c8");
    assert_eq!(g["breaks"], json!([5.0, 15.0, 25.0, 35.0]));
    assert_eq!(
        g["classes"].as_array().map(|a| a.iter().take(3).map(|k| k["count"].as_u64().unwrap_or(0)).collect::<Vec<_>>()),
        Some(vec![3, 2, 2])
    );
    assert_eq!(g["classes"][0]["label"], json!("5 – 15"));
    assert_eq!(g["classes"][3]["count"], json!(1));
    let q = gs::compile(
        &json!({ "name": "Trees", "geom": "pt", "fields": fields, "features": feats, "symbology": { "mode": "graduated", "field": "DBH", "method": "quantile", "classes": 2 } }),
        feats.as_slice(),
        "#1e48c8",
    );
    assert_eq!(q["breaks"], json!([5.0, 20.0, 35.0]));
    let z = gs::compile(
        &json!({ "name": "Trees", "geom": "pt", "fields": fields, "features": feats, "symbology": { "mode": "single", "sizeField": "DBH", "sizeMin": 1, "sizeMax": 3 } }),
        feats.as_slice(),
        "#1e48c8",
    );
    let sz = z["size"].as_array().cloned().unwrap_or_default();
    near(sz[0].as_f64().unwrap_or(0.0), 1.0, 1e-6, "smallest sizeMin");
    near(sz[6].as_f64().unwrap_or(0.0), 3.0, 1e-6, "largest sizeMax");
    near(sz[3].as_f64().unwrap_or(0.0), 2.0, 1e-6, "20 halfway");
    near(sz[7].as_f64().unwrap_or(0.0), 1.0, 1e-6, "no value sizeMin");
    // cleanSymbology
    let f = fields.clone();
    assert!(
        gs::clean_symbology(Some(&json!({ "mode": "graduated", "field": "Species" })), &f).is_none(),
        "graduated on text falls back to single"
    );
    assert!(gs::clean_symbology(Some(&json!({ "mode": "categorized", "field": "Gone" })), &f).is_none());
    let c2 = gs::clean_symbology(
        Some(&json!({ "mode": "graduated", "field": "DBH", "method": "bogus", "classes": 99, "ramp": "nope", "sizeMin": "x", "extra": 1 })),
        &f,
    )
    .expect("cleaned");
    assert_eq!([c2["method"].as_str().unwrap_or(""), c2["ramp"].as_str().unwrap_or("")], ["quantile", "viridis"]);
    assert_eq!(c2["classes"].as_f64(), Some(9.0));
    near(c2["sizeMin"].as_f64().unwrap_or(0.0), 0.6, 1e-12, "sizeMin default");
    assert!(c2.get("extra").is_none());
    assert!(gs::clean_symbology(Some(&json!("x")), &f).is_none());
}

#[test]
fn the_attribute_table() {
    use cc_civil::gis_table as T;
    assert_eq!(T::coerce(&json!("12.5"), "number"), json!({ "ok": true, "value": 12.5 }));
    assert_eq!(T::coerce(&json!("1,200"), "number"), json!({ "ok": true, "value": 1200.0 }));
    assert_eq!(T::coerce(&json!("abc"), "number"), json!({ "ok": false }));
    assert_eq!(T::coerce(&json!(""), "number"), json!({ "ok": true, "value": null }));
    assert_eq!(T::coerce(&json!(null), "text"), json!({ "ok": true, "value": null }));
    assert_eq!(T::coerce(&json!("2024-02-29T10:00"), "date"), json!({ "ok": true, "value": "2024-02-29" }));
    assert_eq!(T::coerce(&json!("2023-02-29"), "date"), json!({ "ok": false }));
    assert_eq!(T::coerce(&json!("1900-02-29"), "date"), json!({ "ok": false }));
    assert_eq!(T::coerce(&json!("2000-02-29"), "date")["ok"], json!(true));
    assert_eq!(T::coerce(&json!("2023-13-01"), "date")["ok"], json!(false));
    assert_eq!(T::coerce(&json!("Yes"), "bool"), json!({ "ok": true, "value": true }));
    assert_eq!(T::coerce(&json!("0"), "bool"), json!({ "ok": true, "value": false }));
    assert_eq!(T::coerce(&json!("maybe"), "bool"), json!({ "ok": false }));
    let l = layer(
        "T",
        "pt",
        json!([{ "name": "Name", "type": "text" }, { "name": "N", "type": "number" }, { "name": "D", "type": "date" }, { "name": "B", "type": "bool" }]),
        vec![
            feat(pt(0.0, 0.0), json!({ "Name": "bob", "N": 10, "D": "2021-03-01", "B": true })),
            feat(pt(1.0, 0.0), json!({ "Name": "Alice", "N": 2, "D": "2020-12-31", "B": false })),
            feat(pt(2.0, 0.0), json!({ "Name": "carl", "N": null, "D": null, "B": null })),
            feat(pt(3.0, 0.0), json!({ "Name": "Dora", "N": 33, "D": "2021-01-15", "B": true })),
            feat(pt(4.0, 0.0), json!({ "Name": "alice", "N": 2, "D": "2022-02-28", "B": false })),
        ],
    );
    assert_eq!(T::sort_indices(&l, "N", "asc", None), vec![1, 4, 0, 3, 2]);
    assert_eq!(T::sort_indices(&l, "N", "desc", None), vec![3, 0, 1, 4, 2]);
    assert_eq!(T::sort_indices(&l, "Name", "asc", None), vec![1, 4, 0, 2, 3]);
    assert_eq!(T::sort_indices(&l, "D", "asc", None), vec![1, 3, 0, 4, 2]);
    assert_eq!(T::sort_indices(&l, "N", "asc", Some(&[3, 0, 2])), vec![0, 3, 2]);
    assert_eq!(T::filter_indices(&l, "N > 5")["indices"], json!([0, 3]));
    assert_eq!(T::filter_indices(&l, "Name like 'a%' and B = false")["indices"], json!([1, 4]));
    assert_eq!(T::filter_indices(&l, "N is null")["indices"], json!([2]));
    let w = T::filter_indices(&l, "alice 2022");
    assert_eq!((w["mode"].clone(), w["indices"].clone()), (json!("value"), json!([4])));
    assert_eq!(T::filter_indices(&l, "")["indices"].as_array().map(Vec::len), Some(5));
    assert_eq!(T::field_problem(&l["fields"], "", None), Some("empty"));
    assert_eq!(T::field_problem(&l["fields"], "name", None), Some("dup"));
    assert_eq!(T::field_problem(&l["fields"], "new", None), None);
    let a = T::add_field(&l, "New", "number");
    assert_eq!(a["name"], json!("New"));
    assert_eq!(a["features"][0]["p"]["New"], Value::Null);
    let r = T::rename_field(&l, "Name", "Title");
    assert_eq!(r["features"][1]["p"]["Title"], json!("Alice"));
    let rm = T::remove_field(&l, "B");
    assert!(rm["features"][0]["p"].get("B").is_none());
    // calculator: N = N + 1, expression errors and coerce failures
    let c = T::calculate(&l, "N", "N + 1", None);
    assert_eq!(c["features"][0]["p"]["N"], json!(11.0));
    assert_eq!(c["changed"], json!(4));
    let c2 = T::calculate(&l, "N", "Name", None);
    assert_eq!(c2["nulls"], json!(5), "text into a number becomes empty and is counted");
    let c3 = T::calculate(&l, "N", "upper(Name)", Some(&[0, 1]));
    assert_eq!(c3["changed"], json!(2), "upper(Name) into the number field: the two non-empty rows become null");
    assert_eq!(T::calculate(&l, "Gone", "1", None)["error"]["code"], json!("nofield"));
    let csv = T::to_csv(&l, None);
    assert!(csv.starts_with("Name,N,D,B\r\n") && csv.contains("bob,10,2021-03-01,true\r\n"));
    let evil = layer("E", "pt", json!([{ "name": "N", "type": "text" }]), vec![feat(pt(0.0, 0.0), json!({ "N": "=1+1" }))]);
    assert!(T::to_csv(&evil, None).contains("'=1+1"), "a cell starting with = gets a leading quote");
}

#[test]
fn geometry_measure_statistics_and_the_query_language() {
    let a = poly(0.0, 0.0, 100.0, 100.0);
    let b = poly(100.0, 0.0, 100.0, 100.0);
    near(ga::geom_distance(&a, &b), 0.0, 1e-9, "touching squares: distance 0");
    near(ga::geom_distance(&pt(50.0, 50.0), &a), 0.0, 1e-9, "a point inside the polygon: 0");
    near(ga::geom_distance(&poly(200.0, 0.0, 10.0, 10.0), &a), 100.0, 1e-9, "a square 100 away");
    assert!(ga::geom_within(&pt(5.0, 5.0), &a) && !ga::geom_within(&pt(150.0, 5.0), &a));
    assert!(ga::geom_within(&poly(10.0, 10.0, 10.0, 10.0), &a));
    assert!(ga::geom_within(&json!({ "t": "ln", "c": [[[10, 10], [20, 20], [30, 10]]] }), &a));
    let m = ga::measure_feature(&a);
    near(m["area"].as_f64().unwrap_or(0.0), 10000.0, 1e-9, "area");
    near(m["perimeter"].as_f64().unwrap_or(0.0), 400.0, 1e-9, "perimeter");
    let ln = json!({ "t": "ln", "c": [[[0, 0, 1], [3, 4, 5]]] });
    let ml = ga::measure_feature(&ln);
    near(ml["length"].as_f64().unwrap_or(0.0), 5.0, 1e-9, "line length");
    near(ml["length3d"].as_f64().unwrap_or(0.0), (25.0f64 + 16.0).sqrt(), 1e-9, "line length 3d");
    let l = ga::add_measure(&layer(
        "P",
        "pg",
        json!([{ "name": "ID", "type": "text" }]),
        vec![feat(a.clone(), json!({ "ID": "A" })), feat(poly(0.0, 0.0, 10.0, 20.0), json!({ "ID": "B" }))],
    ));
    assert_eq!(
        l["fields"].as_array().map(|x| x.iter().map(|f| f["name"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>()),
        Some(vec!["ID".into(), "AREA".into(), "PERIMETER".into()])
    );
    let l2 = ga::add_measure(&l);
    assert_eq!(l2["fields"][3]["name"], json!("AREA_2"), "a fresh name when AREA exists");
    assert_eq!(l2["fields"][4]["name"], json!("PERIMETER_2"), "and for PERIMETER");
    near(l["features"][0]["p"]["AREA"].as_f64().unwrap_or(0.0), 10000.0, 1e-9, "AREA value");
    // statistics
    let sl = layer(
        "S",
        "pt",
        json!([{ "name": "G", "type": "text" }, { "name": "V", "type": "number" }, { "name": "T", "type": "text" }]),
        vec![
            feat(pt(0.0, 0.0), json!({ "G": "A", "V": 10, "T": "x" })),
            feat(pt(0.0, 0.0), json!({ "G": "A", "V": 20 })),
            feat(pt(0.0, 0.0), json!({ "G": "B", "V": 4 })),
            feat(pt(0.0, 0.0), json!({ "G": "B", "V": null })),
        ],
    );
    let st = ga::statistics(&sl, Some("V"), Some("G"));
    assert_eq!(st["total"]["count"], json!(4));
    assert_eq!(st["total"]["n"], json!(3));
    near(st["total"]["sum"].as_f64().unwrap_or(0.0), 34.0, 1e-9, "sum");
    near(st["total"]["mean"].as_f64().unwrap_or(0.0), 34.0 / 3.0, 1e-9, "mean");
    assert_eq!(st["rows"][0]["key"], json!("A"));
    near(st["rows"][0]["mean"].as_f64().unwrap_or(0.0), 15.0, 1e-9, "group mean");
    assert_eq!(st["rows"][1]["n"], json!(1));
    assert_eq!(ga::statistics(&sl, Some("T"), None)["error"]["code"], json!("notnumber"));
    assert_eq!(ga::statistics(&sl, Some("Gone"), None)["error"]["code"], json!("field"));
    // query language
    let q = |text: &str| ga::select_where(&sl, text);
    assert_eq!(q("V > 5")["indices"], json!([0, 1]));
    assert_eq!(q("G = 'A' and V >= 20")["indices"], json!([1]));
    assert_eq!(q("G = 'A' or V < 5")["indices"], json!([0, 1, 2]));
    assert_eq!(q("V between 5 and 15")["indices"], json!([0]));
    assert_eq!(q("G in ('A', 'C')")["indices"], json!([0, 1]));
    assert_eq!(q("G not in ('A')")["indices"], json!([2, 3]));
    assert_eq!(q("T is null")["indices"], json!([1, 2, 3]));
    assert_eq!(q("T is not null")["indices"], json!([0]));
    assert_eq!(q("G like 'a%'")["indices"], json!([0, 1]));
    assert_eq!(q("G contains 'a'")["indices"], json!([0, 1]));
    assert_eq!(q("V * 2 + 1 > 30")["indices"], json!([1]));
    assert_eq!(q("$vertices = 1")["indices"], json!([0, 1, 2, 3]));
    assert_eq!(q("V >")["error"]["code"], json!("syntax"));
    assert_eq!(q("Nope = 1")["error"]["code"], json!("field"));
    assert_eq!(q("")["error"]["code"], json!("empty"));
    let sel = ga::select_where(&sl, "V >= 20");
    assert_eq!(sel["indices"], json!([1]));
    let sub = ga::subset(&sl, &[1], Some("Sub"));
    assert_eq!(sub["name"], json!("Sub"));
    assert_eq!(sub["features"].as_array().map(Vec::len), Some(1));
}

#[test]
fn buffers_overlay_dissolve_and_joins() {
    let parcels = layer(
        "Parcels",
        "pg",
        json!([{ "name": "ID", "type": "text" }, { "name": "Use_", "type": "text" }, { "name": "VALUE", "type": "number" }]),
        vec![
            feat(poly(0.0, 0.0, 100.0, 100.0), json!({ "ID": "A", "Use_": "Res", "VALUE": 100 })),
            feat(poly(100.0, 0.0, 100.0, 100.0), json!({ "ID": "B", "Use_": "Res", "VALUE": 250 })),
            feat(poly(0.0, 150.0, 100.0, 100.0), json!({ "ID": "C", "Use_": "Com", "VALUE": 400 })),
        ],
    );
    let zone = layer(
        "Zone",
        "pg",
        json!([{ "name": "ZONE", "type": "text" }, { "name": "MAXH", "type": "number" }]),
        vec![feat(poly(50.0, -20.0, 100.0, 80.0), json!({ "ZONE": "R2", "MAXH": 35 }))],
    );
    let inter = ga::overlay(&parcels, &zone, "intersect", true);
    assert_eq!(inter["features"].as_array().map(Vec::len), Some(2));
    near(area_of(&inter), 6000.0, 1e-6, "intersection 2 x 3000");
    assert!(inter["features"].as_array().unwrap().iter().all(|f| f["p"]["ZONE"] == json!("R2") && f["p"]["MAXH"] == json!(35)));
    assert_eq!(
        inter["fields"].as_array().map(|a| a.iter().map(|f| f["name"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>()),
        Some(vec!["ID", "Use_", "VALUE", "ZONE", "MAXH"].into_iter().map(str::to_string).collect())
    );
    let clash = ga::overlay(
        &parcels,
        &json!({ "name": "P2", "geom": "pg", "fields": parcels["fields"], "features": [parcels["features"][0].clone()] }),
        "intersect",
        true,
    );
    assert_eq!(
        clash["fields"].as_array().map(|a| a.iter().map(|f| f["name"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>()),
        Some(vec!["ID", "Use_", "VALUE", "ID_2", "Use__2", "VALUE_2"].into_iter().map(str::to_string).collect())
    );
    let un = ga::overlay(&parcels, &zone, "union", true);
    near(area_of(&un), 32000.0, 1e-6, "union 30000 + 2000");
    assert_eq!(un["features"].as_array().map(Vec::len), Some(6));
    let zone_only: Vec<Value> = un["features"].as_array().unwrap().iter().filter(|f| f["p"]["ID"].is_null()).cloned().collect();
    assert_eq!(zone_only.len(), 1);
    near(area_of(&json!({ "features": [zone_only[0]] })), 2000.0, 1e-6, "zone only 2000");
    assert_eq!(zone_only[0]["p"]["ZONE"], json!("R2"));
    let er = ga::overlay(&parcels, &zone, "erase", true);
    assert_eq!(er["features"].as_array().map(Vec::len), Some(3));
    near(area_of(&er), 24000.0, 1e-6, "erase 30000 - 6000");
    near(area_of(&json!({ "features": [er["features"][0]] })), 7000.0, 1e-6, "parcel A 7000");
    near(area_of(&ga::overlay(&zone, &parcels, "erase", true)), 2000.0, 1e-6, "zone erase parcels 2000");
    // buffers
    let ptb = ga::buffer_geometry(&pt(0.0, 0.0), 100.0, 16);
    let ngon = 32.0 * 10000.0 * (2.0 * std::f64::consts::PI / 64.0).sin();
    near(cc_civil::gis_poly::area(&ptb), ngon, 1e-6, "point buffer 64-gon area");
    let line = json!({ "t": "ln", "c": [[[0, 0], [1000, 0]]] });
    let lb = ga::buffer_geometry(&line, 10.0, 16);
    near(cc_civil::gis_poly::area(&lb), 20000.0 + ngon / 100.0, 1e-6, "line buffer 1000 x 20 + circle r10");
    let sqr = json!({ "t": "pg", "c": [sq(0.0, 0.0, 100.0, 100.0)] });
    let pb = ga::buffer_geometry(&sqr, 2.0, 16);
    near(cc_civil::gis_poly::area(&pb), 10000.0 + 800.0 + ngon / 2500.0, 1e-6, "square buffer 10000 + 4*200 + circle r2");
    let sh = ga::buffer_geometry(&sqr, -5.0, 16);
    near(cc_civil::gis_poly::area(&sh), 8100.0, 1e-6, "square shrunk 5 = 8100");
    assert!(ga::buffer_geometry(&sqr, -60.0, 8).is_empty(), "shrunk 60: nothing");
    let bl = ga::buffer_layer(&parcels, 10.0, 8, true, None);
    assert_eq!(bl["fields"], json!([{ "name": "COUNT", "type": "number" }]));
    assert_eq!(bl["features"][0]["p"]["COUNT"], json!(3));
    let ptl = layer("Pts", "pt", json!([{ "name": "X", "type": "text" }]), vec![feat(pt(0.0, 0.0), json!({ "X": "a" }))]);
    assert_eq!(ga::buffer_layer(&ptl, -10.0, 8, false, None)["error"]["code"], json!("negative"));
    assert_eq!(ga::buffer_layer(&ptl, 0.0, 8, false, None)["error"]["code"], json!("dist"));
    // dissolve
    let dis = ga::dissolve(&parcels, Some("Use_"));
    assert_eq!(dis["features"].as_array().map(Vec::len), Some(2));
    let res = dis["features"].as_array().unwrap().iter().find(|f| f["p"]["Use_"] == json!("Res")).cloned().unwrap();
    near(res["p"]["AREA"].as_f64().unwrap_or(0.0), 20000.0, 1e-6, "Res 20000");
    assert_eq!(res["p"]["COUNT"], json!(2));
    // spatial join
    let wells = layer(
        "Wells",
        "pt",
        json!([{ "name": "W", "type": "text" }, { "name": "Q", "type": "number" }]),
        vec![
            feat(pt(50.0, 50.0), json!({ "W": "W1", "Q": 10 })),
            feat(pt(150.0, 50.0), json!({ "W": "W2", "Q": 20 })),
            feat(pt(500.0, 500.0), json!({ "W": "W4", "Q": 1 })),
        ],
    );
    let j = ga::spatial_join(&parcels, &wells, "intersects", 0.0, "first", None, true);
    let af = j["features"].as_array().unwrap().iter().find(|f| f["p"]["ID"] == json!("A")).cloned().unwrap();
    assert_eq!(af["p"]["W"], json!("W1"));
    assert_eq!(af["p"]["JOIN_COUNT"], json!(1));
    let cf = j["features"].as_array().unwrap().iter().find(|f| f["p"]["ID"] == json!("C")).cloned().unwrap();
    assert_eq!(cf["p"]["JOIN_COUNT"], json!(0));
    let js = ga::spatial_join(&parcels, &wells, "intersects", 0.0, "summary", None, true);
    let af = js["features"].as_array().unwrap().iter().find(|f| f["p"]["ID"] == json!("A")).cloned().unwrap();
    assert_eq!(af["p"]["COUNT"], json!(1));
    near(af["p"]["SUM_Q"].as_f64().unwrap_or(0.0), 10.0, 1e-9, "summary SUM_Q");
    let nearj = ga::spatial_join(&wells, &parcels, "nearest", 0.0, "first", None, true);
    let w4 = nearj["features"].as_array().unwrap().iter().find(|f| f["p"]["W"] == json!("W4")).cloned().unwrap();
    assert!(w4["p"]["DISTANCE"].as_f64().is_some_and(|d| d > 0.0), "nearest withDistance");
    assert_eq!(
        ga::spatial_join(&wells, &parcels, "nearest", 0.0, "first", None, true)["fields"]
            .as_array()
            .map(|a| a.iter().any(|f| f["name"] == json!("DISTANCE"))),
        Some(true)
    );
}

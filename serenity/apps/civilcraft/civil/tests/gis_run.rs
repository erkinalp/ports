//! gis-analysis-run.js, gis-table-run.js, the project file's GIS layer fields + symbology, and the ga.* / gt.* script
//! ops: one new layer and one undo step per analysis tool, the table edits with the label / symbology following a
//! renamed or removed field, and the cleaned symbology in the project file.

use cc_civil::gis_run as run;
use cc_civil::gis_state::{Field, Geom, Pos};
use cc_civil::project::Project;
use cc_civil::script::{Call, Registry};
use serde_json::{Value, json};
use std::sync::Arc;

fn sq(x: f64, y: f64, w: f64) -> Geom {
    let p = |x: f64, y: f64| -> Pos { vec![x, y] };
    Geom::Pg(vec![vec![vec![p(x, y), p(x + w, y), p(x + w, y + w), p(x, y + w), p(x, y)]]])
}
fn feat(g: Geom, id: &str, v: f64) -> cc_civil::gis_state::Feature {
    let mut p = serde_json::Map::new();
    p.insert("ID".into(), json!(id));
    p.insert("VALUE".into(), json!(v));
    cc_civil::gis_state::Feature { g: Some(g), p }
}
fn project() -> Project {
    let mut p = Project::new();
    let ok = p.edit_gis("layers", &mut |mut map, s| {
        s["gis"] = json!({ "layers": [{ "id": "g1", "name": "Parcels", "geom": "pg", "hasZ": false,
            "fields": [{ "name": "ID", "type": "text" }, { "name": "VALUE", "type": "number" }],
            "visible": true, "color": "blue", "source": { "file": "", "format": "", "crs": null },
            "label": { "field": "ID" },
            "symbology": { "mode": "graduated", "field": "VALUE", "method": "equal", "classes": 2, "ramp": "viridis" } }], "maps": [] });
        map.push(("g1".to_string(), Arc::new(vec![feat(sq(0.0, 0.0, 100.0), "A", 10.0), feat(sq(100.0, 0.0, 100.0), "B", 50.0)])));
        Some(map)
    });
    assert!(ok);
    p
}
fn layer(p: &Project, id: &str) -> Value {
    p.state["gis"]["layers"].as_array().cloned().unwrap_or_default().into_iter().find(|l| l["id"] == json!(id)).unwrap_or(Value::Null)
}
fn feats<'a>(p: &'a Project, id: &str) -> Vec<&'a cc_civil::gis_state::Feature> {
    p.gis_features.iter().find(|(k, _)| k == id).map(|(_, f)| f.iter().collect()).unwrap_or_default()
}
fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b}");
}

#[test]
fn the_gis_layer_file_carries_its_fields_and_symbology() {
    let p = project();
    let file = p.to_json();
    assert_eq!(file["gis"]["layers"][0]["label"]["field"], json!("ID"));
    assert_eq!(file["gis"]["layers"][0]["symbology"]["mode"], json!("graduated"));
    assert_eq!(file["gisFeatures"]["g1"].as_array().map(Vec::len), Some(2));
    let (q, notes) = Project::from_json(&file).expect("opens");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(q.state["gis"]["layers"][0]["symbology"]["field"], json!("VALUE"), "the symbology is read back");
    assert_eq!(q.state["gis"]["layers"][0]["fields"][1]["type"], json!("number"));
    // an unknown ramp / method / class count is cleaned; a symbology on a gone field goes; a non-object one goes
    let mut bad = file.clone();
    bad["gis"]["layers"][0]["symbology"] =
        json!({ "mode": "graduated", "field": "VALUE", "method": "bogus", "ramp": "nope", "classes": 99, "sizeMin": "x", "extra": 1 });
    let (b, _) = Project::from_json(&bad).expect("opens");
    let s = &b.state["gis"]["layers"][0]["symbology"];
    assert_eq!([s["method"].as_str().unwrap_or(""), s["ramp"].as_str().unwrap_or("")], ["quantile", "viridis"]);
    assert_eq!(s["classes"].as_f64(), Some(9.0));
    near(s["sizeMin"].as_f64().unwrap_or(0.0), 0.6, 1e-12, "sizeMin default");
    assert!(s.get("extra").is_none());
    let mut gone = file.clone();
    gone["gis"]["layers"][0]["symbology"] = json!({ "mode": "categorized", "field": "GONE", "ramp": "okabe" });
    let (g, _) = Project::from_json(&gone).expect("opens");
    assert!(g.state["gis"]["layers"][0].get("symbology").is_none(), "a symbology on a gone field is dropped (single)");
    let mut notobj = file.clone();
    notobj["gis"]["layers"][0]["symbology"] = json!("x");
    let (n, _) = Project::from_json(&notobj).expect("opens");
    assert!(n.state["gis"]["layers"][0].get("symbology").is_none());
    // the layer fields keep their bad parts out
    let mut badf = file.clone();
    badf["gis"]["layers"][0]["fields"] = json!([{ "name": "ID", "type": "text" }, { "name": "ID", "type": "number" }, { "name": "", "type": "text" }, { "name": "D", "type": "bogus" }]);
    let (bf, _) = Project::from_json(&badf).expect("opens");
    let names: Vec<String> =
        bf.state["gis"]["layers"][0]["fields"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(names, vec!["ID", "D"]);
    assert_eq!(bf.state["gis"]["layers"][0]["fields"][1]["type"], json!("text"), "a bad type becomes text");
}

#[test]
fn the_analysis_tools_add_one_layer_in_one_undo_step() {
    let mut p = project();
    // buffer
    let r = run::buffer(&mut p, "g1", &json!({ "dist": 10.0, "quarter": 8 }));
    assert_eq!(r["ok"], json!(true), "{r}");
    let id = r["id"].as_str().unwrap_or("").to_string();
    assert!(id.starts_with('g'));
    assert_eq!(p.state["gis"]["layers"].as_array().map(Vec::len), Some(2), "one new layer");
    assert_eq!(feats(&p, &id).len(), 2, "two buffer features");
    assert!(
        layer(&p, &id)["fields"].as_array().unwrap().iter().any(|f| f["name"] == json!("BUFF_DIST")),
        "layer={} res={r}",
        layer(&p, &id)
    );
    assert_eq!(feats(&p, "g1").len(), 2, "the input layer is untouched");
    p.undo();
    assert_eq!(p.state["gis"]["layers"].as_array().map(Vec::len), Some(1), "one undo step takes the new layer out");
    assert!(feats(&p, &id).is_empty());
    // select / stats / measure
    let sel = run::select(&p, "g1", "ID = 'A'");
    assert_eq!(sel["ok"], json!(true));
    assert_eq!(sel["indices"], json!([0]));
    assert_eq!(sel["total"], json!(2));
    let st = run::stats(&p, "g1", Some("VALUE"), None);
    near(st["total"]["sum"].as_f64().unwrap_or(0.0), 60.0, 1e-9, "stats sum");
    let ms = run::measure_selection(&p, "g1", &[0]);
    near(ms["area"].as_f64().unwrap_or(0.0), 10000.0, 1e-9, "measured area");
    assert_eq!(ms["count"], json!(1));
    // fromSelection
    let fs = run::from_selection(&mut p, "g1", &[0], &json!({ "name": "Sel" }));
    assert_eq!(fs["ok"], json!(true));
    let sid = fs["id"].as_str().unwrap_or("").to_string();
    assert_eq!(layer(&p, &sid)["name"], json!("Sel"));
    assert_eq!(feats(&p, &sid).len(), 1);
    p.undo();
    // calcGeometry adds fields, one undo
    let cg = run::calc_geometry(&mut p, "g1");
    assert_eq!(cg["ok"], json!(true), "{cg}");
    assert_eq!(cg["fields"], json!(["AREA", "PERIMETER"]));
    assert!(layer(&p, "g1")["fields"].as_array().unwrap().iter().any(|f| f["name"] == json!("AREA")));
    near(feats(&p, "g1")[0].p["AREA"].as_f64().unwrap_or(0.0), 10000.0, 1e-9, "AREA written");
    p.undo();
    assert!(!layer(&p, "g1")["fields"].as_array().unwrap().iter().any(|f| f["name"] == json!("AREA")), "one undo takes the fields out");
    // dissolve
    let d = run::dissolve(&mut p, "g1", Some("ID"), &json!({ "name": "Dissolved" }));
    assert_eq!(d["ok"], json!(true), "{d}");
    let did = d["id"].as_str().unwrap_or("").to_string();
    assert_eq!(feats(&p, &did).len(), 2);
    p.undo();
    // overlay: a zone layer covering x 50..150 y -20..60
    let zone_ok = p.edit_gis("zone", &mut |mut map, s| {
        s["gis"]["layers"].as_array_mut().unwrap().push(json!({ "id": "g3", "name": "Zone", "geom": "pg", "hasZ": false,
            "fields": [{ "name": "ZONE", "type": "text" }], "visible": true, "color": "orange", "source": { "file": "", "format": "", "crs": null } }));
        let g = Geom::Pg(vec![vec![vec![vec![50.0, -20.0], vec![150.0, -20.0], vec![150.0, 60.0], vec![50.0, 60.0], vec![50.0, -20.0]]]]);
        let mut pr = serde_json::Map::new();
        pr.insert("ZONE".into(), json!("R2"));
        map.push(("g3".to_string(), Arc::new(vec![cc_civil::gis_state::Feature { g: Some(g), p: pr }])));
        Some(map)
    });
    assert!(zone_ok);
    let ov = run::overlay(&mut p, "g1", "g3", "intersect", &json!({ "name": "Inter" }));
    assert_eq!(ov["ok"], json!(true), "{ov}");
    let oid = ov["id"].as_str().unwrap_or("").to_string();
    assert_eq!(feats(&p, &oid).len(), 2, "two pieces");
    let names: Vec<String> =
        layer(&p, &oid)["fields"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(names, vec!["ID", "VALUE", "ZONE"]);
    p.undo();
    let _ = Field { name: String::new(), ty: String::new() };
}

#[test]
fn the_table_edits_are_undo_steps_and_follow_renames() {
    let mut p = project();
    // edit a cell
    let r = run::edit_cell(&mut p, "g1", 0, "VALUE", &json!("25"));
    assert_eq!(r["ok"], json!(true), "{r}");
    assert_eq!(feats(&p, "g1")[0].p["VALUE"], json!(25.0));
    p.undo();
    assert_eq!(feats(&p, "g1")[0].p["VALUE"], json!(10.0), "one undo takes the cell back");
    let bad = run::edit_cell(&mut p, "g1", 0, "VALUE", &json!("abc"));
    assert_eq!(bad["error"]["code"], json!("type"));
    // add a field
    let a = run::table_add_field(&mut p, "g1", "NEW", "number");
    assert_eq!(a["ok"], json!(true), "{a}");
    assert_eq!(a["name"], json!("NEW"));
    assert!(layer(&p, "g1")["fields"].as_array().unwrap().iter().any(|f| f["name"] == json!("NEW")));
    assert!(feats(&p, "g1")[0].p.get("NEW").is_some());
    p.undo();
    // rename VALUE -> VAL: the label and the symbology follow it
    let rn = run::table_rename_field(&mut p, "g1", "VALUE", "VAL");
    assert_eq!(rn["ok"], json!(true), "{rn}");
    let l = layer(&p, "g1");
    assert!(l["fields"].as_array().unwrap().iter().any(|f| f["name"] == json!("VAL")));
    assert_eq!(l["symbology"]["field"], json!("VAL"), "the symbology follows the rename");
    assert_eq!(l["label"]["field"], json!("ID"), "the label's own field stays");
    let _rn2 = run::table_rename_field(&mut p, "g1", "ID", "NAME");
    assert_eq!(layer(&p, "g1")["label"]["field"], json!("NAME"), "the label field follows too");
    p.undo();
    p.undo();
    // remove VALUE: the symbology (on VALUE) is cleaned away, the field gone
    let rm = run::table_remove_field(&mut p, "g1", "VALUE");
    assert_eq!(rm["ok"], json!(true), "{rm}");
    assert!(!layer(&p, "g1")["fields"].as_array().unwrap().iter().any(|f| f["name"] == json!("VALUE")));
    assert!(layer(&p, "g1").get("symbology").is_none(), "the symbology on the removed field goes");
    p.undo();
    assert!(layer(&p, "g1").get("symbology").is_some(), "undo brings it back");
    // calc: a new field created and written, one undo
    let c = run::table_calc(&mut p, "g1", "", "VALUE * 2", &json!({ "create": { "name": "DOUBLE", "type": "number" } }));
    assert_eq!(c["ok"], json!(true), "{c}");
    assert_eq!(c["target"], json!("DOUBLE"));
    assert_eq!(c["changed"], json!(2));
    near(feats(&p, "g1")[0].p["DOUBLE"].as_f64().unwrap_or(0.0), 20.0, 1e-9, "calculated value");
    p.undo();
    assert!(!layer(&p, "g1")["fields"].as_array().unwrap().iter().any(|f| f["name"] == json!("DOUBLE")));
    // calc on an existing field
    let c2 = run::table_calc(&mut p, "g1", "VALUE", "VALUE + 1", &json!({}));
    assert_eq!(c2["changed"], json!(2));
    assert_eq!(feats(&p, "g1")[1].p["VALUE"], json!(51.0));
    p.undo();
    // csv
    let csv = run::table_csv(&p, "g1", None);
    assert!(csv.starts_with("ID,VALUE\r\nA,10\r\nB,50\r\n"), "the CSV: {csv}");
    // script ops: ga.select and gt.coerce
    let mut reg = Registry::new();
    reg.put("p", project());
    let args = [json!("g1"), json!("ID = 'B'")];
    let call = Call { op: "ga.select", args: &args, as_name: None, this: Some("p") };
    let res = cc_civil::script_gis::handle(&mut reg, &call).expect("op").expect("ok");
    assert_eq!(res["indices"], json!([1]));
    let pargs = [json!("1,200"), json!("number")];
    let pcall = Call { op: "gt.coerce", args: &pargs, as_name: None, this: None };
    let pres = cc_civil::script_gis::handle(&mut reg, &pcall).expect("op").expect("ok");
    assert_eq!(pres["value"], json!(1200.0));
    let largs = [json!([1, 2, 3]), json!("quantile"), json!(2)];
    let lcall = Call { op: "gs.classify", args: &largs, as_name: None, this: None };
    let lres = cc_civil::script_gis::handle(&mut reg, &lcall).expect("op").expect("ok");
    assert_eq!(lres["breaks"], json!([1.0, 2.0, 3.0]));
}

#[test]
fn the_layer_wrappers_add_move_set_and_remove() {
    let mut p = project();
    // setLayer: colour, name, label, symbology
    assert!(run::set_layer(&mut p, "g1", &json!({ "color": "red" })));
    assert_eq!(layer(&p, "g1")["color"], json!("red"));
    assert!(run::set_layer(&mut p, "g1", &json!({ "name": "Lots" })));
    assert_eq!(layer(&p, "g1")["name"], json!("Lots"));
    assert!(run::set_layer(&mut p, "g1", &json!({ "label": "VALUE" })));
    assert_eq!(layer(&p, "g1")["label"]["field"], json!("VALUE"));
    assert!(!run::set_layer(&mut p, "g1", &json!({ "label": "GONE" })), "a label on a gone field is refused");
    assert!(run::set_layer(&mut p, "g1", &json!({ "symbology": { "mode": "categorized", "field": "ID", "ramp": "okabe" } })));
    assert_eq!(layer(&p, "g1")["symbology"]["field"], json!("ID"));
    assert!(
        !run::set_layer(&mut p, "g1", &json!({ "symbology": { "mode": "graduated", "field": "ID" } })),
        "graduated on a text field is refused"
    );
    assert!(run::set_layer(&mut p, "g1", &json!({ "symbology": null })));
    assert!(layer(&p, "g1").get("symbology").is_none());
    // transformLayers: move every layer's features (one undo step)
    assert!(run::transform_layers(&mut p, "move", &|x, y| (x + 100.0, y + 50.0)));
    assert_eq!(
        feats(&p, "g1")[0].g.as_ref().map(|g| match g {
            Geom::Pg(c) => c[0][0][0].clone(),
            _ => Vec::new(),
        }),
        Some(vec![100.0, 50.0])
    );
    p.undo();
    assert_eq!(
        feats(&p, "g1")[0].g.as_ref().map(|g| match g {
            Geom::Pg(c) => c[0][0][0].clone(),
            _ => Vec::new(),
        }),
        Some(vec![0.0, 0.0]),
        "one undo takes the move back"
    );
    // addLayers: one undo, the new ids avoid the existing ones, the default colour from the layer count
    let added = run::add_layers(
        &mut p,
        &[
            json!({ "name": "Extra", "geom": "pt", "fields": [{ "name": "X", "type": "number" }], "features": [json!({ "g": { "t": "pt", "c": [1, 2] }, "p": { "X": 3 } })] }),
        ],
        "import",
        None,
    );
    assert_eq!(added.len(), 1);
    assert_ne!(added[0], "g1");
    assert_eq!(p.state["gis"]["layers"].as_array().map(Vec::len), Some(2));
    assert_eq!(feats(&p, &added[0]).len(), 1);
    p.undo();
    assert_eq!(p.state["gis"]["layers"].as_array().map(Vec::len), Some(1), "one undo takes the added layer out");
    // removeLayer: the layer and its features go, one undo
    assert!(run::remove_layer(&mut p, "g1"));
    assert_eq!(p.state["gis"]["layers"].as_array().map(Vec::len), Some(0));
    assert!(feats(&p, "g1").is_empty());
    p.undo();
    assert_eq!(p.state["gis"]["layers"].as_array().map(Vec::len), Some(1), "one undo brings the layer back");
    assert_eq!(feats(&p, "g1").len(), 2);
}

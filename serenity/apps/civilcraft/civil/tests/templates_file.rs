//! templates.js's templatesFile / readTemplatesFile: the library as a file, the read (bad format / newer version, the
//! cleaned templates with source "file", the dropped count).

use cc_civil::templates::{example_templates, read_templates_file, templates_file};
use serde_json::{Value, json};

#[test]
fn the_templates_file_round_trips_and_cleans() {
    let ex = example_templates("ft");
    let f = templates_file(&ex);
    assert_eq!(f["format"], json!("cadcraft-corridor-templates"));
    assert_eq!(f["version"], json!(1));
    assert_eq!(f["templates"].as_array().unwrap().len(), ex.len());
    assert!(f["templates"].as_array().unwrap().iter().all(|t| t.get("source").is_none()), "the file leaves source out");
    let r = read_templates_file(Some(&f), "ft");
    let ts = r["templates"].as_array().expect("templates");
    assert_eq!(ts.len(), ex.len(), "all read back");
    assert!(ts.iter().all(|t| t["source"] == json!("file")), "the read templates are files");
    assert!(r["notes"].as_array().is_some_and(Vec::is_empty), "no notes: {}", r["notes"]);
    // an extra bad template is dropped and counted
    let mut bad: Value = f.clone();
    bad["templates"].as_array_mut().unwrap().push(json!({}));
    let r2 = read_templates_file(Some(&bad), "ft");
    assert_eq!(r2["templates"].as_array().unwrap().len(), ex.len());
    assert_eq!(r2["notes"][0]["code"], json!("dropped"));
    assert_eq!(r2["notes"][0]["n"], json!(1));
}

#[test]
fn a_bad_format_and_a_newer_version_bring_no_templates() {
    let r = read_templates_file(Some(&json!({ "format": "other", "version": 1, "templates": [] })), "ft");
    assert!(r["templates"].as_array().unwrap().is_empty());
    assert_eq!(r["notes"][0]["code"], json!("notfile"));
    assert_eq!(read_templates_file(None, "ft")["notes"][0]["code"], json!("notfile"));
    let newer = read_templates_file(Some(&json!({ "format": "cadcraft-corridor-templates", "version": 2, "templates": [] })), "ft");
    assert_eq!(newer["notes"][0]["code"], json!("newer"));
    assert_eq!(newer["notes"][0]["vars"]["v"], json!("2"));
    assert!(newer["templates"].as_array().unwrap().is_empty());
}

#[test]
fn a_file_applies_to_the_project_in_one_undo_step() {
    let ex = example_templates("ft");
    let tp1 = ex.iter().find(|t| t["id"] == json!("ex-lanes")).cloned().expect("a template");
    let mut p = cc_civil::project::Project::new();
    p.change("tp", &mut |s: &mut serde_json::Value| {
        s["templates"] = json!([tp1.clone()]);
    });
    let f0 = cc_civil::templates::project_templates_file(&p.state);
    assert_eq!(f0["format"], json!("cadcraft-corridor-templates"));
    // a file with the same template (changed name) and a new one
    let mut tpls = f0["templates"].as_array().unwrap().clone();
    tpls[0]["name"] = json!("Lanes (file)");
    let mut second = tpls[0].clone();
    second["id"] = json!("tp2");
    second["name"] = json!("Second");
    tpls.push(second);
    let file = json!({ "format": "cadcraft-corridor-templates", "version": 1, "templates": tpls });
    let r = cc_civil::templates::apply_templates_file(&mut p, &file, "ft", "templates file");
    assert_eq!(r["ok"], json!(true), "{r}");
    assert_eq!(r["replaced"], json!(1), "the same id replaces");
    assert_eq!(r["added"], json!(1), "a new id appends");
    let names: Vec<String> =
        p.state["templates"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str().map(str::to_string)).collect();
    assert!(names.contains(&"Lanes (file)".to_string()) && names.contains(&"Second".to_string()));
    assert!(p.state["templates"].as_array().unwrap().iter().all(|t| t["source"] == json!("file")));
    p.undo();
    let back = p.state["templates"].as_array().unwrap();
    assert_eq!(back.len(), 1, "one undo takes the file's changes out");
    assert_eq!(back[0]["name"], tp1["name"], "the old name is back");
    // a bad file changes nothing and says why
    let r2 = cc_civil::templates::apply_templates_file(&mut p, &json!({ "format": "no", "version": 1, "templates": [] }), "ft", "bad");
    assert_eq!(r2["ok"], json!(false));
    assert_eq!(r2["notes"][0]["code"], json!("notfile"));
    assert_eq!(p.state["templates"].as_array().unwrap().len(), 1);
}

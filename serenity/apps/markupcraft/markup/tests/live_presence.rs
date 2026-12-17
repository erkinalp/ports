//! `live-presence.js` and `live-follow.js` pure helpers against values from the JS modules under node.

use cc_markup::json::stringify;
use cc_markup::live_follow::*;
use cc_markup::live_presence::*;
use serde_json::{Value, json};

#[test]
fn presence_helpers_follow_the_js() {
    assert_eq!(person_colour(1.0), "#c8102e");
    assert_eq!(person_colour(9.0), "#c8102e");
    assert_eq!(person_colour(-1.0), "#6a3fd6");
    assert_eq!(person_colour(0.0), "#c8102e");
    assert_eq!(clean_name(" a\u{0}b\n c ", 10), "a b c");
    assert_eq!(clean_name("abcdefghij", 5), "abcd…");
    let boxes = json!([[0, 0, 1, 1], [2, 2, 3, 3], [4, 4, 5, 5]]);
    assert_eq!(stringify(&Value::Array(cap_boxes(Some(&boxes), 2))), stringify(&json!([[0, 0, 1, 1], [2, 2, 5, 5]])));
    let body = presence_body(&json!({"sp":" a\n b ","cur":[1.23456,2.34567],"sel":[[0,0,1,1]],"cmd":"go"}));
    assert_eq!(stringify(&body), stringify(&json!({"sp":"a b","cur":[1.235,2.346],"sel":[[0,0,1,1]],"cmd":"go"})));
    let read = read_presence(&json!({"sp":"x","cur":[1,2,3],"sel":[[0,0,1]],"cmd":5}));
    assert_eq!(stringify(&read), stringify(&json!({"sp":"x","cur":[1,2,3],"sel":[],"cmd":""})));
    let obj = json!({"a":{"x":1,"y":2},"b":[{"x":3,"y":4,"z":5},[0,0]],"c":[[1,2,3]]});
    assert_eq!(stringify(&points_box(&obj, 2, 4)), stringify(&json!([0, 0, 3, 4])));
    assert_eq!(stringify(&points_box(&obj, 3, 4)), stringify(&json!([1, 2, 3, 3, 4, 5])));
    assert_eq!(box_rect(&[0.0, 0.0, 2.0, 3.0], &|c| Some([c[0], c[1]])), Some([0.0, 0.0, 2.0, 3.0]));
    let e = ease(Some(&[0.0, 0.0]), Some(&[10.0, 20.0]), 70.0, 70.0).unwrap_or_default();
    assert!((e[0] - 6.321205588285577).abs() < 1e-12 && (e[1] - 12.642411176571153).abs() < 1e-12);
    assert_eq!(ease(None, Some(&[1.0, 2.0]), 10.0, 70.0), Some(vec![1.0, 2.0]));
    assert_eq!(ease(Some(&[1.0]), None, 10.0, 70.0), None);
}

#[test]
fn follow_view_helpers_follow_the_js() {
    assert_eq!(
        stringify(&view_body(&json!({"k":"2d","c":[1,2],"u":3,"w":100,"h":50}))),
        stringify(&json!({"k":"2d","c":[1,2],"u":3,"w":100,"h":50}))
    );
    assert_eq!(view_body(&json!({"k":"3d","e":[1,2,3],"t":[1,2,3]})), Value::Null);
    assert_eq!(
        stringify(&view_body(&json!({"k":"3d","e":[1,2,3],"t":[4,5,6],"up":[0,1,0],"o":1,"z":2}))),
        stringify(&json!({"k":"3d","e":[1,2,3],"t":[4,5,6],"up":[0,1,0],"o":1,"z":2}))
    );
    let their = json!({"u":2,"w":100,"h":50});
    assert_eq!(fit_units(&their, 200.0, 100.0), Some(1.0));
    assert_eq!(fit_units(&their, 50.0, 50.0), Some(4.0));
    assert!(same2d(&json!({"c":[0,0],"u":1}), &json!({"c":[1,0],"u":1}), 1.5));
    assert!(same3d(&json!({"k":"3d","e":[0,0,0],"t":[0,0,10]}), &json!({"k":"3d","e":[0,0,0],"t":[0,0,10]})));
    assert_eq!(ago_key(1000.0).0, "live.class.edited_now");
    assert_eq!(ago_key(120000.0), ("live.class.edited_min".to_string(), Some(2.0)));
    assert_eq!(ago_key(7200000.0), ("live.class.edited_h".to_string(), Some(2.0)));
}

#[test]
fn camera_mark_shows_other_eyes() {
    use cc_markup::live_presence::*;
    let id = |p: &[f64]| Some([p[0], p[1]]);
    let p = serde_json::json!({"sp":"s1","vw":{"k":"3d","e":[10.0,20.0,30.0],"t":[100.0,20.0,30.0]}});
    let m = camera_mark(&p, "s1", &id, 800.0, 600.0, None);
    assert_eq!(m.get("at"), Some(&serde_json::json!([10.0, 20.0])));
    assert_eq!(m.get("line").and_then(|v| v.as_f64()), Some(34.0));
    let d = m.get("dir").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    assert!((d[0].as_f64().unwrap_or(0.0) - 1.0).abs() < 1e-9);
    assert!(camera_mark(&p, "other", &id, 800.0, 600.0, None).is_null());
    assert!(!cameras_on(Some("0")) && cameras_on(None));
    let own = serde_json::json!({"k":"3d","e":[10.0,20.0,30.0],"t":[100.0,20.0,30.0]});
    assert!(camera_mark(&p, "s1", &id, 800.0, 600.0, Some(&own)).is_null());
}

#[test]
fn three_view_matrices_project_and_unproject() {
    use cc_markup::live_presence::*;
    let id: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let s = three_to_screen(&id, &id, [0.5, 0.0, 0.0], 1.0, 100.0, 80.0).unwrap_or([0.0, 0.0]);
    assert!((s[0] - 75.0).abs() < 1e-9 && (s[1] - 40.0).abs() < 1e-9);
    let m = three_to_model(&id, &id, [0.0, 0.0, 1.0], 75.0, 40.0, 100.0, 80.0, 1.0, None).unwrap_or([9.0, 9.0, 9.0]);
    assert!((m[0] - 0.5).abs() < 1e-9 && m[1].abs() < 1e-9 && (m[2] - 1.0).abs() < 1e-9);
    let hit = |_x: f64, _y: f64, _w: f64, _h: f64| Some([1.0, 2.0, 3.0]);
    let h = three_to_model(&id, &id, [0.0, 0.0, 1.0], 1.0, 1.0, 10.0, 10.0, 1.0, Some(&hit)).unwrap_or([0.0; 3]);
    assert_eq!(h, [1.0, 2.0, 3.0]);
}

#[test]
fn cameras_setting_clears_or_stores_zero() {
    use cc_markup::live_presence::cameras_setting;
    assert_eq!(cameras_setting(true), None);
    assert_eq!(cameras_setting(false), Some("0"));
}

#[test]
fn people_order_is_me_host_then_colour() {
    use cc_markup::live_follow::people_order;
    let peers = vec![
        (3.0, json!({"role":"editor","name":"C"})),
        (1.0, json!({"role":"host","name":"H"})),
        (4.0, json!({"role":"editor","state":"gone"})),
        (2.0, json!({"role":"editor","name":"B"})),
    ];
    let out = people_order(&peers, Some((5.0, "editor", "Me")));
    let cs: Vec<f64> = out.iter().map(|(c, _)| *c).collect();
    assert_eq!(cs, vec![5.0, 1.0, 2.0, 3.0]);
    let out2 = people_order(&peers, Some((1.0, "host", "H")));
    let cs2: Vec<f64> = out2.iter().map(|(c, _)| *c).collect();
    assert_eq!(cs2, vec![1.0, 2.0, 3.0]);
}

#[test]
fn person_rows_carry_presence_and_edits() {
    use cc_markup::live_presence::person_rows;
    let peers = vec![(1.0, json!({"role":"host","name":"H"})), (2.0, json!({"role":"editor","name":"B"}))];
    let presence = vec![(2.0, json!({"cmd":"go","sp":"sheet 1"}))];
    let edits = vec![(2.0, json!({"n":2,"at":100000.0}))];
    let rows = person_rows(&peers, Some((1.0, "host", "H")), &presence, &edits, 220000.0);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get("me").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(rows[0].get("host").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(rows[1].get("cmd").and_then(|v| v.as_str()), Some("go"));
    assert_eq!(rows[1].get("sp").and_then(|v| v.as_str()), Some("sheet 1"));
    assert_eq!(rows[1].get("edits").and_then(|v| v.as_f64()), Some(2.0));
    assert_eq!(rows[1].get("ago").and_then(|a| a.get("key")).and_then(|v| v.as_str()), Some("live.class.edited_min"));
}

#[test]
fn presence_overlay_lists_here_and_away_people() {
    use cc_markup::live_presence::presence_overlay;
    let id = |p: &[f64]| Some([p[0] * 2.0, p[1] * 2.0]);
    let peers =
        vec![(1.0, json!({"name":"A"})), (2.0, json!({"name":"B"})), (4.0, json!({"name":"D","state":"gone"})), (5.0, json!({"name":"E"}))];
    let presence = vec![
        (1.0, json!({"sp":"sheet 1","cmd":"draw","cur":[1,2],"sel":[[0,0,1,1]]})),
        (2.0, json!({"sp":"sheet 1","cur":[1,2]})),
        (4.0, json!({"sp":"sheet 1"})),
        (5.0, json!({"sp":"other"})),
    ];
    let o = presence_overlay(Some(2.0), &presence, &peers, "sheet 1", &id, 400.0, 300.0);
    let here = o.get("here").and_then(Value::as_array).cloned().unwrap_or_default();
    let away = o.get("away").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(here.len(), 1);
    assert_eq!(here[0].get("name").and_then(Value::as_str), Some("A"));
    assert_eq!(here[0].get("point"), Some(&json!([2.0, 4.0])));
    assert_eq!(here[0].get("boxes"), Some(&json!([[0.0, 0.0, 2.0, 2.0]])));
    assert_eq!(away.len(), 1);
    assert_eq!(away[0].get("name").and_then(Value::as_str), Some("E"));
    assert_eq!(away[0].get("sp").and_then(Value::as_str), Some("other"));
}

#[test]
fn presence_others_filters_and_overlay_state_eases() {
    use cc_markup::live_presence::{OverlayState, presence_others};
    let peers = vec![(2.0, json!({"name":"B"})), (4.0, json!({"name":"D","state":"gone"}))];
    let presence = vec![
        (1.0, json!({"sp":"s","cur":[1,2]})),
        (2.0, json!({"sp":"s","cur":[3,4],"vw":{"k":"3d","e":[1,1,1],"t":[2,2,2]}})),
        (4.0, json!({"sp":"s","cur":[5,6]})),
    ];
    let others = presence_others(Some(1.0), &presence, &peers);
    assert_eq!(others.len(), 1);
    assert_eq!(others[0].1.get("sp").and_then(|v| v.as_str()), Some("s"));
    let mut st = OverlayState::default();
    let rows = st.frame(&others, true, 70.0);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1.get("c"), Some(&json!(2.0)));
    let p = rows[0].1.get("point").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    assert!((p[0].as_f64().unwrap_or(0.0) - 3.0).abs() < 1e-9);
    assert!(rows[0].1.get("cam").and_then(|v| v.get("e")).is_some());
    let empty: Vec<(f64, Value)> = Vec::new();
    let rows = st.frame(&empty, true, 70.0);
    assert!(rows.is_empty() && st.shown.is_empty() && st.cams.is_empty());
}

#[test]
fn people_list_row_line_has_bits() {
    use cc_markup::live_presence::person_line;
    let row = json!({"cmd":"go","sp":"sheet 1","edits":2.0,"ago":{"key":"live.class.edited_min","n":2.0}});
    let line = person_line(&row);
    assert!(line.contains("Running go"));
    assert!(line.contains("On sheet 1"));
    assert!(line.contains("Edits: 2"));
    let none = person_line(&json!({"edits":0.0}));
    assert_eq!(none, "No edits yet");
}

#[test]
fn three_follow_snaps_and_applies_a_camera() {
    use cc_markup::live_follow::{three_follow_apply, three_follow_snap};
    let v = three_follow_snap(Some([3.0, 4.0, 5.0]), Some([1.0, 2.0, 3.0]), Some([0.0, 0.0, 1.0]), true, 2.0, Some(40.0), 2.0).unwrap();
    assert_eq!(v["k"], json!("3d"));
    assert_eq!(v["e"], json!([1.5, 2.0, 2.5]));
    assert_eq!(v["o"], json!(1.0));
    assert_eq!(v["z"], json!(2.0));
    assert!(v.get("f").is_none());
    let a = three_follow_apply(Some(&v), 2.0, true).unwrap();
    assert_eq!(a["e"], json!([3.0, 4.0, 5.0]));
    assert_eq!(a["t"], json!([1.0, 2.0, 3.0]));
    assert_eq!(a["zoom"], json!(2.0));
    let persp = three_follow_snap(Some([0.0, 0.0, 1.0]), Some([0.0, 0.0, 0.0]), None, false, 1.0, Some(45.0), 1.0).unwrap();
    assert_eq!(persp["f"], json!(45.0));
    assert_eq!(three_follow_apply(Some(&json!({"k": "2d"})), 1.0, true), None);
}

#[test]
fn presence_overlay_geometry_follows_the_js() {
    use cc_markup::live_presence::{camera_label_x, label_place, presence_arrow};
    assert_eq!(presence_arrow([10.0, 20.0]), [[10.0, 20.0], [13.0, 34.0], [16.5, 29.0], [22.0, 29.0]]);
    assert_eq!(label_place(-5.0, 0.0, 20.0, 200.0, 100.0), [2.0, 15.0]);
    assert_eq!(label_place(190.0, 90.0, 20.0, 200.0, 100.0), [170.0, 90.0]);
    assert_eq!(camera_label_x(100.0, Some([0.5, 0.0]), 30.0), 48.0);
    assert_eq!(camera_label_x(100.0, Some([0.1, 0.0]), 30.0), 114.0);
    assert_eq!(camera_label_x(100.0, None, 30.0), 114.0);
}

#[test]
fn people_list_who_and_follow_words() {
    use cc_markup::live_presence::{person_follow_label, person_who};
    assert_eq!(person_who(&json!({"name": "Ada", "host": true}), false).contains("Ada"), true);
    assert!(person_who(&json!({"name": "Ada", "host": true}), false).contains("host"));
    assert_eq!(person_who(&json!({}), true), person_who(&json!({"name": "x"}), true));
    assert!(person_follow_label(true).contains("Stop"));
    assert!(person_follow_label(false).contains("Follow"));
}

#[test]
fn camera_glyph_rotates_its_box_lens_and_line() {
    use cc_markup::live_presence::camera_glyph;
    let g = camera_glyph(&json!({"at": [10.0, 20.0], "dir": [0.0, 1.0], "line": 20.0})).unwrap();
    assert!(g["body"].is_array() && g["lens"].is_array());
    let line = g["line"][1].as_array().unwrap();
    assert!((line[0].as_f64().unwrap() - 10.0).abs() < 1e-9);
    assert_eq!(line[1], json!(40.0));
    let g2 = camera_glyph(&json!({"at": [10.0, 20.0], "dir": [0.0, 1.0], "line": 10.0})).unwrap();
    assert_eq!(g2["line"], json!(null));
    assert_eq!(camera_glyph(&json!({})), None);
}

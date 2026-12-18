//! 0.9.1 contour smoothing in the project display (project.js contours / contoursOf) and its setting in the file:
//! project.contours() follows display.smooth (light / strong), the key is saved only when on, an unknown value in a
//! file is ignored, and turning it off again restores the traced lines and the file as before.

use cc_civil::project::Project;
use serde_json::{Value, json};

#[test]
fn the_display_setting_smooths_the_projects_contours() {
    let mut p = Project::new();
    let mut pts = Vec::new();
    let mut n = 1usize;
    for i in 0..=20 {
        for j in 0..=20 {
            let (x, y) = (f64::from(i) * 10.0, f64::from(j) * 10.0);
            pts.push(cc_civil::points::Pt {
                n: n.to_string(),
                x,
                y,
                z: Some(100.0 + 0.15 * x + 0.05 * y + 8.0 * (-((x - 50.0) * (x - 50.0) + (y - 50.0) * (y - 50.0)) / 800.0).exp()),
                d: "G".into(),
                blk: None,
            });
            n += 1;
        }
    }
    p.set_points(pts, "site-topo.csv");
    assert!(p.state["display"].get("smooth").is_none(), "a new project has no smoothing key");
    let raw = p.contours();
    assert!(raw.len() > 5, "the surface has contour lines");
    let raw_pts: usize = raw.iter().map(|l| l.pts.len()).sum();
    // the setting is on: the lines are smoothed (more points), same lines / elevations / closed flags
    p.set_display("smooth", json!("strong"));
    assert_eq!(p.state["display"]["smooth"], json!("strong"));
    let sm = p.contours();
    let sm_pts: usize = sm.iter().map(|l| l.pts.len()).sum();
    assert_eq!(sm.len(), raw.len(), "the same lines");
    assert!(sm_pts > raw_pts, "smoothed lines carry more points ({sm_pts} vs {raw_pts})");
    assert!(sm.iter().zip(raw.iter()).all(|(a, b)| a.z == b.z && a.closed == b.closed), "same elevations and closed flags");
    // saved in the project file and read back
    let saved = p.to_json();
    assert_eq!(saved["display"]["smooth"], json!("strong"), "saved in the project file");
    let (q, _) = Project::from_json(&saved).expect("opens");
    assert_eq!(q.state["display"]["smooth"], json!("strong"), "and read back");
    // an unknown value in a file is ignored (the key goes)
    let mut bad = saved.clone();
    bad["display"]["smooth"] = json!("toString");
    let (b, _) = Project::from_json(&bad).expect("opens");
    assert!(b.state["display"].get("smooth").is_none(), "an unknown value in a file is ignored");
    // turned off again: the key goes and the file and lines are as before
    let before = p.to_json();
    p.set_display("smooth", json!("none"));
    assert!(p.state["display"].get("smooth").is_none(), "turned off: the key goes");
    assert_eq!(p.contours().iter().map(|l| l.pts.len()).sum::<usize>(), raw_pts, "the lines are the traced ones again");
    assert_eq!(p.to_json().get("display").and_then(|d| d.get("smooth")).cloned(), None, "the file has no smooth key");
    assert!(before["display"].get("smooth").is_some(), "with smoothing on the file had the key");
    // the next light smoothing differs from none and is not stronger than strong
    p.set_display("smooth", json!("light"));
    let light: usize = p.contours().iter().map(|l| l.pts.len()).sum();
    assert!(light > raw_pts && light <= sm_pts, "light adds points, no more than strong ({light} vs {raw_pts} / {sm_pts})");
    // a display value of the wrong type in a file is not read as smoothing
    let mut wrong = p.to_json();
    wrong["display"]["smooth"] = json!(true);
    let (w, _) = Project::from_json(&wrong).expect("opens");
    assert!(w.state["display"].get("smooth").is_none(), "a non-string smooth value is ignored");
    let _: Value = p.state.clone();
}

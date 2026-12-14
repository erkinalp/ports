//! elevdepth.js — how deep an elevation looks (0.12 DC.132). No DOM.
//!
//! An elevation looks at one grid line and shows what lies within a depth of it on each side. The depth is a setting of
//! each elevation (`grid.depth`, mm) with a project default (`state.elevDepth`, mm); a file made before it has neither
//! and every elevation keeps 1000 mm (1 m). The elevation drawings ([`crate::drawings`]) and the elevation view in 3D
//! ([`crate::winsel`]'s planes, made by the app) both ask here, so they always agree.
//!
//!   `ELEV_DEPTH_DEFAULT` 1000 · `ELEV_DEPTH_MIN` 50 · `ELEV_DEPTH_MAX` 100000      mm each side
//!   `cleanElevDepth(v)` → mm, or None when v is not a number in range (a blank or non-number)
//!   `elevDepthOf(state, grid)` → mm: the grid's own, else the project's, else 1000

use crate::store::State;
use serde_json::Value;

pub const ELEV_DEPTH_DEFAULT: f64 = 1000.0;
pub const ELEV_DEPTH_MIN: f64 = 50.0;
pub const ELEV_DEPTH_MAX: f64 = 100_000.0;

/// `cleanElevDepth(v)`: a number in range, from a number or number text; None for a blank or non-number.
pub fn clean_elev_depth(v: Option<&Value>) -> Option<f64> {
    let v = v?;
    let n = match v {
        Value::Null => return None,
        Value::String(s) if s.is_empty() => return None,
        Value::Number(x) => x.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    (n.is_finite() && (ELEV_DEPTH_MIN..=ELEV_DEPTH_MAX).contains(&n)).then_some(n)
}

/// `elevDepthOf(state, grid)`: the grid's own depth, else the project's, else 1000.
pub fn elev_depth_of(state: Option<&State>, grid: Option<&Value>) -> f64 {
    if let Some(d) = clean_elev_depth(grid.and_then(|g| g.get("depth"))) {
        return d;
    }
    if let Some(d) = clean_elev_depth(state.and_then(|s| s.get("elevDepth"))) {
        return d;
    }
    ELEV_DEPTH_DEFAULT
}

/// `elevDepthOf(state, grid)` for an untrusted grid object (a file's JSON value).
pub fn elev_depth_of_value(state: Option<&State>, grid: Option<&Value>) -> f64 {
    elev_depth_of(state, grid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_helper() {
        assert_eq!((ELEV_DEPTH_DEFAULT, ELEV_DEPTH_MIN, ELEV_DEPTH_MAX), (1000.0, 50.0, 100_000.0));
        assert_eq!(clean_elev_depth(Some(&json!(500))), Some(500.0));
        assert_eq!(clean_elev_depth(Some(&json!("3000"))), Some(3000.0));
        assert_eq!(clean_elev_depth(Some(&json!(6000.5))), Some(6000.5));
        for v in [Value::Null, json!(""), json!("x"), json!(49), json!(100001), json!(-5)] {
            assert_eq!(clean_elev_depth(Some(&v)), None, "{v}");
        }
        assert_eq!(clean_elev_depth(None), None);
        let s = State::from_value(json!({}));
        let s2 = State::from_value(json!({ "elevDepth": 2500 }));
        assert_eq!(elev_depth_of(Some(&s), Some(&json!({ "at": 0 }))), 1000.0);
        assert_eq!(elev_depth_of(Some(&s2), Some(&json!({ "at": 0 }))), 2500.0);
        assert_eq!(elev_depth_of(Some(&s2), Some(&json!({ "at": 0, "depth": 500 }))), 500.0);
        assert_eq!(elev_depth_of(None, None), 1000.0);
        let bad = State::from_value(json!({ "elevDepth": "x" }));
        assert_eq!(elev_depth_of(Some(&bad), Some(&json!({ "depth": "y" }))), 1000.0);
    }

    #[test]
    fn the_model_edits_undo_and_file() {
        use crate::model::{Model, read_model_json};
        use serde_json::json;
        let sample = crate::sample::sample_model("Sample frame").expect("sample");
        let mut m = Model::new(sample.state);
        assert!(m.state.get("elevDepth").is_none());
        m.change("d", |tx| tx.set_elev_depth(Some(&json!(2500)))).expect("set default");
        assert_eq!(m.state.get("elevDepth").and_then(|v| v.as_f64()), Some(2500.0));
        assert_eq!(
            elev_depth_of(Some(&m.state), Some(&m.state.get("grids").and_then(|g| g.get("y")).and_then(|y| y.get(0)).unwrap())),
            2500.0
        );
        m.change("g", |tx| tx.set_grid_depth("y", "A", Some(&json!(600)))).expect("set grid");
        let g_at = |st: &crate::store::State, axis: &str, label: &str| -> Option<f64> {
            crate::js::arr(st.get("grids").and_then(|g| g.get(axis)))
                .iter()
                .find(|g| crate::js::string_of(g.get("label")) == label)
                .and_then(|g| g.get("depth"))
                .and_then(|v| v.as_f64())
        };
        assert_eq!(g_at(&m.state, "y", "A"), Some(600.0));
        assert_eq!(g_at(&m.state, "y", "B"), None);
        let gb = crate::js::arr(m.state.get("grids").and_then(|g| g.get("y")))
            .iter()
            .find(|g| crate::js::string_of(g.get("label")) == "B")
            .cloned()
            .unwrap();
        assert_eq!(elev_depth_of(Some(&m.state), Some(&gb)), 2500.0);
        m.change("n", |tx| tx.set_grid_depth("x", "2", Some(&json!(3000)))).expect("set numbered");
        assert_eq!(g_at(&m.state, "x", "2"), Some(3000.0));
        m.undo();
        assert_eq!(g_at(&m.state, "x", "2"), None);
        assert_eq!(g_at(&m.state, "y", "A"), Some(600.0));
        m.undo();
        m.undo();
        assert!(m.state.get("elevDepth").is_none());
        assert_eq!(g_at(&m.state, "y", "A"), None);
        m.redo();
        m.redo();
        assert_eq!(m.state.get("elevDepth").and_then(|v| v.as_f64()), Some(2500.0));
        assert_eq!(g_at(&m.state, "y", "A"), Some(600.0));
        // empty clears
        m.change("c", |tx| tx.set_grid_depth("y", "A", Some(&json!("")))).expect("clear grid");
        assert_eq!(g_at(&m.state, "y", "A"), None);
        m.change("c", |tx| tx.set_elev_depth(Some(&json!("")))).expect("clear default");
        assert!(m.state.get("elevDepth").is_none());
        // refusals
        let e = m.change("x", |tx| tx.set_elev_depth(Some(&json!(10)))).err().expect("under 50");
        assert!(e.contains("millimeters from 50 to 100000"), "{e}");
        assert!(m.change("x", |tx| tx.set_grid_depth("y", "A", Some(&json!("deep")))).is_err());
        let e = m.change("x", |tx| tx.set_grid_depth("y", "Q", Some(&json!(800)))).err().expect("no grid line");
        assert!(e.contains("no grid line Q"), "{e}");
        assert!(m.state.get("elevDepth").is_none());
        // grids regenerated under the same labels keep their depths
        m.change("d", |tx| {
            tx.set_grid_depth("y", "A", Some(&json!(700)))?;
            tx.set_grid_depth("x", "1", Some(&json!(900)))
        })
        .expect("depths");
        let g2 = crate::model::grids_from_spacings("1 2 3", "6000 6000", "A B", "6000").expect("grids");
        m.change("grids", |tx| tx.set_grids(Some(&g2))).expect("set grids");
        assert_eq!(g_at(&m.state, "y", "A"), Some(700.0));
        assert_eq!(g_at(&m.state, "x", "1"), Some(900.0));
        assert_eq!(g_at(&m.state, "y", "B"), None);
        // save and open
        m.change("p", |tx| tx.set_elev_depth(Some(&json!(1800)))).expect("default");
        let (back, _) = read_model_json(&m.to_json()).expect("read back");
        assert_eq!(back.get("elevDepth").and_then(|v| v.as_f64()), Some(1800.0));
        assert_eq!(g_at(&back, "y", "A"), Some(700.0));
        assert_eq!(g_at(&back, "x", "1"), Some(900.0));
        // old file without it opens with 1000 everywhere
        let mut old: serde_json::Value = serde_json::from_str(&m.to_json()).expect("json");
        let o = old.as_object_mut().expect("object");
        o.remove("elevDepth");
        for axis in ["x", "y"] {
            if let Some(a) = o.get_mut("grids").and_then(|g| g.get_mut(axis)).and_then(|v| v.as_array_mut()) {
                for g in a {
                    if let Some(m) = g.as_object_mut() {
                        m.remove("depth");
                    }
                }
            }
        }
        let (o2, _) = read_model_json(&old.to_string()).expect("old");
        assert!(o2.get("elevDepth").is_none());
        for axis in ["x", "y"] {
            for g in crate::js::arr(o2.get("grids").and_then(|g| g.get(axis))) {
                assert_eq!(elev_depth_of(Some(&o2), Some(g)), 1000.0);
            }
        }
        // untrusted bad depths are dropped, not refused
        let mut bad: serde_json::Value = serde_json::from_str(&m.to_json()).expect("json");
        if let Some(o) = bad.as_object_mut() {
            o.insert("elevDepth".into(), json!("x"));
            if let Some(y) = o
                .get_mut("grids")
                .and_then(|g| g.get_mut("y"))
                .and_then(|v| v.as_array_mut())
                .and_then(|a| a.first_mut())
                .and_then(|obj| obj.as_object_mut())
            {
                y.insert("depth".into(), json!(-5));
            }
            if let Some(x) = o
                .get_mut("grids")
                .and_then(|g| g.get_mut("x"))
                .and_then(|v| v.as_array_mut())
                .and_then(|a| a.first_mut())
                .and_then(|obj| obj.as_object_mut())
            {
                x.insert("depth".into(), json!(1e9));
            }
        }
        let (o3, _) = read_model_json(&bad.to_string()).expect("bad depths dropped");
        assert!(o3.get("elevDepth").is_none());
        assert_eq!(g_at(&o3, "y", "A"), None);
        assert_eq!(g_at(&o3, "x", "1"), None);
    }

    #[test]
    fn the_elevation_drawing_and_cut_follow_the_depth() {
        use crate::build::build;
        use crate::drawings::drawing_set;
        use crate::marks::{mark_footings, mark_parts};
        let sample = crate::sample::sample_model("Sample frame").expect("sample");
        let built = build(&sample.state).expect("build");
        let marks = mark_parts(&built, 1.0, true);
        let fm = mark_footings(sample.state.list("footings"), true);
        let set = drawing_set(&sample.state, &built, &marks, Some(&fm), "2026-11-26", "", false);
        let sheet = set.sheets.iter().find(|s| s.id == "elevation:y:A").expect("elevation on A");
        assert_eq!(sheet.title, "Elevation on grid A");
        let sub = |sh: &crate::drawings::Sheet| -> String {
            sh.items
                .iter()
                .filter_map(|i| match i {
                    crate::display::Item::Text { s, .. } if s.starts_with("Looking at grid") => Some(s.clone()),
                    _ => None,
                })
                .next()
                .unwrap_or_default()
        };
        assert!(sub(sheet).contains("within 1000 of the line"), "{}", sub(sheet));
        let count = |sh: &crate::drawings::Sheet| sh.labels.iter().filter(|l| l.contains("W12x50")).count();
        let c1 = count(sheet);
        assert!(c1 > 0);
        // 8 m deep reaches the columns on grid B (7 m away in the sample)
        let mut st = sample.state.clone();
        if let Some(a) = st.get_mut("grids").and_then(|g| g.get_mut("y")).and_then(|v| v.as_array_mut()) {
            for g in a {
                if let Some(o) = g.as_object_mut()
                    && o.get("label").and_then(|v| v.as_str()) == Some("A")
                {
                    o.insert("depth".into(), json!(8000));
                }
            }
        }
        let set2 = drawing_set(&st, &built, &marks, Some(&fm), "2026-11-26", "", false);
        let sheet2 = set2.sheets.iter().find(|s| s.id == "elevation:y:A").expect("elevation on A again");
        assert!(sub(sheet2).contains("within 8000 of the line"), "{}", sub(sheet2));
        assert!(count(sheet2) > c1, "8 m shows more columns ({} vs {})", count(sheet2), c1);
        // the project default does the same for every elevation
        let mut st3 = sample.state.clone();
        st3.insert("elevDepth", json!(8000));
        let set3 = drawing_set(&st3, &built, &marks, Some(&fm), "2026-11-26", "", false);
        let sheet3 = set3.sheets.iter().find(|s| s.id == "elevation:y:A").expect("elevation on A default");
        assert_eq!(count(sheet3), count(sheet2));
        let sheet_b = set.sheets.iter().find(|s| s.id == "elevation:y:B").expect("elevation on B");
        assert!(sub(sheet_b).contains("within 1000 of the line"), "{}", sub(sheet_b));
    }
}

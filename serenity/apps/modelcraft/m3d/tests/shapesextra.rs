//! Ported from `shapes-shelf-test.mjs`, lane 3 (0.14 MW.445 shapes-shelf-extra.js).

use cc_m3d::shapesextra::*;
use cc_m3d::shapeshelf::{SHAPES, default_sizes, make_shape, solid_check};
use serde_json::json;
use std::collections::HashMap;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}
#[derive(Default)]
struct Store {
    d: HashMap<String, String>,
    refuse: bool,
}
impl MineStorage for Store {
    fn get_item(&self, key: &str) -> Option<String> {
        self.d.get(key).cloned()
    }
    fn set_item(&mut self, key: &str, value: &str) -> bool {
        if self.refuse {
            return false;
        }
        self.d.insert(key.to_string(), value.to_string());
        true
    }
}

#[test]
fn shapes_extra_letters_starters_hull_and_mine_store() {
    assert_eq!(LETTERS.len(), 36);
    assert_eq!(&LETTERS[..26], "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    assert_eq!(&LETTERS[26..], "0123456789");
    assert!(letter_sizes().iter().all(|q| q.min > 0.0 && q.min <= q.def && q.def <= q.max));
    assert_eq!(STARTERS.len(), 5);
    for id in ["nameTag", "keyRing", "phoneStand", "smallHouse", "pot"] {
        assert!(STARTERS.contains(&id));
    }
    for id in STARTERS {
        let parts = start_parts(id).unwrap();
        assert!(
            parts.len() >= 2 && parts.iter().all(|q| solid_check(&q.solid).errors.is_empty()),
            "{id}: every part is a closed outward solid"
        );
        let whole = start_solid(id).unwrap();
        let c = solid_check(&whole);
        assert!(close(c.bbox.min[2], 0.0, 1e-9) && c.bbox.max[2] > 0.0, "{id}: stands on the ground");
        assert!(c.errors.is_empty(), "{id}: as one picture solid it is closed {:?}", c.errors);
    }
    assert!(start_parts("nope").is_none() && start_solid("nope").is_none());
    assert!(close(solid_check(&start_solid("phoneStand").unwrap()).bbox.max[2], 0.083, 1e-9));
    let sq = hull2(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 0.5], [0.2, 0.9]]);
    assert_eq!(sq.len(), 4, "hull of a square with inner points is its 4 corners");
    assert!(!sq.is_empty());
    let _ = (SHAPES.len(), default_sizes("box"), make_shape("box", None));

    let clip = json!({"format": "modelcraft-clip", "version": 1, "units": "m", "top": {"id": "d1"}, "defs": [], "box": {"min": [0, 0, 0], "max": [1, 1, 1]}});
    let st = Store::default();
    assert!(load_mine(&st).is_empty(), "an empty store has no kept shapes");
    let mut st = st;
    let pic = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
    let k1 = keep_mine(&mut st, "  foot  ", &clip, &pic);
    assert!(k1.ok && k1.list.len() == 1 && k1.list[0].name == "foot", "a kept shape is stored under a trimmed name");
    let l = load_mine(&st);
    assert!(l[0].name == "foot" && l[0].clip["format"] == "modelcraft-clip" && l[0].pic.len() == 3);
    let k_bad = keep_mine(&mut st, "", &clip, &[]);
    assert!(!k_bad.ok && k_bad.error == Some("emptyName"));
    assert_eq!(keep_mine(&mut st, "x", &json!({"format": "nope"}), &[]).error, Some("noClip"));
    let mut big = clip.clone();
    big["junk"] = json!("x".repeat(1_600_000));
    assert_eq!(keep_mine(&mut st, "big", &big, &[]).error, Some("tooBig"), "a shape over 1.5 MB is refused");
    let k2 = keep_mine(&mut st, "hand<b>", &clip, &[]);
    assert!(k2.ok);
    assert!(k2.list[1].id != *k1.id.as_ref().unwrap(), "a second one gets its own id");
    assert!(!k2.list[1].name.contains('<') && !k2.list[1].name.contains('>'), "angle brackets are taken out of the name");
    let k1id = k1.id.clone().unwrap();
    let r = rename_mine(&mut st, &k1id, "leg");
    assert!(
        r.list[0].name == "leg"
            && rename_mine(&mut st, "nope", "a").error == Some("gone")
            && rename_mine(&mut st, &k1id, " ").error == Some("emptyName")
    );
    let d = delete_mine(&mut st, &k1id);
    assert!(d.list.len() == 1 && load_mine(&st).len() == 1);
    st.d.insert(
        MINE_KEY.to_string(),
        serde_json::to_string(&json!([
            {"id": "s1", "name": "ok", "clip": clip},
            {"id": "bad", "name": "x", "clip": clip},
            {"id": "s2", "name": "", "clip": clip},
            {"id": "s3", "name": "y", "clip": {"format": "other"}},
            null, 5
        ]))
        .unwrap(),
    );
    let l = load_mine(&st);
    assert!(l.len() == 1 && l[0].id == "s1", "damaged or foreign entries in the store are dropped, never thrown");
    st.d.insert(MINE_KEY.to_string(), "{not json".into());
    assert!(
        load_mine(&st).is_empty() && keep_mine(&mut st, "again", &clip, &[]).ok,
        "a damaged store reads empty and can be written again"
    );
    let mut full = Store::default();
    for i in 0..MINE_MAX {
        assert!(keep_mine(&mut full, &format!("n{i}"), &clip, &[]).ok);
    }
    assert_eq!(keep_mine(&mut full, "one more", &clip, &[]).error, Some("full"));
    let mut refuse = Store { refuse: true, ..Store::default() };
    assert_eq!(keep_mine(&mut refuse, "q", &clip, &[]).error, Some("store"), "a browser that refuses to store gives the code store");
}

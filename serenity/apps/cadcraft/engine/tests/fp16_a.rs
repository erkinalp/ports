//! LEADER, ATTOUT and ATTIN of CadCraft 0.16.0 (forward-port slice a), driven end to end through the command line with
//! a stub host.
//!
//! Where the expected values come from: the reference (the 0.16.0 app modules) run under Node with its real `Doc`, its
//! real command `Engine` and a stub host that has `saveBlob` and `pickText`, the same lines typed. The reference's
//! `leader.js` and `attio.js` have no test file of their own in the release (the browser tests need a window), so every
//! printed line, prompt, text and number below is such a run. The hostile inputs not in such a run are this port's own.
//! One difference is on purpose: the reference hands the note to the multileader text editor; here the words are asked on
//! the command line, as MLEADER does.
//!
//! The catalog is the real files laid over each other as the app lays them: 0.5, 0.12.1, 0.14.0, 0.14.2, 0.15.0, 0.16.0.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::{Entity, Geo};
use cc_cad_geom::geom::Bounds;
use cc_cad_geom::leader::{leader_geometry, smooth};
use cc_engine::{Engine, Host, Lang, Pick, PickedFile};
use cc_geom::P2;
use serde_json::{Value, json};

#[derive(Default)]
struct Log {
    lines: Vec<String>,
    selection: Vec<u64>,
    /// None = the host cannot save a file
    blobs: Option<Vec<(String, Vec<u8>, String)>>,
    /// None = the host cannot pick a file
    text_file: Option<Vec<u8>>,
}

struct Stub(Rc<RefCell<Log>>);

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.0.borrow_mut().lines.push(s.into());
    }
    fn prompt(&mut self, s: &str) {
        if !s.is_empty() {
            self.0.borrow_mut().lines.push(format!("? {s}"));
        }
    }
    fn cursor(&self) -> Option<P2> {
        Some(P2::new(0.0, 0.0))
    }
    fn selection(&self) -> Vec<u64> {
        self.0.borrow().selection.clone()
    }
    fn set_selection(&mut self, ids: &[u64]) {
        self.0.borrow_mut().selection = ids.to_vec();
    }
    fn pick_at(&self, _doc: &Doc, _p: P2) -> Option<u64> {
        None
    }
    fn pick_window(&self, _doc: &Doc, _w: &Bounds, _crossing: bool) -> Vec<u64> {
        Vec::new()
    }
    fn preview(&mut self, _ents: Vec<Entity>) {}
    fn zoom_extents(&mut self) {}
    fn zoom_window(&mut self, _a: P2, _b: P2, _exact: bool) {}
    fn can_save_blob(&self) -> bool {
        self.0.borrow().blobs.is_some()
    }
    fn save_blob(&mut self, name: &str, data: &[u8], mime: &str) {
        if let Some(b) = self.0.borrow_mut().blobs.as_mut() {
            b.push((name.to_string(), data.to_vec(), mime.to_string()));
        }
    }
    fn pick_text_file(&mut self, _title: &str, _accept: &str) -> Pick<Option<PickedFile>> {
        match &self.0.borrow().text_file {
            Some(bytes) => Pick::Now(Some(PickedFile { name: "in.txt".into(), bytes: bytes.clone() })),
            None => Pick::Unsupported,
        }
    }
}

fn lang() -> Lang {
    let mut all = serde_json::Map::new();
    for text in [
        include_str!("../../../../assets/lang/cadcraft/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.12.1/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.0/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.2/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.15.0/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.16.0/en.json"),
    ] {
        let v: Value = serde_json::from_str(text).expect("a catalog file is JSON");
        for (k, t) in v.as_object().expect("a catalog is an object") {
            all.insert(k.clone(), t.clone());
        }
    }
    Lang::new(&Value::Object(all))
}

struct H {
    eng: Engine,
    log: Rc<RefCell<Log>>,
}

impl H {
    /// Two blocks: DOOR (MARK, NOTE and the constant CONST) and WIN (MARK); a DOOR (1) and a WIN (2) placed.
    fn new() -> H {
        let mut d = Doc::new();
        d.load(&json!({
            "layers": [{ "name": "0" }],
            "blocks": [
                { "name": "DOOR", "base": { "x": 0, "y": 0 }, "entities": [],
                  "attdefs": [{ "tag": "MARK", "def": "D1", "prompt": "m" }, { "tag": "NOTE", "def": "", "prompt": "n" },
                              { "tag": "CONST", "def": "K", "prompt": "c", "constant": true }] },
                { "name": "WIN", "base": { "x": 0, "y": 0 }, "entities": [],
                  "attdefs": [{ "tag": "MARK", "def": "W", "prompt": "m" }] }
            ],
            "entities": [
                { "id": 1, "type": "insert", "layer": "0", "block": "DOOR", "x": 0, "y": 0, "attrs": { "MARK": "D-1", "NOTE": "a\tb\nc\\d" } },
                { "id": 2, "type": "insert", "layer": "0", "block": "WIN", "x": 5, "y": 0, "attrs": { "MARK": "W-1" } }
            ]
        }));
        let log = Rc::new(RefCell::new(Log::default()));
        H { eng: Engine::new(d, Box::new(Stub(Rc::clone(&log))), lang()), log }
    }
    fn ty(&mut self, lines: &[&str]) {
        for l in lines {
            self.eng.text(l);
        }
    }
    fn log(&self) -> Vec<String> {
        std::mem::take(&mut self.log.borrow_mut().lines)
    }
    fn depth(&self) -> usize {
        self.eng.doc().undo_stack.len()
    }
    fn all(&self) -> Vec<Entity> {
        self.eng.doc().all()
    }
    fn attrs(&self, id: u64) -> Value {
        match self.eng.doc().get(id).map(|e| e.geo.clone()) {
            Some(Geo::Insert(i)) => Value::Object(i.attrs.unwrap_or_default()),
            other => panic!("{id} is not a reference: {other:?}"),
        }
    }
    fn save_to_file(&self) {
        self.log.borrow_mut().blobs = Some(Vec::new());
    }
    fn file(&self, text: &str) {
        self.log.borrow_mut().text_file = Some(text.as_bytes().to_vec());
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
}

fn xy(e: &Entity) -> Vec<(f64, f64)> {
    match &e.geo {
        Geo::Poly(p) => p.pts.iter().map(|v| (v.x, v.y)).collect(),
        other => panic!("not a polyline: {other:?}"),
    }
}

fn loops(e: &Entity) -> Vec<f64> {
    match &e.geo {
        Geo::Hatch(h) => h.loops.first().cloned().unwrap_or_default(),
        other => panic!("not a hatch: {other:?}"),
    }
}

// ----------------------------------------------------------------------------------------------------------- LEADER

const TIP: &str = "? Specify leader arrowhead location [Format]:";
const NEXT: &str = "? Specify next point (Enter to finish) [Format/Undo]:";

fn mleader_of(h: &H, n: usize) -> (cc_cad::entity::Mleader, Entity) {
    let all = h.all();
    let e = all.get(n).cloned().expect("an object");
    match &e.geo {
        Geo::Mleader(l) => (l.clone(), e),
        other => panic!("not a multileader: {other:?}"),
    }
}

#[test]
fn leader_alias_prompts_and_the_object() {
    let mut h = H::new();
    h.ty(&["LEAD", "0,0", "10,5", "20,5", "", "Hello", ""]);
    // the reference's prompts, then the note (asked on the command line here)
    let log = h.log();
    assert_eq!(&log[..5], ["Command: LEADER".to_string(), TIP.into(), NEXT.into(), NEXT.into(), NEXT.into()]);
    assert_eq!(log.last().map(String::as_str), Some("Leader made with its note."));
    let (l, e) = mleader_of(&h, 2);
    assert_eq!(l.pts, vec![P2::new(0.0, 0.0), P2::new(10.0, 5.0), P2::new(20.0, 5.0)]);
    assert_eq!((l.dir, l.s.as_deref(), l.h), (Some(1.0), Some("Hello"), Some(2.5)));
    let st = l.st.expect("a look");
    assert_eq!(
        (st.get("asz"), st.get("dogleg"), st.get("gap"), st.get("arrow")),
        (Some(&json!(2.5)), Some(&json!(0)), Some(&json!(0.625)), None)
    );
    assert_eq!(e.extra.get("legacy"), Some(&Value::Bool(true)));
    assert!(e.extra.get("curve").is_none());
    assert_eq!(h.depth(), 1);
    // the plain objects it draws (reference leaderGeometry): the line, the arrowhead, the note at the last point
    let g = leader_geometry(&e);
    assert_eq!(g.len(), 3);
    assert_eq!(xy(&g[0]), [(0.0, 0.0), (10.0, 5.0), (20.0, 5.0)]);
    let want = [0.0, 0.0, 2.422406975624772, 0.74535599249993, 2.0497289793748075, 1.4907119849998598];
    assert!(loops(&g[1]).iter().zip(want).all(|(a, b)| near(*a, b)), "{:?}", loops(&g[1]));
    match &g[2].geo {
        Geo::Text(t) => assert_eq!((t.s.as_str(), t.x, t.ha.as_deref()), ("Hello", 20.625, Some("left"))),
        other => panic!("{other:?}"),
    }
}

#[test]
fn leader_format_spline_none_and_undo_and_it_sticks() {
    let mut h = H::new();
    // reference: LEADER 0,0 F N S 10,5 20,0 30,5 U 30,8 Enter Enter
    h.ty(&["LEADER", "0,0", "F", "N", "S", "10,5", "20,0", "30,5", "U", "30,8", "", ""]);
    let log = h.log();
    assert_eq!(
        log[..5],
        ["Command: LEADER", TIP, NEXT, "? Arrowhead: Arrow or None <A>:", "? Line: Straight or Spline <T>:"].map(String::from)
    );
    assert_eq!(log.last().map(String::as_str), Some("Leader made without a note."));
    let (l, e) = mleader_of(&h, 2);
    assert_eq!(l.pts, vec![P2::new(0.0, 0.0), P2::new(10.0, 5.0), P2::new(20.0, 0.0), P2::new(30.0, 8.0)]);
    assert_eq!(l.s.as_deref(), Some(""));
    assert_eq!(l.st.as_ref().and_then(|s| s.get("arrow")), Some(&json!("NONE")));
    assert_eq!(e.extra.get("curve"), Some(&Value::Bool(true)));
    // no arrowhead, a curve of 8 steps a span (3 spans), no note
    let g = leader_geometry(&e);
    assert_eq!((g.len(), xy(&g[0]).len()), (1, 25));
    // the format is kept for the next leader (E.leaderFmt)
    h.ty(&["LEADER", "1,1", "5,5", "", ""]);
    let (l, e) = mleader_of(&h, 3);
    assert_eq!(l.st.as_ref().and_then(|s| s.get("arrow")), Some(&json!("NONE")));
    assert_eq!(e.extra.get("curve"), Some(&Value::Bool(true)));
    // typing A and T puts it back; anything else leaves it
    h.ty(&["LEADER", "1,1", "F", "arrow", "x", "9,9", "", ""]);
    let (l, e) = mleader_of(&h, 4);
    assert!(l.st.as_ref().and_then(|s| s.get("arrow")).is_none());
    assert_eq!(e.extra.get("curve"), Some(&Value::Bool(true)));
}

#[test]
fn leader_same_point_and_too_few() {
    let mut h = H::new();
    // reference: 1,1 then 1,1 again: "That is the same point as the last one."; Enter with one point cancels
    h.ty(&["LEADER", "1,1", "1,1", ""]);
    let log = h.log();
    assert_eq!(log[..5], ["Command: LEADER", TIP, NEXT, "That is the same point as the last one.", NEXT].map(String::from));
    assert_eq!(log.get(5).map(String::as_str), Some("*Cancel*"));
    assert_eq!(h.all().len(), 2);
    assert_eq!(h.depth(), 0);
}

#[test]
fn leader_dir_follows_the_last_segment_and_hostile_words() {
    let mut h = H::new();
    h.ty(&["LEADER", "10,0", "0,5", "", " ", ""]);
    // a note of white space is no note
    assert_eq!(h.log().last().map(String::as_str), Some("Leader made without a note."));
    let (l, _) = mleader_of(&h, 2);
    assert_eq!(l.dir, Some(-1.0));
    // an Escape in the middle draws nothing
    h.ty(&["LEADER", "0,0", "1,1"]);
    h.eng.escape();
    assert_eq!(h.all().len(), 3);
}

#[test]
fn smooth_matches_the_reference() {
    // reference smooth([(0,0),(10,5),(20,0)], 4)
    let got = smooth(&[P2::new(0.0, 0.0), P2::new(10.0, 5.0), P2::new(20.0, 0.0)], 4);
    let want = [
        (0.0, 0.0),
        (1.796875, 1.1328125),
        (4.375, 2.8125),
        (7.265625, 4.3359375),
        (10.0, 5.0),
        (12.734375, 4.3359375),
        (15.625, 2.8125),
        (18.203125, 1.1328125),
        (20.0, 0.0),
    ];
    assert_eq!(got.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>(), want);
    // fewer than three points come back as they are; none is none
    let two = [P2::new(0.0, 0.0), P2::new(1.0, 1.0)];
    assert_eq!(smooth(&two, 8), two);
    assert!(smooth(&[], 8).is_empty());
}

fn arrow_ent(arrow: &str) -> Entity {
    let mut st = serde_json::Map::new();
    st.insert("asz".into(), json!(3));
    st.insert("dogleg".into(), json!(0));
    st.insert("gap".into(), json!(1));
    st.insert("arrow".into(), json!(arrow));
    Entity::new(Geo::Mleader(cc_cad::entity::Mleader {
        pts: vec![P2::new(1.0, 2.0), P2::new(4.0, 6.0)],
        dir: Some(1.0),
        s: Some(String::new()),
        h: Some(2.5),
        ww: None,
        ls: None,
        st: Some(st),
    }))
}

#[test]
fn arrowheads_match_the_reference() {
    // reference leaderGeometry with st.arrow DOT, DOTSMALL, OPEN, OPEN30, OPEN90, NONE and an unknown name
    let dot = leader_geometry(&arrow_ent("DOT"));
    let ring = loops(&dot[1]);
    assert_eq!(ring.len(), 32);
    for (got, want) in ring.iter().take(6).zip([2.5, 2.0, 2.38581929876693, 2.5740251485476344, 2.0606601717798214, 3.060660171779821]) {
        assert!(near(*got, want), "{got} {want}");
    }
    let small = loops(&leader_geometry(&arrow_ent("DOTSMALL"))[1]);
    assert!(near(small[0], 1.75) && near(small[1], 2.0) && near(small[2], 1.692909649383465));
    let open = |name: &str| xy(&leader_geometry(&arrow_ent(name))[1]);
    let close = |got: Vec<(f64, f64)>, want: [(f64, f64); 3]| {
        assert!(got.iter().zip(want).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1)), "{got:?}");
    };
    close(open("OPEN"), [(3.5999999999999996, 3.8000000000000003), (1.0, 2.0), (1.9999999999999998, 5.0)]);
    close(open("OPEN30"), [(3.4430780618346946, 3.9176914536239797), (1.0, 2.0), (2.156921938165305, 4.882308546376021)]);
    close(open("OPEN90"), [(5.2, 2.6000000000000005), (1.0, 2.0), (0.39999999999999947, 6.2)]);
    assert_eq!(leader_geometry(&arrow_ent("NONE")).len(), 1);
    let closed = loops(&leader_geometry(&arrow_ent("CLOSED"))[1]);
    assert!(near(closed[2], 3.1999999999999997) && near(closed[3], 4.1000000000000005));
    // a name that is not a string is the closed arrow
    let mut e = arrow_ent("x");
    if let Geo::Mleader(l) = &mut e.geo
        && let Some(st) = l.st.as_mut()
    {
        st.insert("arrow".into(), json!(7));
    }
    assert_eq!(loops(&leader_geometry(&e)[1]).len(), 6);
}

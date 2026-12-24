use cc_part::cam_holder as ch;
use cc_part::cam_tools::Storage;
use cc_part::jv;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::FRAC_PI_2;

fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}
fn check(bad: &mut Vec<String>, name: &str, v: &Value, want: &str) {
    let got = fnv(&jv::stringify(v));
    if got != want {
        bad.push(format!("{name}: {got} != {want}"));
    }
}
fn obj(pairs: Vec<(&str, Value)>) -> Value {
    jv::obj(pairs)
}
fn n(x: f64) -> Value {
    jv::num(x)
}
fn s(x: &str) -> Value {
    Value::String(x.to_string())
}

fn seg3(d0: f64, d1: f64, h: f64) -> Value {
    obj(vec![("d0", n(d0)), ("d1", n(d1)), ("h", n(h))])
}
fn holder(stickout: f64, shank_d: Option<f64>, segments: &[(f64, f64, f64)]) -> Value {
    obj(vec![
        ("stickout", n(stickout)),
        ("shankD", shank_d.map_or(Value::Null, n)),
        ("segments", Value::Array(segments.iter().map(|(d0, d1, h)| seg3(*d0, *d1, *h)).collect())),
    ])
}
fn htool(d: f64, flute: f64, h: Option<Value>) -> Value {
    obj(vec![("d", n(d)), ("fluteLen", n(flute)), ("holder", h.unwrap_or(Value::Null))])
}
fn holder_of(name: &str, stickout: f64, d: f64) -> Value {
    obj(vec![("name", s(name)), ("stickout", n(stickout)), ("segments", Value::Array(vec![seg3(d, d, 20.0)]))])
}
fn try_val(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => obj(vec![("error", s(&e))]),
    }
}
fn try_bool(r: Result<bool, String>) -> Value {
    match r {
        Ok(v) => Value::Bool(v),
        Err(e) => obj(vec![("error", s(&e))]),
    }
}

struct MemStore {
    map: RefCell<HashMap<String, String>>,
}
impl MemStore {
    fn new(raw: Option<String>) -> Self {
        let mut m = HashMap::new();
        if let Some(r) = raw {
            m.insert(ch::HOLDERS_KEY.to_string(), r);
        }
        MemStore { map: RefCell::new(m) }
    }
    fn raw(&self) -> Option<String> {
        self.map.borrow().get(ch::HOLDERS_KEY).cloned()
    }
}
impl Storage for MemStore {
    fn get(&self, key: &str) -> Option<String> {
        self.map.borrow().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> bool {
        self.map.borrow_mut().insert(key.to_string(), value.to_string());
        true
    }
}

const BOX_POSITIONS: [f64; 42] = [
    -10.0, -10.0, 0.0, 10.0, -10.0, 0.0, 10.0, 10.0, 0.0, -10.0, 10.0, 0.0, -10.0, -10.0, 10.0, 10.0, -10.0, 10.0, 10.0, 10.0, 10.0, -10.0,
    10.0, 10.0, 0.0, 0.0, 12.0, 4.0, 0.0, 12.0, 0.0, 4.0, 12.0, 0.0, 0.0, 6.0, 0.0, 5.0, 6.0, 5.0, 0.0, 6.0,
];
const BOX_INDICES: [u32; 18] = [4, 5, 6, 4, 6, 7, 0, 2, 1, 0, 3, 2, 8, 9, 10, 11, 12, 13];
fn box_mesh() -> ch::Part {
    ch::Part::new(BOX_POSITIONS.to_vec(), BOX_INDICES.to_vec())
}
fn prism(half: f64, z0: f64, z1: f64) -> ch::Part {
    let positions = vec![
        -half, -half, z0, half, -half, z0, half, half, z0, -half, half, z0, -half, -half, z1, half, -half, z1, half, half, z1, -half, half,
        z1,
    ];
    let indices = vec![0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7, 4, 5, 6, 4, 6, 7, 0, 2, 1, 0, 3, 2];
    ch::Part::new(positions, indices)
}
fn stepped() -> ch::Part {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for lv in 0..=9i32 {
        let half = 15.0 - f64::from(lv);
        positions.extend_from_slice(&[
            -half,
            -half,
            f64::from(lv),
            half,
            -half,
            f64::from(lv),
            half,
            half,
            f64::from(lv),
            -half,
            half,
            f64::from(lv),
        ]);
    }
    for lv in 0..9i32 {
        let a = lv * 4;
        let b = (lv + 1) * 4;
        for side in 0..4i32 {
            let s2 = (side + 1) % 4;
            for idx in [a + side, a + s2, b + s2, a + side, b + s2, b + side] {
                indices.push(idx as u32);
            }
        }
    }
    ch::Part::new(positions, indices)
}
fn two_mesh() -> ch::Part {
    let positions = vec![
        -10.0, -10.0, 0.0, 10.0, -10.0, 0.0, 10.0, 10.0, 0.0, -10.0, 10.0, 0.0, -10.0, -10.0, 10.0, 10.0, -10.0, 10.0, 10.0, 10.0, 10.0,
        -10.0, 10.0, 10.0, -5.0, -5.0, 10.0, 5.0, -5.0, 10.0, 5.0, 5.0, 10.0, -5.0, 5.0, 10.0, -5.0, -5.0, 20.0, 5.0, -5.0, 20.0, 5.0, 5.0,
        20.0, -5.0, 5.0, 20.0,
    ];
    let indices = vec![
        0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7, 8, 9, 13, 8, 13, 12, 9, 10, 14, 9, 14, 13, 10, 11, 15, 10,
        15, 14, 11, 8, 12, 11, 12, 15,
    ];
    ch::Part::new(positions, indices)
}

fn seg_line(a: [f64; 3], b: [f64; 3]) -> Value {
    obj(vec![("k", s("feed")), ("a", jv::pt3(a)), ("b", jv::pt3(b)), ("f", n(600.0)), ("op", s("o1"))])
}
fn run_check(tool: &Value, model: &ch::Model, sim: Option<&ch::StockSim>, segs: &[Value], cap: Option<f64>) -> Value {
    let mut c = ch::create_check(tool, model, sim, segs, cap);
    for sg in segs {
        c.step(sg);
    }
    c.done()
}

#[test]
fn cam_holder_new_discs_outline_match_the_js_under_node() {
    // the hashes of `node tests/asm_cam_holder_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // newHolder
    let tools = [
        htool(6.0, 20.0, None),
        htool(10.0, 5.0, None),
        htool(200.0, 10.0, None),
        htool(2.3456, 12.34567, None),
        htool(0.05, 0.0, None),
        htool(0.1, 100.0, None),
    ];
    let new_holder: Vec<Value> = tools.iter().map(ch::new_holder).collect();
    check(&mut bad, "newHolder", &Value::Array(new_holder), "46bf81bcba4d59c0");

    // holderDiscs (the tool with no holder is left out: the JS throws on it)
    let h_tools: Vec<(&str, Value)> = vec![
        ("flat", htool(6.0, 20.0, Some(holder(20.0, None, &[(40.0, 40.0, 40.0)])))),
        ("shank", htool(6.0, 20.0, Some(holder(50.0, None, &[(10.0, 10.0, 20.0)])))),
        ("shankD", htool(6.0, 20.0, Some(holder(50.0, Some(8.0), &[(10.0, 10.0, 20.0)])))),
        ("coneUp", htool(6.0, 20.0, Some(holder(10.0, None, &[(10.0, 20.0, 30.0)])))),
        ("coneDown", htool(6.0, 20.0, Some(holder(10.0, None, &[(20.0, 10.0, 30.0)])))),
        ("wider", htool(6.0, 20.0, Some(holder(10.0, None, &[(10.0, 10.0, 20.0), (10.0, 10.0, 20.0), (12.0, 12.0, 5.0)])))),
        ("zero", htool(6.0, 20.0, Some(holder(10.0, None, &[(0.0, 0.0, 5.0)])))),
        ("justOver", htool(8.0, 20.0, Some(holder(20.05, None, &[(10.0, 12.0, 4.0)])))),
        ("narrow", htool(6.0, 20.0, Some(holder(5.0, None, &[(12.0, 8.0, 7.0)])))),
        ("none", htool(6.0, 20.0, None)),
    ];
    let discs = obj(h_tools
        .iter()
        .filter(|(_, t)| t.get("holder").is_some_and(|h| h.is_object()))
        .map(|(k, t)| (*k, ch::holder_discs(t)))
        .collect());
    check(&mut bad, "discs", &discs, "3a85dbcaac3aa446");

    let outline = obj(h_tools.iter().map(|(k, t)| (*k, ch::tool_outline(t))).collect());
    check(&mut bad, "outline", &outline, "0c466dade2ab6f66");
    let outline_no_holder = Value::Array(vec![
        ch::tool_outline(&obj(vec![("d", n(6.0)), ("fluteLen", n(20.0))])),
        ch::tool_outline(&obj(vec![("d", n(30.0)), ("fluteLen", n(10.0))])),
    ]);
    check(&mut bad, "outlineNoHolder", &outline_no_holder, "08d6deb3b62cf4a1");

    if !bad.is_empty() {
        panic!("mismatches: {}", bad.join("; "));
    }
}

#[test]
fn cam_holder_tri_part_stock_top_match_the_js_under_node() {
    let mut bad: Vec<String> = Vec::new();

    #[allow(clippy::type_complexity)]
    let tri_cases: [[f64; 12]; 11] = [
        [-2.0, -2.0, 5.0, 2.0, -2.0, 5.0, 0.0, 2.0, 5.0, 0.0, 0.0, 1.0],
        [-2.0, -2.0, -2.0, 2.0, -2.0, 2.0, 0.0, 2.0, 0.0, 0.0, 0.0, 1.0],
        [0.5, 0.0, 7.0, 5.0, 0.0, 0.0, 0.0, 5.0, 0.0, 0.0, 0.0, 1.0],
        [-2.0, 0.0, 0.0, 2.0, 0.0, 10.0, 0.0, 5.0, 0.0, 0.0, 0.0, 1.0],
        [-10.0, -10.0, 5.0, -8.0, -10.0, 5.0, -9.0, -8.0, 5.0, 0.0, 0.0, 1.0],
        [-2.0, -1.0, 3.0, 0.0, 2.0, 4.0, 2.0, -1.0, 5.0, 0.0, 0.0, 2.0],
        [-2.0, -1.0, 3.0, 0.0, 2.0, 4.0, 2.0, -1.0, 5.0, 0.0, 0.0, 0.0],
        [-2.0, -1.0, 3.0, 0.0, 2.0, 4.0, 2.0, -1.0, 5.0, 0.0, 0.0, 10.0],
        [0.0, 0.0, 9.0, 1.0, 0.0, 9.0, 0.0, 1.0, 9.0, 0.0, 0.0, 0.5],
        [3.0, 3.0, 1.0, 5.0, 3.0, 2.0, 4.0, 5.0, 3.0, 0.0, 0.0, 1.0],
        [-2.0, -1.0, 3.0, 0.0, 2.0, 4.0, 2.0, -1.0, 5.0, 1.5, -0.5, 0.75],
    ];
    let tri: Vec<Value> = tri_cases
        .iter()
        .map(|c| n(ch::tri_top_in_disc(c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8], c[9], c[10], c[11])))
        .collect();
    check(&mut bad, "tri", &Value::Array(tri), "3149705a2c2a773f");

    // partTop
    let part = box_mesh();
    let tops = [
        (0.0, 0.0, 1.0, f64::NEG_INFINITY, false),
        (8.0, 8.0, 2.0, f64::NEG_INFINITY, false),
        (0.0, 0.0, 1.0, f64::NEG_INFINITY, true),
        (0.0, 0.0, 0.5, 11.0, false),
        (0.0, 0.0, 0.5, 13.0, false),
        (100.0, 0.0, 1.0, f64::NEG_INFINITY, false),
        (0.0, 0.0, 0.0, f64::NEG_INFINITY, false),
        (0.0, 0.0, 100.0, f64::NEG_INFINITY, false),
        (0.0, 0.0, 1.0, 8.0, false),
        (1.0, 1.0, 0.2, f64::NEG_INFINITY, true),
        (7.0, 0.0, 0.1, 0.0, true),
    ];
    let pt: Vec<Value> = tops.iter().map(|(px, py, r, floor, down)| n(ch::part_top(&part, *px, *py, *r, *floor, *down))).collect();
    check(&mut bad, "partTop", &Value::Array(pt), "e49f48669a6eeb5e");

    // stockTop
    let mut z = vec![0.0f64; 1600];
    for j in 0..40usize {
        for i in 0..40usize {
            #[allow(clippy::cast_precision_loss)]
            {
                z[j * 40 + i] = ((i % 3) as f64) + ((j % 4) as f64) * 0.5 + 0.25 * ((i * j % 5) as f64);
            }
        }
    }
    let mut sim = ch::StockSim::new(40, 40, -10.0, -10.0, 0.5, z);
    let mut stock = vec![
        ch::stock_top(&sim, 0.0, 0.0, 1.0, 0.0),
        ch::stock_top(&sim, 0.0, 0.0, 1.0, 0.0),
        ch::stock_top(&sim, -8.0, -8.0, 0.3, -1.0),
        ch::stock_top(&sim, 9.0, 9.0, 2.0, 0.0),
        ch::stock_top(&sim, 0.0, 0.0, 0.1, 10.0),
        ch::stock_top(&sim, 0.0, 0.0, -1.0, 0.0),
        ch::stock_top(&sim, 0.0, 0.0, 0.0, -5.0),
        ch::stock_top(&sim, 100.0, 0.0, 1.0, 0.0),
    ];
    // a block's cell set higher after its height was cached (the stock only ever goes down)
    sim.z[20 * 40 + 20] = 50.0;
    stock.push(ch::stock_top(&sim, 0.25, 0.25, 0.8, 0.0));
    let stock: Vec<Value> = stock.into_iter().map(n).collect();
    check(&mut bad, "stockTop", &Value::Array(stock), "d87535753d6b5ce5");

    if !bad.is_empty() {
        panic!("mismatches: {}", bad.join("; "));
    }
}

#[test]
fn cam_holder_places_check_warnings_match_the_js_under_node() {
    let mut bad: Vec<String> = Vec::new();
    let places_val = |v: Vec<[f64; 2]>| -> Value { Value::Array(v.iter().map(|p| jv::pt2(*p)).collect()) };

    let none = places_val(ch::place_offsets(None));
    let null_value = places_val(ch::place_offsets(Some(&Value::Null)));
    let empty_places = Value::Array(vec![]);
    let empty = places_val(ch::place_offsets(Some(&empty_places)));
    let one_places = Value::Array(vec![obj(vec![("x", n(0.0)), ("y", n(0.0)), ("on", Value::Bool(true))])]);
    let one = places_val(ch::place_offsets(Some(&one_places)));
    let two_places = Value::Array(vec![
        obj(vec![("x", n(0.0)), ("y", n(0.0)), ("on", Value::Bool(true))]),
        obj(vec![("x", n(10.0)), ("y", n(0.0)), ("on", Value::Bool(true))]),
    ]);
    let two = places_val(ch::place_offsets(Some(&two_places)));
    let off_places = Value::Array(vec![
        obj(vec![("x", n(0.0)), ("y", n(0.0)), ("on", Value::Bool(false))]),
        obj(vec![("x", n(5.0)), ("y", n(5.0)), ("on", Value::Bool(true))]),
    ]);
    let off = places_val(ch::place_offsets(Some(&off_places)));
    let round_places = Value::Array(vec![
        obj(vec![("x", n(0.0)), ("y", n(0.0)), ("on", Value::Bool(true))]),
        obj(vec![("x", n(0.0004)), ("y", n(-0.0004)), ("on", Value::Bool(true))]),
    ]);
    let rounding = places_val(ch::place_offsets(Some(&round_places)));
    let places = obj(vec![
        ("none", none),
        ("nullValue", null_value),
        ("empty", empty),
        ("one", one),
        ("two", two),
        ("off", off),
        ("rounding", rounding),
    ]);
    check(&mut bad, "places", &places, "a65ef488979d9c5c");

    // createCheck
    let model = ch::Model { mesh: box_mesh(), box_min: Some([-10.0, -10.0, 0.0]), box_max: Some([10.0, 10.0, 12.0]), places: None };
    let model_places = ch::Model {
        mesh: box_mesh(),
        box_min: Some([-10.0, -10.0, 0.0]),
        box_max: Some([10.0, 10.0, 12.0]),
        places: Some(two_places.clone()),
    };
    let tool_a = htool(6.0, 20.0, Some(holder(20.0, None, &[(10.0, 10.0, 20.0)])));
    let tool_shank = htool(6.0, 10.0, Some(holder(30.0, Some(8.0), &[(10.0, 10.0, 20.0)])));
    let l1 = seg_line([0.0, 0.0, 12.0], [8.0, 8.0, 12.0]);
    let l_zero = seg_line([0.0, 0.0, -10.0], [0.0, 0.0, -10.0]);
    let l_hit = seg_line([-5.0, 0.0, -10.0], [8.0, 8.0, -10.0]);
    let l_origin = seg_line([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    let l_places = seg_line([10.0, 0.0, -10.0], [10.0, 0.0, -10.0]);
    let l_clear_away = seg_line([9.0, 9.0, 0.0], [9.0, 9.0, 0.0]);
    let l_arc = obj(vec![
        ("k", s("arc")),
        ("a", jv::pt3([5.0, 0.0, 12.0])),
        ("b", jv::pt3([0.0, 5.0, 12.0])),
        ("c", jv::pt3([0.0, 0.0, 12.0])),
        ("sw", n(FRAC_PI_2)),
        ("f", n(500.0)),
        ("op", s("o1")),
    ]);
    let l_arc_end = seg_line([0.0, 5.0, 12.0], [0.0, 0.0, 12.0]);
    let l_stock = seg_line([0.0, 0.0, -5.0], [0.0, 0.0, -5.0]);
    let l_stock_clear = seg_line([0.0, 0.0, 5.0], [0.0, 0.0, 5.0]);
    let mut zb = vec![0.0f64; 64];
    zb[3 * 8 + 3] = 18.0;
    let sim_box = ch::StockSim::new(8, 8, -4.0, -4.0, 1.0, zb);

    let clear = run_check(&tool_a, &model, None, &[l1.clone()], None);
    let hit_zero = run_check(&tool_a, &model, None, &[l_zero.clone()], None);
    let hit_path = run_check(&tool_a, &model, None, &[l_hit.clone()], None);
    let shank = run_check(&tool_shank, &model, None, &[l_origin.clone()], None);
    let undercut = run_check(&tool_a, &model, None, &[l_origin.clone()], None);
    let capped = run_check(&tool_a, &model, None, &[l1.clone()], Some(3.0));
    let cap_two = run_check(&tool_a, &model, None, &[l1.clone()], Some(2.0));
    let places_res = run_check(&tool_a, &model_places, None, &[l_places.clone()], None);
    let no_places = run_check(&tool_a, &model, None, &[l_places.clone()], None);
    let clear_away = run_check(&tool_a, &model, None, &[l_clear_away.clone()], None);
    let arc = run_check(&tool_a, &model, None, &[l_arc, l_arc_end], None);
    let stock = run_check(&tool_a, &model, Some(&sim_box), &[l_stock.clone()], None);
    let stock_clear = run_check(&tool_a, &model, Some(&sim_box), &[l_stock_clear.clone()], None);

    let check_grp = obj(vec![
        ("clear", clear.clone()),
        ("hitZero", hit_zero.clone()),
        ("hitPath", hit_path.clone()),
        ("shank", shank.clone()),
        ("undercut", undercut.clone()),
        ("capped", capped.clone()),
        ("capTwo", cap_two.clone()),
        ("places", places_res.clone()),
        ("noPlaces", no_places.clone()),
        ("clearAway", clear_away.clone()),
        ("arc", arc.clone()),
        ("stock", stock.clone()),
        ("stockClear", stock_clear.clone()),
    ]);
    check(&mut bad, "check", &check_grp, "90bd9186a2d52baa");
    let check_all = obj(vec![
        ("clear", clear.clone()),
        ("hitZero", hit_zero.clone()),
        ("hitPath", hit_path.clone()),
        ("shank", shank.clone()),
        ("undercut", undercut.clone()),
        ("capped", capped.clone()),
        ("capTwo", cap_two.clone()),
        ("places", places_res.clone()),
        ("noPlaces", no_places.clone()),
        ("clearAway", clear_away.clone()),
        ("stock", stock.clone()),
        ("stockClear", stock_clear.clone()),
    ]);
    check(&mut bad, "checkAll", &check_all, "ca06bd74492cf2e0");

    // holderWarnings
    let w = |r: &Value| -> Value { jv::strs(&ch::holder_warnings(r)) };
    let never_part = obj(vec![
        ("status", s("hit")),
        ("at", jv::pt3([1.0, 2.0, 3.0])),
        ("depth", n(1.234)),
        ("stickout", n(500.0)),
        ("clears", n(505.5)),
        ("against", s("part")),
        ("undercut", Value::Bool(false)),
    ]);
    let never_stock = obj(vec![
        ("status", s("hit")),
        ("at", jv::pt3([-0.004, 2.005, 3.333])),
        ("depth", n(0.005)),
        ("stickout", n(499.9)),
        ("clears", n(500.1)),
        ("against", s("stock")),
        ("undercut", Value::Bool(true)),
    ]);
    let shank_and_capped = obj(vec![
        ("status", s("shank")),
        ("shank", obj(vec![("at", jv::pt3([1.005, -2.5, 0.004])), ("depth", n(3.14159)), ("from", n(12.0))])),
        ("undercut", Value::Bool(false)),
        ("capped", n(0.45)),
    ]);
    let warnings = obj(vec![
        ("clear", w(&clear)),
        ("hitZero", w(&hit_zero)),
        ("hitPath", w(&hit_path)),
        ("shank", w(&shank)),
        ("undercut", w(&undercut)),
        ("capped", w(&capped)),
        ("stock", w(&stock)),
        ("neverPart", w(&never_part)),
        ("neverStock", w(&never_stock)),
        ("shankAndCapped", w(&shank_and_capped)),
    ]);
    check(&mut bad, "warnings", &warnings, "32a7e98824bad7b5");

    if !bad.is_empty() {
        panic!("mismatches: {}", bad.join("; "));
    }
}

#[test]
fn cam_holder_profile_flip_and_saved_match_the_js_under_node() {
    let mut bad: Vec<String> = Vec::new();

    // profileFromMesh
    let flat = ch::Part::new(vec![-1.0, -1.0, 5.0, 1.0, -1.0, 5.0, 1.0, 1.0, 5.0, -1.0, 1.0, 5.0], vec![0, 1, 2, 0, 2, 3]);
    let profile = obj(vec![
        ("box", try_val(ch::profile_from_mesh(&prism(10.0, 0.0, 10.0), 0.0, 0.0))),
        ("offset", try_val(ch::profile_from_mesh(&prism(10.0, 0.0, 10.0), 1.0, 2.0))),
        ("tall", try_val(ch::profile_from_mesh(&prism(10.0, 0.0, 501.0), 0.0, 0.0))),
        ("wide", try_val(ch::profile_from_mesh(&prism(200.0, 0.0, 10.0), 0.0, 0.0))),
        ("empty", try_val(ch::profile_from_mesh(&ch::Part::new(vec![], vec![]), 0.0, 0.0))),
        ("flat", try_val(ch::profile_from_mesh(&flat, 0.0, 0.0))),
        ("stepped", try_val(ch::profile_from_mesh(&stepped(), 0.0, 0.0))),
        ("two", try_val(ch::profile_from_mesh(&two_mesh(), 0.0, 0.0))),
    ]);
    check(&mut bad, "profile", &profile, "999ab1d3eb97513a");

    let segs0 = Value::Array(vec![seg3(10.0, 12.0, 5.0), seg3(12.0, 8.0, 2.0), seg3(8.0, 8.0, 3.0)]);
    let once = ch::flip_segments(&segs0);
    let twice = ch::flip_segments(&once);
    let flip = obj(vec![("one", once), ("twice", twice), ("none", ch::flip_segments(&Value::Array(vec![])))]);
    check(&mut bad, "flip", &flip, "e660a5f12dd2d8fd");

    // savedHolders, saveHolder, namedHolders
    let many_store =
        MemStore::new(Some(jv::stringify(&Value::Array((0..205).map(|i| holder_of(&format!("H{i}"), 10.0 + i as f64, 10.0)).collect()))));
    let many_saved = ch::saved_holders(Some(&many_store));
    let many_first_last = Value::Array(vec![many_saved[0].clone(), many_saved[199].clone()]);

    let st_empty = MemStore::new(None);
    let valid_raw = jv::stringify(&Value::Array(vec![
        holder_of("A", 30.0, 10.0),
        obj(vec![("bad", n(1.0))]),
        holder_of("", 30.0, 10.0),
        holder_of("B", 40.0, 10.0),
        holder_of("C", 10.0, 20.0),
    ]));
    let st_valid = MemStore::new(Some(valid_raw));
    let st_bad = MemStore::new(Some("{bad".to_string()));
    let st_object = MemStore::new(Some(jv::stringify(&obj(vec![("A", holder_of("A", 30.0, 10.0))]))));
    let st_empty_str = MemStore::new(Some(String::new()));
    let st_too_long = MemStore::new(Some(format!("[{}]", " ".repeat(500_001))));

    let mut save_store1 = MemStore::new(None);
    let save_store2 = MemStore::new(Some(jv::stringify(&Value::Array(vec![holder_of("A", 30.0, 10.0), holder_of("B", 40.0, 10.0)]))));
    let save_store_full =
        MemStore::new(Some(jv::stringify(&Value::Array((0..200).map(|i| holder_of(&format!("H{i}"), 30.0, 10.0)).collect()))));

    let no_store = ch::save_holder(&holder_of("A", 30.0, 10.0), None);
    let no_name = ch::save_holder(&holder_of("", 30.0, 10.0), Some(&save_store1));
    let new_name = ch::save_holder(&holder_of("A", 30.0, 10.0), Some(&save_store1));
    let after: Value = save_store1.raw().and_then(|r| jv::parse(&r)).unwrap_or(Value::Null);
    let replace = ch::save_holder(&holder_of("A", 55.0, 10.0), Some(&save_store1));
    let after_replace: Value = save_store1.raw().and_then(|r| jv::parse(&r)).unwrap_or(Value::Null);
    let add_second = ch::save_holder(&holder_of("C", 25.0, 10.0), Some(&save_store1));
    let after_second: Value = save_store1.raw().and_then(|r| jv::parse(&r)).unwrap_or(Value::Null);
    let full = ch::save_holder(&holder_of("New", 30.0, 10.0), Some(&save_store_full));
    let full_after = n(ch::saved_holders(Some(&save_store_full)).len() as f64);
    let bad_save =
        ch::save_holder(&obj(vec![("name", s("X")), ("stickout", n(10.0)), ("segments", Value::Array(vec![]))]), Some(&save_store1));
    let replace_existing = ch::save_holder(&holder_of("B", 45.0, 10.0), Some(&save_store2));
    let after_existing: Value = save_store2.raw().and_then(|r| jv::parse(&r)).unwrap_or(Value::Null);

    let saves = obj(vec![
        ("noStore", try_bool(no_store)),
        ("noName", try_bool(no_name)),
        ("newName", try_bool(new_name)),
        ("after", after),
        ("replace", try_bool(replace)),
        ("afterReplace", after_replace),
        ("addSecond", try_bool(add_second)),
        ("afterSecond", after_second),
        ("full", try_bool(full)),
        ("fullAfter", full_after),
        ("bad", try_bool(bad_save)),
        ("replaceExisting", try_bool(replace_existing)),
        ("afterExisting", after_existing),
    ]);

    let tool_list = Value::Array(vec![
        obj(vec![("id", s("t1")), ("holder", holder_of("A", 30.0, 10.0))]),
        obj(vec![("id", s("t2")), ("holder", holder_of("B", 40.0, 10.0))]),
        obj(vec![("id", s("t3"))]),
        obj(vec![("id", s("t4")), ("holder", holder_of("A", 99.0, 10.0))]),
        obj(vec![("id", s("t5")), ("holder", holder_of("", 12.0, 10.0))]),
        obj(vec![("id", s("t6")), ("holder", Value::Null)]),
    ]);
    let named_raw = jv::stringify(&Value::Array(vec![holder_of("C", 20.0, 10.0), holder_of("A", 70.0, 10.0), holder_of("D", 15.0, 10.0)]));
    let named_store = MemStore::new(Some(named_raw));
    let tools = jv::arr(Some(&tool_list));
    let name_stickout = |v: Vec<Value>| -> Value {
        Value::Array(
            v.iter()
                .map(|h| {
                    Value::Array(vec![h.get("name").cloned().unwrap_or(Value::Null), h.get("stickout").cloned().unwrap_or(Value::Null)])
                })
                .collect(),
        )
    };
    let named_tools = name_stickout(ch::named_holders(tools, Some(&named_store)));
    let named_no_store = name_stickout(ch::named_holders(tools, None));
    let named_empty = name_stickout(ch::named_holders(&[], Some(&named_store)));

    let holders = obj(vec![
        ("empty", Value::Array(ch::saved_holders(Some(&st_empty)))),
        ("valid", Value::Array(ch::saved_holders(Some(&st_valid)))),
        ("badJson", Value::Array(ch::saved_holders(Some(&st_bad)))),
        ("object", Value::Array(ch::saved_holders(Some(&st_object)))),
        ("emptyString", Value::Array(ch::saved_holders(Some(&st_empty_str)))),
        ("tooLong", Value::Array(ch::saved_holders(Some(&st_too_long)))),
        ("noStore", Value::Array(ch::saved_holders(None))),
        ("many", n(ch::saved_holders(Some(&many_store)).len() as f64)),
        ("manyFirstLast", many_first_last),
        ("save", saves),
        ("namedTools", named_tools),
        ("namedNoStore", named_no_store),
        ("namedEmpty", named_empty),
    ]);
    check(&mut bad, "holders", &holders, "42af305f364885b7");

    if !bad.is_empty() {
        panic!("mismatches: {}", bad.join("; "));
    }
}

//! The Node oracle for the library, storage and solid halves of cam-materials.js, cam-machlib.js and cam-fixtures.js
//! (slice PAR-006): `tests/asm_cam_lib_oracle.mjs` prints the FNV-1a 64 hash of each group compared here.

use cc_part::cam_fixtures as FX;
use cc_part::cam_machlib as ML;
use cc_part::cam_materials as CM;
use cc_part::cam_tools::Storage;
use cc_part::jv;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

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
fn arr(items: Vec<Value>) -> Value {
    Value::Array(items)
}
fn s(x: &str) -> Value {
    Value::String(x.to_string())
}
fn n(x: f64) -> Value {
    jv::num(x)
}
fn obj(pairs: Vec<(&str, Value)>) -> Value {
    jv::obj(pairs)
}
fn res(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => obj(vec![("error", s(&e))]),
    }
}
fn res_list(r: Result<Vec<Value>, String>) -> Value {
    match r {
        Ok(v) => arr(v),
        Err(e) => obj(vec![("error", s(&e))]),
    }
}
fn res_bool(r: Result<bool, String>) -> Value {
    match r {
        Ok(v) => Value::Bool(v),
        Err(e) => obj(vec![("error", s(&e))]),
    }
}

struct Store(RefCell<HashMap<String, String>>);
impl Store {
    fn new() -> Self {
        Store(RefCell::new(HashMap::new()))
    }
    fn with(pairs: &[(&str, &str)]) -> Self {
        let st = Store::new();
        for (k, v) in pairs {
            st.0.borrow_mut().insert((*k).to_string(), (*v).to_string());
        }
        st
    }
    fn raw(&self, k: &str) -> Value {
        match self.0.borrow().get(k) {
            Some(v) => s(v),
            None => Value::Null,
        }
    }
}
impl Storage for Store {
    fn get(&self, key: &str) -> Option<String> {
        self.0.borrow().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> bool {
        self.0.borrow_mut().insert(key.to_string(), value.to_string());
        true
    }
}

fn mesh(m: (Vec<f64>, Vec<u32>)) -> Value {
    obj(vec![("positions", jv::nums(&m.0)), ("indices", Value::Array(m.1.into_iter().map(|i| jv::unum(i as usize)).collect()))])
}

#[test]
fn cam_lib() {
    let mut bad = Vec::new();

    // ---------------------------------------------------------------- cam-materials.js
    let ma = CM::new_material(Some("steel"), "A", &[]);
    let mb = CM::new_material(Some("aluminum"), "B", &[]);
    let mn = CM::new_material(None, "", &[]);
    check(
        &mut bad,
        "matNew",
        &arr(vec![
            mn.clone(),
            CM::new_material(Some("steel"), "", &[]),
            CM::new_material(Some("nope"), "", &[]),
            CM::new_material(Some("steel"), "My Steel", &[]),
            CM::new_material(Some("aluminum"), "  a\u{1}b  ", &["ab".to_string(), "ab 2".to_string()]),
            CM::new_material(Some("steel"), "", &["mfg.cutmat.new_name".to_string()]),
            CM::new_material(Some("aluminum"), &"x".repeat(80), &[]),
        ]),
        "3664a0cf98077057",
    );
    let own = CM::new_material(Some("steel"), "Mine", &[]);
    let mut own = own;
    jv::set(&mut own, "vc", n(150.0));
    jv::set(&mut own, "note", s("rough"));
    let own_bad = {
        let mut o = own.clone();
        jv::set(&mut o, "vc", n(0.0));
        o
    };
    let mat_steel = obj(vec![("material", s("steel"))]);
    check(
        &mut bad,
        "matOf",
        &arr(vec![
            CM::material_of(None),
            CM::material_of(Some(&obj(vec![]))),
            CM::material_of(Some(&mat_steel)),
            CM::material_of(Some(&obj(vec![("material", s("nope"))]))),
            CM::material_of(Some(&obj(vec![("material", s("steel")), ("materialOwn", own.clone())]))),
            CM::material_of(Some(&obj(vec![("materialOwn", obj(vec![("bad", n(1.0))]))]))),
            CM::material_of(Some(&obj(vec![("material", s("aluminum")), ("materialOwn", Value::Null)]))),
            CM::material_of(Some(&obj(vec![("material", s("steel")), ("materialOwn", own_bad)]))),
        ]),
        "f8c4205ae89f7030",
    );
    let ready_steel = CM::material_of(Some(&mat_steel));
    let with = |base: &Value, k: &str, v: Value| {
        let mut o = base.clone();
        if o.is_object() {
            jv::set(&mut o, k, v);
        }
        o
    };
    let note_empty = with(&own, "note", s(""));
    check(
        &mut bad,
        "matOwn",
        &arr(vec![
            Value::Bool(CM::is_own(Some(&own))),
            Value::Bool(CM::is_own(Some(&ready_steel))),
            Value::Bool(CM::is_own(None)),
            Value::Bool(CM::is_own(Some(&obj(vec![("name", s("x"))])))),
            Value::Bool(CM::is_own(Some(&s("steel")))),
            s(&CM::material_label(Some(&own))),
            s(&CM::material_label(Some(&ready_steel))),
            s(&CM::material_label(None)),
            s(&CM::material_label(Some(&CM::material_of(Some(&obj(vec![])))))),
            s(&CM::material_label(Some(&CM::material_of(Some(&obj(vec![("material", s("nope"))])))))),
            Value::Bool(CM::same_material(Some(&own), Some(&own.clone()))),
            Value::Bool(CM::same_material(Some(&own), Some(&with(&own, "name", s("Other"))))),
            Value::Bool(CM::same_material(Some(&own), Some(&with(&own, "base", s("steel"))))),
            Value::Bool(CM::same_material(Some(&own), Some(&with(&own, "vc", n(151.0))))),
            Value::Bool(CM::same_material(Some(&own), Some(&note_empty))),
            Value::Bool(CM::same_material(Some(&note_empty), Some(&note_empty))),
            Value::Bool(CM::same_material(None, Some(&own))),
            Value::Bool(CM::same_material(Some(&own), None)),
            Value::Bool(CM::same_material(Some(&s("a")), Some(&s("a")))),
        ]),
        "9d153a36d0fd45a3",
    );
    let mat_list = vec![ma.clone(), mb.clone(), obj(vec![("bad", n(1.0))]), ready_steel.clone()];
    let mat_text = CM::export_materials(&mat_list, "my table");
    let big: Vec<Value> = (0..205).map(|i| CM::new_material(Some("steel"), &format!("T{i}"), &[])).collect();
    let f = |format: &str, version: Value| obj(vec![("format", s(format)), ("version", version)]);
    check(
        &mut bad,
        "matFile",
        &obj(vec![
            ("text", s(&mat_text)),
            ("read", res(CM::read_materials(&s(&mat_text)))),
            (
                "readObj",
                res(CM::read_materials(&{
                    let mut o = f(CM::CUTMAT_FORMAT, n(1.0));
                    jv::set(&mut o, "materials", arr(vec![ma.clone(), obj(vec![("bad", n(1.0))])]));
                    o
                })),
            ),
            ("badJson", res(CM::read_materials(&s("not json")))),
            ("badFmt", res(CM::read_materials(&obj(vec![("format", s("x"))])))),
            ("newer", res(CM::read_materials(&f(CM::CUTMAT_FORMAT, n(2.0))))),
            ("older", res(CM::read_materials(&f(CM::CUTMAT_FORMAT, n(0.5))))),
            ("noList", res(CM::read_materials(&f(CM::CUTMAT_FORMAT, n(1.0))))),
            (
                "listStr",
                res(CM::read_materials(&{
                    let mut o = f(CM::CUTMAT_FORMAT, n(1.0));
                    jv::set(&mut o, "materials", s("no"));
                    o
                })),
            ),
            ("tooBig", res(CM::read_materials(&s(&"x".repeat(1_000_001))))),
            ("versionStr", res(CM::read_materials(&f(CM::CUTMAT_FORMAT, s("2"))))),
            ("versionStr1", res(CM::read_materials(&f(CM::CUTMAT_FORMAT, s("1"))))),
            (
                "cut",
                res(CM::read_materials(&{
                    let mut o = f(CM::CUTMAT_FORMAT, n(1.0));
                    jv::set(&mut o, "materials", arr(big.clone()));
                    o
                })),
            ),
        ]),
        "2169ff7d05bcf165",
    );
    check(
        &mut bad,
        "matMerge",
        &arr(vec![
            CM::merge_materials(&[ma.clone(), mb.clone()], &[mb.clone(), mn.clone()]),
            CM::merge_materials(&[], &[]),
            CM::merge_materials(&[ma.clone(), ma.clone()], &[with(&ma, "vc", n(1.0))]),
        ]),
        "f4ca49389f4c0bab",
    );
    {
        let st = Store::new();
        let mut log: Vec<Value> = Vec::new();
        log.push(arr(CM::saved_materials(Some(&st))));
        log.push(Value::Bool(CM::save_material(Some(&ma), "", Some(&st))));
        log.push(Value::Bool(CM::save_material(Some(&mb), "", Some(&st))));
        log.push(Value::Bool(CM::save_material(Some(&with(&mb, "name", s("C"))), "B", Some(&st))));
        log.push(arr(CM::saved_materials(Some(&st))));
        log.push(st.raw(CM::CUTMAT_KEY));
        log.push(Value::Bool(CM::save_material(Some(&obj(vec![("bad", n(1.0))])), "", Some(&st))));
        log.push(Value::Bool(CM::save_material(Some(&mn), "Nope", Some(&st))));
        log.push(CM::save_materials(&[mb.clone(), with(&ma, "vc", n(250.0))], Some(&st)));
        log.push(arr(CM::saved_materials(Some(&st))));
        log.push(CM::save_materials(&[mb.clone()], None));
        log.push(Value::Bool(CM::remove_material("A", Some(&st))));
        log.push(Value::Bool(CM::remove_material("Nope", Some(&st))));
        log.push(Value::Bool(CM::remove_material("A", None)));
        log.push(arr(CM::saved_materials(Some(&st))));
        log.push(arr(CM::saved_materials(None)));
        log.push(Value::Bool(CM::save_material(Some(&ma), "", None)));
        log.push(st.raw(CM::CUTMAT_KEY));
        let broken = Store::with(&[(CM::CUTMAT_KEY, "garbage")]);
        log.push(arr(CM::saved_materials(Some(&broken))));
        log.push(Value::Bool(CM::save_material(Some(&ma), "", Some(&broken))));
        log.push(broken.raw(CM::CUTMAT_KEY));
        let none = Store::new();
        log.push(arr(CM::saved_materials(Some(&none))));
        log.push(Value::Bool(CM::remove_material("A", Some(&none))));
        log.push(none.raw(CM::CUTMAT_KEY));
        check(&mut bad, "matStore", &arr(log), "5e6053e8d9e6096d");
    }

    // ---------------------------------------------------------------- cam-machlib.js
    let e0 = ML::examples();
    let lathe_over = obj(vec![("kind", s("lathe")), ("rotary", obj(vec![("a", jv::nums(&[-90.0, 90.0]))]))]);
    let extra_over = obj(vec![("extra", n(1.0)), ("pockets", n(4.0))]);
    check(
        &mut bad,
        "machNew",
        &arr(vec![
            ML::new_machine_def(),
            ML::new_machine_def_over(Some(&obj(vec![("name", s("X"))]))),
            ML::new_machine_def_over(Some(&lathe_over)),
            ML::new_machine_def_over(Some(&extra_over)),
            arr(e0.clone()),
        ]),
        "7baff57afb47ef38",
    );
    let m1 = ML::read_machine_def(Some(&e0[0])).unwrap();
    let m4 = ML::read_machine_def(Some(&e0[2])).unwrap();
    let ml_text = ML::export_machines(&[e0[0].clone(), e0[1].clone()], "shop").unwrap();
    let many: Vec<Value> = (0..201).map(|i| ML::new_machine_def_over(Some(&obj(vec![("name", s(&format!("M{i}")))])))).collect();
    let f = |format: &str, version: Value| obj(vec![("format", s(format)), ("version", version)]);
    let machine_obj = |v: Value| {
        let mut o = f(ML::MACHINE_FORMAT, n(1.0));
        jv::set(&mut o, "machines", v);
        o
    };
    check(
        &mut bad,
        "machFile",
        &obj(vec![
            ("text", s(&ml_text)),
            ("read", res_list(ML::read_machines(&s(&ml_text)))),
            ("readObj", res_list(ML::read_machines(&machine_obj(arr(vec![e0[0].clone()]))))),
            ("badJson", res_list(ML::read_machines(&s("not json")))),
            ("badFmt", res_list(ML::read_machines(&obj(vec![("format", s("x"))])))),
            ("newer", res_list(ML::read_machines(&f(ML::MACHINE_FORMAT, n(2.0))))),
            ("older", res_list(ML::read_machines(&f(ML::MACHINE_FORMAT, n(0.5))))),
            ("noList", res_list(ML::read_machines(&f(ML::MACHINE_FORMAT, n(1.0))))),
            ("tooMany", res_list(ML::read_machines(&machine_obj(arr(many.clone()))))),
            (
                "badOne",
                res_list(ML::read_machines(&machine_obj(arr(vec![obj(vec![
                    ("name", s("x")),
                    ("kind", s("lathe")),
                    ("post", s("nope")),
                ])])))),
            ),
            ("badExport", {
                let r = ML::export_machines(&[obj(vec![("bad", n(1.0))])], "");
                match r {
                    Ok(v) => s(&v),
                    Err(e) => obj(vec![("error", s(&e))]),
                }
            }),
            ("versionStr", res_list(ML::read_machines(&f(ML::MACHINE_FORMAT, s("2"))))),
            ("versionStr1", res_list(ML::read_machines(&f(ML::MACHINE_FORMAT, s("1"))))),
            ("tooBig", res_list(ML::read_machines(&s(&"x".repeat(1_000_001))))),
        ]),
        "13d8fdede459c05b",
    );
    check(
        &mut bad,
        "machMerge",
        &arr(vec![ML::merge_machines(&[m1.clone()], &[m1.clone(), m4.clone()]), ML::merge_machines(&[], &[])]),
        "1369fa057fa7f57b",
    );
    {
        let st = Store::new();
        let mut log: Vec<Value> = Vec::new();
        log.push(arr(ML::saved_machines(Some(&st))));
        log.push(Value::Bool(ML::save_machine(Some(&e0[0]), "", Some(&st)).unwrap()));
        log.push(Value::Bool(ML::save_machine(Some(&e0[1]), "", Some(&st)).unwrap()));
        let renamed = obj(vec![("name", s("M2"))]);
        let mut renamed_def = e0[1].clone();
        for (k, v) in renamed.as_object().unwrap() {
            jv::set(&mut renamed_def, k, v.clone());
        }
        let old_name = e0[1].get("name").and_then(Value::as_str).unwrap_or("").to_string();
        log.push(Value::Bool(ML::save_machine(Some(&renamed_def), &old_name, Some(&st)).unwrap()));
        log.push(arr(ML::saved_machines(Some(&st))));
        log.push(st.raw(ML::MACHINE_KEY));
        log.push(res_bool(ML::save_machine(Some(&obj(vec![("bad", n(1.0))])), "", Some(&st))));
        log.push(Value::Bool(ML::save_machine(Some(&e0[2]), "Nope", Some(&st)).unwrap()));
        let changed = with(&e0[1], "rapid", n(9000.0));
        log.push(ML::save_machines(&[e0[0].clone(), changed], Some(&st)));
        log.push(arr(ML::saved_machines(Some(&st))));
        log.push(ML::save_machines(&[m1.clone()], None));
        log.push(Value::Bool(ML::remove_machine(e0[0].get("name").and_then(Value::as_str).unwrap_or(""), Some(&st))));
        log.push(Value::Bool(ML::remove_machine("Nope", Some(&st))));
        log.push(Value::Bool(ML::remove_machine(e0[0].get("name").and_then(Value::as_str).unwrap_or(""), None)));
        log.push(arr(ML::saved_machines(Some(&st))));
        log.push(arr(ML::saved_machines(None)));
        log.push(st.raw(ML::MACHINE_KEY));
        let broken = Store::with(&[(ML::MACHINE_KEY, "garbage")]);
        log.push(arr(ML::saved_machines(Some(&broken))));
        log.push(Value::Bool(ML::save_machine(Some(&e0[0]), "", Some(&broken)).unwrap()));
        log.push(broken.raw(ML::MACHINE_KEY));
        let none = Store::new();
        log.push(arr(ML::saved_machines(Some(&none))));
        log.push(Value::Bool(ML::remove_machine("M", Some(&none))));
        log.push(none.raw(ML::MACHINE_KEY));
        check(&mut bad, "machStore", &arr(log), "a8fb80eda709c6aa");
    }
    {
        let mk = || {
            obj(vec![
                ("preset", s("fanuc")),
                ("maxRpm", n(12000.0)),
                ("rapid", n(5000.0)),
                ("toolChange", n(15.0)),
                ("kin", s("none")),
                ("rotaryIn", s("table")),
                ("tcp", Value::Bool(true)),
                ("at", jv::nums(&[1.0, 2.0, 3.0])),
                ("extra", s("keep")),
            ])
        };
        let apply = |mut m: Value, def: Option<&Value>| -> Value {
            match ML::apply_machine_def(&mut m, def) {
                Ok(()) => m,
                Err(e) => obj(vec![("error", s(&e))]),
            }
        };
        check(
            &mut bad,
            "machApply",
            &arr(vec![
                apply(mk(), None),
                apply(mk(), Some(&e0[2])),
                apply(mk(), Some(&e0[0])),
                apply(mk(), Some(&obj(vec![("bad", n(1.0))]))),
                apply(obj(vec![("def", ML::read_machine_def(Some(&e0[0])).unwrap())]), Some(&e0[0])),
                apply(mk(), Some(&n(0.0))),
                apply(mk(), Some(&s(""))),
                apply(mk(), Some(&Value::Bool(false))),
            ]),
            "6f7be58ac3f579b2",
        );
        let mac = |def: Value, pairs: Vec<(&str, Value)>| {
            let mut o = obj(vec![("def", def)]);
            for (k, v) in pairs {
                jv::set(&mut o, k, v);
            }
            o
        };
        let ch = |m: Option<&Value>| arr(ML::changed_from_machine(m).into_iter().map(|x| s(&x)).collect());
        check(
            &mut bad,
            "machChanged",
            &arr(vec![
                ch(Some(&mac(
                    m1.clone(),
                    vec![
                        ("post", s("grbl")),
                        ("maxRpm", n(18000.0)),
                        ("rapid", n(8000.0)),
                        ("toolChange", n(0.0)),
                        ("kin", s("none")),
                        ("rotaryIn", s("table")),
                    ],
                ))),
                ch(Some(&mac(
                    m1.clone(),
                    vec![
                        ("post", s("fanuc")),
                        ("maxRpm", n(9000.0)),
                        ("rapid", n(8000.0)),
                        ("toolChange", n(0.0)),
                        ("kin", s("a")),
                        ("rotaryIn", s("head")),
                    ],
                ))),
                ch(Some(&mac(m4.clone(), vec![("post", s("grbl")), ("rapid", n(8000.0)), ("rotaryIn", s("table"))]))),
                ch(Some(&obj(vec![]))),
                ch(Some(&obj(vec![("def", Value::Null)]))),
                ch(None),
                ch(Some(&mac(obj(vec![("post", s("x"))]), vec![]))),
            ]),
            "258b900913658175",
        );
        let at = |v: Value| obj(vec![("at", v)]);
        check(
            &mut bad,
            "machOrigin",
            &arr(vec![
                ML::work_origin_at(Some(&e0[0]), Some(&at(jv::nums(&[1.0, 2.0, 3.0])))),
                ML::work_origin_at(Some(&e0[0]), Some(&at(arr(vec![n(1.0), s("x"), n(3.0)])))),
                ML::work_origin_at(Some(&e0[0]), Some(&at(jv::nums(&[1.0, 2.0])))),
                ML::work_origin_at(Some(&e0[0]), Some(&obj(vec![]))),
                ML::work_origin_at(Some(&e0[0]), None),
                ML::work_origin_at(None, Some(&at(arr(vec![Value::Null, n(0.0), n(3.5)])))),
                ML::work_origin_at(Some(&e0[0]), Some(&at(jv::nums(&[1.0, 2.0, 3.0, 4.0])))),
                ML::work_origin_at(Some(&e0[0]), Some(&at(arr(vec![n(f64::NAN), n(2.0), n(f64::INFINITY)])))),
            ]),
            "64cd2d4877d4b5f7",
        );
    }

    // ---------------------------------------------------------------- cam-fixtures.js
    let fv = FX::new_fixture("vise", "v1", None);
    let fc = FX::new_fixture("clamp", "c1", None);
    let fb = FX::new_fixture("block", "b1", None);
    let fv2 = FX::new_fixture("vise", "v2", Some(&obj(vec![("name", s("Big")), ("jawW", n(200.0)), ("extra", s("x"))])));
    check(
        &mut bad,
        "fixNew",
        &arr(vec![
            fv.clone(),
            fc.clone(),
            fb.clone(),
            fv2.clone(),
            FX::new_fixture("clamp", "c2", Some(&obj(vec![("boltH", n(0.0))]))),
            s(&FX::fixture_name(&fv)),
            s(&FX::fixture_name(&fv2)),
            s(&FX::fixture_name(&fc)),
            s(&FX::fixture_name(&fb)),
        ]),
        "7bcb304babbd6189",
    );
    let set = |base: &Value, k: &str, v: Value| {
        let mut o = base.clone();
        jv::set(&mut o, k, v);
        o
    };
    check(
        &mut bad,
        "fixVise",
        &arr(vec![
            FX::vise_around_stock(&fv, [-50.0, -40.0, 0.0], [50.0, 40.0, 20.0], 5.0),
            FX::vise_around_stock(&fv, [-10.0, -7.0, 2.0], [13.0, 9.0, 8.0], 2.5),
            FX::vise_around_stock(&fv2, [-50.0, -40.0, 0.0], [50.0, 40.0, 20.0], 0.0),
            FX::vise_around_stock(&set(&fv, "base", n(0.0)), [1.0, 1.0, 1.0], [2.0, 3.0, 4.0], 0.5),
        ]),
        "1de9cb9c57be1874",
    );
    check(
        &mut bad,
        "fixSmall",
        &arr(vec![
            n(FX::smallest_width(&fv)),
            n(FX::smallest_width(&fc)),
            n(FX::smallest_width(&fb)),
            n(FX::smallest_width(&FX::new_fixture("clamp", "c3", Some(&obj(vec![("boltH", n(0.0))]))))),
            n(FX::smallest_width(&FX::new_fixture("vise", "v3", Some(&obj(vec![("jawT", n(4.0)), ("jawW", n(300.0))]))))),
        ]),
        "0989733edab8bd5a",
    );
    let fvi = FX::new_fixture(
        "vise",
        "v4",
        Some(&obj(vec![
            ("x", n(10.0)),
            ("y", n(-20.0)),
            ("z", n(5.0)),
            ("turn", n(37.5)),
            ("jawW", n(80.0)),
            ("jawH", n(30.0)),
            ("jawT", n(12.0)),
            ("opening", n(40.0)),
            ("base", n(25.0)),
        ])),
    );
    let fct = FX::new_fixture(
        "clamp",
        "c4",
        Some(&obj(vec![
            ("x", n(-3.0)),
            ("y", n(7.0)),
            ("z", n(1.0)),
            ("turn", n(-90.0)),
            ("l", n(50.0)),
            ("w", n(15.0)),
            ("h", n(9.0)),
            ("boltD", n(8.0)),
            ("boltH", n(14.0)),
        ])),
    );
    let fbd = FX::new_fixture(
        "block",
        "b4",
        Some(&obj(vec![("x", n(2.0)), ("y", n(3.0)), ("z", n(-1.0)), ("turn", n(180.0)), ("l", n(30.0)), ("w", n(20.0)), ("h", n(10.0))])),
    );
    let fv0 = FX::new_fixture(
        "vise",
        "v5",
        Some(&obj(vec![("jawW", n(60.0)), ("jawH", n(20.0)), ("jawT", n(10.0)), ("opening", n(50.0)), ("base", n(0.0))])),
    );
    let obs_plain = |list: Vec<Value>| -> Value {
        arr(list
            .into_iter()
            .map(|o| {
                let mut o = o;
                if let Some(m) = o.get("mesh").cloned() {
                    let positions = m.get("positions").and_then(Value::as_array).cloned().unwrap_or_default();
                    let indices = m.get("indices").and_then(Value::as_array).cloned().unwrap_or_default();
                    jv::set(&mut o, "mesh", obj(vec![("positions", arr(positions)), ("indices", arr(indices))]));
                }
                o
            })
            .collect())
    };
    check(
        &mut bad,
        "fixMesh",
        &obj(vec![
            ("vise", mesh(FX::fixture_mesh(&fvi, [0.0, 0.0, 0.0]))),
            ("viseO", mesh(FX::fixture_mesh(&fvi, [10.0, -5.0, 2.0]))),
            ("clamp", mesh(FX::fixture_mesh(&fct, [0.0, 0.0, 0.0]))),
            ("block", mesh(FX::fixture_mesh(&fbd, [0.0, 0.0, 0.0]))),
            ("noBase", mesh(FX::fixture_mesh(&fv0, [1.0, 1.0, 1.0]))),
            (
                "zero",
                mesh(FX::fixture_mesh(
                    &FX::new_fixture("clamp", "c5", Some(&obj(vec![("boltH", n(0.0)), ("l", n(10.0)), ("w", n(4.0)), ("h", n(3.0))]))),
                    [0.0, 0.0, 0.0],
                )),
            ),
            ("all", mesh(FX::fixtures_mesh(&[fvi.clone(), fct.clone(), fbd.clone()], [2.0, -3.0, 1.0]))),
            ("allEmpty", mesh(FX::fixtures_mesh(&[], [0.0, 0.0, 0.0]))),
            ("allOne", mesh(FX::fixtures_mesh(&[fvi.clone()], [0.0, 0.0, 0.0]))),
            ("obstacles", obs_plain(FX::obstacles(&[fvi.clone(), fct.clone()], [2.0, -3.0, 1.0]))),
            ("obstaclesEmpty", obs_plain(FX::obstacles(&[], [0.0, 0.0, 0.0]))),
            ("obstaclesOne", obs_plain(FX::obstacles(&[fbd.clone()], [0.0, 0.0, 0.0]))),
        ]),
        "051dfb8cfcbefda4",
    );
    check(&mut bad, "fixStart", &arr(FX::starter_fixtures()), "1783dba44fa74934");
    {
        let st = Store::new();
        let mut log: Vec<Value> = Vec::new();
        log.push(arr(FX::saved_fixtures(Some(&st))));
        log.push(arr(FX::library_fixtures(Some(&st))));
        log.push(res_bool(FX::save_fixture(&set(&fvi, "name", s("Vise A")), Some(&st))));
        log.push(res_bool(FX::save_fixture(&set(&fct, "name", s("Clamp A")), Some(&st))));
        log.push(arr(FX::saved_fixtures(Some(&st))));
        log.push(st.raw(FX::FIXTURES_KEY));
        log.push(res_bool(FX::save_fixture(&set(&set(&fvi, "name", s("Vise A")), "jawW", n(99.0)), Some(&st))));
        log.push(arr(FX::saved_fixtures(Some(&st))));
        log.push(res_bool(FX::save_fixture(&set(&fvi, "name", s("")), Some(&st))));
        log.push(res_bool(FX::save_fixture(&set(&set(&fvi, "name", s("Bad")), "kind", s("nope")), Some(&st))));
        log.push(res_bool(FX::save_fixture(&set(&set(&fvi, "name", s("BadId")), "id", s("a b")), Some(&st))));
        log.push(res_bool(FX::save_fixture(&set(&fv, "name", s("  Clean Me  ")), Some(&st))));
        log.push(Value::Bool(FX::delete_fixture("Clamp A", Some(&st))));
        log.push(Value::Bool(FX::delete_fixture("Nope", Some(&st))));
        log.push(arr(FX::saved_fixtures(Some(&st))));
        log.push(arr(FX::library_fixtures(Some(&st))));
        log.push(res_bool(FX::save_fixture(&set(&fvi, "name", s("X")), None)));
        log.push(res_bool(FX::save_fixture(&set(&fvi, "name", s("X")), Some(&st))));
        log.push(Value::Bool(FX::delete_fixture("Nope", None)));
        log.push(Value::Bool(FX::delete_fixture("Vise A", Some(&st))));
        log.push(st.raw(FX::FIXTURES_KEY));
        let broken = Store::with(&[(FX::FIXTURES_KEY, "garbage")]);
        log.push(arr(FX::saved_fixtures(Some(&broken))));
        log.push(res_bool(FX::save_fixture(&set(&fv, "name", s("B")), Some(&broken))));
        log.push(broken.raw(FX::FIXTURES_KEY));
        let junk = Store::with(&[(
            FX::FIXTURES_KEY,
            &jv::stringify(&Value::Array(vec![
                obj(vec![("bad", n(1.0))]),
                Value::Null,
                set(&fv, "name", s("")),
                set(&fv, "name", s("Ok")),
                n(5.0),
            ])),
        )]);
        log.push(arr(FX::saved_fixtures(Some(&junk))));
        let many_saved: Vec<Value> = (0..205).map(|i| set(&fv, "name", s(&format!("S{i}")))).collect();
        let many = Store::with(&[(FX::FIXTURES_KEY, &jv::stringify(&Value::Array(many_saved)))]);
        log.push(jv::unum(FX::saved_fixtures(Some(&many)).len()));
        log.push(res_bool(FX::save_fixture(&set(&fv, "name", s("New")), Some(&many))));
        let big_raw = Store::with(&[(
            FX::FIXTURES_KEY,
            &jv::stringify(&Value::Array(vec![set(&set(&fv, "name", s(&"x".repeat(60))), "note", s(&"y".repeat(600)))])),
        )]);
        log.push(jv::unum(FX::saved_fixtures(Some(&big_raw)).len()));
        check(&mut bad, "fixStore", &arr(log), "6d2c2512a00d8443");
    }

    assert!(bad.is_empty(), "oracle mismatches: {bad:#?}");
}

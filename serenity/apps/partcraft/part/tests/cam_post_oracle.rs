//! Node-oracle checks for the cam-kin.js solver, cam-cycle.js and the cam-postdef.js runner (slice PAR-004).
//! The hashes come from `tests/asm_cam_post_oracle.mjs` run over the frozen 0.16.0 JS under Node.
use cc_part::cam_cycle as CYC;
use cc_part::cam_kin as KIN;
use cc_part::cam_postdef as P;
use cc_part::jv;
use serde_json::{Value, json};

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
fn s(x: &str) -> Value {
    Value::String(x.to_string())
}
fn n(x: f64) -> Value {
    jv::num(x)
}
fn obj(pairs: Vec<(&str, Value)>) -> Value {
    jv::obj(pairs)
}
fn mat(m: [[f64; 3]; 3]) -> Value {
    Value::Array(m.iter().map(|r| jv::nums(r)).collect())
}
fn arr3(v: &Value) -> [f64; 3] {
    let a = jv::arr(Some(v));
    let g = |i: usize| a.get(i).and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
    [g(0), g(1), g(2)]
}
fn try_kin(r: Result<Value, KIN::KinError>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => obj(vec![("error", s(e.code))]),
    }
}
fn try_post(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => obj(vec![("error", s(&e))]),
    }
}

fn fixture() -> Value {
    jv::parse(include_str!("fixtures/cam_post_fixture.json")).expect("fixture json")
}

#[test]
fn kin_solver_oracle() {
    let mut bad = Vec::new();
    let machines = vec![
        obj(vec![("kin", s("none"))]),
        obj(vec![("kin", s("a")), ("rotaryIn", s("head"))]),
        obj(vec![("kin", s("a")), ("rotaryIn", s("table")), ("pivot", jv::nums(&[0.0, 0.0, 100.0]))]),
        obj(vec![("kin", s("b")), ("rotaryIn", s("head"))]),
        obj(vec![("kin", s("ac")), ("rotaryIn", s("head")), ("tcp", Value::Bool(true)), ("tiltMax", n(90.0))]),
        obj(vec![("kin", s("ac")), ("rotaryIn", s("table")), ("pivot", jv::nums(&[10.0, 20.0, 30.0]))]),
        obj(vec![("kin", s("bc")), ("rotaryIn", s("head")), ("tcp", Value::Bool(true))]),
    ];
    let vecs: Vec<[f64; 3]> = vec![
        [0.0, 0.0, 1.0],
        [0.0, -0.5, 0.8660254037844387],
        [0.5, 0.0, 0.8660254037844387],
        [0.1, 0.2, 0.97],
        [0.0, 0.0, -1.0],
        [0.6, 0.8, 0.0],
    ];
    let prevs: Vec<Option<Value>> = vec![
        None,
        Some(obj(vec![("a", n(150.0)), ("c", n(-170.0))])),
        Some(obj(vec![("a", n(30.0)), ("b", n(10.0)), ("c", n(20.0))])),
        Some(obj(vec![("c", n(400.0))])),
    ];
    let angs = vec![
        obj(vec![]),
        obj(vec![("a", n(30.0))]),
        obj(vec![("b", n(-45.0)), ("c", n(120.0))]),
        obj(vec![("a", n(12.5)), ("c", n(90.0))]),
        obj(vec![("a", n(0.0)), ("b", n(0.0)), ("c", n(0.0))]),
        obj(vec![("a", n(100.0)), ("c", n(-30.0))]),
    ];
    let mut kin = Vec::new();
    for m in &machines {
        let mut sol = Vec::new();
        for v in &vecs {
            for prev in &prevs {
                sol.push(try_kin(KIN::solve_angles(m, *v, prev.as_ref())));
            }
        }
        let mut heads = Vec::new();
        let mut vecs_of = Vec::new();
        let mut outs = Vec::new();
        let mut keeps = Vec::new();
        for a in &angs {
            heads.push(mat(KIN::head_matrix(m, a)));
            vecs_of.push(jv::nums(&KIN::vector_of(m, a)));
            match KIN::output_transform(m, a) {
                Ok((mm, d)) => {
                    outs.push(obj(vec![("M", mat(mm)), ("d", jv::nums(&d))]));
                    keeps.push(Value::Bool(KIN::keeps_z(mm)));
                }
                Err(e) => {
                    outs.push(obj(vec![("error", s(e.code))]));
                    keeps.push(Value::Null);
                }
            }
        }
        kin.push(obj(vec![
            ("m", m.clone()),
            ("sol", Value::Array(sol)),
            ("heads", Value::Array(heads)),
            ("vecsOf", Value::Array(vecs_of)),
            ("outs", Value::Array(outs)),
            ("keeps", Value::Array(keeps)),
        ]));
    }
    let err_data = obj(vec![("axis", s("A")), ("plane", s("YZ")), ("tilt", n(123.4567)), ("max", n(90.0))]);
    let mut errs = vec![];
    for code in ["no_rotary", "plane", "tilt", "head_needs_tcp"] {
        let e = KIN::KinError { code, data: err_data.clone() };
        errs.push(s(&KIN::kin_message(&e)));
    }
    errs.push(s("plain"));
    let out = obj(vec![("machines", Value::Array(kin)), ("idle", Value::Bool(KIN::keeps_z(KIN::IDENTITY))), ("errs", Value::Array(errs))]);
    check(&mut bad, "kin", &out, "942d203836c4d22b");
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn cycle_oracle() {
    let mut bad = Vec::new();
    let cyc_cases = vec![
        json!({"kind":"drill","init":2.0,"f":200.0,"dwell":0.0,"holes":[{"at":[1.0,2.0],"r":1.0,"z":-5.0,"q":0.0,"ret":"r"}]}),
        json!({"kind":"peck","init":2.0,"f":150.0,"dwell":0.25,"reduce":0.0,"qmin":1.0,
               "holes":[{"at":[1.0,2.0],"r":1.0,"z":-6.0,"q":3.0,"ret":"init"},{"at":[3.0,4.0],"r":1.5,"z":-2.0,"q":1.0,"ret":"r"}]}),
        json!({"kind":"chipbreak","init":1.0,"f":100.0,"dwell":0.0,"reduce":0.5,"qmin":1.0,
               "holes":[{"at":[0.0,0.0],"r":0.5,"z":-8.0,"q":4.0,"ret":"r"}]}),
    ];
    let peck = vec![
        jv::nums(&CYC::peck_steps(3.0, 0.0, 1.0, 10.0, 100_000)),
        jv::nums(&CYC::peck_steps(3.0, 0.5, 1.0, 10.0, 100_000)),
        jv::nums(&CYC::peck_steps(3.0, 0.5, 2.0, 10.0, 3)),
        jv::nums(&CYC::peck_steps(1.0, 0.0, 1.0, 0.0, 100_000)),
    ];
    let exp: Vec<Value> = cyc_cases.iter().map(|m| Value::Array(CYC::expand_cycle(m))).collect();
    let out = obj(vec![("peck", Value::Array(peck)), ("backoff", n(CYC::PECK_BACKOFF)), ("exp", Value::Array(exp))]);
    check(&mut bad, "cycle", &out, "b02c6fea3f218095");
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn post_runner_oracle() {
    let fx = fixture();
    let posts = fx.get("posts").expect("posts");
    let progs = fx.get("programs").expect("programs");
    let def = |id: &str| P::parse_post(jv::s(posts, id)).expect("post parses");
    let prog = |id: &str| progs.get(id).expect("program").clone();
    let render = |post: &str, program: &str, opts: Option<Value>| -> Value {
        let d = P::parse_post(jv::s(posts, post));
        match d {
            Ok(d) => try_post(P::render_post(&d, &prog(program), opts.as_ref())),
            Err(e) => obj(vec![("error", s(&e.message))]),
        }
    };
    let mut bad = Vec::new();
    check(&mut bad, "mill", &render("mill", "mill", Some(obj(vec![("note", s("Shop note (v2)"))]))), "e7fecaeb750d2183");
    check(&mut bad, "lathe", &render("lathe", "lathe", Some(obj(vec![]))), "d468152de7d5c09c");
    check(&mut bad, "multi", &render("multi", "multi", Some(obj(vec![]))), "fabfe68368c9c1dc");
    check(&mut bad, "table", &render("multi", "table", Some(obj(vec![]))), "36d834e0825e225d");
    check(&mut bad, "probe", &render("probe", "probe", Some(obj(vec![]))), "32f411f05e49b689");
    check(&mut bad, "semi", &render("semi", "semi", Some(obj(vec![("note", s("copy 2"))]))), "9a1d21d0a24b4ec2");
    let errs = obj(vec![
        ("millOverLathe", render("mill", "mill_over_lathe", Some(obj(vec![])))),
        ("latheOverMill", render("lathe", "lathe_over_mill", Some(obj(vec![])))),
        ("probeInMill", render("mill", "probe", Some(obj(vec![])))),
        ("tableInMulti", render("multi", "table", Some(obj(vec![])))),
    ]);
    check(&mut bad, "errs", &errs, "5ca056d541762b01");
    check(&mut bad, "bare", &render("bare", "simple", Some(obj(vec![]))), "0f8423d93f8ee082");
    // the parsed posts really are posts and render the simple program
    let r = render("mill", "simple", None);
    let text = r.get("text").and_then(Value::as_str).unwrap_or("");
    assert!(text.starts_with("%\nN0 O3 (Part)\n"), "mill output: {text}");
    assert!(text.contains("N40 T1\n"), "mill output: {text}");
    for id in ["mill", "lathe", "multi", "probe", "semi", "bare"] {
        let d = def(id);
        assert!(!jv::s(&d, "id").is_empty() && !jv::s(&d, "name").is_empty(), "{id}");
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

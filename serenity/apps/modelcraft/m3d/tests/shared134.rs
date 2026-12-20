//! Oracle from node with app/undo-report.js, scale-factors.js, lumber-sizes.js, pinned-sizes.js and workspaces.js at
//! modelcraft-v0.14.0: undo reporter sequences (with posts and stack), parseFactor/parseFactors/shrinkFactor, LUMBER /
//! lumberFor, pins (of/toggle/clean/lines), the workspace registry (constants, register, list, cmd, errors) and stored
//! defaults.
use std::cell::RefCell;
use std::rc::Rc;

use cc_m3d::lumber_sizes as L;
use cc_m3d::pinned_sizes as P;
use cc_m3d::scale_factors as S;
use cc_m3d::undo_report::UndoReporter;
use cc_m3d::vec::M4;
use cc_m3d::workspaces as W;
use serde_json::{Value, json};

const ORACLE: &str = r#"{cleanPins=[[s:x,s:y],null,null,null,null,[s:x,s:z]],lumber=[{name=s:1x2,nt=n:1.00000000000000000e0,nw=n:2.00000000000000000e0,t=n:1.90499999999999975e-2,w=n:3.80999999999999950e-2},{name=s:1x3,nt=n:1.00000000000000000e0,nw=n:3.00000000000000000e0,t=n:1.90499999999999975e-2,w=n:6.35000000000000009e-2},{name=s:1x4,nt=n:1.00000000000000000e0,nw=n:4.00000000000000000e0,t=n:1.90499999999999975e-2,w=n:8.88999999999999929e-2},{name=s:1x6,nt=n:1.00000000000000000e0,nw=n:6.00000000000000000e0,t=n:1.90499999999999975e-2,w=n:1.39699999999999991e-1},{name=s:1x8,nt=n:1.00000000000000000e0,nw=n:8.00000000000000000e0,t=n:1.90499999999999975e-2,w=n:1.84149999999999980e-1},{name=s:1x10,nt=n:1.00000000000000000e0,nw=n:1.00000000000000000e1,t=n:1.90499999999999975e-2,w=n:2.34949999999999992e-1},{name=s:1x12,nt=n:1.00000000000000000e0,nw=n:1.20000000000000000e1,t=n:1.90499999999999975e-2,w=n:2.85750000000000004e-1},{name=s:2x2,nt=n:2.00000000000000000e0,nw=n:2.00000000000000000e0,t=n:3.80999999999999950e-2,w=n:3.80999999999999950e-2},{name=s:2x3,nt=n:2.00000000000000000e0,nw=n:3.00000000000000000e0,t=n:3.80999999999999950e-2,w=n:6.35000000000000009e-2},{name=s:2x4,nt=n:2.00000000000000000e0,nw=n:4.00000000000000000e0,t=n:3.80999999999999950e-2,w=n:8.88999999999999929e-2},{name=s:2x6,nt=n:2.00000000000000000e0,nw=n:6.00000000000000000e0,t=n:3.80999999999999950e-2,w=n:1.39699999999999991e-1},{name=s:2x8,nt=n:2.00000000000000000e0,nw=n:8.00000000000000000e0,t=n:3.80999999999999950e-2,w=n:1.84149999999999980e-1},{name=s:2x10,nt=n:2.00000000000000000e0,nw=n:1.00000000000000000e1,t=n:3.80999999999999950e-2,w=n:2.34949999999999992e-1},{name=s:2x12,nt=n:2.00000000000000000e0,nw=n:1.20000000000000000e1,t=n:3.80999999999999950e-2,w=n:2.85750000000000004e-1},{name=s:4x4,nt=n:4.00000000000000000e0,nw=n:4.00000000000000000e0,t=n:8.88999999999999929e-2,w=n:8.88999999999999929e-2},{name=s:4x6,nt=n:4.00000000000000000e0,nw=n:6.00000000000000000e0,t=n:8.88999999999999929e-2,w=n:1.39699999999999991e-1},{name=s:6x6,nt=n:6.00000000000000000e0,nw=n:6.00000000000000000e0,t=n:1.39699999999999991e-1,w=n:1.39699999999999991e-1}],lumberFor=[s:1x4,s:1x4,s:2x8,s:2x8,s:1x4,null,s:6x6],lumberTol=n:7.93749999999999968e-4,parseFactor=[[s:1.015,n:1.01499999999999990e0],[s:101.5%,n:1.01499999999999990e0],[s:+1.5%,n:1.01499999999999990e0],[s:-2%,n:9.79999999999999982e-1],[s: 1,015 ,n:1.01499999999999990e0],[s:1,5,n:1.50000000000000000e0],[s:,null],[s:abc,null],[s:0,null],[s:-0.5,null],[s:0.5x,null],[s:1e2,n:1.00000000000000000e2],[s:2e-1,n:2.00000000000000011e-1],[s:.5,n:5.00000000000000000e-1],[s:5.,null],[s:+0%,n:1.00000000000000000e0],[s:-100%,null],[s:1.015%,n:1.01499999999999993e-2],[s:+101%,n:2.00999999999999979e0],[s:1,015.5%,null],[s: 1.015 ,n:1.01499999999999990e0],[s:1.015%%,null]],parseFactors=[[s:1.015,[n:1.01499999999999990e0,n:1.01499999999999990e0,n:1.01499999999999990e0]],[s:1.015; 1.02; 1.03,[n:1.01499999999999990e0,n:1.02000000000000002e0,n:1.03000000000000003e0]],[s:1,015; 1,02,null],[s:1.015,1.02,1.03,[n:1.01499999999999990e0,n:1.02000000000000002e0,n:1.03000000000000003e0]],[s:1.015,2.0,null],[s:1;2,null],[s:1;2;3;4,null],[s:,null],[s:abc;1;1,null],[s:1,015,[n:1.01499999999999990e0,n:1.01499999999999990e0,n:1.01499999999999990e0]],[s:1, 2, 3,[n:1.00000000000000000e0,n:2.00000000000000000e0,n:3.00000000000000000e0]],[s:1,02; x; 1,null]],pinAxes=[s:x,s:y,s:z],pinLines=[[{a=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:3.00000000000000000e0],axis=s:x,b=[n:1.00000000000000000e0,n:0.00000000000000000e0,n:3.00000000000000000e0],out=[n:0.00000000000000000e0,n:-7.07106781186547462e-1,n:7.07106781186547462e-1],value=n:1.00000000000000000e0},{a=[n:0.00000000000000000e0,n:2.00000000000000000e0,n:0.00000000000000000e0],axis=s:z,b=[n:0.00000000000000000e0,n:2.00000000000000000e0,n:3.00000000000000000e0],out=[n:-7.07106781186547462e-1,n:7.07106781186547462e-1,n:0.00000000000000000e0],value=n:3.00000000000000000e0}],[{a=[n:7.00000000000000000e0,n:6.00000000000000000e0,n:7.00000000000000000e0],axis=s:y,b=[n:7.00000000000000000e0,n:1.20000000000000000e1,n:7.00000000000000000e0],out=[n:4.47213595499957928e-1,n:0.00000000000000000e0,n:-8.94427190999915855e-1],value=n:6.00000000000000000e0}],[{a=[n:1.50000000000000000e1,n:2.60000000000000000e1,n:4.90000000000000000e1],axis=s:x,b=[n:1.70000000000000000e1,n:2.60000000000000000e1,n:4.90000000000000000e1],out=[n:0.00000000000000000e0,n:-5.99999999999999978e-1,n:8.00000000000000044e-1],value=n:2.00000000000000000e0},{a=[n:1.70000000000000000e1,n:2.60000000000000000e1,n:3.70000000000000000e1],axis=s:y,b=[n:1.70000000000000000e1,n:3.20000000000000000e1,n:3.70000000000000000e1],out=[n:4.47213595499957928e-1,n:0.00000000000000000e0,n:-8.94427190999915855e-1],value=n:6.00000000000000000e0},{a=[n:1.50000000000000000e1,n:3.20000000000000000e1,n:3.70000000000000000e1],axis=s:z,b=[n:1.50000000000000000e1,n:3.20000000000000000e1,n:4.90000000000000000e1],out=[n:-5.54700196225229036e-1,n:8.32050294337843610e-1,n:0.00000000000000000e0],value=n:1.20000000000000000e1}],[],[]],pinsOf=[[s:x,s:z],[s:y],[],[],[],[s:z]],shrink=[n:1.00000000000000000e0,n:1.02000000000000002e0,n:1.02040816326530615e0,null,null,n:1.00502512562814061e0,n:1.10000000000000009e0,n:1.02000000000000002e0,n:1.00000000000000000e0],shrinkModes=[s:add,s:exact],toggle=[true,[s:x,s:z],false,[s:z],false,[s:z],true,[s:y],false,null],undo={posts=[[s:edit.done,{depth=n:1.00000000000000000e0,kind=s:do,label=s:A,step=s:s1}],[s:edit.done,{depth=n:2.00000000000000000e0,kind=s:do,label=s:lbl,step=s:s2}],[s:edit.done,{depth=n:3.00000000000000000e0,kind=s:undo,label=s:,step=s:?3}],[s:edit.done,{depth=n:4.00000000000000000e0,kind=s:do,label=s:D,step=s:s4}],[s:edit.done,{depth=n:3.00000000000000000e0,kind=s:undo,label=s:,step=s:?3}],[s:edit.done,{depth=n:3.00000000000000000e0,kind=s:redo,label=s:,step=s:?3}]],res=[s:s1,s:s2,{depth=n:2.00000000000000000e0,label=s:lbl,step=s:s2},{depth=n:3.00000000000000000e0,label=s:lbl,step=s:},{ok=false,why=s:moved},{depth=n:3.00000000000000000e0,label=s:lbl,step=s:?3},s:s4,{ok=false,why=s:moved},{ok=false,why=s:moved},{ok=true},{depth=n:3.00000000000000000e0,label=s:lbl,step=s:?3},null],stack=[s:a,s:b,s:c]},undoFail={posts=[[s:edit.done,{depth=n:1.00000000000000000e0,kind=s:do,label=s:X,step=s:s1}]],run={ok=false,why=s:failed}},ws={after={cmd1=s:mesh,cmd2=s:zzz,cmd3=null,curve={builtin=false,groups=[],icon=s:grid,id=s:curve,labelKey=s:app.ws.curve},getNope=null,list=[s:model,s:mesh,s:curve,s:zzz],mesh={blurbKey=s:app.ws.mesh.blurb,builtin=false,groups=[{items=[{cmd=s:mesh-subdivide,icon=s:scissors,labelKey=s:app.l.subdiv,titleKey=s:app.t.subdiv},{cmd=s:mesh-extrude,icon=s:arrow,labelKey=s:app.l.extrude,titleKey=s:app.t.extrude}],labelKey=s:app.g.mesh}],icon=s:grid,id=s:mesh,labelKey=s:app.ws.mesh},zzz={builtin=false,groups=[{items=[{cmd=s:zzz-one,icon=s:x,labelKey=s:app.l.z,titleKey=s:app.t.z}],labelKey=s:app.g.z}],icon=s:star,id=s:zzz,labelKey=s:app.ws.zzz}},before={cmd=null,list=[s:model],mesh=null,model={builtin=true,groups=[],icon=s:box,id=s:model,labelKey=s:app.ws.model}},curve={builtin=false,groups=[],icon=s:grid,id=s:curve,labelKey=s:app.ws.curve},custom={builtin=false,groups=[{items=[{cmd=s:zzz-one,icon=s:x,labelKey=s:app.l.z,titleKey=s:app.t.z}],labelKey=s:app.g.z}],icon=s:star,id=s:zzz,labelKey=s:app.ws.zzz},mesh={blurbKey=s:app.ws.mesh.blurb,builtin=false,groups=[{items=[{cmd=s:mesh-subdivide,icon=s:scissors,labelKey=s:app.l.subdiv,titleKey=s:app.t.subdiv},{cmd=s:mesh-extrude,icon=s:arrow,labelKey=s:app.l.extrude,titleKey=s:app.t.extrude}],labelKey=s:app.g.mesh}],icon=s:grid,id=s:mesh,labelKey=s:app.ws.mesh}},wsConstants={MODEL={builtin=true,groups=[],icon=s:box,id=s:model,labelKey=s:app.ws.model},MODEL_GROUPS=[s:Draw,s:Modify,s:Organize],ORDER=[s:model,s:mesh,s:curve,s:uv,s:sculpt,s:shading,s:animate,s:render]},wsErrs=[s:registerWorkspace: no definition,s:registerWorkspace: no definition,s:registerWorkspace: id "M" must be 2–24 lower-case letters or digits,s:registerWorkspace: id "a" must be 2–24 lower-case letters or digits,s:registerWorkspace: "mesh" is already registered,s:registerWorkspace: ok1: labelKey,s:ok,s:registerWorkspace: ok2b: icon,s:registerWorkspace: ok3: enter must be a function,s:registerWorkspace: ok4: at most 6 groups,s:registerWorkspace: ok5: a group needs a labelKey and at most 32 items,s:registerWorkspace: ok6: a group needs a labelKey and at most 32 items,s:registerWorkspace: ok7: command "other-cmd" must be named ok7-<name>,s:registerWorkspace: ok8: command "ok8-" must be named ok8-<name>,s:registerWorkspace: ok9: command "mesh-subdivide" must be named ok9-<name>,s:registerWorkspace: ok10: ok10-a needs an icon, a labelKey and a titleKey,s:registerWorkspace: ok11: ok11-a needs an icon, a labelKey and a titleKey,s:registerWorkspace: ok12: command "ok12-a" is already used,s:registerWorkspace: ok13: command "5" must be named ok13-<name>,s:ok],wsStoredIcon={builtin=false,groups=[],icon=s:grid,id=s:ok14,labelKey=s:app.ws.ok14}}"#;

fn norm_num(x: f64) -> String {
    let s = format!("{x:.17e}");
    let (m, e) = s.split_once('e').unwrap();
    let n: i32 = e.parse().unwrap();
    format!("{m}e{n}")
}
fn canon(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Number(n) => format!("n:{}", norm_num(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => format!("s:{s}"),
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{k}={}", canon(&o[*k]))).collect::<Vec<_>>().join(","))
        }
    }
}
fn js(v: Option<Value>) -> Value {
    v.unwrap_or(Value::Null)
}
fn ids(ws: &[Value]) -> Vec<Value> {
    ws.iter().map(|w| w.get("id").cloned().unwrap_or(Value::Null)).collect()
}

fn summary() -> Value {
    // ---- undo-report
    let stack = Rc::new(RefCell::new(vec!["a".to_string()]));
    let posts = Rc::new(RefCell::new(Vec::<Value>::new()));
    let mut rep = {
        let (st1, po1, st2) = (stack.clone(), posts.clone(), stack.clone());
        UndoReporter::new(
            Box::new(move || st1.borrow().len()),
            Box::new(move |t: &str, d: Value| po1.borrow_mut().push(json!([t, d]))),
            Box::new(move || {
                st2.borrow_mut().pop();
            }),
            Box::new(|| "lbl".to_string()),
        )
    };
    let mut res: Vec<Value> = Vec::new();
    res.push(json!(rep.step_done("A")));
    stack.borrow_mut().push("b".to_string());
    res.push(json!(rep.step_done("")));
    res.push(js(rep.on_message("undo.probe", Some(&json!({})))));
    stack.borrow_mut().push("c".to_string());
    res.push(js(rep.on_message("undo.probe", Some(&json!({})))));
    res.push(js(rep.on_message("undo.run", Some(&json!({"step": "s2"})))));
    rep.undone();
    res.push(js(rep.on_message("undo.probe", Some(&json!({})))));
    stack.borrow_mut().push("d".to_string());
    res.push(json!(rep.step_done("D")));
    res.push(js(rep.on_message("undo.run", Some(&json!({"step": "sZZ"})))));
    res.push(js(rep.on_message("undo.run", Some(&json!({"step": "s999999"})))));
    res.push(js(rep.on_message("undo.run", Some(&json!({})))));
    res.push(js(rep.on_message("undo.probe", Some(&json!({})))));
    rep.redone();
    res.push(js(rep.on_message("nope", Some(&json!({})))));
    let undo = json!({
        "res": res,
        "posts": posts.borrow().clone(),
        "stack": stack.borrow().iter().map(|s| json!(s)).collect::<Vec<_>>(),
    });
    // failing undo
    let stack2 = Rc::new(RefCell::new(vec!["x".to_string()]));
    let posts2 = Rc::new(RefCell::new(Vec::<Value>::new()));
    let mut rep2 = {
        let (st1, po1) = (stack2.clone(), posts2.clone());
        UndoReporter::new(
            Box::new(move || st1.borrow().len()),
            Box::new(move |t: &str, d: Value| po1.borrow_mut().push(json!([t, d]))),
            Box::new(|| {}),
            Box::new(|| String::new()),
        )
    };
    rep2.step_done("X");
    let undo_fail = json!({"run": rep2.on_message("undo.run", Some(&json!({"step": "s1"}))), "posts": posts2.borrow().clone()});

    // ---- scale factors
    let shrink_modes = json!(S::SHRINK_MODES);
    let pf = [
        "1.015", "101.5%", "+1.5%", "-2%", " 1,015 ", "1,5", "", "abc", "0", "-0.5", "0.5x", "1e2", "2e-1", ".5", "5.", "+0%", "-100%",
        "1.015%", "+101%", "1,015.5%", " 1.015 ", "1.015%%",
    ];
    let parse_factor: Vec<Value> = pf.iter().map(|t| json!([t, S::parse_factor(t)])).collect();
    let pfs = [
        "1.015",
        "1.015; 1.02; 1.03",
        "1,015; 1,02",
        "1.015,1.02,1.03",
        "1.015,2.0",
        "1;2",
        "1;2;3;4",
        "",
        "abc;1;1",
        "1,015",
        "1, 2, 3",
        "1,02; x; 1",
    ];
    let parse_factors: Vec<Value> = pfs.iter().map(|t| json!([t, S::parse_factors(t)])).collect();
    let shrink = json!([
        S::shrink_factor(0.0, "add"),
        S::shrink_factor(2.0, "add"),
        S::shrink_factor(2.0, "exact"),
        S::shrink_factor(50.0, "add"),
        S::shrink_factor(-1.0, "add"),
        S::shrink_factor(0.5, "exact"),
        S::shrink_factor(10.0, "other"),
        S::shrink_factor(2.0, "add"),
        S::shrink_factor(0.0, "add")
    ]);

    // ---- lumber
    let inch = 0.0254_f64;
    let lumber: Vec<Value> = L::lumber().iter().map(|l| json!({"name": l.name, "nt": l.nt, "nw": l.nw, "t": l.t, "w": l.w})).collect();
    let lumber_tol = L::LUMBER_TOL;
    let lf = [
        L::lumber_for(0.75 * inch, 3.5 * inch, L::LUMBER_TOL).map(|l| l.name),
        L::lumber_for(0.75 * inch + 0.0005, 3.5 * inch, L::LUMBER_TOL).map(|l| l.name),
        L::lumber_for(1.5 * inch, 7.25 * inch, L::LUMBER_TOL).map(|l| l.name),
        L::lumber_for(1.5 * inch, 7.25 * inch + 0.0001, L::LUMBER_TOL).map(|l| l.name),
        L::lumber_for(0.75 * inch, 3.5 * inch, 0.001).map(|l| l.name),
        L::lumber_for(0.5, 0.5, L::LUMBER_TOL).map(|l| l.name),
        L::lumber_for(5.5 * inch, 5.5 * inch, L::LUMBER_TOL).map(|l| l.name),
    ];
    let lumber_for: Vec<Value> = lf.iter().map(|x| json!(x)).collect();

    // ---- pinned sizes
    let pin_axes = json!(P::PIN_AXES);
    let pins_of = json!([
        P::pins_of(Some(&json!({"pins": ["z", "x", "x"]}))),
        P::pins_of(Some(&json!({"pins": ["w", "y"]}))),
        P::pins_of(Some(&json!({}))),
        P::pins_of(None),
        P::pins_of(Some(&json!({"pins": "x"}))),
        P::pins_of(Some(&json!({"pins": ["z"]}))),
    ]);
    let mut a = json!({"pins": ["x"]});
    let r1 = P::toggle_pin(&mut a, "z");
    let p1 = js(a.get("pins").cloned());
    let r2 = P::toggle_pin(&mut a, "x");
    let p2 = js(a.get("pins").cloned());
    let r3 = P::toggle_pin(&mut a, "q");
    let p3 = js(a.get("pins").cloned());
    let mut b = json!({});
    let r4 = P::toggle_pin(&mut b, "y");
    let p4 = js(b.get("pins").cloned());
    let r5 = P::toggle_pin(&mut b, "y");
    let p5 = js(b.get("pins").cloned());
    let toggle = json!([r1, p1, r2, p2, r3, p3, r4, p4, r5, p5]);
    let clean_pins = json!([
        P::clean_pins(Some(&json!(["y", "x", "y"]))),
        P::clean_pins(Some(&json!([]))),
        P::clean_pins(Some(&json!(["a"]))),
        P::clean_pins(Some(&json!("x"))),
        P::clean_pins(None),
        P::clean_pins(Some(&json!(["z", 1, "a", "x"])))
    ]);
    let bb = json!({"min": [0, 0, 0], "max": [1, 2, 3]});
    let i_m = json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
    let m_m = json!([2, 0, 0, 0, 0, 3, 0, 0, 0, 0, 4, 0, 5, 6, 7, 1]);
    let ctx_m: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 30.0, 1.0];
    let pin_lines = json!([
        P::pin_lines(&json!({"pins": ["x", "z"], "m": i_m}), Some(&bb), None),
        P::pin_lines(&json!({"pins": ["y"], "m": m_m}), Some(&bb), None),
        P::pin_lines(&json!({"pins": ["x", "y", "z"], "m": m_m}), Some(&bb), Some(&ctx_m)),
        P::pin_lines(&json!({"pins": [], "m": m_m}), Some(&bb), None),
        P::pin_lines(&json!({"pins": ["x"], "m": i_m}), None, None),
    ]);

    // ---- workspaces registry
    let mut w = W::Workspaces::new();
    let ws_constants = json!({
        "MODEL": js(w.get("model").cloned()),
        "ORDER": W::ORDER,
        "MODEL_GROUPS": W::MODEL_GROUPS,
    });
    let before = json!({
        "list": ids(&w.list()), "model": js(w.get("model").cloned()), "mesh": js(w.get("mesh").cloned()),
        "cmd": js(w.workspace_of_cmd("mesh-x").map(|s| json!(s))),
    });
    let mesh_def = json!({
        "id": "mesh", "labelKey": "app.ws.mesh", "icon": "grid", "blurbKey": "app.ws.mesh.blurb",
        "groups": [{"labelKey": "app.g.mesh", "items": [
            {"cmd": "mesh-subdivide", "icon": "scissors", "labelKey": "app.l.subdiv", "titleKey": "app.t.subdiv"},
            {"cmd": "mesh-extrude", "icon": "arrow", "labelKey": "app.l.extrude", "titleKey": "app.t.extrude"}
        ]}]
    });
    let mesh = w.register(&mesh_def).unwrap();
    let curve = w.register(&json!({"id": "curve", "labelKey": "app.ws.curve", "groups": []})).unwrap();
    let zzz_def = json!({"id": "zzz", "labelKey": "app.ws.zzz", "icon": "star", "groups": [{"labelKey": "app.g.z", "items": [{"cmd": "zzz-one", "icon": "x", "labelKey": "app.l.z", "titleKey": "app.t.z"}]}]});
    let custom = w.register(&zzz_def).unwrap();
    let after = json!({
        "list": ids(&w.list()), "mesh": js(w.get("mesh").cloned()), "curve": js(w.get("curve").cloned()), "zzz": js(w.get("zzz").cloned()),
        "cmd1": js(w.workspace_of_cmd("mesh-subdivide").map(|s| json!(s))),
        "cmd2": js(w.workspace_of_cmd("zzz-one").map(|s| json!(s))),
        "cmd3": js(w.workspace_of_cmd("nope").map(|s| json!(s))),
        "getNope": js(w.get("nope").cloned()),
    });
    let ws = json!({"before": before, "mesh": mesh, "curve": curve, "custom": custom, "after": after});
    let mut errs: Vec<Value> = Vec::new();
    let mut try_reg = |def: Value| match w.register(&def) {
        Ok(_) => errs.push(json!("ok")),
        Err(e) => errs.push(json!(e)),
    };
    try_reg(Value::Null);
    try_reg(json!(5));
    try_reg(json!({"id": "M", "labelKey": "app.ws.x"}));
    try_reg(json!({"id": "a", "labelKey": "app.ws.x"}));
    try_reg(json!({"id": "mesh", "labelKey": "app.ws.x"}));
    try_reg(json!({"id": "ok1", "labelKey": "Bad Key"}));
    try_reg(json!({"id": "ok2", "labelKey": "app.ws.ok2"}));
    try_reg(json!({"id": "ok2b", "labelKey": "app.ws.ok2", "icon": "BAD ICON"}));
    try_reg(json!({"id": "ok3", "labelKey": "app.ws.ok3", "enter": 5}));
    let seven: Vec<Value> = (0..7).map(|_| json!({"labelKey": "app.g.x", "items": []})).collect();
    try_reg(json!({"id": "ok4", "labelKey": "app.ws.ok4", "groups": seven}));
    try_reg(json!({"id": "ok5", "labelKey": "app.ws.ok5", "groups": [{"labelKey": "Bad Key", "items": []}]}));
    let many: Vec<Value> =
        (0..33).map(|i| json!({"cmd": format!("ok6-c{i}"), "icon": "x", "labelKey": "app.l", "titleKey": "app.t"})).collect();
    try_reg(json!({"id": "ok6", "labelKey": "app.ws.ok6", "groups": [{"labelKey": "app.g.x", "items": many}]}));
    try_reg(
        json!({"id": "ok7", "labelKey": "app.ws.ok7", "groups": [{"labelKey": "app.g.x", "items": [{"cmd": "other-cmd", "icon": "x", "labelKey": "app.l", "titleKey": "app.t"}]}]}),
    );
    try_reg(
        json!({"id": "ok8", "labelKey": "app.ws.ok8", "groups": [{"labelKey": "app.g.x", "items": [{"cmd": "ok8-", "icon": "x", "labelKey": "app.l", "titleKey": "app.t"}]}]}),
    );
    try_reg(
        json!({"id": "ok9", "labelKey": "app.ws.ok9", "groups": [{"labelKey": "app.g.x", "items": [{"cmd": "mesh-subdivide", "icon": "x", "labelKey": "app.l", "titleKey": "app.t"}]}]}),
    );
    try_reg(
        json!({"id": "ok10", "labelKey": "app.ws.ok10", "groups": [{"labelKey": "app.g.x", "items": [{"cmd": "ok10-a", "icon": "BAD", "labelKey": "app.l", "titleKey": "app.t"}]}]}),
    );
    try_reg(
        json!({"id": "ok11", "labelKey": "app.ws.ok11", "groups": [{"labelKey": "app.g.x", "items": [{"cmd": "ok11-a", "icon": "x", "labelKey": "Bad Key", "titleKey": "app.t"}]}]}),
    );
    try_reg(
        json!({"id": "ok12", "labelKey": "app.ws.ok12", "groups": [{"labelKey": "app.g.x", "items": [{"cmd": "ok12-a", "icon": "x", "labelKey": "app.l", "titleKey": "app.t"}, {"cmd": "ok12-a", "icon": "x", "labelKey": "app.l", "titleKey": "app.t"}]}]}),
    );
    try_reg(
        json!({"id": "ok13", "labelKey": "app.ws.ok13", "groups": [{"labelKey": "app.g.x", "items": [{"cmd": 5, "icon": "x", "labelKey": "app.l", "titleKey": "app.t"}]}]}),
    );
    try_reg(json!({"id": "ok14", "labelKey": "app.ws.ok14", "groups": []}));
    let ws_errs = Value::Array(errs);
    let ws_stored_icon = js(w.get("ok14").cloned());
    json!({
        "undo": undo, "undoFail": undo_fail, "shrinkModes": shrink_modes, "parseFactor": parse_factor, "parseFactors": parse_factors,
        "shrink": shrink, "lumber": lumber, "lumberTol": lumber_tol, "lumberFor": lumber_for, "pinAxes": pin_axes,
        "pinsOf": pins_of, "toggle": toggle, "cleanPins": clean_pins, "pinLines": pin_lines, "wsConstants": ws_constants,
        "ws": ws, "wsErrs": ws_errs, "wsStoredIcon": ws_stored_icon,
    })
}

#[test]
fn shared134_oracle() {
    let got = canon(&summary());
    if got != ORACLE {
        let i = got.bytes().zip(ORACLE.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(ORACLE.len()));
        let lo = i.saturating_sub(200);
        panic!(
            "shared oracle mismatch at byte {i}:\n got: {}\nwant: {}",
            &got[lo..(i + 300).min(got.len())],
            &ORACLE[lo..(i + 300).min(ORACLE.len())]
        );
    }
}

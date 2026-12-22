//! Oracle from node with app/render/keep-copy.js at modelcraft-v0.14.0: createKeeper driven with a fake clock, fake
//! timers and a scripted writer across start, noteSaved, noteChanged, writeNow, stop, forget, failures, queued writes
//! and pause widening.
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use cc_m3d::js::num_str;
use cc_m3d::keep_copy::{Keeper, SECS_DEFAULT, SECS_MAX, SECS_MIN, WHEN, create_keeper};
use serde_json::{Map, Value, json};

const ORACLE: &str = r####"{"dims":[["save","pause"],5,600,20],"startBad1":false,"startBad2":false,"startBad3":false,"start1":true,"fire1":true,"timersAfter1":null,"fire2":true,"fire3":true,"timersAfterFail":null,"start2":true,"unsubRes":true,"startAfterUnsub":true,"events":[{"on":false,"running":false,"queued":false,"file":"","format":"","when":"save","secs":20,"pause":0,"widened":false,"lastAt":0,"error":"","writes":0},{"on":false,"running":false,"queued":false,"file":"","format":"","when":"save","secs":20,"pause":0,"widened":false,"lastAt":0,"error":"","writes":0},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":0,"error":"","writes":0},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":0,"error":"","writes":0},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":1000,"error":"","writes":1},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":4000,"error":"","writes":3},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":4000,"error":"disk full","writes":3},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":4000,"error":"disk full","writes":3},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":5500,"error":"","writes":4},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":5500,"error":"paused by user","writes":4},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":6500,"error":"","writes":5},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":5,"widened":false,"lastAt":6500,"error":"","writes":5},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":5,"widened":false,"lastAt":6500,"error":"","writes":5},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":5,"widened":false,"lastAt":6500,"error":"","writes":5},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":7,"widened":true,"lastAt":13500,"error":"","writes":6},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":7,"widened":true,"lastAt":13500,"error":"","writes":6},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":19500,"error":"","writes":7},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":19500,"error":"","writes":7},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":19500,"error":"write failed","writes":7},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":21100,"error":"","writes":8},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"pause","secs":10,"pause":10,"widened":false,"lastAt":21100,"error":"","writes":8},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"pause","secs":10,"pause":10,"widened":false,"lastAt":21100,"error":"","writes":8},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"pause","secs":10,"pause":10,"widened":false,"lastAt":21600,"error":"","writes":9},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"pause","secs":10,"pause":10,"widened":false,"lastAt":21600,"error":"","writes":9},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"save","secs":30,"pause":30,"widened":false,"lastAt":21600,"error":"","writes":9},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"save","secs":30,"pause":30,"widened":false,"lastAt":22600,"error":"","writes":10},{"on":false,"running":false,"queued":false,"file":"","format":"","when":"save","secs":20,"pause":0,"widened":false,"lastAt":22600,"error":"","writes":10},{"on":true,"running":false,"queued":false,"file":"c.usd","format":"glb","when":"save","secs":5,"pause":5,"widened":false,"lastAt":22600,"error":"","writes":10},{"on":false,"running":false,"queued":false,"file":"c.usd","format":"glb","when":"save","secs":5,"pause":5,"widened":false,"lastAt":22600,"error":"bye","writes":10}],"listener":[{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":0,"error":"","writes":0},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":0,"error":"","writes":0},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":1000,"error":"","writes":1},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":1000,"error":"","writes":1},{"on":true,"running":true,"queued":true,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":1000,"error":"","writes":1},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":3000,"error":"","writes":2},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":4000,"error":"","writes":3},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":4000,"error":"","writes":3},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":4000,"error":"disk full","writes":3},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":4000,"error":"","writes":3},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":5500,"error":"","writes":4},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":5500,"error":"paused by user","writes":4},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":5500,"error":"","writes":4},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"save","secs":20,"pause":20,"widened":false,"lastAt":6500,"error":"","writes":5},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":5,"widened":false,"lastAt":6500,"error":"","writes":5},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":5,"widened":false,"lastAt":6500,"error":"","writes":5},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":7,"widened":true,"lastAt":13500,"error":"","writes":6},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":7,"widened":true,"lastAt":13500,"error":"","writes":6},{"on":true,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":19500,"error":"","writes":7},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":19500,"error":"","writes":7},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":19500,"error":"write failed","writes":7},{"on":true,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":19500,"error":"","writes":7},{"on":false,"running":true,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":19500,"error":"halted","writes":7},{"on":false,"running":false,"queued":false,"file":"a.usd","format":"usd","when":"pause","secs":5,"pause":6,"widened":true,"lastAt":21100,"error":"","writes":8},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"pause","secs":10,"pause":10,"widened":false,"lastAt":21100,"error":"","writes":8},{"on":true,"running":true,"queued":false,"file":"b.glb","format":"glb","when":"pause","secs":10,"pause":10,"widened":false,"lastAt":21100,"error":"","writes":8},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"pause","secs":10,"pause":10,"widened":false,"lastAt":21600,"error":"","writes":9},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"save","secs":30,"pause":30,"widened":false,"lastAt":21600,"error":"","writes":9},{"on":true,"running":true,"queued":false,"file":"b.glb","format":"glb","when":"save","secs":30,"pause":30,"widened":false,"lastAt":21600,"error":"","writes":9},{"on":true,"running":false,"queued":false,"file":"b.glb","format":"glb","when":"save","secs":30,"pause":30,"widened":false,"lastAt":22600,"error":"","writes":10},{"on":false,"running":false,"queued":false,"file":"","format":"","when":"save","secs":20,"pause":0,"widened":false,"lastAt":22600,"error":"","writes":10}],"timersLog":[["set",1,5000],["clear",1],["set",2,5000],["set",3,7000],["set",4,6000],["set",5,10000],["set",6,10000],["clear",6]],"timersActive":[],"calls":12,"t":22600}"####;

fn num_key(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Inf".into() } else { "-Inf".into() }
    } else {
        num_str(x)
    }
}
fn canon(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => format!("b:{b}"),
        Value::Number(n) => format!("n:{}", num_key(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => format!("s{}:{}", s.chars().count(), s),
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{}={}", k, canon(&o[*k]))).collect::<Vec<_>>().join(","))
        }
    }
}
fn eq(name: &str, got: Value, exp: &Value) {
    let (g, e) = (canon(&got), canon(exp));
    if g != e {
        let i = g.bytes().zip(e.bytes()).position(|(a, b)| a != b).unwrap_or(g.len().min(e.len()));
        let lo = i.saturating_sub(200);
        panic!("{name} mismatch at {i}:\n got: {}\nwant: {}", &g[lo..(i + 300).min(g.len())], &e[lo..(i + 300).min(e.len())]);
    }
}

#[derive(Clone)]
enum Act {
    Ok(f64),
    Fail(f64, String),
    StopDuring(f64),
    QueueWake(f64),
}

fn mk_writer(
    keeper: &Keeper,
    plan: &Rc<RefCell<Vec<Act>>>,
    calls: &Rc<Cell<u64>>,
    t: &Rc<Cell<f64>>,
) -> Box<dyn FnMut() -> Result<(), String>> {
    let k = keeper.clone();
    let p = plan.clone();
    let c = calls.clone();
    let tt = t.clone();
    Box::new(move || {
        c.set(c.get() + 1);
        let spec = {
            let mut pl = p.borrow_mut();
            if pl.is_empty() { Act::Ok(1000.0) } else { pl.remove(0) }
        };
        match spec {
            Act::Ok(dt) => {
                tt.set(tt.get() + dt);
                Ok(())
            }
            Act::Fail(dt, msg) => {
                tt.set(tt.get() + dt);
                Err(msg)
            }
            Act::StopDuring(dt) => {
                tt.set(tt.get() + dt);
                k.stop("halted");
                Ok(())
            }
            Act::QueueWake(dt) => {
                tt.set(tt.get() + dt);
                k.note_saved();
                Ok(())
            }
        }
    })
}

#[test]
fn keep_copy_keeper_oracle() {
    let all: Value = serde_json::from_str(ORACLE).unwrap();
    eq("dims", json!([WHEN, SECS_MIN, SECS_MAX, SECS_DEFAULT]), &all["dims"]);
    let t = Rc::new(Cell::new(0.0_f64));
    let calls = Rc::new(Cell::new(0u64));
    let plan: Rc<RefCell<Vec<Act>>> = Rc::new(RefCell::new(Vec::new()));
    let timers: Rc<RefCell<BTreeMap<u64, f64>>> = Rc::new(RefCell::new(BTreeMap::new()));
    let tlog: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
    let t_now = t.clone();
    let now = Box::new(move || t_now.get());
    let set_timers = timers.clone();
    let set_tlog = tlog.clone();
    let set_timer = Box::new(move |id: u64, ms: f64| {
        set_timers.borrow_mut().insert(id, ms);
        set_tlog.borrow_mut().push(json!(["set", id, ms]));
    });
    let clear_timers = timers.clone();
    let clear_tlog = tlog.clone();
    let clear_timer = Box::new(move |id: u64| {
        clear_timers.borrow_mut().remove(&id);
        clear_tlog.borrow_mut().push(json!(["clear", id]));
    });
    let keeper = create_keeper(now, set_timer, clear_timer);
    let events: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
    let listener: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
    let push = || events.borrow_mut().push(keeper.state());
    push();
    let l2 = listener.clone();
    let unsub_id = keeper.subscribe(Box::new(move |s: &Value| l2.borrow_mut().push(s.clone())));
    let mut out = Map::new();
    out.insert("startBad1".into(), json!(keeper.start(None, Some(mk_writer(&keeper, &plan, &calls, &t)))));
    out.insert("startBad2".into(), json!(keeper.start(Some(&json!({"file": ""})), Some(mk_writer(&keeper, &plan, &calls, &t)))));
    out.insert("startBad3".into(), json!(keeper.start(Some(&json!({"file": "a.usd"})), None)));
    push();
    out.insert(
        "start1".into(),
        json!(keeper.start(
            Some(&json!({"file": "a.usd", "format": "usd", "when": "save", "secs": 20})),
            Some(mk_writer(&keeper, &plan, &calls, &t))
        )),
    );
    push();
    keeper.note_changed();
    push();
    keeper.note_saved();
    push();
    plan.borrow_mut().push(Act::QueueWake(2000.0));
    plan.borrow_mut().push(Act::Ok(1000.0));
    keeper.note_saved();
    push();
    plan.borrow_mut().push(Act::Fail(500.0, "disk full".into()));
    keeper.note_saved();
    push();
    keeper.note_saved();
    push();
    plan.borrow_mut().push(Act::Ok(1000.0));
    keeper.write_now();
    push();
    keeper.stop("paused by user");
    push();
    keeper.write_now();
    push();
    keeper.set_when(Some(&json!("pause")), Some(&json!(5)));
    push();
    keeper.note_changed();
    push();
    keeper.note_changed();
    push();
    plan.borrow_mut().push(Act::Ok(7000.0));
    let fire = |id: Option<u64>, keeper: &Keeper, timers: &Rc<RefCell<BTreeMap<u64, f64>>>| -> bool {
        let Some(h) = id else { return false };
        if timers.borrow_mut().remove(&h).is_none() {
            return false;
        }
        keeper.fire_timer(h)
    };
    let active = |timers: &Rc<RefCell<BTreeMap<u64, f64>>>| timers.borrow().keys().next().copied();
    out.insert("fire1".into(), json!(fire(active(&timers), &keeper, &timers)));
    push();
    out.insert(
        "timersAfter1".into(),
        match active(&timers) {
            Some(id) => json!(id),
            None => Value::Null,
        },
    );
    keeper.note_changed();
    push();
    plan.borrow_mut().push(Act::Ok(6000.0));
    out.insert("fire2".into(), json!(fire(active(&timers), &keeper, &timers)));
    push();
    keeper.note_changed();
    push();
    plan.borrow_mut().push(Act::Fail(100.0, String::new()));
    out.insert("fire3".into(), json!(fire(active(&timers), &keeper, &timers)));
    push();
    out.insert(
        "timersAfterFail".into(),
        match active(&timers) {
            Some(id) => json!(id),
            None => Value::Null,
        },
    );
    plan.borrow_mut().push(Act::StopDuring(1500.0));
    keeper.write_now();
    push();
    plan.borrow_mut().clear();
    out.insert(
        "start2".into(),
        json!(keeper.start(
            Some(&json!({"file": "b.glb", "format": "glb", "when": "pause", "secs": 10})),
            Some(mk_writer(&keeper, &plan, &calls, &t))
        )),
    );
    push();
    keeper.note_changed();
    push();
    plan.borrow_mut().push(Act::Ok(500.0));
    fire(active(&timers), &keeper, &timers);
    push();
    keeper.note_changed();
    push();
    keeper.set_when(Some(&json!("save")), Some(&json!(30)));
    push();
    keeper.note_saved();
    push();
    keeper.forget();
    push();
    out.insert("unsubRes".into(), json!(keeper.unsubscribe(unsub_id)));
    out.insert(
        "startAfterUnsub".into(),
        json!(keeper.start(Some(&json!({"file": "c.usd", "when": "save", "secs": 5})), Some(mk_writer(&keeper, &plan, &calls, &t)))),
    );
    push();
    keeper.stop("bye");
    push();
    out.insert("events".into(), Value::Array(events.borrow().clone()));
    out.insert("listener".into(), Value::Array(listener.borrow().clone()));
    out.insert("timersLog".into(), Value::Array(tlog.borrow().clone()));
    out.insert("timersActive".into(), Value::Array(timers.borrow().keys().map(|id| json!(id)).collect()));
    out.insert("calls".into(), json!(calls.get()));
    out.insert("t".into(), json!(t.get()));
    let mut exp = all.clone();
    if let Some(m) = exp.as_object_mut() {
        m.remove("dims");
    }
    eq("keep", Value::Object(out), &exp);
}

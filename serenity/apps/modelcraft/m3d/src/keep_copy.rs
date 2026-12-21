//! `render/keep-copy.js` (0.14 MW.362) — "Keep the copy up to date": WHEN, SECS_MIN/SECS_MAX/SECS_DEFAULT and
//! cleanKeep (the setting as the model file keeps it) and the createKeeper scheduler (start/noteSaved/noteChanged/
//! writeNow/stop/forget/state with a writer, injected clock and timer hooks). The page's real-clock singleton stays
//! with the page.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map, Value, json};

pub const WHEN: [&str; 2] = ["save", "pause"];
pub const SECS_MIN: f64 = 5.0;
pub const SECS_MAX: f64 = 600.0;
pub const SECS_DEFAULT: f64 = 20.0;

fn num_coerce(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::String(s)) => crate::js::str_num(s),
        Some(Value::Null) | None => 0.0,
        Some(_) => f64::NAN,
    }
}

/// `cleanKeep(v)`: None, or {file (name, no path), format 'usd' | 'glb', when, secs}.
pub fn clean_keep(v: Option<&Value>) -> Option<Value> {
    let o = match v {
        Some(v) if v.is_object() => v,
        _ => return None,
    };
    let file: String = match o.get("file") {
        Some(Value::String(s)) => s.chars().filter(|c| *c != '\\' && *c != '/' && !(*c <= '\u{1f}')).take(200).collect(),
        _ => String::new(),
    };
    if file.is_empty() {
        return None;
    }
    let secs = num_coerce(o.get("secs"));
    let secs = if secs.is_finite() { crate::js::round(secs).clamp(SECS_MIN, SECS_MAX) } else { SECS_DEFAULT };
    let format = if o.get("format").and_then(|x| x.as_str()) == Some("usd") { "usd" } else { "glb" };
    let when = match o.get("when").and_then(|x| x.as_str()) {
        Some(w) if WHEN.contains(&w) => w,
        _ => "save",
    };
    let mut m = Map::new();
    m.insert("file".into(), Value::String(file));
    m.insert("format".into(), Value::String(format.into()));
    m.insert("when".into(), Value::String(when.into()));
    m.insert("secs".into(), json!(secs));
    Some(Value::Object(m))
}

type Writer = Box<dyn FnMut() -> Result<(), String>>;
type Listener = Rc<RefCell<Box<dyn FnMut(&Value)>>>;

struct KeeperState {
    cfg: Option<Value>,
    write: Option<Rc<RefCell<Writer>>>,
    on: bool,
    running: bool,
    queued: bool,
    timer: Option<u64>,
    last_at: f64,
    error: String,
    widened: f64,
    writes: u64,
    listeners: Vec<(usize, Listener)>,
    next_listener: usize,
    now_fn: Rc<RefCell<Box<dyn FnMut() -> f64>>>,
    set_timer_fn: Rc<RefCell<Box<dyn FnMut(u64, f64)>>>,
    clear_timer_fn: Rc<RefCell<Box<dyn FnMut(u64)>>>,
    next_timer: u64,
}

/// The "keep the copy up to date" scheduler (`createKeeper`). One write at a time; a change during a write queues
/// exactly one more; a scene slower to write than the pause widens the pause; a failed write stops the link and
/// keeps the reason. Clone shares the one keeper. Timers are driven through the injected `set_timer`/`clear_timer`
/// hooks and `fire_timer`.
#[derive(Clone)]
pub struct Keeper {
    inner: Rc<RefCell<KeeperState>>,
}

/// `createKeeper({now, setTimer, clearTimer})`. `set_timer(handle, ms)` is told the handle the keeper made for the
/// timer; `clear_timer(handle)` cancels it; the caller fires it with `keeper.fire_timer(handle)`.
pub fn create_keeper(now: Box<dyn FnMut() -> f64>, set_timer: Box<dyn FnMut(u64, f64)>, clear_timer: Box<dyn FnMut(u64)>) -> Keeper {
    Keeper {
        inner: Rc::new(RefCell::new(KeeperState {
            cfg: None,
            write: None,
            on: false,
            running: false,
            queued: false,
            timer: None,
            last_at: 0.0,
            error: String::new(),
            widened: 0.0,
            writes: 0,
            listeners: Vec::new(),
            next_listener: 0,
            now_fn: Rc::new(RefCell::new(now)),
            set_timer_fn: Rc::new(RefCell::new(set_timer)),
            clear_timer_fn: Rc::new(RefCell::new(clear_timer)),
            next_timer: 1,
        })),
    }
}

impl Keeper {
    /// `state()`: what the UI shows.
    pub fn state(&self) -> Value {
        let s = self.inner.borrow();
        let (file, format, when, secs) = match &s.cfg {
            Some(c) => (
                c.get("file").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                c.get("format").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                c.get("when").and_then(|x| x.as_str()).unwrap_or("save").to_string(),
                c.get("secs").and_then(|x| x.as_f64()).unwrap_or(SECS_DEFAULT),
            ),
            None => (String::new(), String::new(), "save".to_string(), SECS_DEFAULT),
        };
        let pause = match &s.cfg {
            Some(_) => secs.max(s.widened),
            None => 0.0,
        };
        json!({
            "on": s.on,
            "running": s.running,
            "queued": s.queued,
            "file": file,
            "format": format,
            "when": when,
            "secs": secs,
            "pause": pause,
            "widened": s.widened > 0.0,
            "lastAt": s.last_at,
            "error": s.error,
            "writes": s.writes,
        })
    }

    fn emit(&self) {
        let st = self.state();
        let ls: Vec<Listener> = {
            let s = self.inner.borrow();
            s.listeners.iter().map(|(_, l)| l.clone()).collect()
        };
        for l in ls {
            let mut f = l.borrow_mut();
            f(&st);
        }
    }

    fn now(&self) -> f64 {
        let f = self.inner.borrow().now_fn.clone();
        let mut b = f.borrow_mut();
        b()
    }

    fn clear(&self) {
        let handle = self.inner.borrow_mut().timer.take();
        if let Some(h) = handle {
            let f = self.inner.borrow().clear_timer_fn.clone();
            let mut b = f.borrow_mut();
            b(h);
        }
    }

    fn pause_secs(&self) -> f64 {
        let s = self.inner.borrow();
        match &s.cfg {
            Some(c) => c.get("secs").and_then(|x| x.as_f64()).unwrap_or(SECS_DEFAULT).max(s.widened),
            None => 0.0,
        }
    }

    fn run(&self) {
        self.inner.borrow_mut().running = true;
        self.emit();
        let t0 = self.now();
        let wr = self.inner.borrow().write.clone();
        let res: Result<(), String> = match wr {
            Some(w) => {
                let mut f = w.borrow_mut();
                f()
            }
            None => Ok(()),
        };
        match res {
            Ok(()) => {
                let last = self.now();
                let mut s = self.inner.borrow_mut();
                s.last_at = last;
                s.writes += 1;
                s.error.clear();
                let took = ((last - t0) / 1000.0).ceil();
                let pause_mode = s.cfg.as_ref().and_then(|c| c.get("when")).and_then(|x| x.as_str()) == Some("pause");
                let secs = s.cfg.as_ref().and_then(|c| c.get("secs")).and_then(|x| x.as_f64()).unwrap_or(SECS_DEFAULT);
                if pause_mode && took > secs {
                    s.widened = took;
                }
            }
            Err(msg) => {
                {
                    let mut s = self.inner.borrow_mut();
                    s.on = false;
                    s.queued = false;
                }
                self.clear();
                self.inner.borrow_mut().error = if msg.is_empty() { "write failed".to_string() } else { msg };
            }
        }
        self.inner.borrow_mut().running = false;
        let more = {
            let s = self.inner.borrow();
            s.on && s.queued
        };
        if more {
            self.inner.borrow_mut().queued = false;
            self.run();
            return;
        }
        self.emit();
    }

    fn request(&self) {
        let (on, running) = {
            let s = self.inner.borrow();
            (s.on, s.running)
        };
        if !on {
            return;
        }
        if running {
            self.inner.borrow_mut().queued = true;
            self.emit();
            return;
        }
        self.run();
    }

    /// `start(cfg, write)`: begin keeping; false when the cfg or writer is missing.
    pub fn start(&self, c: Option<&Value>, w: Option<Writer>) -> bool {
        let Some(k) = clean_keep(c) else { return false };
        let Some(w) = w else { return false };
        self.clear();
        {
            let mut s = self.inner.borrow_mut();
            s.cfg = Some(k);
            s.write = Some(Rc::new(RefCell::new(w)));
            s.on = true;
            s.queued = false;
            s.error.clear();
            s.widened = 0.0;
        }
        self.emit();
        true
    }

    /// `setWhen(when, secs)`: change the setting's trigger (and pause) without restarting.
    pub fn set_when(&self, when: Option<&Value>, secs: Option<&Value>) {
        let cur = self.inner.borrow().cfg.clone();
        let Some(Value::Object(cur_m)) = cur else { return };
        let mut m = cur_m;
        if let Some(w) = when {
            m.insert("when".into(), w.clone());
        }
        if let Some(sv) = secs {
            m.insert("secs".into(), sv.clone());
        }
        let k = clean_keep(Some(&Value::Object(m)));
        {
            let mut s = self.inner.borrow_mut();
            s.cfg = k;
            s.widened = 0.0;
        }
        self.clear();
        self.emit();
    }

    /// `noteSaved()`: the model was saved.
    pub fn note_saved(&self) {
        let go = {
            let s = self.inner.borrow();
            s.on && s.cfg.as_ref().and_then(|c| c.get("when")).and_then(|x| x.as_str()) == Some("save")
        };
        if go {
            self.request();
        }
    }

    /// `noteChanged()`: the model changed (each edit moves the pause).
    pub fn note_changed(&self) {
        {
            let s = self.inner.borrow();
            if !s.on || s.cfg.as_ref().and_then(|c| c.get("when")).and_then(|x| x.as_str()) != Some("pause") {
                return;
            }
        }
        self.clear();
        let ms = self.pause_secs() * 1000.0;
        let id = {
            let mut s = self.inner.borrow_mut();
            let id = s.next_timer;
            s.next_timer += 1;
            s.timer = Some(id);
            id
        };
        let f = self.inner.borrow().set_timer_fn.clone();
        let mut b = f.borrow_mut();
        b(id, ms);
    }

    /// `writeNow()`: write at once (also the way back after a stop, once the cause is mended).
    pub fn write_now(&self) {
        {
            let s = self.inner.borrow();
            if s.cfg.is_none() || s.write.is_none() {
                return;
            }
        }
        {
            let mut s = self.inner.borrow_mut();
            if !s.on {
                s.on = true;
                s.error.clear();
            }
        }
        self.clear();
        self.request();
    }

    /// `stop(reason)`: stop keeping, with the reason remembered.
    pub fn stop(&self, reason: &str) {
        self.clear();
        {
            let mut s = self.inner.borrow_mut();
            s.on = false;
            s.queued = false;
            s.error = reason.to_string();
        }
        self.emit();
    }

    /// `forget()`: stop and drop the configuration and writer.
    pub fn forget(&self) {
        self.clear();
        {
            let mut s = self.inner.borrow_mut();
            s.on = false;
            s.queued = false;
            s.cfg = None;
            s.write = None;
            s.error.clear();
            s.widened = 0.0;
        }
        self.emit();
    }

    /// `subscribe(f)`: hear every state change; returns the listener id for `unsubscribe`.
    pub fn subscribe(&self, f: Box<dyn FnMut(&Value)>) -> usize {
        let mut s = self.inner.borrow_mut();
        let id = s.next_listener;
        s.next_listener += 1;
        s.listeners.push((id, Rc::new(RefCell::new(f))));
        id
    }
    /// Remove a listener by its id.
    pub fn unsubscribe(&self, id: usize) -> bool {
        let mut s = self.inner.borrow_mut();
        if let Some(pos) = s.listeners.iter().position(|(i, _)| *i == id) {
            s.listeners.remove(pos);
            true
        } else {
            false
        }
    }
    /// The timer handle the keeper is waiting on, if any.
    pub fn timer(&self) -> Option<u64> {
        self.inner.borrow().timer
    }
    /// Fire a scheduled timer (the callback `setTimer` was given): clears it and asks for a write.
    pub fn fire_timer(&self, handle: u64) -> bool {
        let hit = {
            let mut s = self.inner.borrow_mut();
            if s.timer == Some(handle) {
                s.timer = None;
                true
            } else {
                false
            }
        };
        if hit {
            self.request();
        }
        hit
    }
}

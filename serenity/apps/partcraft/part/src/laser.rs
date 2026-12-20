//! laser/laser-model.js — the Laser program's settings kept in a part or an assembly file (0.7 SU.772; DOM-free).
//! Ported so far: `FORMAT`, `VERSION`, `MODES`, `ORDER`, `MAX_MORE`, `MORE_MODES`, `KERF_SIDES`, `TAB_LENGTH`, `LEADS`,
//! `DIRS`, `DITHER_NAMES`, `DEFAULTS`, `newLayer`, `defaultMachine` and `cleanJob` (with `cleanOp`). The rest of
//! laser-model.js (`jobFor`, `rotaryScale`, `layerOps`, …) is still open.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashSet;

pub const FORMAT: &str = "cadcraft-laser";
pub const VERSION: usize = 1;
pub const MODES: [&str; 7] = ["off", "cut", "score", "engrave", "fill", "offsetfill", "image"];
pub const MORE_MODES: [&str; 5] = ["cut", "score", "engrave", "fill", "offsetfill"];
pub const KERF_SIDES: [&str; 4] = ["auto", "outside", "inside", "none"];
pub const TAB_LENGTH: f64 = 0.5;
pub const LEADS: [&str; 3] = ["none", "line", "arc"];
pub const DIRS: [&str; 3] = ["drawn", "cw", "ccw"];
pub const DITHER_NAMES: [&str; 7] = ["threshold", "floyd", "atkinson", "bayer", "gray", "halftone", "newsprint"];
pub const MAX_MORE: usize = 3;
pub const SCREEN_ANGLE: f64 = 45.0;

/// `DEFAULTS[mode]`.
pub fn defaults(mode: &str) -> Value {
    match mode {
        "cut" => jv::obj(vec![("power", jv::num(100.0)), ("speed", jv::num(300.0)), ("passes", jv::num(1.0))]),
        "score" => jv::obj(vec![("power", jv::num(20.0)), ("speed", jv::num(1500.0)), ("passes", jv::num(1.0))]),
        "engrave" => jv::obj(vec![("power", jv::num(30.0)), ("speed", jv::num(3000.0)), ("passes", jv::num(1.0))]),
        "fill" => jv::obj(vec![
            ("power", jv::num(25.0)),
            ("speed", jv::num(4000.0)),
            ("passes", jv::num(1.0)),
            ("interval", jv::num(0.1)),
            ("angle", jv::num(0.0)),
            ("bidirectional", true.into()),
            ("overscan", jv::num(2.0)),
            ("crosshatch", false.into()),
        ]),
        "offsetfill" => {
            jv::obj(vec![("power", jv::num(25.0)), ("speed", jv::num(4000.0)), ("passes", jv::num(1.0)), ("interval", jv::num(0.1))])
        }
        "image" => jv::obj(vec![
            ("power", jv::num(60.0)),
            ("speed", jv::num(4000.0)),
            ("passes", jv::num(1.0)),
            ("interval", jv::num(0.1)),
            ("angle", jv::num(0.0)),
            ("bidirectional", true.into()),
            ("overscan", jv::num(2.0)),
            ("dither", "floyd".into()),
            ("threshold", jv::num(128.0)),
            ("gamma", jv::num(1.0)),
            ("invert", false.into()),
            ("levels", jv::num(16.0)),
            ("minPower", jv::num(0.0)),
            ("skipGap", jv::num(2.0)),
        ]),
        _ => jv::obj(vec![("power", jv::num(0.0)), ("speed", jv::num(1000.0)), ("passes", jv::num(1.0))]),
    }
}

/// `DEFAULTS` as one object (cut, score, engrave, fill, offsetfill, image, off).
pub fn defaults_json() -> Value {
    let mut o = jv::Obj::new();
    for m in ["cut", "score", "engrave", "fill", "offsetfill", "image", "off"] {
        o.insert(m.into(), defaults(m));
    }
    Value::Object(o)
}

/// `ORDER`.
pub fn order_json() -> Value {
    jv::obj(vec![
        ("image", jv::num(1.0)),
        ("fill", jv::num(2.0)),
        ("offsetfill", jv::num(2.0)),
        ("engrave", jv::num(3.0)),
        ("score", jv::num(4.0)),
        ("cut", jv::num(5.0)),
        ("off", jv::num(99.0)),
    ])
}

/// `defaultMachine()`.
pub fn default_machine() -> Value {
    jv::obj(vec![
        ("sMax", jv::num(1000.0)),
        ("rapid", jv::num(6000.0)),
        ("bedW", jv::num(0.0)),
        ("bedH", jv::num(0.0)),
        ("dynamic", true.into()),
        ("air", false.into()),
        ("setLaserMode", true.into()),
        ("framePower", jv::num(0.0)),
        ("tol", jv::num(0.01)),
    ])
}

/// `newLayer(name, mode = 'off')`.
pub fn new_layer(name: &Value, mode: &str) -> Value {
    let m = if MODES.contains(&mode) { mode } else { "off" };
    let mut o = jv::Obj::new();
    o.insert("name".into(), js::str_of(Some(name)).into());
    o.insert("mode".into(), m.into());
    if let Some(d) = defaults(m).as_object() {
        for (k, v) in d {
            o.insert(k.clone(), v.clone());
        }
    }
    Value::Object(o)
}

fn num_any(v: Option<&Value>) -> f64 {
    match v {
        None | Some(Value::Null) => {
            if v.is_none() {
                f64::NAN
            } else {
                0.0
            }
        }
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js::str_num(s),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                match &a[0] {
                    Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
                    Value::String(s) => js::str_num(s),
                    Value::Bool(b) => {
                        if *b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => f64::NAN,
                }
            } else {
                f64::NAN
            }
        }
        Some(_) => f64::NAN,
    }
}

fn fin(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> f64 {
    let Some(v) = v else { return d };
    match v {
        Value::Bool(_) | Value::Null => return d,
        Value::String(s) if s.is_empty() => return d,
        _ => {}
    }
    let n = num_any(Some(v));
    if n.is_finite() && n >= lo && n <= hi { n } else { d }
}

fn txt(v: Option<&Value>, max: usize) -> String {
    let s = js::str_of(v);
    let clean: String = s.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    js::slice16(&js::trim(&clean), max)
}

/// `cleanLines(text)`: up to 10 non-empty lines, printable, trimmed, 70 long.
pub fn clean_lines(text: Option<&Value>) -> String {
    let s = js::str_of(text);
    let t = s.replace("\r\n", "\n");
    let mut out: Vec<String> = Vec::new();
    for line in t.split('\n') {
        let kept: String = line.chars().map(|c| if (' '..='~').contains(&c) { c } else { ' ' }).collect();
        let l = js::slice16(&js::trim(&kept), 70);
        if !l.is_empty() {
            out.push(l);
        }
        if out.len() >= 10 {
            break;
        }
    }
    out.join("\n")
}

fn pv<'a>(v: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    v.and_then(|x| x.get(key))
}

fn in_list(v: Option<&Value>, list: &[&str]) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| list.contains(&s))
}

fn screen(dither: &str) -> Option<(f64, f64, f64, &'static [&'static str])> {
    match dither {
        "halftone" => Some((60.0, 20.0, 150.0, &["dot"])),
        "newsprint" => Some((25.0, 10.0, 60.0, &["dot", "line", "diamond"])),
        _ => None,
    }
}

fn clean_op(l: &Value, allowed: &[&str]) -> Value {
    let mode = match l.get("mode").and_then(Value::as_str).filter(|m| allowed.contains(m)) {
        Some(m) => m,
        None => "off",
    };
    let d = defaults(mode);
    let dg = |k: &str| jv::as_num(d.get(k));
    let mut out = jv::obj(vec![
        ("mode", mode.into()),
        ("power", jv::num(fin(l.get("power"), 0.0, 100.0, dg("power").unwrap_or(0.0)))),
        ("speed", jv::num(fin(l.get("speed"), 1.0, 100000.0, dg("speed").unwrap_or(1000.0)))),
        ("passes", jv::num(js::round(fin(l.get("passes"), 1.0, 50.0, 1.0)))),
    ]);
    if mode == "fill" || mode == "image" {
        jv::set(&mut out, "interval", jv::num(fin(l.get("interval"), 0.005, 10.0, dg("interval").unwrap_or(0.1))));
        jv::set(&mut out, "angle", jv::num(fin(l.get("angle"), -360.0, 360.0, 0.0)));
        jv::set(&mut out, "bidirectional", (!matches!(l.get("bidirectional"), Some(Value::Bool(false)))).into());
        jv::set(&mut out, "overscan", jv::num(fin(l.get("overscan"), 0.0, 50.0, dg("overscan").unwrap_or(0.0))));
    }
    if mode == "fill" {
        jv::set(&mut out, "crosshatch", matches!(l.get("crosshatch"), Some(Value::Bool(true))).into());
    }
    if mode == "offsetfill" {
        jv::set(&mut out, "interval", jv::num(fin(l.get("interval"), 0.005, 10.0, dg("interval").unwrap_or(0.1))));
    }
    if mode == "image" {
        let dither = if in_list(l.get("dither"), &DITHER_NAMES) {
            l.get("dither").cloned().unwrap_or(Value::Null)
        } else {
            d.get("dither").cloned().unwrap_or(Value::Null)
        };
        jv::set(&mut out, "dither", dither);
        jv::set(&mut out, "threshold", jv::num(fin(l.get("threshold"), 0.0, 255.0, 128.0)));
        jv::set(&mut out, "gamma", jv::num(fin(l.get("gamma"), 0.1, 10.0, 1.0)));
        jv::set(&mut out, "invert", matches!(l.get("invert"), Some(Value::Bool(true))).into());
        jv::set(&mut out, "levels", jv::num(js::round(fin(l.get("levels"), 2.0, 256.0, 16.0))));
        jv::set(&mut out, "minPower", jv::num(fin(l.get("minPower"), 0.0, 100.0, 0.0)));
        jv::set(&mut out, "skipGap", jv::num(fin(l.get("skipGap"), 0.0, 1000.0, dg("skipGap").unwrap_or(2.0))));
        let dither_name = out.get("dither").and_then(Value::as_str).unwrap_or("").to_string();
        if let Some((lpi, min, max, spots)) = screen(&dither_name) {
            jv::set(&mut out, "lpi", jv::num(fin(l.get("lpi"), min, max, lpi)));
            jv::set(&mut out, "screenAngle", jv::num(fin(l.get("screenAngle"), -360.0, 360.0, SCREEN_ANGLE)));
            let spot = if in_list(l.get("spot"), spots) { l.get("spot").cloned().unwrap_or(Value::Null) } else { "dot".into() };
            jv::set(&mut out, "spot", spot);
        }
        let mk = txt(pv(l.get("mask"), "layer"), 80);
        if !mk.is_empty() {
            let side = if pv(l.get("mask"), "side").and_then(Value::as_str) == Some("outside") { "outside" } else { "inside" };
            let feather = fin(pv(l.get("mask"), "feather"), 0.0, 20.0, 0.0);
            jv::set(&mut out, "mask", jv::obj(vec![("layer", mk.into()), ("side", side.into()), ("feather", jv::num(feather))]));
        }
        let steps = js::round(fin(pv(l.get("depth"), "steps"), 0.0, 32.0, 0.0));
        if steps >= 2.0 {
            let power = jv::as_num(out.get("power")).unwrap_or(0.0);
            let deep = if pv(l.get("depth"), "deep").and_then(Value::as_str) == Some("light") { "light" } else { "dark" };
            let p0 = fin(pv(l.get("depth"), "power0"), 0.0, 100.0, power);
            let p1 = fin(pv(l.get("depth"), "power1"), 0.0, 100.0, power);
            let pause = fin(pv(l.get("depth"), "pause"), 0.0, 600.0, 0.0);
            jv::set(
                &mut out,
                "depth",
                jv::obj(vec![
                    ("steps", jv::num(steps)),
                    ("deep", deep.into()),
                    ("power0", jv::num(p0)),
                    ("power1", jv::num(p1)),
                    ("pause", jv::num(pause)),
                ]),
            );
        }
    }
    let zo = fin(l.get("zOffset"), -1000.0, 1000.0, 0.0);
    let zs = fin(l.get("zStep"), 0.0, 1000.0, 0.0);
    if zo != 0.0 {
        jv::set(&mut out, "zOffset", jv::num(zo));
    }
    if zs > 0.0 {
        jv::set(&mut out, "zStep", jv::num(zs));
    }
    if mode == "cut" {
        let kerf = fin(l.get("kerf"), 0.0, 2.0, 0.0);
        if kerf > 0.0 {
            jv::set(&mut out, "kerf", jv::num(kerf));
        }
        if in_list(l.get("kerfSide"), &KERF_SIDES) && l.get("kerfSide").and_then(Value::as_str) != Some("auto") {
            jv::set(&mut out, "kerfSide", l.get("kerfSide").cloned().unwrap_or(Value::Null));
        }
        let count = js::round(fin(pv(l.get("tabs"), "count"), 0.0, 20.0, 0.0));
        let len = fin(pv(l.get("tabs"), "length"), 0.05, 50.0, TAB_LENGTH);
        if count > 0.0 || len != TAB_LENGTH {
            jv::set(&mut out, "tabs", jv::obj(vec![("count", jv::num(count)), ("length", jv::num(len))]));
        }
    }
    if mode == "cut" || mode == "score" {
        for k in ["leadIn", "leadOut"] {
            let v = l.get(k);
            let kind = match pv(v, "kind").and_then(Value::as_str).filter(|x| LEADS.contains(x)) {
                Some(x) => x,
                None => "none",
            };
            let length = fin(pv(v, "length"), 0.0, 1000.0, 0.0);
            if kind != "none" && length > 0.0 {
                jv::set(&mut out, k, jv::obj(vec![("kind", kind.into()), ("length", jv::num(length))]));
            }
        }
        let pierce = fin(l.get("pierce"), 0.0, 60.0, 0.0);
        let overcut = fin(l.get("overcut"), 0.0, 1000.0, 0.0);
        if pierce > 0.0 {
            jv::set(&mut out, "pierce", jv::num(pierce));
        }
        if overcut > 0.0 {
            jv::set(&mut out, "overcut", jv::num(overcut));
        }
        let cut = fin(pv(l.get("perf"), "cut"), 0.0, 100000.0, 0.0);
        let skip = fin(pv(l.get("perf"), "skip"), 0.0, 100000.0, 0.0);
        if cut > 0.0 || skip > 0.0 {
            jv::set(&mut out, "perf", jv::obj(vec![("cut", jv::num(cut)), ("skip", jv::num(skip))]));
        }
    }
    out
}

fn ctrl_smax(controller: &str) -> f64 {
    match controller {
        "marlin" => 255.0,
        "plain" => 255.0,
        _ => 1000.0,
    }
}

/// `cleanJob(obj)`: the Laser program's settings from an untrusted file, cleaned.
pub fn clean_job(obj: Option<&Value>) -> Value {
    let o: Option<&Value> = obj.filter(|v| v.is_object() || v.is_array());
    let m: Option<&Value> = pv(o, "machine").filter(|v| v.is_object() || v.is_array());
    let zaxis = matches!(pv(m, "zAxis"), Some(Value::Bool(true)));
    let plasma = pv(m, "kind").and_then(Value::as_str) == Some("plasma");
    let mut machine = jv::obj(vec![
        ("sMax", jv::num(js::round(fin(pv(m, "sMax"), 1.0, 100000.0, 1000.0)))),
        ("rapid", jv::num(fin(pv(m, "rapid"), 100.0, 100000.0, 6000.0))),
        ("bedW", jv::num(fin(pv(m, "bedW"), 0.0, 100000.0, 0.0))),
        ("bedH", jv::num(fin(pv(m, "bedH"), 0.0, 100000.0, 0.0))),
        ("dynamic", (!matches!(pv(m, "dynamic"), Some(Value::Bool(false)))).into()),
        ("air", matches!(pv(m, "air"), Some(Value::Bool(true))).into()),
        ("setLaserMode", (!matches!(pv(m, "setLaserMode"), Some(Value::Bool(false)))).into()),
        ("framePower", jv::num(fin(pv(m, "framePower"), 0.0, 100.0, 0.0))),
        ("tol", jv::num(fin(pv(m, "tol"), 0.001, 1.0, 0.01))),
    ]);
    if zaxis {
        jv::set(&mut machine, "zAxis", true.into());
        jv::set(&mut machine, "zFeed", jv::num(fin(pv(m, "zFeed"), 1.0, 100000.0, 300.0)));
        jv::set(&mut machine, "zMin", jv::num(fin(pv(m, "zMin"), -1000.0, 0.0, -50.0)));
        jv::set(&mut machine, "zMax", jv::num(fin(pv(m, "zMax"), 0.0, 1000.0, 50.0)));
    }
    if plasma {
        let to = pv(m, "touchOff").filter(|v| v.is_object() || v.is_array());
        jv::set(&mut machine, "kind", "plasma".into());
        for (k, lo, hi, d) in [
            ("travelZ", -1000.0, 1000.0, 20.0),
            ("pierceZ", -1000.0, 1000.0, 3.8),
            ("cutZ", -1000.0, 1000.0, 1.5),
            ("pierceTime", 0.0, 60.0, 0.5),
            ("endPause", 0.0, 60.0, 0.0),
        ] {
            jv::set(&mut machine, k, jv::num(fin(pv(m, k), lo, hi, d)));
        }
        jv::set(
            &mut machine,
            "touchOff",
            jv::obj(vec![
                ("on", matches!(pv(to, "on"), Some(Value::Bool(true))).into()),
                ("distance", jv::num(fin(pv(to, "distance"), 0.1, 1000.0, 30.0))),
                ("feed", jv::num(fin(pv(to, "feed"), 1.0, 100000.0, 200.0))),
                ("offset", jv::num(fin(pv(to, "offset"), -1000.0, 1000.0, 0.0))),
            ]),
        );
        jv::set(&mut machine, "zFeed", jv::num(fin(pv(m, "zFeed"), 1.0, 100000.0, 300.0)));
        jv::set(&mut machine, "zMin", jv::num(fin(pv(m, "zMin"), -1000.0, 0.0, -50.0)));
        jv::set(&mut machine, "zMax", jv::num(fin(pv(m, "zMax"), 0.0, 1000.0, 50.0)));
    }
    if !plasma {
        let ctrl =
            pv(m, "controller").and_then(Value::as_str).filter(|c| ["grbl", "marlin", "smoothie", "plain"].contains(c) && *c != "grbl");
        if let Some(c) = ctrl {
            jv::set(&mut machine, "controller", c.into());
            let sraw = pv(m, "sMax");
            if sraw.is_none() || matches!(sraw, Some(Value::Null)) || sraw.and_then(Value::as_str) == Some("") {
                jv::set(&mut machine, "sMax", jv::num(ctrl_smax(c)));
            }
        }
        let a = clean_lines(pv(m, "startLines"));
        let b = clean_lines(pv(m, "endLines"));
        if !a.is_empty() {
            jv::set(&mut machine, "startLines", a.into());
        }
        if !b.is_empty() {
            jv::set(&mut machine, "endLines", b.into());
        }
    }
    let ro = pv(m, "rotary").filter(|v| jv::truthy(Some(v)) && (v.is_object() || v.is_array()));
    if let Some(ro) = ro.filter(|_| !plasma) {
        let chuck = pv(Some(ro), "kind").and_then(Value::as_str) == Some("chuck");
        let axis = if pv(Some(ro), "axis").and_then(Value::as_str) == Some("x") { "x" } else { "y" };
        let mm = fin(pv(Some(ro), "mmPerTurn"), 0.001, 1e6, 360.0);
        let roller = fin(pv(Some(ro), "rollerDia"), 0.1, 10000.0, 30.0);
        let obj_dia = fin(pv(Some(ro), "objectDia"), if chuck { 0.1 } else { 0.0 }, 10000.0, 80.0);
        jv::set(
            &mut machine,
            "rotary",
            jv::obj(vec![
                ("kind", if chuck { "chuck" } else { "roller" }.into()),
                ("axis", axis.into()),
                ("mmPerTurn", jv::num(mm)),
                ("rollerDia", jv::num(roller)),
                ("objectDia", jv::num(obj_dia)),
            ]),
        );
    }
    let mut layers: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for l in pv(o, "layers").and_then(Value::as_array).map(|a| a.iter().take(500).collect::<Vec<_>>()).unwrap_or_default() {
        let name = txt(pv(Some(l), "name"), 80);
        if name.is_empty() || seen.contains(&name) {
            continue;
        }
        seen.insert(name.clone());
        let op = clean_op(l, &MODES);
        let mut layer = jv::obj(vec![("name", name.into())]);
        if let Some(oo) = op.as_object() {
            for (k, v) in oo {
                jv::set(&mut layer, k, v.clone());
            }
        }
        let mode = op.get("mode").and_then(Value::as_str).unwrap_or("off").to_string();
        if mode != "off"
            && mode != "image"
            && let Some(more_raw) = l.get("more").and_then(Value::as_array)
        {
            let mut more: Vec<Value> = Vec::new();
            for q in more_raw {
                if more.len() >= MAX_MORE {
                    break;
                }
                if q.is_object() && in_list(q.get("mode"), &MORE_MODES) {
                    more.push(clean_op(q, &MORE_MODES));
                }
            }
            if !more.is_empty() {
                jv::set(&mut layer, "more", Value::Array(more));
                if matches!(l.get("together"), Some(Value::Bool(true))) {
                    jv::set(&mut layer, "together", true.into());
                }
            }
        }
        layers.push(layer);
    }
    let origin = if pv(o, "origin").and_then(Value::as_str) == Some("drawing") { "drawing" } else { "job" };
    let mut out = jv::obj(vec![
        ("format", FORMAT.into()),
        ("version", jv::unum(VERSION)),
        ("machine", machine),
        ("layers", Value::Array(layers)),
        ("origin", origin.into()),
    ]);
    let mut starts: Vec<Value> = Vec::new();
    for s in pv(o, "starts").and_then(Value::as_array).map(|a| a.iter().take(2000).collect::<Vec<_>>()).unwrap_or_default() {
        let layer = txt(pv(Some(s), "layer"), 80);
        let at = pv(Some(s), "at");
        let Some(at_arr) = at.and_then(Value::as_array).filter(|a| a.len() >= 2) else { continue };
        if !s.is_object() {
            continue;
        }
        if matches!(at_arr.first(), Some(Value::Bool(_))) {
            continue;
        }
        let x = num_any(at_arr.first());
        let y = num_any(at_arr.get(1));
        if layer.is_empty() || !x.is_finite() || !y.is_finite() || x.abs() > 1e9 || y.abs() > 1e9 {
            continue;
        }
        let dir = if in_list(s.get("dir"), &DIRS) { s.get("dir").cloned().unwrap_or(Value::Null) } else { "drawn".into() };
        let mut oo = jv::obj(vec![("layer", layer.into()), ("at", Value::Array(vec![jv::num(x), jv::num(y)])), ("dir", dir)]);
        if matches!(s.get("free"), Some(Value::Bool(true))) {
            jv::set(&mut oo, "free", true.into());
        }
        starts.push(oo);
    }
    if !starts.is_empty() {
        jv::set(&mut out, "starts", Value::Array(starts));
    }
    let mut tab_at: Vec<Value> = Vec::new();
    for s in pv(o, "tabAt").and_then(Value::as_array).map(|a| a.iter().take(2000).collect::<Vec<_>>()).unwrap_or_default() {
        if !s.is_object() {
            continue;
        }
        let layer = txt(pv(Some(s), "layer"), 80);
        let at = pv(Some(s), "at").and_then(Value::as_array).filter(|a| a.len() >= 2);
        let Some(at_arr) = at else { continue };
        let x = at_arr.first().and_then(Value::as_f64).filter(|x| x.is_finite() && x.abs() <= 1e9);
        let y = at_arr.get(1).and_then(Value::as_f64).filter(|y| y.is_finite() && y.abs() <= 1e9);
        let (Some(x), Some(y)) = (x, y) else { continue };
        if layer.is_empty() {
            continue;
        }
        let mut oo = jv::obj(vec![("layer", layer.into()), ("at", Value::Array(vec![jv::num(x), jv::num(y)]))]);
        if matches!(s.get("off"), Some(Value::Bool(true))) {
            jv::set(&mut oo, "off", true.into());
        }
        tab_at.push(oo);
    }
    if !tab_at.is_empty() {
        jv::set(&mut out, "tabAt", Value::Array(tab_at));
    }
    if let Some(oraw) = pv(o, "order").and_then(Value::as_array) {
        let mut order: Vec<Value> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for n in oraw.iter().take(500) {
            let t = match n {
                Value::String(_) => txt(Some(n), 80),
                _ => String::new(),
            };
            if !t.is_empty() && seen.insert(t.clone()) {
                order.push(t.into());
            }
        }
        if !order.is_empty() {
            jv::set(&mut out, "order", Value::Array(order));
        }
    }
    let q = pv(o, "place").filter(|v| jv::truthy(Some(v)) && (v.is_object() || v.is_array()));
    if let Some(q) = q {
        let dx = fin(pv(Some(q), "dx"), -1e6, 1e6, 0.0);
        let dy = fin(pv(Some(q), "dy"), -1e6, 1e6, 0.0);
        let turn = fin(pv(Some(q), "turn"), -360.0, 360.0, 0.0);
        if dx != 0.0 || dy != 0.0 || turn != 0.0 {
            jv::set(&mut out, "place", jv::obj(vec![("dx", jv::num(dx)), ("dy", jv::num(dy)), ("turn", jv::num(turn))]));
        }
    }
    let pair = |v: Option<&Value>| -> bool {
        v.and_then(Value::as_array)
            .is_some_and(|a| a.len() == 2 && a.iter().all(|n| n.as_f64().is_some_and(|x| x.is_finite() && x.abs() <= 1e9)))
    };
    let r = pv(o, "register").filter(|v| jv::truthy(Some(v)) && (v.is_object() || v.is_array()));
    if let Some(r) = r
        && pair(pv(Some(r), "a1"))
        && pair(pv(Some(r), "a2"))
    {
        let pt = |k: &str| -> Vec<Value> {
            let a = jv::arr(pv(Some(r), k));
            vec![a[0].clone(), a[1].clone()]
        };
        jv::set(
            &mut out,
            "register",
            jv::obj(vec![
                ("a1", Value::Array(pt("a1"))),
                ("a2", Value::Array(pt("a2"))),
                ("scale", matches!(pv(Some(r), "scale"), Some(Value::Bool(true))).into()),
            ]),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }
    fn merge(base: Value, extra: Value) -> Value {
        let mut m = base.as_object().unwrap().clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }
    fn layer(extra: Value) -> Value {
        json!({"machine": {}, "layers": [merge(json!({"name": "L"}), extra)]})
    }
    fn at(extra: Value) -> Value {
        clean_job(Some(&merge(json!({"machine": {}, "layers": []}), extra)))
    }

    #[test]
    fn laser_jobs_match_the_js_under_node() {
        // the hashes of `node tests/asm_laser_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let consts = jv::obj(vec![
            ("FORMAT", FORMAT.into()),
            ("VERSION", jv::unum(VERSION)),
            ("MODES", Value::Array(MODES.iter().map(|s| (*s).into()).collect())),
            ("ORDER", order_json()),
            ("MAX_MORE", jv::unum(MAX_MORE)),
            ("MORE_MODES", Value::Array(MORE_MODES.iter().map(|s| (*s).into()).collect())),
            ("KERF_SIDES", Value::Array(KERF_SIDES.iter().map(|s| (*s).into()).collect())),
            ("TAB_LENGTH", jv::num(TAB_LENGTH)),
            ("LEADS", Value::Array(LEADS.iter().map(|s| (*s).into()).collect())),
            ("DIRS", Value::Array(DIRS.iter().map(|s| (*s).into()).collect())),
            ("DITHER_NAMES", Value::Array(DITHER_NAMES.iter().map(|s| (*s).into()).collect())),
            ("DEFAULTS", defaults_json()),
        ]);
        check("consts", &consts, "aae3cba84a115a88");
        check(
            "newLayer",
            &Value::Array(vec![
                new_layer(&json!("L"), "cut"),
                new_layer(&json!("X"), "bad"),
                new_layer(&json!("I"), "image"),
                new_layer(&json!("T"), ""),
            ]),
            "1567aed850726d5b",
        );
        check("defaultMachine", &default_machine(), "b44b3f0455f686b6");
        let basic = Value::Array(vec![
            clean_job(None),
            clean_job(None),
            clean_job(Some(&json!({}))),
            clean_job(Some(&json!({"machine": null, "layers": "x"}))),
            clean_job(Some(
                &json!({"origin": "drawing", "machine": {}, "layers": [{"name": "Cut1", "mode": "cut"}, {"name": "", "mode": "cut"}, null, {"name": "Cut1", "mode": "fill"}, "x"]}),
            )),
        ]);
        check("basic", &basic, "1a6d3619919ba54c");
        let m = |machine: Value| -> Value { clean_job(Some(&json!({"machine": machine}))).get("machine").cloned().unwrap_or(Value::Null) };
        let machine = Value::Array(vec![
            m(json!({"zAxis": true, "zFeed": "500", "zMin": -100, "zMax": 200})),
            m(json!({"zAxis": false, "zFeed": 500})),
            m(json!({"kind": "plasma", "touchOff": {"on": true, "distance": 25}, "travelZ": 10, "pierceTime": "1.5"})),
            m(json!({"controller": "marlin", "sMax": null})),
            m(json!({"controller": "marlin"})),
            m(json!({"controller": "smoothie", "sMax": ""})),
            m(json!({"controller": "plain", "sMax": 300})),
            m(json!({"controller": "grbl", "sMax": 500})),
            m(json!({"controller": "bad"})),
            m(json!({"startLines": "G21\nG90 \u{1}X", "endLines": "M5\n\nG0 X0"})),
            m(json!({"startLines": "  \n "})),
            m(json!({"rotary": {"kind": "chuck", "axis": "x", "mmPerTurn": 120, "objectDia": 40}})),
            m(json!({"rotary": {"kind": "roller", "axis": "q", "rollerDia": "50"}, "kind": "plasma", "controller": "marlin"})),
            m(json!({"kind": "plasma", "rotary": {"kind": "chuck"}, "controller": "marlin", "startLines": "x"})),
            m(
                json!({"dynamic": false, "air": true, "setLaserMode": false, "framePower": "40", "tol": 0.5, "sMax": 2500.6, "rapid": 200, "bedW": 300, "bedH": 200}),
            ),
        ]);
        check("machine", &machine, "bdd26867753d1b9c");
        let lj = |extra: Value| clean_job(Some(&layer(extra)));
        let layers = Value::Array(vec![
            lj(json!({"mode": "cut", "power": "80", "speed": "400", "passes": 2.6})),
            lj(
                json!({"mode": "cut", "kerf": 0.2, "kerfSide": "inside", "tabs": {"count": 3, "length": 2}, "leadIn": {"kind": "line", "length": 2}, "leadOut": {"kind": "arc", "length": 0}, "pierce": 1.5, "overcut": 2, "perf": {"cut": 5, "skip": 0}}),
            ),
            lj(
                json!({"mode": "cut", "kerf": 0, "kerfSide": "auto", "tabs": {"count": 0, "length": 0.5}, "leadIn": {"kind": "none", "length": 5}, "pierce": 0, "perf": {"cut": 0, "skip": 0}}),
            ),
            lj(json!({"mode": "score", "leadIn": {"kind": "line", "length": 5}, "leadOut": {"kind": "bad", "length": 5}, "overcut": 1})),
            lj(json!({"mode": "engrave", "power": 50})),
            lj(json!({"mode": "fill", "interval": 0.2, "angle": 45, "bidirectional": false, "overscan": 5, "crosshatch": true})),
            lj(json!({"mode": "offsetfill", "interval": 0.05, "angle": 45})),
            lj(
                json!({"mode": "image", "dither": "halftone", "lpi": 80, "screenAngle": 30, "spot": "line", "threshold": 100, "gamma": 2, "invert": true, "levels": 8, "minPower": 5, "skipGap": 3, "overscan": 4, "interval": 0.05, "angle": 15, "bidirectional": false}),
            ),
            lj(json!({"mode": "image", "dither": "newsprint", "lpi": 100, "spot": "diamond"})),
            lj(json!({"mode": "image", "dither": "floyd", "lpi": 10, "spot": "x"})),
            lj(
                json!({"mode": "image", "mask": {"layer": "M", "side": "outside", "feather": 2}, "depth": {"steps": 3.4, "deep": "light", "power0": 10, "power1": 20, "pause": 5}}),
            ),
            lj(json!({"mode": "image", "mask": {"layer": "", "side": "outside"}, "depth": {"steps": 1}})),
            lj(json!({"mode": "fill", "zOffset": 2, "zStep": 1.5})),
            lj(json!({"mode": "fill", "zOffset": 0, "zStep": 0})),
            lj(json!({"mode": "off", "power": 100, "speed": 5, "passes": 9})),
            lj(json!({"mode": "bad", "power": 100})),
            lj(
                json!({"mode": "fill", "more": [{"mode": "cut", "power": 90}, {"mode": "image"}, {"mode": "score"}, {"mode": "engrave"}, {"mode": "fill"}]}),
            ),
            lj(json!({"mode": "fill", "together": true, "more": [{"mode": "cut"}, {"mode": "bad"}, null]})),
            lj(json!({"mode": "fill", "together": false, "more": [{"mode": "bad"}]})),
            lj(json!({"mode": "image", "more": [{"mode": "cut"}]})),
            lj(json!({"mode": "off", "more": [{"mode": "cut"}]})),
            clean_job(Some(&json!({"layers": (0..3).map(|n| json!({"name": format!("L{n}"), "mode": "fill"})).collect::<Vec<_>>()}))),
        ]);
        check("layers", &layers, "238533f8972eda7d");
        let extras = Value::Array(vec![
            at(
                json!({"starts": [{"layer": "A", "at": [1, 2]}, {"layer": "B", "at": ["3", "4"], "dir": "cw"}, {"layer": "", "at": [1, 2]}, {"layer": "C", "at": [true, 2]}, {"layer": "D", "at": [1]}, {"layer": "E", "at": [1e10, 0]}, {"layer": "F", "at": [5, true], "free": true, "dir": "bad"}, null]}),
            ),
            at(
                json!({"tabAt": [{"layer": "A", "at": [1, 2]}, {"layer": "A", "at": ["1", 2]}, {"layer": "", "at": [1, 2]}, {"layer": "B", "at": [3, 4], "off": true}]}),
            ),
            at(json!({"order": ["A", "B", "A", 5, "C", "C"]})),
            at(json!({"order": [5, null]})),
            at(json!({"order": "x"})),
            at(json!({"place": {"dx": 1, "dy": 2, "turn": 90}})),
            at(json!({"place": {"dx": 0, "dy": 0, "turn": 0}})),
            at(json!({"register": {"a1": [0, 0], "a2": [100, 0], "scale": true}})),
            at(json!({"register": {"a1": [0, 0], "a2": [100]}})),
            at(json!({"register": {"a1": [0, 0], "a2": [100, "x"]}})),
            at(json!({"origin": "drawing"})),
            at(json!({"origin": "other"})),
        ]);
        check("extras", &extras, "fadd2729c14beebb");
        assert!(bad.is_empty(), "{bad:?}");
    }
}

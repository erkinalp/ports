//! `arc-tool.js` — the Arc tool's ten ways to draw an arc (0.9 FX.137). No DOM. The geometry is `arcs/arcs.js`
//! ([`crate::arcs_lib`]); this is only the step machine around it.
//!
//!   ARC_METHODS                     the ten method ids, in menu order
//!   arc_session(method)             one arc being drawn: .role()/.numeric()/.started(), .point(p), .value(x),
//!                                   .back(), .pointer(cur), .preview(cur) → { pts?, guide? }, .finish() → { pts } | { error }
//!   typed_value(role, text, cal, rot)   a typed angle (degrees, negative = clockwise), direction (degrees as seen),
//!                                   length or radius → { value } | { error }

use crate::arcs_lib;
use crate::units::parse_length;
use serde_json::{Map, Value, json};

pub const ARC_METHODS: [&str; 10] = ["3P", "SCE", "SCA", "SCL", "SEA", "SED", "SER", "CSE", "CSA", "CSL"];
const NUMERIC: [&str; 4] = ["angle", "length", "radius", "direction"];

/// `xy(p)`: a [x, y] pair → { x, y }.
fn xy(p: &Value) -> Value {
    json!({ "x": p.get(0).cloned().unwrap_or(Value::Null), "y": p.get(1).cloned().unwrap_or(Value::Null) })
}

/// `arr(p)`: { x, y } → [x, y].
fn arr(p: &Value) -> Value {
    json!([p.get("x").cloned().unwrap_or(Value::Null), p.get("y").cloned().unwrap_or(Value::Null)])
}

/// The three points of an arc for a markup, or null when it is a full circle.
fn three(arc: &Value) -> Value {
    if arc.is_null() {
        return Value::Null;
    }
    if arcs_lib::sweep(arc) < arcs_lib::TAU - 1e-6 {
        match arcs_lib::three_points(arc).as_array() {
            Some(a) => Value::Array(a.iter().map(arr).collect()),
            None => Value::Null,
        }
    } else {
        Value::Null
    }
}

pub struct ArcSession {
    method: String,
    roles: &'static [&'static str],
    v: Vec<Value>,
}

/// One arc being drawn.
pub fn arc_session(method: &str) -> ArcSession {
    let m = if ARC_METHODS.contains(&method) { method } else { "3P" };
    ArcSession { method: m.to_string(), roles: arcs_lib::roles_of(m), v: Vec::new() }
}

impl ArcSession {
    pub fn method(&self) -> &str {
        &self.method
    }
    pub fn roles(&self) -> Vec<Value> {
        self.roles.iter().map(|r| Value::from(*r)).collect()
    }
    pub fn v(&self) -> Vec<Value> {
        self.v.clone()
    }
    /// `role`: what the next input is, or None when the arc is complete.
    pub fn role(&self) -> Option<&'static str> {
        self.roles.get(self.v.len()).copied()
    }
    pub fn numeric(&self) -> bool {
        self.role().is_some_and(|r| NUMERIC.contains(&r))
    }
    pub fn started(&self) -> bool {
        !self.v.is_empty()
    }
    /// A point for the next (point) input.
    pub fn point(&mut self, p: &Value) -> bool {
        if self.numeric() || self.v.len() >= self.roles.len() {
            return false;
        }
        self.v.push(xy(p));
        true
    }
    /// A number for the next (numeric) input: radians for angle and direction, user units for length and radius.
    pub fn value(&mut self, x: f64) -> bool {
        if !self.numeric() || !x.is_finite() {
            return false;
        }
        self.v.push(Value::from(x));
        true
    }
    /// The pointer's meaning for the numeric input (what a click would give).
    pub fn pointer(&self, cur: &Value) -> Value {
        if self.numeric() { arcs_lib::drag(&self.method, &Value::Array(self.v.clone()), &xy(cur), None) } else { Value::Null }
    }
    pub fn back(&mut self) -> bool {
        self.v.pop().is_some()
    }
    /// The preview while drawing: { pts } (three points when the arc can be found) or { guide } (the chord so far).
    pub fn preview(&self, cur: &Value) -> Value {
        if self.v.is_empty() {
            return json!({});
        }
        let mut out = Map::new();
        if self.v.len() + 1 == self.roles.len() {
            let r = arcs_lib::drag(&self.method, &Value::Array(self.v.clone()), &xy(cur), None);
            if let Some(a) = r.get("arc") {
                let pts = three(a);
                if !pts.is_null() {
                    out.insert("pts".into(), pts);
                }
            }
        }
        if !out.contains_key("pts") {
            let a = self.v.first().cloned().unwrap_or(Value::Null);
            out.insert("guide".into(), json!([arr(&a), cur.clone()]));
        }
        Value::Object(out)
    }
    pub fn finish(&self) -> Value {
        if self.v.len() != self.roles.len() {
            return json!({ "error": "incomplete" });
        }
        if self.method == "3P" {
            // the clicked points are stored as they are
            let r = arcs_lib::solve("3P", &Value::Array(self.v.clone()), None);
            return if r.get("arc").is_some() {
                json!({ "pts": self.v.iter().map(arr).collect::<Vec<_>>() })
            } else {
                json!({ "error": r.get("error").cloned().unwrap_or(Value::from("line")) })
            };
        }
        let r = arcs_lib::solve(&self.method, &Value::Array(self.v.clone()), None);
        match r.get("arc") {
            Some(a) => {
                let pts = three(a);
                if pts.is_null() { json!({ "error": "full" }) } else { json!({ "pts": pts }) }
            }
            None => json!({ "error": r.get("error").cloned().unwrap_or(Value::Null) }),
        }
    }
}

fn degrees_text(s: &str) -> bool {
    let b = s.as_bytes();
    if b.first() == Some(&b'.') {
        return b.len() > 1 && b.iter().skip(1).all(|c| c.is_ascii_digit());
    }
    let mut i = 0usize;
    let ds = i;
    while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
        i += 1;
    }
    if i == ds {
        return false;
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
    }
    i == b.len()
}

/// → { value } (radians for angle and direction, user units for length and radius) or { error: <lang key> }.
pub fn typed_value(role: &str, text: &str, cal_mm_per_pt: Option<f64>, cal_unit: &str, rot: f64) -> Value {
    let raw: String = text.trim().chars().map(|c| if c == '\u{2212}' || c == '\u{2013}' || c == '\u{2014}' { '-' } else { c }).collect();
    let s0 = raw.strip_suffix('°').unwrap_or(&raw).trim().to_string();
    let neg = s0.starts_with('-');
    let s = if neg { s0.get(1..).unwrap_or("").trim().to_string() } else { s0 };
    if role == "angle" || role == "direction" {
        if !degrees_text(&s) {
            return json!({ "error": "arc.err.degrees" });
        }
        let mut deg = s.parse::<f64>().unwrap_or(f64::NAN) * if neg { -1.0 } else { 1.0 };
        if role == "direction" {
            deg += rot;
        }
        return json!({ "value": deg * std::f64::consts::PI / 180.0 });
    }
    let Some(mm_per_pt) = cal_mm_per_pt.filter(|m| *m > 0.0) else {
        return json!({ "error": "sketch.err.scale" });
    };
    let mm = parse_length(&s, cal_unit);
    let Some(mm) = mm.filter(|m| *m > 0.0) else {
        return json!({ "error": "sketch.err.length" });
    };
    json!({ "value": (if neg { -mm } else { mm }) / mm_per_pt })
}

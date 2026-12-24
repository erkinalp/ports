//! cam-kin.js — tool directions and rotary-axis kinematics for PartCraft's CAM (DOM-free; a leaf module), the part
//! slice PAR-003 needs of it: the kinematics list, the tool direction `{tilt, turn}` (degrees in the setup's work
//! frame: tilt from the setup's tool axis (+Z), turn about it; 0 = leaning towards +X, 90 = towards +Y), its matrix
//! `Q = Rz(turn)·Ry(tilt)` (columns are the tilted frame's X, Y, Z in the work frame, so work = Q·local and local = Qᵀ·work;
//! both frames share the work origin), [`orient_from_vector`], [`orient_key`] and [`is_tilted`]. The rotary-axis angle
//! solver (`solveAngles`, `headMatrix`, `vectorOf`, `outputTransform`, `keepsZ`, `kinMessage`) is below: the angles a
//! machine must be told to put the tool along a unit vector, the head rotation for angles as written, where a work-frame
//! point lands in the written frame, and the refusal in words. The `orientKey` / `f3` helpers keep the JS's rounding.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;

const DEG: f64 = std::f64::consts::PI / 180.0;
/// The rotary kinematics a machine may have: none, one about X, one about Y, A carried by C, B carried by C.
pub const KINEMATICS: [&str; 5] = ["none", "a", "b", "ac", "bc"];
/// How a machine carries its rotary axes: the table or the head.
pub const ROTARY_IN: [&str; 2] = ["table", "head"];
/// The identity matrix.
pub const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// `mulMV(M, v)`.
pub fn mul_mv(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}
/// `mulTV(M, v)`: Mᵀ · v.
pub fn mul_tv(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
    ]
}
/// `mulMM(A, B)`.
pub fn mul_mm(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}
/// `transpose(M)`.
pub fn transpose(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = m[j][i];
        }
    }
    out
}
/// `rotX(a)`.
pub fn rot_x(a: f64) -> [[f64; 3]; 3] {
    let (c, s) = (js::cos(a), js::sin(a));
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
/// `rotY(a)`.
pub fn rot_y(a: f64) -> [[f64; 3]; 3] {
    let (c, s) = (js::cos(a), js::sin(a));
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
/// `rotZ(a)`.
pub fn rot_z(a: f64) -> [[f64; 3]; 3] {
    let (c, s) = (js::cos(a), js::sin(a));
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// `isTilted(o)`: a tool direction off the setup's axis.
pub fn is_tilted(o: Option<&Value>) -> bool {
    o.filter(|v| jv::truthy(Some(v))).and_then(|v| v.get("tilt")).and_then(|x| jv::as_num(Some(x))).is_some_and(|t| t.abs() > 1e-9)
}

/// `orientMatrix(o)`: Q = Rz(turn·DEG)·Ry(tilt·DEG); the identity for no direction.
pub fn orient_matrix(o: Option<&Value>) -> [[f64; 3]; 3] {
    let Some(v) = o.filter(|v| jv::truthy(Some(v))) else { return IDENTITY };
    mul_mm(rot_z(jv::n(v, "turn") * DEG), rot_y(jv::n(v, "tilt") * DEG))
}

/// `toolVector(o)`: the tool direction from the tip towards the spindle.
pub fn tool_vector(o: Option<&Value>) -> [f64; 3] {
    let Some(v) = o.filter(|v| jv::truthy(Some(v))) else { return [0.0, 0.0, 1.0] };
    let tilt = jv::n(v, "tilt") * DEG;
    let turn = jv::n(v, "turn") * DEG;
    let st = js::sin(tilt);
    [st * js::cos(turn), st * js::sin(turn), js::cos(tilt)]
}

/// `orientFromVector(v)`: a unit vector → `{tilt, turn}` in degrees (turn 0 when the vector is the axis itself),
/// rounded to 1e-6°.
pub fn orient_from_vector(v: [f64; 3]) -> Value {
    let l = js::hypot3(v[0], v[1], v[2]);
    let l = if l != 0.0 { l } else { 1.0 };
    let k = js::max(-1.0, js::min(1.0, v[2] / l));
    let r6 = |x: f64| js::round(x * 1e6) / 1e6 + 0.0;
    let tilt = r6(js::acos(k) / DEG);
    let turn = if js::hypot2(v[0], v[1]) / l < 1e-9 { 0.0 } else { r6(js::atan2(v[1], v[0]) / DEG) };
    jv::obj(vec![("tilt", jv::num(tilt)), ("turn", jv::num(turn))])
}

/// `orientKey(o)`: the key a cache uses, '' for upright.
pub fn orient_key(o: Option<&Value>) -> String {
    if !is_tilted(o) {
        return String::new();
    }
    let v = o.unwrap_or(&Value::Null);
    let tilt = jv::n(v, "tilt");
    let turn = jv::n(v, "turn");
    format!("{}/{}", js::to_fixed(tilt, 6), js::to_fixed(((turn % 360.0) + 360.0) % 360.0, 6))
}

/// `KinError`: a kinematics refusal with its code and data.
#[derive(Clone, Debug)]
pub struct KinError {
    pub code: &'static str,
    pub data: Value,
}

impl KinError {
    fn new(code: &'static str, data: Value) -> Self {
        KinError { code, data }
    }
    fn empty(code: &'static str) -> Self {
        KinError { code, data: jv::obj(vec![]) }
    }
}

fn near(c: f64, prev: Option<f64>) -> f64 {
    match prev {
        None => c,
        Some(p) => c + 360.0 * js::round((p - c) / 360.0),
    }
}

/// `f3(v)`: a number rounded to 3 decimals, written as the JS number.
fn f3(v: f64) -> String {
    js::num_str(js::fixed_num(v, 3))
}

/// `solveAngles(machine, t, prev)`: the rotary positions (degrees, as the machine is to be told) that put the tool along
/// unit vector `t` (work frame). Returns `{a, b, c}` (null = no such axis); refuses with a [`KinError`]: `no_rotary` (a
/// tilted tool on a 3-axis machine), `plane` (a one-rotary machine cannot reach t), `tilt` (past tiltMax).
pub fn solve_angles(machine: &Value, t: [f64; 3], prev: Option<&Value>) -> Result<Value, KinError> {
    let kin = {
        let k = jv::s(machine, "kin");
        if k.is_empty() { "none" } else { k }
    };
    let [i, j, k] = t;
    let tilted = js::hypot2(i, j) > 1e-9 || k < 0.0;
    if kin == "none" {
        if tilted {
            return Err(KinError::empty("no_rotary"));
        }
        return Ok(jv::obj(vec![("a", Value::Null), ("b", Value::Null), ("c", Value::Null)]));
    }
    let sgn = if jv::s(machine, "rotaryIn") == "head" { 1.0 } else { -1.0 };
    let mut a: Option<f64> = None;
    let mut b: Option<f64> = None;
    let mut c: Option<f64> = None;
    let p = prev.filter(|v| jv::truthy(Some(v))).unwrap_or(&Value::Null);
    let pv = |name: &str| jv::as_num(p.get(name));
    let unsign = |v: Option<f64>| v.map(|x| x * sgn);
    if kin == "a" {
        if i.abs() > 1e-6 {
            return Err(KinError::new("plane", jv::obj(vec![("axis", "A".into()), ("plane", "YZ".into())])));
        }
        a = Some(near(js::atan2(-j, k) / DEG, unsign(pv("a"))));
    } else if kin == "b" {
        if j.abs() > 1e-6 {
            return Err(KinError::new("plane", jv::obj(vec![("axis", "B".into()), ("plane", "XZ".into())])));
        }
        b = Some(near(js::atan2(i, k) / DEG, unsign(pv("b"))));
    } else {
        let tilt = js::acos(js::max(-1.0, js::min(1.0, k))) / DEG;
        let max = jv::as_num(machine.get("tiltMax")).unwrap_or(110.0);
        if tilt > max + 1e-6 {
            return Err(KinError::new("tilt", jv::obj(vec![("tilt", jv::num(tilt)), ("max", jv::num(max))])));
        }
        let flat = js::hypot2(i, j) < 1e-9;
        let cv = if flat {
            unsign(pv("c")).unwrap_or(0.0)
        } else {
            let base = if kin == "ac" { js::atan2(i, -j) } else { js::atan2(j, i) };
            near(base / DEG, unsign(pv("c")))
        };
        if kin == "ac" {
            a = Some(tilt);
        } else {
            b = Some(tilt);
        }
        c = Some(cv);
    }
    let r6 = |v: Option<f64>| match v {
        None => Value::Null,
        Some(x) => jv::num(js::round(x * sgn * 1e6) / 1e6 + 0.0),
    };
    Ok(jv::obj(vec![("a", r6(a)), ("b", r6(b)), ("c", r6(c))]))
}

/// The head rotation H (H·ez = the tool direction) for angles as written on this machine.
pub fn head_matrix(machine: &Value, ang: &Value) -> [[f64; 3]; 3] {
    let sgn = if jv::s(machine, "rotaryIn") == "head" { 1.0 } else { -1.0 };
    let deg = |name: &str| jv::as_num(ang.get(name)).unwrap_or(0.0) * sgn * DEG;
    let (a, b, c) = (deg("a"), deg("b"), deg("c"));
    match jv::s(machine, "kin") {
        "a" => rot_x(a),
        "b" => rot_y(b),
        "ac" => mul_mm(rot_z(c), rot_x(a)),
        "bc" => mul_mm(rot_z(c), rot_y(b)),
        _ => IDENTITY,
    }
}

/// What the tool direction is for angles as written (the check of [`solve_angles`]).
pub fn vector_of(machine: &Value, ang: &Value) -> [f64; 3] {
    mul_mv(head_matrix(machine, ang), [0.0, 0.0, 1.0])
}

/// Where a work-frame point lands in the coordinates the program is written in (tcp: the work coordinates themselves; a
/// table machine without it: the point as the turned table carries it, R·(p − pivot) + pivot, R = Hᵀ) → `(M, d)`:
/// out = M·p + d. A head machine without tool-tip control is refused (`head_needs_tcp`).
pub fn output_transform(machine: &Value, ang: &Value) -> Result<([[f64; 3]; 3], [f64; 3]), KinError> {
    if jv::truthy(machine.get("tcp")) || {
        let k = jv::s(machine, "kin");
        k.is_empty() || k == "none"
    } {
        return Ok((IDENTITY, [0.0, 0.0, 0.0]));
    }
    if jv::s(machine, "rotaryIn") == "head" {
        return Err(KinError::empty("head_needs_tcp"));
    }
    let r = transpose(head_matrix(machine, ang));
    let pv = match machine.get("pivot").filter(|v| jv::truthy(Some(v))) {
        Some(v) => {
            let a = jv::arr(Some(v));
            let g = |i: usize| a.get(i).and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
            [g(0), g(1), g(2)]
        }
        None => [0.0, 0.0, 0.0],
    };
    let rp = mul_mv(r, pv);
    Ok((r, [pv[0] - rp[0], pv[1] - rp[1], pv[2] - rp[2]]))
}

/// Is M a turn about Z only (so XY arcs stay XY arcs and holes stay along Z)?
pub fn keeps_z(m: [[f64; 3]; 3]) -> bool {
    (m[2][2] - 1.0).abs() < 1e-9
}

/// A kinematics refusal ([`KinError`]) in words.
pub fn kin_message(e: &KinError) -> String {
    let d = &e.data;
    match e.code {
        "no_rotary" => t("mfg.kin.no_rotary", &[]),
        "plane" => t("mfg.kin.plane", &[("axis", F::S(jv::s(d, "axis").to_string())), ("plane", F::S(jv::s(d, "plane").to_string()))]),
        "tilt" => t("mfg.kin.tilt", &[("tilt", F::S(f3(jv::n(d, "tilt")))), ("max", F::S(f3(jv::n(d, "max"))))]),
        "head_needs_tcp" => t("mfg.kin.head_needs_tcp", &[]),
        code => code.to_string(),
    }
}

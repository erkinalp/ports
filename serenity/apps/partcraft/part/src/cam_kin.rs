//! cam-kin.js — tool directions and rotary-axis kinematics for PartCraft's CAM (DOM-free; a leaf module), the part
//! slice PAR-003 needs of it: the kinematics list, the tool direction `{tilt, turn}` (degrees in the setup's work
//! frame: tilt from the setup's tool axis (+Z), turn about it; 0 = leaning towards +X, 90 = towards +Y), its matrix
//! `Q = Rz(turn)·Ry(tilt)` (columns are the tilted frame's X, Y, Z in the work frame, so work = Q·local and local = Qᵀ·work;
//! both frames share the work origin), [`orient_from_vector`], [`orient_key`] and [`is_tilted`]. The rotary-axis angle
//! solver (`solveAngles`, `headMatrix`, `vectorOf`, `outputTransform`, `keepsZ`, `kinMessage`) remains for a later slice.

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

//! viewcube.js — the pure helpers of the view cube (0.14; DOM-free). Ported so far: `basis(view)`, `slerpView(a, b, t)`
//! and `viewAngle(a, b)` (the camera-frame turn helpers `named_views::blend_frame` needs). The targets, compass, ring and
//! UI parts of viewcube.js are still open.

use crate::js;
use crate::jv;
use crate::vec::{self as v, V3};
use serde_json::Value;

fn as_vec3(v: Option<&Value>) -> V3 {
    let a = jv::arr(v);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}

fn norm(a: V3) -> V3 {
    let l = js::hypot3(a[0], a[1], a[2]);
    if l > 1e-12 { v::mul(a, 1.0 / l) } else { [0.0, 0.0, 0.0] }
}

fn mul(a: V3, s: f64) -> V3 {
    v::mul(a, s)
}

/// `basis(view)` → `{ r, u, d }` (right, up, depth axes of a view frame).
pub fn basis(view: &Value) -> Value {
    let dir = as_vec3(view.get("dir"));
    let d = norm(dir);
    let up = match view.get("up").filter(|x| jv::truthy(Some(x))) {
        Some(u) => as_vec3(Some(u)),
        None => [0.0, 0.0, 1.0],
    };
    let mut r = v::cross(d, up);
    if js::hypot3(r[0], r[1], r[2]) < 1e-9 {
        r = v::cross(d, if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] });
    }
    let r = norm(r);
    let u = v::cross(r, d);
    jv::obj(vec![("r", jv::nums(&r)), ("u", jv::nums(&u)), ("d", jv::nums(&d))])
}

fn frame_quat(view: &Value) -> [f64; 4] {
    let b = basis(view);
    let r = as_vec3(b.get("r"));
    let u = as_vec3(b.get("u"));
    let d = as_vec3(b.get("d"));
    let m = [r, u, mul(d, -1.0)];
    let (m00, m11, m22) = (m[0][0], m[1][1], m[2][2]);
    let tr = m00 + m11 + m22;
    if tr > 0.0 {
        let s = js::sqrt(tr + 1.0) * 2.0;
        [(m[1][2] - m[2][1]) / s, (m[2][0] - m[0][2]) / s, (m[0][1] - m[1][0]) / s, s / 4.0]
    } else if m00 > m11 && m00 > m22 {
        let s = js::sqrt(1.0 + m00 - m11 - m22) * 2.0;
        [s / 4.0, (m[1][0] + m[0][1]) / s, (m[2][0] + m[0][2]) / s, (m[1][2] - m[2][1]) / s]
    } else if m11 > m22 {
        let s = js::sqrt(1.0 + m11 - m00 - m22) * 2.0;
        [(m[1][0] + m[0][1]) / s, s / 4.0, (m[2][1] + m[1][2]) / s, (m[2][0] - m[0][2]) / s]
    } else {
        let s = js::sqrt(1.0 + m22 - m00 - m11) * 2.0;
        [(m[2][0] + m[0][2]) / s, (m[2][1] + m[1][2]) / s, s / 4.0, (m[0][1] - m[1][0]) / s]
    }
}

fn qrot(q: [f64; 4], x: V3) -> V3 {
    let (qx, qy, qz, w) = (q[0], q[1], q[2], q[3]);
    let t = mul(v::cross([qx, qy, qz], x), 2.0);
    v::add(v::add(x, mul(t, w)), v::cross([qx, qy, qz], t))
}

/// `slerpView(a, b, t)`: the view frame part-way (eased) from a to b, turning along the shortest rotation.
pub fn slerp_view(a: &Value, b: &Value, t: f64) -> Value {
    let s = if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        t * t * (3.0 - 2.0 * t)
    };
    let qa = frame_quat(a);
    let mut qb = frame_quat(b);
    let mut c = qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3];
    if c < 0.0 {
        qb = qb.map(|x| -x);
        c = -c;
    }
    let (mut k0, mut k1) = (1.0 - s, s);
    if c < 0.9995 {
        let th = js::acos(js::min(1.0, c));
        let sn = js::sin(th);
        k0 = js::sin((1.0 - s) * th) / sn;
        k1 = js::sin(s * th) / sn;
    }
    let mut q = [qa[0] * k0 + qb[0] * k1, qa[1] * k0 + qb[1] * k1, qa[2] * k0 + qb[2] * k1, qa[3] * k0 + qb[3] * k1];
    let ql = js::hypot(&q);
    q = q.map(|x| x / ql);
    let dir = norm(mul(qrot(q, [0.0, 0.0, 1.0]), -1.0));
    let up = norm(qrot(q, [0.0, 1.0, 0.0]));
    jv::obj(vec![("dir", jv::nums(&dir)), ("up", jv::nums(&up))])
}

/// `viewAngle(a, b)`: the angle (radians) between two view frames.
pub fn view_angle(a: &Value, b: &Value) -> f64 {
    let qa = frame_quat(a);
    let qb = frame_quat(b);
    let c = (qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3]).abs();
    2.0 * js::acos(js::min(1.0, c))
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
    fn f(dir: [f64; 3], up: [f64; 3]) -> Value {
        json!({"dir": dir, "up": up})
    }

    #[test]
    fn viewcube_and_blend_frame_match_the_js_under_node() {
        // the hashes of `node tests/asm_viewcube_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let frames = [
            f([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            f([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            f([0.0, 0.0, 1.0], [0.0, 0.0, 1.0]),
            f([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            f([1.0, 1.0, 1.0], [0.0, 0.0, 1.0]),
            f([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            f([0.7071067811865476, 0.0, 0.7071067811865476], [0.0, 1.0, 0.0]),
        ];
        let basis = Value::Array(frames.iter().map(basis).collect());
        check("basis", &basis, "90d5c211274abe68");
        let slerp = Value::Array(vec![
            slerp_view(&frames[0], &frames[1], -0.5),
            slerp_view(&frames[0], &frames[1], 0.0),
            slerp_view(&frames[0], &frames[1], 0.25),
            slerp_view(&frames[0], &frames[1], 0.5),
            slerp_view(&frames[0], &frames[1], 1.0),
            slerp_view(&frames[0], &frames[1], 1.5),
            slerp_view(&frames[2], &frames[4], 0.5),
            slerp_view(&frames[5], &frames[0], 0.5),
            slerp_view(&frames[6], &frames[6], 0.3),
            slerp_view(&frames[0], &frames[0], 0.5),
            slerp_view(&frames[1], &frames[6], 0.75),
        ]);
        check("slerp", &slerp, "8d4bc668970d49e9");
        let angle = Value::Array(vec![
            jv::num(view_angle(&frames[0], &frames[1])),
            jv::num(view_angle(&frames[0], &frames[5])),
            jv::num(view_angle(&frames[0], &frames[0])),
            jv::num(view_angle(&frames[2], &frames[4])),
        ]);
        check("angle", &angle, "2dd48ce329a66ded");
        let a = json!({"dir": [1, 0, 0], "up": [0, 0, 1], "target": [0, 0, 0], "half": 50});
        let b = json!({"dir": [0, 1, 0], "up": [0, 1, 0], "target": [10, -20, 30], "half": 20});
        let c = json!({"dir": [0, 0, 1], "up": [0, 0, 1], "target": [1, 2, 3], "half": 10});
        let d = json!({"dir": [-1, 0, 0], "up": [0, 0, 1], "target": [4, 5, 6], "half": 10});
        let blend = Value::Array(vec![
            crate::named_views::blend_frame(&a, &b, -0.5),
            crate::named_views::blend_frame(&a, &b, 0.0),
            crate::named_views::blend_frame(&a, &b, 0.25),
            crate::named_views::blend_frame(&a, &b, 0.5),
            crate::named_views::blend_frame(&a, &b, 0.75),
            crate::named_views::blend_frame(&a, &b, 1.0),
            crate::named_views::blend_frame(&a, &b, 2.0),
            crate::named_views::blend_frame(&c, &d, 0.5),
        ]);
        check("blend", &blend, "dd6afa23c63f728d");
        let cams = [
            json!({"eye": [10, 20, 30], "target": [0, 0, 0], "up": [0, 0, 1], "half": 50}),
            json!({"eye": [0, 0, 0], "target": [0, 1, 0], "up": [0, 0, 1], "half": 20}),
            json!({"eye": [3, 4, 5], "target": [-1, -2, -3], "up": [1, 0, 0], "half": 7}),
        ];
        let cf = Value::Array(cams.iter().map(crate::named_views::cam_frame).collect());
        check("camFrameRound", &cf, "b98925eece8baacf");
        assert!(bad.is_empty(), "{bad:?}");
    }
}

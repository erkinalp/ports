/// TakeoffCraft's arc segments for runs / areas / cut-outs (`takeoffcraft/app/arcmethods.js` over the shared
/// `cc_markup::arcs_lib`): the arc starts at the run's last point, the answers so far are sheet points `{x, y}` or
/// numbers, and the result is the new end point and the bulge on the last point (`geom.bulge_through`). Everything is
/// solved in the frame the person sees (`sg` = handedness: +1 or -1 when the sheet is mirrored).
pub mod tkarc {
    use cc_markup::arcs_lib;
    use cc_takeoff::geom::{P, bulge_through, dist};
    use serde_json::{Value, json};

    /// The ten methods in menu order.
    pub const METHOD_ORDER: [&str; 10] = ["3P", "SCE", "SCA", "SCL", "SEA", "SED", "SER", "CSE", "CSA", "CSL"];
    /// The steps a click or typed number gives a value (not a point).
    pub fn scalar(role: &str) -> bool {
        matches!(role, "angle" | "length" | "direction" | "radius")
    }

    /// `handedness(linear)` (the view matrix's first four numbers): +1 when CCW in sheet units looks CCW on screen.
    pub fn handedness(linear: &[f64; 4]) -> f64 {
        if linear[0] * linear[3] - linear[1] * linear[2] < 0.0 { 1.0 } else { -1.0 }
    }

    /// The roles after the start (the run's last point is the start).
    pub fn asks(id: &str) -> Vec<&'static str> {
        arcs_lib::roles_of(id).iter().copied().filter(|r| *r != "start").collect()
    }

    /// `nextRole(id, got)`: the step the arc waits for, or None once every input is in.
    pub fn next_role(id: &str, got: &[Value]) -> Option<&'static str> {
        asks(id).get(got.len()).copied()
    }

    fn flip(p: &P, sg: f64) -> Value {
        json!({ "x": p.x, "y": sg * p.y })
    }

    fn flip_val(v: &Value, sg: f64) -> Value {
        match v {
            Value::Object(o) => json!({
                "x": o.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
                "y": sg * o.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
            }),
            other => other.clone(),
        }
    }

    /// The inputs for arcs.js in ROLES order, in the seen frame, as far as `got` goes.
    fn vector(id: &str, last: &P, got: &[Value], sg: f64) -> Value {
        let mut out: Vec<Value> = Vec::new();
        let mut g = 0usize;
        for role in arcs_lib::roles_of(id) {
            if *role == "start" {
                out.push(flip(last, sg));
            } else if let Some(v) = got.get(g) {
                g = g.saturating_add(1);
                out.push(if v.is_number() { v.clone() } else { flip_val(v, sg) });
            } else {
                break;
            }
        }
        Value::Array(out)
    }

    /// One arc segment as the run stores it: the other end, a point between, the bulge from `last`.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Seg {
        pub end: P,
        pub mid: P,
        pub b: f64,
    }

    fn to_p(v: &Value, sg: f64) -> Option<P> {
        let o = v.as_object()?;
        Some(P::new(o.get("x")?.as_f64()?, sg * o.get("y")?.as_f64()?))
    }

    /// The arc (seen frame) as a segment from `last`: `{ ok, end, mid, b }` or an error code.
    fn segment(arc: &Value, last: &P, sg: f64) -> Result<Seg, String> {
        let three = arcs_lib::three_points(arc);
        let arr = three.as_array().cloned().unwrap_or_default();
        let [Some(mut s), Some(m), Some(mut e)] =
            [arr.first().and_then(|v| to_p(v, sg)), arr.get(1).and_then(|v| to_p(v, sg)), arr.get(2).and_then(|v| to_p(v, sg))]
        else {
            return Err("line".into());
        };
        if dist(&e, last) < dist(&s, last) {
            std::mem::swap(&mut s, &mut e);
        }
        let r = arc.get("r").and_then(Value::as_f64).unwrap_or(0.0);
        if dist(last, &e) < 1e-9 * (1.0 + r) {
            return Err("same".into());
        }
        let b = bulge_through(last, &m, &e);
        if b != 0.0 && b.is_finite() { Ok(Seg { end: e, mid: m, b }) } else { Err("line".into()) }
    }

    /// All inputs are in: the arc as `Ok(Seg)` or an error code (`same`, `line`, `chord`, `angle`, `direction`,
    /// `radius`, `incomplete`).
    pub fn finish(id: &str, last: &P, got: &[Value], sg: f64) -> Result<Seg, String> {
        if next_role(id, got).is_some() {
            return Err("incomplete".into());
        }
        let r = arcs_lib::solve(id, &vector(id, last, got, sg), None);
        if let Some(err) = r.get("error").and_then(Value::as_str) {
            return Err(err.to_string());
        }
        match r.get("arc") {
            Some(arc) => segment(arc, last, sg),
            None => Err("line".into()),
        }
    }

    /// The arc while the last input follows the pointer at `cursor`; None while earlier inputs are still missing.
    pub fn preview(id: &str, last: &P, got: &[Value], cursor: &P, sg: f64) -> Option<Seg> {
        if next_role(id, got).is_some() || got.len() + 1 != asks(id).len() {
            return None;
        }
        let r = arcs_lib::drag(id, &vector(id, last, got, sg), &flip(cursor, sg), None);
        let arc = r.get("arc")?;
        segment(arc, last, sg).ok()
    }

    /// A click at `p` for the step `role`: the point as it is, or the pointer's meaning (angle, distance, direction).
    pub fn click_value(id: &str, last: &P, got: &[Value], p: &P, sg: f64) -> Value {
        let Some(role) = next_role(id, got) else {
            return json!({ "x": p.x, "y": p.y });
        };
        if !scalar(role) {
            return json!({ "x": p.x, "y": p.y });
        }
        arcs_lib::pointer_value(id, &vector(id, last, got, sg), &flip(p, sg), None)
    }

    fn parse_degrees(s: &str) -> Option<f64> {
        let t = cc_markup::js::trim(s);
        let b = t.as_bytes();
        let mut i = 0usize;
        let mut sign = 1.0;
        if b.get(i) == Some(&b'+') {
            i += 1;
        } else if b.get(i) == Some(&b'-') {
            sign = -1.0;
            i += 1;
        }
        let ds = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        let mut digits = i - ds;
        if b.get(i) == Some(&b'.') {
            i += 1;
            let fs = i;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            digits += i - fs;
        }
        if digits == 0 {
            return None;
        }
        let num = t.get(..i)?;
        while b.get(i).is_some_and(|c| c.is_ascii_whitespace()) {
            i += 1;
        }
        let rest = t.get(i..).unwrap_or("").to_lowercase();
        if !matches!(rest.as_str(), "" | "°" | "deg" | "degree" | "degrees") {
            return None;
        }
        let v: f64 = num.parse().ok()?;
        Some(sign * v)
    }

    /// Typed text for an angle / direction / length / radius (degrees; the sheet's calibrated units).
    pub fn typed_value(role: &str, text: &str, ft_per_unit: Option<f64>, linear: &[f64; 4]) -> Result<f64, &'static str> {
        let s = text.trim().replace(['\u{2212}', '\u{2013}', '\u{2014}'], "-");
        if role == "angle" || role == "direction" {
            let deg = parse_degrees(&s).ok_or("arc.err.num")?;
            let rad = deg * std::f64::consts::PI / 180.0;
            if role == "angle" {
                return Ok(rad);
            }
            let u = cc_takeoff::typein::screen_dir(linear, rad.cos(), rad.sin()).ok_or("typein.err.read")?;
            return Ok((handedness(linear) * u.y).atan2(u.x));
        }
        if role == "length" || role == "radius" {
            let k = ft_per_unit.filter(|k| *k > 0.0).ok_or("typein.err.noscale")?;
            let ft = cc_takeoff::typein::signed_length(&s).ok_or("typein.err.read")?;
            if ft == 0.0 || !ft.is_finite() {
                return Err("typein.err.read");
            }
            return Ok(ft / k);
        }
        Err("typein.err.read")
    }
}

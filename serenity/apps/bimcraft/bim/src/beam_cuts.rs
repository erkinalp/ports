//! beam-cuts.js (MW.271) — beams cut back at columns: where a beam's centre line lies inside a column's outline
//! (round or rotated rectangle, height range already checked by the caller), the solid's stretches along the beam
//! with a gap at each face (the project's cut switch and per-end overrides, never no beam), and ends that stop just
//! short of a column face. Pure: no IFC, no DOM (the JavaScript 0.14.0 `app/beam-cuts.js`).

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]

pub const NEAR: f64 = 300.0;
const EPS: f64 = 0.5;

/// A column in plan (mm): its centre, shape ("round" or "rect"), width (round: diameter), depth and rotation (degrees).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Column {
    pub at: [f64; 2],
    pub shape: String,
    pub width: f64,
    pub depth: f64,
    pub angle: f64,
}

impl Column {
    pub fn round(x: f64, y: f64, width: f64) -> Column {
        Column { at: [x, y], shape: "round".into(), width, depth: 0.0, angle: 0.0 }
    }
    pub fn rect(x: f64, y: f64, width: f64, depth: f64, angle: f64) -> Column {
        Column { at: [x, y], shape: "rect".into(), width, depth, angle }
    }
}

/// `columnSpan(a, b, column)`: where line a→b (mm from a, may lie outside 0..L) is inside the column's outline.
pub fn column_span(a: [f64; 2], b: [f64; 2], c: &Column) -> Option<[f64; 2]> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    if !(l > 0.0) {
        return None;
    }
    let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    let rel = [a[0] - c.at[0], a[1] - c.at[1]];
    if c.shape == "round" {
        let r = c.width / 2.0;
        let along = rel[0] * u[0] + rel[1] * u[1];
        let h = along * along - (rel[0] * rel[0] + rel[1] * rel[1] - r * r);
        if !(h > 0.0) {
            return None;
        }
        let s = h.sqrt();
        if 2.0 * s < EPS {
            return None;
        }
        return Some([-along - s, -along + s]);
    }
    let ang = c.angle * std::f64::consts::PI / 180.0;
    let (sin, cos) = ang.sin_cos();
    let o = [rel[0] * cos + rel[1] * sin, -rel[0] * sin + rel[1] * cos];
    let d = [u[0] * cos + u[1] * sin, -u[0] * sin + u[1] * cos];
    let mut lo = f64::NEG_INFINITY;
    let mut hi = f64::INFINITY;
    for (i, half) in [(0usize, c.width / 2.0), (1usize, c.depth / 2.0)] {
        if d[i].abs() < 1e-12 {
            if o[i].abs() > half {
                return None;
            }
            continue;
        }
        let t0 = (-half - o[i]) / d[i];
        let t1 = (half - o[i]) / d[i];
        lo = lo.max(t0.min(t1));
        hi = hi.min(t0.max(t1));
    }
    if hi - lo < EPS { None } else { Some([lo, hi]) }
}

/// `beamPieces(a, b, columns, { cut, gap, cutA, cutB })`: the solid's stretches along the beam.
pub fn beam_pieces(a: [f64; 2], b: [f64; 2], columns: &[Column], cut: bool, gap: f64, cut_a: &str, cut_b: &str) -> Vec<[f64; 2]> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let mut out: Vec<[f64; 2]> = Vec::new();
    for c in columns {
        let Some([s0, s1]) = column_span(a, b, c) else { continue };
        if s1 < -EPS || s0 > l + EPS {
            continue;
        }
        let at_a = s0 <= EPS;
        let at_b = s1 >= l - EPS;
        let wanted = if at_a || at_b {
            (at_a && (cut_a == "on" || (cut_a != "off" && cut))) || (at_b && (cut_b == "on" || (cut_b != "off" && cut)))
        } else {
            cut
        };
        if wanted {
            out.push([s0 - gap, s1 + gap]);
        }
    }
    out.sort_by(|p, q| crate::js::num_cmp(p[0], q[0]));
    let mut pieces: Vec<[f64; 2]> = Vec::new();
    let mut from = 0.0f64;
    for [s0, s1] in out {
        if s0 - from >= 1.0 {
            pieces.push([from, s0.min(l) - from]);
        }
        from = from.max(s1);
    }
    if l - from >= 1.0 {
        pieces.push([from, l - from]);
    }
    let kept: Vec<[f64; 2]> = pieces.into_iter().filter(|p| p[1] >= 1.0).collect();
    if kept.is_empty() { vec![[0.0, l]] } else { kept }
}

/// A beam end that stops just short of a column face (`nearMiss`).
#[derive(Debug, Clone, PartialEq)]
pub struct NearMiss {
    pub end: &'static str,
    pub column: Column,
    pub short: f64,
}

/// `nearMiss(a, b, columns, reach)`: ends within `reach` of a column face, not touching.
pub fn near_miss(a: [f64; 2], b: [f64; 2], columns: &[Column], reach: f64) -> Vec<NearMiss> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let mut out: Vec<NearMiss> = Vec::new();
    for end in ["a", "b"] {
        let mut best: Option<NearMiss> = None;
        let mut touching = false;
        for c in columns {
            let Some(sp) = column_span(a, b, c) else { continue };
            let at = if end == "a" { 0.0 } else { l };
            if at >= sp[0] - 1.0 && at <= sp[1] + 1.0 {
                touching = true;
                break;
            }
            let short = if end == "a" { -sp[1] } else { sp[0] - l };
            if short > 1.0 && short <= reach && best.as_ref().is_none_or(|b| short < b.short) {
                best = Some(NearMiss { end: if end == "a" { "a" } else { "b" }, column: c.clone(), short });
            }
        }
        if !touching {
            if let Some(m) = best {
                out.push(m);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value as J, json};

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    fn jnum(x: f64) -> J {
        if x.is_finite() && x == x.trunc() && x.abs() < 9e15 {
            J::from(x as i64)
        } else {
            serde_json::Number::from_f64(x).map(J::Number).unwrap_or(J::Null)
        }
    }
    fn rnd(x: f64, y: f64, w: f64) -> Column {
        Column::round(x, y, w)
    }
    fn rect(x: f64, y: f64, w: f64, d: f64, angle: f64) -> Column {
        Column::rect(x, y, w, d, angle)
    }
    fn spans_json(v: Vec<Option<[f64; 2]>>) -> J {
        J::Array(
            v.into_iter()
                .map(|p| match p {
                    Some(q) => J::Array(vec![jnum(q[0]), jnum(q[1])]),
                    None => J::Null,
                })
                .collect(),
        )
    }
    fn pieces_json(v: Vec<Vec<[f64; 2]>>) -> J {
        J::Array(v.into_iter().map(|p| J::Array(p.into_iter().map(|q| J::Array(vec![jnum(q[0]), jnum(q[1])])).collect())).collect())
    }

    #[test]
    fn beam_cuts_match_the_js_oracle() {
        let o = j(include_str!("beam_cuts_oracle.json"));
        assert_eq!(jnum(NEAR), o["near"]);
        let a = [0.0, 0.0];
        let b = [6000.0, 0.0];
        let columns = vec![
            rect(1000.0, 0.0, 400.0, 400.0, 0.0),
            rnd(3000.0, 0.0, 500.0),
            rect(3000.0, 1000.0, 300.0, 300.0, 0.0),
            rect(4500.0, 0.0, 200.0, 600.0, 90.0),
            rect(5900.0, 50.0, 300.0, 300.0, 0.0),
        ];
        assert_eq!(
            spans_json(vec![
                column_span(a, b, &rect(1000.0, 0.0, 400.0, 400.0, 0.0)),
                column_span(a, b, &rnd(3000.0, 0.0, 500.0)),
                column_span(a, b, &rect(3000.0, 1000.0, 300.0, 300.0, 0.0)),
                column_span(a, b, &rect(4500.0, 0.0, 200.0, 600.0, 90.0)),
                column_span(a, b, &rect(4500.0, 0.0, 200.0, 600.0, 0.0)),
                column_span(a, b, &rnd(3000.0, 300.0, 500.0)),
                column_span(a, b, &rnd(0.0, 0.0, 100.0)),
                column_span([0.0, 0.0], [0.0, 0.0], &rnd(0.0, 0.0, 100.0)),
                column_span([500.0, -1000.0], [500.0, 1000.0], &rect(500.0, 0.0, 200.0, 400.0, 45.0)),
                column_span([0.0, 0.0], [1000.0, 0.0], &rect(2000.0, 0.0, 200.0, 200.0, 0.0)),
                column_span([0.0, 0.0], [1000.0, 0.0], &rnd(2000.0, 0.0, 50.0)),
            ]),
            o["spans"]
        );
        assert_eq!(
            pieces_json(vec![
                beam_pieces(a, b, &columns, true, 0.0, "", ""),
                beam_pieces(a, b, &columns, true, 25.0, "", ""),
                beam_pieces(a, b, &columns, false, 0.0, "", ""),
                beam_pieces(a, b, &columns, false, 0.0, "on", ""),
                beam_pieces(a, b, &columns, true, 0.0, "off", ""),
                beam_pieces(a, b, &columns, true, 0.0, "", "off"),
                beam_pieces(a, b, &columns, false, 0.0, "", "on"),
                beam_pieces([0.0, 0.0], [1000.0, 0.0], &[rect(500.0, 0.0, 400.0, 400.0, 0.0)], true, 0.0, "", ""),
                beam_pieces([0.0, 0.0], [1000.0, 0.0], &[rect(500.0, 0.0, 2000.0, 2000.0, 0.0)], true, 0.0, "", ""),
                beam_pieces([0.0, 0.0], [1000.0, 0.0], &[], true, 0.0, "", ""),
                beam_pieces([0.0, 0.0], [0.0, 0.0], &[], false, 0.0, "", ""),
            ]),
            o["pieces"]
        );
        let nm = |v: Vec<NearMiss>| -> J { J::Array(v.iter().map(|m| json!([m.end, jnum(m.short)])).collect()) };
        assert_eq!(
            J::Array(vec![
                nm(near_miss(a, b, &[rect(6200.0, 0.0, 300.0, 300.0, 0.0), rnd(-250.0, 0.0, 500.0)], NEAR)),
                nm(near_miss(a, b, &[rect(6001.0, 0.0, 300.0, 300.0, 0.0)], NEAR)),
                nm(near_miss(a, b, &[rect(7000.0, 0.0, 300.0, 300.0, 0.0)], NEAR)),
                nm(near_miss(
                    a,
                    b,
                    &[rect(6150.0, 0.0, 300.0, 300.0, 0.0), rect(6200.0, 0.0, 300.0, 300.0, 0.0), rnd(-230.0, 0.0, 500.0)],
                    NEAR
                )),
                nm(near_miss(a, b, &[], 500.0)),
                nm(near_miss(a, b, &[rect(6500.0, 0.0, 300.0, 300.0, 0.0)], 400.0)),
            ]),
            o["nearMiss"]
        );
    }
}

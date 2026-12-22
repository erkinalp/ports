//! frame/frame-chart.js (0.9 SU.1056) — the small SVG charts of the dynamic analysis blocks: one axis, thin 2 px
//! lines, horizontal bars with a rounded data end anchored to the baseline, a recessive grid, ink-coloured text and
//! the series colour from the panel's accent (`--fa-chart-*` CSS variables with fallbacks); DOM-free, returns an
//! SVG string. `lineChart`, `barChart`, `thin` (at most n points, keeping min/max of each stretch)
//! (the JavaScript 0.14.0 `app/frame/frame-chart.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use serde_json::Value as J;

use crate::js::{self, num_str, str_num, to_fixed};

fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}

/// `esc(s)`: `& < > "` escaped.
fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// `(v).toExponential(1)`: `1.2e+3`, `1.0e-3` (a spec gap: ties round as Rust's formatter rounds them).
fn exp1(v: f64) -> String {
    if v == 0.0 {
        return "0.0e+0".to_string();
    }
    if !v.is_finite() {
        return if v.is_nan() {
            "NaN".to_string()
        } else if v > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let s = format!("{v:.1e}");
    let (m, e) = match s.split_once('e') {
        Some((m, e)) => (m, e),
        None => (s.as_str(), "0"),
    };
    let exp: i32 = e.parse().unwrap_or(0);
    format!("{m}e{}{}", if exp >= 0 { "+" } else { "-" }, exp.abs())
}

/// `fmt(v)`: small/negative-zero numbers to 3 decimals, very large or tiny ones in exponent form.
fn fmt(v: f64) -> String {
    if v.abs() >= 1000.0 || (v.abs() < 0.01 && v != 0.0) { exp1(v) } else { num_str(js::round(v * 1000.0) / 1000.0) }
}

/// `nice(lo, hi, n)`: rounded axis bounds and tick values.
pub fn nice(lo: f64, hi: f64, n: f64) -> (f64, f64, Vec<f64>) {
    let mut hi = hi;
    if !(hi > lo) {
        hi = lo + 1.0;
    }
    let raw = (hi - lo) / n;
    let p = 10f64.powf(raw.log10().floor());
    let f = raw / p;
    let step = if f < 1.5 {
        1.0
    } else if f < 3.0 {
        2.0
    } else if f < 7.0 {
        5.0
    } else {
        10.0
    } * p;
    let a = (lo / step).floor() * step;
    let b = (hi / step).ceil() * step;
    let mut t: Vec<f64> = Vec::new();
    let mut v = a;
    while v <= b + step * 1e-9 && t.len() < 10000 {
        if v.abs() < step * 1e-9 {
            t.push(0.0);
        } else {
            t.push(v);
        }
        v += step;
    }
    (a, b, t)
}

/// `lineChart({ title, xLabel, yLabel, pts, marks, w, h })`: the SVG text (empty when fewer than two finite points).
pub fn line_chart(o: &J) -> String {
    let title = sval(o.get("title"));
    let x_label = sval(o.get("xLabel"));
    let y_label = sval(o.get("yLabel"));
    let w = o.get("w").and_then(J::as_f64).unwrap_or(560.0);
    let h = o.get("h").and_then(J::as_f64).unwrap_or(240.0);
    let mut pts: Vec<[f64; 2]> = Vec::new();
    if let Some(arr) = o.get("pts").and_then(J::as_array) {
        for p in arr {
            let Some(pa) = p.as_array() else { continue };
            let (Some(x), Some(y)) = (pa.first().and_then(J::as_f64), pa.get(1).and_then(J::as_f64)) else { continue };
            if x.is_finite() && y.is_finite() {
                pts.push([x, y]);
            }
        }
    }
    if pts.len() < 2 {
        return String::new();
    }
    let (ml, mr, mt, mb) = (56.0f64, 12.0f64, 22.0f64, 40.0f64);
    let ww = w - ml - mr;
    let hh = h - mt - mb;
    let min_x = pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    let max_x = pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    let min_y = pts.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let max_y = pts.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    let (x0, x1, x_ticks) = nice(min_x, max_x, 5.0);
    let (y0, y1, y_ticks) = nice(0.0f64.min(min_y), 0.0f64.max(max_y), 5.0);
    let x_of = |v: f64| ml + (v - x0) / (x1 - x0) * ww;
    let y_of = |v: f64| mt + hh - (v - y0) / (y1 - y0) * hh;
    let mut s = format!(
        "<svg class=\"fa-chart\" role=\"img\" viewBox=\"0 0 {} {}\" aria-label=\"{}\" xmlns=\"http://www.w3.org/2000/svg\">",
        num_str(w),
        num_str(h),
        esc(&title)
    );
    s.push_str(&format!("<title>{}</title>", esc(&title)));
    for v in &y_ticks {
        s.push_str(&format!(
            "<line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"var(--fa-chart-grid,#8883)\" stroke-width=\"1\"/><text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-size=\"11\" fill=\"var(--fa-chart-ink,currentColor)\">{}</text>",
            num_str(ml),
            num_str(w - mr),
            to_fixed(y_of(*v), 1),
            to_fixed(y_of(*v), 1),
            num_str(ml - 6.0),
            to_fixed(y_of(*v) + 4.0, 1),
            fmt(*v)
        ));
    }
    for v in &x_ticks {
        s.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"var(--fa-chart-ink,currentColor)\">{}</text>",
            to_fixed(x_of(*v), 1),
            num_str(h - mb + 16.0),
            fmt(*v)
        ));
    }
    s.push_str(&format!(
        "<line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"var(--fa-chart-ink,currentColor)\" stroke-opacity=\".5\" stroke-width=\"1\"/>",
        num_str(ml),
        num_str(w - mr),
        to_fixed(y_of(0.0), 1),
        to_fixed(y_of(0.0), 1)
    ));
    let pts_s: Vec<String> = pts.iter().map(|p| format!("{},{}", to_fixed(x_of(p[0]), 1), to_fixed(y_of(p[1]), 1))).collect();
    s.push_str(&format!(
        "<polyline fill=\"none\" stroke=\"var(--fa-chart-series,#2f6fed)\" stroke-width=\"2\" stroke-linejoin=\"round\" stroke-linecap=\"round\" points=\"{}\"/>",
        pts_s.join(" ")
    ));
    if let Some(marks) = o.get("marks").and_then(J::as_array) {
        for m in marks {
            let ma = m.as_array();
            let x = ma.and_then(|a| a.first()).map(|v| js_number(Some(v))).unwrap_or(f64::NAN);
            let y = ma.and_then(|a| a.get(1)).map(|v| js_number(Some(v))).unwrap_or(f64::NAN);
            let label = ma.and_then(|a| a.get(2)).map(|v| sval(Some(v))).unwrap_or_default();
            s.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"var(--fa-chart-series,#2f6fed)\" stroke=\"var(--fa-chart-bg,#fff)\" stroke-width=\"2\"><title>{}</title></circle>",
                to_fixed(x_of(x), 1),
                to_fixed(y_of(y), 1),
                esc(&label)
            ));
        }
    }
    s.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"var(--fa-chart-ink,currentColor)\">{}</text>",
        num_str(ml + ww / 2.0),
        num_str(h - 4.0),
        esc(&x_label)
    ));
    let mid_y = mt + hh / 2.0;
    s.push_str(&format!(
        "<text x=\"12\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"var(--fa-chart-ink,currentColor)\" transform=\"rotate(-90 12 {})\">{}</text>",
        num_str(mid_y),
        num_str(mid_y),
        esc(&y_label)
    ));
    s.push_str("</svg>");
    s
}

/// `barChart({ title, xLabel, bars, w, h })`: horizontal bars, one per story (empty when there are no bars).
pub fn bar_chart(o: &J) -> String {
    let title = sval(o.get("title"));
    let x_label = sval(o.get("xLabel"));
    let w = o.get("w").and_then(J::as_f64).unwrap_or(560.0);
    let bars: Vec<(String, f64)> = o
        .get("bars")
        .and_then(J::as_array)
        .map(|a| a.iter().map(|b| (sval(b.get("label")), js_number(b.get("value")))).collect())
        .unwrap_or_default();
    if bars.is_empty() {
        return String::new();
    }
    let row_h = 26.0f64;
    let (ml, mr, mt) = (92.0f64, 14.0f64, 10.0f64);
    let h_rows = bars.len() as f64 * row_h;
    let m_b = 38.0f64;
    let hh = match o.get("h").and_then(J::as_f64) {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => h_rows + mt + m_b,
    };
    let ww = w - ml - mr;
    let max_v = bars.iter().map(|b| b.1).fold(f64::NEG_INFINITY, f64::max).max(1e-12);
    let (x0, x1, x_ticks) = nice(0.0, max_v, 4.0);
    let x_of = |v: f64| ml + (v - x0) / (x1 - x0) * ww;
    let mut s = format!(
        "<svg class=\"fa-chart\" role=\"img\" viewBox=\"0 0 {} {}\" aria-label=\"{}\" xmlns=\"http://www.w3.org/2000/svg\"><title>{}</title>",
        num_str(w),
        num_str(hh),
        esc(&title),
        esc(&title)
    );
    for v in &x_ticks {
        s.push_str(&format!(
            "<line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"var(--fa-chart-grid,#8883)\" stroke-width=\"1\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"var(--fa-chart-ink,currentColor)\">{}</text>",
            to_fixed(x_of(*v), 1),
            to_fixed(x_of(*v), 1),
            num_str(mt),
            num_str(mt + h_rows),
            to_fixed(x_of(*v), 1),
            num_str(mt + h_rows + 15.0),
            fmt(*v)
        ));
    }
    for (i, (label, value)) in bars.iter().enumerate() {
        let y = mt + i as f64 * row_h + 4.0;
        let wd = 1.0f64.max(x_of(*value) - ml);
        let cut = 0.0f64.max(wd - 4.0);
        s.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-size=\"11\" fill=\"var(--fa-chart-ink,currentColor)\">{}</text>",
            num_str(ml - 6.0),
            num_str(y + 11.0),
            esc(label)
        ));
        s.push_str(&format!(
            "<path d=\"M{},{}h{}a4,4 0 0 1 4,4v10a4,4 0 0 1 -4,4h-{}z\" fill=\"var(--fa-chart-series,#2f6fed)\"><title>{}</title></path>",
            num_str(ml),
            num_str(y),
            to_fixed(cut, 1),
            to_fixed(cut, 1),
            esc(&format!("{label}: {}", fmt(*value)))
        ));
    }
    s.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"var(--fa-chart-ink,currentColor)\">{}</text>",
        num_str(ml + ww / 2.0),
        num_str(hh - 4.0),
        esc(&x_label)
    ));
    s.push_str("</svg>");
    s
}

/// `thin(xs, ys, n)`: at most n points of a long series (min and max of each stretch kept, so peaks survive).
pub fn thin(xs: &[f64], ys: &[f64], n: usize) -> Vec<[f64; 2]> {
    let len = ys.len();
    if len <= n {
        return (0..len).map(|i| [xs[i], ys[i]]).collect();
    }
    let mut out: Vec<[f64; 2]> = Vec::new();
    let step = len as f64 / (n as f64 / 2.0);
    let mut a = 0.0f64;
    let mut guard = 0usize;
    while a < len as f64 && guard < len * 4 + 16 {
        guard += 1;
        let lo = a.floor() as usize;
        let hi = ((a + step).floor() as usize).min(len);
        if lo >= len {
            break;
        }
        let mut imin = lo;
        let mut imax = lo;
        for i in lo..hi {
            if ys[i] < ys[imin] {
                imin = i;
            }
            if ys[i] > ys[imax] {
                imax = i;
            }
        }
        let pair = if imin < imax { [imin, imax] } else { [imax, imin] };
        for i in pair {
            out.push([xs[i], ys[i]]);
        }
        a += step;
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
    fn pair_json(v: Vec<[f64; 2]>) -> J {
        J::Array(v.into_iter().map(|p| J::Array(vec![jnum(p[0]), jnum(p[1])])).collect())
    }

    #[test]
    fn frame_charts_match_the_js_oracle() {
        let o = j(include_str!("frame_chart_oracle.json"));
        let pts = json!([[0, 0], [0.5, 1.23], [1, 3.4567], [2, 0.5], [3, -1.2], [4, 0.0001], [5, 1234.5]]);
        let line = line_chart(
            &json!({"title": "Drift <top> & \"x\"", "xLabel": "Mode", "yLabel": "Period (s)", "pts": pts, "marks": [[1, 3.4567, "T1 <crit>"], [2, 0.5]]}),
        );
        assert_eq!(line, o["line"].as_str().unwrap_or(""));
        let small = line_chart(&json!({"title": "Small", "xLabel": "x", "yLabel": "y", "pts": [[0, 1], [1, null]], "marks": []}));
        assert_eq!(small, o["lineSmall"].as_str().unwrap_or(""));
        let custom = line_chart(&json!({"title": "T", "xLabel": "X", "yLabel": "Y", "pts": [[0, 0], [1, 1]], "w": 300, "h": 120}));
        assert_eq!(custom, o["lineCustom"].as_str().unwrap_or(""));
        let neg = line_chart(&json!({"title": "Neg", "xLabel": "X", "yLabel": "Y", "pts": [[-2, -5], [0, 0], [2, 5]]}));
        assert_eq!(neg, o["lineNeg"].as_str().unwrap_or(""));
        let bars = bar_chart(
            &json!({"title": "Story drift", "xLabel": "Drift (mm)", "bars": [{"label": "Roof", "value": 12.34}, {"label": "L2", "value": 0}, {"label": "<1>", "value": 1234.5}]}),
        );
        assert_eq!(bars, o["bars"].as_str().unwrap_or(""));
        assert_eq!(bar_chart(&json!({"title": "None", "xLabel": "x", "bars": []})), o["barsEmpty"].as_str().unwrap_or(""));
        assert_eq!(
            bar_chart(&json!({"title": "B", "xLabel": "x", "bars": [{"label": "A", "value": 1}], "w": 400, "h": 200})),
            o["barsH"].as_str().unwrap_or("")
        );
        let xs: Vec<f64> = (0..10).map(|i| i as f64 * 0.5).collect();
        let ys = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0, 5.0, 3.0];
        assert_eq!(pair_json(thin(&xs, &ys, 10)), o["thinShort"]);
        assert_eq!(pair_json(thin(&xs, &ys, 20)), o["thinShort2"]);
        let xs100: Vec<f64> = (0..100).map(|i| i as f64).collect();
        let ys100: Vec<f64> = (0..100).map(|i| (i as f64 / 3.0).sin() * 100.0).collect();
        assert_eq!(pair_json(thin(&xs100, &ys100, 20)), o["thinLong"]);
        let xs50: Vec<f64> = (0..50).map(|i| i as f64).collect();
        let ys50: Vec<f64> = (0..50).map(|i| ((i % 7) * (i % 3)) as f64).collect();
        assert_eq!(pair_json(thin(&xs50, &ys50, 12)), o["thinLong2"]);
    }
}

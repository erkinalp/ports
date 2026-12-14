//! congestion.js — the rebar congestion map of a pad footing (0.8 round 2, EG.74). No DOM.
//!
//!   `congestion(footing, opts)` → map      a grid over the footing's plan: how tight the opening is for concrete to get down at each cell
//!   `congestionProblems(map, { label, id })` → [problem]   the footing's worst place, in the shared Problems shape
//!
//! The opening at a point is the narrowest free gap in any one layer of steel the concrete passes down through: between the bars along x (the
//! bottom layer), between the bars along y (the next), between the starters' hook legs on top, each with the starters, which stand in all of them.
//! Concrete moves sideways between the layers, so gaps are not added up across them. The cell's value is `need / opening`. Over 1 means concrete (and its vibrator) will not
//! pass freely. What counts as `need`: ACI 318-19 25.2.1, the clear spacing between parallel bars is at least the greater of 25 mm, db and,
//! when an aggregate size is given, 4/3 of it (26.4.2.1(a)(3)); bars of BS 4449 sets use EN 1992-1-1 8.2: db, aggregate + 5 mm, 20 mm. A vibrator
//! diameter, when given, raises `need` to it. Both are inputs the person gives: DetailCraft does not know the mix or the pump.

use crate::i18n::{F, t};
use crate::js::{max, min, round};
use crate::rebar::{Bar, Footing, bar, hook_leg, layout};
use serde_json::{Value, json};

/// The options the map takes (all optional; a missing or zero cell picks the automatic size).
#[derive(Clone, Copy, Debug, Default)]
pub struct Opts {
    pub aggregate: f64,
    pub vibrator: f64,
    pub cell: f64,
}

/// A bar or a starter hook leg as a rectangle in the footing's local plan (x along L, y along B).
#[derive(Clone, Debug, PartialEq)]
pub struct BarRect {
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The worst free cell of the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worst {
    pub x: f64,
    pub y: f64,
    pub ratio: f64,
    pub opening: f64,
}

/// The congestion map (`congestion()`'s return).
#[derive(Clone, Debug)]
pub struct CongestionMap {
    pub cols: usize,
    pub rows: usize,
    pub cell: f64,
    pub x0: f64,
    pub y0: f64,
    pub values: Vec<f64>,
    pub opening: Vec<f64>,
    pub need: f64,
    pub worst: Worst,
    pub over: usize,
    pub share: f64,
    pub bars: Vec<BarRect>,
    pub aggregate: f64,
    pub vibrator: f64,
}

/// The clear spacing a bar of this size asks for between parallel bars (mm).
pub fn clear_need(bar: &Bar, aggregate: f64) -> f64 {
    let agg = if aggregate == 0.0 || aggregate.is_nan() { 0.0 } else { aggregate };
    if bar.set == "bs" {
        max(max(bar.db, if agg != 0.0 { agg + 5.0 } else { 0.0 }), 20.0)
    } else {
        max(max(25.4, bar.db), if agg != 0.0 { agg * 4.0 / 3.0 } else { 0.0 })
    }
}

/// The free interval containing `at` among blocking intervals [a, b] on a line from lo to hi. Returns its length (0 when `at` is inside a bar).
fn gap_at(at: f64, intervals: &[[f64; 2]], lo: f64, hi: f64) -> f64 {
    let mut left = lo;
    let mut right = hi;
    for [a, b] in intervals {
        if at >= *a && at <= *b {
            return 0.0;
        }
        if *b <= at && *b > left {
            left = *b;
        }
        if *a >= at && *a < right {
            right = *a;
        }
    }
    max(0.0, right - left)
}

fn through(bars: &[BarRect], kinds: &[&str], y: f64) -> Vec<[f64; 2]> {
    bars.iter().filter(|r| kinds.contains(&r.kind) && y >= r.y && y <= r.y + r.h).map(|r| [r.x, r.x + r.w]).collect()
}
fn through_y(bars: &[BarRect], kinds: &[&str], x: f64) -> Vec<[f64; 2]> {
    bars.iter().filter(|r| kinds.contains(&r.kind) && x >= r.x && x <= r.x + r.w).map(|r| [r.y, r.y + r.h]).collect()
}

/// `congestion(footing, opts)`.
pub fn congestion(f: &Footing, opts: Opts) -> Result<CongestionMap, String> {
    let c = f.mat.cover;
    let bx = bar(&f.mat.bar_x).ok_or_else(|| t("rebar.err.bar-size", &[]))?;
    let by = bar(&f.mat.bar_y).ok_or_else(|| t("rebar.err.bar-size", &[]))?;
    let (l, b) = (f.l, f.b);
    // bars as rectangles in the footing's local plan (x along L, y along B), centre 0,0
    let mut bars: Vec<BarRect> = Vec::new();
    let (lx_n, lx_spacing) = layout(b - 2.0 * c - bx.db, f.mat.s_x);
    let lx_n_i = usize::try_from(cc_civil::js::i64_of(lx_n).unwrap_or(0)).unwrap_or(0);
    for i in 0..lx_n_i {
        let y = -b / 2.0 + c + bx.db / 2.0 + (i as f64) * lx_spacing;
        bars.push(BarRect { kind: "x", x: -l / 2.0 + c, y: y - bx.db / 2.0, w: l - 2.0 * c, h: bx.db });
    }
    let (ly_n, ly_spacing) = layout(l - 2.0 * c - by.db, f.mat.s_y);
    let ly_n_i = usize::try_from(cc_civil::js::i64_of(ly_n).unwrap_or(0)).unwrap_or(0);
    for i in 0..ly_n_i {
        let x = -l / 2.0 + c + by.db / 2.0 + (i as f64) * ly_spacing;
        bars.push(BarRect { kind: "y", x: x - by.db / 2.0, y: -b / 2.0 + c, w: by.db, h: b - 2.0 * c });
    }
    let mut starter: Option<&'static Bar> = None;
    if f.starters.on {
        let s = &f.starters;
        let sb = bar(&s.bar).ok_or_else(|| t("rebar.err.starter-size", &[]))?;
        starter = Some(sb);
        let nx = usize::try_from(cc_civil::js::i64_of(s.nx).unwrap_or(0)).unwrap_or(0);
        let ny = usize::try_from(cc_civil::js::i64_of(s.ny).unwrap_or(0)).unwrap_or(0);
        for i in 0..nx {
            for j in 0..ny {
                let fi = i as f64;
                let fj = j as f64;
                let px = (fi - (s.nx - 1.0) / 2.0) * s.sx;
                let py = (fj - (s.ny - 1.0) / 2.0) * s.sy;
                bars.push(BarRect { kind: "starter", x: px - sb.db / 2.0, y: py - sb.db / 2.0, w: sb.db, h: sb.db });
                if s.hook {
                    // the hook points outward along x (or y when the bar is further out that way)
                    let along_x = px.abs() >= py.abs() || (px.abs() < 1e-9 && py.abs() < 1e-9);
                    let leg = hook_leg(sb);
                    if along_x {
                        let dir = if px >= 0.0 { 1.0 } else { -1.0 };
                        bars.push(BarRect {
                            kind: "hook",
                            x: if dir > 0.0 { px } else { px - leg },
                            y: py - sb.db / 2.0,
                            w: leg,
                            h: sb.db,
                        });
                    } else {
                        let dir = if py >= 0.0 { 1.0 } else { -1.0 };
                        bars.push(BarRect {
                            kind: "hook",
                            x: px - sb.db / 2.0,
                            y: if dir > 0.0 { py } else { py - leg },
                            w: sb.db,
                            h: leg,
                        });
                    }
                }
            }
        }
    }
    let aggregate = if opts.aggregate.is_nan() { 0.0 } else { opts.aggregate };
    let vibrator = if opts.vibrator.is_nan() { 0.0 } else { opts.vibrator };
    // what the concrete needs: the biggest clear-spacing rule among the bars in the footing, or the vibrator
    let need = max(
        max(max(vibrator, clear_need(bx, aggregate)), max(clear_need(by, aggregate), starter.map_or(0.0, |sb| clear_need(sb, aggregate)))),
        0.0,
    );
    let auto_cell = max(10.0, (max_of2(l, b) / 160.0 / 5.0).ceil() * 5.0);
    let cell_opt = if opts.cell == 0.0 || opts.cell.is_nan() { auto_cell } else { opts.cell };
    let cell = max(5.0, cell_opt);
    let cols = max(1.0, round(l / cell));
    let rows = max(1.0, round(b / cell));
    let cols_i = usize::try_from(cc_civil::js::i64_of(cols).unwrap_or(1)).unwrap_or(1).max(1);
    let rows_i = usize::try_from(cc_civil::js::i64_of(rows).unwrap_or(1)).unwrap_or(1).max(1);
    let x0 = -l / 2.0;
    let y0 = -b / 2.0;
    let cw = l / (cols_i as f64);
    let ch = b / (rows_i as f64);
    let layer_y = ["x", "starter"];
    let layer_x = ["y", "starter"];
    let layer_h = ["hook", "starter"];
    let mut values = vec![0.0; cols_i.saturating_mul(rows_i)];
    let mut opening = vec![0.0; cols_i.saturating_mul(rows_i)];
    let mut worst = Worst { x: 0.0, y: 0.0, ratio: 0.0, opening: f64::INFINITY };
    let mut over = 0usize;
    let mut col_lists: Vec<(Vec<[f64; 2]>, Vec<[f64; 2]>)> = Vec::with_capacity(cols_i);
    for i in 0..cols_i {
        let x = x0 + ((i as f64) + 0.5) * cw;
        col_lists.push((through_y(&bars, &layer_y, x), through_y(&bars, &layer_h, x)));
    }
    for j in 0..rows_i {
        let y = y0 + ((j as f64) + 0.5) * ch;
        let row_x = through(&bars, &layer_x, y);
        let row_h = through(&bars, &layer_h, y);
        for i in 0..cols_i {
            let x = x0 + ((i as f64) + 0.5) * cw;
            let (cl_y, cl_h) = col_lists.get(i).map_or((Vec::new(), Vec::new()), |(a, b)| (a.clone(), b.clone()));
            let gap = min(
                min(gap_at(x, &row_x, -l / 2.0 + c, l / 2.0 - c), gap_at(y, &cl_y, -b / 2.0 + c, b / 2.0 - c)),
                min(gap_at(x, &row_h, -l / 2.0 + c, l / 2.0 - c), gap_at(y, &cl_h, -b / 2.0 + c, b / 2.0 - c)),
            );
            let k = j * cols_i + i;
            if let Some(slot) = opening.get_mut(k) {
                *slot = gap;
            }
            let ratio = if gap > 0.0 { need / gap } else { need / 0.5 }; // inside a bar: its own number, large
            if let Some(slot) = values.get_mut(k) {
                *slot = ratio;
            }
            if gap > 0.0 && ratio > 1.0 {
                over = over.saturating_add(1); // a cell inside a bar is a bar, not a tight opening
            }
            if gap > 0.0 && ratio > worst.ratio {
                worst = Worst { x, y, ratio, opening: gap };
            }
        }
    }
    let free = opening.iter().filter(|g| **g > 0.0).count();
    let share = if free > 0 { (over as f64) / (free as f64) } else { 0.0 };
    Ok(CongestionMap {
        cols: cols_i,
        rows: rows_i,
        cell: cw,
        x0,
        y0,
        values,
        opening,
        need,
        worst,
        over,
        share,
        bars,
        aggregate: if aggregate.is_nan() { 0.0 } else { aggregate },
        vibrator: if vibrator.is_nan() { 0.0 } else { vibrator },
    })
}

fn max_of2(a: f64, b: f64) -> f64 {
    max(a, b)
}

/// `tightShare(map)`: the share of the free cells that are too tight (cells inside a bar skipped).
pub fn tight_share(map: &CongestionMap) -> f64 {
    let mut free = 0usize;
    let mut tight = 0usize;
    for k in 0..map.values.len().min(map.opening.len()) {
        let Some(op) = map.opening.get(k) else { continue };
        if *op <= 0.0 {
            continue;
        }
        free = free.saturating_add(1);
        if map.values.get(k).is_some_and(|v| *v > 1.0) {
            tight = tight.saturating_add(1);
        }
    }
    if free > 0 { (tight as f64) / (free as f64) } else { 0.0 }
}

/// `heat(ratio)`: pale blue → yellow → red; the same ramp in light and dark pages.
pub fn heat(ratio: f64) -> [f64; 3] {
    let v = max(0.0, min(1.5, ratio)) / 1.5;
    let stops: [(f64, [f64; 3]); 4] =
        [(0.0, [226.0, 236.0, 247.0]), (0.5, [247.0, 213.0, 118.0]), (0.67, [236.0, 140.0, 70.0]), (1.0, [196.0, 48.0, 43.0])];
    for pair in stops.windows(2) {
        if let [(a, ac), (b, bc)] = pair
            && v <= *b
        {
            let k = (v - *a) / (*b - *a);
            let mut out = [0.0; 3];
            for ((slot, u), w) in out.iter_mut().zip(ac.iter()).zip(bc.iter()) {
                *slot = round(u + (w - u) * k);
            }
            return out;
        }
    }
    stops.last().map(|x| x.1).unwrap_or([0.0; 3])
}

/// `congestionProblems(map, { label, id })` — the footing's worst place, in the shared Problems shape.
pub fn congestion_problems(map: &CongestionMap, label: &str, id: &str) -> Vec<Value> {
    let share = tight_share(map);
    if map.worst.ratio <= 1.0 || share == 0.0 {
        return Vec::new();
    }
    let opening = round(map.worst.opening * 10.0) / 10.0;
    let need = round(map.need * 10.0) / 10.0;
    let pct = round(share * 100.0);
    let x = round(map.worst.x);
    let y = round(map.worst.y);
    let text = t(
        "cong.prob.tight",
        &[("mark", F::from(label)), ("opening", F::N(opening)), ("need", F::N(need)), ("pct", F::N(pct)), ("x", F::N(x)), ("y", F::N(y))],
    );
    let severity = if map.worst.opening < map.need / 2.0 { "error" } else { "warning" };
    vec![json!({
        "id": format!("cong:tight:{id}"),
        "code": "cong.tight",
        "severity": severity,
        "msg": { "key": "cong.prob.tight", "vars": { "mark": label, "opening": opening, "need": need, "pct": pct, "x": x, "y": y } },
        "text": text,
        "about": [{ "kind": "footing", "id": id, "label": label }],
        "source": { "kind": "engine", "name": "detailcraft.congestion" },
        "req": { "op": ">=", "value": need, "unit": "mm" },
        "found": { "value": opening, "unit": "mm" }
    })]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rebar::{clean_footing, footing_defaults};
    use serde_json::{Value, json};

    fn foot(patch: impl FnOnce(&mut Value)) -> Footing {
        let mut v = footing_defaults();
        patch(&mut v);
        clean_footing(&v).expect("footing")
    }
    fn near(a: f64, b: f64, e: f64) -> bool {
        (a - b).abs() <= e
    }

    #[test]
    fn clear_spacing_need() {
        let b5 = bar("#5").expect("#5");
        let b11 = bar("#11").expect("#11");
        let h16 = bar("H16").expect("H16");
        let h25 = bar("H25").expect("H25");
        assert!(near(clear_need(b5, 0.0), 25.4, 0.01));
        assert!(near(clear_need(b11, 0.0), 35.814, 0.01));
        assert!(near(clear_need(b5, 25.0), 33.33, 0.01));
        assert_eq!(clear_need(h16, 0.0), 20.0);
        assert_eq!(clear_need(h16, 20.0), 25.0);
        assert_eq!(clear_need(h25, 0.0), 25.0);
    }

    #[test]
    fn a_normal_mat_and_a_tight_mat() {
        let f0 = foot(|v| {
            v["starters"]["on"] = json!(false);
        });
        let m0 = congestion(&f0, Opts { cell: 10.0, ..Opts::default() }).expect("map");
        let (n, spacing) = layout(2000.0 - 150.0 - 15.875, 250.0);
        assert!(n > 2.0);
        let clear = spacing - 15.875;
        let mid = |j: f64| -1000.0 + 75.0 + 15.875 / 2.0 + (j + 0.5) * spacing;
        let at = |m: &CongestionMap, x: f64, y: f64| -> f64 {
            let i = ((x - m.x0) / m.cell).floor();
            let j = ((y - m.y0) / m.cell).floor();
            let idx = (j as usize) * m.cols + (i as usize);
            m.opening.get(idx).copied().unwrap_or(f64::NAN)
        };
        assert!(near(at(&m0, mid(3.0), mid(3.0)), clear, 1.5), "opening between four bars");
        assert!(m0.worst.ratio < 0.2 && m0.over == 0);
        assert!(congestion_problems(&m0, "F1", "f1").is_empty());
        assert_eq!(m0.need, 25.4);

        let f1 = foot(|v| {
            v["L"] = json!(800);
            v["B"] = json!(800);
            v["mat"]["barX"] = json!("#8");
            v["mat"]["barY"] = json!("#8");
            v["mat"]["sX"] = json!(50);
            v["mat"]["sY"] = json!(50);
            v["starters"]["on"] = json!(false);
        });
        let m1 = congestion(&f1, Opts { cell: 5.0, ..Opts::default() }).expect("map");
        assert!(m1.worst.ratio > 1.0 && m1.over > 0);
        let p1 = congestion_problems(&m1, "F1", "f1");
        assert_eq!(p1.len(), 1);
        let p = p1.first().expect("problem");
        assert_eq!(p.get("code").and_then(Value::as_str), Some("cong.tight"));
        assert_eq!(p.pointer("/about/0/kind").and_then(Value::as_str), Some("footing"));
        assert_eq!(p.pointer("/source/name").and_then(Value::as_str), Some("detailcraft.congestion"));
        assert_eq!(p.pointer("/req/value").and_then(Value::as_f64), Some(25.4));
        assert!(near(p.pointer("/found/value").and_then(Value::as_f64).unwrap_or(0.0), m1.worst.opening, 0.1));
    }

    #[test]
    fn aggregate_vibrator_starters_and_heat() {
        let f0 = foot(|v| {
            v["starters"]["on"] = json!(false);
        });
        let m0 = congestion(&f0, Opts { cell: 10.0, ..Opts::default() }).expect("map");
        let m2 = congestion(&f0, Opts { cell: 10.0, aggregate: 38.0, ..Opts::default() }).expect("map");
        assert!(near(m2.need, 50.67, 0.01));
        let m3 = congestion(&f0, Opts { cell: 10.0, vibrator: 60.0, ..Opts::default() }).expect("map");
        assert_eq!(m3.need, 60.0);
        assert!(m3.worst.ratio > m0.worst.ratio);
        let f2 = foot(|v| {
            v["L"] = json!(1500);
            v["B"] = json!(1500);
            v["starters"] = json!({ "on": true, "bar": "#11", "nx": 2, "ny": 2, "sx": 100, "sy": 100, "projection": 600, "hook": true });
        });
        let m4 = congestion(&f2, Opts { cell: 5.0, ..Opts::default() }).expect("map");
        let f3 = foot(|v| {
            v["L"] = json!(1500);
            v["B"] = json!(1500);
            v["starters"]["on"] = json!(false);
        });
        let m5 = congestion(&f3, Opts { cell: 5.0, ..Opts::default() }).expect("map");
        assert!(m4.worst.ratio > m5.worst.ratio);
        assert!(m4.worst.x.abs() < 400.0 && m4.worst.y.abs() < 400.0);
        assert_eq!(m4.bars.iter().filter(|b| b.kind == "starter").count(), 4);
        assert_eq!(m4.bars.iter().filter(|b| b.kind == "hook").count(), 4);
        assert_eq!(heat(0.0), [226.0, 236.0, 247.0]);
        assert_eq!(heat(1.5), [196.0, 48.0, 43.0]);
        assert_eq!(heat(9.0), [196.0, 48.0, 43.0]);
        let big = foot(|v| {
            v["L"] = json!(20000);
            v["B"] = json!(20000);
        });
        let mbig = congestion(&big, Opts::default()).expect("big map");
        assert!(mbig.cols <= 200 && mbig.rows <= 200);
    }
}

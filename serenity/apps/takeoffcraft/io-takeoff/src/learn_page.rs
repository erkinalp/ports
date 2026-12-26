//! The page side of the Learned dialog's "find a learned symbol" (`learn-ui.js` `find`): the symbol's template over
//! the open sheets at `learn::search_scales`, the matcher (`match.js` via `cc_takeoff::matcher`) over each page
//! rendered by `pdfread::render_ink`, every candidate a box in PDF user space and the spots an existing count mark of
//! the item already holds left out (`dup`, rejected). The review (the same Auto count bar) and the accept are
//! `cc-ui-egui`'s `takeofflearn`; the data is `cc_takeoff::learn`.
//!
//! `find_run` is the loop of `find(sym, all)` over `targets`: `searchScales(sym, ftPerUnit)` per sheet, a skip when
//! the page at that scale would pass 40 M pixels (`ac.skipped`), the default four right-angle rotations (the JS
//! `searchInWorker` passes no rotations), the `AC_FLOOR` floor, and `G.invert(transform)` to user space.

use std::sync::Arc;

use crate::pdfread::{self, PageInfo};
use cc_takeoff::geom::{P, point_in_polygon};
use cc_takeoff::jv;
use cc_takeoff::learn::{search_scales, unpack_template};
use cc_takeoff::matcher::{self, Img};
use serde_json::{Value, json};

/// The matcher's floor (`AC_FLOOR`): nothing under it is reported.
pub const FLOOR: f64 = 0.5;
/// A sheet whose raster at the symbol's size would pass this many pixels is not searched (as the JS).
pub const MAX_PIXELS: f64 = 40e6;
/// Most candidates a search keeps for review (the same cap Auto count takes; the JS has no cap).
pub const MAX_CANDS: usize = 20_000;
/// [`MAX_PIXELS`] as a count of pixels.
const MAX_PIXELS_N: usize = 40_000_000;

/// One sheet of the search: the open page's key, its page info, the file's bytes (opened on the search thread, as
/// `countall_page` does) and the sheet's scale in feet per PDF unit (`model.scaleOf(key)?.ftPerUnit`).
#[derive(Debug, Clone)]
pub struct FindSheet {
    pub key: String,
    pub info: PageInfo,
    pub bytes: Arc<Vec<u8>>,
    pub ft: Option<f64>,
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

/// The raw `{ w, h, data }` template of a learned symbol as the matcher takes it (`imgOf(tpl)`), None when damaged.
pub fn img_of(tpl: &Value) -> Option<Img> {
    let wf = tpl.get("w")?.as_f64()?;
    let hf = tpl.get("h")?.as_f64()?;
    if !(wf >= 1.0 && hf >= 1.0) || wf.fract() != 0.0 || hf.fract() != 0.0 || wf > 1e7 || hf > 1e7 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (w, h) = (wf as usize, hf as usize);
    if w == 0 || h == 0 || w.checked_mul(h).is_none_or(|n| n > MAX_PIXELS_N) {
        return None;
    }
    let arr = tpl.get("data")?.as_array()?;
    if arr.len() != w.saturating_mul(h) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    let data: Vec<f32> = arr.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect();
    Some(Img { data, w, h })
}

/// `find(sym, all)`: the learned symbol's template over `targets` in order. `state` is the takeoff (its count marks
/// of `item` on a sheet are the spots already counted), `item` the existing count item's id (None: the symbol's item
/// is not in this takeoff yet). → `{ matches: [{ score, sheet, bx: [x, y, w, h], center: [x, y], corners: [[x, y]; 4],
/// dup }], skipped, ms }`; a failure is the search's reason (the caller says `ac.failed`).
pub fn find_run(state: &Value, sym: &Value, item: Option<&str>, targets: &[FindSheet]) -> Result<Value, String> {
    let started = web_time::Instant::now();
    let tpl_v = unpack_template(sym.get("tpl").unwrap_or(&Value::Null));
    let tpl = img_of(&tpl_v).ok_or_else(|| "the learned symbol's template is damaged".to_string())?;
    let rotations = [0.0, 90.0, 180.0, 270.0];
    let all_marks = jv::arr(state.get("marks")).map_or(&[][..], Vec::as_slice);
    let mut matches: Vec<Value> = Vec::new();
    let mut skipped: usize = 0;
    for tg in targets {
        let doc = pdfread::open(&tg.bytes)?;
        let ft = tg.ft.unwrap_or(0.0);
        let ws = search_scales(sym, ft);
        let own: Vec<(f64, f64)> = if let Some(id) = item {
            all_marks
                .iter()
                .filter(|m| jv::str(m.get("item")) == Some(id) && jv::str(m.get("sheet")) == Some(tg.key.as_str()))
                .filter_map(|m| {
                    let p = jv::arr(m.get("pts"))?.first()?;
                    Some((num(p, "x")?, num(p, "y")?))
                })
                .collect()
        } else {
            Vec::new()
        };
        for wt in ws {
            if !(wt > 0.0) {
                continue;
            }
            if tg.info.width * tg.info.height * wt * wt > MAX_PIXELS {
                skipped = skipped.saturating_add(1);
                continue;
            }
            let src = pdfread::render_ink(&doc, tg.info.index, wt * tg.info.user_unit)?;
            let found = matcher::find_symbol(&src, &tpl, &rotations, FLOOR, matcher::BLUR, None, None).unwrap_or_default();
            let to_user = |x: f64, y: f64| {
                let (u, v) = pdfread::to_pdf(&tg.info.transform, x / wt, y / wt);
                [u, v]
            };
            for c in found {
                if matches.len() >= MAX_CANDS {
                    break;
                }
                let corners = [to_user(c.x, c.y), to_user(c.x + c.w, c.y), to_user(c.x + c.w, c.y + c.h), to_user(c.x, c.y + c.h)];
                let poly: Vec<P> = corners.iter().map(|q| P::new(q[0], q[1])).collect();
                let dup = own.iter().any(|&(x, y)| point_in_polygon(&P::new(x, y), &poly));
                let (bx0, by0) = corners.iter().fold((f64::INFINITY, f64::INFINITY), |(x, y), q| (x.min(q[0]), y.min(q[1])));
                let (bx1, by1) = corners.iter().fold((f64::NEG_INFINITY, f64::NEG_INFINITY), |(x, y), q| (x.max(q[0]), y.max(q[1])));
                matches.push(json!({
                    "score": c.score,
                    "sheet": tg.key,
                    "bx": [bx0, by0, bx1 - bx0, by1 - by0],
                    "center": to_user(c.x + c.w / 2.0, c.y + c.h / 2.0),
                    "corners": corners,
                    "dup": dup,
                }));
            }
        }
    }
    Ok(json!({ "matches": matches, "skipped": skipped, "ms": started.elapsed().as_secs_f64() * 1000.0 }))
}

/// The four corners of a candidate as `P`s (the review's click test).
pub fn corners_of(m: &Value) -> Vec<P> {
    jv::arr(m.get("corners"))
        .map_or_else(Vec::new, |l| l.iter().map(|c| P::new(num(c, "x").unwrap_or(0.0), num(c, "y").unwrap_or(0.0))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_template_is_refused_and_a_good_one_is_the_matcher_raster() {
        assert!(img_of(&json!({"w": 2, "h": 2, "data": [0.0, 1.0, 1.0, 0.0]})).is_some());
        assert!(img_of(&json!({"w": 2, "h": 2, "data": [0.0]})).is_none());
        assert!(img_of(&json!({"w": 0, "h": 0, "data": []})).is_none());
        assert!(img_of(&Value::Null).is_none());
    }

    #[test]
    fn search_scales_are_the_learned_ones() {
        let sym = json!({"px": 2.0, "ft": 1.0, "th": 0.75});
        assert_eq!(search_scales(&sym, 2.0), vec![4.0, 2.0]);
        assert_eq!(search_scales(&sym, 1.0), vec![2.0]);
        let none = json!({"px": 2.0, "ft": null});
        assert_eq!(search_scales(&none, 2.0), vec![2.0]);
    }
}

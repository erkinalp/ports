//! The page side of "Count everything" that needs the PDF (`countall-ui.js` `textPieces` / `readBox` and the
//! callbacks `runCountAll` takes: rasterize, unit, search). The UI session is `cc-ui-egui`'s `countall_ui`; the
//! legend reading and the matching are `cc_takeoff::legend` / `countall` / `matchbox`.
//!
//! - `text_pieces`: a page's positioned text (cc-io-markup's pdf.js-shaped `getTextContent` items) placed in the
//!   pixels of the viewport at a working scale.
//! - `read_box`: the legend inside a box in PDF user space: rasterize the page at the working scale, crop the box,
//!   group its text into rows (`group_labels`), read the symbols beside them (`read_legend`), and re-read once at the
//!   scale where the smallest symbol is about 18 px (`run_scale`) when the first pass is far from it.
//! - `run_job`: `runCountAll` over the open sheets with `pdfread::render_ink` / `render_ink`'s inverse viewport and
//!   `legend::search_sheet` (the worker's `searchSheet(img, jobs)` defaults: gate [0.4, 2.5], soften 1).

use crate::pdfread::{self, Doc, PageInfo};
use cc_io_markup::jsdoc::JsDoc;
use cc_takeoff::countall::{CountAll, MAX_PIXELS, run_count_all};
use cc_takeoff::i18n::t;
use cc_takeoff::legend::{group_labels, read_legend, run_scale, search_sheet};
use cc_takeoff::matchbox::{self, Raster};
use cc_takeoff::matcher::Img;
use serde_json::{Value, json};

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `affineMul(a, b)` (geom-vec.js): `a` applied after `b`, as pdf.js's `Util.transform`.
fn affine_mul(m1: &[f64; 6], m2: &[f64; 6]) -> [f64; 6] {
    [
        m1[0] * m2[0] + m1[2] * m2[1],
        m1[1] * m2[0] + m1[3] * m2[1],
        m1[0] * m2[2] + m1[2] * m2[3],
        m1[1] * m2[2] + m1[3] * m2[3],
        m1[0] * m2[4] + m1[2] * m2[5] + m1[4],
        m1[1] * m2[4] + m1[3] * m2[5] + m1[5],
    ]
}

/// The ink of a rendered page as the matcher's raster (pdfread's `Img` carries f32 values).
fn to_raster(img: &Img) -> Raster {
    Raster { w: img.w, h: img.h, data: img.data.iter().map(|x| f64::from(*x)).collect() }
}

/// One positioned text piece of a page in the pixels of its viewport at `w` px per display unit:
/// `{ str, x0, y0, x1, y1 }` (upright text only: a turned note is not a legend row), as `textPieces` in countall-ui.js.
/// `info.transform` is the scale-1 viewport (pdf.js at `scale: 1`), so the viewport at `w` is it scaled by `w`.
pub fn text_pieces(doc: &JsDoc, page: usize, info: &PageInfo, w: f64) -> Vec<Value> {
    let ti = info.transform;
    let vp = [ti[0] * w, ti[1] * w, ti[2] * w, ti[3] * w, ti[4] * w, ti[5] * w];
    let sx = (vp[0] * vp[0] + vp[1] * vp[1]).sqrt();
    let mut out = Vec::new();
    for it in cc_io_markup::text::text_content(doc, page) {
        if it.str.is_empty() || cc_m3d::js::trim(&it.str).is_empty() {
            continue;
        }
        let m = affine_mul(&vp, &it.transform);
        let h = (m[2] * m[2] + m[3] * m[3]).sqrt();
        let wid = it.width * sx;
        if m[1].abs() > 0.2 * m[0].abs() || !(h > 0.0) || !(wid > 0.0) {
            continue;
        }
        out.push(json!({
            "str": it.str, "x0": m[4], "y0": m[5] - h * 0.9, "x1": m[4] + wid, "y1": m[5] + h * 0.2,
        }));
    }
    out
}

/// The legend read from a box (user units `a`, `b` on the page `info`): the working scale, the box in its pixels, the
/// symbols (`entries`, as readLegend gives them with the JS's row ids) and the side the symbols sit on.
#[derive(Debug, Clone)]
pub struct ReadBox {
    pub w: f64,
    pub box_: Value,
    pub entries: Vec<Value>,
    pub side: String,
    /// the sheet (key) the legend was read on
    pub sheet: String,
}

/// `readBox(sheet, a, b)` (countall-ui.js): the box in user units → the ink cropped from the page rendered at the
/// working scale, the page's text pieces inside the box grouped into legend rows, `readLegend`, and one more pass at
/// the scale where the smallest symbol is about 18 px when the first pass is far from it.
pub fn read_box(doc: &Doc, info: &PageInfo, bytes: &[u8], sheet: &str, a: [f64; 2], b: [f64; 2]) -> Result<ReadBox, String> {
    let tr = info.transform;
    let corners = [[a[0], a[1]], [b[0], b[1]], [a[0], b[1]], [b[0], a[1]]];
    let ds: Vec<(f64, f64)> = corners.iter().map(|p| (tr[0] * p[0] + tr[2] * p[1] + tr[4], tr[1] * p[0] + tr[3] * p[1] + tr[5])).collect();
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for (x, y) in ds {
        x0 = x0.min(x);
        x1 = x1.max(x);
        y0 = y0.min(y);
        y1 = y1.max(y);
    }
    let cap = (MAX_PIXELS / (info.width * info.height)).sqrt();
    let mut w = 3.0f64.min(cap);
    let text_doc = JsDoc::open(bytes).map_err(|e| format!("{e:?}"))?;
    let mut last_why = t("eg67.err.none");
    for pass in 0..2 {
        let src = to_raster(&pdfread::render_ink(doc, info.index, w * info.user_unit)?);
        let px0 = (x0 * w).floor();
        let py0 = (y0 * w).floor();
        let pw = ((x1 - x0) * w).ceil();
        let ph = ((y1 - y0) * w).ceil();
        let ink = matchbox::crop(&src, px0, py0, pw, ph);
        if ink.w < 20 || ink.h < 20 {
            return Err(t("eg67.err.small"));
        }
        let pieces: Vec<Value> = text_pieces(&text_doc, info.index, info, w)
            .into_iter()
            .filter(|p| {
                let cx = (num(p, "x0") + num(p, "x1")) / 2.0;
                let cy = (num(p, "y0") + num(p, "y1")) / 2.0;
                cx >= px0 && cx <= px0 + pw && cy >= py0 && cy <= py0 + ph
            })
            .map(|p| {
                json!({
                    "str": p.get("str").cloned().unwrap_or(Value::Null),
                    "x0": num(&p, "x0") - px0, "x1": num(&p, "x1") - px0,
                    "y0": num(&p, "y0") - py0, "y1": num(&p, "y1") - py0,
                })
            })
            .collect();
        let labels = group_labels(&pieces);
        let read = read_legend(&ink, &labels, "auto");
        let ent = read.get("entries").and_then(Value::as_array).cloned().unwrap_or_default();
        if ent.is_empty() {
            last_why = t("eg67.err.none");
            return Err(last_why);
        }
        let boxes_: Vec<Value> = ent.iter().filter_map(|e| e.get("box").cloned()).collect();
        let f = run_scale(&boxes_, 18.0);
        let want = (w * f).min(cap);
        if pass == 0 && ((want / w - 1.0).abs() > 0.25) {
            w = want;
            continue;
        }
        let entries: Vec<Value> = ent
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let label = e.get("label").and_then(Value::as_str).unwrap_or("");
                let problem = e.get("problem").cloned().unwrap_or(Value::Null);
                let on = problem.is_null() || problem == Value::Bool(false);
                json!({
                    "id": format!("s{}", i + 1), "name": label, "label": label,
                    "tpl": e.get("tpl").cloned().unwrap_or(Value::Null),
                    "box": e.get("box").cloned().unwrap_or(Value::Null),
                    "problem": problem, "on": on,
                })
            })
            .collect();
        let side = read.get("side").and_then(Value::as_str).unwrap_or("").to_string();
        let box_ = json!({"x": px0, "y": py0, "w": pw, "h": ph});
        return Ok(ReadBox { w, box_, entries, side, sheet: sheet.to_string() });
    }
    Err(last_why)
}

/// One open sheet to count on: its key, page info, the PDF's bytes (opened on the working thread) and its scale.
pub struct SheetInput {
    pub key: String,
    pub info: PageInfo,
    pub bytes: std::sync::Arc<Vec<u8>>,
    pub ft: Option<f64>,
}

/// The JS `runCountAll({...})` over the window's open sheets and a legend session (rasterize/search/unit callbacks
/// over `pdfread`, `matchbox` and `legend::search_sheet`). Synchronous: the window runs it on a thread or inline.
pub fn run_job(
    entries: &[Value],
    w: f64,
    legend: &Value,
    any_angle: bool,
    sheets: &[SheetInput],
    on_progress: &dyn Fn(f64, &str),
) -> Result<Value, String> {
    // each PDF opened once, keyed by its bytes
    let mut docs: Vec<(std::sync::Arc<Vec<u8>>, Doc)> = Vec::new();
    for sh in sheets {
        if !docs.iter().any(|(b, _)| std::sync::Arc::ptr_eq(b, &sh.bytes)) {
            let d = pdfread::open(&sh.bytes)?;
            docs.push((std::sync::Arc::clone(&sh.bytes), d));
        }
    }
    let sheet_values: Vec<Value> = sheets.iter().map(|s| json!({"key": s.key, "width": s.info.width, "height": s.info.height})).collect();
    let ft_of = |k: &str| -> Option<f64> { sheets.iter().find(|s| s.key == k).and_then(|s| s.ft) };
    let find = |key: &str| -> Option<&SheetInput> { sheets.iter().find(|s| s.key == key) };
    let rasterize = |sh: &Value, wt: f64| -> Raster {
        let key = sh.get("key").and_then(Value::as_str).unwrap_or("");
        let Some(si) = find(key) else { return Raster::default() };
        let Some((_, d)) = docs.iter().find(|(b, _)| std::sync::Arc::ptr_eq(b, &si.bytes)) else { return Raster::default() };
        match pdfread::render_ink(d, si.info.index, wt * si.info.user_unit) {
            Ok(img) => to_raster(&img),
            Err(_) => Raster::default(),
        }
    };
    // `unit(s, wt)`: px on the sheet at `wt` → the PDF user point (the inverse of the sheet's viewport at scale 1)
    let unit = |sh: &Value, wt: f64, x: f64, y: f64| -> (f64, f64) {
        let key = sh.get("key").and_then(Value::as_str).unwrap_or("");
        match find(key) {
            Some(si) => pdfread::to_pdf(&si.info.transform, x / wt, y / wt),
            None => (x / wt, y / wt),
        }
    };
    // countall-worker.js: legend.js `searchSheet(img, jobs)` — its defaults gate [0.4, 2.5] and soften 1
    let search = |im: &Raster, jobs: &[Value]| -> Value { search_sheet(im, jobs, None, Some([0.4, 2.5]), 1) };
    let stop = || false;
    let t0 = web_time::Instant::now();
    let now = || t0.elapsed().as_secs_f64() * 1000.0;
    let c = CountAll {
        sheets: &sheet_values,
        entries,
        w,
        legend: Some(legend),
        ft_of: &ft_of,
        rasterize: &rasterize,
        unit: &unit,
        search: &search,
        on_progress,
        stop: &stop,
        any_angle,
        now_ms: &now,
        parallel: 1,
    };
    Ok(run_count_all(&c))
}

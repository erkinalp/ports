//! `ocr.js` — the words Tesseract read on a scanned page, placed on the sheet (0.7.1 71.10). No DOM.
//!
//! The page is drawn by pdf.js at about 300 dpi (`OCR_DPI`, `ocr_scale`), read by Tesseract, and two things come back:
//! the words with their boxes in the picture's pixels (`blocks`), and Tesseract's own text-only PDF page. Here:
//!   ocr_matrix(vpt, picW, picH, mediaW, mediaH) → the matrix that puts the text-only page on the sheet (PDF user space)
//!   ocr_items(blocks, vpt, min_conf) → pdf.js-like text items ({str, transform, width, height, hasEOL, ocr, conf}, user
//!                                   space) so the app's Find, auto-link and Select text use OCR words before the file is
//!                                   saved
//!   media_box(bytes)                → [w, h] of Tesseract's page
//!   has_text(items)                 → does the page already have text of its own (then it is skipped)
//!   lang_for(locale) / default_langs(locale) / clean_langs(list) → Tesseract language codes: English + the UI languages
//!   ocr_summary(items) / ocr_state(entries) / clean_ocr_state(list, nPages) → the status line and the saved OCR state
//! vpT = the pdf.js viewport transform the picture was drawn with (user space → picture pixels, y down).

use crate::geom::{Affine, apply, inv, mul};
use crate::js::{num_to_string, round, to_js_string};
use serde_json::{Map, Value, json};

/// Tesseract (tessdata_fast) code per interface language; English is always there.
pub fn ocr_langs() -> Value {
    json!({
        "en": "eng", "ar": "ara", "cs": "ces", "de": "deu", "es": "spa", "fr": "fra", "hi": "hin", "id": "ind",
        "it": "ita", "ja": "jpn", "ko": "kor", "nl": "nld", "pl": "pol", "pt": "por", "ru": "rus", "th": "tha",
        "tr": "tur", "uk": "ukr", "vi": "vie", "zh-Hans": "chi_sim", "zh-Hant": "chi_tra",
    })
}

pub const OCR_CODES: [&str; 21] = [
    "eng", "ara", "ces", "chi_sim", "chi_tra", "deu", "fra", "hin", "ind", "ita", "jpn", "kor", "nld", "pol", "por", "rus", "spa", "tha",
    "tur", "ukr", "vie",
];
pub const OCR_DPI: f64 = 300.0;

fn code_of(l: &str) -> Option<&'static str> {
    Some(match l {
        "en" => "eng",
        "ar" => "ara",
        "cs" => "ces",
        "de" => "deu",
        "es" => "spa",
        "fr" => "fra",
        "hi" => "hin",
        "id" => "ind",
        "it" => "ita",
        "ja" => "jpn",
        "ko" => "kor",
        "nl" => "nld",
        "pl" => "pol",
        "pt" => "por",
        "ru" => "rus",
        "th" => "tha",
        "tr" => "tur",
        "uk" => "ukr",
        "vi" => "vie",
        "zh-Hans" => "chi_sim",
        "zh-Hant" => "chi_tra",
        _ => return None,
    })
}

/// `langFor(locale)`: the Tesseract code for an interface language.
pub fn lang_for(locale: &str) -> &'static str {
    if let Some(c) = code_of(locale) {
        return c;
    }
    let lower = locale.to_ascii_lowercase();
    if lower.starts_with("zh-tw") || lower.starts_with("zh-hk") || lower.starts_with("zh-mo") {
        return "chi_tra";
    }
    let base = locale.split('-').next().unwrap_or("");
    code_of(base).unwrap_or("eng")
}

/// `defaultLangs(locale)`: the page language first, then English.
pub fn default_langs(locale: &str) -> Vec<&'static str> {
    let c = lang_for(locale);
    if c == "eng" { vec!["eng"] } else { vec![c, "eng"] }
}

/// `cleanLangs(list)`: known codes, no repeats, at most 3, never empty.
pub fn clean_langs(list: &Value) -> Vec<Value> {
    let mut out: Vec<String> = Vec::new();
    for c in list.as_array().cloned().unwrap_or_default() {
        if let Some(s) = c.as_str() {
            if OCR_CODES.contains(&s) && !out.iter().any(|x| x == s) && out.len() < 3 {
                out.push(s.to_string());
            }
        }
    }
    if out.is_empty() {
        out.push("eng".to_string());
    }
    out.into_iter().map(Value::from).collect()
}

/// `hasText(items)`: does the page already have text of its own (then it is skipped).
pub fn has_text(items: &Value) -> bool {
    items.as_array().cloned().unwrap_or_default().iter().any(|it| {
        let s = match it.get("str") {
            None | Some(Value::Null) => String::new(),
            Some(x) => to_js_string(x),
        };
        s.chars().any(|c| !c.is_whitespace())
    })
}

/// `ocrScale(w, h, { dpi, maxSide, maxPixels })`: the pdf.js scale: 300 dpi, at most 6000 px a side and 36 megapixels.
pub fn ocr_scale(w: f64, h: f64, dpi: f64, max_side: f64, max_pixels: f64) -> f64 {
    let mut s = dpi / 72.0;
    s = s.min(max_side / w.max(h).max(1.0));
    s = s.min((max_pixels / (1.0f64).max(w * h)).sqrt());
    s.max(0.05)
}

/// `ocrScale` with the defaults (300 dpi, 6000 a side, 36 MP).
pub fn ocr_scale_default(w: f64, h: f64) -> f64 {
    ocr_scale(w, h, OCR_DPI, 6000.0, 36e6)
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}

fn ws(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' || c == 0x0b || c == 0x0c
}

/// `mediaBox(bytes)`: [w, h] of the first /MediaBox in a PDF, or null.
pub fn media_box(bytes: &[u8]) -> Value {
    let s = latin1(bytes);
    let b = s.as_bytes();
    let pat = b"/MediaBox";
    let mut i = 0usize;
    while i + pat.len() <= b.len() {
        if &b[i..i + pat.len()] == pat {
            let mut k = i + pat.len();
            while k < b.len() && ws(b[k]) {
                k += 1;
            }
            if k < b.len() && b[k] == b'[' {
                k += 1;
                while k < b.len() && ws(b[k]) {
                    k += 1;
                }
                if k < b.len() && b[k] == b'0' {
                    k += 1;
                    while k < b.len() && ws(b[k]) {
                        k += 1;
                    }
                    if k < b.len() && b[k] == b'0' {
                        k += 1;
                        while k < b.len() && ws(b[k]) {
                            k += 1;
                        }
                        let n1s = take_num(b, &mut k);
                        while k < b.len() && ws(b[k]) {
                            k += 1;
                        }
                        let n2s = take_num(b, &mut k);
                        while k < b.len() && ws(b[k]) {
                            k += 1;
                        }
                        if !n1s.is_empty() && !n2s.is_empty() && k < b.len() && b[k] == b']' {
                            let n1 = n1s.parse::<f64>();
                            let n2 = n2s.parse::<f64>();
                            if let (Ok(a), Ok(c)) = (n1, n2) {
                                return json!([a, c]);
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    Value::Null
}

fn take_num(b: &[u8], k: &mut usize) -> String {
    let mut s = String::new();
    while *k < b.len() && (b[*k].is_ascii_digit() || b[*k] == b'.') {
        s.push(b[*k] as char);
        *k += 1;
    }
    s.trim_end_matches('.').to_string()
}

/// `ocrMatrix(vpT, picW, picH, mediaW, mediaH)`: the matrix that puts the text-only page on the sheet.
pub fn ocr_matrix(vpt: &Affine, pic_w: f64, pic_h: f64, media_w: f64, media_h: f64) -> Affine {
    let kx = pic_w / media_w;
    let ky = pic_h / media_h;
    let to_pixels: Affine = [kx, 0.0, 0.0, -ky, 0.0, pic_h];
    mul(&inv(vpt), &to_pixels)
}

fn hyp(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}

fn num_of(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `ocrItems(blocks, vpT, { minConf })`: words → pdf.js-like text items in user space.
pub fn ocr_items(blocks: &Value, vpt: &Affine, min_conf: f64) -> Vec<Value> {
    let back = inv(vpt);
    let mut items: Vec<Value> = Vec::new();
    for b in blocks.as_array().cloned().unwrap_or_default() {
        for par in b.get("paragraphs").and_then(Value::as_array).cloned().unwrap_or_default() {
            for line in par.get("lines").and_then(Value::as_array).cloned().unwrap_or_default() {
                let words: Vec<Value> = line
                    .get("words")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|w| {
                        let txt = w.get("text").and_then(Value::as_str).unwrap_or("");
                        let conf = match w.get("confidence") {
                            None | Some(Value::Null) => 100.0,
                            Some(v) => v.as_f64().unwrap_or(f64::NAN),
                        };
                        txt.chars().any(|c| !c.is_whitespace()) && conf >= min_conf
                    })
                    .collect();
                let bl = line.get("baseline").filter(|v| v.is_object()).cloned();
                for (i, w) in words.iter().enumerate() {
                    let bbox = w.get("bbox").cloned().unwrap_or(Value::Null);
                    let (x0, y0, x1, y1) = (num_of(bbox.get("x0")), num_of(bbox.get("y0")), num_of(bbox.get("x1")), num_of(bbox.get("y1")));
                    let base_at = |x: f64| -> f64 {
                        match &bl {
                            Some(b) if num_of(b.get("x1")) != num_of(b.get("x0")) => {
                                num_of(b.get("y0"))
                                    + (num_of(b.get("y1")) - num_of(b.get("y0"))) * (x - num_of(b.get("x0")))
                                        / (num_of(b.get("x1")) - num_of(b.get("x0")))
                            }
                            _ => y1,
                        }
                    };
                    let by0 = y1.min((y0 + 1.0).max(base_at(x0)));
                    let by1 = y1.min((y0 + 1.0).max(base_at(x1)));
                    let p0 = apply(&back, [x0, by0]);
                    let p1 = apply(&back, [x1, by1]);
                    let len = if hyp(p1[0] - p0[0], p1[1] - p0[1]) != 0.0 { hyp(p1[0] - p0[0], p1[1] - p0[1]) } else { 1.0 };
                    let ux = (p1[0] - p0[0]) / len;
                    let uy = (p1[1] - p0[1]) / len;
                    let t = apply(&back, [x0, by0 - 10.0]);
                    let mut vx = t[0] - p0[0];
                    let mut vy = t[1] - p0[1];
                    let side = if ux * vy - uy * vx >= 0.0 { 1.0 } else { -1.0 };
                    vx = -uy * side;
                    vy = ux * side;
                    let top_px = (by0 - y0).max(1.0);
                    let top = apply(&back, [x0, by0 - top_px]);
                    let size = (hyp(top[0] - p0[0], top[1] - p0[1]) / 0.9).max(0.5);
                    let conf = match w.get("confidence") {
                        None | Some(Value::Null) => Value::Null,
                        Some(v) => v.clone(),
                    };
                    items.push(json!({
                        "str": w.get("text").cloned().unwrap_or(Value::Null),
                        "transform": [ux * size, uy * size, vx * size, vy * size, p0[0], p0[1]],
                        "width": len,
                        "height": size,
                        "hasEOL": i == words.len().saturating_sub(1),
                        "ocr": true,
                        "conf": conf,
                    }));
                }
            }
        }
    }
    items
}

/// `ocrSummary(items)`: word count and mean confidence of a page's result.
pub fn ocr_summary(items: &Value) -> Value {
    let arr = items.as_array().cloned().unwrap_or_default();
    let n = arr.len();
    let confs: Vec<f64> = arr.iter().filter_map(|i| i.get("conf").and_then(Value::as_f64).filter(|x| x.is_finite())).collect();
    let conf = if confs.is_empty() { Value::Null } else { Value::from(round(confs.iter().sum::<f64>() / confs.len() as f64)) };
    json!({ "words": n, "conf": conf })
}

/// `ocrState(map)`: page index → entry as autosave keeps it (the input is the Map as [index, entry] pairs).
pub fn ocr_state(entries: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for pair in entries.as_array().cloned().unwrap_or_default() {
        let Some(a) = pair.as_array() else { continue };
        let (Some(idx), Some(o)) = (a.first(), a.get(1)) else { continue };
        let li = |k: &str, d: Value| -> Value { o.get(k).cloned().unwrap_or(d) };
        out.push(json!({
            "index": idx,
            "items": o.get("items").cloned().unwrap_or(Value::Null),
            "pdf": li("pdf", Value::Null),
            "matrix": li("matrix", Value::Null),
            "langs": o.get("langs").cloned().unwrap_or(Value::Null),
            "words": o.get("words").cloned().unwrap_or(Value::Null),
            "conf": o.get("conf").cloned().unwrap_or(Value::Null),
        }));
    }
    out
}

fn fin(a: Option<&Value>, n: usize) -> Option<Vec<f64>> {
    let arr = a?.as_array()?;
    if arr.len() != n {
        return None;
    }
    let mut out: Vec<f64> = Vec::with_capacity(n);
    for x in arr {
        let v = x.as_f64()?;
        if !v.is_finite() {
            return None;
        }
        out.push(v);
    }
    Some(out)
}

/// `cleanOcrState(list, nPages)`: untrusted autosave data → the Map as [index, entry] pairs; malformed entries are left out.
pub fn clean_ocr_state(list: &Value, n_pages: f64) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let src: Vec<Value> = list.as_array().cloned().unwrap_or_default();
    for e in src.into_iter().take(10000) {
        if !e.is_object() {
            continue;
        }
        let idx = e.get("index").and_then(Value::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0);
        let Some(idx) = idx else { continue };
        if idx < 0.0 || idx >= n_pages {
            continue;
        }
        let Some(items_raw) = e.get("items").and_then(Value::as_array).cloned() else {
            continue;
        };
        let mut items: Vec<Value> = Vec::new();
        for i in items_raw.into_iter().take(50000) {
            let Some(str_) = i.get("str").and_then(Value::as_str) else { continue };
            if str_.encode_utf16().count() > 1000 {
                continue;
            }
            let Some(tr) = fin(i.get("transform"), 6) else { continue };
            let Some(w) = i.get("width").and_then(Value::as_f64).filter(|x| x.is_finite()) else { continue };
            let height = i.get("height").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(0.0);
            let has_eol = i.get("hasEOL").is_some_and(|v| crate::js::truthy(Some(v)));
            let conf = i.get("conf").and_then(Value::as_f64).filter(|x| x.is_finite()).map(Value::from).unwrap_or(Value::Null);
            items.push(json!({
                "str": str_, "transform": tr, "width": w, "height": height, "hasEOL": has_eol, "ocr": true, "conf": conf,
            }));
        }
        let mut pdf: Option<Vec<u8>> = None;
        if let Some(Value::Array(bytes)) = e.get("pdf") {
            pdf = Some(bytes.iter().map(|b| b.as_u64().unwrap_or(0).min(255) as u8).collect());
        }
        if let Some(p) = &pdf {
            if p.len() > 32_000_000 || p.first().copied() != Some(b'%') || &p[..p.len().min(5)] != b"%PDF-" {
                pdf = None;
            }
        }
        let matrix = fin(e.get("matrix"), 6);
        let has_both = pdf.is_some() && matrix.is_some();
        let items_v = Value::Array(items);
        let sum = ocr_summary(&items_v);
        let entry_obj = {
            let mut m = Map::new();
            m.insert("items".into(), items_v);
            m.insert("pdf".into(), if has_both { json!(pdf.clone().unwrap_or_default()) } else { Value::Null });
            m.insert("matrix".into(), if has_both { json!(matrix.clone().unwrap_or_default()) } else { Value::Null });
            m.insert("langs".into(), Value::Array(clean_langs(e.get("langs").unwrap_or(&Value::Null))));
            m.insert("words".into(), sum.get("words").cloned().unwrap_or(Value::Null));
            m.insert("conf".into(), sum.get("conf").cloned().unwrap_or(Value::Null));
            Value::Object(m)
        };
        match out.iter().position(|p| p.get(0).and_then(Value::as_f64) == Some(idx)) {
            Some(i) => out[i] = json!([idx, entry_obj]),
            None => out.push(json!([idx, entry_obj])),
        }
    }
    out
}

#[allow(dead_code)]
fn num_str(x: f64) -> String {
    num_to_string(x)
}

/// `localStorage['markupcraft.ocr']`'s key.
pub const OCR_LS_KEY: &str = "markupcraft.ocr";

/// `remembered()`: the stored `{langs}` cleaned, or None when absent/unreadable.
pub fn remembered_langs(raw: Option<&str>) -> Option<Vec<Value>> {
    let v: Value = serde_json::from_str(raw?).ok()?;
    let langs = v.get("langs")?.as_array()?;
    Some(clean_langs(&Value::Array(langs.clone())))
}

/// `remember(langs)`: the JSON text to store (`{"langs":[...]}`).
pub fn remember_langs(langs: &[Value]) -> String {
    json!({ "langs": langs }).to_string()
}

/// `window.ccOfflineExtra()`: the tessdata files to keep for offline use — English and the interface language's
/// languages, distinct, under `data_dir` with `.traineddata.gz`.
pub fn offline_extra(locale: &str, data_dir: &str) -> Vec<String> {
    let mut langs: Vec<&str> = vec!["eng"];
    for l in default_langs(locale) {
        if !langs.contains(&l) {
            langs.push(l);
        }
    }
    langs.into_iter().map(|c| format!("{}/{c}.traineddata.gz", data_dir.trim_end_matches('/'))).collect()
}

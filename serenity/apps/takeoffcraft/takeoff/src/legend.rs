//! `legend.js` (the pure parts) — "Count everything" (TakeoffCraft 0.8 EG.67): read a symbol legend and count every
//! symbol in it across the plan set. The legend's text says what each row is, the ink next to it is the symbol, the
//! symbols are found with `match.js`'s template matching.
//!
//! Landed: `group_labels` (text pieces → one label per legend row), `likeness`, `keep_best` (a spot two symbols both
//! match goes to the better one; the mix-ups counted), `tally`, `render_scales`, `run_scale`.
//! Open: the image paths (strip_rules, read_legend, search_sheet) and `distinct_turns` (needs `rotate`).

use crate::matchbox::{ANY_ANGLES, Hit, Raster, blur, crop, find_symbol, rotate, template_problem, trim};
use serde_json::{Map, Value, json};

fn is_ws_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// `clean(s)`: control and bidi characters to spaces, whitespace runs collapsed, trimmed.
fn clean(s: &str) -> String {
    let r: String = s
        .chars()
        .map(|c| {
            let u = c as u32;
            if u <= 0x1f || (0x7f..=0x9f).contains(&u) || (0x202a..=0x202e).contains(&u) || (0x2066..=0x2069).contains(&u) {
                ' '
            } else {
                c
            }
        })
        .collect();
    r.split(is_ws_space).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

fn n(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// pdf.js text pieces ({ str, x0, y0, x1, y1 } in px, y down) → one label per legend row, in reading order.
pub fn group_labels(items: &[Value]) -> Vec<Value> {
    struct Piece {
        text: String,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
    }
    let mut its: Vec<Piece> = items
        .iter()
        .filter_map(|i| {
            let text = clean(i.get("str").and_then(Value::as_str).unwrap_or(""));
            let (x0, y0, x1, y1) = (n(i, "x0"), n(i, "y0"), n(i, "x1"), n(i, "y1"));
            if !text.is_empty() && x1 > x0 && y1 > y0 { Some(Piece { text, x0, y0, x1, y1 }) } else { None }
        })
        .collect();
    its.sort_by(|a, b| {
        ((a.y0 + a.y1) / 2.0)
            .partial_cmp(&((b.y0 + b.y1) / 2.0))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.x0.partial_cmp(&b.x0).unwrap_or(std::cmp::Ordering::Equal))
    });
    // 1. pieces on one line: close in height and a short gap between them
    let mut lines: Vec<Piece> = Vec::new();
    for it in its {
        let h = it.y1 - it.y0;
        let cy = (it.y0 + it.y1) / 2.0;
        let found = lines.iter_mut().find(|l| {
            let lh = l.y1 - l.y0;
            ((l.y0 + l.y1) / 2.0 - cy).abs() < 0.5 * h.max(lh) && it.x0 - l.x1 < 1.2 * h && it.x0 >= l.x0 - h
        });
        match found {
            Some(l) => {
                l.text.push(' ');
                l.text.push_str(&it.text);
                l.x1 = l.x1.max(it.x1);
                l.y0 = l.y0.min(it.y0);
                l.y1 = l.y1.max(it.y1);
            }
            None => lines.push(it),
        }
    }
    // 2. a wrapped label: the next line starts under this one's start, with less than a line's gap between
    lines.sort_by(|a, b| {
        a.y0.partial_cmp(&b.y0).unwrap_or(std::cmp::Ordering::Equal).then(a.x0.partial_cmp(&b.x0).unwrap_or(std::cmp::Ordering::Equal))
    });
    struct Label {
        text: String,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        lines: usize,
    }
    let mut labels: Vec<Label> = Vec::new();
    for l in lines {
        let h = l.y1 - l.y0;
        let up =
            labels.iter_mut().find(|m| (m.x0 - l.x0).abs() < 0.6 * h && l.y0 - m.y1 >= -0.2 * h && l.y0 - m.y1 < 0.55 * h && m.lines < 4);
        match up {
            Some(m) => {
                m.text.push(' ');
                m.text.push_str(&l.text);
                m.y1 = m.y1.max(l.y1);
                m.x1 = m.x1.max(l.x1);
                m.lines = m.lines.saturating_add(1);
            }
            None => labels.push(Label { text: l.text, x0: l.x0, y0: l.y0, x1: l.x1, y1: l.y1, lines: 1 }),
        }
    }
    labels
        .into_iter()
        .map(|m| json!({ "x0": m.x0, "y0": m.y0, "x1": m.x1, "y1": m.y1, "text": cc_m3d::js::slice16(&m.text, 80) }))
        .collect()
}

/// Ink template as likeness sees it: { w, h, data: [f32…] }.
struct Tpl {
    w: usize,
    h: usize,
    data: Vec<f64>,
}

fn tpl_of(v: &Value) -> Tpl {
    let w = v.get("w").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
    let h = v.get("h").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
    let data: Vec<f64> =
        v.get("data").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default();
    Tpl { w, h, data }
}

/// How alike two symbols are (0..1): the best normalized correlation over shifts of up to a pixel, at the larger of their
/// sizes.
pub fn likeness(a: &Value, b: &Value) -> f64 {
    let (a, b) = (tpl_of(a), tpl_of(b));
    let w = a.w.max(b.w).saturating_add(2);
    let h = a.h.max(b.h).saturating_add(2);
    let put = |t: &Tpl, dx: i32, dy: i32| -> Vec<f64> {
        let mut o = vec![0.0f64; w.saturating_mul(h)];
        let ox = (w.saturating_sub(t.w) / 2) as i32 + dx;
        let oy = (h.saturating_sub(t.h) / 2) as i32 + dy;
        for y in 0..t.h {
            for x in 0..t.w {
                let xt = x as i32 + ox;
                let yt = y as i32 + oy;
                if xt >= 0 && yt >= 0 && (xt as usize) < w && (yt as usize) < h {
                    let idx = (yt as usize).saturating_mul(w).saturating_add(xt as usize);
                    if let Some(slot) = o.get_mut(idx) {
                        *slot = t.data.get(y.saturating_mul(t.w).saturating_add(x)).copied().unwrap_or(0.0);
                    }
                }
            }
        }
        o
    };
    let q = put(&b, 0, 0);
    let mq = q.iter().sum::<f64>() / q.len().max(1) as f64;
    let vq: f64 = q.iter().map(|x| (x - mq) * (x - mq)).sum();
    let mut best = 0.0f64;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let p = put(&a, dx, dy);
            let mp = p.iter().sum::<f64>() / p.len().max(1) as f64;
            let mut dot = 0.0f64;
            let mut vp = 0.0f64;
            for i in 0..p.len() {
                let x = p.get(i).copied().unwrap_or(0.0) - mp;
                let y = q.get(i).copied().unwrap_or(0.0) - mq;
                dot += x * y;
                vp += x * x;
            }
            if vp > 0.0 && vq > 0.0 {
                best = best.max(dot / (vp * vq).sqrt());
            }
        }
    }
    best
}

fn entry_of(h: &Value) -> String {
    crate::jv::to_string(h.get("entry"))
}
fn sheet_of(h: &Value) -> String {
    crate::jv::to_string(h.get("sheet"))
}
fn score_of(h: &Value) -> f64 {
    h.get("score").and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// legend.js's iou (a zero union gives 1).
fn iou_legend(a: &Value, b: &Value) -> f64 {
    let ix = ((n(a, "x") + n(a, "w")).min(n(b, "x") + n(b, "w")) - n(a, "x").max(n(b, "x"))).max(0.0);
    let iy = ((n(a, "y") + n(a, "h")).min(n(b, "y") + n(b, "h")) - n(a, "y").max(n(b, "y"))).max(0.0);
    let i = ix * iy;
    let u = n(a, "w") * n(a, "h") + n(b, "w") * n(b, "h") - i;
    if u == 0.0 { 1.0 } else { i / u }
}

/// Hits → { kept, mixed: [[entryA|entryB, count]…] }: finds of one symbol that overlap are one find (suppress at that
/// symbol's threshold); a spot two symbols both match goes to the higher score, the mix-up counted.
pub fn keep_best(hits: &[Value], th: &dyn Fn(&str) -> f64) -> Value {
    let mut by_symbol: Vec<(String, Vec<Value>)> = Vec::new();
    for h in hits {
        let k = format!("{}|{}", entry_of(h), sheet_of(h));
        match by_symbol.iter_mut().find(|(kk, _)| *kk == k) {
            Some((_, list)) => list.push(h.clone()),
            None => by_symbol.push((k, vec![h.clone()])),
        }
    }
    let mut first: Vec<Value> = Vec::new();
    for (_, list) in &by_symbol {
        let threshold = list.first().map(|h| th(&entry_of(h))).unwrap_or(f64::NAN);
        let c: Vec<Value> = list
            .iter()
            .map(|h| {
                let mut o = h.as_object().cloned().unwrap_or_default();
                o.insert("sheet".into(), h.get("sheet").cloned().unwrap_or(Value::Null));
                Value::Object(o)
            })
            .collect();
        first.extend(crate::matchbox::suppress(&c, threshold, 0.25));
    }
    first.sort_by(|a, b| score_of(b).partial_cmp(&score_of(a)).unwrap_or(std::cmp::Ordering::Equal));
    let mut kept: Vec<Value> = Vec::new();
    let mut mixed: Vec<(String, f64)> = Vec::new();
    let mut by_sheet: Vec<(String, Vec<Value>)> = Vec::new();
    for h in first {
        let s = sheet_of(&h);
        let idx = match by_sheet.iter().position(|(k, _)| *k == s) {
            Some(i) => i,
            None => {
                by_sheet.push((s.clone(), Vec::new()));
                by_sheet.len().saturating_sub(1)
            }
        };
        let here = &mut by_sheet[idx].1;
        let clash = here.iter().find(|k| entry_of(k) != entry_of(&h) && iou_legend(k, &h) > 0.5).cloned();
        if let Some(c) = clash {
            let mut ents = [entry_of(&c), entry_of(&h)];
            ents.sort();
            let key = format!("{}|{}", ents[0], ents[1]);
            match mixed.iter_mut().find(|(k, _)| *k == key) {
                Some((_, cnt)) => *cnt += 1.0,
                None => mixed.push((key, 1.0)),
            }
            continue;
        }
        here.push(h.clone());
        kept.push(h);
    }
    json!({
        "kept": kept,
        "mixed": mixed.iter().map(|(k, c)| json!([k, *c])).collect::<Vec<_>>(),
    })
}

/// Counts from the kept hits: { total: {entry → n}, bySheet: {entry → {sheet → n}}, sheets: [keys], all }.
pub fn tally(kept: &[Value]) -> Value {
    let mut total: Vec<(String, f64)> = Vec::new();
    let mut by_sheet: Vec<(String, Vec<(String, f64)>)> = Vec::new();
    let mut sheets: Vec<String> = Vec::new();
    let mut all = 0usize;
    for h in kept {
        if h.get("rejected").is_some_and(|v| crate::jv::truthy(Some(v))) {
            continue;
        }
        all = all.saturating_add(1);
        let e = entry_of(h);
        match total.iter_mut().find(|(k, _)| *k == e) {
            Some((_, c)) => *c += 1.0,
            None => total.push((e.clone(), 1.0)),
        }
        let s = sheet_of(h);
        match by_sheet.iter_mut().find(|(k, _)| *k == e) {
            Some((_, m)) => match m.iter_mut().find(|(k, _)| *k == s) {
                Some((_, c)) => *c += 1.0,
                None => m.push((s.clone(), 1.0)),
            },
            None => by_sheet.push((e, vec![(s.clone(), 1.0)])),
        }
        if !sheets.contains(&s) {
            sheets.push(s);
        }
    }
    let mut tm = Map::new();
    for (k, c) in total {
        tm.insert(k, Value::from(c));
    }
    let mut bm = Map::new();
    for (k, m) in by_sheet {
        let mut mm = Map::new();
        for (s, c) in m {
            mm.insert(s, Value::from(c));
        }
        bm.insert(k, Value::Object(mm));
    }
    json!({ "total": Value::Object(tm), "bySheet": Value::Object(bm), "sheets": sheets, "all": all })
}

/// Render sizes for a sheet: the symbol's pixel size at the legend's scale, and (when the scales differ) at this sheet's.
pub fn render_scales(w: f64, src_ft: f64, tgt_ft: f64) -> Vec<f64> {
    if src_ft != 0.0 && tgt_ft != 0.0 && (tgt_ft / src_ft - 1.0).abs() > 0.01 { vec![w * tgt_ft / src_ft, w] } else { vec![w] }
}

/// Working scale for a legend run: the SMALLEST symbol is about `target` px on its longer side.
pub fn run_scale(boxes: &[Value], target: f64) -> f64 {
    let longest: Vec<f64> = boxes.iter().map(|b| n(b, "w").max(n(b, "h"))).filter(|x| *x > 0.0).collect();
    if longest.is_empty() {
        return 1.0;
    }
    let small = longest.iter().cloned().fold(f64::INFINITY, f64::min);
    (target / small).max(0.2).min(4.0)
}

// ---- the image parts of legend.js ----

fn ink_rows(img: &Raster, x0: usize, x1: usize, y0: usize, y1: usize) -> Vec<bool> {
    let mut r = Vec::new();
    for y in y0..y1 {
        let mut on = false;
        for x in x0..x1 {
            if img.data.get(y * img.w + x).copied().unwrap_or(0.0) > 0.15 {
                on = true;
                break;
            }
        }
        r.push(on);
    }
    r
}

fn ink_cols(img: &Raster, x0: usize, x1: usize, y0: usize, y1: usize) -> Vec<bool> {
    let mut c = Vec::new();
    for x in x0..x1 {
        let mut on = false;
        for y in y0..y1 {
            if img.data.get(y * img.w + x).copied().unwrap_or(0.0) > 0.15 {
                on = true;
                break;
            }
        }
        c.push(on);
    }
    c
}

/// `runBeside(img, band, from, dir, gap, reach)`.
fn run_beside(img: &Raster, band: &Value, from: usize, dir: i64, gap: usize, reach: usize) -> Option<(usize, usize)> {
    let (lo, hi) = if dir < 0 { (from.saturating_sub(reach), from.min(img.w)) } else { (from.min(img.w), (from + reach).min(img.w)) };
    let cols = ink_cols(
        img,
        lo,
        hi,
        band.get("y0").and_then(Value::as_f64).unwrap_or(0.0) as usize,
        band.get("y1").and_then(Value::as_f64).unwrap_or(0.0) as usize,
    );
    let idx = |i: usize| -> usize { if dir < 0 { cols.len().saturating_sub(1).saturating_sub(i) } else { i } };
    let mut i = 0usize;
    while i < cols.len() && !cols.get(idx(i)).copied().unwrap_or(false) {
        i += 1;
    }
    if i >= cols.len() {
        return None;
    }
    let start = i;
    let mut end = i;
    let mut blank = 0usize;
    while i < cols.len() {
        if cols.get(idx(i)).copied().unwrap_or(false) {
            end = i;
            blank = 0;
        } else {
            blank += 1;
            if blank > gap {
                break;
            }
        }
        i += 1;
    }
    let a = lo + if dir < 0 { cols.len().saturating_sub(1).saturating_sub(end) } else { start };
    let b = lo + if dir < 0 { cols.len().saturating_sub(1).saturating_sub(start) } else { end } + 1;
    Some((a, b))
}

/// `stripRules(img, frac = 0.5)`: blank long straight rules of a boxed legend (its frame, an underline), in place.
pub fn strip_rules(img: &mut Raster, frac: f64) {
    let min_h = 12f64.max(cc_m3d::js::round(frac * img.w as f64)) as usize;
    let min_v = 12f64.max(cc_m3d::js::round(frac * img.h as f64)) as usize;
    let src = img.data.clone();
    let hit = |v: f64| v > 0.15;
    for y in 0..img.h {
        let mut x = 0usize;
        while x < img.w {
            if !hit(src.get(y * img.w + x).copied().unwrap_or(0.0)) {
                x += 1;
                continue;
            }
            let mut e = x;
            while e < img.w && hit(src.get(y * img.w + e).copied().unwrap_or(0.0)) {
                e += 1;
            }
            if e - x >= min_h {
                for k in x..e {
                    if let Some(slot) = img.data.get_mut(y * img.w + k) {
                        *slot = 0.0;
                    }
                }
            }
            x = e;
        }
    }
    for x in 0..img.w {
        let mut y = 0usize;
        while y < img.h {
            if !hit(src.get(y * img.w + x).copied().unwrap_or(0.0)) {
                y += 1;
                continue;
            }
            let mut e = y;
            while e < img.h && hit(src.get(e * img.w + x).copied().unwrap_or(0.0)) {
                e += 1;
            }
            if e - y >= min_v {
                for k in y..e {
                    if let Some(slot) = img.data.get_mut(k * img.w + x) {
                        *slot = 0.0;
                    }
                }
            }
            y = e;
        }
    }
}

fn ink_bands(img: &Raster) -> Vec<Value> {
    let rows = ink_rows(img, 0, img.w, 0, img.h);
    let mut out = Vec::new();
    let mut y = 0usize;
    while y < img.h {
        while y < img.h && !rows.get(y).copied().unwrap_or(false) {
            y += 1;
        }
        if y >= img.h {
            break;
        }
        let a = y;
        while y < img.h && rows.get(y).copied().unwrap_or(false) {
            y += 1;
        }
        if y - a >= 4 {
            out.push(json!({"text": "", "x0": 0, "y0": a, "x1": 0, "y1": y}));
        }
    }
    out
}

/// `readLegend(ink, labels, { side })`.
pub fn read_legend(ink: &Raster, labels: &[Value], side: &str) -> Value {
    let mut img = ink.clone();
    strip_rules(&mut img, 0.5);
    for l in labels {
        let pad = 1.5;
        let x0 = l.get("x0").and_then(Value::as_f64).unwrap_or(0.0);
        let y0 = l.get("y0").and_then(Value::as_f64).unwrap_or(0.0);
        let x1 = l.get("x1").and_then(Value::as_f64).unwrap_or(0.0);
        let y1 = l.get("y1").and_then(Value::as_f64).unwrap_or(0.0);
        let ys = libm::floor(y0 - pad).max(0.0) as usize;
        let ye = libm::ceil(y1 + pad).min(img.h as f64) as usize;
        let xs = libm::floor(x0 - pad).max(0.0) as usize;
        let xe = libm::ceil(x1 + pad).min(img.w as f64) as usize;
        for y in ys..ye {
            for x in xs..xe {
                if let Some(slot) = img.data.get_mut(y * img.w + x) {
                    *slot = 0.0;
                }
            }
        }
    }
    let rows: Vec<Value> = if labels.is_empty() { ink_bands(&img) } else { labels.to_vec() };
    let mut sorted = rows.clone();
    sorted.sort_by(|a, b| {
        a.get("y0")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .partial_cmp(&b.get("y0").and_then(Value::as_f64).unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut rows2: Vec<Value> = rows.clone();
    for r in rows2.iter_mut() {
        let ry0 = r.get("y0").and_then(Value::as_f64).unwrap_or(0.0);
        let ry1 = r.get("y1").and_then(Value::as_f64).unwrap_or(0.0);
        let rx0 = r.get("x0").and_then(Value::as_f64).unwrap_or(0.0);
        let rx1 = r.get("x1").and_then(Value::as_f64).unwrap_or(0.0);
        let cy = (ry0 + ry1) / 2.0;
        let h = ry1 - ry0;
        let near: Vec<&Value> = sorted
            .iter()
            .filter(|o| {
                let oy0 = o.get("y0").and_then(Value::as_f64).unwrap_or(0.0);
                let oy1 = o.get("y1").and_then(Value::as_f64).unwrap_or(0.0);
                let ox0 = o.get("x0").and_then(Value::as_f64).unwrap_or(0.0);
                let ox1 = o.get("x1").and_then(Value::as_f64).unwrap_or(0.0);
                !(ox0 == rx0 && oy0 == ry0 && ox1 == rx1 && oy1 == ry1) && ox0 < rx1 && ox1 > rx0 - 4.0 * h
            })
            .collect();
        let above: Option<f64> = near
            .iter()
            .filter_map(|o| {
                let y = (o.get("y0").and_then(Value::as_f64).unwrap_or(0.0) + o.get("y1").and_then(Value::as_f64).unwrap_or(0.0)) / 2.0;
                (y < cy).then_some(y)
            })
            .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let below: Option<f64> = near
            .iter()
            .filter_map(|o| {
                let y = (o.get("y0").and_then(Value::as_f64).unwrap_or(0.0) + o.get("y1").and_then(Value::as_f64).unwrap_or(0.0)) / 2.0;
                (y > cy).then_some(y)
            })
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let up = above.map_or(1.6 * h, |a| (cy - a) / 2.0);
        let dn = below.map_or(1.6 * h, |b| (b - cy) / 2.0);
        let band = json!({
            "y0": libm::floor(cy - up.max(h * 0.6)).max(0.0),
            "y1": libm::ceil(cy + dn.max(h * 0.6)).min(img.h as f64),
        });
        let band_h = band.get("y1").and_then(Value::as_f64).unwrap_or(0.0) - band.get("y0").and_then(Value::as_f64).unwrap_or(0.0);
        let gap = 3f64.max(cc_m3d::js::round(band_h * 0.22));
        let reach = cc_m3d::js::round((12.0 * h).max(band_h * 4.0));
        if let Some(o) = r.as_object_mut() {
            o.insert("band".into(), band);
            o.insert("gap".into(), json!(gap));
            o.insert("reach".into(), json!(reach));
        }
    }
    let look = |r: &Value, dir: i64| -> Option<(usize, usize)> {
        let band = r.get("band").cloned().unwrap_or(Value::Null);
        let from = if dir < 0 {
            libm::floor(r.get("x0").and_then(Value::as_f64).unwrap_or(0.0)) as usize
        } else {
            libm::ceil(r.get("x1").and_then(Value::as_f64).unwrap_or(0.0)) as usize
        };
        run_beside(
            &img,
            &band,
            from,
            dir,
            r.get("gap").and_then(Value::as_f64).unwrap_or(3.0) as usize,
            r.get("reach").and_then(Value::as_f64).unwrap_or(0.0) as usize,
        )
    };
    let mut use_side = side.to_string();
    if side == "auto" {
        let mut l = 0;
        let mut rt = 0;
        for r in &rows2 {
            if look(r, -1).is_some() {
                l += 1;
            }
            if look(r, 1).is_some() {
                rt += 1;
            }
        }
        use_side = if l >= rt { "left".into() } else { "right".into() };
    }
    rows2.sort_by(|a, b| {
        let ay = a.get("y0").and_then(Value::as_f64).unwrap_or(0.0);
        let by = b.get("y0").and_then(Value::as_f64).unwrap_or(0.0);
        if ay != by {
            ay.partial_cmp(&by).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            a.get("x0")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .partial_cmp(&b.get("x0").and_then(Value::as_f64).unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        }
    });
    let mut entries = Vec::new();
    for r in &rows2 {
        let run = look(r, if use_side == "left" { -1 } else { 1 });
        let Some((rx0, rx1)) = run else { continue };
        let band = r.get("band").cloned().unwrap_or(Value::Null);
        let by0 = band.get("y0").and_then(Value::as_f64).unwrap_or(0.0) as usize;
        let by1 = band.get("y1").and_then(Value::as_f64).unwrap_or(0.0) as usize;
        let rows_on = ink_rows(&img, rx0, rx1, by0, by1);
        let first = rows_on.iter().position(|x| *x);
        let last = rows_on.iter().rposition(|x| *x);
        let (Some(first), Some(last)) = (first, last) else { continue };
        let box_ = json!({ "x": rx0, "y": by0 + first, "w": rx1 - rx0, "h": last - first + 1 });
        let pad = 2.0;
        let raw =
            crop(ink, rx0 as f64 - pad, (by0 + first) as f64 - pad, (rx1 - rx0) as f64 + 2.0 * pad, (last - first + 1) as f64 + 2.0 * pad);
        let (tpl, _, _) = trim(&raw, 0.08);
        let problem = template_problem(&tpl);
        entries.push(json!({
            "label": r.get("text").and_then(Value::as_str).unwrap_or(""),
            "box": box_,
            "tpl": { "w": tpl.w, "h": tpl.h, "data": tpl.data },
            "problem": problem.map_or(Value::Null, Value::String),
        }));
    }
    json!({ "side": use_side, "entries": entries })
}

/// `likeness(a, b)` for two rasters (the best normalized correlation over ±1 px shifts).
pub fn likeness_raster(a: &Raster, b: &Raster) -> f64 {
    let w = a.w.max(b.w) + 2;
    let h = a.h.max(b.h) + 2;
    let put = |t: &Raster, dx: i64, dy: i64| -> Vec<f64> {
        let mut o = vec![0.0f64; w * h];
        let ox = ((w - t.w) / 2) as i64 + dx;
        let oy = ((h - t.h) / 2) as i64 + dy;
        for y in 0..t.h {
            for x in 0..t.w {
                let xx = x as i64 + ox;
                let yy = y as i64 + oy;
                if xx >= 0 && yy >= 0 && xx < w as i64 && yy < h as i64 {
                    o[(yy as usize) * w + (xx as usize)] = t.data.get(y * t.w + x).copied().unwrap_or(0.0);
                }
            }
        }
        o
    };
    let q = put(b, 0, 0);
    let mq = q.iter().sum::<f64>() / q.len() as f64;
    let vq: f64 = q.iter().map(|v| (v - mq) * (v - mq)).sum();
    let mut best = 0.0f64;
    for dy in -1i64..=1 {
        for dx in -1i64..=1 {
            let p = put(a, dx, dy);
            let mp = p.iter().sum::<f64>() / p.len() as f64;
            let mut dot = 0.0;
            let mut vp = 0.0;
            for i in 0..p.len() {
                let x = p[i] - mp;
                dot += x * (q[i] - mq);
                vp += x * x;
            }
            if vp > 0.0 && vq > 0.0 {
                best = best.max(dot / libm::sqrt(vp * vq));
            }
        }
    }
    best
}

/// `distinctTurns(tpl, any = false)`: the right-angle turns that give a different picture (`any`: every 15°).
pub fn distinct_turns(tpl: &Raster, any: bool) -> Vec<f64> {
    if any {
        let mut out = vec![0.0];
        let mut seen = vec![tpl.clone()];
        for deg in ANY_ANGLES.iter().skip(1) {
            let r = rotate(tpl, *deg);
            if seen.iter().any(|q| likeness_raster(q, &r) > 0.8) {
                continue;
            }
            out.push(*deg);
            seen.push(r);
        }
        return out;
    }
    let mut turns = vec![0.0];
    let same = |deg: f64| -> bool { likeness_raster(tpl, &rotate(tpl, deg)) > 0.9 };
    if !same(180.0) {
        turns.push(180.0);
    }
    if !same(90.0) {
        turns.push(90.0);
        if !same(270.0) {
            turns.push(270.0);
        }
    }
    turns
}

fn raster_of(v: &Value) -> Raster {
    let w = v.get("w").and_then(Value::as_u64).unwrap_or(0) as usize;
    let h = v.get("h").and_then(Value::as_u64).unwrap_or(0) as usize;
    let data: Vec<f64> =
        v.get("data").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
    Raster { w, h, data }
}

/// `searchSheet(img0, jobs, { rotations, gate, soften })`: every symbol on one rendered sheet.
pub fn search_sheet(img0: &Raster, jobs: &[Value], rotations: Option<&[f64]>, gate: Option<[f64; 2]>, soften: usize) -> Value {
    let img = if soften > 0 { blur(img0, soften) } else { img0.clone() };
    let mut out = Map::new();
    for j in jobs {
        let key = crate::jv::to_string(j.get("key"));
        let problem = j.get("problem").is_some_and(|v| crate::jv::truthy(Some(v)));
        if problem {
            out.insert(key, Value::Array(Vec::new()));
            continue;
        }
        let tpl0 = raster_of(j.get("tpl").unwrap_or(&Value::Null));
        let tpl = if soften > 0 { blur(&tpl0, soften) } else { tpl0.clone() };
        let floor = j.get("floor").and_then(Value::as_f64).unwrap_or(0.5);
        let turns: Vec<f64> = if let Some(r) = rotations {
            r.to_vec()
        } else if let Some(t) = j.get("turns").and_then(Value::as_array) {
            t.iter().filter_map(Value::as_f64).collect()
        } else {
            distinct_turns(&tpl0, false)
        };
        let found: Vec<Value> = find_symbol(&img, &tpl, &turns, floor, 0, gate, None)
            .unwrap_or_default()
            .into_iter()
            .map(|h: Hit| json!({"x": h.x, "y": h.y, "w": h.w, "h": h.h, "rot": h.rot, "score": h.score}))
            .collect();
        out.insert(key, Value::Array(found));
    }
    Value::Object(out)
}

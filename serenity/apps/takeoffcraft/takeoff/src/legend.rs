//! `legend.js` (the pure parts) — "Count everything" (TakeoffCraft 0.8 EG.67): read a symbol legend and count every
//! symbol in it across the plan set. The legend's text says what each row is, the ink next to it is the symbol, the
//! symbols are found with `match.js`'s template matching.
//!
//! Landed: `group_labels` (text pieces → one label per legend row), `likeness`, `keep_best` (a spot two symbols both
//! match goes to the better one; the mix-ups counted), `tally`, `render_scales`, `run_scale`.
//! Open: the image paths (strip_rules, read_legend, search_sheet) and `distinct_turns` (needs `rotate`).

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

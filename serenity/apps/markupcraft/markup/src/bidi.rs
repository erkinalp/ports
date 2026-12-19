//! `report/bidi.js` — enough of right-to-left text for a printed page, with no shaping engine. DOM-free.
//!   shape_arabic(s, o)      Arabic letters → their joined presentation forms (and lam-alef ligatures), still in reading order
//!   bidi_line(pieces, measure)   one laid-out line [{ s, r, w }] → { line, rtl } in the order to draw left to right, or null
//! A simplified Unicode bidi: the first strong letter sets the line's direction, numbers and Latin stay left to right inside
//! RTL text, neutrals between two stretches of one direction take it, brackets mirror.
//!
//! For text that is one string per line (drawing text) the Unicode Bidirectional Algorithm's implicit rules (UAX #9):
//!   first_strong(s)                → 'rtl' | 'ltr' | null
//!   bidi_levels(s, dir)            → { levels (one per UTF-16 unit), base, rtl }
//!   visual_line(s, { dir, shape, has, before, after }) → { text, rtl, pieces: [{ text, level }] }
//!   shape_arabic(s, { has, before, after })
//! The stored string never changes: these only say how to draw it. Explicit direction controls (embeddings, overrides,
//! isolates) are dropped, not obeyed.
//!
//! The UAX #9 level resolution here is done by the `unicode-bidi` crate (BidiInfo over the text with the explicit
//! controls stripped, the base level given): the JS file's own implementation of the implicit rules is not copied. The
//! class function (bidi_class) and the simplified line algorithm (bidi_line) are the file's own and are ported; the
//! Arabic presentation forms are its data table.
//!
//! Note: the JS tr `has(codePoint)` callback in shape_arabic/visual_line is carried as a `&dyn Fn(u32) -> bool` option.

use crate::js::{to_js_string, truthy};
use regex::Regex;
use serde_json::{Map, Value, json};
use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class};

pub fn is_rtl_code(c: u32) -> bool {
    (0x0590..=0x08FF).contains(&c) || (0xFB1D..=0xFDFF).contains(&c) || (0xFE70..=0xFEFF).contains(&c)
}

fn has_rtl(s: &str) -> bool {
    s.chars().any(|ch| is_rtl_code(ch as u32))
}

fn s_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    }
}

fn re1(src: &str) -> Option<Regex> {
    Regex::new(src).ok()
}

fn class_of(c: u32) -> &'static str {
    let Some(ch) = char::from_u32(c) else { return "L" };
    match bidi_class(ch) {
        BidiClass::L => "L",
        BidiClass::R => "R",
        BidiClass::AL => "AL",
        BidiClass::EN => "EN",
        BidiClass::ES => "ES",
        BidiClass::ET => "ET",
        BidiClass::AN => "AN",
        BidiClass::CS => "CS",
        BidiClass::NSM => "NSM",
        BidiClass::BN => "BN",
        BidiClass::B => "B",
        BidiClass::S => "S",
        BidiClass::WS => "WS",
        BidiClass::ON => "ON",
        BidiClass::LRE
        | BidiClass::LRO
        | BidiClass::RLE
        | BidiClass::RLO
        | BidiClass::PDF
        | BidiClass::LRI
        | BidiClass::RLI
        | BidiClass::FSI
        | BidiClass::PDI => "BN",
    }
}

fn is_explicit_control(ch: char) -> bool {
    matches!(
        bidi_class(ch),
        BidiClass::LRE
            | BidiClass::LRO
            | BidiClass::RLE
            | BidiClass::RLO
            | BidiClass::PDF
            | BidiClass::LRI
            | BidiClass::RLI
            | BidiClass::FSI
            | BidiClass::PDI
    )
}

/// The bidirectional class of a code point: L R AL EN ES ET AN CS NSM BN B S WS ON.
pub fn bidi_class_of(c: u32) -> &'static str {
    class_of(c)
}

/// The paragraph direction by its first strong character (P2-P3), or null when the text has none.
pub fn first_strong(s: &str) -> Value {
    for ch in s.chars() {
        let k = class_of(ch as u32);
        if k == "L" {
            return Value::from("ltr");
        }
        if k == "R" || k == "AL" {
            return Value::from("rtl");
        }
    }
    Value::Null
}

/// Resolved embedding levels of the code points `cps` (one paragraph, no explicit controls).
fn levels_of_cps(cps: &[u32], dir: Option<&str>) -> (Vec<u8>, u8, Vec<&'static str>) {
    let orig: Vec<&'static str> = cps.iter().map(|c| class_of(*c)).collect();
    let n = cps.len();
    let mut base: u8 = match dir {
        Some("rtl") => 1,
        Some("ltr") => 0,
        _ => {
            let mut b = 0u8;
            for t in &orig {
                if *t == "L" {
                    break;
                }
                if *t == "R" || *t == "AL" {
                    b = 1;
                    break;
                }
            }
            b
        }
    };
    // the text handed to unicode-bidi: explicit controls stripped (they are dropped, not obeyed)
    let mut kept_text = String::new();
    let mut kept_idx: Vec<usize> = Vec::new();
    for (i, c) in cps.iter().enumerate() {
        if let Some(ch) = char::from_u32(*c) {
            if is_explicit_control(ch) {
                continue;
            }
            kept_text.push(ch);
            kept_idx.push(i);
        }
    }
    let levels_kept: Vec<u8> = if kept_text.is_empty() {
        Vec::new()
    } else {
        let para = if base == 1 { Level::rtl() } else { Level::ltr() };
        let info = BidiInfo::new(&kept_text, Some(para));
        let mut out = Vec::with_capacity(kept_idx.len());
        let mut byte_of: Vec<usize> = Vec::new();
        for (bi, _) in kept_text.char_indices() {
            byte_of.push(bi);
        }
        for (k, &char_i) in kept_idx.iter().enumerate() {
            let _ = char_i;
            let b = byte_of.get(k).copied().unwrap_or(0);
            out.push(info.levels.get(b).map(|l| l.number()).unwrap_or(base));
        }
        out
    };
    let mut levels = vec![base; n];
    for (k, &i) in kept_idx.iter().enumerate() {
        if let Some(l) = levels_kept.get(k) {
            levels[i] = *l;
        }
    }
    // BN (and the dropped explicit controls) take the level of what came before (or the paragraph's)
    for i in 0..n {
        if orig[i] == "BN" {
            levels[i] = if i > 0 { levels[i - 1] } else { base };
        }
    }
    let _ = &mut base;
    (levels, base, orig)
}

/// Embedding levels of a line, one per UTF-16 unit of `s`. dir: 'rtl' | 'ltr' | None = by the first strong character.
pub fn bidi_levels(s: &str, dir: Option<&str>) -> Value {
    let cps: Vec<u32> = s.chars().map(|c| c as u32).collect();
    let (lv, base, _) = levels_of_cps(&cps, dir);
    let mut levels: Vec<Value> = Vec::with_capacity(cps.len());
    for (i, c) in cps.iter().enumerate() {
        levels.push(Value::from(lv[i]));
        if *c > 0xFFFF {
            levels.push(Value::from(lv[i]));
        }
    }
    json!({ "levels": levels, "base": base, "rtl": base == 1 })
}

/// Reorder items that carry a level (L2): from the highest level down to the lowest odd one.
pub fn reorder_by_level(items: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = items.as_array().cloned().unwrap_or_default();
    let lvl = |it: &Value| it.get("level").and_then(Value::as_u64).unwrap_or(0) as i64;
    let mut hi = 0i64;
    let mut lo = 99i64;
    for it in &out {
        let l = lvl(it);
        if l > hi {
            hi = l;
        }
        if l % 2 == 1 && l < lo {
            lo = l;
        }
    }
    let mut lv = hi;
    while lv >= lo && lv >= 1 {
        let mut i = 0usize;
        while i < out.len() {
            if lvl(&out[i]) < lv {
                i += 1;
                continue;
            }
            let mut j = i;
            while j + 1 < out.len() && lvl(&out[j + 1]) >= lv {
                j += 1;
            }
            let mut a = i;
            let mut b = j;
            while a < b {
                out.swap(a, b);
                a += 1;
                b -= 1;
            }
            i = j;
            i += 1;
        }
        lv -= 1;
    }
    out
}

// ---- Arabic presentation forms (the JS data table) ----

fn forms(c: u32) -> Option<Vec<u32>> {
    let main: &[(u32, usize)] = &[
        (0x621, 1),
        (0x622, 2),
        (0x623, 2),
        (0x624, 2),
        (0x625, 2),
        (0x626, 4),
        (0x627, 2),
        (0x628, 4),
        (0x629, 2),
        (0x62A, 4),
        (0x62B, 4),
        (0x62C, 4),
        (0x62D, 4),
        (0x62E, 4),
        (0x62F, 2),
        (0x630, 2),
        (0x631, 2),
        (0x632, 2),
        (0x633, 4),
        (0x634, 4),
        (0x635, 4),
        (0x636, 4),
        (0x637, 4),
        (0x638, 4),
        (0x639, 4),
        (0x63A, 4),
        (0x641, 4),
        (0x642, 4),
        (0x643, 4),
        (0x644, 4),
        (0x645, 4),
        (0x646, 4),
        (0x647, 4),
        (0x648, 2),
        (0x649, 2),
        (0x64A, 4),
    ];
    let special: &[(u32, u32, usize)] = &[
        (0x67E, 0xFB56, 4),
        (0x686, 0xFB7A, 4),
        (0x698, 0xFB8A, 2),
        (0x6A4, 0xFB6A, 4),
        (0x6A9, 0xFB8E, 4),
        (0x6AF, 0xFB92, 4),
        (0x6CC, 0xFBFC, 4),
    ];
    let ors: &[(u32, u32, usize)] = &[
        (0x671, 0xFB50, 2),
        (0x679, 0xFB66, 4),
        (0x67A, 0xFB5E, 4),
        (0x67B, 0xFB52, 4),
        (0x67F, 0xFB62, 4),
        (0x680, 0xFB5A, 4),
        (0x683, 0xFB76, 4),
        (0x684, 0xFB72, 4),
        (0x687, 0xFB7E, 4),
        (0x688, 0xFB88, 2),
        (0x68C, 0xFB84, 2),
        (0x68D, 0xFB82, 2),
        (0x68E, 0xFB86, 2),
        (0x691, 0xFB8C, 2),
        (0x6A6, 0xFB6E, 4),
        (0x6AD, 0xFBD3, 4),
        (0x6B1, 0xFB9A, 4),
        (0x6B3, 0xFB96, 4),
        (0x6BA, 0xFB9E, 2),
        (0x6BB, 0xFBA0, 4),
        (0x6BE, 0xFBAA, 4),
        (0x6C0, 0xFBA4, 2),
        (0x6C1, 0xFBA6, 4),
        (0x6C5, 0xFBE0, 2),
        (0x6C6, 0xFBD9, 2),
        (0x6C7, 0xFBD7, 2),
        (0x6C8, 0xFBDB, 2),
        (0x6C9, 0xFBE2, 2),
        (0x6CB, 0xFBDE, 2),
        (0x6D0, 0xFBE4, 4),
        (0x6D2, 0xFBAE, 2),
        (0x6D3, 0xFBB0, 2),
    ];
    let mut at = 0xFE80u32;
    for (cp, n) in main {
        if *cp == c {
            return Some((at..at + *n as u32).collect());
        }
        at += *n as u32;
    }
    for (cp, first, n) in special.iter().chain(ors.iter()) {
        if *cp == c {
            return Some((*first..*first + *n as u32).collect());
        }
    }
    None
}

fn nearest(c: u32) -> Option<u32> {
    Some(match c {
        0x6C1 => 0x647,
        0x6C0 => 0x629,
        0x6C3 => 0x629,
        0x6D2 => 0x6CC,
        0x6D3 => 0x626,
        0x6BA => 0x646,
        0x6BE => 0x647,
        0x6D5 => 0x647,
        0x6D4 => 0x2D,
        _ => return None,
    })
}

fn is_joiner(c: u32) -> bool {
    c == 0x640 || c == 0x200D
}

fn lam_alef(c: u32) -> Option<u32> {
    Some(match c {
        0x622 => 0xFEF5,
        0x623 => 0xFEF7,
        0x625 => 0xFEF9,
        0x627 => 0xFEFB,
        _ => return None,
    })
}

fn is_mark(c: u32) -> bool {
    (0x64B..=0x65F).contains(&c)
        || c == 0x670
        || (0x610..=0x61A).contains(&c)
        || (0x6D6..=0x6DC).contains(&c)
        || (0x6DF..=0x6E4).contains(&c)
        || c == 0x6E7
        || c == 0x6E8
        || (0x6EA..=0x6ED).contains(&c)
        || ((0x8D3..=0x8FF).contains(&c) && c != 0x8E2)
}

fn joins_next(c: u32) -> bool {
    is_joiner(c) || forms(c).map(|f| f.len() == 4).unwrap_or(false)
}

fn joins_prev(c: u32) -> bool {
    is_joiner(c) || forms(c).map(|f| f.len() >= 2).unwrap_or(false)
}

/// Do two letters join when the first is followed by the second (marks between them aside)?
pub fn joins_across(a: u32, b: u32) -> bool {
    joins_next(a) && joins_prev(b)
}

fn ch_of(c: u32) -> char {
    char::from_u32(c).unwrap_or('\u{FFFD}')
}

/// `shapeArabic(s, o)`: Arabic letters → their joined presentation forms (and lam-alef ligatures), still in reading order.
pub fn shape_arabic(s: &str, o: &Value, has: Option<&dyn Fn(u32) -> bool>) -> String {
    let own: Vec<u32> = s.chars().map(|c| c as u32).collect();
    if !own.iter().any(|c| (0x621..=0x6FF).contains(c) || (0x8A0..=0x8FF).contains(c)) {
        return s.to_string();
    }
    let pre: Vec<u32> = s_of(o.get("before")).chars().map(|c| c as u32).collect();
    let post: Vec<u32> = s_of(o.get("after")).chars().map(|c| c as u32).collect();
    let mut cs: Vec<u32> = Vec::new();
    cs.extend_from_slice(&pre);
    cs.extend_from_slice(&own);
    cs.extend_from_slice(&post);
    let from = pre.len();
    let to = from + own.len();
    let mut out: Vec<u32> = Vec::new();
    let near = |i: usize, by: i32, cs: &Vec<u32>| -> Option<usize> {
        let mut j = i as i32 + by;
        while j >= 0 && (j as usize) < cs.len() && is_mark(cs[j as usize]) {
            j += by;
        }
        if j >= 0 && (j as usize) < cs.len() { Some(j as usize) } else { None }
    };
    let mut i = from;
    while i < to {
        let c = cs[i];
        let Some(f) = forms(c) else {
            let mut g = c;
            if let Some(h) = has {
                if !h(c) {
                    if let Some(n) = nearest(c) {
                        if h(n) {
                            g = n;
                        }
                    }
                }
            }
            out.push(g);
            i += 1;
            continue;
        };
        let p = near(i, -1, &cs);
        let n = near(i, 1, &cs);
        let from_prev = p.is_some_and(|p| joins_next(cs[p])) && joins_prev(c);
        if c == 0x644 {
            if let Some(n) = n {
                if n < to {
                    if let Some(la) = lam_alef(cs[n]) {
                        let target = la + if from_prev { 1 } else { 0 };
                        if has.is_none() || has.is_some_and(|h| h(target)) {
                            out.push(target);
                            for k in (i + 1)..n {
                                out.push(cs[k]);
                            }
                            i = n + 1;
                            continue;
                        }
                    }
                }
            }
        }
        let to_next = n.is_some_and(|n| joins_next(c) && joins_prev(cs[n]));
        let pick = |ff: &[u32]| -> u32 {
            let form = if from_prev {
                if to_next && ff.len() == 4 { 3 } else { 1 }
            } else if to_next && ff.len() == 4 {
                2
            } else {
                0
            };
            ff.get(form).copied().unwrap_or(ff[0])
        };
        let mut g = pick(&f);
        if let Some(h) = has {
            if !h(g) {
                let alt = nearest(c);
                let af = alt.and_then(forms);
                let alt_ok = af.as_ref().is_some_and(|af| {
                    let sub: &[u32] = if f.len() == 2 { &af[..af.len().min(2)] } else { af.as_slice() };
                    h(pick(sub))
                });
                g = if alt_ok {
                    let af = af.unwrap_or_default();
                    let sub: &[u32] = if f.len() == 2 { &af[..af.len().min(2)] } else { af.as_slice() };
                    pick(sub)
                } else if h(c) {
                    c
                } else if let Some(alt) = alt {
                    if h(alt) { alt } else { c }
                } else {
                    c
                };
            }
        }
        out.push(g);
        i += 1;
    }
    out.into_iter().map(ch_of).collect()
}

fn mirror_of(ch: char) -> Option<char> {
    Some(match ch {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        _ => return None,
    })
}

fn mirror2_of(ch: char) -> Option<char> {
    match ch {
        '‹' => Some('›'),
        '›' => Some('‹'),
        '≤' => Some('≥'),
        '≥' => Some('≤'),
        _ => mirror_of(ch),
    }
}

fn is_mark_ch(ch: char) -> bool {
    re1(r"^\p{M}$").as_ref().is_some_and(|r| r.is_match(&ch.to_string()))
}

fn reverse_clusters(s: &str) -> String {
    let mut cl: Vec<String> = Vec::new();
    for ch in s.chars() {
        if !cl.is_empty() && is_mark_ch(ch) {
            if let Some(last) = cl.last_mut() {
                last.push(ch);
            }
        } else {
            cl.push(mirror_of(ch).unwrap_or(ch).to_string());
        }
    }
    cl.reverse();
    cl.concat()
}

fn class_of_line(ch: char) -> &'static str {
    let c = ch as u32;
    let s = ch.to_string();
    let nd = re1(r"^\p{Nd}$").as_ref().is_some_and(|r| r.is_match(&s));
    if nd {
        return "L";
    }
    if is_rtl_code(c) {
        let lm = re1(r"^[\p{L}\p{M}]$").as_ref().is_some_and(|r| r.is_match(&s));
        if lm {
            return "R";
        }
        return "N";
    }
    let l = re1(r"^\p{L}$").as_ref().is_some_and(|r| r.is_match(&s));
    if l { "L" } else { "N" }
}

/// A line laid out in pieces → { line, rtl } in the order to draw left to right, or null when it holds no RTL text.
pub fn bidi_line(pieces: &Value, measure: &dyn Fn(&str, &Value) -> f64) -> Value {
    let plist: Vec<Value> = pieces.as_array().cloned().unwrap_or_default();
    if !plist.iter().any(|p| has_rtl(&s_of(p.get("s")))) {
        return Value::Null;
    }
    #[derive(Clone)]
    struct Chunk {
        s: String,
        r: Value,
        k: &'static str,
        level: u8,
    }
    let mut chunks: Vec<Chunk> = Vec::new();
    for p in &plist {
        let text = s_of(p.get("s"));
        let r = p.get("r").cloned().unwrap_or(Value::Null);
        for ch in text.chars() {
            let k = class_of_line(ch);
            if chunks.last().map(|c| c.k != k).unwrap_or(true) {
                chunks.push(Chunk { s: String::new(), r: r.clone(), k, level: 0 });
            }
            if let Some(last) = chunks.last_mut() {
                last.s.push(ch);
            }
        }
    }
    let first = chunks.iter().find(|c| c.k != "N");
    let rtl = first.map(|c| c.k == "R").unwrap_or(false);
    let base: u8 = if rtl { 1 } else { 0 };
    for i in 0..chunks.len() {
        let k = chunks[i].k;
        let level = if k == "R" {
            1
        } else if k == "L" {
            if rtl { 2 } else { 0 }
        } else {
            let mut a: i32 = i as i32 - 1;
            while a >= 0 && chunks[a as usize].k == "N" {
                a -= 1;
            }
            let mut b = i + 1;
            while b < chunks.len() && chunks[b].k == "N" {
                b += 1;
            }
            if a >= 0 && b < chunks.len() && chunks[a as usize].k == chunks[b].k {
                if chunks[a as usize].k == "R" {
                    1
                } else if rtl {
                    2
                } else {
                    0
                }
            } else {
                base
            }
        };
        chunks[i].level = level;
    }
    let max_level = chunks.iter().map(|c| c.level).max().unwrap_or(0);
    let mut lv = max_level as i32;
    while lv >= 1 {
        let mut i = 0usize;
        while i < chunks.len() {
            if (chunks[i].level as i32) < lv {
                i += 1;
                continue;
            }
            let mut j = i;
            while j + 1 < chunks.len() && (chunks[j + 1].level as i32) >= lv {
                j += 1;
            }
            let mut a = i;
            let mut b = j;
            while a < b {
                chunks.swap(a, b);
                a += 1;
                b -= 1;
            }
            i = j + 1;
        }
        lv -= 1;
    }
    let mut line: Vec<Value> = Vec::new();
    for c in &chunks {
        let s = if c.level % 2 == 1 { reverse_clusters(&c.s) } else { c.s.clone() };
        let w = measure(&s, &c.r);
        line.push(json!({ "s": s, "r": c.r, "w": w }));
    }
    json!({ "rtl": rtl, "line": line })
}

/// A line of text in the order to draw it left to right.
pub fn visual_line(s: &Value, o: &Value, has: Option<&dyn Fn(u32) -> bool>) -> Value {
    let str_ = s_of(Some(s));
    let dir = o.get("dir").and_then(Value::as_str);
    if dir.is_none() && !has_rtl(&str_) {
        let pieces: Vec<Value> = if str_.is_empty() { Vec::new() } else { vec![json!({ "text": str_, "level": 0 })] };
        return json!({ "text": str_, "rtl": false, "pieces": pieces });
    }
    let shape_flag = o.get("shape") != Some(&Value::Bool(false));
    let shaped = if shape_flag { shape_arabic(&str_, o, has) } else { str_.clone() };
    let cps: Vec<u32> = shaped.chars().map(|c| c as u32).collect();
    let (lv, base, types) = levels_of_cps(&cps, dir);
    let mut units: Vec<(String, u8)> = Vec::new();
    for i in 0..cps.len() {
        let t = types[i];
        if t == "BN" {
            continue;
        }
        if t == "NSM" && !units.is_empty() {
            if let Some(last) = units.last_mut() {
                last.0.push(ch_of(cps[i]));
            }
            continue;
        }
        units.push((ch_of(cps[i]).to_string(), lv[i]));
    }
    for u in units.iter_mut() {
        if u.1 % 2 == 1 {
            if let Some(first) = u.0.chars().next() {
                if let Some(m) = mirror2_of(first) {
                    let rest: String = u.0.chars().skip(1).collect();
                    u.0 = format!("{m}{rest}");
                }
            }
        }
    }
    let mut items: Vec<Value> = units.iter().map(|(t, l)| json!({ "t": t, "level": *l })).collect();
    // reorder by level (the item texts travel with the level)
    let reordered = {
        let lvl = |it: &Value| it.get("level").and_then(Value::as_u64).unwrap_or(0) as i64;
        let mut out = items.clone();
        let mut hi = 0i64;
        let mut lo = 99i64;
        for it in &out {
            let l = lvl(it);
            if l > hi {
                hi = l;
            }
            if l % 2 == 1 && l < lo {
                lo = l;
            }
        }
        let mut lv2 = hi;
        while lv2 >= lo && lv2 >= 1 {
            let mut i = 0usize;
            while i < out.len() {
                if lvl(&out[i]) < lv2 {
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j + 1 < out.len() && lvl(&out[j + 1]) >= lv2 {
                    j += 1;
                }
                let mut a = i;
                let mut b = j;
                while a < b {
                    out.swap(a, b);
                    a += 1;
                    b -= 1;
                }
                i = j + 1;
            }
            lv2 -= 1;
        }
        out
    };
    items.clear();
    let mut text = String::new();
    let mut pieces: Vec<Value> = Vec::new();
    let mut cur: Option<(String, u8)> = None;
    for it in &reordered {
        let t = it.get("t").and_then(Value::as_str).unwrap_or("").to_string();
        let l = it.get("level").and_then(Value::as_u64).unwrap_or(0) as u8;
        match &mut cur {
            Some((ct, cl)) if *cl == l => ct.push_str(&t),
            Some((ct, cl)) => {
                pieces.push(json!({ "text": ct, "level": *cl }));
                text.push_str(ct);
                cur = Some((t, l));
            }
            None => cur = Some((t, l)),
        }
    }
    if let Some((ct, cl)) = cur {
        pieces.push(json!({ "text": ct, "level": cl }));
        text.push_str(&ct);
    }
    let _ = &mut text;
    json!({ "text": text, "rtl": base == 1, "pieces": pieces })
}

#[allow(dead_code)]
fn _truthy(v: Option<&Value>) -> bool {
    truthy(v)
}

#[allow(dead_code)]
fn _m(cps: &[u32]) -> String {
    cps.iter().map(|c| ch_of(*c)).collect()
}

#[allow(dead_code)]
fn _unused_from(v: &Value) -> usize {
    v.as_object().map(|m| m.len()).unwrap_or(0)
}

#[allow(dead_code)]
fn _unused_map(units: &[(String, u8)]) -> usize {
    let mut m: Map<String, Value> = Map::new();
    m.insert("n".into(), Value::from(units.len()));
    m.len()
}

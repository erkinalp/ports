//! text-font.js — letters as closed outlines for the sketch Text tool (0.13 MW.7). The TrueType tables (`cmap`, `hmtx`,
//! `loca`, `glyf`, `kern`) are read here from the OpenType spec; the fonts are the vendored Liberation Sans / Serif / Mono
//! 2.1.5 (SIL OFL 1.1, see `assets/liberation-fonts/2.1.5/LICENSE`). `layout_text` makes a record's loops in the text's
//! own frame (first baseline at (0,0), align left / center / right, further lines down 1.2 em; characters the font lacks
//! are skipped, tabs are four spaces, optionally kerning from the font, tracking in % of the size and tabular figures).

use crate::i18n::t;
use crate::js;
use crate::jv;
use crate::sketch;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const FONT_BASE: &str = "assets/liberation-fonts/2.1.5";
pub fn font_file(family: &str, bold: bool, italic: bool) -> String {
    let face = match family {
        "serif" => "LiberationSerif",
        "mono" => "LiberationMono",
        _ => "LiberationSans",
    };
    let style = match (bold, italic) {
        (true, true) => "BoldItalic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        _ => "Regular",
    };
    format!("{face}-{style}.ttf")
}

fn font_bytes(family: &str, bold: bool, italic: bool) -> Option<&'static [u8]> {
    Some(match (family, bold, italic) {
        ("sans", false, false) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationSans-Regular.ttf"),
        ("sans", true, false) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationSans-Bold.ttf"),
        ("sans", false, true) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationSans-Italic.ttf"),
        ("sans", true, true) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationSans-BoldItalic.ttf"),
        ("serif", false, false) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationSerif-Regular.ttf"),
        ("serif", true, false) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationSerif-Bold.ttf"),
        ("serif", false, true) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationSerif-Italic.ttf"),
        ("serif", true, true) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationSerif-BoldItalic.ttf"),
        ("mono", false, false) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationMono-Regular.ttf"),
        ("mono", true, false) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationMono-Bold.ttf"),
        ("mono", false, true) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationMono-Italic.ttf"),
        ("mono", true, true) => include_bytes!("../assets/liberation-fonts/2.1.5/LiberationMono-BoldItalic.ttf"),
        _ => return None,
    })
}

fn u16at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize)
}
fn i16at(b: &[u8], i: usize) -> Option<i16> {
    Some(i16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))
}
fn u32at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_be_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?]) as usize)
}

/// A parsed TrueType font: the tables `text-font.js` reads.
#[derive(Clone, Debug)]
pub struct Ttf {
    bytes: &'static [u8],
    tables: HashMap<[u8; 4], (usize, usize)>,
    pub units_per_em: usize,
    loca_long: bool,
    pub num_glyphs: usize,
    n_h: usize,
    cmap: HashMap<u32, u16>,
    hmtx: usize,
    loca: usize,
    glyf: usize,
}

impl Ttf {
    pub fn parse(bytes: &'static [u8]) -> Result<Ttf, String> {
        let ver = u32at(bytes, 0).ok_or("not a TrueType font")?;
        if ver != 0x0001_0000 && ver != 0x7472_7565 {
            return Err("not a TrueType font".into());
        }
        let n = u16at(bytes, 4).ok_or("not a TrueType font")?;
        let mut tables = HashMap::new();
        for i in 0..n {
            let at = 12 + 16 * i;
            let mut tag = [0u8; 4];
            for (k, b) in tag.iter_mut().enumerate() {
                *b = *bytes.get(at + k).ok_or("font table runs past the end")?;
            }
            let off = u32at(bytes, at + 8).ok_or("font table runs past the end")?;
            let len = u32at(bytes, at + 12).ok_or("font table runs past the end")?;
            if off + len > bytes.len() {
                return Err(format!("font table {} runs past the end", String::from_utf8_lossy(&tag)));
            }
            tables.insert(tag, (off, len));
        }
        for tag in [b"head", b"hhea", b"maxp", b"hmtx", b"loca", b"glyf", b"cmap"] {
            if !tables.contains_key(tag) {
                return Err(format!("font has no {} table", String::from_utf8_lossy(tag)));
            }
        }
        let t = |tag: &[u8; 4]| tables[tag].0;
        let units_per_em = u16at(bytes, t(b"head") + 18).ok_or("bad head")?;
        let loca_long = i16at(bytes, t(b"head") + 50).ok_or("bad head")? == 1;
        let num_glyphs = u16at(bytes, t(b"maxp") + 4).ok_or("bad maxp")?;
        let n_h = u16at(bytes, t(b"hhea") + 34).ok_or("bad hhea")?;
        let cmap = read_cmap(bytes, t(b"cmap"))?;
        let (hmtx, loca, glyf) = (t(b"hmtx"), t(b"loca"), t(b"glyf"));
        Ok(Ttf { bytes, tables, units_per_em, loca_long, num_glyphs, n_h, cmap, hmtx, loca, glyf })
    }
    fn loca(&self, g: usize) -> usize {
        if self.loca_long {
            u32at(self.bytes, self.loca + 4 * g).unwrap_or(0)
        } else {
            2 * u16at(self.bytes, self.loca + 2 * g).unwrap_or(0)
        }
    }
    pub fn glyph(&self, cp: u32) -> usize {
        self.cmap.get(&cp).copied().unwrap_or(0) as usize
    }
    pub fn has(&self, cp: u32) -> bool {
        self.glyph(cp) != 0
    }
    pub fn advance(&self, g: usize) -> usize {
        u16at(self.bytes, self.hmtx + 4 * g.min(self.n_h.saturating_sub(1))).unwrap_or(0)
    }
    fn glyf(&self, g: usize) -> &'static [u8] {
        if g >= self.num_glyphs {
            return &[];
        }
        let (a, z) = (self.loca(g), self.loca(g + 1));
        if z > a { self.bytes.get(self.glyf + a..(self.glyf + z).min(self.bytes.len())).unwrap_or(&[]) } else { &[] }
    }
    fn table(&self, tag: &[u8; 4]) -> Option<&'static [u8]> {
        self.tables.get(tag).map(|(off, len)| &self.bytes[*off..(*off + *len).min(self.bytes.len())])
    }
}

fn rank(fmt: usize, p: usize, e: usize) -> usize {
    if fmt == 12 && (p == 3 || p == 0) {
        0
    } else if fmt == 4 && p == 3 && e == 1 {
        1
    } else if fmt == 4 && p == 0 {
        2
    } else {
        9
    }
}

fn read_cmap(b: &[u8], at: usize) -> Result<HashMap<u32, u16>, String> {
    let mut subs: Vec<(usize, usize, usize, usize)> = Vec::new();
    let n = u16at(b, at + 2).ok_or("bad cmap")?;
    for i in 0..n {
        let p = u16at(b, at + 4 + 8 * i).ok_or("bad cmap")?;
        let e = u16at(b, at + 6 + 8 * i).ok_or("bad cmap")?;
        let off = at + u32at(b, at + 8 + 8 * i).ok_or("bad cmap")?;
        let fmt = u16at(b, off).ok_or("bad cmap")?;
        subs.push((p, e, off, fmt));
    }
    let Some((_, _, off, fmt)) =
        subs.iter().filter(|(p, e, _, fmt)| rank(*fmt, *p, *e) < 9).min_by_key(|(p, e, _, fmt)| rank(*fmt, *p, *e)).copied()
    else {
        return Err("font has no Unicode cmap".into());
    };
    let mut map = HashMap::new();
    if fmt == 12 {
        let n = u32at(b, off + 12).ok_or("bad cmap")?;
        for i in 0..n {
            let g = off + 16 + 12 * i;
            let a = u32at(b, g).ok_or("bad cmap")? as u32;
            let z = u32at(b, g + 4).ok_or("bad cmap")? as u32;
            let gid = u32at(b, g + 8).ok_or("bad cmap")? as u32;
            for c in a..=z.min(0x10ffff) {
                map.insert(c, (gid + (c - a)) as u16);
            }
        }
        return Ok(map);
    }
    let seg_x2 = u16at(b, off + 6).ok_or("bad cmap")?;
    let ends = off + 14;
    let starts = ends + seg_x2 + 2;
    let deltas = starts + seg_x2;
    let ranges = deltas + seg_x2;
    for k in 0..seg_x2 / 2 {
        let end = u16at(b, ends + 2 * k).ok_or("bad cmap")? as u32;
        let start = u16at(b, starts + 2 * k).ok_or("bad cmap")? as u32;
        let delta = i16at(b, deltas + 2 * k).ok_or("bad cmap")? as i32;
        let ro = u16at(b, ranges + 2 * k).ok_or("bad cmap")?;
        for c in start..=end {
            if c == 0xffff {
                break;
            }
            let gid = if ro == 0 {
                (c as i32 + delta) & 0xffff
            } else {
                let gi = u16at(b, ranges + 2 * k + ro + 2 * (c - start) as usize).ok_or("bad cmap")? as i32;
                if gi == 0 { 0 } else { (gi + delta) & 0xffff }
            };
            if gid != 0 {
                map.insert(c, gid as u16);
            }
        }
    }
    Ok(map)
}

/// A glyph's contours in font units, y up: points `(x, y, on_curve)`, composites resolved.
fn glyph_contours(ttf: &Ttf, gid: usize, depth: usize) -> Vec<Vec<(f64, f64, bool)>> {
    let g = ttf.glyf(gid);
    if g.len() < 10 || depth > 6 {
        return Vec::new();
    }
    let nc = i16at(g, 0).unwrap_or(0);
    if nc >= 0 {
        return simple(g, nc as usize);
    }
    let mut out = Vec::new();
    let mut p = 10usize;
    for _ in 0..64 {
        if p + 4 > g.len() {
            break;
        }
        let flags = u16at(g, p).unwrap_or(0);
        let cid = u16at(g, p + 2).unwrap_or(0);
        p += 4;
        let mut dx = 0i32;
        let mut dy = 0i32;
        if flags & 1 != 0 {
            if flags & 2 != 0 {
                dx = i16at(g, p).unwrap_or(0) as i32;
                dy = i16at(g, p + 2).unwrap_or(0) as i32;
            }
            p += 4;
        } else {
            if flags & 2 != 0 {
                dx = (*g.get(p).unwrap_or(&0) as i8) as i32;
                dy = (*g.get(p + 1).unwrap_or(&0) as i8) as i32;
            }
            p += 2;
        }
        let mut a = 1.0;
        let mut b = 0.0;
        let mut c = 0.0;
        let mut d = 1.0;
        let f2 = |o: usize| i16at(g, o).unwrap_or(0) as f64 / 16384.0;
        if flags & 8 != 0 {
            a = f2(p);
            d = a;
            p += 2;
        } else if flags & 0x40 != 0 {
            a = f2(p);
            d = f2(p + 2);
            p += 4;
        } else if flags & 0x80 != 0 {
            a = f2(p);
            b = f2(p + 2);
            c = f2(p + 4);
            d = f2(p + 6);
            p += 8;
        }
        for ct in glyph_contours(ttf, cid, depth + 1) {
            out.push(ct.into_iter().map(|(x, y, on)| (a * x + c * y + dx as f64, b * x + d * y + dy as f64, on)).collect());
        }
        if flags & 0x20 == 0 {
            break;
        }
    }
    out
}

fn simple(g: &[u8], nc: usize) -> Vec<Vec<(f64, f64, bool)>> {
    if nc == 0 {
        return Vec::new();
    }
    let mut ends = Vec::new();
    for i in 0..nc {
        ends.push(u16at(g, 10 + 2 * i).unwrap_or(0));
    }
    let n = *ends.last().unwrap_or(&0) + 1;
    let mut p = 10 + 2 * nc;
    let ilen = u16at(g, p).unwrap_or(0);
    p += 2 + ilen;
    let mut flags: Vec<u8> = Vec::new();
    while flags.len() < n && p < g.len() {
        let f = g[p];
        p += 1;
        flags.push(f);
        if f & 8 != 0 && p < g.len() {
            let mut r = g[p];
            p += 1;
            while r > 0 && flags.len() < n {
                flags.push(f);
                r -= 1;
            }
        }
    }
    let mut xs = Vec::with_capacity(n);
    let mut x = 0i32;
    for f in flags.iter().take(n) {
        if f & 2 != 0 {
            let d = *g.get(p).unwrap_or(&0) as i32;
            p += 1;
            x += if f & 16 != 0 { d } else { -d };
        } else if f & 16 == 0 {
            x += i16at(g, p).unwrap_or(0) as i32;
            p += 2;
        }
        xs.push(x);
    }
    let mut ys = Vec::with_capacity(n);
    let mut y = 0i32;
    for f in flags.iter().take(n) {
        if f & 4 != 0 {
            let d = *g.get(p).unwrap_or(&0) as i32;
            p += 1;
            y += if f & 32 != 0 { d } else { -d };
        } else if f & 32 == 0 {
            y += i16at(g, p).unwrap_or(0) as i32;
            p += 2;
        }
        ys.push(y);
    }
    let mut out = Vec::new();
    let mut s = 0usize;
    for e in ends {
        let mut pts = Vec::new();
        for i in s..=e.min(n.saturating_sub(1)) {
            pts.push((xs[i] as f64, ys[i] as f64, flags.get(i).is_some_and(|f| f & 1 != 0)));
        }
        out.push(pts);
        s = e + 1;
    }
    out
}

/// A contour of on/off-curve points → a closed polyline, quadratic segments flattened to `tol` font units.
fn flatten(pts: &[(f64, f64, bool)], tol: f64) -> Vec<[f64; 2]> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let first = pts.iter().position(|q| q.2);
    let seq: Vec<(f64, f64, bool)> = match first {
        Some(f) if f > 0 => pts[f..].iter().chain(pts[..f].iter()).copied().collect(),
        None => {
            let m = ((pts[0].0 + pts[pts.len() - 1].0) / 2.0, (pts[0].1 + pts[pts.len() - 1].1) / 2.0, true);
            std::iter::once(m).chain(pts.iter().copied()).collect()
        }
        _ => pts.to_vec(),
    };
    let mut out = vec![[seq[0].0, seq[0].1]];
    let mut cur = seq[0];
    let quad = |out: &mut Vec<[f64; 2]>, p0: (f64, f64), p1: (f64, f64), p2: (f64, f64)| {
        let dev = js::hypot2(p0.0 - 2.0 * p1.0 + p2.0, p0.1 - 2.0 * p1.1 + p2.1);
        let n = js::max(1.0, js::min(32.0, (dev / (4.0 * tol)).sqrt().ceil()));
        let n = n as usize;
        for k in 1..n {
            let u = k as f64 / n as f64;
            let a = (1.0 - u) * (1.0 - u);
            let b = 2.0 * u * (1.0 - u);
            let c = u * u;
            out.push([a * p0.0 + b * p1.0 + c * p2.0, a * p0.1 + b * p1.1 + c * p2.1]);
        }
    };
    let mut i = 1usize;
    while i <= seq.len() {
        let q = if i == seq.len() { seq[0] } else { seq[i] };
        if q.2 {
            if i < seq.len() {
                out.push([q.0, q.1]);
            }
            cur = q;
            i += 1;
            continue;
        }
        let nx = if i + 1 >= seq.len() { seq[0] } else { seq[i + 1] };
        if nx.2 {
            quad(&mut out, (cur.0, cur.1), (q.0, q.1), (nx.0, nx.1));
            if i + 1 < seq.len() {
                out.push([nx.0, nx.1]);
            }
            cur = nx;
            i += 2;
        } else {
            let m = ((q.0 + nx.0) / 2.0, (q.1 + nx.1) / 2.0, true);
            quad(&mut out, (cur.0, cur.1), (q.0, q.1), (m.0, m.1));
            out.push([m.0, m.1]);
            cur = m;
            i += 1;
        }
    }
    out
}

fn read_kern_pairs(ttf: &Ttf) -> HashMap<(u16, u16), i16> {
    let mut map = HashMap::new();
    let Some(raw) = ttf.table(b"kern") else { return map };
    if raw.len() < 4 || u16at(raw, 0).unwrap_or(0) != 0 {
        return map;
    }
    let mut at = 4usize;
    let mut n = u16at(raw, 2).unwrap_or(0);
    while n > 0 && at + 14 <= raw.len() {
        let len = u16at(raw, at + 2).unwrap_or(0);
        let cov = u16at(raw, at + 4).unwrap_or(0);
        let np = u16at(raw, at + 6).unwrap_or(0);
        if (cov >> 8) == 0 && (cov & 1) != 0 && (cov & 4) == 0 {
            let mut p = at + 14;
            for _ in 0..np {
                if p + 6 > raw.len() {
                    break;
                }
                let key = (u16at(raw, p).unwrap_or(0) as u16, u16at(raw, p + 2).unwrap_or(0) as u16);
                let val = i16at(raw, p + 4).unwrap_or(0);
                if cov & 8 != 0 {
                    map.insert(key, val);
                } else {
                    let e = map.entry(key).or_insert(0i16);
                    *e = e.saturating_add(val);
                }
                p += 6;
            }
        }
        if len < 14 {
            break;
        }
        at += len;
        n -= 1;
    }
    map
}

/// A parsed font with what `layoutText` reads.
#[derive(Clone, Debug)]
pub struct Font {
    pub ttf: Ttf,
    pub cap_height: f64,
    pub kern: HashMap<(u16, u16), i16>,
    pub kern_pairs: usize,
    pub digit_width: usize,
}
/// A glyph's outline in font units: its flattened loops and its advance.
#[derive(Clone, Debug)]
pub struct Outline {
    pub loops: Vec<Vec<[f64; 2]>>,
    pub advance: usize,
    pub has: bool,
}

impl Font {
    pub fn parse(bytes: &'static [u8]) -> Result<Font, String> {
        let ttf = Ttf::parse(bytes)?;
        let upm = ttf.units_per_em as f64;
        let tol = upm * 0.0012;
        let outline = |cp: u32| -> Outline {
            let mut gid = ttf.glyph(cp);
            let has = gid != 0;
            if !has {
                gid = 0;
            }
            let loops: Vec<Vec<[f64; 2]>> = if has {
                glyph_contours(&ttf, gid, 0).iter().map(|c| flatten(c, tol)).filter(|l| l.len() >= 3).collect()
            } else {
                Vec::new()
            };
            Outline { loops, advance: ttf.advance(gid), has }
        };
        let mut cap = 0.0f64;
        for l in &outline(0x48).loops {
            for q in l {
                if q[1] > cap {
                    cap = q[1];
                }
            }
        }
        if !(cap > 0.0) {
            cap = upm * 0.7;
        }
        let pairs = read_kern_pairs(&ttf);
        let mut wide = 0usize;
        for c in 0x30..=0x39 {
            wide = wide.max(outline(c).advance);
        }
        Ok(Font { ttf, cap_height: cap, kern_pairs: pairs.len(), kern: pairs, digit_width: wide })
    }
}

/// `ensureFont` / `parseFont`: the font for a family and style (parsed once; the bytes are the vendored copy).
pub fn load_font(family: &str, bold: bool, italic: bool) -> Result<Arc<Font>, String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Font>>>> = OnceLock::new();
    let key = format!("{family}|{bold}|{italic}");
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(f) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return Ok(f);
    }
    let Some(bytes) = font_bytes(family, bold, italic) else {
        return Err(t("model.sketch.text.bad_font", &[]));
    };
    let f = Arc::new(Font::parse(bytes)?);
    if let Ok(mut c) = cache.lock() {
        c.insert(key, f.clone());
    }
    Ok(f)
}

/// `layoutText(font, { text, size, align, kern, tracking, tabular })`: the closed loops in the text's own frame.
pub fn layout_text(
    font: &Font,
    text: &str,
    size: f64,
    align: &str,
    kern: bool,
    tracking: f64,
    tabular: bool,
    outline: &mut dyn FnMut(u32) -> Outline,
) -> Result<Vec<Vec<f64>>, String> {
    let k = size / font.cap_height;
    let clean = text.replace('\r', "").replace('\t', "    ");
    let track = tracking / 100.0 * font.cap_height;
    let wide = if tabular && font.digit_width > 0 { font.digit_width } else { 0 };
    let mut out: Vec<Vec<f64>> = Vec::new();
    for (li, line) in clean.split('\n').enumerate() {
        let mut pen = 0.0f64;
        let mut prev: Option<u32> = None;
        let mut prev_loops: Vec<Vec<[f64; 2]>> = Vec::new();
        let mut placed: Vec<Vec<[f64; 2]>> = Vec::new();
        for ch in line.chars() {
            let cp = ch as u32;
            let g = outline(cp);
            let mut adv = if g.has || cp == 0x20 { g.advance as f64 } else { outline(0x20).advance as f64 };
            let mut inset = 0.0f64;
            if wide > 0 && (0x30..=0x39).contains(&cp) {
                inset = (wide as f64 - adv) / 2.0;
                adv = wide as f64;
            }
            if let Some(pv) = prev {
                pen += track;
                if kern
                    && !(wide > 0 && (0x30..=0x39).contains(&cp) && (0x30..=0x39).contains(&pv))
                    && let Some(v) = font.kern.get(&(font.ttf.glyph(pv) as u16, font.ttf.glyph(cp) as u16))
                {
                    pen += *v as f64;
                }
            }
            let mine: Vec<Vec<[f64; 2]>> = g.loops.iter().map(|l| l.iter().map(|q| [pen + inset + q[0], q[1]]).collect()).collect();
            if tracking < 0.0 && !prev_loops.is_empty() && crosses(&prev_loops, &mine) {
                return Err(t("model.sketch.text.cross", &[]));
            }
            for l in &mine {
                placed.push(l.clone());
            }
            if !mine.is_empty() {
                prev_loops = mine;
            }
            pen += adv;
            prev = Some(cp);
        }
        let w = pen;
        let shift = match align {
            "center" => -w / 2.0,
            "right" => -w,
            _ => 0.0,
        };
        let dy = -(li as f64) * font.ttf.units_per_em as f64 * 1.2;
        for l in &placed {
            let mut pts: Vec<[f64; 2]> = l.iter().map(|q| [r4((q[0] + shift) * k), r4((q[1] + dy) * k)]).collect();
            let n = pts.len();
            pts = pts
                .iter()
                .enumerate()
                .filter(|(i, q)| {
                    let p = pts[(i + n - 1) % n];
                    q[0] != p[0] || q[1] != p[1]
                })
                .map(|(_, q)| *q)
                .collect();
            if pts.len() < 3 {
                continue;
            }
            pts.reverse();
            out.push(pts.iter().flat_map(|q| [q[0], q[1]]).collect());
        }
    }
    Ok(out)
}

fn r4(v: f64) -> f64 {
    js::round(v * 1e4) / 1e4
}

fn box_of(l: &[[f64; 2]]) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for q in l {
        b[0] = b[0].min(q[0]);
        b[1] = b[1].min(q[1]);
        b[2] = b[2].max(q[0]);
        b[3] = b[3].max(q[1]);
    }
    b
}
fn ccw(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn crosses(a: &[Vec<[f64; 2]>], b: &[Vec<[f64; 2]>]) -> bool {
    for la in a {
        let ba = box_of(la);
        for lb in b {
            let bb = box_of(lb);
            if ba[2] <= bb[0] || bb[2] <= ba[0] || ba[3] <= bb[1] || bb[3] <= ba[1] {
                continue;
            }
            for i in 0..la.len() {
                let (p1, p2) = (la[i], la[(i + 1) % la.len()]);
                for j in 0..lb.len() {
                    let (q1, q2) = (lb[j], lb[(j + 1) % lb.len()]);
                    if ccw(p1, p2, q1) * ccw(p1, p2, q2) < 0.0 && ccw(q1, q2, p1) * ccw(q1, q2, p2) < 0.0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// `TEXT_DEFAULTS` (0.14 MW.550: a new text is kerned).
pub const TEXT_DEFAULTS: [(&str, Value); 3] = [("text", Value::Null), ("font", Value::Null), ("size", Value::Null)];

/// `checkFields(f)`: a clean set of text fields, or the message.
pub fn check_fields(f: &Value) -> Result<(), String> {
    let text = f.get("text").and_then(Value::as_str).unwrap_or("");
    if text.trim().is_empty() {
        return Err(t("model.sketch.text.empty", &[]));
    }
    if js::len16(text) > crate::sketch_text::MAX_CHARS {
        return Err(t("model.sketch.text.too_long", &[("n", crate::i18n::F::from(crate::sketch_text::MAX_CHARS))]));
    }
    if !crate::sketch_text::FAMILIES.contains(&f.get("font").and_then(Value::as_str).unwrap_or("")) {
        return Err(t("model.sketch.text.bad_font", &[]));
    }
    let size = jv::as_num(f.get("size")).unwrap_or(f64::NAN);
    if !(size > 0.0 && size <= 1e5) {
        return Err(t("model.sketch.text.bad_size", &[]));
    }
    for k in ["x", "y", "angle"] {
        let v = jv::as_num(f.get(k)).unwrap_or(f64::NAN);
        if !v.is_finite() || v.abs() >= 1e9 {
            return Err(t("model.sketch.text.bad_place", &[]));
        }
    }
    if !crate::sketch_text::ALIGNS.contains(&f.get("align").and_then(Value::as_str).unwrap_or("")) {
        return Err(t("model.sketch.text.bad_align", &[]));
    }
    if let Some(tv) = f.get("tracking").filter(|v| !v.is_null()) {
        let v = jv::as_num(Some(tv)).unwrap_or(f64::NAN);
        if !(crate::sketch_text::TRACKING_MIN..=crate::sketch_text::TRACKING_MAX).contains(&v) {
            return Err(t(
                "model.sketch.text.bad_tracking",
                &[
                    ("min", crate::i18n::F::from(crate::sketch_text::TRACKING_MIN)),
                    ("max", crate::i18n::F::from(crate::sketch_text::TRACKING_MAX)),
                ],
            ));
        }
    }
    Ok(())
}

fn outline_for(font: &Font) -> impl FnMut(u32) -> Outline + '_ {
    let tol = font.ttf.units_per_em as f64 * 0.0012;
    move |cp: u32| -> Outline {
        let mut gid = font.ttf.glyph(cp);
        let has = gid != 0;
        if !has {
            gid = 0;
        }
        let loops: Vec<Vec<[f64; 2]>> = if has {
            glyph_contours(&font.ttf, gid, 0).iter().map(|c| flatten(c, tol)).filter(|l| l.len() >= 3).collect()
        } else {
            Vec::new()
        };
        Outline { loops, advance: font.ttf.advance(gid), has }
    }
}

/// `layoutText(font, rec)` for a text record.
pub fn layout_record(font: &Font, rec: &Value) -> Result<Vec<Vec<f64>>, String> {
    let mut outline = outline_for(font);
    layout_text(
        font,
        jv::s(rec, "text"),
        jv::n(rec, "size"),
        jv::s(rec, "align"),
        jv::truthy(rec.get("kern")),
        if jv::truthy(rec.get("tracking")) { jv::n(rec, "tracking") } else { 0.0 },
        jv::truthy(rec.get("tabular")),
        &mut outline,
    )
}

/// `bake(rec, font)`: the record's own fields → its loops; none when no letter has an outline.
pub fn bake(rec: &mut Value, font: &Font) -> Result<(), String> {
    let loops = layout_record(font, rec)?;
    if loops.is_empty() {
        return Err(t("model.sketch.text.no_letters", &[]));
    }
    jv::set(rec, "loops", Value::Array(loops.into_iter().map(|l| Value::Array(l.into_iter().map(Value::from).collect())).collect()));
    Ok(())
}

/// `addText(sk, opts, font)`: a new text record (its loops baked), returns the record.
pub fn add_text(sk: &mut Value, opts: &Value, font: &Font) -> Result<Value, String> {
    let mut f = jv::obj(vec![
        ("text", "Text".into()),
        ("font", "sans".into()),
        ("size", jv::num(10.0)),
        ("x", jv::num(0.0)),
        ("y", jv::num(0.0)),
        ("angle", jv::num(0.0)),
        ("align", "left".into()),
        ("kern", true.into()),
    ]);
    if let Some(o) = opts.as_object() {
        for (k, v) in o {
            if !v.is_null() {
                jv::set(&mut f, k, v.clone());
            }
        }
    }
    check_fields(&f)?;
    let n = jv::arr(sk.get("texts")).len();
    if n >= crate::sketch_text::MAX_TEXTS {
        return Err(t("model.sketch.text.too_many", &[("n", crate::i18n::F::from(crate::sketch_text::MAX_TEXTS))]));
    }
    let id = sketch::next_id(sk, "t");
    let mut rec = jv::obj(vec![("id", id.into()), ("text", jv::s(&f, "text").into()), ("font", jv::s(&f, "font").into())]);
    for k in ["bold", "italic"] {
        if jv::truthy(f.get(k)) {
            jv::set(&mut rec, k, true.into());
        }
    }
    for k in ["size", "x", "y", "angle"] {
        jv::set(&mut rec, k, jv::num(jv::n(&f, k)));
    }
    jv::set(&mut rec, "align", jv::s(&f, "align").into());
    for k in ["kern", "tabular"] {
        if jv::truthy(f.get(k)) {
            jv::set(&mut rec, k, true.into());
        }
    }
    if jv::truthy(f.get("tracking")) {
        jv::set(&mut rec, "tracking", jv::num(jv::n(&f, "tracking")));
    }
    jv::set(&mut rec, "loops", Value::Array(Vec::new()));
    bake(&mut rec, font)?;
    if !jv::arr(sk.get("texts")).is_empty() || sk.get("texts").is_some() {
        if let Some(arr) = sk.get_mut("texts").and_then(Value::as_array_mut) {
            arr.push(rec.clone());
        }
    } else if let Some(o) = sk.as_object_mut() {
        o.insert("texts".into(), Value::Array(vec![rec.clone()]));
    }
    Ok(rec)
}

/// `changeText(sk, id, changes, font)`: edits a record; a reshape (words, family, style, size, alignment, spacing) needs
/// the font and rebakes the outlines; a refused layout leaves the record as it was.
pub fn change_text(sk: &mut Value, id: &str, changes: &Value, font: Option<&Font>) -> Result<Value, String> {
    let Some(i) = jv::arr(sk.get("texts")).iter().position(|r| jv::is_str(r.get("id"), id)) else {
        return Err(t("model.sketch.text.gone", &[]));
    };
    let mut rec = jv::arr(sk.get("texts")).get(i).cloned().unwrap_or(Value::Null);
    let mut next = jv::obj(vec![
        ("text", jv::s(&rec, "text").into()),
        ("font", jv::s(&rec, "font").into()),
        ("bold", jv::truthy(rec.get("bold")).into()),
        ("italic", jv::truthy(rec.get("italic")).into()),
        ("size", jv::num(jv::n(&rec, "size"))),
        ("x", jv::num(jv::n(&rec, "x"))),
        ("y", jv::num(jv::n(&rec, "y"))),
        ("angle", jv::num(jv::n(&rec, "angle"))),
        ("align", jv::s(&rec, "align").into()),
        ("kern", jv::truthy(rec.get("kern")).into()),
        ("tracking", jv::num(if jv::truthy(rec.get("tracking")) { jv::n(&rec, "tracking") } else { 0.0 })),
        ("tabular", jv::truthy(rec.get("tabular")).into()),
    ]);
    if let Some(c) = changes.as_object() {
        for (k, v) in c {
            jv::set(&mut next, k, v.clone());
        }
    }
    check_fields(&next)?;
    let flag = |k: &str| jv::truthy(rec.get(k)) != jv::truthy(next.get(k));
    let reshape = jv::s(&rec, "text") != jv::s(&next, "text")
        || jv::s(&rec, "font") != jv::s(&next, "font")
        || flag("bold")
        || flag("italic")
        || jv::n(&rec, "size") != jv::n(&next, "size")
        || jv::s(&rec, "align") != jv::s(&next, "align")
        || flag("kern")
        || (if jv::truthy(rec.get("tracking")) { jv::n(&rec, "tracking") } else { 0.0 })
            != (if jv::truthy(next.get("tracking")) { jv::n(&next, "tracking") } else { 0.0 })
        || flag("tabular");
    if reshape && font.is_none() {
        return Err(t("model.sketch.text.font_wait", &[]));
    }
    for k in ["text", "font", "size", "x", "y", "angle", "align"] {
        if matches!(k, "text" | "font" | "align") {
            jv::set(&mut rec, k, jv::s(&next, k).into());
        } else {
            jv::set(&mut rec, k, jv::num(jv::n(&next, k)));
        }
    }
    for k in ["bold", "italic", "kern", "tabular"] {
        if jv::truthy(next.get(k)) {
            jv::set(&mut rec, k, true.into());
        } else {
            jv::del(&mut rec, k);
        }
    }
    if jv::truthy(next.get("tracking")) {
        jv::set(&mut rec, "tracking", jv::num(jv::n(&next, "tracking")));
    } else {
        jv::del(&mut rec, "tracking");
    }
    if reshape && let Some(fon) = font {
        let before = rec.clone();
        if let Err(e) = bake(&mut rec, fon) {
            rec = before;
            jv::set(
                &mut rec,
                "loops",
                jv::arr(jv::arr(sk.get("texts")).get(i).and_then(|r| r.get("loops")))
                    .iter()
                    .cloned()
                    .fold(Value::Array(Vec::new()), |acc, _| acc),
            );
            return Err(e);
        }
    }
    if let Some(c) = changes.as_object()
        && c.contains_key("stencil")
    {
        match c.get("stencil") {
            None | Some(Value::Null) => jv::del(&mut rec, "stencil"),
            Some(k) => {
                let w = jv::as_num(k.get("width")).unwrap_or(f64::NAN);
                if !(w > 0.0 && w <= 1e5) {
                    return Err(t("model.sketch.text.stencil_width", &[]));
                }
                if let Some(h) = k.get("height").filter(|h| !h.is_null()) {
                    let hv = jv::as_num(Some(h)).unwrap_or(f64::NAN);
                    if !(hv > 0.0 && hv <= 1e5) {
                        return Err(t("model.sketch.text.stencil_height", &[]));
                    }
                }
                let mut st = jv::obj(vec![
                    ("width", jv::num(w)),
                    ("count", if jv::as_num(k.get("count")).map(|x| x as i64) == Some(2) { 2.into() } else { 1.into() }),
                    ("angle", jv::num(if let Some(a) = jv::as_num(k.get("angle")).filter(|a| a.is_finite()) { a } else { 0.0 })),
                ]);
                if let Some(h) = k.get("height").filter(|h| !h.is_null()).and_then(|h| jv::as_num(Some(h))).filter(|h| *h > 0.0) {
                    jv::set(&mut st, "height", jv::num(h));
                }
                jv::set(&mut rec, "stencil", st);
            }
        }
    }
    if let Some(arr) = sk.get_mut("texts").and_then(Value::as_array_mut) {
        arr[i] = rec.clone();
    }
    Ok(rec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fonts_parse_and_layout_letters_like_the_js() {
        let f = load_font("sans", false, false).expect("sans");
        assert!(f.cap_height > 0.0);
        assert!(f.kern_pairs > 0, "Liberation Sans has kern pairs");
        let mut outline = outline_for(&f);
        let loops = layout_text(&f, "Hi", 10.0, "left", false, 0.0, false, &mut outline).expect("layout");
        assert_eq!(loops.len() >= 2, true);
        for l in &loops {
            assert_eq!(l.len() % 2, 0);
            assert!(l.len() >= 6);
            assert!(l.iter().all(|x| x.is_finite()));
        }
        // a 10 mm capital is 10 mm high: the H's outline reaches capHeight × k
        let h = layout_text(&f, "H", 10.0, "left", false, 0.0, false, &mut outline).expect("H");
        let maxy = h.iter().flat_map(|l| l.iter().skip(1).step_by(2)).fold(f64::NEG_INFINITY, |a, &b| a.max(b));
        assert!((maxy - 10.0).abs() < 1e-3, "{maxy}");
        // center and right shift the same outlines
        let l = layout_text(&f, "H", 10.0, "left", false, 0.0, false, &mut outline).unwrap_or_default();
        let c = layout_text(&f, "H", 10.0, "center", false, 0.0, false, &mut outline).unwrap_or_default();
        let r = layout_text(&f, "H", 10.0, "right", false, 0.0, false, &mut outline).unwrap_or_default();
        let minx = |v: &Vec<Vec<f64>>| v.iter().flat_map(|l| l.iter().step_by(2)).fold(f64::INFINITY, |a, &b| a.min(b));
        assert!(minx(&c) < minx(&l) && minx(&r) < minx(&c));
        // two lines drop 1.2 em; tabs are four spaces; a missing glyph is skipped but keeps the space width
        let two = layout_text(&f, "H\nH", 10.0, "left", false, 0.0, false, &mut outline).unwrap_or_default();
        assert!(two.len() > l.len());
        let tab = layout_text(&f, "H\tH", 10.0, "left", false, 0.0, false, &mut outline).unwrap_or_default();
        let sp = layout_text(&f, "H    H", 10.0, "left", false, 0.0, false, &mut outline).unwrap_or_default();
        assert_eq!(tab, sp);
        // tracking widens; kerning needs a pair; tabular figures share the widest cell
        let wide = layout_text(&f, "HH", 10.0, "left", false, 25.0, false, &mut outline).unwrap_or_default();
        let narrow = layout_text(&f, "HH", 10.0, "left", false, 0.0, false, &mut outline).unwrap_or_default();
        let wmax = |v: &Vec<Vec<f64>>| v.iter().flat_map(|l| l.iter().step_by(2)).fold(f64::NEG_INFINITY, |a, &b| a.max(b));
        assert!(wmax(&wide) > wmax(&narrow));
    }

    #[test]
    fn add_and_change_text_bake_the_loops_and_refuse_bad_ones() {
        let f = load_font("sans", false, false).expect("sans");
        let mut sk = crate::sketch::new_sketch();
        let rec = add_text(&mut sk, &json!({"text": "Hi", "size": 10}), &f).unwrap_or(Value::Null);
        assert_eq!(jv::s(&rec, "id"), "t1");
        assert!(jv::s(&rec, "font") == "sans" && jv::truthy(rec.get("kern")));
        assert!(jv::arr(rec.get("loops")).len() >= 2);
        assert_eq!(jv::arr(sk.get("texts")).len(), 1);
        let got = change_text(&mut sk, "t1", &json!({"x": 5, "angle": 30}), None).unwrap_or(Value::Null);
        assert_eq!(jv::n(&got, "x"), 5.0);
        assert_eq!(jv::n(&got, "angle"), 30.0);
        assert!(change_text(&mut sk, "t1", &json!({"text": "Yo"}), None).is_err(), "words need the font");
        let got = change_text(&mut sk, "t1", &json!({"text": "Yo", "bold": true}), Some(&f)).unwrap_or(Value::Null);
        assert_eq!(jv::s(&got, "text"), "Yo");
        assert!(jv::truthy(got.get("bold")));
        let got = change_text(&mut sk, "t1", &json!({"stencil": {"width": 1.5, "count": 2, "angle": 45, "height": 3}}), Some(&f))
            .unwrap_or(Value::Null);
        assert_eq!(got.get("stencil").and_then(|s| s.get("count")).and_then(Value::as_i64), Some(2));
        let got = change_text(&mut sk, "t1", &json!({"stencil": null}), None).unwrap_or(Value::Null);
        assert!(got.get("stencil").is_none());
        assert!(add_text(&mut sk, &json!({"text": "x", "font": "comic"}), &f).is_err());
        assert!(add_text(&mut sk, &json!({"text": "x", "size": 0}), &f).is_err());
        assert!(add_text(&mut sk, &json!({"text": "x", "tracking": 300}), &f).is_err());
        assert!(change_text(&mut sk, "nope", &json!({}), Some(&f)).is_err());
        let spaced = add_text(&mut sk, &json!({"text": "Hi", "tracking": -20}), &f).unwrap_or(Value::Null);
        assert!(spaced.get("tracking").is_some());
    }

    fn js_hash(loops: &[Vec<f64>]) -> String {
        // JSON.stringify(loops): numbers as JS writes them, brackets and commas only
        let mut s = String::from("[");
        for (i, l) in loops.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push('[');
            for (j, v) in l.iter().enumerate() {
                if j > 0 {
                    s.push(',');
                }
                s.push_str(&js::num_str(*v));
            }
            s.push(']');
        }
        s.push(']');
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for b in s.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{h:016x}")
    }

    #[test]
    fn layout_matches_the_js_under_node_byte_for_byte() {
        // the hashes the JS `layoutText` gives under Node for these fonts (see the round notes: the oracle script)
        let cases: [(&str, bool, bool, &str, f64, &str, bool, f64, bool, &str); 7] = [
            ("sans", false, false, "H", 10.0, "left", false, 0.0, false, "45d352f69322e74f"),
            ("sans", false, false, "Hi", 10.0, "left", false, 0.0, false, "c588031985ec0059"),
            ("sans", false, false, "AV", 12.5, "left", true, 0.0, false, "30a7fc50d14547ff"),
            ("sans", true, false, "123", 8.0, "center", false, 0.0, true, "83d0293cdaf37422"),
            ("serif", false, true, "Hello", 14.0, "right", true, 5.0, false, "98e27ff8f4ea4706"),
            ("mono", false, false, "A\tB\nC", 9.0, "left", false, 0.0, false, "e936d8d9817ad88e"),
            ("sans", false, false, "AV", 10.0, "left", true, -5.0, false, "c0219f0135a3eb46"),
        ];
        let mut bad = Vec::new();
        for (family, bold, italic, text, size, align, kern, tracking, tabular, want) in cases {
            let f = load_font(family, bold, italic).expect("font");
            let mut outline = outline_for(&f);
            let loops = layout_text(&f, text, size, align, kern, tracking, tabular, &mut outline).expect("layout");
            let got = js_hash(&loops);
            if got != want {
                bad.push(format!("{family} {bold} {italic} {text:?} {size} {align} {kern} {tracking} {tabular}: {got} != {want}"));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}

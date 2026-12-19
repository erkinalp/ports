//! `report/pdf-font.js` — a TrueType font embedded in a plotted PDF, subset to the letters the drawing uses.
//! DOM-free, no library: written from the OpenType spec (the `sfnt` tables) and ISO 32000-1 (§9.7 composite fonts,
//! §9.10.3 ToUnicode CMaps).
//!
//!   read_ttf(bytes)                 → font { unitsPerEm, numGlyphs, glyph(cp) → gid | 0, advance(gid) (font units), … }
//!   FontUse::new(font)              collects what the pages use: encode(text) → { hex, width (1/1000 em), missing }
//!   subset_ttf(font, gids)          → { bytes (a smaller TrueType font: these glyphs from id 1, in this order),
//!                                       new_gid(old), n }
//!   font_objects(use, first, pack)  → { objects: [{ n, parts }] (Type0, CIDFont, descriptor, font file, ToUnicode), … }

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]

use crate::js::{ns, round};
use std::collections::{BTreeMap, HashMap};
use unicode_normalization::UnicodeNormalization;

/* stand-ins for characters a font lacks (the same table as CadCraft's font.js) */
const SUBST: &[(char, char)] = &[('⌀', 'Ø'), ('−', '-'), ('′', '\''), ('″', '"'), ('\t', ' ')];

fn subst(c: char) -> Option<char> {
    SUBST.iter().find(|(k, _)| *k == c).map(|(_, v)| *v)
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    let a = b.get(o).copied().unwrap_or(0);
    let c = b.get(o.saturating_add(1)).copied().unwrap_or(0);
    u16::from_be_bytes([a, c])
}
fn i16_at(b: &[u8], o: usize) -> i16 {
    u16_at(b, o) as i16
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    let mut v = 0u32;
    for k in 0..4usize {
        v = (v << 8) | u32::from(b.get(o.saturating_add(k)).copied().unwrap_or(0));
    }
    v
}
fn put16(b: &mut [u8], o: usize, v: u16) {
    b[o] = (v >> 8) as u8;
    b[o + 1] = v as u8;
}
fn put_i16(b: &mut [u8], o: usize, v: i16) {
    put16(b, o, v as u16);
}
fn put32(b: &mut [u8], o: usize, v: u32) {
    b[o] = (v >> 24) as u8;
    b[o + 1] = (v >> 16) as u8;
    b[o + 2] = (v >> 8) as u8;
    b[o + 3] = v as u8;
}

/// A TrueType (glyf) font's tables and the lookups the PDF writer needs. `read_ttf` throws (Err) on anything else
/// (CFF fonts, collections).
#[derive(Clone, Debug)]
pub struct Ttf {
    bytes: Vec<u8>,
    tables: BTreeMap<String, (usize, usize)>,
    pub units_per_em: u16,
    pub num_glyphs: u16,
    loca_long: bool,
    pub ps_name: String,
    pub family: String,
    pub bbox: [i16; 4],
    pub ascent: f64,
    pub descent: f64,
    pub cap_height: f64,
    pub italic_angle: f64,
    cmap: HashMap<u32, u32>,
    hmtx: usize,
    loca: usize,
    glyf: usize,
    n_h_metrics: u16,
}

/// `readTtf(bytes, { name, family })` with the JS defaults.
pub fn read_ttf(bytes: &[u8]) -> Result<Ttf, String> {
    read_ttf_named(bytes, "LiberationSans", "Liberation Sans")
}

/// `readTtf(bytes, { name, family })`.
pub fn read_ttf_named(bytes: &[u8], name: &str, family: &str) -> Result<Ttf, String> {
    let b = bytes;
    let ver = u32_at(b, 0);
    if ver != 0x0001_0000 && ver != 0x7472_7565 {
        return Err("not a TrueType font".into());
    }
    let mut tables: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let n = usize::from(u16_at(b, 4));
    for i in 0..n {
        let at = 12 + 16 * i;
        let mut tag = String::new();
        for k in 0..4usize {
            let c = b.get(at + k).copied().unwrap_or(0);
            tag.push(char::from(c));
        }
        let off = u32_at(b, at + 8);
        let len = u32_at(b, at + 12);
        if u64::from(off) + u64::from(len) > b.len() as u64 {
            return Err(format!("font table {tag} runs past the end"));
        }
        let off = usize::try_from(off).unwrap_or(usize::MAX);
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        tables.insert(tag, (off, len));
    }
    for t in ["head", "hhea", "maxp", "hmtx", "loca", "glyf", "cmap"] {
        if !tables.contains_key(t) {
            return Err(format!("font has no {t} table"));
        }
    }
    let t = |tag: &str| tables.get(tag).map(|(o, _)| *o).unwrap_or(0);
    let head = t("head");
    let hhea = t("hhea");
    let maxp = t("maxp");
    let hmtx = t("hmtx");
    let loca = t("loca");
    let glyf = t("glyf");
    let units_per_em = u16_at(b, head + 18);
    let loca_long = i16_at(b, head + 50) == 1;
    let num_glyphs = u16_at(b, maxp + 4);
    let n_h_metrics = u16_at(b, hhea + 34);
    let cmap = read_cmap(b, t("cmap"))?;
    let os2 = tables.get("OS/2").map(|(o, _)| *o);
    let ascent = match os2 {
        Some(o) => i16_at(b, o + 68),
        None => i16_at(b, hhea + 4),
    };
    let descent = match os2 {
        Some(o) => i16_at(b, o + 70),
        None => i16_at(b, hhea + 6),
    };
    let cap_height = match os2 {
        Some(o) if u16_at(b, o) >= 2 => i16_at(b, o + 88),
        _ => i16_at(b, hhea + 4),
    };
    let italic_angle = match tables.get("post") {
        Some((o, _)) => f64::from(i16_at(b, o + 4)) + f64::from(u16_at(b, o + 6)) / 65536.0,
        None => 0.0,
    };
    Ok(Ttf {
        bytes: b.to_vec(),
        tables,
        units_per_em,
        num_glyphs,
        loca_long,
        ps_name: name.to_string(),
        family: family.to_string(),
        bbox: [i16_at(b, head + 36), i16_at(b, head + 38), i16_at(b, head + 40), i16_at(b, head + 42)],
        ascent: f64::from(ascent),
        descent: f64::from(descent),
        cap_height: f64::from(cap_height),
        italic_angle,
        cmap,
        hmtx,
        loca,
        glyf,
        n_h_metrics,
    })
}

/// cmap: the Windows Unicode subtable (format 12 full range, else format 4 BMP), else a Unicode platform one.
fn read_cmap(b: &[u8], at: usize) -> Result<HashMap<u32, u32>, String> {
    let n = usize::from(u16_at(b, at + 2));
    let mut subs: Vec<(u16, u16, usize, u16, usize)> = Vec::new();
    for i in 0..n {
        let p = u16_at(b, at + 4 + 8 * i);
        let e = u16_at(b, at + 6 + 8 * i);
        let off = at + usize::try_from(u32_at(b, at + 8 + 8 * i)).unwrap_or(0);
        let fmt = u16_at(b, off);
        subs.push((p, e, off, fmt, i));
    }
    let rank = |s: &(u16, u16, usize, u16, usize)| -> u8 {
        let (p, e, _, fmt, _) = *s;
        if fmt == 12 && (p == 3 || p == 0) {
            0
        } else if fmt == 4 && p == 3 && e == 1 {
            1
        } else if fmt == 4 && p == 0 {
            2
        } else {
            9
        }
    };
    let s = subs.iter().filter(|x| rank(x) < 9).min_by_key(|x| (rank(x), x.4)).cloned();
    let Some((_, _, off, fmt, _)) = s else {
        return Err("font has no Unicode cmap".into());
    };
    let mut map: HashMap<u32, u32> = HashMap::new();
    if fmt == 12 {
        let groups = u32_at(b, off + 12);
        for i in 0..groups {
            let g = off + 16 + 12 * i as usize;
            let a = u32_at(b, g);
            let z = u32_at(b, g + 4);
            let gid = u32_at(b, g + 8);
            let mut c = a;
            while c <= z && c <= 0x10_ffff {
                map.insert(c, gid.saturating_add(c.saturating_sub(a)));
                c = c.saturating_add(1);
            }
        }
        return Ok(map);
    }
    let seg_x2 = usize::from(u16_at(b, off + 6));
    let ends = off + 14;
    let starts = ends + seg_x2 + 2;
    let deltas = starts + seg_x2;
    let ranges = deltas + seg_x2;
    for k in 0..seg_x2 / 2 {
        let end = u16_at(b, ends + 2 * k);
        let start = u16_at(b, starts + 2 * k);
        let delta = i32::from(i16_at(b, deltas + 2 * k));
        let ro = usize::from(u16_at(b, ranges + 2 * k));
        let mut c = start;
        loop {
            if c > end || c == 0xffff {
                break;
            }
            let gid: u32 = if ro == 0 {
                ((i32::from(c) + delta) & 0xffff) as u32
            } else {
                let gi = u16_at(b, ranges + 2 * k + ro + 2 * usize::from(c - start));
                if gi != 0 { ((i32::from(gi) + delta) & 0xffff) as u32 } else { 0 }
            };
            if gid != 0 {
                map.insert(u32::from(c), gid);
            }
            c = c.saturating_add(1);
        }
    }
    Ok(map)
}

impl Ttf {
    fn loca_at(&self, g: u32) -> usize {
        if self.loca_long {
            usize::try_from(u32_at(&self.bytes, self.loca + 4 * g as usize)).unwrap_or(0)
        } else {
            2 * usize::from(u16_at(&self.bytes, self.loca + 2 * g as usize))
        }
    }
    /// `font.glyph(cp)`: the glyph id, or 0.
    pub fn glyph(&self, cp: u32) -> u32 {
        self.cmap.get(&cp).copied().unwrap_or(0)
    }
    /// `font.advance(g)`: the advance width in font units.
    pub fn advance(&self, g: u32) -> u16 {
        if self.n_h_metrics == 0 {
            return 0;
        }
        let i = g.min(u32::from(self.n_h_metrics) - 1) as usize;
        u16_at(&self.bytes, self.hmtx + 4 * i)
    }
    /// `font.lsb(g)`: the left side bearing in font units.
    pub fn lsb(&self, g: u32) -> i16 {
        let nh = u32::from(self.n_h_metrics);
        if g < nh {
            i16_at(&self.bytes, self.hmtx + 4 * g as usize + 2)
        } else {
            i16_at(&self.bytes, self.hmtx + 4 * nh as usize + 2 * (g - nh) as usize)
        }
    }
    /// `font.glyf(g)`: the glyph's bytes (empty for a blank glyph or out of range).
    pub fn glyf(&self, g: u32) -> &[u8] {
        if g >= u32::from(self.num_glyphs) {
            return &[];
        }
        let a = self.loca_at(g);
        let z = self.loca_at(g.saturating_add(1));
        if z > a {
            let s = self.glyf.saturating_add(a);
            let e = self.glyf.saturating_add(z).min(self.bytes.len());
            self.bytes.get(s..e).unwrap_or(&[])
        } else {
            &[]
        }
    }
    /// `font.table(t)`: a table's bytes, or None.
    pub fn table(&self, t: &str) -> Option<&[u8]> {
        let (off, len) = self.tables.get(t)?;
        self.bytes.get(*off..off.saturating_add(*len))
    }
    /// The table directory as `(tag, offset, length)` in file order.
    pub fn table_list(&self) -> Vec<(String, usize, usize)> {
        let n = usize::from(u16_at(&self.bytes, 4));
        let mut out = Vec::new();
        for i in 0..n {
            let at = 12 + 16 * i;
            let mut tag = String::new();
            for k in 0..4usize {
                tag.push(char::from(self.bytes.get(at + k).copied().unwrap_or(0)));
            }
            let off = usize::try_from(u32_at(&self.bytes, at + 8)).unwrap_or(0);
            let len = usize::try_from(u32_at(&self.bytes, at + 12)).unwrap_or(0);
            out.push((tag, off, len));
        }
        out
    }
}

/// The glyphs a composite glyph is made of (its component glyph ids, with where each id sits in its bytes).
fn components(g: &[u8]) -> Vec<(usize, u32)> {
    let mut out = Vec::new();
    if g.len() < 10 || i16_at(g, 0) >= 0 {
        return out;
    }
    let mut p = 10usize;
    for _ in 0..256 {
        if p + 4 > g.len() {
            break;
        }
        let flags = u16_at(g, p);
        out.push((p + 2, u32::from(u16_at(g, p + 2))));
        let extra = if flags & 1 != 0 { 4 } else { 2 };
        let more = if flags & 8 != 0 {
            2
        } else if flags & 0x40 != 0 {
            4
        } else if flags & 0x80 != 0 {
            8
        } else {
            0
        };
        p += 4 + extra + more;
        if flags & 0x20 == 0 {
            break;
        }
    }
    out
}

/// What the pages print with the font: each text → its codes as a hex string for `Tj`, its width and the characters
/// the font has no glyph for (printed as "?" and counted). Characters the font lacks try the stand-ins first
/// (⌀ → Ø, the true minus → a hyphen).
pub struct FontUse<'a> {
    pub font: &'a Ttf,
    pub cids: HashMap<u32, u32>,
    pub order: Vec<u32>,
    pub chars: Vec<char>,
    q: u32,
    boxes: HashMap<u32, Option<[i16; 4]>>,
}

/// One `FontUse.encode` result.
#[derive(Debug, Clone, PartialEq)]
pub struct Encode {
    pub hex: String,
    pub width: f64,
    pub missing: usize,
    pub ops: Option<String>,
}

fn num2(x: f64) -> String {
    let v = round(x * 1000.0) / 1000.0;
    ns(if v == 0.0 { 0.0 } else { v })
}

impl<'a> FontUse<'a> {
    pub fn new(font: &'a Ttf) -> Self {
        FontUse { font, cids: HashMap::new(), order: Vec::new(), chars: Vec::new(), q: font.glyph(0x3f), boxes: HashMap::new() }
    }
    /// The code a glyph prints with: CIDs count from 1 in the order glyphs are first used (= the subset's glyph ids).
    pub fn cid(&mut self, g: u32, ch: char) -> u32 {
        if g == 0 {
            return 0;
        }
        if let Some(c) = self.cids.get(&g) {
            return *c;
        }
        self.order.push(g);
        self.chars.push(ch);
        let c = u32::try_from(self.order.len()).unwrap_or(0);
        self.cids.insert(g, c);
        c
    }
    /// A glyph's box in font units `[xMin, yMin, xMax, yMax]` (its own header; a blank glyph has none).
    pub fn box_(&mut self, g: u32) -> Option<[i16; 4]> {
        if let Some(b) = self.boxes.get(&g) {
            return *b;
        }
        let d = self.font.glyf(g);
        let b = if d.len() >= 10 {
            let v = [i16_at(d, 2), i16_at(d, 4), i16_at(d, 6), i16_at(d, 8)];
            Some(v)
        } else {
            None
        };
        self.boxes.insert(g, b);
        b
    }
    /// Encode text: its GlyphIds as hex, width (1/1000 em) and missing glyph count, with Thai mark placement.
    pub fn encode(&mut self, text: &str) -> Encode {
        let mut hex = String::new();
        let mut width = 0.0f64;
        let mut missing = 0usize;
        let mut gl: Vec<(u32, char)> = Vec::new();
        let nfc: String = text.nfc().collect();
        for ch0 in nfc.chars() {
            let mut ch = ch0;
            let mut g = self.font.glyph(ch0 as u32);
            if g == 0 {
                if let Some(alt) = subst(ch0) {
                    ch = alt;
                    g = self.font.glyph(alt as u32);
                }
            }
            if g == 0 {
                missing += 1;
                ch = '?';
                g = self.q;
            }
            let c = self.cid(g, ch);
            hex.push_str(&format!("{c:04x}"));
            width += f64::from(self.font.advance(g)) * 1000.0 / f64::from(self.font.units_per_em);
            gl.push((g, ch0));
        }
        let mut out = Encode { hex, width, missing, ops: None };
        if text.chars().any(|c| ('\u{0E48}'..='\u{0E4E}').contains(&c)) {
            if let Some(ops) = self.thai_ops(&gl) {
                out.ops = Some(ops);
            }
        }
        out
    }
    /// Thai tone marks: move each such mark from the glyphs' boxes; → the content-stream fragment for the whole
    /// text, or None when nothing moves (the plain `<hex> Tj` is then used).
    fn thai_ops(&mut self, gl: &[(u32, char)]) -> Option<String> {
        let u = 1000.0 / f64::from(self.font.units_per_em);
        const GAP: f64 = 40.0;
        let up_set = [0x0E31u32, 0x0E34, 0x0E35, 0x0E36, 0x0E37, 0x0E47, 0x0E4D];
        let tone = |c: u32| (0x0E48..=0x0E4C).contains(&c) || c == 0x0E4E;
        let low = |c: u32| (0x0E38..=0x0E3A).contains(&c);
        let tall = |c: u32| matches!(c, 0x0E1B | 0x0E1D | 0x0E1F | 0x0E2C);
        let desc = |c: u32| matches!(c, 0x0E0D | 0x0E10);
        let mut parts: Vec<String> = Vec::new();
        let mut run = String::new();
        let mut moved = false;
        struct Base {
            b: Option<[f64; 4]>,
            adv: f64,
            tall: bool,
            desc: bool,
        }
        let mut base: Option<Base> = None;
        let mut up: Option<[f64; 4]> = None;
        let flush = |run: &mut String, parts: &mut Vec<String>| {
            if !run.is_empty() {
                parts.push(format!("<{run}> Tj"));
                run.clear();
            }
        };
        for i in 0..gl.len() {
            let (g, ch) = gl[i];
            let c = ch as u32;
            let mut dx = 0.0f64;
            let mut rise = 0.0f64;
            let bx = self.box_(g).map(|b| [f64::from(b[0]), f64::from(b[1]), f64::from(b[2]), f64::from(b[3])]);
            if tone(c) {
                if let Some(b) = bx {
                    let next = gl.get(i.saturating_add(1));
                    let nb = match next {
                        Some((ng, nch)) if *nch == '\u{0E33}' => {
                            self.box_(*ng).map(|q| [f64::from(q[0]), f64::from(q[1]), f64::from(q[2]), f64::from(q[3])])
                        }
                        _ => None,
                    };
                    let ring = if nb.is_some() {
                        let gd = self.font.glyph(0x0E4D);
                        self.box_(gd).map(|q| [f64::from(q[0]), f64::from(q[1]), f64::from(q[2]), f64::from(q[3])])
                    } else {
                        None
                    };
                    let mc = (b[0] + b[2]) / 2.0;
                    if let (Some(nbb), Some(r)) = (nb, ring) {
                        dx = nbb[0] + (r[2] - r[0]) / 2.0 - mc;
                        rise = (nbb[3] + GAP - b[1]).max(0.0);
                    } else if let Some(ub) = up {
                        dx = (ub[0] + ub[2]) / 2.0 - mc;
                        rise = (ub[3] + GAP - b[1]).max(0.0);
                    } else if let Some(bs) = &base {
                        if bs.tall {
                            if let Some(bb) = bs.b {
                                dx = ((bb[0] + bb[2]) / 2.0 - bs.adv - b[2]).min(0.0);
                            }
                        }
                    }
                }
            } else if low(c) {
                if let Some(b) = bx {
                    if let Some(bs) = &base {
                        if bs.desc {
                            if let Some(bb) = bs.b {
                                if b[3] > bb[1] - GAP {
                                    rise = bb[1] - GAP - b[3];
                                }
                            }
                        }
                    }
                }
            }
            if up_set.contains(&c) {
                up = bx;
            } else if !(tone(c) || low(c)) {
                base = Some(Base { b: bx, adv: f64::from(self.font.advance(g)), tall: tall(c), desc: desc(c) });
                up = None;
            }
            if dx != 0.0 || rise != 0.0 {
                flush(&mut run, &mut parts);
                moved = true;
                let cid = self.cid(g, ch);
                let hx = format!("{cid:04x}");
                let mut s = String::new();
                if rise != 0.0 {
                    s.push_str(&num2(rise * u / 1000.0));
                    s.push_str(" Ts ");
                }
                s.push('[');
                if dx != 0.0 {
                    s.push_str(&num2(-dx * u));
                    s.push(' ');
                }
                s.push('<');
                s.push_str(&hx);
                s.push('>');
                if dx != 0.0 {
                    s.push(' ');
                    s.push_str(&num2(dx * u));
                }
                s.push_str("] TJ");
                if rise != 0.0 {
                    s.push_str(" 0 Ts");
                }
                parts.push(s);
            } else {
                let cid = self.cid(g, ch);
                run.push_str(&format!("{cid:04x}"));
            }
        }
        flush(&mut run, &mut parts);
        if moved { Some(parts.join(" ")) } else { None }
    }
}

/// How many characters of this text the font has no glyph for (the stand-ins tried first, as `FontUse.encode` does).
pub fn missing_glyphs(font: &Ttf, text: &str) -> usize {
    let mut n = 0usize;
    for ch0 in text.nfc() {
        if font.glyph(ch0 as u32) != 0 {
            continue;
        }
        let alt = subst(ch0);
        if alt.is_none() || font.glyph(alt.unwrap_or('?') as u32) == 0 {
            n += 1;
        }
    }
    n
}

/// A smaller TrueType font with only these glyphs, in this order from id 1 (.notdef stays 0), then the parts of
/// composite glyphs.
pub struct Subset {
    pub bytes: Vec<u8>,
    map: HashMap<u32, u32>,
    pub n: usize,
}

impl Subset {
    /// `newGid(old)` → new id (0 when the glyph is not in the subset).
    pub fn new_gid(&self, g: u32) -> u32 {
        self.map.get(&g).copied().unwrap_or(0)
    }
}

fn add_gid(g: u32, map: &mut HashMap<u32, u32>, order: &mut Vec<u32>, num_glyphs: u16) {
    if map.contains_key(&g) || g >= u32::from(num_glyphs) {
        return;
    }
    let id = u32::try_from(order.len()).unwrap_or(0);
    map.insert(g, id);
    order.push(g);
}

/// `subsetTtf(font, gids)`.
pub fn subset_ttf(font: &Ttf, gids: &[u32]) -> Subset {
    let mut order: Vec<u32> = vec![0];
    let mut map: HashMap<u32, u32> = HashMap::new();
    map.insert(0, 0);
    for g in gids {
        add_gid(*g, &mut map, &mut order, font.num_glyphs);
    }
    let mut i = 0usize;
    while i < order.len() && order.len() < 65535 {
        let g = order[i];
        for c in components(font.glyf(g)) {
            add_gid(c.1, &mut map, &mut order, font.num_glyphs);
        }
        i += 1;
    }
    let n = order.len();
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for g in &order {
        let src = font.glyf(*g);
        let pad = (4 - (src.len() % 4)) % 4;
        let mut copy = vec![0u8; src.len() + pad];
        copy[..src.len()].copy_from_slice(src);
        for c in components(src) {
            let ng = map.get(&c.1).copied().unwrap_or(0);
            if c.0 + 2 <= copy.len() {
                put16(&mut copy, c.0, u16::try_from(ng & 0xffff).unwrap_or(0));
            }
        }
        parts.push(copy);
    }
    let mut glyf: Vec<u8> = Vec::new();
    let mut loca = vec![0u8; 4 * (n + 1)];
    let mut at = 0usize;
    for (i, p) in parts.iter().enumerate() {
        put32(&mut loca, 4 * i, u32::try_from(at).unwrap_or(u32::MAX));
        at += p.len();
        glyf.extend_from_slice(p);
    }
    put32(&mut loca, 4 * n, u32::try_from(at).unwrap_or(u32::MAX));
    let mut hmtx = vec![0u8; 4 * n];
    for (i, g) in order.iter().enumerate() {
        put16(&mut hmtx, 4 * i, font.advance(*g));
        put_i16(&mut hmtx, 4 * i + 2, font.lsb(*g));
    }
    let own = |t: &str| font.table(t).map(<[u8]>::to_vec).unwrap_or_default();
    let mut head = own("head");
    let mut hhea = own("hhea");
    let mut maxp = own("maxp");
    if head.len() >= 54 {
        put32(&mut head, 8, 0);
        put_i16(&mut head, 50, 1);
    }
    if hhea.len() >= 36 {
        put16(&mut hhea, 34, u16::try_from(n & 0xffff).unwrap_or(0));
    }
    if maxp.len() >= 6 {
        put16(&mut maxp, 4, u16::try_from(n & 0xffff).unwrap_or(0));
    }
    let mut post = vec![0u8; 32];
    if let Some(p) = font.table("post") {
        let k = p.len().min(32);
        post[..k].copy_from_slice(&p[..k]);
    }
    put32(&mut post, 0, 0x0003_0000);
    let mut tables: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    tables.insert("head".into(), head);
    tables.insert("hhea".into(), hhea);
    tables.insert("maxp".into(), maxp);
    tables.insert("hmtx".into(), hmtx);
    tables.insert("loca".into(), loca);
    tables.insert("glyf".into(), glyf);
    tables.insert("post".into(), post);
    tables.insert("cmap".into(), cmap_for(font, &map));
    for t in ["cvt ", "fpgm", "prep", "gasp", "OS/2"] {
        if font.table(t).is_some() {
            tables.insert(t.into(), own(t));
        }
    }
    tables.insert("name".into(), name_table(&font.ps_name, &font.family));
    let mut bytes = sfnt(&tables);
    let sum = checksum(&bytes, 0, bytes.len());
    if let Some(h_off) = table_offset(&bytes, "head") {
        put32(&mut bytes, h_off + 8, 0xb1b0_afbau32.wrapping_sub(sum));
    }
    Subset { bytes, map, n }
}

/// cmap format 4 (BMP) over the subset: the characters the subset's glyphs stand for.
fn cmap_for(font: &Ttf, map: &HashMap<u32, u32>) -> Vec<u8> {
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    for c in 0x20u32..0xffff {
        let g = font.glyph(c);
        if g != 0 {
            if let Some(ng) = map.get(&g) {
                pairs.push((c, *ng));
            }
        }
    }
    let mut segs: Vec<(u32, u32, u16)> = pairs.iter().map(|(c, g)| (*c, *c, ((*g as i64 - *c as i64) & 0xffff) as u16)).collect();
    segs.push((0xffff, 0xffff, 1));
    let nseg = segs.len();
    let len = 16 + 8 * nseg;
    let mut sub = vec![0u8; len];
    let mut sr = 1usize;
    let mut es = 0u16;
    while sr * 2 <= nseg {
        sr *= 2;
        es += 1;
    }
    put16(&mut sub, 0, 4);
    put16(&mut sub, 2, u16::try_from(len & 0xffff).unwrap_or(0));
    put16(&mut sub, 4, 0);
    put16(&mut sub, 6, u16::try_from((2 * nseg) & 0xffff).unwrap_or(0));
    put16(&mut sub, 8, u16::try_from((2 * sr) & 0xffff).unwrap_or(0));
    put16(&mut sub, 10, es);
    put16(&mut sub, 12, u16::try_from((2 * nseg - 2 * sr) & 0xffff).unwrap_or(0));
    for (k, (start, end, delta)) in segs.iter().enumerate() {
        put16(&mut sub, 14 + 2 * k, u16::try_from(*end & 0xffff).unwrap_or(0));
        put16(&mut sub, 16 + 2 * nseg + 2 * k, u16::try_from(*start & 0xffff).unwrap_or(0));
        put16(&mut sub, 16 + 4 * nseg + 2 * k, *delta);
        put16(&mut sub, 16 + 6 * nseg + 2 * k, 0);
    }
    let mut out = vec![0u8; 12 + len];
    put16(&mut out, 0, 0);
    put16(&mut out, 2, 1);
    put16(&mut out, 4, 3);
    put16(&mut out, 6, 1);
    put32(&mut out, 8, 12);
    out[12..].copy_from_slice(&sub);
    out
}

fn utf16be(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_be_bytes());
    }
    out
}

/// A small 'name' table: family, subfamily, full name and PostScript name (Windows, Unicode).
fn name_table(ps: &str, family: &str) -> Vec<u8> {
    let recs = [(1u16, family), (2, "Regular"), (4, family), (6, ps)];
    let strs: Vec<Vec<u8>> = recs.iter().map(|(_, s)| utf16be(s)).collect();
    let head = 6 + 12 * recs.len();
    let total: usize = strs.iter().map(Vec::len).sum();
    let mut out = vec![0u8; head + total];
    put16(&mut out, 0, 0);
    put16(&mut out, 2, u16::try_from(recs.len()).unwrap_or(0));
    put16(&mut out, 4, u16::try_from(head).unwrap_or(0));
    let mut off = 0usize;
    for (i, (id, _)) in recs.iter().enumerate() {
        let r = 6 + 12 * i;
        put16(&mut out, r, 3);
        put16(&mut out, r + 2, 1);
        put16(&mut out, r + 4, 0x409);
        put16(&mut out, r + 6, *id);
        put16(&mut out, r + 8, u16::try_from(strs[i].len() & 0xffff).unwrap_or(0));
        put16(&mut out, r + 10, u16::try_from(off & 0xffff).unwrap_or(0));
        out[head + off..head + off + strs[i].len()].copy_from_slice(&strs[i]);
        off += strs[i].len();
    }
    out
}

fn checksum(b: &[u8], off: usize, len: usize) -> u32 {
    let mut sum = 0u32;
    let end = off.saturating_add(len);
    let mut i = off;
    while i < end {
        let w = if i + 4 <= b.len() {
            u32_at(b, i)
        } else {
            ((u32::from(b.get(i).copied().unwrap_or(0))) << 24)
                | ((u32::from(b.get(i + 1).copied().unwrap_or(0))) << 16)
                | ((u32::from(b.get(i + 2).copied().unwrap_or(0))) << 8)
                | u32::from(b.get(i + 3).copied().unwrap_or(0))
        };
        sum = sum.wrapping_add(w);
        i += 4;
    }
    sum
}

/// The sfnt file from its tables (sorted tags, long directory).
fn sfnt(tables: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let tags: Vec<&String> = tables.keys().collect();
    let n = tags.len();
    let mut sr = 1usize;
    let mut es = 0u16;
    while sr * 2 <= n {
        sr *= 2;
        es += 1;
    }
    let mut at = 12 + 16 * n;
    let mut offs: Vec<usize> = Vec::new();
    for tag in &tags {
        let len = tables[*tag].len();
        let o = at;
        at += len + ((4 - (len % 4)) % 4);
        offs.push(o);
    }
    let mut out = vec![0u8; at];
    put32(&mut out, 0, 0x0001_0000);
    put16(&mut out, 4, u16::try_from(n).unwrap_or(0));
    put16(&mut out, 6, u16::try_from(16 * sr).unwrap_or(0));
    put16(&mut out, 8, es);
    put16(&mut out, 10, u16::try_from(16 * n - 16 * sr).unwrap_or(0));
    for (i, tag) in tags.iter().enumerate() {
        let r = 12 + 16 * i;
        let tb = tag.as_bytes();
        for k in 0..4usize {
            out[r + k] = tb.get(k).copied().unwrap_or(0);
        }
        out[offs[i]..offs[i] + tables[*tag].len()].copy_from_slice(&tables[*tag]);
        let sum = checksum(&out, offs[i], tables[*tag].len());
        put32(&mut out, r + 4, sum);
        put32(&mut out, r + 8, u32::try_from(offs[i]).unwrap_or(0));
        put32(&mut out, r + 12, u32::try_from(tables[*tag].len()).unwrap_or(0));
    }
    out
}

fn table_offset(b: &[u8], tag: &str) -> Option<usize> {
    let n = usize::from(u16_at(b, 4));
    for i in 0..n {
        let r = 12 + 16 * i;
        if b.get(r..r + 4) == Some(tag.as_bytes()) {
            return Some(usize::try_from(u32_at(b, r + 8)).unwrap_or(0));
        }
    }
    None
}

/// The parts of one PDF object: a scalar's text, or a stream's opening dictionary, bytes and closing text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfParts {
    Text(String),
    Stream { head: String, data: Vec<u8>, tail: String },
}

/// One PDF object (number and body parts).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfObject {
    pub n: usize,
    pub parts: PdfParts,
}

/// `fontObjects` result.
pub struct FontObjects {
    pub objects: Vec<PdfObject>,
    pub glyphs: usize,
    pub name: String,
    pub size: usize,
}

fn utf16hex(s: &str) -> String {
    let mut h = String::new();
    for u in s.encode_utf16() {
        h.push_str(&format!("{u:04X}"));
    }
    h
}

fn stream_parts(extra: &str, bytes: &[u8], pack: Option<&dyn Fn(&[u8]) -> Vec<u8>>) -> PdfParts {
    let packed: Option<Vec<u8>> = pack.map(|p| p(bytes));
    let data: &[u8] = match &packed {
        Some(v) => v.as_slice(),
        None => bytes,
    };
    let head = format!("<< {extra}/Length {}{} >>\nstream\n", data.len(), if packed.is_some() { " /Filter /FlateDecode" } else { "" });
    PdfParts::Stream { head, data: data.to_vec(), tail: "\nendstream".into() }
}

/// The PDF objects for the font a FontUse collected, numbered from `first`: Type0 (first) → CIDFontType2 →
/// FontDescriptor → FontFile2 (the subset; `pack` = a deflate, or None to store it plain) and the ToUnicode CMap
/// (code → the character).
pub fn font_objects(use_: &mut FontUse, first: usize, pack: Option<&dyn Fn(&[u8]) -> Vec<u8>>) -> Result<FontObjects, String> {
    let font = use_.font;
    let sub = subset_ttf(font, &use_.order);
    let k = 1000.0 / f64::from(font.units_per_em);
    let r = |x: f64| -> f64 { round(x * k) };
    let rn = |x: f64| -> String { ns(r(x)) };
    // the subset tag (six capitals, ISO 32000-1 §9.6.4) from the glyphs it holds
    let mut hsh = 2166136261u32;
    for g in &use_.order {
        hsh ^= *g;
        hsh = hsh.wrapping_mul(16777619);
    }
    let mut tag = String::new();
    for _ in 0..6 {
        tag.push(char::from(b'A' + (hsh % 26) as u8));
        hsh /= 26;
    }
    let name = format!("{tag}+{}", font.ps_name);
    let widths: Vec<String> = use_.order.iter().map(|g| rn(f64::from(font.advance(*g)))).collect();
    let mut cmap_lines: Vec<String> = Vec::new();
    let pairs: Vec<(usize, char)> = use_.chars.iter().enumerate().map(|(i, ch)| (i + 1, *ch)).collect();
    let mut i = 0usize;
    while i < pairs.len() {
        let end = (i + 100).min(pairs.len());
        let chunk = &pairs[i..end];
        cmap_lines.push(format!("{} beginbfchar", chunk.len()));
        for (c, ch) in chunk {
            cmap_lines.push(format!("<{:04X}> <{}>", c, utf16hex(&ch.to_string())));
        }
        cmap_lines.push("endbfchar".into());
        i = end;
    }
    let mut lines: Vec<String> = vec![
        "/CIDInit /ProcSet findresource begin".into(),
        "12 dict begin".into(),
        "begincmap".into(),
        "/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def".into(),
        "/CMapName /Adobe-Identity-UCS def".into(),
        "/CMapType 2 def".into(),
        "1 begincodespacerange".into(),
        "<0000> <FFFF>".into(),
        "endcodespacerange".into(),
    ];
    lines.extend(cmap_lines);
    lines.extend(["endcmap".into(), "CMapName currentdict /CMap defineresource pop".into(), "end".into(), "end".into()]);
    let cmap = lines.join("\n");
    let bbox: Vec<String> = font.bbox.iter().map(|v| rn(f64::from(*v))).collect();
    let dw = rn(f64::from(font.advance(0)));
    let wpart = if widths.is_empty() { String::new() } else { format!(" /W [1 [{}]]", widths.join(" ")) };
    let objects = vec![
        PdfObject {
            n: first,
            parts: PdfParts::Text(format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>",
                first + 1,
                first + 4
            )),
        },
        PdfObject {
            n: first + 1,
            parts: PdfParts::Text(format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /DW {dw}{wpart} /CIDToGIDMap /Identity >>",
                first + 2
            )),
        },
        PdfObject {
            n: first + 2,
            parts: PdfParts::Text(format!(
                "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {} 0 R >>",
                bbox.join(" "),
                ns(font.italic_angle),
                rn(font.ascent),
                rn(font.descent),
                rn(font.cap_height),
                first + 3
            )),
        },
        PdfObject { n: first + 3, parts: stream_parts(&format!("/Length1 {} ", sub.bytes.len()), &sub.bytes, pack) },
        PdfObject { n: first + 4, parts: stream_parts("", cmap.as_bytes(), pack) },
    ];
    Ok(FontObjects { objects, glyphs: sub.n, name, size: sub.bytes.len() })
}

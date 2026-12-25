//! nest-splice.js — shop splices in the cut list: pieces cut in two or three and joined in the shop, to buy fewer
//! bars. No DOM. Millimeters.
//!
//! - [`splice_zones`] (`spliceZones`): where along these parts (all of one mark) a splice may stand: at least
//!   `clear` (default 150 in the reference) away from every hole, cope and welded part, of any of them.
//! - [`splice_bars`] (`spliceBars`): nest the items longest first, letting a piece be cut in two or three in the
//!   shop inside its `zones`, with `max` the longest piece one bar gives, `room(cuts)` what is left on a bar for
//!   one more cut, `min` the shortest piece of a spliced member (default 1000), `per` splices accepted for every
//!   bar saved (default 2) and `long` the length above which a piece may take two splices (default 6000). A cut of
//!   a spliced member is a [`SpliceCut`] `{ mark, length, of, seg, segs, at }`: piece `seg` of `segs` of member
//!   number `of`, from `at`. Items that cannot be cut are returned in `tooLong` by mark.
//!
//! A piece no longer than a bar is spliced only when that saves a bar; a longer one always. Two splices is the
//! most. Bars are filled whole pieces first, then each bar, the emptiest first, is given up when its cuts fit in
//! what the others leave over. It is a good answer, not proved to be the best one.
//!
//! `spliceZones` reads the built model: a part's holes (`[x - d/2, x + d/2]`), its copes (`cuts` with a positive
//! length, from the end they name), and every other part attached to one of the ids (`attachTo`, its section box
//! projected onto the member's frame, including the attached part's `voff`). Expected values in the tests are a
//! Node run of the reference (`tests/data/nest_splice_oracle.json`; nest-splice.js + geom.js at
//! detailcraft-v0.16.0). The 0.16.0 callers (`nest.js`'s `nestBars` splice option and `piecesFromMarks`'s zones)
//! are not wired to this module yet; `nest.rs` has neither option.

use crate::build::Built;
use crate::geom::{to_local, to_world};
use crate::js::{Obj, max as js_max, max_of, min as js_min, min_of, ord};
use serde_json::Value;

const EPS: f64 = 1e-6;

/// What went wrong where the JS throws (a part id that is not in `built.byId`).
pub type R<T> = Result<T, String>;

fn missing(id: &str, reading: &str) -> String {
    format!("Cannot read properties of undefined (reading '{reading}') (built.byId.get({id:?}) is undefined)")
}

/// `spliceZones(built, ids, clear = 150)` → the safe zones `[[a, b]]` along the parts, where a shop splice may
/// stand: at least `clear` away from every hole, cope and welded part of any of them.
pub fn splice_zones(built: &Built, ids: &[String], clear: f64) -> R<Vec<[f64; 2]>> {
    let mut l = f64::INFINITY;
    let mut found = Vec::with_capacity(ids.len());
    for id in ids {
        let p = built.get(id).ok_or_else(|| missing(id, "length"))?;
        l = js_min(l, p.length);
        found.push(p);
    }
    let set: std::collections::HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut shut: Vec<[f64; 2]> = Vec::new();
    for p in &found {
        for h in &p.holes {
            shut.push([h.x - h.d / 2.0, h.x + h.d / 2.0]);
        }
        for c in &p.cuts {
            if c.length > 0.0 {
                shut.push(if c.end == "start" { [0.0, c.length] } else { [p.length - c.length, p.length] });
            }
        }
    }
    for q in &built.parts {
        let Some(a) = q.attach_to.as_deref() else { continue };
        if !set.contains(a) {
            continue;
        }
        let p = built.get(a).ok_or_else(|| missing(a, "frame"))?;
        let w = q.profile.width / 2.0;
        let h = q.profile.depth / 2.0;
        // JS `q.voff || 0`: 0, -0 and NaN are falsy
        let voff = if q.voff == 0.0 || q.voff.is_nan() { 0.0 } else { q.voff };
        let mut xs: Vec<f64> = Vec::with_capacity(8);
        for x in [0.0, q.length] {
            for u in [-w, w] {
                for v in [-h, h] {
                    let world = to_world(&q.frame, x, u, v + voff, 0.0);
                    xs.push(to_local(&p.frame, world, p.voff).x);
                }
            }
        }
        shut.push([min_of(xs.iter().copied()), max_of(xs.iter().copied())]);
    }
    let mut sorted: Vec<[f64; 2]> = shut.iter().map(|&[a, b]| [a - clear, b + clear]).collect();
    sorted.sort_by(|p, q| ord(p[0] - q[0]));
    let mut out: Vec<[f64; 2]> = Vec::new();
    let mut from = 0.0;
    for &[a, b] in &sorted {
        if a > from {
            out.push([from, js_min(a, l)]);
        }
        from = js_max(from, b);
    }
    if from < l {
        out.push([from, l]);
    }
    out.retain(|z| z[1] > z[0]);
    Ok(out)
}

/// An item to nest: a piece's mark and length, the zones where a splice may stand (`None` when the whole length is
/// open, as the JS `it.zones || [[0, it.length]]`), and `whole` for a piece that is never spliced.
#[derive(Clone, Debug)]
pub struct SpliceItem {
    pub mark: String,
    pub length: f64,
    pub zones: Option<Vec<[f64; 2]>>,
    pub whole: bool,
}
impl SpliceItem {
    /// A piece with no zones (the whole length is open) that may be spliced.
    pub fn new(mark: &str, length: f64) -> Self {
        Self { mark: mark.to_string(), length, zones: None, whole: false }
    }
}

/// One cut on a bar. A cut of a spliced member carries `of` (the member number), `seg` (1-based) of `segs`, from
/// `at` along the member; an unsplit piece keeps its `zones` and `whole` from the item (absent otherwise).
#[derive(Clone, Debug)]
pub struct SpliceCut {
    pub mark: String,
    pub length: f64,
    pub zones: Option<Vec<[f64; 2]>>,
    pub whole: bool,
    pub of: Option<u32>,
    pub seg: Option<u32>,
    pub segs: Option<u32>,
    pub at: Option<f64>,
}

/// A bar: the cuts on it.
#[derive(Clone, Debug)]
pub struct SpliceBar {
    pub cuts: Vec<SpliceCut>,
}

/// `spliceBars(...)` → the bars and the marks of the items that were too long to cut.
#[derive(Clone, Debug)]
pub struct SpliceOut {
    pub bars: Vec<SpliceBar>,
    pub too_long: Vec<String>,
}

/// The options of [`splice_bars`]: `max`, `room(cuts)`, and the reference's defaults `min` 1000, `per` 2, `long`
/// 6000.
pub struct SpliceOpts<'a> {
    pub max: f64,
    pub room: &'a dyn Fn(&[SpliceCut]) -> f64,
    pub min: f64,
    pub per: f64,
    pub long: f64,
}
impl<'a> SpliceOpts<'a> {
    /// `{ max, room }` with the reference's other defaults.
    pub fn new(max: f64, room: &'a dyn Fn(&[SpliceCut]) -> f64) -> Self {
        Self { max, room, min: 1000.0, per: 2.0, long: 6000.0 }
    }
}

/// The places of a splice on a piece, from either end: the first part between `lo` and `hi` long. → the longest
/// `(a, flip)` or none. `zones` is `None` for the whole length.
fn spot(zones: Option<&[[f64; 2]]>, length: f64, lo: f64, hi: f64) -> Option<(f64, bool)> {
    let whole = [[0.0, length]];
    let zs = zones.unwrap_or(&whole);
    let mut best: Option<(f64, bool)> = None;
    for &[p, q] in zs {
        for &(a, b, flip) in &[(p, q, false), (length - q, length - p, true)] {
            let x = (js_min(b, hi) + EPS).floor();
            if x >= a - EPS && x >= lo - EPS && best.is_none_or(|(ba, _)| x > ba) {
                best = Some((x, flip));
            }
        }
    }
    best
}

/// The furthest place of a splice between `lo` and `hi` from the piece's start, or none.
fn furthest(zones: Option<&[[f64; 2]]>, length: f64, lo: f64, hi: f64) -> Option<f64> {
    let whole = [[0.0, length]];
    let zs = zones.unwrap_or(&whole);
    let mut best: Option<f64> = None;
    for &[p, q] in zs {
        let x = (js_min(q, hi) + EPS).floor();
        if x >= p - EPS && x >= lo - EPS && best.is_none_or(|b| x > b) {
            best = Some(x);
        }
    }
    best
}

/// A piece longer than a bar, cut in two or three from its start: → the positions or none.
fn cut_long(it: &SpliceItem, max: f64, min: f64) -> Option<Vec<f64>> {
    let l = it.length;
    let at = |lo: f64, hi: f64| furthest(it.zones.as_deref(), l, lo, hi);
    if let Some(one) = at(js_max(min, l - max), js_min(max, l - min)) {
        return Some(vec![one]);
    }
    let mut hi = js_min(max, l - 2.0 * min);
    while hi >= min {
        let Some(a) = at(min, hi) else { return None };
        if let Some(b) = at(js_max(a + min, l - max), js_min(a + max, l - min)) {
            return Some(vec![a, b]);
        }
        hi = a - 100.0;
    }
    None
}

fn unsplit(it: &SpliceItem) -> SpliceCut {
    SpliceCut {
        mark: it.mark.clone(),
        length: it.length,
        zones: it.zones.clone(),
        whole: it.whole,
        of: None,
        seg: None,
        segs: None,
        at: None,
    }
}

/// A member cut into `segs` pieces at `ends` (0 and its length first and last).
fn segment(it_mark: &str, ends: &[f64], of: u32, zones: Option<Vec<[f64; 2]>>, whole: bool) -> Vec<SpliceCut> {
    let segs = ends.len().saturating_sub(1) as u32;
    let mut out = Vec::new();
    for i in 1..ends.len() {
        out.push(SpliceCut {
            mark: it_mark.to_string(),
            length: ends[i] - ends[i - 1],
            zones: zones.clone(),
            whole,
            of: Some(of),
            seg: Some(i as u32),
            segs: Some(segs),
            at: Some(ends[i - 1]),
        });
    }
    out
}

/// `spliceBars(items, { max, room, min = 1000, per = 2, long = 6000 })` → `{ bars, tooLong }`.
pub fn splice_bars(items: &[SpliceItem], opts: &SpliceOpts) -> SpliceOut {
    struct Bar {
        key: usize,
        cuts: Vec<SpliceCut>,
    }
    let max = opts.max;
    let min = opts.min;
    let per = opts.per;
    let long = opts.long;
    let room = opts.room;
    let mut bars: Vec<Bar> = Vec::new();
    let mut too_long: Vec<String> = Vec::new();
    let mut member: u32 = 0;
    let mut pieces: Vec<SpliceCut> = Vec::new();
    for it in items {
        if it.length <= max + EPS {
            pieces.push(unsplit(it));
            continue;
        }
        let at = if it.whole { None } else { cut_long(it, max, min) };
        let Some(at) = at else {
            too_long.push(it.mark.clone());
            continue;
        };
        let mut ends = Vec::with_capacity(at.len() + 2);
        ends.push(0.0);
        ends.extend(at);
        ends.push(it.length);
        member = member.saturating_add(1);
        pieces.extend(segment(&it.mark, &ends, member, None, false));
    }
    pieces.sort_by(|a, b| ord(b.length - a.length));
    let fits = |bar: &Bar, length: f64| room(&bar.cuts) >= length - EPS;
    for it in pieces {
        if let Some(i) = bars.iter().position(|b| fits(b, it.length)) {
            if let Some(b) = bars.get_mut(i) {
                b.cuts.push(it);
            }
        } else {
            let key = bars.len();
            bars.push(Bar { key, cuts: vec![it] });
        }
    }
    // give bars up, the emptiest first
    let load = |b: &Bar| b.cuts.iter().map(|c| c.length).fold(0.0, |s, v| s + v);
    let mut order: Vec<(usize, f64)> = bars.iter().map(|b| (b.key, load(b))).collect();
    order.sort_by(|a, b| ord(a.1 - b.1));
    for (gone_key, _) in order {
        let Some(gi) = bars.iter().position(|b| b.key == gone_key) else { continue };
        let mut gone_cuts = bars.get(gi).map(|b| b.cuts.clone()).unwrap_or_default();
        gone_cuts.sort_by(|a, b| ord(b.length - a.length));
        let mut rest: Vec<(usize, Vec<SpliceCut>)> =
            bars.iter().enumerate().filter(|(i, _)| *i != gi).map(|(i, b)| (i, b.cuts.clone())).collect();
        let mut splices = 0.0;
        let mut next = member;
        let mut ok = true;
        for it in &gone_cuts {
            // `open`: what is left on each other bar, the smallest first
            let mut open: Vec<(usize, f64)> =
                rest.iter().enumerate().map(|(k, (_, cuts))| (k, room(cuts))).filter(|(_, left)| *left > 0.0).collect();
            open.sort_by(|a, b| ord(a.1 - b.1));
            if let Some(&(k, _)) = open.iter().find(|(_, left)| *left >= it.length - EPS) {
                if let Some((_, cuts)) = rest.get_mut(k) {
                    cuts.push(it.clone());
                }
                continue;
            }
            if it.of.is_some() || it.whole || it.length < 2.0 * min || splices >= per {
                ok = false;
                break;
            }
            let roomy_all: Vec<(usize, f64)> = open.iter().copied().filter(|(_, left)| *left >= min).collect();
            let start = roomy_all.len().saturating_sub(60);
            let roomy: Vec<(usize, f64)> = roomy_all.get(start..).unwrap_or(&[]).to_vec();
            // the smallest leftovers that take it, in two
            let mut done = false;
            'two: for i in 0..roomy.len() {
                for j in 0..roomy.len() {
                    let (Some(&(ri, li)), Some(&(rj, lj))) = (roomy.get(i), roomy.get(j)) else { continue };
                    if i == j || li + lj < it.length {
                        continue;
                    }
                    let s = spot(it.zones.as_deref(), it.length, js_max(min, it.length - lj), js_min(it.length - min, li));
                    let Some((a, flip)) = s else { continue };
                    next = next.saturating_add(1);
                    let b = it.length - a;
                    let first = SpliceCut {
                        mark: it.mark.clone(),
                        length: a,
                        zones: None,
                        whole: false,
                        of: Some(next),
                        seg: Some(if flip { 2 } else { 1 }),
                        segs: Some(2),
                        at: Some(if flip { b } else { 0.0 }),
                    };
                    let second = SpliceCut {
                        mark: it.mark.clone(),
                        length: b,
                        zones: None,
                        whole: false,
                        of: Some(next),
                        seg: Some(if flip { 1 } else { 2 }),
                        segs: Some(2),
                        at: Some(if flip { 0.0 } else { a }),
                    };
                    if let Some((_, cuts)) = rest.get_mut(ri) {
                        cuts.push(first);
                    }
                    if let Some((_, cuts)) = rest.get_mut(rj) {
                        cuts.push(second);
                    }
                    splices += 1.0;
                    done = true;
                    break 'two;
                }
            }
            if done {
                continue;
            }
            if it.length <= long || it.length < 3.0 * min || splices + 2.0 > per {
                ok = false;
                break;
            }
            // in three, over the largest leftovers
            let big_start = roomy.len().saturating_sub(16);
            let big: Vec<(usize, f64)> = roomy.get(big_start..).unwrap_or(&[]).to_vec();
            let l = it.length;
            let mut done3 = false;
            'three: for &(ia, la) in &big {
                for &(ib, lb) in &big {
                    for &(ic, lc) in &big {
                        if ia == ib || ib == ic || ia == ic || la + lb + lc < l {
                            continue;
                        }
                        let p = furthest(it.zones.as_deref(), l, js_max(min, l - lb - lc), js_min(la, l - 2.0 * min));
                        let Some(p) = p else { continue };
                        let q = furthest(it.zones.as_deref(), l, js_max(p + min, l - lc), js_min(p + lb, l - min));
                        let Some(q) = q else { continue };
                        next = next.saturating_add(1);
                        let ends = [0.0, p, q, l];
                        let targets = [ia, ib, ic];
                        let mut cuts: Vec<SpliceCut> = Vec::with_capacity(3);
                        for (i, ends_i) in ends.windows(2).enumerate() {
                            let Some(&to) = ends_i.first() else { continue };
                            let Some(&from) = ends_i.last() else { continue };
                            cuts.push(SpliceCut {
                                mark: it.mark.clone(),
                                length: from - to,
                                zones: None,
                                whole: false,
                                of: Some(next),
                                seg: Some(i as u32 + 1),
                                segs: Some(3),
                                at: Some(to),
                            });
                        }
                        for (cut, &target) in cuts.into_iter().zip(targets.iter()) {
                            if let Some((_, rc)) = rest.get_mut(target) {
                                rc.push(cut);
                            }
                        }
                        splices += 2.0;
                        done3 = true;
                        break 'three;
                    }
                }
            }
            if !done3 {
                ok = false;
                break;
            }
        }
        if !ok {
            continue;
        }
        for (idx, cuts) in rest {
            if let Some(b) = bars.get_mut(idx) {
                b.cuts = cuts;
            }
        }
        if gi < bars.len() {
            bars.remove(gi);
        }
        member = next;
    }
    SpliceOut { bars: bars.iter().map(|b| SpliceBar { cuts: b.cuts.clone() }).collect(), too_long }
}

impl SpliceCut {
    /// The cut as the JS object: `of`, `seg`, `segs` and `at` on a spliced piece; `zones` and `whole` kept from
    /// the item on an unsplit one.
    pub fn j(&self) -> Value {
        Obj::new()
            .set("mark", self.mark.as_str())
            .set("length", self.length)
            .opt("zones", self.zones.clone())
            .opt("whole", if self.whole { Some(true) } else { None })
            .opt("of", self.of)
            .opt("seg", self.seg)
            .opt("segs", self.segs)
            .opt("at", self.at)
            .done()
    }
}
impl SpliceBar {
    pub fn j(&self) -> Value {
        Obj::new().set("cuts", self.cuts.iter().map(SpliceCut::j).collect::<Vec<Value>>()).done()
    }
}
impl SpliceOut {
    /// `{ bars: [{ cuts }], tooLong: [mark] }`.
    pub fn j(&self) -> Value {
        Obj::new().set("bars", self.bars.iter().map(SpliceBar::j).collect::<Vec<Value>>()).set("tooLong", self.too_long.clone()).done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{Hole, Part};
    use crate::geom::frame;
    use crate::jv::JStr;
    use crate::profiles::Profile;
    use crate::sections::Shape;
    use crate::state::Cut;
    use serde_json::{Value, json};
    use std::collections::HashMap;
    use std::sync::Arc;

    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/data/nest_splice_oracle.json")).unwrap_or(Value::Null)
    }
    fn f(v: &Value) -> f64 {
        v.as_f64().unwrap_or(f64::NAN)
    }
    fn vec3(v: &Value) -> [f64; 3] {
        let a = v.as_array().cloned().unwrap_or_default();
        [f(&a[0]), f(&a[1]), f(&a[2])]
    }
    fn profile(width: f64, depth: f64) -> Arc<Profile> {
        Arc::new(Profile {
            s: Shape::default(),
            loops: vec![],
            area: 0.0,
            mass: 0.0,
            mass_from: String::new(),
            width,
            depth,
            perimeter: 0.0,
        })
    }
    fn part_of(v: &Value) -> Part {
        let id = v["id"].as_str().unwrap_or("").to_string();
        let start = vec3(&v["start"]);
        let end = vec3(&v["end"]);
        let rotation = f(&v["rotation"]);
        let profile_v = &v["profile"];
        let holes = v["holes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|h| {
                        let p = h.as_array().cloned().unwrap_or_default();
                        Hole { face: JStr::new("web"), x: f(&p[0]), y: 0.0, d: f(&p[1]), id: None, conn: None }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let cuts = v["cuts"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|c| {
                        let p = c.as_array().cloned().unwrap_or_default();
                        Cut {
                            id: None,
                            kind: "cope".into(),
                            end: p.first().and_then(Value::as_str).unwrap_or("").to_string(),
                            side: String::new(),
                            length: f(&p[1]),
                            depth: 0.0,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Part {
            id: id.clone(),
            member: None,
            conn: None,
            stair: None,
            kind: JStr::new("member"),
            role: None,
            ifc: None,
            name: None,
            profile: profile(f(&profile_v["width"]), f(&profile_v["depth"])),
            profile_name: String::new(),
            material: JStr::new(""),
            frame: frame(start, end, rotation),
            voff: f(&v["voff"]),
            length: f(&v["length"]),
            start,
            end,
            position: JStr::new("center"),
            rotation,
            phase: 1.0,
            holes,
            cuts,
            setback: [0.0, 0.0],
            end_cuts: None,
            attach_to: v["attachTo"].as_str().map(str::to_string),
            loose: None,
            outline: None,
            asm_as: None,
            weight: 0.0,
        }
    }
    fn built_of(v: &Value) -> Built {
        let mut out = Built::default();
        let mut by_id: HashMap<String, usize, cc_m3d::omap::FxBuild> = HashMap::default();
        for p in v.as_array().into_iter().flatten() {
            let part = part_of(p);
            by_id.insert(part.id.clone(), out.parts.len());
            out.parts.push(part);
        }
        out.by_id = by_id;
        out
    }
    fn item_of(v: &Value) -> SpliceItem {
        SpliceItem {
            mark: v["mark"].as_str().unwrap_or("").to_string(),
            length: f(&v["length"]),
            zones: v.get("zones").and_then(Value::as_array).map(|zs| {
                zs.iter()
                    .map(|z| {
                        let a = z.as_array().cloned().unwrap_or_default();
                        [f(&a[0]), f(&a[1])]
                    })
                    .collect()
            }),
            whole: v["whole"].as_bool().unwrap_or(false),
        }
    }
    fn close(a: &Value, b: &Value, path: &str) {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
                assert!((x - y).abs() <= 1e-9 + 1e-9 * x.abs().max(y.abs()), "{path}: {x} vs {y}");
            }
            (Value::Array(x), Value::Array(y)) => {
                assert_eq!(x.len(), y.len(), "{path}: length {} vs {}", x.len(), y.len());
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    close(u, v, &format!("{path}[{i}]"));
                }
            }
            (Value::Object(x), Value::Object(y)) => {
                assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>(), "{path}: keys");
                for (k, u) in x {
                    close(u, &y[k], &format!("{path}.{k}"));
                }
            }
            _ => assert_eq!(a, b, "{path}"),
        }
    }

    /// Expected values are a Node run of the reference (`tests/data/nest_splice_oracle.json`; nest-splice.js +
    /// geom.js at detailcraft-v0.16.0).
    #[test]
    fn nest_splice_016_oracle() {
        let o = oracle();
        let mut n = 0usize;
        for c in o["zones"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            let built = built_of(&c["parts"]);
            let ids: Vec<String> = c["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
            let clear = c.get("clear").map_or(150.0, f);
            match splice_zones(&built, &ids, clear) {
                Ok(z) => {
                    let got = Value::Array(z.iter().map(|p| json!([p[0], p[1]])).collect());
                    close(&got, &c["expect"], name);
                }
                Err(e) => panic!("zones/{name}: unexpected error {e}"),
            }
            n += 1;
        }
        let mut m = 0usize;
        for c in o["bars"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            let items: Vec<SpliceItem> = c["items"].as_array().into_iter().flatten().map(item_of).collect();
            let oo = &c["opts"];
            let max = f(&oo["max"]);
            let kerf = oo.get("kerf").map_or(0.0, f);
            let trim = oo.get("trim").map_or(0.0, f);
            // the caller's room: what is left after the cuts and their kerfs (nest.js)
            let room = |cuts: &[SpliceCut]| (max - trim) - cuts.iter().fold(0.0, |s, c| s + c.length + kerf);
            let mut opts = SpliceOpts::new(max - trim, &room);
            opts.min = oo.get("min").map_or(1000.0, f);
            opts.per = oo.get("per").map_or(2.0, f);
            opts.long = oo.get("long").map_or(6000.0, f);
            let got = splice_bars(&items, &opts).j();
            close(&got, &c["expect"], name);
            m += 1;
        }
        assert_eq!(n, o["zones"].as_array().map_or(0, Vec::len), "every zones case ran");
        assert_eq!(m, o["bars"].as_array().map_or(0, Vec::len), "every bars case ran");
        assert!(n >= 8 && m >= 8, "the oracle covers the module's branches ({n} zones, {m} bars cases)");
    }

    #[test]
    fn missing_part_is_an_error_not_a_panic() {
        let built = Built::default();
        assert!(splice_zones(&built, &["nope".to_string()], 150.0).is_err());
    }

    #[test]
    fn zones_absent_is_whole_length_but_empty_zones_is_nowhere() {
        let one = SpliceItem::new("a", 5000.0);
        assert_eq!(spot(one.zones.as_deref(), one.length, 0.0, 5000.0), Some((5000.0, false)));
        let none = SpliceItem { mark: "a".into(), length: 5000.0, zones: Some(vec![]), whole: false };
        assert_eq!(spot(none.zones.as_deref(), none.length, 0.0, 5000.0), None);
        let flip = SpliceItem { mark: "a".into(), length: 5000.0, zones: Some(vec![[3000.0, 4000.0]]), whole: false };
        // the zone mirrored from the far end is [1000, 2000]
        assert_eq!(spot(flip.zones.as_deref(), flip.length, 0.0, 1900.0), Some((1900.0, true)));
    }
}

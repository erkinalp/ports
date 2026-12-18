//! zoning.js — what a lot allows (0.7 LC.1 M3): setbacks per lot line, a height cap, a sky-exposure plane, floor area
//! ratio and coverage. The limits are typed by the person; CivilCraft ships no zoning code library.
//!
//! zone = { parcel, front, side, rear, frontCourse, rearCourse, setbacks: { [course]: distance }, show, heightCap,
//!          sky: null | { h0, rise, from: 'front' | 'all' }, far, coverage }

use crate::featureline::{Feature, offset_feature};
use crate::geo::{P2, P3};
use crate::js::{J, JsMath, Obj, fin, hypot, is_integer, usize_of};
use crate::massing::{self, Mass, signed_area};
use crate::parcels::{Corner, Course, courses};
use crate::re;
use serde_json::{Map, Value, json};

/// A zoning record.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub parcel: String,
    pub front: f64,
    pub side: f64,
    pub rear: f64,
    pub front_course: usize,
    pub rear_course: Option<usize>,
    pub setbacks: Map<String, Value>,
    pub show: bool,
    pub height_cap: f64,
    pub sky: Option<Sky>,
    pub far: f64,
    pub coverage: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub h0: f64,
    pub rise: f64,
    pub from_front: bool,
}
impl J for Sky {
    fn j(&self) -> Value {
        Obj::new().set("h0", self.h0).set("rise", self.rise).set("from", if self.from_front { "front" } else { "all" }).done()
    }
}
impl J for Zone {
    fn j(&self) -> Value {
        let mut o = Obj::new();
        o.put("parcel", &self.parcel);
        o.put("front", self.front);
        o.put("side", self.side);
        o.put("rear", self.rear);
        o.put("frontCourse", self.front_course);
        o.put("rearCourse", self.rear_course);
        o.put("setbacks", Value::Object(self.setbacks.clone()));
        o.put("show", self.show);
        o.put("heightCap", self.height_cap);
        o.put("sky", self.sky);
        o.put("far", self.far);
        o.put("coverage", self.coverage);
        o.done()
    }
}

fn nz(v: Option<&Value>, max: f64) -> f64 {
    match fin(v) {
        Some(x) if x > 0.0 && x < max => x,
        _ => 0.0,
    }
}
fn idx(v: Option<&Value>) -> Option<usize> {
    let x = fin(v)?;
    if is_integer(x) && (0.0..5000.0).contains(&x) { usize_of(x) } else { None }
}

/// `cleanZone(o, units)` (untrusted: the project file) → zone | null.
pub fn clean_zone(o: &Value, units: &str) -> Option<Zone> {
    if !o.is_object() {
        return None;
    }
    let parcel = crate::js::string_of(o.get("parcel"));
    if !crate::js::test(re!("^r\\d{1,16}$"), &parcel) {
        return None;
    }
    let big = if units == "m" { 1000.0 } else { 3000.0 };
    let mut setbacks = Map::new();
    if let Some(sb) = o.get("setbacks").and_then(Value::as_object) {
        for (k, v) in sb.iter().take(5000) {
            if crate::js::test(re!("^\\d{1,4}$"), k)
                && let Some(x) = fin(Some(v))
                && x >= 0.0
                && x < big
            {
                setbacks.insert(k.clone(), crate::js::jnum(x));
            }
        }
    }
    let sky = match o.get("sky").filter(|s| s.is_object()) {
        Some(s) if nz(s.get("rise"), 100.0) > 0.0 => Some(Sky {
            h0: nz(s.get("h0"), big),
            rise: nz(s.get("rise"), 100.0),
            from_front: s.get("from").and_then(Value::as_str) != Some("all"),
        }),
        _ => None,
    };
    Some(Zone {
        parcel,
        front: nz(o.get("front"), big),
        side: nz(o.get("side"), big),
        rear: nz(o.get("rear"), big),
        front_course: idx(o.get("frontCourse")).unwrap_or(0),
        rear_course: idx(o.get("rearCourse")),
        setbacks,
        show: o.get("show") == Some(&Value::Bool(true)),
        height_cap: nz(o.get("heightCap"), 10000.0),
        sky,
        far: nz(o.get("far"), 1000.0),
        coverage: fin(o.get("coverage")).filter(|c| *c > 0.0 && *c <= 1.0).unwrap_or(0.0),
    })
}

/// A lot ring point with the course it starts.
#[derive(Clone, Copy, Debug)]
pub struct RingPt {
    pub x: f64,
    pub y: f64,
    pub course: usize,
}
impl RingPt {
    fn p(&self) -> P2 {
        P2 { x: self.x, y: self.y }
    }
}

/// `lotRing(parcel)` → the lot's outline counter-clockwise, arcs as chords, each point with its course.
pub fn lot_ring(pts: &[Corner]) -> Vec<RingPt> {
    let cs = courses(pts);
    let mut ring: Vec<RingPt> = Vec::new();
    for (i, c) in cs.iter().enumerate() {
        match c {
            Course::Line { from, .. } => ring.push(RingPt { x: from.x, y: from.y, course: i }),
            Course::Curve { from, a, .. } => {
                ring.push(RingPt { x: from.x, y: from.y, course: i });
                let a0 = (from.y - a.c.y).jatan2(from.x - a.c.x);
                let step_raw = 2.0 * (1.0 - 0.01 / a.r.max(0.02)).clamp(0.0, 1.0).jacos();
                let step = if step_raw == 0.0 { std::f64::consts::PI / 8.0 } else { step_raw };
                let n = (a.delta / step).ceil().clamp(2.0, 400.0);
                let n_us = usize_of(n).unwrap_or(2);
                for k in 1..n_us {
                    let frac = k as f64 / n_us as f64;
                    let ang = a0 + a.turn * a.delta * frac;
                    ring.push(RingPt { x: a.c.x + a.r * ang.jcos(), y: a.c.y + a.r * ang.jsin(), course: i });
                }
            }
        }
    }
    let flat: Vec<P2> = ring.iter().map(RingPt::p).collect();
    if signed_area(&flat) < 0.0 {
        let mut r = ring;
        r.reverse();
        let n = r.len();
        return (0..n)
            .filter_map(|k| {
                let p = r.get(k)?;
                let next = r.get((k + 1) % n)?;
                Some(RingPt { x: p.x, y: p.y, course: next.course })
            })
            .collect();
    }
    ring
}

fn ring_edges(ring: &[RingPt]) -> Vec<(RingPt, RingPt, usize)> {
    let n = ring.len();
    (0..n)
        .filter_map(|i| {
            let p = *ring.get(i)?;
            let b = *ring.get((i + 1) % n)?;
            Some((p, b, p.course))
        })
        .collect()
}

fn course_dir(c: &Course) -> f64 {
    match c {
        Course::Line { dir, .. } => *dir,
        Course::Curve { a, .. } => a.chord_dir,
    }
}
fn course_mid(c: &Course) -> (f64, f64) {
    match c {
        Course::Line { from, to, .. } | Course::Curve { from, to, .. } => ((from.x + to.x) / 2.0, (from.y + to.y) / 2.0),
    }
}

/// `courseSetbacks(parcel, zone)` → the distance per course.
pub fn course_setbacks(pts: &[Corner], zone: &Zone) -> Vec<f64> {
    let cs = courses(pts);
    let n = cs.len();
    if n == 0 {
        return Vec::new();
    }
    let f = zone.front_course.min(n - 1);
    let rear: usize = match zone.rear_course {
        Some(r) if r < n && r != f => r,
        _ => {
            let (fmx, fmy) = cs.get(f).map(course_mid).unwrap_or((0.0, 0.0));
            let fd = cs.get(f).map(course_dir).unwrap_or(0.0);
            let mut best = f64::NEG_INFINITY;
            let mut rear = f;
            for (i, c) in cs.iter().enumerate() {
                if i == f {
                    continue;
                }
                let d = course_dir(c);
                let anti = -(d - fd).jcos();
                let (mx, my) = course_mid(c);
                let far = hypot(mx - fmx, my - fmy);
                let score = if anti > 0.5 { far } else { f64::NEG_INFINITY };
                if score > best {
                    best = score;
                    rear = i;
                }
            }
            rear
        }
    };
    (0..n)
        .map(|i| {
            if let Some(typed) = zone.setbacks.get(&i.to_string()).and_then(Value::as_f64).filter(|v| v.is_finite()) {
                return typed;
            }
            if i == f {
                zone.front
            } else if i == rear {
                zone.rear
            } else {
                zone.side
            }
        })
        .collect()
}

/// The setback envelope.
#[derive(Clone, Debug)]
pub struct Envelope {
    pub ring: Vec<RingPt>,
    pub courses: usize,
    pub distances: Vec<f64>,
    pub lot_area: f64,
    pub poly: Option<Vec<P2>>,
    pub area: f64,
    pub problem: Option<String>,
    pub uniform: bool,
}
impl J for Envelope {
    fn j(&self) -> Value {
        let ring: Vec<Value> = self.ring.iter().map(|p| json!({ "x": p.x, "y": p.y, "course": p.course })).collect();
        let mut o = Obj::new();
        o.put("ring", ring);
        o.put("courses", self.courses);
        o.put("distances", &self.distances);
        o.put("lotArea", self.lot_area);
        o.put("poly", &self.poly);
        o.put("area", self.area);
        o.put("problem", &self.problem);
        o.put("uniform", self.uniform);
        o.done()
    }
}

/// Per-edge mitre (sitelines.js `mitreInset`): edge i (ring[i] → ring[i+1]) moved in (to its left) by per[i].
pub fn mitre_inset(ring: &[P2], per: &[f64]) -> (Option<Vec<P2>>, Option<String>) {
    let n = ring.len();
    if n == 0 || per.len() < n {
        return (None, Some("repeat".into()));
    }
    let mut e: Vec<(f64, f64, f64, f64, f64, f64)> = Vec::with_capacity(n);
    for i in 0..n {
        let a = *ring.get(i).unwrap_or(&P2 { x: 0.0, y: 0.0 });
        let b = *ring.get((i + 1) % n).unwrap_or(&P2 { x: 0.0, y: 0.0 });
        let l = hypot(b.x - a.x, b.y - a.y);
        if l < 1e-12 {
            return (None, Some("repeat".into()));
        }
        let ux = (b.x - a.x) / l;
        let uy = (b.y - a.y) / l;
        let nx = -uy;
        let ny = ux;
        let d = per.get(i).copied().unwrap_or(0.0);
        e.push((a.x + nx * d, a.y + ny * d, ux, uy, nx, ny));
    }
    let mut out: Vec<P2> = Vec::with_capacity(n);
    for i in 0..n {
        let p = *e.get((i + n - 1) % n).unwrap_or(&(0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
        let q = *e.get(i).unwrap_or(&(0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
        let cr = p.2 * q.3 - p.3 * q.2;
        if cr.abs() < 1e-9 {
            if ((q.0 - p.0) * p.4 + (q.1 - p.1) * p.5).abs() > 1e-9 {
                return (None, Some("step".into()));
            }
            out.push(P2 { x: q.0, y: q.1 });
            continue;
        }
        let dx = q.0 - p.0;
        let dy = q.1 - p.1;
        let s = (dx * q.3 - dy * q.2) / cr;
        if s.abs() > 1e7 {
            return (None, Some("sharp".into()));
        }
        out.push(P2 { x: p.0 + s * p.2, y: p.1 + s * p.3 });
    }
    for i in 0..n {
        let a = out.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let b = out.get((i + 1) % n).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let ei = e.get(i).copied().unwrap_or((0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
        if (b.x - a.x) * ei.2 + (b.y - a.y) * ei.3 <= 1e-12 {
            return (None, Some("fold".into()));
        }
    }
    (Some(out), None)
}

fn inside(p: P2, poly: &[P2]) -> bool {
    let mut c = false;
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = poly.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let b = poly.get(j).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        if (a.y > p.y) != (b.y > p.y) && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x {
            c = !c;
        }
        j = i;
    }
    c
}
fn on_edge(p: P2, poly: &[P2], tol: f64) -> bool {
    let n = poly.len();
    for i in 0..n {
        let a = poly.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let b = poly.get((i + 1) % n).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let l = hypot(b.x - a.x, b.y - a.y);
        if l < 1e-12 {
            continue;
        }
        let u = (((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / (l * l)).clamp(0.0, 1.0);
        if hypot(p.x - a.x - u * (b.x - a.x), p.y - a.y - u * (b.y - a.y)) < tol {
            return true;
        }
    }
    false
}
fn simple(poly: &[P2]) -> bool {
    let n = poly.len();
    let cross = |o: P2, a: P2, b: P2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    for i in 0..n {
        for j in (i + 1)..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let a = poly.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
            let b = poly.get((i + 1) % n).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
            let c = poly.get(j).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
            let d = poly.get((j + 1) % n).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
            let d1 = cross(a, b, c);
            let d2 = cross(a, b, d);
            let d3 = cross(c, d, a);
            let d4 = cross(c, d, b);
            if ((d1 > 1e-12 && d2 < -1e-12) || (d1 < -1e-12 && d2 > 1e-12)) && ((d3 > 1e-12 && d4 < -1e-12) || (d3 < -1e-12 && d4 > 1e-12))
            {
                return false;
            }
        }
    }
    true
}

/// `envelope(parcel, zone)`.
pub fn envelope(pts: &[Corner], zone: &Zone) -> Envelope {
    let ring = lot_ring(pts);
    let ring_pts: Vec<P2> = ring.iter().map(RingPt::p).collect();
    let lot_area = signed_area(&ring_pts).abs();
    let dist = course_setbacks(pts, zone);
    let per: Vec<f64> = ring.iter().map(|p| dist.get(p.course).copied().unwrap_or(0.0)).collect();
    let base = |poly: Option<Vec<P2>>, area: f64, problem: Option<String>, uniform: bool| Envelope {
        ring: ring.clone(),
        courses: dist.len(),
        distances: dist.clone(),
        lot_area,
        poly,
        area,
        problem,
        uniform,
    };
    if per.iter().all(|d| *d == 0.0) {
        return base(Some(ring_pts.clone()), lot_area, None, true);
    }
    let uniform = per.iter().all(|d| (d - per.first().copied().unwrap_or(0.0)).abs() < 1e-12);
    let mut poly: Option<Vec<P2>> = None;
    let mut problem: Option<String> = None;
    if uniform {
        let d = per.first().copied().unwrap_or(0.0);
        let f = Feature {
            id: None,
            name: String::new(),
            pts: ring_pts.iter().map(|p| P3 { x: p.x, y: p.y, z: 0.0 }).collect(),
            bulges: ring_pts.iter().map(|_| 0.0).collect(),
            closed: true,
            use_: "eg".into(),
            daylight: false,
            cut: 2.0,
            fill: 2.0,
            tag: None,
            construction: false,
            stroke: None,
        };
        let (r, prob) = offset_feature(&f, -d, None, None);
        match r {
            Some(fe) => poly = Some(fe.pts.iter().map(|p| P2 { x: p.x, y: p.y }).collect()),
            None => problem = Some(prob.unwrap_or_else(|| "fold".into())),
        }
    } else {
        let (r, prob) = mitre_inset(&ring_pts, &per);
        if let Some(p) = r {
            poly = Some(p);
        } else {
            problem = prob;
        }
    }
    if let Some(p) = &poly {
        let flat: Vec<P2> = p.clone();
        let a = signed_area(&flat);
        let ok = simple(&flat) && a.abs() > 1e-9 && a > 0.0 && flat.iter().all(|q| inside(*q, &ring_pts) || on_edge(*q, &ring_pts, 1e-7));
        if !ok {
            poly = None;
            problem = Some("fold".into());
        }
    }
    let area = poly.as_ref().map_or(0.0, |p| signed_area(p).abs());
    base(poly, area, problem, uniform)
}

/// `allowedHeight(parcel, zone, pts)`.
pub fn allowed_height(pts: &[Corner], zone: &Zone, foot: &[P2]) -> (f64, Option<&'static str>, Option<Value>) {
    let mut height = if zone.height_cap > 0.0 { zone.height_cap } else { f64::INFINITY };
    let mut by = if zone.height_cap > 0.0 { Some("cap") } else { None };
    let mut at: Option<Value> = None;
    if let Some(sky) = zone.sky {
        let ring = lot_ring(pts);
        let cs = courses(pts);
        if !cs.is_empty() {
            let f = zone.front_course.min(cs.len() - 1);
            let lines: Vec<(RingPt, RingPt, usize)> =
                ring_edges(&ring).into_iter().filter(|(_, _, c)| !sky.from_front || *c == f).collect();
            for p in foot {
                for (a, b, course) in &lines {
                    let l = hypot(b.x - a.x, b.y - a.y);
                    if l < 1e-12 {
                        continue;
                    }
                    let s = ((p.x - a.x) * -(b.y - a.y) + (p.y - a.y) * (b.x - a.x)) / l;
                    let h = sky.h0 + sky.rise * s.max(0.0);
                    if h < height {
                        height = h;
                        by = Some("sky");
                        at = Some(json!({ "x": p.x, "y": p.y, "course": course }));
                    }
                }
            }
        }
    }
    (height, by, at)
}

fn clip_convex(subject: &[P2], clip: &[P2]) -> Vec<P2> {
    let mut out: Vec<P2> = subject.to_vec();
    let n = clip.len();
    for i in 0..n {
        if out.is_empty() {
            break;
        }
        let a = clip.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let b = clip.get((i + 1) % n).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let side = |p: P2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        let mut inn: Vec<P2> = Vec::new();
        let m = out.len();
        for k in 0..m {
            let p = out.get(k).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
            let q = out.get((k + 1) % m).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
            let sp = side(p);
            let sq = side(q);
            if sp >= 0.0 {
                inn.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let u = sp / (sp - sq);
                inn.push(P2 { x: p.x + (q.x - p.x) * u, y: p.y + (q.y - p.y) * u });
            }
        }
        out = inn;
    }
    out
}

/// `insideArea(poly, pts)`: area of a footprint inside the envelope polygon.
pub fn inside_area(poly: Option<&[P2]>, pts: &[P2]) -> f64 {
    let Some(poly) = poly else { return 0.0 };
    if poly.len() < 3 {
        return 0.0;
    }
    let tri = massing::triangulate(poly);
    let mut sum = 0.0;
    let mut i = 0usize;
    while i + 2 < tri.len() {
        let a = tri.get(i).and_then(|k| poly.get(*k)).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let b = tri.get(i + 1).and_then(|k| poly.get(*k)).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let c = tri.get(i + 2).and_then(|k| poly.get(*k)).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let t = [a, b, c];
        sum += signed_area(&clip_convex(pts, &t)).abs();
        i += 3;
    }
    sum
}

/// `checkMasses(parcel, zone, masses)`: every limit the person typed, against the masses on this lot.
pub fn check_masses(pts: &[Corner], zone: &Zone, masses: &[Mass]) -> Value {
    let env = envelope(pts, zone);
    let lot_area = env.lot_area;
    let mut items: Vec<Value> = Vec::new();
    let footprint: f64 = masses.iter().map(massing::mass_area).sum();
    let gfa: f64 = masses.iter().map(massing::mass_gfa).sum();
    let coverage = if lot_area != 0.0 { footprint / lot_area } else { 0.0 };
    let far = if lot_area != 0.0 { gfa / lot_area } else { 0.0 };
    let any = zone.front != 0.0 || zone.side != 0.0 || zone.rear != 0.0 || !zone.setbacks.is_empty();
    if any {
        for m in masses {
            let a = massing::mass_area(m);
            let idv = m.id.as_deref().map_or(Value::Null, |s| Value::String(s.into()));
            match &env.poly {
                None => {
                    items.push(json!({ "key": "setback", "ok": false, "limit": 0.0, "value": a, "mass": idv,
                        "problem": env.problem.as_deref().map_or(Value::Null, |s| Value::String(s.into())) }));
                }
                Some(poly) => {
                    let out = a - inside_area(Some(poly), &m.pts);
                    items.push(
                        json!({ "key": "setback", "ok": out <= 1e-6 * a.max(1.0), "limit": 0.0, "value": out.max(0.0), "mass": idv }),
                    );
                }
            }
        }
    }
    if zone.height_cap > 0.0 || zone.sky.is_some() {
        for m in masses {
            let (height, by, _at) = allowed_height(pts, zone, &m.pts);
            let h = massing::mass_height(m);
            let idv = m.id.as_deref().map_or(Value::Null, |s| Value::String(s.into()));
            items.push(json!({ "key": "height", "ok": h <= height + 1e-9, "limit": height, "value": h, "mass": idv,
                "by": by.map_or(Value::Null, |s| Value::String(s.into())) }));
        }
    }
    if zone.far > 0.0 {
        items.push(json!({ "key": "far", "ok": far <= zone.far + 1e-9, "limit": zone.far, "value": far }));
    }
    if zone.coverage > 0.0 {
        items.push(json!({ "key": "coverage", "ok": coverage <= zone.coverage + 1e-9, "limit": zone.coverage, "value": coverage }));
    }
    let ok = items.iter().all(|i| i.get("ok").and_then(Value::as_bool).unwrap_or(false));
    json!({ "envelope": env.j(), "lotArea": lot_area, "coverage": coverage, "far": far, "items": items, "ok": ok })
}

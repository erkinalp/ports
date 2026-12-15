//! daylight-bim.js — the average daylight factor of each room and its CSV (0.14.0 `app/daylight-bim.js`). The IFC
//! geometry walk (gatherRooms) waits on the IFC reader; this module is the pure half after the geometry is gathered:
//! rooms and their windows with glazed area and sky angle → reflectances, ADF, band; CSV with the caller's words.

#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use crate::daylight::{Areas, Reflectance, WindowDf, average_df, band, mean_reflectance};

/// `DEFAULTS` of the daylight inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct DaylightInputs {
    pub t: f64,
    pub glazed_share: f64,
    pub m: f64,
    pub refl: Reflectance,
}

impl Default for DaylightInputs {
    fn default() -> Self {
        DaylightInputs { t: 0.7, glazed_share: 0.75, m: 1.0, refl: Reflectance::default() }
    }
}

/// A window as gatherRooms gives it: glazed area? no — its overall area (m²) and sky angle θ (degrees).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatheredWindow {
    pub id: String,
    pub area: f64,
    pub theta: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatheredRoom {
    pub id: String,
    pub name: String,
    pub long_name: String,
    pub storey: String,
    /// every inside surface A = floor + wall + ceiling (m²)
    pub a: f64,
    pub areas: Areas,
    pub windows: Vec<GatheredWindow>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DaylightWindow {
    pub id: String,
    pub area: f64,
    pub theta: f64,
    pub glazed: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DaylightRoom {
    pub id: String,
    pub name: String,
    pub long_name: String,
    pub storey: String,
    pub a: f64,
    pub areas: Areas,
    pub windows: Vec<DaylightWindow>,
    pub r: f64,
    pub adf: f64,
    pub band: &'static str,
}

/// `daylight(gathered, inputs)` — reflectances, glazed areas, average daylight factor and its band per room.
pub fn daylight(rooms: &[GatheredRoom], inputs: &DaylightInputs) -> Vec<DaylightRoom> {
    rooms
        .iter()
        .map(|room| {
            let r = mean_reflectance(room.areas, inputs.refl);
            let windows: Vec<DaylightWindow> = room
                .windows
                .iter()
                .map(|w| DaylightWindow { id: w.id.clone(), area: w.area, theta: w.theta, glazed: w.area * inputs.glazed_share })
                .collect();
            let for_df: Vec<WindowDf> = windows.iter().map(|w| WindowDf { glazed: w.glazed, theta: w.theta }).collect();
            let adf = average_df(room.a, r, &for_df, inputs.t, inputs.m);
            DaylightRoom {
                id: room.id.clone(),
                name: room.name.clone(),
                long_name: room.long_name.clone(),
                storey: room.storey.clone(),
                a: room.a,
                areas: room.areas,
                windows,
                r,
                adf,
                band: band(adf),
            }
        })
        .collect()
}

/// The words of `daylightCsv`'s heading (the page passes them in the person's language).
#[derive(Debug, Clone, PartialEq)]
pub struct DaylightHead {
    pub room: String,
    pub storey: String,
    pub a: String,
    pub floor: String,
    pub r: String,
    pub windows: String,
    pub glazed: String,
    pub theta: String,
    pub adf: String,
    pub band: String,
    pub inputs: String,
}

impl Default for DaylightHead {
    fn default() -> Self {
        DaylightHead {
            room: "Room".into(),
            storey: "Level".into(),
            a: "Inside surfaces (m²)".into(),
            floor: "Floor (m²)".into(),
            r: "Mean reflectance".into(),
            windows: "Windows".into(),
            glazed: "Glazed area (m²)".into(),
            theta: "Sky angle θ (°)".into(),
            adf: "Average daylight factor (%)".into(),
            band: "Guidance band".into(),
            inputs: "Inputs".into(),
        }
    }
}

fn cell(v: &str) -> String {
    let mut s =
        if v.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) { format!("'{v}") } else { v.to_string() };
    if s.contains(['"', ',', '\r', '\n', ';']) {
        s = format!("\"{}\"", s.replace('"', "\"\""));
    }
    s
}

fn fixed(v: f64, digits: usize) -> String {
    crate::js::to_fixed(v, digits)
}

/// `daylightCsv(rooms, { head, storeyName, inputs, bandName })`: UTF-8 BOM, CRLF rows, guarded cells.
pub fn daylight_csv(
    rooms: &[DaylightRoom],
    head: Option<&DaylightHead>,
    storey_name: &dyn Fn(&str) -> String,
    inputs_json: &str,
    band_name: &dyn Fn(&str) -> String,
) -> String {
    let h = head.cloned().unwrap_or_default();
    let mut rows: Vec<Vec<String>> = vec![vec![
        h.room.clone(),
        h.storey.clone(),
        h.a.clone(),
        h.floor.clone(),
        h.r.clone(),
        h.windows.clone(),
        h.glazed.clone(),
        h.theta.clone(),
        h.adf.clone(),
        h.band.clone(),
    ]];
    for r in rooms {
        let name = [r.name.as_str(), r.long_name.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        let glazed: f64 = r.windows.iter().map(|w| w.glazed).sum();
        rows.push(vec![
            name,
            storey_name(&r.storey),
            fixed(r.a, 2),
            fixed(r.areas.floor, 2),
            fixed(r.r, 3),
            r.windows.len().to_string(),
            fixed(glazed, 2),
            r.windows.iter().map(|w| fixed(w.theta, 1)).collect::<Vec<_>>().join(" "),
            fixed(r.adf, 2),
            band_name(r.band),
        ]);
    }
    rows.push(vec![h.inputs.clone(), inputs_json.to_string()]);
    format!("\u{feff}{}\r\n", rows.iter().map(|r| r.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\r\n"))
}

/// A product's triangle cloud in metres: its bounding box.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bounds {
    pub lo: [f64; 3],
    pub hi: [f64; 3],
}

/// `bboxOf(tr)` of the flat triangle array (9 numbers per triangle); an empty array gives zeros.
pub fn bbox_of(tr: &[f64]) -> Bounds {
    let mut b = Bounds { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3] };
    let mut i = 0usize;
    while i < tr.len() {
        for k in 0..3 {
            if let Some(&v) = tr.get(i + k) {
                b.lo[k] = b.lo[k].min(v);
                b.hi[k] = b.hi[k].max(v);
            }
        }
        i += 3;
    }
    if !b.lo[0].is_finite() { Bounds::default() } else { b }
}

/// `triArea(tr, i)`: the triangle's area and the z component of its unit normal.
pub fn tri_area(tr: &[f64], i: usize) -> (f64, f64) {
    let g = |o: usize| tr.get(i + o).copied().unwrap_or(0.0);
    let (ax, ay, az) = (g(3) - g(0), g(4) - g(1), g(5) - g(2));
    let (bx, by, bz) = (g(6) - g(0), g(7) - g(1), g(8) - g(2));
    let (cx, cy, cz) = (ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx);
    let l = cx.hypot(cy).hypot(cz);
    (l / 2.0, if l > 0.0 { cz / l } else { 0.0 })
}

/// Closest point of a triangle to p (Ericson, Real-Time Collision Detection 5.1.5).
pub fn closest_on_tri(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let sub = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let add = |x: [f64; 3], y: [f64; 3]| [x[0] + y[0], x[1] + y[1], x[2] + y[2]];
    let mul = |x: [f64; 3], t: f64| [x[0] * t, x[1] * t, x[2] * t];
    let dot = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add(a, mul(ab, d1 / (d1 - d3)));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add(a, mul(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return add(b, mul(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let den = 1.0 / (va + vb + vc);
    add(add(a, mul(ab, vb * den)), mul(ac, vc * den))
}

/// `nearestOnShell(p, tr)`: the closest point on any triangle of the cloud, or None when the cloud is empty.
pub fn nearest_on_shell(p: [f64; 3], tr: &[f64]) -> Option<(f64, [f64; 3])> {
    let mut best = f64::INFINITY;
    let mut at: Option<[f64; 3]> = None;
    let mut i = 0usize;
    while i + 8 < tr.len() {
        let g = |o: usize| tr.get(i + o).copied().unwrap_or(0.0);
        let q = closest_on_tri(p, [g(0), g(1), g(2)], [g(3), g(4), g(5)], [g(6), g(7), g(8)]);
        let d = (q[0] - p[0]).hypot(q[1] - p[1]).hypot(q[2] - p[2]);
        if d < best {
            best = d;
            at = Some(q);
        }
        i += 9;
    }
    at.map(|q| (best, q))
}

/// `facing(tr)`: the level direction across which the cloud is thinnest (the way a window's glass faces).
pub fn facing(tr: &[f64]) -> [f64; 2] {
    let width = |a: f64| -> f64 {
        let (x, y) = (a.cos(), a.sin());
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut i = 0usize;
        while i < tr.len() {
            let (Some(&px), Some(&py)) = (tr.get(i), tr.get(i + 1)) else { break };
            let u = px * x + py * y;
            lo = lo.min(u);
            hi = hi.max(u);
            i += 3;
        }
        hi - lo
    };
    let mut best = 0.0_f64;
    let mut bw = f64::INFINITY;
    for d in 0..180 {
        let w = width(f64::from(d) * std::f64::consts::PI / 180.0);
        if w < bw - 1e-12 {
            bw = w;
            best = f64::from(d);
        }
    }
    let mut fine = best;
    let mut d = best - 1.0;
    while d <= best + 1.0 {
        let w = width(d * std::f64::consts::PI / 180.0);
        if w < bw - 1e-12 {
            bw = w;
            fine = d;
        }
        d += 0.1;
    }
    let a = fine * std::f64::consts::PI / 180.0;
    [a.cos(), a.sin()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_and_csv_as_the_js() {
        let g = vec![GatheredRoom {
            id: "r1".into(),
            name: "Living".into(),
            long_name: "Living room".into(),
            storey: "L1".into(),
            a: 100.0,
            areas: Areas { floor: 30.0, wall: 60.0, ceiling: 30.0, glass: 10.0 },
            windows: vec![
                GatheredWindow { id: "w1".into(), area: 4.0, theta: 30.0 },
                GatheredWindow { id: "w2".into(), area: 2.0, theta: 50.0 },
            ],
        }];
        let d = daylight(&g, &DaylightInputs::default());
        assert_eq!(d.len(), 1);
        assert!((d[0].r - 0.4461538461538462).abs() < 1e-12);
        assert!((d[0].adf - 1.4420434397163115).abs() < 1e-12);
        assert_eq!(d[0].band, "low");
        assert_eq!(d[0].windows[0].glazed, 3.0);
        assert_eq!(d[0].windows[1].glazed, 1.5);
        let csv = daylight_csv(&d, None, &|_| String::new(), "{}", &|b| b.to_string());
        assert_eq!(
            csv,
            "\u{feff}Room,Level,Inside surfaces (m²),Floor (m²),Mean reflectance,Windows,Glazed area (m²),Sky angle θ (°),Average daylight factor (%),Guidance band\r\nLiving Living room,,100.00,30.00,0.446,2,4.50,30.0 50.0,1.44,low\r\nInputs,{}\r\n"
        );
        let named = daylight_csv(&d, None, &|s| format!("Level {s}"), "T=0.7", &|b| format!("Band {b}"));
        assert!(named.contains("Level L1") && named.contains("Band low") && named.contains("T=0.7"));
    }
    #[test]
    fn geometry_primitives() {
        let tr = [0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 2.0, 1.0, 0.0];
        let b = bbox_of(&tr);
        assert_eq!(b.lo, [0.0, 0.0, 0.0]);
        assert_eq!(b.hi, [2.0, 1.0, 0.0]);
        assert_eq!(bbox_of(&[]), Bounds::default());
        let (area, nz) = tri_area(&tr, 0);
        assert!((area - 1.0).abs() < 1e-12);
        assert!((nz - 1.0).abs() < 1e-12);
        let q = closest_on_tri([1.0, 0.2, 2.0], [0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0]);
        assert!((q[0] - 1.0).abs() < 1e-12 && (q[1] - 0.2).abs() < 1e-12 && q[2].abs() < 1e-12);
        let q = closest_on_tri([-1.0, -1.0, 0.0], [0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0]);
        assert_eq!(q, [0.0, 0.0, 0.0]);
        let (d, at) = nearest_on_shell([1.0, 0.2, 2.0], &tr).unwrap();
        assert!((d - 2.0).abs() < 1e-12);
        assert!((at[0] - 1.0).abs() < 1e-12);
        assert!(nearest_on_shell([0.0, 0.0, 0.0], &[]).is_none());
        let f = facing(&tr);
        assert!(f[0].abs() < 1e-9 && (f[1] - 1.0).abs() < 1e-9, "{f:?}");
    }
}

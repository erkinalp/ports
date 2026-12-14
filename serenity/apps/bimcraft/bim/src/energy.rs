//! energy-bim.js — heating and cooling loads per room, the envelope table and the typed helpers (0.7 LC.20 item 7,
//! 0.14 MW.326; the JavaScript 0.14.0 `app/energy-bim.js`). A design aid, not a compliance calculation: a steady-state
//! heat loss, a degree-day year and a cooling peak, with the published defaults.
//!
//! This module is the pure half: `kindOf`, `facingOf`, `uFromR`, `degreeDaysCsv`, `loads` (on the caller's rooms,
//! parts and U map) and the 0.14 `envelopeRows`/`envelopeTotals`. The IFC geometry walk (`gatherEnergy`, `uValues`,
//! `uOp`, `elementsCsv`) waits on the model writer and cc-io-ifc.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::HashMap;

use crate::js::{max, round, str_num};

/// 0.335 Wh/m³K: air's density (1.2 kg/m³) × heat capacity (1005 J/kgK).
pub const RHO_C: f64 = 1.2 * 1005.0 / 3600.0;
pub const REACH: f64 = 1.5;
pub const REACH_UP: f64 = 8.0;
pub const R_IP: f64 = 1055.05585262 / (3600.0 * 0.3048 * 0.3048 * (5.0 / 9.0));
pub const R_LIMITS: [f64; 2] = [0.05, 100.0];
pub const FACINGS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

/// `DEFAULT_U` by kind.
pub fn default_u(kind: &str) -> f64 {
    match kind {
        "wall" => 0.3,
        "roof" => 0.2,
        "floor" => 0.25,
        "window" => 1.4,
        "door" => 1.6,
        _ => 0.5,
    }
}

/// `kindOf(cls, slabType)`: the kind a building element counts as in the loads.
pub fn kind_of(cls: &str, slab_type: &str) -> &'static str {
    if cls.contains("WINDOW") {
        "window"
    } else if cls.contains("DOOR") {
        "door"
    } else if cls.contains("ROOF") || slab_type.contains("ROOF") {
        "roof"
    } else if cls.contains("SLAB") || cls.contains("COVERING") {
        "floor"
    } else if cls.contains("WALL") || cls.contains("PLATE") || cls.contains("MEMBER") || cls.contains("COLUMN") || cls.contains("BEAM") {
        "wall"
    } else {
        "other"
    }
}

/// `uFromR(value, factor)`: a U-value from a typed R-value. `Ok(None)` is the JS empty string; `Err` carries the
/// catalog key "energy.err.r" for an R outside 0.05..100 m²K/W.
pub fn u_from_r(value: Option<&str>, factor: f64) -> Result<Option<f64>, &'static str> {
    let text = value.unwrap_or("").trim();
    if text.is_empty() {
        return Ok(None);
    }
    let r = str_num(text) / factor;
    let [lo, hi] = R_LIMITS;
    if !(lo..=hi).contains(&r) {
        return Err("energy.err.r");
    }
    Ok(Some(1.0 / r))
}

/// `facingOf(n, northDeg)`: the compass facing of an outward direction n (model axes, +Y = project north) with the
/// site's north turned `northDeg` degrees from +Y; "" when it points up or down.
pub fn facing_of(n: Option<[f64; 2]>, north_deg: f64) -> &'static str {
    let Some(n) = n else { return "" };
    if n[0].hypot(n[1]) < 0.5 {
        return "";
    }
    let az = (n[0].atan2(n[1]) * 180.0 / std::f64::consts::PI + north_deg + 720.0) % 360.0;
    let idx = round(az / 45.0) % 8.0;
    if !idx.is_finite() || idx < 0.0 {
        return "";
    }
    let i = usz(idx);
    FACINGS.get(i).copied().unwrap_or("")
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn usz(x: f64) -> usize {
    if x.is_finite() && x >= 0.0 { x as usize } else { 0 }
}

/// `loads`' inputs (its published defaults).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadsInputs {
    pub ti: f64,
    pub te: f64,
    pub tg: f64,
    pub ach: f64,
    pub dd: f64,
    pub te_summer: f64,
    pub ti_cool: f64,
    pub per_person: f64,
    pub w_person: f64,
    pub w_lights: f64,
    pub w_equip: f64,
}

impl Default for LoadsInputs {
    fn default() -> Self {
        LoadsInputs {
            ti: 21.0,
            te: -3.0,
            tg: 10.0,
            ach: 0.5,
            dd: 2000.0,
            te_summer: 30.0,
            ti_cool: 24.0,
            per_person: 10.0,
            w_person: 75.0,
            w_lights: 8.0,
            w_equip: 10.0,
        }
    }
}

/// One bounding part of a room, as `gatherEnergy` gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnergyPart {
    pub id: String,
    pub cls: String,
    pub name: String,
    pub exposure: String,
    pub area: f64,
    pub ded: f64,
    pub n: Option<[f64; 3]>,
}

/// One room for `loads`/`envelopeRows`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnergyRoom {
    pub id: String,
    pub name: String,
    pub long_name: String,
    pub storey: Option<f64>,
    pub floor_area: f64,
    pub volume: f64,
    pub parts: Vec<EnergyPart>,
}

/// A U-value found for a part (`{ u, source }`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UEntry {
    pub u: f64,
    pub source: &'static str,
}

/// The peak solar gain of one room on the cooling date (`solarDay`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SolarRoom {
    pub id: String,
    pub peak: f64,
    pub peak_at: Option<f64>,
}

/// A room's part after the U map is applied.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPart {
    pub id: String,
    pub cls: String,
    pub name: String,
    pub exposure: String,
    pub area: f64,
    pub ded: f64,
    pub n: Option<[f64; 3]>,
    pub u: f64,
    pub source: &'static str,
    pub ua: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HLoads {
    pub out: f64,
    pub ground: f64,
    pub vent: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HeatLoads {
    pub fabric: f64,
    pub ground: f64,
    pub vent: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CoolLoads {
    pub fabric: f64,
    pub vent: f64,
    pub people: f64,
    pub lights: f64,
    pub equip: f64,
    pub solar: f64,
    pub at: Option<f64>,
    pub total: f64,
}

/// A room after `loads`.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedRoom {
    pub id: String,
    pub name: String,
    pub long_name: String,
    pub storey: Option<f64>,
    pub floor_area: f64,
    pub volume: f64,
    pub rows: Vec<LoadedPart>,
    pub h: HLoads,
    pub heat: HeatLoads,
    pub annual: f64,
    pub cool: CoolLoads,
}

/// `loads(e, uMap, inputs, { solar })`: steady-state heat loss, degree-day year and cooling peak per room.
pub fn loads(rooms: &[EnergyRoom], u_map: &HashMap<String, UEntry>, inputs: &LoadsInputs, solar: Option<&[SolarRoom]>) -> Vec<LoadedRoom> {
    let i = inputs;
    let dt = i.ti - i.te;
    let dtg = i.ti - i.tg;
    let dts = i.te_summer - i.ti_cool;
    rooms
        .iter()
        .map(|r| {
            let rows: Vec<LoadedPart> = r
                .parts
                .iter()
                .map(|p| {
                    let (u, source) = u_map.get(&p.id).map_or((default_u("other"), "default"), |x| (x.u, x.source));
                    LoadedPart {
                        id: p.id.clone(),
                        cls: p.cls.clone(),
                        name: p.name.clone(),
                        exposure: p.exposure.clone(),
                        area: p.area,
                        ded: p.ded,
                        n: p.n,
                        u,
                        source,
                        ua: u * p.area,
                    }
                })
                .collect();
            let sum = |exp: &str| -> f64 { rows.iter().filter(|x| x.exposure == exp).map(|x| x.ua).sum() };
            let h = HLoads { out: sum("outside"), ground: sum("ground"), vent: RHO_C * i.ach * r.volume };
            let heat = HeatLoads {
                fabric: h.out * dt,
                ground: h.ground * dtg,
                vent: h.vent * dt,
                total: h.out * dt + h.ground * dtg + h.vent * dt,
            };
            let annual = if dt > 0.0 { ((h.out + h.vent + h.ground * (dtg / dt)) * i.dd * 24.0) / 1000.0 } else { 0.0 };
            let people = if i.per_person > 0.0 { (r.floor_area / i.per_person) * i.w_person } else { 0.0 };
            let sr = solar.and_then(|s| s.iter().find(|x| x.id == r.id));
            let cool = CoolLoads {
                fabric: h.out * dts,
                vent: h.vent * dts,
                people,
                lights: i.w_lights * r.floor_area,
                equip: i.w_equip * r.floor_area,
                solar: sr.map_or(0.0, |x| x.peak),
                at: sr.and_then(|x| x.peak_at),
                total: max(
                    0.0,
                    h.out * dts + h.vent * dts + people + i.w_lights * r.floor_area + i.w_equip * r.floor_area + sr.map_or(0.0, |x| x.peak),
                ),
            };
            LoadedRoom {
                id: r.id.clone(),
                name: r.name.clone(),
                long_name: r.long_name.clone(),
                storey: r.storey,
                floor_area: r.floor_area,
                volume: r.volume,
                rows,
                h,
                heat,
                annual,
                cool,
            }
        })
        .collect()
}

/// One row of the envelope table (`envelopeRows`).
#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeRow {
    pub room: String,
    pub room_id: String,
    pub storey: Option<f64>,
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub exposure: String,
    pub gross: f64,
    pub net: f64,
    pub facing: &'static str,
    pub tilt: Option<f64>,
    pub u: f64,
    pub source: &'static str,
    pub typed: bool,
    pub missing: bool,
    pub ua: f64,
}

/// A group of envelope rows: area, ua and the mean U; glazing and wall areas and their window share.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EnvelopeTotalsEntry {
    pub area: f64,
    pub ua: f64,
    pub glazing: f64,
    pub wall: f64,
    pub u: f64,
    pub window_share: f64,
}

/// The envelope's totals: building, by room and by facing (in first-seen order, as the JS object).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvelopeTotals {
    pub building: EnvelopeTotalsEntry,
    pub by_room: Vec<(String, EnvelopeTotalsEntry)>,
    pub by_facing: Vec<(String, EnvelopeTotalsEntry)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvelopeRows {
    pub rows: Vec<EnvelopeRow>,
    pub missing: usize,
    pub totals: EnvelopeTotals,
}

fn room_label(r: &LoadedRoom) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if !r.name.is_empty() {
        parts.push(&r.name);
    }
    if !r.long_name.is_empty() {
        parts.push(&r.long_name);
    }
    parts.join(" ")
}

/// `envelopeRows(rooms, { northDeg })`: one row per bounding piece of every heated room, read from `loads()`'s own
/// rows; pieces between two rooms (exposure adjacent) are left out.
pub fn envelope_rows(rooms: &[LoadedRoom], north_deg: f64) -> EnvelopeRows {
    let mut rows: Vec<EnvelopeRow> = Vec::new();
    for r in rooms {
        for p in &r.rows {
            if p.exposure == "adjacent" {
                continue;
            }
            let kind = kind_of(&p.cls, "");
            let tilt = p.n.map(|n| round(n[2].clamp(-1.0, 1.0).acos() * 180.0 / std::f64::consts::PI));
            let up = p.n.is_some_and(|n| n[2] > 0.7);
            let kk = if kind == "floor" && p.exposure == "ground" {
                "ground"
            } else if kind == "floor" && up {
                "roof"
            } else if kind == "floor" {
                "floor"
            } else {
                kind
            };
            let facing = facing_of(p.n.map(|n| [n[0], n[1]]), north_deg);
            rows.push(EnvelopeRow {
                room: room_label(r),
                room_id: r.id.clone(),
                storey: r.storey,
                id: p.id.clone(),
                name: p.name.clone(),
                kind: kk,
                exposure: p.exposure.clone(),
                gross: p.area + p.ded,
                net: p.area,
                facing,
                tilt,
                u: p.u,
                source: p.source,
                typed: p.source == "ifc",
                missing: p.source == "default",
                ua: p.ua,
            });
        }
    }
    let missing = rows.iter().filter(|x| x.missing).count();
    let totals = envelope_totals(&rows);
    EnvelopeRows { rows, missing, totals }
}

fn add_total(map: &mut Vec<(String, EnvelopeTotalsEntry)>, k: &str, x: &EnvelopeRow) {
    if !map.iter().any(|(key, _)| key == k) {
        map.push((k.to_string(), EnvelopeTotalsEntry::default()));
    }
    if let Some((_, t)) = map.iter_mut().find(|(key, _)| key == k) {
        t.area += x.net;
        t.ua += x.ua;
        if x.kind == "window" {
            t.glazing += x.net;
        } else if x.kind == "wall" {
            t.wall += x.net;
        }
    }
}

fn fin(mut t: EnvelopeTotalsEntry) -> EnvelopeTotalsEntry {
    t.u = if t.area > 0.0 { t.ua / t.area } else { 0.0 };
    t.window_share = if t.glazing + t.wall > 0.0 { t.glazing / (t.glazing + t.wall) } else { 0.0 };
    t
}

/// `envelopeTotals(rows)`: totals of envelope rows (all of them, or the ones a filter kept).
pub fn envelope_totals(rows: &[EnvelopeRow]) -> EnvelopeTotals {
    let mut by_room: Vec<(String, EnvelopeTotalsEntry)> = Vec::new();
    let mut by_facing: Vec<(String, EnvelopeTotalsEntry)> = Vec::new();
    let mut building = EnvelopeTotalsEntry::default();
    for x in rows {
        add_total(&mut by_room, &x.room_id, x);
        if !x.facing.is_empty() {
            add_total(&mut by_facing, x.facing, x);
        }
        building.area += x.net;
        building.ua += x.ua;
        if x.kind == "window" {
            building.glazing += x.net;
        } else if x.kind == "wall" {
            building.wall += x.net;
        }
    }
    EnvelopeTotals {
        building: fin(building),
        by_room: by_room.into_iter().map(|(k, t)| (k, fin(t))).collect(),
        by_facing: by_facing.into_iter().map(|(k, t)| (k, fin(t))).collect(),
    }
}

fn cell(v: &str) -> String {
    let first = v.chars().next();
    let mut s = if matches!(first, Some('=' | '+' | '-' | '@' | '\t' | '\r')) { format!("'{v}") } else { v.to_string() };
    if s.contains([',', '"', '\n', ';']) {
        s = format!("\"{}\"", s.replace('"', "\"\""));
    }
    s
}

/// `degreeDaysCsv(text)`'s number parse: a cell that is a signed number (with . or , decimal); NaN otherwise.
fn parse_num_cell(x: &str) -> Option<f64> {
    let ok = regex::Regex::new(r"^[+-]?\d+([.,]\d+)?$").ok()?;
    if !ok.is_match(x) {
        return None;
    }
    let v = str_num(&x.replacen(',', ".", 1));
    v.is_finite().then_some(v)
}

/// `degreeDaysCsv`'s row split on the chosen separator, quoting with `"`.
fn split_cells(line: &str, sep: char) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    for ch in line.chars() {
        if ch == '"' {
            q = !q;
        } else if ch == sep && !q {
            out.push(cur.trim().to_string());
            cur = String::new();
        } else {
            cur.push(ch);
        }
    }
    out.push(cur.trim().to_string());
    out
}

/// The degree-day total and row count (`degreeDaysCsv`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DegreeDays {
    pub total: f64,
    pub rows: usize,
}

/// `degreeDaysCsv(text)`: the sum of a CSV's degree-day column (the last numeric column), for a year.
pub fn degree_days_csv(text: &str) -> Result<DegreeDays, &'static str> {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = stripped.split(['\n', '\r']).filter(|l| !l.trim().is_empty()).collect();
    if lines.len() > 50_000 {
        return Err("energy.err.dd-big");
    }
    let sep = [',', ';', '\t']
        .into_iter()
        .map(|c| (c, lines.first().map_or(1, |l| l.split(c).count())))
        .max_by_key(|(_, n)| *n)
        .map(|(c, _)| c)
        .unwrap_or(',');
    let mut total = 0.0;
    let mut rows = 0usize;
    for l in &lines {
        let cells = split_cells(l, sep);
        let mut nums: Vec<f64> = Vec::new();
        for (i, c) in cells.iter().enumerate() {
            if i > 0
                && let Some(v) = parse_num_cell(c)
            {
                nums.push(v);
            }
        }
        if let Some(last) = nums.last() {
            total += last;
            rows += 1;
        }
    }
    if rows == 0 {
        return Err("energy.err.dd-none");
    }
    Ok(DegreeDays { total, rows })
}

/// The CSV cell rule (a formula-looking text gets a leading `'`), exposed for `elementsCsv`.
pub fn csv_cell(v: &str) -> String {
    cell(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> EnergyRoom {
        EnergyRoom {
            id: "r1".into(),
            name: "R1".into(),
            long_name: "Room 1".into(),
            storey: Some(1.0),
            floor_area: 20.0,
            volume: 54.0,
            parts: vec![
                EnergyPart {
                    id: "p1".into(),
                    cls: "IFCWALL".into(),
                    name: "W1".into(),
                    exposure: "outside".into(),
                    area: 30.0,
                    ded: 0.0,
                    n: Some([0.0, -1.0, 0.0]),
                },
                EnergyPart {
                    id: "p2".into(),
                    cls: "IFCSLAB".into(),
                    name: "F".into(),
                    exposure: "ground".into(),
                    area: 20.0,
                    ded: 0.0,
                    n: Some([0.0, 0.0, -1.0]),
                },
                EnergyPart {
                    id: "p3".into(),
                    cls: "IFCWALL".into(),
                    name: "W2".into(),
                    exposure: "adjacent".into(),
                    area: 10.0,
                    ded: 0.0,
                    n: Some([0.0, -1.0, 0.0]),
                },
                EnergyPart {
                    id: "p4".into(),
                    cls: "IFCWINDOW".into(),
                    name: "Wn".into(),
                    exposure: "outside".into(),
                    area: 6.0,
                    ded: 0.0,
                    n: Some([0.0, -1.0, 0.0]),
                },
            ],
        }
    }

    #[test]
    fn facing_kind_u_and_degree_days() {
        assert_eq!(facing_of(Some([0.0, 1.0]), 0.0), "N");
        assert_eq!(facing_of(Some([1.0, 0.0]), 0.0), "E");
        assert_eq!(facing_of(Some([0.0, -1.0]), 0.0), "S");
        assert_eq!(facing_of(Some([-1.0, 0.0]), 0.0), "W");
        assert_eq!(facing_of(Some([0.0, 0.0]), 0.0), "");
        assert_eq!(facing_of(None, 0.0), "");
        assert_eq!(facing_of(Some([0.0, 1.0]), 90.0), "E");
        assert_eq!(kind_of("IFCWALL", ""), "wall");
        assert_eq!(kind_of("IFCWINDOW", ""), "window");
        assert_eq!(kind_of("IFCDOOR", ""), "door");
        assert_eq!(kind_of("IFCSLAB", ""), "floor");
        assert_eq!(kind_of("IFCROOF", ""), "roof");
        assert_eq!(kind_of("IFCCOLUMN", ""), "wall");
        assert_eq!(kind_of("IFCXX", ""), "other");
        assert_eq!(u_from_r(Some(""), 1.0), Ok(None));
        assert_eq!(u_from_r(Some("2.5"), 1.0), Ok(Some(0.4)));
        assert_eq!(u_from_r(Some("0.01"), 1.0), Err("energy.err.r"));
        let u = u_from_r(Some("10"), R_IP).unwrap().unwrap();
        assert!((u - 0.5678263).abs() < 1e-6);
        let dd = degree_days_csv("month,dd\nJan,500\nFeb,400\n").unwrap();
        assert_eq!(dd, DegreeDays { total: 900.0, rows: 2 });
        let dd = degree_days_csv("a;b\n;100,5\n;200").unwrap();
        assert_eq!(dd, DegreeDays { total: 300.5, rows: 2 });
        assert_eq!(degree_days_csv("a\n"), Err("energy.err.dd-none"));
    }

    #[test]
    fn loads_and_envelope_as_the_js() {
        let rooms = vec![room()];
        let mut u_map: HashMap<String, UEntry> = HashMap::new();
        u_map.insert("p1".into(), UEntry { u: 0.3, source: "ifc" });
        u_map.insert("p4".into(), UEntry { u: 1.4, source: "ifc" });
        let solar = vec![SolarRoom { id: "r1".into(), peak: 1200.0, peak_at: Some(15.0) }];
        let res = loads(&rooms, &u_map, &LoadsInputs::default(), Some(&solar));
        let r = res.first().unwrap();
        assert!((r.h.out - 17.4).abs() < 1e-12);
        assert!((r.h.ground - 10.0).abs() < 1e-12);
        assert!((r.h.vent - 9.045).abs() < 1e-12);
        assert!((r.heat.fabric - 417.6).abs() < 1e-9);
        assert!((r.heat.ground - 110.0).abs() < 1e-12);
        assert!((r.heat.vent - 217.08).abs() < 1e-9);
        assert!((r.heat.total - 744.68).abs() < 1e-9);
        assert!((r.annual - 1489.36).abs() < 1e-9);
        assert_eq!((r.cool.people, r.cool.lights, r.cool.equip, r.cool.solar, r.cool.at), (150.0, 160.0, 200.0, 1200.0, Some(15.0)));
        assert!((r.cool.total - 1868.67).abs() < 1e-9);
        assert_eq!(r.rows.first().map(|x| (x.u, x.source, x.ua)), Some((0.3, "ifc", 9.0)));
        assert_eq!(r.rows.get(1).map(|x| (x.u, x.source, x.ua)), Some((0.5, "default", 10.0)));

        let env = envelope_rows(&res, 0.0);
        assert_eq!(env.rows.len(), 3);
        assert_eq!(env.missing, 1);
        let row = env.rows.first().unwrap();
        assert_eq!(
            (row.room.as_str(), row.kind, row.facing, row.tilt, row.typed, row.missing),
            ("R1 Room 1", "wall", "S", Some(90.0), true, false)
        );
        let g = env.rows.get(1).unwrap();
        assert_eq!((g.kind, g.facing, g.tilt), ("ground", "", Some(180.0)));
        let b = env.totals.building;
        assert!((b.area - 56.0).abs() < 1e-12);
        assert!((b.ua - 27.4).abs() < 1e-9);
        assert!((b.u - 27.4 / 56.0).abs() < 1e-12);
        assert!((b.window_share - 6.0 / 36.0).abs() < 1e-12);
        assert_eq!(env.totals.by_room.len(), 1);
        assert_eq!(env.totals.by_facing.len(), 1);
        assert_eq!(env.totals.by_facing.first().map(|(k, _)| k.as_str()), Some("S"));
        assert_eq!(csv_cell("=1+1"), "'=1+1");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
    }
}

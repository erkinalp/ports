//! Split, multi-split / VRF and fan-coil equipment: the line-set table, the capacity and tube choices and the line-set
//! routing (`app/mep/hvac.js`). No DOM. The equipment pack itself (the seven kinds and their ports, shapes and property
//! sets) is the model's equipment table's; this module is the pure half: which tube a capacity needs, the choices a
//! person picks a unit and its line sizes from, what role a kind plays in a line set, and the orthogonal path between two
//! ports.
//!
//! LINE SETS. A unit's refrigerant connections, a refnet's ends and the line set between them are sized from ONE table by
//! the cooling capacity the line carries (kW): `LINESET_DEFAULT`. **Those are typical example values for R410A / R32
//! equipment, not any maker's data**: a maker's installation manual decides (pipe lengths and height differences change
//! them too). A field set to `auto` takes the table; any field can be set to a tube size instead. The table can be
//! replaced for a model (`set_line_set_table`).

use std::sync::{OnceLock, RwLock};

use crate::js::round;
use crate::mep_pipes::{ACR, ACR_MM};

/// By the capacity a line carries (kW, cooling): up to `up_to`, liquid and gas tube (ACR, inch OD names).
/// (liquid, gas, up_to)
pub const LINESET_DEFAULT: [(&str, &str, f64); 9] = [
    ("1/4", "3/8", 2.8),
    ("1/4", "1/2", 5.6),
    ("3/8", "5/8", 16.0),
    ("3/8", "3/4", 22.4),
    ("3/8", "7/8", 33.0),
    ("1/2", "1-1/8", 47.0),
    ("5/8", "1-1/8", 71.0),
    ("3/4", "1-3/8", 104.0),
    ("3/4", "1-5/8", 180.0),
];

/// One row of the line-set table: up to a capacity, the liquid and gas tube (inch OD names).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LineSetRow {
    pub up_to: f64,
    pub liquid: String,
    pub gas: String,
}

/// A row as typed: the capacity and the two tube names as text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LineSetRaw {
    pub up_to: String,
    pub liquid: String,
    pub gas: String,
}

/// Why a table was refused: its language key and, for a row's fault, the 1-based row number.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LineSetError {
    pub key: &'static str,
    pub row: Option<usize>,
}

fn error(key: &'static str, row: Option<usize>) -> LineSetError {
    LineSetError { key, row }
}

/// The default table as rows.
pub fn default_line_set_table() -> Vec<LineSetRow> {
    LINESET_DEFAULT.iter().map(|(l, g, u)| LineSetRow { up_to: *u, liquid: (*l).to_string(), gas: (*g).to_string() }).collect()
}

fn table_lock() -> &'static RwLock<Vec<LineSetRow>> {
    static TABLE: OnceLock<RwLock<Vec<LineSetRow>>> = OnceLock::new();
    TABLE.get_or_init(|| RwLock::new(default_line_set_table()))
}

/// `lineSetTable()`: the table in force.
pub fn line_set_table() -> Vec<LineSetRow> {
    table_lock().read().map(|t| t.clone()).unwrap_or_default()
}

fn js_num(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) }
}

/// `cleanLineSetTable(rows)`: a table someone typed — rows with a capacity and two tube sizes, capacities rising, at most
/// 40 rows; → the cleaned rows (capacities to 2 decimals) or why it was refused.
pub fn clean_line_set_table(rows: &[LineSetRaw]) -> Result<Vec<LineSetRow>, LineSetError> {
    if rows.is_empty() || rows.len() > 40 {
        return Err(error("sx.su888.table.err.rows", None));
    }
    let mut out: Vec<LineSetRow> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let up_to = js_num(&r.up_to);
        if !(up_to > 0.0 && up_to <= 2000.0) {
            return Err(error("sx.su888.table.err.kw", Some(i + 1)));
        }
        if let Some(last) = out.last()
            && !(up_to > last.up_to)
        {
            return Err(error("sx.su888.table.err.order", Some(i + 1)));
        }
        let known = |name: &str| ACR.iter().any(|(k, ..)| *k == name);
        if !known(&r.liquid) || !known(&r.gas) {
            return Err(error("sx.su888.table.err.size", Some(i + 1)));
        }
        out.push(LineSetRow { up_to: round(up_to * 100.0) / 100.0, liquid: r.liquid.clone(), gas: r.gas.clone() });
    }
    Ok(out)
}

/// `setLineSetTable(rows)`: use this table from now on (None = the default); a bad table is refused with the clean-up's
/// key and leaves the table in force as it was.
pub fn set_line_set_table(rows: Option<&[LineSetRaw]>) -> Result<Vec<LineSetRow>, LineSetError> {
    match rows {
        None => {
            if let Ok(mut t) = table_lock().write() {
                *t = default_line_set_table();
            }
            Ok(line_set_table())
        }
        Some(r) => {
            let c = clean_line_set_table(r)?;
            if let Ok(mut t) = table_lock().write() {
                *t = c.clone();
            }
            Ok(c)
        }
    }
}

/// `lineSetFor(kw, rows)`: the row whose capacity the line at `kw` kW falls within (the last row beyond the table);
/// `rows` None = the table in force.
pub fn line_set_for(kw: f64, rows: Option<&[LineSetRow]>) -> LineSetRow {
    let table = rows.map(|r| r.to_vec()).unwrap_or_else(line_set_table);
    let k = kw;
    match table.iter().find(|x| k <= x.up_to + 1e-9) {
        Some(r) => r.clone(),
        None => table.last().cloned().unwrap_or_default(),
    }
}

/// Nominal cooling capacities offered (kW, as text: they are choice values and language keys `mep.eq.c.<kw>`).
pub const CAPACITIES: [&str; 18] = [
    "2.0", "2.5", "3.5", "5.0", "7.1", "10.0", "12.5", "14.0", "16.0", "22.4", "28.0", "33.5", "40.0", "45.0", "50.0", "56.0", "61.5",
    "68.0",
];

/// The capacities between lo and hi (kW inclusive), as the choice values.
pub fn caps_between(lo: f64, hi: f64) -> Vec<String> {
    CAPACITIES
        .iter()
        .filter(|c| {
            let v = c.parse::<f64>().unwrap_or(f64::NAN);
            v >= lo && v <= hi
        })
        .map(|c| (*c).to_string())
        .collect()
}

/// Tube sizes as choice values: the metric marks ('9.52'), since a key may not hold '/'; 'auto' = the table.
pub const OD_CHOICES: [&str; 10] = ["auto", "6.35", "9.52", "12.7", "15.88", "19.05", "22.22", "28.58", "34.92", "41.28"];

/// `odChoice(name)`: the metric mark of a tube's inch OD name (or None).
pub fn od_choice(name: &str) -> Option<String> {
    ACR_MM.iter().find(|(k, _)| *k == name).map(|(_, m)| (*m).to_string())
}

/// `tube(v, kw, line)`: a tube size field's value → the inch name: `auto` (or empty) takes the table's for that capacity
/// and line; a metric mark is looked up in the ACR table (None when it is neither).
pub fn tube(v: &str, kw: f64, line: &str) -> Option<String> {
    if v == "auto" || v.is_empty() {
        let r = line_set_for(kw, None);
        return Some(if line == "liquid" { r.liquid } else { r.gas });
    }
    crate::mep_pipes::acr_size_of_mm(v)
}

/// `roleOf(kind)`: what a kind is in a refrigerant line set — 'indoor', 'outdoor', 'refnet', 'water' (a fan coil) or none.
pub fn role_of(kind: &str) -> Option<&'static str> {
    match kind {
        "split-wall" | "split-cassette" | "split-ducted" => Some("indoor"),
        "split-outdoor" | "vrf-outdoor" => Some("outdoor"),
        "refnet" => Some("refnet"),
        "fancoil" => Some("water"),
        _ => None,
    }
}

// ---- line-set routing: the orthogonal path between two ports ----

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn len(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// mm: room for the elbows at both ends of a leg (ACR bends at one OD: 6–42 mm)
pub const MIN_LEG: f64 = 100.0;
/// mm straight out of each port before the first turn
pub const OUT: f64 = 150.0;

/// `tidy(pts)`: the same points and straight-through corners dropped.
fn tidy(pts: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for p in pts {
        if out.is_empty() || len(sub(*p, *out.last().unwrap_or(p))) > 0.5 {
            out.push(*p);
        }
    }
    let mut i = out.len() as i64 - 2;
    while i >= 1 {
        let iu = i as usize;
        let d1 = sub(out[iu], out[iu - 1]);
        let d2 = sub(out[iu + 1], out[iu]);
        if (dot(d1, d2) - len(d1) * len(d2)).abs() < 1e-6 * len(d1) * len(d2) {
            out.remove(iu);
        }
        i -= 1;
    }
    out
}

/// `sound(pts)`: a path that turns back on itself, has an inner leg too short for two elbows, or a leg that is not
/// along one axis is no good.
fn sound(pts: &[[f64; 3]]) -> bool {
    for i in 1..pts.len() {
        let d = sub(pts[i], pts[i - 1]);
        if i > 1 && i < pts.len() - 1 && len(d) < MIN_LEG {
            return false;
        }
        if i > 1 {
            let e = sub(pts[i - 1], pts[i - 2]);
            if dot(d, e) < -0.99 * len(d) * len(e) {
                return false;
            }
        }
        let axes = [d[0].abs() > 0.5, d[1].abs() > 0.5, d[2].abs() > 0.5].iter().filter(|b| **b).count();
        if axes > 1 {
            return false;
        }
    }
    pts.len() >= 2
}

fn round3(p: [f64; 3]) -> [f64; 3] {
    [round(p[0] * 1000.0) / 1000.0, round(p[1] * 1000.0) / 1000.0, round(p[2] * 1000.0) / 1000.0]
}

fn route_out(a: [f64; 3], ax_a: [f64; 3], b: [f64; 3], ax_b: [f64; 3], lift: f64, d_a: f64, d_b: f64) -> Option<Vec<[f64; 3]>> {
    let a1 = [a[0] + ax_a[0] * d_a, a[1] + ax_a[1] * d_a, a[2] + ax_a[2] * d_a];
    let b1 = [b[0] + ax_b[0] * d_b, b[1] + ax_b[1] * d_b, b[2] + ax_b[2] * d_b];
    for extra in [0.0, 300.0, 600.0] {
        let zc = crate::js::max(a1[2], b1[2]) + lift + extra;
        for x_first in [true, false] {
            let mid = if x_first { [b1[0], a1[1], zc] } else { [a1[0], b1[1], zc] };
            let pts = tidy(&[a, a1, [a1[0], a1[1], zc], mid, [b1[0], b1[1], zc], b1, b]);
            if sound(&pts) {
                return Some(pts.into_iter().map(round3).collect());
            }
        }
    }
    None
}

/// `routeBetween(a, axA, b, axB, lift)`: an orthogonal path from port a (facing axA) to port b (facing axB): out of each
/// port, up to a common height, across; never doubling back and with inner legs long enough for two elbows. Two ports
/// facing the same way both go out to the same line first.
pub fn route_between(a: [f64; 3], ax_a: [f64; 3], b: [f64; 3], ax_b: [f64; 3], lift: f64) -> Option<Vec<[f64; 3]>> {
    let mut outs: Vec<(f64, f64)> = vec![(OUT, OUT)];
    if let Some(k) = (0..3).find(|&i| ax_a[i].abs() > 0.9)
        && (ax_a[k] - ax_b[k]).abs() < 1e-6
    {
        let tgt = if ax_a[k] > 0.0 { crate::js::max(a[k], b[k]) + OUT } else { crate::js::min(a[k], b[k]) - OUT };
        outs.insert(0, ((tgt - a[k]).abs(), (tgt - b[k]).abs()));
    }
    for (d_a, d_b) in outs {
        if let Some(r) = route_out(a, ax_a, b, ax_b, lift, d_a, d_b) {
            return Some(r);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(up_to: &str, liquid: &str, gas: &str) -> LineSetRaw {
        LineSetRaw { up_to: up_to.to_string(), liquid: liquid.to_string(), gas: gas.to_string() }
    }

    #[test]
    fn hvac_line_sets_capacities_ods_and_route_between_as_the_js() {
        // the default table and its lookup by capacity
        assert_eq!(line_set_table().len(), 9);
        let r = line_set_for(2.8, None);
        assert_eq!((r.up_to, r.liquid.as_str(), r.gas.as_str()), (2.8, "1/4", "3/8"));
        let r = line_set_for(2.8001, None);
        assert_eq!((r.up_to, r.liquid.as_str(), r.gas.as_str()), (5.6, "1/4", "1/2"));
        let r = line_set_for(10.0, None);
        assert_eq!((r.up_to, r.liquid.as_str(), r.gas.as_str()), (16.0, "3/8", "5/8"));
        let r = line_set_for(16.0, None);
        assert_eq!(r.up_to, 16.0);
        let r = line_set_for(16.0000000005, None);
        assert_eq!(r.up_to, 16.0); // the 1e-9 slack
        let r = line_set_for(17.0, None);
        assert_eq!((r.up_to, r.liquid.as_str(), r.gas.as_str()), (22.4, "3/8", "3/4"));
        let r = line_set_for(180.0, None);
        assert_eq!((r.up_to, r.liquid.as_str(), r.gas.as_str()), (180.0, "3/4", "1-5/8"));
        let r = line_set_for(1000.0, None);
        assert_eq!(r.up_to, 180.0, "beyond the table the last row stands");
        let r = line_set_for(f64::NAN, None);
        assert_eq!(r.up_to, 180.0);
        // a table of one's own
        let custom = vec![
            LineSetRow { up_to: 5.0, liquid: "1/4".into(), gas: "3/8".into() },
            LineSetRow { up_to: 20.0, liquid: "3/8".into(), gas: "5/8".into() },
        ];
        let r = line_set_for(10.0, Some(&custom));
        assert_eq!((r.up_to, r.liquid.as_str(), r.gas.as_str()), (20.0, "3/8", "5/8"));

        // cleanLineSetTable: good rows, then every refusal with its row
        let ok = clean_line_set_table(&[raw("2.8", "1/4", "3/8"), raw("5.6", "1/4", "1/2")]).unwrap();
        assert_eq!(ok.len(), 2);
        assert_eq!(ok[0], LineSetRow { up_to: 2.8, liquid: "1/4".into(), gas: "3/8".into() });
        let rounded = clean_line_set_table(&[raw("2.805", "1/4", "3/8")]).unwrap();
        assert_eq!(rounded[0].up_to, 2.81, "capacities to 2 decimals");
        assert_eq!(clean_line_set_table(&[]).unwrap_err(), LineSetError { key: "sx.su888.table.err.rows", row: None });
        let many: Vec<LineSetRaw> = (0..41).map(|i| raw(&format!("{}", i + 1), "1/4", "3/8")).collect();
        assert_eq!(clean_line_set_table(&many).unwrap_err().key, "sx.su888.table.err.rows");
        assert_eq!(
            clean_line_set_table(&[raw("0", "1/4", "3/8")]).unwrap_err(),
            LineSetError { key: "sx.su888.table.err.kw", row: Some(1) }
        );
        assert_eq!(clean_line_set_table(&[raw("2001", "1/4", "3/8")]).unwrap_err().key, "sx.su888.table.err.kw");
        assert_eq!(clean_line_set_table(&[raw("abc", "1/4", "3/8")]).unwrap_err().key, "sx.su888.table.err.kw");
        assert_eq!(
            clean_line_set_table(&[raw("5", "1/4", "3/8"), raw("5", "1/4", "1/2")]).unwrap_err(),
            LineSetError { key: "sx.su888.table.err.order", row: Some(2) }
        );
        assert_eq!(clean_line_set_table(&[raw("5", "1/4", "3/8"), raw("3", "1/4", "1/2")]).unwrap_err().key, "sx.su888.table.err.order");
        assert_eq!(
            clean_line_set_table(&[raw("5", "1/4", "3/8"), raw("10", "1/3", "1/2")]).unwrap_err(),
            LineSetError { key: "sx.su888.table.err.size", row: Some(2) }
        );

        // setLineSetTable: a new table in force, a bad one refused leaving it as it was, null back to the default
        let set = set_line_set_table(Some(&[raw("5", "1/4", "3/8"), raw("20", "3/8", "5/8")])).unwrap();
        assert_eq!(set.len(), 2);
        assert_eq!(line_set_table().len(), 2);
        let r = line_set_for(10.0, None);
        assert_eq!((r.up_to, r.liquid.as_str(), r.gas.as_str()), (20.0, "3/8", "5/8"));
        let bad = set_line_set_table(Some(&[raw("5", "nope", "3/8")])).unwrap_err();
        assert_eq!((bad.key, bad.row), ("sx.su888.table.err.size", Some(1)));
        assert_eq!(line_set_table().len(), 2, "a refused table leaves the one in force");
        let back = set_line_set_table(None).unwrap();
        assert_eq!(back.len(), 9);
        assert_eq!(line_set_table()[0].up_to, 2.8);

        // capacities and tube choices
        assert_eq!(CAPACITIES.len(), 18);
        assert_eq!((CAPACITIES[0], CAPACITIES[17]), ("2.0", "68.0"));
        assert_eq!(caps_between(7.1, 14.0), vec!["7.1", "10.0", "12.5", "14.0"]);
        assert_eq!(caps_between(1.0, 3.0), vec!["2.0", "2.5"]);
        assert_eq!(OD_CHOICES, ["auto", "6.35", "9.52", "12.7", "15.88", "19.05", "22.22", "28.58", "34.92", "41.28"]);
        assert_eq!(od_choice("3/8"), Some("9.52".to_string()));
        assert_eq!(od_choice("1-5/8"), Some("41.28".to_string()));
        assert_eq!(od_choice("9.52"), None);
        // a tube field: auto (or empty) takes the table's for the capacity and line; a metric mark is the ACR lookup
        assert_eq!(tube("auto", 10.0, "liquid"), Some("3/8".to_string()));
        assert_eq!(tube("", 10.0, "gas"), Some("5/8".to_string()));
        assert_eq!(tube("auto", 3.0, "gas"), Some("1/2".to_string()));
        assert_eq!(tube("28.58", 3.0, "gas"), Some("1-1/8".to_string()));
        assert_eq!(tube("bogus", 3.0, "gas"), None);

        // roleOf
        assert_eq!(role_of("split-wall"), Some("indoor"));
        assert_eq!(role_of("split-cassette"), Some("indoor"));
        assert_eq!(role_of("split-ducted"), Some("indoor"));
        assert_eq!(role_of("split-outdoor"), Some("outdoor"));
        assert_eq!(role_of("vrf-outdoor"), Some("outdoor"));
        assert_eq!(role_of("refnet"), Some("refnet"));
        assert_eq!(role_of("fancoil"), Some("water"));
        assert_eq!(role_of("ahu"), None);

        // routeBetween: two ports facing each other on one line meet straight
        let p = route_between([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 0.0).unwrap();
        assert_eq!(p, vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
        // a +x port to a +y port: out, up, across, out, into the second port
        let p = route_between([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2000.0, 1000.0, 500.0], [0.0, 1.0, 0.0], 0.0).unwrap();
        assert_eq!(
            p,
            vec![
                [0.0, 0.0, 0.0],
                [150.0, 0.0, 0.0],
                [150.0, 0.0, 500.0],
                [150.0, 1150.0, 500.0],
                [2000.0, 1150.0, 500.0],
                [2000.0, 1000.0, 500.0],
            ]
        );
        // two ports facing the same way both go out to the same line first
        let p = route_between([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1000.0, 0.0, 100.0], [0.0, 0.0, 1.0], 0.0).unwrap();
        assert_eq!(p, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 250.0], [1000.0, 0.0, 250.0], [1000.0, 0.0, 100.0]]);
    }
}

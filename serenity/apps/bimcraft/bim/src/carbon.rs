//! carbon.js — the embodied-carbon engine (0.8 EG.14; the JavaScript 0.14.0 `app/carbon.js`). Model-free: takes plain
//! items (carbon-calc.js reads them from the open model; takeoff lines through `itemsFromLines`) and a factor table
//! (`carbon_factors`), and adds kgCO2e by life-cycle module (A1–A3 always; A4/A5 only when asked AND the row has a
//! figure), by material, class and storey. Early-design estimate from the factors loaded, not an assessment.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::{BTreeMap, BTreeSet};

use crate::carbon_factors::{Row, cell, guard, match_row};
use crate::js::{num_str, round};

/// The English source of the messages (the panel passes its translated catalogue; tests read these).
pub const MESSAGES_UNMATCHED_ONE: &str = "{n} part has no factor, so it is not in the total. Add a row whose keywords match the material name, or set the factor on the element.";
pub const MESSAGES_UNMATCHED_MANY: &str = "{n} parts have no factor, so they are not in the total. Add a row whose keywords match the material name, or set the factor on the element.";
pub const MESSAGES_FIX_FACTOR: &str = "Add a factor row for it in the table";
pub const MESSAGES_NOQTY_ONE: &str = "{n} part has a factor but no {need} to multiply it by, so it is left out.";
pub const MESSAGES_NOQTY_MANY: &str = "{n} parts have a factor but no {need} to multiply it by, so they are left out.";
pub const MESSAGES_UNCHECKED: &str = "{n} of {of} lines use factors nobody has marked checked (the shipped starter values are generic and unverified). Load the figures of your own source before relying on this total.";
pub const MESSAGES_GAP: &str = "{n} lines have no {module} figure in their factor row, so that module counts as zero for them.";

/// `itemsFromLines(lines)` — units m3 m2 m kg t each and cy sf lf ft cf converted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TakeoffLine {
    pub name: String,
    pub qty: Option<f64>,
    pub unit: String,
    pub cls: String,
    pub material: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub material: String,
    pub volume: Option<f64>,
    pub area: Option<f64>,
    pub length: Option<f64>,
    pub count: Option<f64>,
    pub mass: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub guid: String,
    pub cls: String,
    pub name: String,
    pub storey: String,
    pub parts: Vec<Part>,
    pub factor_id: Option<String>,
    pub qsource: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkippedLine {
    pub index: usize,
    pub name: String,
    pub unit: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemsFromLines {
    pub items: Vec<Item>,
    pub skipped: Vec<SkippedLine>,
}

fn conv(unit: &str) -> Option<(u8, f64)> {
    Some(match unit.trim().to_lowercase().as_str() {
        "m3" | "m³" => (0, 1.0),
        "cy" => (0, 0.764554858),
        "cf" => (0, 0.0283168466),
        "m2" | "m²" => (1, 1.0),
        "sf" | "sqft" => (1, 0.09290304),
        "m" => (2, 1.0),
        "lf" | "ft" => (2, 0.3048),
        "kg" => (3, 1.0),
        "t" => (3, 1000.0),
        "each" | "ea" | "count" | "item" => (4, 1.0),
        _ => return None,
    })
}

/// `itemsFromLines(lines)`: one part per takeoff line; a bad unit/qty/name is skipped with its index.
pub fn items_from_lines(lines: &[TakeoffLine]) -> ItemsFromLines {
    let mut out = ItemsFromLines::default();
    for (i, l) in lines.iter().enumerate() {
        let c = conv(&l.unit);
        let q = l.qty.unwrap_or(f64::NAN);
        if c.is_none() || !(q >= 0.0) || l.name.trim().is_empty() {
            out.skipped.push(SkippedLine { index: i, name: l.name.clone(), unit: l.unit.clone() });
            continue;
        }
        let (field, factor) = match c {
            Some(c) => c,
            None => continue,
        };
        let mut part = Part { material: if l.material.is_empty() { l.name.clone() } else { l.material.clone() }, ..Part::default() };
        let v = q * factor;
        match field {
            0 => part.volume = Some(v),
            1 => part.area = Some(v),
            2 => part.length = Some(v),
            3 => part.mass = Some(v),
            _ => part.count = Some(v),
        }
        out.items.push(Item {
            guid: format!("line:{i}"),
            cls: l.cls.clone(),
            name: l.name.clone(),
            storey: String::new(),
            parts: vec![part],
            factor_id: None,
            qsource: "takeoff".into(),
        });
    }
    out
}

fn finite(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

fn amount_of(row: &Row, part: &Part) -> (f64, f64, &'static str) {
    match row.basis.as_str() {
        "kg" => {
            let m = match finite(part.mass) {
                Some(m) => m,
                None => match (finite(part.volume), row.density) {
                    (Some(v), Some(d)) => v * d,
                    _ => f64::NAN,
                },
            };
            (m, m, "volume")
        }
        "m3" => {
            let amount = finite(part.volume).unwrap_or(f64::NAN);
            let mass = if amount.is_finite() && row.density.is_some() { amount * row.density.unwrap_or(0.0) } else { f64::NAN };
            (amount, mass, "volume")
        }
        "m2" => (finite(part.area).unwrap_or(f64::NAN), f64::NAN, "area"),
        "m" => (finite(part.length).unwrap_or(f64::NAN), f64::NAN, "length"),
        _ => (finite(part.count).unwrap_or(1.0), f64::NAN, "count"),
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unmatched {
    pub guid: String,
    pub name: String,
    pub cls: String,
    pub material: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Missing {
    pub guid: String,
    pub name: String,
    pub factor: String,
    pub need: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarbonLine {
    pub guid: String,
    pub name: String,
    pub cls: String,
    pub storey: String,
    pub material: String,
    pub factor: String,
    pub basis: String,
    pub amount: f64,
    pub mass: f64,
    pub a1a3: f64,
    pub a4: f64,
    pub a5: f64,
    pub total: f64,
    pub checked: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Totals {
    pub a1a3: f64,
    pub a4: f64,
    pub a5: f64,
    pub total: f64,
    pub mass: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    pub key: String,
    pub total: f64,
    pub mass: f64,
    pub n: usize,
    pub pct: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gaps {
    pub a4: usize,
    pub a5: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarbonResult {
    pub rows: Vec<CarbonLine>,
    pub by_material: Vec<Group>,
    pub by_class: Vec<Group>,
    pub by_storey: Vec<Group>,
    pub totals: Totals,
    pub per_m2: Option<f64>,
    pub unmatched: Vec<Unmatched>,
    pub missing: Vec<Missing>,
    pub gaps: Gaps,
    pub unchecked: usize,
    pub modules: Vec<&'static str>,
    pub factors_used: Vec<String>,
}

fn groups(rows: &[CarbonLine], key: fn(&CarbonLine) -> String, total: f64) -> Vec<Group> {
    let mut order: Vec<String> = Vec::new();
    let mut m: BTreeMap<String, Group> = BTreeMap::new();
    for r in rows {
        let k = key(r);
        let k = if k.is_empty() { "—".to_string() } else { k };
        let g = m.entry(k.clone()).or_insert_with(|| {
            order.push(k.clone());
            Group { key: k, total: 0.0, mass: 0.0, n: 0, pct: 0.0 }
        });
        g.total += r.total;
        g.mass += r.mass;
        g.n += 1;
    }
    let mut list: Vec<Group> = order.iter().filter_map(|k| m.get(k).cloned()).collect();
    list.sort_by(|a, b| b.total.partial_cmp(&a.total).unwrap_or(std::cmp::Ordering::Equal));
    for g in &mut list {
        g.pct = if total > 0.0 { g.total / total * 100.0 } else { 0.0 };
    }
    list
}

/// `calcCarbon(items, rows, { modules, floorArea })`
pub fn calc_carbon(items: &[Item], rows: &[Row], modules: &[&str], floor_area: f64) -> CarbonResult {
    let mods: Vec<&'static str> = ["a1a3", "a4", "a5"].iter().copied().filter(|m| *m == "a1a3" || modules.contains(m)).collect();
    let by_id: BTreeMap<&str, &Row> = rows.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut out: Vec<CarbonLine> = Vec::new();
    let mut unmatched: Vec<Unmatched> = Vec::new();
    let mut missing: Vec<Missing> = Vec::new();
    let mut gaps = Gaps::default();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut used_order: Vec<String> = Vec::new();
    for it in items {
        for part in &it.parts {
            let row = it
                .factor_id
                .as_deref()
                .and_then(|id| by_id.get(id).copied())
                .or_else(|| match_row(rows, &part.material, &it.name, &it.cls));
            let Some(row) = row else {
                unmatched.push(Unmatched {
                    guid: it.guid.clone(),
                    name: it.name.clone(),
                    cls: it.cls.clone(),
                    material: part.material.clone(),
                });
                continue;
            };
            let (amount, mass, need) = amount_of(row, part);
            if !amount.is_finite() || amount < 0.0 {
                missing.push(Missing { guid: it.guid.clone(), name: it.name.clone(), factor: row.id.clone(), need: need.to_string() });
                continue;
            }
            let mut a1 = 0.0;
            let mut a4 = 0.0;
            let mut a5 = 0.0;
            let mut total = 0.0;
            for m in &mods {
                match *m {
                    "a1a3" => {
                        a1 = amount * row.a1a3;
                        total += a1;
                    }
                    "a4" => {
                        if let Some(v) = row.a4.filter(|x| x.is_finite()) {
                            a4 = amount * v;
                            total += a4;
                        } else {
                            gaps.a4 += 1;
                        }
                    }
                    _ => {
                        if let Some(v) = row.a5.filter(|x| x.is_finite()) {
                            a5 = amount * v;
                            total += a5;
                        } else {
                            gaps.a5 += 1;
                        }
                    }
                }
            }
            if used.insert(row.id.clone()) {
                used_order.push(row.id.clone());
            }
            out.push(CarbonLine {
                guid: it.guid.clone(),
                name: it.name.clone(),
                cls: it.cls.clone(),
                storey: it.storey.clone(),
                material: part.material.clone(),
                factor: row.id.clone(),
                basis: row.basis.clone(),
                amount,
                mass: if mass.is_finite() { mass } else { 0.0 },
                a1a3: a1,
                a4,
                a5,
                total,
                checked: row.checked,
            });
        }
    }
    let mut totals = Totals::default();
    for r in &out {
        totals.a1a3 += r.a1a3;
        totals.a4 += r.a4;
        totals.a5 += r.a5;
        totals.total += r.total;
        totals.mass += r.mass;
    }
    let by_material = groups(&out, |r| r.factor.clone(), totals.total);
    let by_class = groups(&out, |r| r.cls.clone(), totals.total);
    let by_storey = groups(&out, |r| r.storey.clone(), totals.total);
    let unchecked = out.iter().filter(|r| !r.checked).count();
    CarbonResult {
        rows: out,
        by_material,
        by_class,
        by_storey,
        totals,
        per_m2: if floor_area > 0.0 { Some(totals.total / floor_area) } else { None },
        unmatched,
        missing,
        gaps,
        unchecked,
        modules: mods,
        factors_used: used_order,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AboutElement {
    pub kind: &'static str,
    pub id: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fix {
    pub id: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Problem {
    pub code: String,
    pub severity: &'static str,
    pub part: String,
    pub msg_key: String,
    pub vars: BTreeMap<String, String>,
    pub text: String,
    pub about: Vec<AboutElement>,
    pub source: &'static str,
    pub fixes: Vec<Fix>,
}

fn about_of(guid: &str, name: &str) -> Option<AboutElement> {
    if guid.starts_with("line:") {
        return None;
    }
    Some(AboutElement { kind: "element", id: guid.to_string(), label: if name.is_empty() { None } else { Some(name.to_string()) } })
}

/// `carbonProblems(res)`: unmatched, missing quantity, unchecked starter figures and the module gaps.
pub fn carbon_problems(res: &CarbonResult) -> Vec<Problem> {
    let mut out: Vec<Problem> = Vec::new();
    let base = |code: &str, severity: &'static str, part: &str, vars: BTreeMap<String, String>, text: String| Problem {
        code: code.to_string(),
        severity,
        part: part.to_string(),
        msg_key: format!("carbon.{code}"),
        vars,
        text,
        about: Vec::new(),
        source: "bimcraft.carbon",
        fixes: Vec::new(),
    };
    if !res.unmatched.is_empty() {
        let n = res.unmatched.len();
        let text = if n > 1 {
            MESSAGES_UNMATCHED_MANY.replace("{n}", &n.to_string())
        } else {
            MESSAGES_UNMATCHED_ONE.replace("{n}", &n.to_string())
        };
        let mut p = base("unmatched", "warning", "unmatched", BTreeMap::from([("n".to_string(), n.to_string())]), text);
        p.about = res.unmatched.iter().take(50).filter_map(|u| about_of(&u.guid, &u.name)).collect();
        p.fixes.push(Fix { id: "factor", text: MESSAGES_FIX_FACTOR.to_string() });
        out.push(p);
    }
    if !res.missing.is_empty() {
        let n = res.missing.len();
        let need = res.missing.first().map(|m| m.need.as_str()).unwrap_or("");
        let text = if n > 1 {
            MESSAGES_NOQTY_MANY.replace("{n}", &n.to_string()).replace("{need}", need)
        } else {
            MESSAGES_NOQTY_ONE.replace("{n}", &n.to_string()).replace("{need}", need)
        };
        let mut p = base("noqty", "warning", "noqty", BTreeMap::from([("n".to_string(), n.to_string())]), text);
        p.about = res.missing.iter().take(50).filter_map(|m| about_of(&m.guid, &m.name)).collect();
        out.push(p);
    }
    if res.unchecked > 0 && !res.rows.is_empty() {
        let of = res.rows.len();
        let text = MESSAGES_UNCHECKED.replace("{n}", &res.unchecked.to_string()).replace("{of}", &of.to_string());
        out.push(base(
            "unchecked",
            "note",
            "unchecked",
            BTreeMap::from([("n".to_string(), res.unchecked.to_string()), ("of".to_string(), of.to_string())]),
            text,
        ));
    }
    for (m, count) in [("a4", res.gaps.a4), ("a5", res.gaps.a5)] {
        if res.modules.contains(&m) && count > 0 {
            let text = MESSAGES_GAP.replace("{n}", &count.to_string()).replace("{module}", &m.to_uppercase());
            out.push(base(&format!("gap.{m}"), "note", &format!("gap.{m}"), BTreeMap::from([("n".to_string(), count.to_string())]), text));
        }
    }
    out
}

fn f3(x: f64) -> f64 {
    if x.is_finite() { round(x * 1000.0) / 1000.0 } else { x }
}

fn num_f3(x: f64) -> String {
    let v = f3(x);
    if v.is_finite() { num_str(v) } else { String::new() }
}

/// `carbonCsv(res)` — CSV text of the rows plus a total line; formula-looking text cells are guarded.
pub fn carbon_csv(res: &CarbonResult) -> String {
    let mut lines: Vec<String> = vec![
        "guid,name,class,storey,material,factor,basis,amount,mass_kg,a1a3_kgco2e,a4_kgco2e,a5_kgco2e,total_kgco2e,checked".to_string(),
    ];
    for r in &res.rows {
        let cells = [
            cell(&guard(&r.guid)),
            cell(&r.name),
            cell(&r.cls),
            cell(&r.storey),
            cell(&r.material),
            cell(&r.factor),
            r.basis.clone(),
            num_f3(r.amount),
            num_f3(r.mass),
            num_f3(r.a1a3),
            num_f3(r.a4),
            num_f3(r.a5),
            num_f3(r.total),
            if r.checked { "true".to_string() } else { "false".to_string() },
        ];
        lines.push(cells.join(","));
    }
    lines.push(
        [
            "total".to_string(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            num_f3(res.totals.mass),
            num_f3(res.totals.a1a3),
            num_f3(res.totals.a4),
            num_f3(res.totals.a5),
            num_f3(res.totals.total),
            String::new(),
        ]
        .join(","),
    );
    format!("{}\r\n", lines.join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::carbon_factors::merge_table;

    fn item(material: &str) -> Item {
        Item {
            guid: "g1".into(),
            cls: "IFCSLAB".into(),
            name: "Slab".into(),
            storey: "Level 1".into(),
            parts: vec![Part { material: material.into(), volume: Some(10.0), ..Part::default() }],
            factor_id: None,
            qsource: String::new(),
        }
    }

    #[test]
    fn carbon_engine_hand_worked_cases() {
        let rows = merge_table(&[]);
        let r = calc_carbon(&[item("Concrete")], &rows, &["a1a3"], 0.0);
        assert!((r.totals.mass - 24000.0).abs() <= 1e-9);
        assert!((r.totals.total - 2880.0).abs() <= 1e-9);
        assert!((r.totals.a1a3 - 2880.0).abs() <= 1e-9);
        let m3 = vec![Row {
            id: "c".into(),
            match_: vec!["concrete".into()],
            classes: vec![],
            basis: "m3".into(),
            density: Some(2400.0),
            a1a3: 288.0,
            a4: Some(5.0),
            a5: None,
            source: "yours".into(),
            checked: true,
            note: String::new(),
            origin: None,
        }];
        let r = calc_carbon(&[item("Concrete")], &m3, &["a1a3", "a4", "a5"], 40.0);
        assert!((r.totals.total - 2930.0).abs() <= 1e-9);
        assert!((r.totals.a4 - 50.0).abs() <= 1e-9);
        assert_eq!((r.gaps.a5, r.gaps.a4), (1, 0));
        assert!((r.per_m2.unwrap() - 73.25).abs() <= 1e-9);
        assert_eq!(r.unchecked, 0);
        let r = calc_carbon(&[item("Concrete")], &m3, &["a1a3"], 0.0);
        assert!((r.totals.total - 2880.0).abs() <= 1e-9);
        assert_eq!(r.totals.a4, 0.0);
        assert_eq!(r.modules, vec!["a1a3"]);
        let mut it = item("unobtainium");
        it.factor_id = None;
        let r = calc_carbon(&[it], &rows, &["a1a3"], 0.0);
        assert_eq!(r.unmatched.len(), 1);
        assert_eq!(r.totals.total, 0.0);
        let mut it = item("Concrete");
        it.parts[0].volume = None;
        let r = calc_carbon(&[it], &rows, &["a1a3"], 0.0);
        assert_eq!(r.missing.len(), 1);
        assert_eq!(r.missing[0].need, "volume");
        let mut it = item("Concrete");
        it.factor_id = Some("concrete".into());
        let r = calc_carbon(&[it], &rows, &["a1a3", "a4", "a5"], 0.0);
        assert_eq!(r.gaps.a4, 1);
        assert_eq!(r.gaps.a5, 1);
        let probs = carbon_problems(&r);
        assert_eq!(probs.iter().map(|p| p.code.as_str()).collect::<Vec<_>>(), vec!["unchecked", "gap.a4", "gap.a5"]);
        assert!(probs[0].text.contains("of 1 lines"));
        let csv = carbon_csv(&r);
        assert!(csv.starts_with(
            "guid,name,class,storey,material,factor,basis,amount,mass_kg,a1a3_kgco2e,a4_kgco2e,a5_kgco2e,total_kgco2e,checked\r\n"
        ));
        assert!(!csv.contains("=HYPERLINK"));
        assert!(csv.trim_end().ends_with("24000,2880,0,0,2880,"));
        assert_eq!(r.by_material.len(), 1);
        assert!((r.by_material[0].pct - 100.0).abs() <= 1e-9);
        let lines = vec![
            TakeoffLine { name: "Wall".into(), qty: Some(10.0), unit: "m3".into(), cls: "IFCWALL".into(), material: String::new() },
            TakeoffLine { name: "Beam".into(), qty: Some(2.0), unit: "t".into(), cls: "IFCBEAM".into(), material: "steel".into() },
            TakeoffLine { name: "Bad".into(), qty: Some(1.0), unit: "bogus".into(), cls: String::new(), material: String::new() },
        ];
        let fl = items_from_lines(&lines);
        assert_eq!(fl.items.len(), 2);
        assert_eq!(fl.skipped.len(), 1);
        assert_eq!(fl.skipped[0].index, 2);
        assert_eq!(fl.items[0].parts[0].material, "Wall");
        assert_eq!(fl.items[0].parts[0].volume, Some(10.0));
        assert_eq!(fl.items[1].parts[0].mass, Some(2000.0));
        assert_eq!(fl.items[1].guid, "line:1");
    }
}

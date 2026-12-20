//! The units the Calculations pane shows and reads in an inch project (`app/mep-calc-units.js`). No DOM, no imports:
//! the engines (`mep_flow`, `mep_problems`) stay SI; only what is shown and what is typed passes through here. `imperial`
//! is `!isMetric(units)`, as the UI decides it.
//!
//! ```text
//! kind          SI (inside)   inch project
//! airflow       L/s           cfm
//! waterflow     L/s           gpm (US gallon, 3.785411784 L)
//! airspeed      m/s           ft/min
//! waterspeed    m/s           ft/s
//! friction      Pa/m          in. w.g. per 100 ft
//! airpressure   Pa            in. w.g.
//! pressure      kPa           psi
//! size          mm            in
//! heatinput     kW            Btu/h
//! gaspressure   kPa           in. w.c.
//! heatvalue     MJ/m³         Btu/ft³
//! gasflow       m³/h          cfh
//! ```
//!
//! `show(kind, si, imperial)` → a rounded text for a result column ('—' when there is no number); `field` → the number a
//! typed box holds (up to 8 digits as typed, a converted default to 4); `read(kind, text, imperial)` → SI from what was
//! typed (NaN when it is not a number), never rounded; `mark(kind, imperial)` → the unit's mark; `duct_size_text(sec,
//! imperial)` → a duct's size mark (inches '14×10' / 'Ø12', else the section's own label).

const INCH: f64 = 25.4;
const FT: f64 = 0.3048;
const GAL: f64 = 3.785411784;
const INWG: f64 = 249.0889;
/// L/s in one cubic foot a minute
const CFM: f64 = FT * FT * FT * 1000.0 / 60.0;

/// One kind's row: [SI in one inch-project unit, metric mark, inch mark, metric decimals, inch decimals].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KindRow {
    pub per: f64,
    pub metric: &'static str,
    pub inch: &'static str,
    pub dm: u32,
    pub di: u32,
}

/// `KINDS[kind]`: the kind's conversion row, None for an unknown kind.
pub fn kind_row(kind: &str) -> Option<KindRow> {
    let r = |per, metric, inch, dm, di| Some(KindRow { per, metric, inch, dm, di });
    match kind {
        "airflow" => r(CFM, "L/s", "cfm", 1, 0),
        "waterflow" => r(GAL / 60.0, "L/s", "gpm", 2, 1),
        "airspeed" => r(FT / 60.0, "m/s", "ft/min", 2, 0),
        "waterspeed" => r(FT, "m/s", "ft/s", 2, 2),
        "friction" => r(INWG / (100.0 * FT), "Pa/m", "in. w.g./100 ft", 2, 3),
        "airpressure" => r(INWG, "Pa", "in. w.g.", 1, 2),
        "pressure" => r(6.894757293168361, "kPa", "psi", 1, 1),
        "size" => r(INCH, "mm", "in", 0, 1),
        "heatinput" => r(0.00029307107, "kW", "Btu/h", 1, 0),
        "gaspressure" => r(0.249088908333, "kPa", "in. w.c.", 3, 2),
        "heatvalue" => r(0.037258943, "MJ/m³", "Btu/ft³", 1, 0),
        "gasflow" => r(0.0283168466, "m³/h", "cfh", 2, 0),
        _ => None,
    }
}

/// `Math.round(x)`: the nearest integer, ties toward +∞ (NaN stays NaN).
fn round_js(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

fn num_str(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.fract() == 0.0 && x.abs() < 9e15 {
        return format!("{:.0}", x);
    }
    format!("{}", x)
}

fn js_num(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// `Number(v.toPrecision(p))`.
fn to_precision(v: f64, p: usize) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    format!("{:.*e}", p - 1, v).parse::<f64>().unwrap_or(v)
}

/// `value(kind, si, imperial)`: the number in the project's units.
pub fn value(kind: &str, si: f64, imperial: bool) -> f64 {
    match kind_row(kind) {
        Some(k) if imperial => si / k.per,
        _ => si,
    }
}

/// `mark(kind, imperial)`: the unit's mark.
pub fn mark(kind: &str, imperial: bool) -> &'static str {
    match kind_row(kind) {
        Some(k) => {
            if imperial {
                k.inch
            } else {
                k.metric
            }
        }
        None => "",
    }
}

/// `show(kind, si, imperial)`: a rounded text for a result column, '—' when there is no number.
pub fn show(kind: &str, si: f64, imperial: bool) -> String {
    if !si.is_finite() {
        return "—".into();
    }
    let Some(k) = kind_row(kind) else { return "—".into() };
    let p = 10f64.powi(if imperial { k.di as i32 } else { k.dm as i32 });
    num_str(round_js(value(kind, si, imperial) * p) / p)
}

/// `field(kind, si, imperial)`: the number a typed box holds — what was typed comes back as typed, a converted default
/// to 4 digits.
pub fn field(kind: &str, si: f64, imperial: bool) -> String {
    if !si.is_finite() {
        return String::new();
    }
    let Some(_k) = kind_row(kind) else { return String::new() };
    let v = value(kind, si, imperial);
    let exact = to_precision(v, 12);
    // up to 8 digits is something a person typed; a longer one is a converted default, shown to 4
    let s = num_str(exact.abs());
    let s = s.split('e').next().unwrap_or("").to_string();
    let digits: String = s.chars().filter(|c| *c != '.').collect();
    let digits = digits.trim_start_matches('0');
    if digits.len() > 8 { num_str(to_precision(v, 4)) } else { num_str(exact) }
}

/// `read(kind, text, imperial)`: SI from what was typed (NaN when it is not a number); never rounded.
pub fn read(kind: &str, text: &str, imperial: bool) -> f64 {
    // 1,500 is fifteen hundred
    let t = text.trim();
    let chars: Vec<char> = t.chars().collect();
    let mut s = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == ',' {
            let d = chars.get(i + 1..i + 4).map(|w| w.iter().all(|c| c.is_ascii_digit())).unwrap_or(false);
            let nxt = chars.get(i + 4).map(|c| !c.is_ascii_digit()).unwrap_or(true);
            if d && nxt {
                i += 1;
                continue;
            }
        }
        s.push(c);
        i += 1;
    }
    let n = if s.is_empty() { f64::NAN } else { js_num(&s) };
    if !n.is_finite() {
        return f64::NAN;
    }
    let per = kind_row(kind).map(|k| k.per).unwrap_or(1.0);
    if imperial { n * per } else { n }
}

/// `ductSizeText(sec, imperial)`: a duct's size mark — inches to the tenth (a whole number when it is within 0.05 of
/// one), else the section's own label (mm).
pub fn duct_size_text(sec: Option<&crate::mep_model::Section>, imperial: bool) -> String {
    let Some(sec) = sec else { return String::new() };
    if !imperial {
        return sec.label.clone();
    }
    let i = |mm: f64| -> String {
        let v = mm / INCH;
        let r = round_js(v);
        if (v - r).abs() < 0.05 { num_str(r) } else { num_str(round_js(v * 10.0) / 10.0) }
    };
    if sec.shape == "round" {
        format!("Ø{}{}", i(sec.w), if sec.flex { " flex" } else { "" })
    } else {
        format!("{}×{}", i(sec.w), i(sec.h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    #[test]
    fn calc_units_value_show_field_read_and_duct_size_as_the_js() {
        // value: SI inside, divided by the kind's inch-unit size in an inch project
        close(value("pressure", 100.0, false), 100.0);
        close(value("pressure", 100.0, true), 100.0 / 6.894757293168361);
        close(value("size", 25.4, true), 1.0);
        close(value("gasflow", 1.0, false), 1.0);
        // mark
        assert_eq!(mark("pressure", false), "kPa");
        assert_eq!(mark("pressure", true), "psi");
        assert_eq!(mark("waterflow", false), "L/s");
        assert_eq!(mark("waterflow", true), "gpm");
        assert_eq!(mark("friction", true), "in. w.g./100 ft");
        assert_eq!(mark("heatvalue", true), "Btu/ft³");
        // show: rounded text to the kind's decimals, '—' without a number
        assert_eq!(show("pressure", 100.0, true), "14.5");
        assert_eq!(show("pressure", 100.0, false), "100");
        assert_eq!(show("waterflow", 10.0, true), "158.5"); // 10 L/s in gpm
        assert_eq!(show("waterspeed", 1.0, true), "3.28");
        assert_eq!(show("size", 25.4, true), "1");
        assert_eq!(show("size", 25.4, false), "25");
        assert_eq!(show("airflow", 100.0, false), "100");
        assert_eq!(show("airpressure", INWG, true), "1");
        assert_eq!(show("friction", 0.1 * INWG / (100.0 * FT), true), "0.1");
        assert_eq!(show("pressure", f64::NAN, true), "—");
        assert_eq!(show("pressure", f64::INFINITY, false), "—");
        // field: typed numbers as typed, a converted default to 4 digits
        assert_eq!(field("pressure", 100.0, true), "14.5");
        assert_eq!(field("size", 25.4, true), "1");
        assert_eq!(field("pressure", 100.0, false), "100");
        assert_eq!(field("waterspeed", 2.4, true), "7.874");
        assert_eq!(field("pressure", f64::NAN, true), "");
        // read: SI from typed text, commas dropped before three digits, NaN when not a number
        close(read("size", "1,500", true), 1500.0 * 25.4);
        close(read("pressure", "14.5", true), 14.5 * 6.894757293168361);
        close(read("size", " 3 ", false), 3.0);
        assert!(read("size", "", false).is_nan());
        assert!(read("size", "abc", false).is_nan());
        assert!(read("size", "3,5", false).is_nan());

        // ductSizeText: the section's own label in mm, inches in an inch project
        use crate::draw::editor::Editor;
        use crate::draw::writer::W;
        use crate::mep_model::{read_runs, section_of};
        use crate::mep_write::{WriteCtx, place_run_in};
        use serde_json::json;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "duct", "system": "supply", "shape": "rect", "w": 400, "h": 200,
                "points": [[0, 0, 0], [3000, 0, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            None,
            None,
        )
        .unwrap();
        place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "duct", "system": "supply", "shape": "round", "w": 355.6, "h": 355.6, "flex": true,
                "points": [[0, 3000, 0], [3000, 3000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            None,
            None,
        )
        .unwrap();
        let runs = read_runs(&mut w).unwrap();
        let rect = runs.iter().find(|r| r.kind == "duct" && r.shape == "rect").unwrap();
        let round = runs.iter().find(|r| r.kind == "duct" && r.shape == "round").unwrap();
        let sr = section_of(rect, None).unwrap();
        let so = section_of(round, None).unwrap();
        assert_eq!(duct_size_text(Some(&sr), false), sr.label);
        assert_eq!(duct_size_text(Some(&sr), true), "15.7×7.9");
        assert_eq!(duct_size_text(Some(&so), true), "Ø14 flex");
        assert_eq!(duct_size_text(None, true), "");
        assert_eq!(duct_size_text(None, false), "");
    }
}

//! mep/connections.js and mep/ports.js — the pure part of the Connections check (0.7 LC.9; the JavaScript 0.14.0
//! `app/mep/connections.js` and `app/mep/ports.js`): joined port sizes compared (nominal or mm, pipe or duct) and the
//! IFC system enumerations mapped to our system keys; and the element pairs joined through ports, read from the
//! relation lists the IFC walker gathers. The IFC reader itself is the caller's half.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::{BTreeMap, BTreeSet};

use crate::js::{num_str, round};

/// The fields of a port the size comparison reads (the rest of `readPorts` is IFC-side).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PortSize {
    /// "pipe" | "duct" | ""
    pub kind: String,
    /// a pipe's NPS label ('2') when known
    pub nominal: Option<String>,
    pub size: f64,
    /// "round" | "rect" | "oval" | ""
    pub shape: String,
    pub w: f64,
    pub h: Option<f64>,
}

fn mm_label(p: &PortSize) -> String {
    if p.shape == "round" || p.kind == "pipe" {
        let v = if p.size != 0.0 { p.size } else { p.w };
        format!("Ø{}", num_str(round(v)))
    } else {
        format!("{}×{}", num_str(round(p.w)), num_str(round(p.h.unwrap_or(p.w))))
    }
}

/// `sizeMismatch(p, q)`: `Some((a, b))` when joined ports differ, else None.
pub fn size_mismatch(p: &PortSize, q: &PortSize) -> Option<(String, String)> {
    if p.kind == "pipe" || q.kind == "pipe" {
        if let (Some(a), Some(b)) = (p.nominal.as_ref().filter(|s| !s.is_empty()), q.nominal.as_ref().filter(|s| !s.is_empty())) {
            if a == b {
                return None;
            }
            return Some((format!("{a}\""), format!("{b}\"")));
        }
        if p.size > 0.0 && q.size > 0.0 && (p.size - q.size).abs() > 1.0 {
            return Some((mm_label(p), mm_label(q)));
        }
        return None;
    }
    if !(p.w > 0.0) || !(q.w > 0.0) {
        return None;
    }
    let ps = if p.shape.is_empty() { "rect" } else { p.shape.as_str() };
    let qs = if q.shape.is_empty() { "rect" } else { q.shape.as_str() };
    let same_shape = ps == qs;
    if same_shape && (p.w - q.w).abs() <= 1.0 && ((p.h.unwrap_or(p.w)) - (q.h.unwrap_or(q.w))).abs() <= 1.0 {
        return None;
    }
    Some((mm_label(p), mm_label(q)))
}

const PIPE_SYS: [(&str, &str); 10] = [
    ("DOMESTICCOLDWATER", "cw"),
    ("DOMESTICHOTWATER", "hw"),
    ("SEWAGE", "san"),
    ("VENT", "vent"),
    ("STORMWATER", "storm"),
    ("CHILLEDWATER", "chw"),
    ("HEATING", "hhw"),
    ("CONDENSERWATER", "cdw"),
    ("GAS", "gas"),
    ("FIREPROTECTION", "fire"),
];
const DUCT_SYS: [(&str, &str); 3] = [("AIRCONDITIONING", "supply"), ("VENTILATION", "return"), ("EXHAUST", "exhaust")];

/// The IFC4 PredefinedType of a distribution port → our kind ("pipe" | "duct").
pub fn port_kind(predefined: &str) -> Option<&'static str> {
    match predefined {
        "PIPE" => Some("pipe"),
        "DUCT" => Some("duct"),
        _ => None,
    }
}

/// `ports.js`'s IFC SystemType → our system key (pipe or duct table by the port's kind).
pub fn system_key(kind: &str, system_type: &str) -> Option<&'static str> {
    let table = if kind == "duct" { &DUCT_SYS[..] } else { &PIPE_SYS[..] };
    table.iter().find(|(k, _)| *k == system_type).map(|(_, v)| *v)
}

/// `connectedPairs(w)` over the relation lists: port owner element → the other elements it is joined to.
/// `nests` = IFCRELNESTS (relating element, related port ids); `port_to_element` = IFCRELCONNECTSPORTTOELEMENT
/// (port id, element id); `connects` = IFCRELCONNECTSPORTS (port a, port b). Both directions are recorded; a port
/// joined to its own element and a port with no owner are skipped.
pub fn connected_pairs(
    nests: &[(String, Vec<String>)],
    port_to_element: &[(String, String)],
    connects: &[(String, String)],
) -> BTreeMap<String, BTreeSet<String>> {
    let mut owner: BTreeMap<String, String> = BTreeMap::new();
    for (relating, ports) in nests {
        for p in ports {
            owner.insert(p.clone(), relating.clone());
        }
    }
    for (port, element) in port_to_element {
        if !port.is_empty() && !element.is_empty() {
            owner.insert(port.clone(), element.clone());
        }
    }
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (a, b) in connects {
        let (Some(oa), Some(ob)) = (owner.get(a), owner.get(b)) else { continue };
        if oa == ob {
            continue;
        }
        out.entry(oa.clone()).or_default().insert(ob.clone());
        out.entry(ob.clone()).or_default().insert(oa.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pipe(nominal: Option<&str>, size: f64) -> PortSize {
        PortSize { kind: "pipe".into(), nominal: nominal.map(str::to_string), size, shape: "round".into(), w: size, h: None }
    }
    fn duct(shape: &str, w: f64, h: f64) -> PortSize {
        PortSize { kind: "duct".into(), nominal: None, size: w, shape: shape.into(), w, h: Some(h) }
    }

    #[test]
    fn sizes_systems_and_pairs() {
        assert_eq!(size_mismatch(&pipe(Some("2"), 60.3), &pipe(Some("2"), 60.3)), None);
        assert_eq!(size_mismatch(&pipe(Some("2"), 60.3), &pipe(Some("1-1/2"), 48.3)), Some(("2\"".into(), "1-1/2\"".into())));
        assert_eq!(size_mismatch(&pipe(None, 50.2), &pipe(None, 52.0)), Some(("Ø50".into(), "Ø52".into())));
        assert_eq!(size_mismatch(&pipe(None, 50.2), &pipe(None, 50.6)), None);
        assert_eq!(size_mismatch(&duct("rect", 400.0, 300.0), &duct("rect", 401.0, 300.0)), None);
        assert_eq!(size_mismatch(&duct("rect", 400.0, 300.0), &duct("rect", 400.0, 200.0)), Some(("400×300".into(), "400×200".into())));
        assert_eq!(size_mismatch(&duct("round", 250.0, 250.0), &duct("rect", 250.0, 250.0)), Some(("Ø250".into(), "250×250".into())));
        assert_eq!(size_mismatch(&duct("rect", 0.0, 0.0), &duct("rect", 400.0, 300.0)), None);
        assert_eq!(port_kind("PIPE"), Some("pipe"));
        assert_eq!(port_kind("DUCT"), Some("duct"));
        assert_eq!(port_kind("OTHER"), None);
        assert_eq!(system_key("pipe", "CHILLEDWATER"), Some("chw"));
        assert_eq!(system_key("pipe", "AIRCONDITIONING"), None);
        assert_eq!(system_key("duct", "AIRCONDITIONING"), Some("supply"));
        assert_eq!(system_key("duct", "EXHAUST"), Some("exhaust"));
        let nests = vec![("el1".to_string(), vec!["p1".to_string(), "p2".to_string()])];
        let p2e = vec![("p3".to_string(), "el2".to_string()), ("p4".to_string(), "el3".to_string())];
        let connects = vec![
            ("p1".to_string(), "p3".to_string()),
            ("p2".to_string(), "p4".to_string()),
            ("p1".to_string(), "p2".to_string()),
            ("p1".to_string(), "p9".to_string()),
        ];
        let pairs = connected_pairs(&nests, &p2e, &connects);
        assert_eq!(pairs.get("el1").map(|s| s.iter().cloned().collect::<Vec<_>>()), Some(vec!["el2".to_string(), "el3".to_string()]));
        assert_eq!(pairs.get("el2").map(|s| s.iter().cloned().collect::<Vec<_>>()), Some(vec!["el1".to_string()]));
        assert!(!pairs.contains_key("el9"));
    }
}

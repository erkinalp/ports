//! mep/fixtures.js — plumbing fixtures by kind, with the drainage-code units and minimums (the JavaScript 0.14.0
//! `app/mep/fixtures.js`). DOM-free.

/// One fixture row: its IfcSanitaryTerminalType, UHC (NBR 8160), DN minimum (mm), DFU (IPC 2021 Table 709.1) and trap (in).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fixture {
    pub kind: &'static str,
    pub ifc: &'static str,
    pub uhc: f64,
    pub dn_min: f64,
    pub dfu: f64,
    pub trap_in: f64,
}

pub static FIXTURES: [Fixture; 6] = [
    Fixture { kind: "wc", ifc: "TOILETPAN", uhc: 6.0, dn_min: 100.0, dfu: 3.0, trap_in: 3.0 },
    Fixture { kind: "lav", ifc: "WASHHANDBASIN", uhc: 1.0, dn_min: 40.0, dfu: 1.0, trap_in: 1.25 },
    Fixture { kind: "sink", ifc: "SINK", uhc: 3.0, dn_min: 50.0, dfu: 2.0, trap_in: 1.5 },
    Fixture { kind: "shower", ifc: "SHOWER", uhc: 2.0, dn_min: 40.0, dfu: 2.0, trap_in: 1.5 },
    Fixture { kind: "laundry", ifc: "SINK", uhc: 3.0, dn_min: 40.0, dfu: 2.0, trap_in: 1.5 },
    Fixture { kind: "bath", ifc: "BATH", uhc: 2.0, dn_min: 40.0, dfu: 2.0, trap_in: 1.5 },
];

/// The fixture kinds in the editor's order.
pub fn fixture_kinds() -> [&'static str; 6] {
    ["wc", "lav", "sink", "shower", "laundry", "bath"]
}

pub fn fixture_of(kind: &str) -> Option<&'static Fixture> {
    FIXTURES.iter().find(|f| f.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixtures_table() {
        assert_eq!(fixture_kinds(), ["wc", "lav", "sink", "shower", "laundry", "bath"]);
        let wc = fixture_of("wc").unwrap();
        assert_eq!((wc.ifc, wc.uhc, wc.dn_min, wc.dfu, wc.trap_in), ("TOILETPAN", 6.0, 100.0, 3.0, 3.0));
        let lav = fixture_of("lav").unwrap();
        assert_eq!((lav.ifc, lav.trap_in), ("WASHHANDBASIN", 1.25));
        assert_eq!(fixture_of("nope"), None);
        assert_eq!(FIXTURES.len(), 6);
    }
}

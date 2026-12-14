//! unit-table.js — the one table of units every CadCraft app uses (0.7 UNITS), CivilCraft's byte-identical copy of
//! `lib/units/unit-table.js`. The rows are the JavaScript table's: id, kind, mark, exact fraction n / d (× π where flagged),
//! the shown decimals, the $INSUNITS code, the unit system, offset, bare unit, definition source, case sensitivity and marks.

use crate::js::{JsMath, str_to_number};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub const KINDS: [&str; 7] = ["length", "area", "volume", "mass", "temperature", "angle", "slope"];
/// The base unit of each kind (every value is held in the base unit).
pub fn base(kind: &str) -> &'static str {
    match kind {
        "length" => "m",
        "area" => "m2",
        "volume" => "m3",
        "mass" => "kg",
        "temperature" => "kelvin",
        "angle" => "rad",
        "slope" => "riserun",
        _ => "",
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UnitRow {
    pub id: &'static str,
    pub kind: &'static str,
    pub mark: &'static str,
    pub n: f64,
    pub d: f64,
    pub pi: bool,
    pub factor: f64,
    pub on: bool,
    pub dec: usize,
    pub ins: Option<i32>,
    pub sys: &'static str,
    pub pre: f64,
    pub bare: Option<&'static str>,
    pub src: &'static str,
    pub cs: bool,
    pub marks: &'static [&'static str],
}

pub static UNITS: &[UnitRow] = &[
    UnitRow {
        id: "nm",
        kind: "length",
        mark: "nm",
        n: 1.0,
        d: 1000000000.0,
        pi: false,
        factor: 1e-09,
        on: false,
        dec: 0,
        ins: Some(12),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix nano 10^-9 (SI Brochure, 9th ed.)",
        cs: false,
        marks: &["nm", "nanometre", "nanometres", "nanometer", "nanometers"],
    },
    UnitRow {
        id: "um",
        kind: "length",
        mark: "µm",
        n: 1.0,
        d: 1000000.0,
        pi: false,
        factor: 1e-06,
        on: true,
        dec: 1,
        ins: Some(13),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix micro 10^-6",
        cs: false,
        marks: &["µm", "μm", "um", "micron", "microns", "micrometre", "micrometres", "micrometer", "micrometers"],
    },
    UnitRow {
        id: "mm",
        kind: "length",
        mark: "mm",
        n: 1.0,
        d: 1000.0,
        pi: false,
        factor: 0.001,
        on: true,
        dec: 1,
        ins: Some(4),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix milli 10^-3",
        cs: false,
        marks: &["mm", "millimetre", "millimetres", "millimeter", "millimeters"],
    },
    UnitRow {
        id: "cm",
        kind: "length",
        mark: "cm",
        n: 1.0,
        d: 100.0,
        pi: false,
        factor: 0.01,
        on: true,
        dec: 2,
        ins: Some(5),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix centi 10^-2",
        cs: false,
        marks: &["cm", "centimetre", "centimetres", "centimeter", "centimeters"],
    },
    UnitRow {
        id: "dm",
        kind: "length",
        mark: "dm",
        n: 1.0,
        d: 10.0,
        pi: false,
        factor: 0.1,
        on: false,
        dec: 2,
        ins: Some(14),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix deci 10^-1",
        cs: false,
        marks: &["dm", "decimetre", "decimetres", "decimeter", "decimeters"],
    },
    UnitRow {
        id: "m",
        kind: "length",
        mark: "m",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: true,
        dec: 3,
        ins: Some(6),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI base unit",
        cs: false,
        marks: &["m", "metre", "metres", "meter", "meters"],
    },
    UnitRow {
        id: "dam",
        kind: "length",
        mark: "dam",
        n: 10.0,
        d: 1.0,
        pi: false,
        factor: 10.0,
        on: false,
        dec: 3,
        ins: Some(15),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix deca 10^1",
        cs: false,
        marks: &["dam", "decametre", "decametres", "decameter", "decameters"],
    },
    UnitRow {
        id: "hm",
        kind: "length",
        mark: "hm",
        n: 100.0,
        d: 1.0,
        pi: false,
        factor: 100.0,
        on: false,
        dec: 3,
        ins: Some(16),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix hecto 10^2",
        cs: false,
        marks: &["hm", "hectometre", "hectometres", "hectometer", "hectometers"],
    },
    UnitRow {
        id: "km",
        kind: "length",
        mark: "km",
        n: 1000.0,
        d: 1.0,
        pi: false,
        factor: 1000.0,
        on: true,
        dec: 3,
        ins: Some(7),
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix kilo 10^3",
        cs: false,
        marks: &["km", "kilometre", "kilometres", "kilometer", "kilometers"],
    },
    UnitRow {
        id: "mil",
        kind: "length",
        mark: "mil",
        n: 254.0,
        d: 10000000.0,
        pi: false,
        factor: 2.54e-05,
        on: true,
        dec: 1,
        ins: Some(9),
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "1/1000 in",
        cs: false,
        marks: &["mil", "mils", "thou"],
    },
    UnitRow {
        id: "in",
        kind: "length",
        mark: "in",
        n: 254.0,
        d: 10000.0,
        pi: false,
        factor: 0.0254,
        on: true,
        dec: 3,
        ins: Some(1),
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "25.4 mm exactly (International Yard and Pound Agreement, 1959)",
        cs: false,
        marks: &["in", "\"", "inch", "inches"],
    },
    UnitRow {
        id: "ft",
        kind: "length",
        mark: "ft",
        n: 3048.0,
        d: 10000.0,
        pi: false,
        factor: 0.3048,
        on: true,
        dec: 2,
        ins: Some(2),
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "12 in = 0.3048 m (1959)",
        cs: false,
        marks: &["ft", "'", "foot", "feet"],
    },
    UnitRow {
        id: "ft-in",
        kind: "length",
        mark: "ft-in",
        n: 3048.0,
        d: 10000.0,
        pi: false,
        factor: 0.3048,
        on: true,
        dec: 0,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: Some("in"),
        src: "feet and inches (the international foot): 12'-6 1/2\"",
        cs: false,
        marks: &["ft-in"],
    },
    UnitRow {
        id: "usft",
        kind: "length",
        mark: "US ft",
        n: 1200.0,
        d: 3937.0,
        pi: false,
        factor: 0.3048006096012192,
        on: true,
        dec: 2,
        ins: Some(21),
        sys: "us",
        pre: 0.0,
        bare: None,
        src: "1200/3937 m (Mendenhall Order, 1893; kept for surveys, Federal Register 85 FR 62698)",
        cs: false,
        marks: &[
            "US ft",
            "usft",
            "ftUS",
            "ft US",
            "sft",
            "US survey ft",
            "US survey foot",
            "US survey feet",
            "survey ft",
            "survey foot",
            "survey feet",
        ],
    },
    UnitRow {
        id: "yd",
        kind: "length",
        mark: "yd",
        n: 9144.0,
        d: 10000.0,
        pi: false,
        factor: 0.9144,
        on: true,
        dec: 2,
        ins: Some(10),
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "0.9144 m exactly (1959) = 3 ft",
        cs: false,
        marks: &["yd", "yard", "yards"],
    },
    UnitRow {
        id: "rod",
        kind: "length",
        mark: "rd",
        n: 50292.0,
        d: 10000.0,
        pi: false,
        factor: 5.0292,
        on: false,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "16.5 ft (NIST Handbook 44, 2023, App. C)",
        cs: false,
        marks: &["rd", "rod", "rods", "pole", "perch"],
    },
    UnitRow {
        id: "link",
        kind: "length",
        mark: "li",
        n: 201168.0,
        d: 1000000.0,
        pi: false,
        factor: 0.201168,
        on: false,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "0.66 ft = 1/100 chain (NIST HB 44 App. C)",
        cs: false,
        marks: &["li", "lk", "link", "links"],
    },
    UnitRow {
        id: "chain",
        kind: "length",
        mark: "ch",
        n: 201168.0,
        d: 10000.0,
        pi: false,
        factor: 20.1168,
        on: false,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "66 ft = 4 rods (NIST HB 44 App. C)",
        cs: false,
        marks: &["ch", "chain", "chains"],
    },
    UnitRow {
        id: "fur",
        kind: "length",
        mark: "fur",
        n: 201168.0,
        d: 1000.0,
        pi: false,
        factor: 201.168,
        on: false,
        dec: 3,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "660 ft = 10 chains (NIST HB 44 App. C)",
        cs: false,
        marks: &["fur", "furlong", "furlongs"],
    },
    UnitRow {
        id: "mi",
        kind: "length",
        mark: "mi",
        n: 1609344.0,
        d: 1000.0,
        pi: false,
        factor: 1609.344,
        on: true,
        dec: 3,
        ins: Some(3),
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "5280 ft = 1609.344 m",
        cs: false,
        marks: &["mi", "mile", "miles"],
    },
    UnitRow {
        id: "usmi",
        kind: "length",
        mark: "US mi",
        n: 6336000.0,
        d: 3937.0,
        pi: false,
        factor: 1609.3472186944373,
        on: false,
        dec: 3,
        ins: Some(24),
        sys: "us",
        pre: 0.0,
        bare: None,
        src: "5280 US survey ft",
        cs: false,
        marks: &["US mi", "usmi", "mi US", "US survey mi", "US survey mile", "US survey miles", "survey mi", "survey mile", "survey miles"],
    },
    UnitRow {
        id: "nmi",
        kind: "length",
        mark: "nmi",
        n: 1852.0,
        d: 1.0,
        pi: false,
        factor: 1852.0,
        on: false,
        dec: 3,
        ins: None,
        sys: "nautical",
        pre: 0.0,
        bare: None,
        src: "1852 m exactly (International Hydrographic Conference, 1929; NIST SP 811)",
        cs: true,
        marks: &["nmi", "NM", "n mile", "nautical mile", "nautical miles"],
    },
    UnitRow {
        id: "fathom",
        kind: "length",
        mark: "ftm",
        n: 18288.0,
        d: 10000.0,
        pi: false,
        factor: 1.8288,
        on: false,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "6 ft = 2 yd (NIST HB 44 App. C)",
        cs: false,
        marks: &["ftm", "fathom", "fathoms"],
    },
    UnitRow {
        id: "pt",
        kind: "length",
        mark: "pt",
        n: 254.0,
        d: 720000.0,
        pi: false,
        factor: 0.00035277777777777776,
        on: false,
        dec: 1,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: None,
        src: "1/72 in (the desktop / PDF point)",
        cs: false,
        marks: &["pt", "point", "points"],
    },
    UnitRow {
        id: "pc",
        kind: "length",
        mark: "pc",
        n: 254.0,
        d: 60000.0,
        pi: false,
        factor: 0.004233333333333334,
        on: false,
        dec: 2,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: None,
        src: "12 points = 1/6 in",
        cs: false,
        marks: &["pc", "pica", "picas"],
    },
    UnitRow {
        id: "mm2",
        kind: "area",
        mark: "mm²",
        n: 1.0,
        d: 1000000.0,
        pi: false,
        factor: 1e-06,
        on: false,
        dec: 0,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "(10^-3 m)^2",
        cs: false,
        marks: &["mm²", "mm2", "mm^2", "sq mm", "sq. mm", "square mm"],
    },
    UnitRow {
        id: "cm2",
        kind: "area",
        mark: "cm²",
        n: 1.0,
        d: 10000.0,
        pi: false,
        factor: 0.0001,
        on: false,
        dec: 1,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "(10^-2 m)^2",
        cs: false,
        marks: &["cm²", "cm2", "cm^2", "sq cm", "sq. cm", "square cm"],
    },
    UnitRow {
        id: "m2",
        kind: "area",
        mark: "m²",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: true,
        dec: 2,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI derived unit",
        cs: false,
        marks: &["m²", "sqm", "m2", "m^2", "sq m", "sq. m", "square m"],
    },
    UnitRow {
        id: "are",
        kind: "area",
        mark: "a",
        n: 100.0,
        d: 1.0,
        pi: false,
        factor: 100.0,
        on: false,
        dec: 2,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "100 m² (SI Brochure, Table 8)",
        cs: false,
        marks: &["a", "are", "ares"],
    },
    UnitRow {
        id: "ha",
        kind: "area",
        mark: "ha",
        n: 10000.0,
        d: 1.0,
        pi: false,
        factor: 10000.0,
        on: true,
        dec: 3,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "100 a = 10^4 m² (SI Brochure, Table 8)",
        cs: false,
        marks: &["ha", "hectare", "hectares"],
    },
    UnitRow {
        id: "km2",
        kind: "area",
        mark: "km²",
        n: 1000000.0,
        d: 1.0,
        pi: false,
        factor: 1000000.0,
        on: false,
        dec: 4,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "(10^3 m)^2",
        cs: false,
        marks: &["km²", "km2", "km^2", "sq km", "sq. km", "square km"],
    },
    UnitRow {
        id: "in2",
        kind: "area",
        mark: "in²",
        n: 16129.0,
        d: 25000000.0,
        pi: false,
        factor: 0.00064516,
        on: false,
        dec: 1,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "(0.0254 m)^2 = 0.00064516 m²",
        cs: false,
        marks: &["in²", "sqin", "in2", "in^2", "sq in", "sq. in", "square in"],
    },
    UnitRow {
        id: "ft2",
        kind: "area",
        mark: "ft²",
        n: 9290304.0,
        d: 100000000.0,
        pi: false,
        factor: 0.09290304,
        on: true,
        dec: 1,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "(0.3048 m)^2 = 0.09290304 m²",
        cs: false,
        marks: &["ft²", "sqft", "SF", "sf", "ft2", "ft^2", "sq ft", "sq. ft", "square ft"],
    },
    UnitRow {
        id: "yd2",
        kind: "area",
        mark: "yd²",
        n: 52257960.0,
        d: 62500000.0,
        pi: false,
        factor: 0.83612736,
        on: true,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "9 ft² = 0.83612736 m²",
        cs: false,
        marks: &["yd²", "sqyd", "SY", "sy", "yd2", "yd^2", "sq yd", "sq. yd", "square yd"],
    },
    UnitRow {
        id: "square",
        kind: "area",
        mark: "sq",
        n: 9290304.0,
        d: 1000000.0,
        pi: false,
        factor: 9.290304,
        on: true,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "100 ft² (roofing)",
        cs: false,
        marks: &["sq", "SQ", "square", "squares"],
    },
    UnitRow {
        id: "rood",
        kind: "area",
        mark: "ro",
        n: 10117141056.0,
        d: 10000000.0,
        pi: false,
        factor: 1011.7141056,
        on: false,
        dec: 3,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "1/4 acre = 1210 yd²",
        cs: false,
        marks: &["ro", "rood", "roods"],
    },
    UnitRow {
        id: "acre",
        kind: "area",
        mark: "ac",
        n: 40468564224.0,
        d: 10000000.0,
        pi: false,
        factor: 4046.8564224,
        on: true,
        dec: 3,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "43 560 ft² = 10 square chains (international foot)",
        cs: false,
        marks: &["ac", "acre", "acres"],
    },
    UnitRow {
        id: "mi2",
        kind: "area",
        mark: "mi²",
        n: 2589988110336.0,
        d: 1000000.0,
        pi: false,
        factor: 2589988.110336,
        on: false,
        dec: 4,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "640 acres = (1609.344 m)^2",
        cs: false,
        marks: &["mi²", "sqmi", "mi2", "mi^2", "sq mi", "sq. mi", "square mi"],
    },
    UnitRow {
        id: "mm3",
        kind: "volume",
        mark: "mm³",
        n: 1.0,
        d: 1000000000.0,
        pi: false,
        factor: 1e-09,
        on: false,
        dec: 0,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "(10^-3 m)^3",
        cs: false,
        marks: &["mm³", "mm3", "mm^3", "cu mm", "cu. mm", "cubic mm"],
    },
    UnitRow {
        id: "cm3",
        kind: "volume",
        mark: "cm³",
        n: 1.0,
        d: 1000000.0,
        pi: false,
        factor: 1e-06,
        on: false,
        dec: 1,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "(10^-2 m)^3",
        cs: false,
        marks: &["cm³", "cc", "ccm", "cm3", "cm^3", "cu cm", "cu. cm", "cubic cm"],
    },
    UnitRow {
        id: "ml",
        kind: "volume",
        mark: "mL",
        n: 1.0,
        d: 1000000.0,
        pi: false,
        factor: 1e-06,
        on: false,
        dec: 0,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "1 cm³ (CGPM 1964)",
        cs: false,
        marks: &["mL", "ml", "millilitre", "millilitres", "milliliter", "milliliters"],
    },
    UnitRow {
        id: "l",
        kind: "volume",
        mark: "L",
        n: 1.0,
        d: 1000.0,
        pi: false,
        factor: 0.001,
        on: true,
        dec: 2,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "1 dm³ (CGPM 1964)",
        cs: false,
        marks: &["L", "l", "litre", "litres", "liter", "liters"],
    },
    UnitRow {
        id: "m3",
        kind: "volume",
        mark: "m³",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: true,
        dec: 3,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI derived unit",
        cs: false,
        marks: &["m³", "m3", "m^3", "cu m", "cu. m", "cubic m"],
    },
    UnitRow {
        id: "in3",
        kind: "volume",
        mark: "in³",
        n: 2048383.0,
        d: 125000000000.0,
        pi: false,
        factor: 1.6387064e-05,
        on: false,
        dec: 1,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "(0.0254 m)^3 = 16.387064 cm³",
        cs: false,
        marks: &["in³", "in3", "in^3", "cu in", "cu. in", "cubic in"],
    },
    UnitRow {
        id: "ft3",
        kind: "volume",
        mark: "ft³",
        n: 3539605824.0,
        d: 125000000000.0,
        pi: false,
        factor: 0.028316846592,
        on: true,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "(0.3048 m)^3 = 0.028316846592 m³",
        cs: false,
        marks: &["ft³", "CF", "cf", "ft3", "ft^3", "cu ft", "cu. ft", "cubic ft"],
    },
    UnitRow {
        id: "yd3",
        kind: "volume",
        mark: "yd³",
        n: 95569357248.0,
        d: 125000000000.0,
        pi: false,
        factor: 0.764554857984,
        on: true,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "27 ft³ = 0.764554857984 m³",
        cs: false,
        marks: &["yd³", "CY", "cy", "cubic yards", "yd3", "yd^3", "cu yd", "cu. yd", "cubic yd"],
    },
    UnitRow {
        id: "gal",
        kind: "volume",
        mark: "US gal",
        n: 473176473.0,
        d: 125000000000.0,
        pi: false,
        factor: 0.003785411784,
        on: true,
        dec: 2,
        ins: None,
        sys: "us",
        pre: 0.0,
        bare: None,
        src: "231 in³ (US liquid gallon) = 3.785411784 L",
        cs: false,
        marks: &["US gal", "gal", "USgal", "gallon", "gallons", "US gallon", "US gallons"],
    },
    UnitRow {
        id: "impgal",
        kind: "volume",
        mark: "imp gal",
        n: 454609.0,
        d: 100000000.0,
        pi: false,
        factor: 0.00454609,
        on: false,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "4.54609 L exactly (UK Weights and Measures Act 1985)",
        cs: false,
        marks: &["imp gal", "impgal", "UK gal", "imperial gallon", "imperial gallons"],
    },
    UnitRow {
        id: "bf",
        kind: "volume",
        mark: "FBM",
        n: 294967152.0,
        d: 125000000000.0,
        pi: false,
        factor: 0.002359737216,
        on: false,
        dec: 1,
        ins: None,
        sys: "us",
        pre: 0.0,
        bare: None,
        src: "144 in³ (1 ft × 1 ft × 1 in)",
        cs: false,
        marks: &["FBM", "fbm", "BF", "bf", "bd ft", "bdft", "board foot", "board feet"],
    },
    UnitRow {
        id: "acft",
        kind: "volume",
        mark: "ac-ft",
        n: 15418522969344.0,
        d: 12500000000.0,
        pi: false,
        factor: 1233.48183754752,
        on: false,
        dec: 3,
        ins: None,
        sys: "us",
        pre: 0.0,
        bare: None,
        src: "43 560 ft³ (an acre one foot deep)",
        cs: false,
        marks: &["ac-ft", "ac ft", "acre-ft", "acre-foot", "acre-feet", "AF", "af"],
    },
    UnitRow {
        id: "mg",
        kind: "mass",
        mark: "mg",
        n: 1.0,
        d: 1000000.0,
        pi: false,
        factor: 1e-06,
        on: false,
        dec: 1,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI prefix milli of the gram, 10^-6 kg",
        cs: false,
        marks: &["mg", "milligram", "milligrams"],
    },
    UnitRow {
        id: "g",
        kind: "mass",
        mark: "g",
        n: 1.0,
        d: 1000.0,
        pi: false,
        factor: 0.001,
        on: true,
        dec: 1,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "1/1000 kg (SI)",
        cs: false,
        marks: &["g", "gram", "grams", "gm"],
    },
    UnitRow {
        id: "kg",
        kind: "mass",
        mark: "kg",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: true,
        dec: 2,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI base unit",
        cs: false,
        marks: &["kg", "kilogram", "kilograms", "kilo", "kilos", "kgs"],
    },
    UnitRow {
        id: "tonne",
        kind: "mass",
        mark: "t",
        n: 1000.0,
        d: 1.0,
        pi: false,
        factor: 1000.0,
        on: true,
        dec: 3,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "1000 kg (SI Brochure, Table 8)",
        cs: false,
        marks: &["t", "tonne", "tonnes", "metric ton", "metric tons", "mt"],
    },
    UnitRow {
        id: "oz",
        kind: "mass",
        mark: "oz",
        n: 28349523125.0,
        d: 1000000000000.0,
        pi: false,
        factor: 0.028349523125,
        on: true,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "1/16 lb (avoirdupois)",
        cs: false,
        marks: &["oz", "ounce", "ounces"],
    },
    UnitRow {
        id: "lb",
        kind: "mass",
        mark: "lb",
        n: 45359237.0,
        d: 100000000.0,
        pi: false,
        factor: 0.45359237,
        on: true,
        dec: 2,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "0.45359237 kg exactly (International Yard and Pound Agreement, 1959)",
        cs: false,
        marks: &["lb", "lbs", "pound", "pounds", "#"],
    },
    UnitRow {
        id: "ton",
        kind: "mass",
        mark: "ton",
        n: 90718474.0,
        d: 100000.0,
        pi: false,
        factor: 907.18474,
        on: true,
        dec: 3,
        ins: None,
        sys: "us",
        pre: 0.0,
        bare: None,
        src: "2000 lb (US short ton, NIST Handbook 44 App. C)",
        cs: false,
        marks: &["ton", "tons", "short ton", "short tons", "US ton", "US tons", "tn"],
    },
    UnitRow {
        id: "lton",
        kind: "mass",
        mark: "long ton",
        n: 10160469088.0,
        d: 10000000.0,
        pi: false,
        factor: 1016.0469088,
        on: false,
        dec: 3,
        ins: None,
        sys: "imperial",
        pre: 0.0,
        bare: None,
        src: "2240 lb (UK long ton, NIST Handbook 44 App. C)",
        cs: false,
        marks: &["long ton", "long ton", "long tons", "UK ton", "UK tons", "imperial ton", "imperial tons"],
    },
    UnitRow {
        id: "kelvin",
        kind: "temperature",
        mark: "K",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: false,
        dec: 2,
        ins: None,
        sys: "metric",
        pre: 0.0,
        bare: None,
        src: "SI base unit",
        cs: true,
        marks: &["K", "kelvin", "kelvins"],
    },
    UnitRow {
        id: "degc",
        kind: "temperature",
        mark: "°C",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: true,
        dec: 1,
        ins: None,
        sys: "metric",
        pre: 273.15,
        bare: None,
        src: "K − 273.15 (SI Brochure, 9th ed.)",
        cs: false,
        marks: &["°C", "C", "degC", "deg C", "℃", "celsius", "centigrade", "degrees C", "degrees celsius"],
    },
    UnitRow {
        id: "degf",
        kind: "temperature",
        mark: "°F",
        n: 5.0,
        d: 9.0,
        pi: false,
        factor: 0.5555555555555556,
        on: true,
        dec: 1,
        ins: None,
        sys: "us",
        pre: 459.67,
        bare: None,
        src: "(°F + 459.67) × 5/9 K",
        cs: false,
        marks: &["°F", "F", "degF", "deg F", "℉", "fahrenheit", "degrees F", "degrees fahrenheit"],
    },
    UnitRow {
        id: "degr",
        kind: "temperature",
        mark: "°R",
        n: 5.0,
        d: 9.0,
        pi: false,
        factor: 0.5555555555555556,
        on: false,
        dec: 1,
        ins: None,
        sys: "us",
        pre: 0.0,
        bare: None,
        src: "5/9 K, zero at absolute zero",
        cs: false,
        marks: &["°R", "R", "degR", "deg R", "rankine"],
    },
    UnitRow {
        id: "deg",
        kind: "angle",
        mark: "°",
        n: 1.0,
        d: 180.0,
        pi: true,
        factor: 0.017453292519943295,
        on: true,
        dec: 2,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: None,
        src: "π/180 rad",
        cs: false,
        marks: &["°", "deg", "degree", "degrees"],
    },
    UnitRow {
        id: "dms",
        kind: "angle",
        mark: "°'\"",
        n: 1.0,
        d: 180.0,
        pi: true,
        factor: 0.017453292519943295,
        on: true,
        dec: 0,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: Some("deg"),
        src: "degrees, minutes (1/60°) and seconds (1/3600°)",
        cs: false,
        marks: &["°'\""],
    },
    UnitRow {
        id: "gon",
        kind: "angle",
        mark: "gon",
        n: 1.0,
        d: 200.0,
        pi: true,
        factor: 0.015707963267948967,
        on: false,
        dec: 3,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: None,
        src: "π/200 rad (ISO 80000-3)",
        cs: false,
        marks: &["gon", "gons", "grad", "grads", "g", "ᵍ"],
    },
    UnitRow {
        id: "rad",
        kind: "angle",
        mark: "rad",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: true,
        dec: 4,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: None,
        src: "SI derived unit",
        cs: false,
        marks: &["rad", "radian", "radians"],
    },
    UnitRow {
        id: "pct",
        kind: "slope",
        mark: "%",
        n: 1.0,
        d: 100.0,
        pi: false,
        factor: 0.01,
        on: true,
        dec: 2,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: None,
        src: "rise / run × 100",
        cs: false,
        marks: &["%"],
    },
    UnitRow {
        id: "hv",
        kind: "slope",
        mark: "H:V",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: true,
        dec: 2,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: None,
        src: "run : rise (3:1 = 3 across for 1 up)",
        cs: false,
        marks: &["H:V"],
    },
    UnitRow {
        id: "riserun",
        kind: "slope",
        mark: "rise:run",
        n: 1.0,
        d: 1.0,
        pi: false,
        factor: 1.0,
        on: false,
        dec: 2,
        ins: None,
        sys: "any",
        pre: 0.0,
        bare: None,
        src: "rise : run (1:3, 2:1, a roof pitch 6:12)",
        cs: false,
        marks: &["rise:run"],
    },
];

/// `unit(id)`.
pub fn unit(id: &str) -> Option<&'static UnitRow> {
    UNITS.iter().find(|u| u.id == id)
}
/// `unitsOf(kind)`.
pub fn units_of(kind: &str) -> Vec<&'static UnitRow> {
    UNITS.iter().filter(|u| u.kind == kind).collect()
}
/// `factor(id)` (NaN when unknown).
pub fn factor(id: &str) -> f64 {
    unit(id).map_or(f64::NAN, |u| u.factor)
}
/// `exact(id)` → (n, d, pi).
pub fn exact(id: &str) -> Option<(f64, f64, bool)> {
    unit(id).map(|u| (u.n, u.d, u.pi))
}
/// A value from one unit to another of the same kind (slopes through the grade). NaN when they do not go together.
pub fn convert(v: f64, from: &str, to: &str) -> f64 {
    let (Some(a), Some(b)) = (unit(from), unit(to)) else { return f64::NAN };
    if a.kind != b.kind || !v.is_finite() {
        return f64::NAN;
    }
    if a.kind == "slope" {
        return from_base(to_base(v, from), to);
    }
    if a.kind == "temperature" {
        if a.id == b.id {
            return v;
        }
        if from == "degc" && to == "degf" {
            return v * 9.0 / 5.0 + 32.0;
        }
        if from == "degf" && to == "degc" {
            return (v - 32.0) * 5.0 / 9.0;
        }
        return from_base(to_base(v, from), to);
    }
    if a.id == b.id || a.factor == b.factor {
        return v;
    }
    if a.pi == b.pi {
        return v * (a.n * b.d) / (a.d * b.n);
    }
    v * a.factor / b.factor
}
/// A number in a unit → the base (slopes: H:V 3 → 1/3, percent 2 → 0.02).
pub fn to_base(v: f64, id: &str) -> f64 {
    let Some(u) = unit(id) else { return f64::NAN };
    if !v.is_finite() {
        return f64::NAN;
    }
    if u.id == "hv" {
        return if v == 0.0 { f64::INFINITY } else { 1.0 / v };
    }
    if u.pre != 0.0 {
        return (v + u.pre) * u.n / u.d;
    }
    if u.pi { v * std::f64::consts::PI * u.n / u.d } else { v * u.n / u.d }
}
/// The base → a number in a unit.
pub fn from_base(v: f64, id: &str) -> f64 {
    let Some(u) = unit(id) else { return f64::NAN };
    if v.is_nan() {
        return f64::NAN;
    }
    if u.id == "hv" {
        return if v == 0.0 { f64::INFINITY } else { 1.0 / v };
    }
    if u.pre != 0.0 {
        return v * u.d / u.n - u.pre;
    }
    if u.pi { v / std::f64::consts::PI * u.d / u.n } else { v * u.d / u.n }
}
/// An angle (radians) ↔ a slope (grade).
pub fn angle_to_slope(rad: f64) -> f64 {
    rad.jtan()
}
pub fn slope_to_angle(grade: f64) -> f64 {
    grade.jatan()
}

fn norm(m: &str) -> String {
    let s = crate::js::replace(re!("\\s+"), m, " ", true);
    let s = crate::js::replace(re!("\\s*\\.$"), &s, "", true);
    crate::js::trim(&s).to_string()
}
/// `unitOfMark(mark, kind)` — exact first, otherwise without case and only when unambiguous; a case-sensitive unit only by its exact mark.
pub fn unit_of_mark(mark: &str, kind: &str) -> Option<String> {
    for u in UNITS {
        if u.kind != kind {
            continue;
        }
        for m in u.marks {
            if norm(m) == mark {
                return Some(u.id.to_string());
            }
        }
    }
    let k = crate::js::lower(mark);
    let mut hits: Vec<&'static str> = Vec::new();
    for u in UNITS {
        if u.kind != kind {
            continue;
        }
        if u.marks.iter().any(|m| crate::js::lower(&norm(m)) == k) && !hits.contains(&u.id) {
            hits.push(u.id);
        }
    }
    if hits.len() != 1 {
        return None;
    }
    let id = hits.first().copied()?;
    let u = unit(id)?;
    if u.cs { None } else { Some(id.to_string()) }
}

use crate::re;

/// A parsed value: `{ ok: true, value, unit, amount, per }` or `{ ok: false, code }`.
#[derive(Clone, Debug)]
pub enum Parsed {
    Ok { value: f64, unit: String, amount: f64, per: String },
    Fail(&'static str),
}
impl Parsed {
    pub fn j(&self) -> Value {
        match self {
            Parsed::Ok { value, unit, amount, per } => {
                json!({ "ok": true, "value": crate::js::jnum(*value), "unit": unit, "amount": crate::js::jnum(*amount), "per": per })
            }
            Parsed::Fail(code) => json!({ "ok": false, "code": code }),
        }
    }
    pub fn ok(&self) -> bool {
        matches!(self, Parsed::Ok { .. })
    }
}

fn fail(code: &'static str) -> Parsed {
    Parsed::Fail(code)
}
fn done(value: f64, id: &str, amount: Option<f64>, per: Option<&str>) -> Parsed {
    if !value.is_finite() {
        return fail("number");
    }
    let amount = amount.unwrap_or_else(|| from_base(value, id));
    let per = per.filter(|p| !p.is_empty()).unwrap_or(id).to_string();
    Parsed::Ok { value, unit: id.to_string(), amount, per }
}

const NUM: &str = r"(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?";

fn num_regex() -> &'static Option<fancy_regex::Regex> {
    static R: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    R.get_or_init(|| crate::js::js_regex(&format!("^({NUM})(?:(?:\\s+|\\s*-\\s*)(\\d+)\\s*/\\s*(\\d+))?$|^(\\d+)\\s*/\\s*(\\d+)$"), false))
}

/// "6", "6.5", "6 1/2", "6-1/2", "1/2" → a number, else null.
pub fn read_number(s: &str) -> Option<f64> {
    let m = crate::js::exec(num_regex().as_ref(), s.trim())?;
    let g = |i: usize| -> Option<&str> { m.get(i).and_then(Option::as_deref) };
    if let Some(n) = g(4) {
        let d = g(5).map(str_to_number).unwrap_or(0.0);
        return if d != 0.0 { Some(str_to_number(n) / d) } else { None };
    }
    if let Some(w) = g(2) {
        let d = g(3).map(str_to_number).unwrap_or(0.0);
        let whole = g(1).map(str_to_number).unwrap_or(f64::NAN);
        let plain = !g(1).unwrap_or("").contains(['.', 'e', 'E']);
        return if d != 0.0 && plain && whole.is_finite() { Some(whole + str_to_number(w) / d) } else { None };
    }
    g(1).map(str_to_number)
}

fn clean(text: &str) -> String {
    let s = crate::js::replace(re!("[′’‘`´]"), text, "'", true);
    let s = crate::js::replace(re!("[″“”]"), &s, "\"", true);
    let s = crate::js::replace(re!("''"), &s, "\"", true);
    let s = crate::js::replace(re!("[−–—]"), &s, "-", true);
    let s = crate::js::replace(re!(r"\s+"), &s, " ", true);
    crate::js::trim(&s).to_string()
}

fn feet_inches(s: &str) -> Option<f64> {
    if !s.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let s2 = crate::js::replace(re!(r"\s*-\s*(?=\d+\s*/)"), s, " ", true);
    static R: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    let re = R.get_or_init(|| crate::js::js_regex("^(?:([\\d./ ]+?)\\s*')?\\s*(?:-?\\s*([\\d./ -]+?)\\s*\"?)?$", false));
    let m = crate::js::exec(re.as_ref(), &s2)?;
    let g1 = m.get(1).and_then(Option::as_deref);
    let g2 = m.get(2).and_then(Option::as_deref);
    if g1.is_none() && g2.is_none() {
        return None;
    }
    if g1.is_none() && !s.ends_with('"') {
        return None;
    }
    let ft = match g1 {
        Some(x) => read_number(x)?,
        None => 0.0,
    };
    let inch = match g2 {
        Some(x) if !x.trim().is_empty() => {
            let cleaned = crate::js::replace(re!("-"), x, " ", true);
            read_number(&cleaned)?
        }
        _ => 0.0,
    };
    Some(ft * 12.0 + inch)
}

fn dms(s: &str) -> Option<f64> {
    static R: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    let re = R.get_or_init(|| {
        crate::js::js_regex(
            "^(\\d+(?:\\.\\d+)?)\\s*(?:°|d)\\s*(?:(\\d+(?:\\.\\d+)?)\\s*(?:'|m))?\\s*(?:(\\d+(?:\\.\\d+)?)\\s*(?:\"|s))?$",
            true,
        )
    });
    let m = crate::js::exec(re.as_ref(), s)?;
    let d = m.get(1).and_then(Option::as_deref).map(str_to_number)?;
    let mi = m.get(2).and_then(Option::as_deref).map(str_to_number).unwrap_or(0.0);
    let se = m.get(3).and_then(Option::as_deref).map(str_to_number).unwrap_or(0.0);
    if mi >= 60.0 || se >= 60.0 {
        return None;
    }
    Some(d + mi / 60.0 + se / 3600.0)
}

fn slope(s: &str, bare_unit: Option<&str>) -> Option<Parsed> {
    static P: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    static HV: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    static VH: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    static RATIO: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    let p = P.get_or_init(|| crate::js::js_regex(&format!("^({NUM})\\s*%$"), false));
    if let Some(m) = crate::js::exec(p.as_ref(), s) {
        let v = m.get(1).and_then(Option::as_deref).map(str_to_number).unwrap_or(f64::NAN);
        return Some(done(v / 100.0, "pct", None, None));
    }
    let hv = HV.get_or_init(|| crate::js::js_regex(&format!("^({NUM})\\s*H\\s*:\\s*({NUM})\\s*V$"), true));
    if let Some(m) = crate::js::exec(hv.as_ref(), s) {
        let a = m.get(1).and_then(Option::as_deref).map(str_to_number).unwrap_or(f64::NAN);
        let b = m.get(2).and_then(Option::as_deref).map(str_to_number).unwrap_or(f64::NAN);
        return Some(done(b / a, "hv", None, None));
    }
    let vh = VH.get_or_init(|| crate::js::js_regex(&format!("^({NUM})\\s*V\\s*:\\s*({NUM})\\s*H$"), true));
    if let Some(m) = crate::js::exec(vh.as_ref(), s) {
        let a = m.get(1).and_then(Option::as_deref).map(str_to_number).unwrap_or(f64::NAN);
        let b = m.get(2).and_then(Option::as_deref).map(str_to_number).unwrap_or(f64::NAN);
        return Some(done(a / b, "riserun", None, None));
    }
    let ratio = RATIO.get_or_init(|| crate::js::js_regex(&format!("^({NUM})\\s*(:|/|in)\\s*({NUM})$"), true));
    if let Some(m) = crate::js::exec(ratio.as_ref(), s) {
        let a = m.get(1).and_then(Option::as_deref).map(str_to_number).unwrap_or(f64::NAN);
        let sep = m.get(2).and_then(Option::as_deref).unwrap_or("");
        let b = m.get(3).and_then(Option::as_deref).map(str_to_number).unwrap_or(f64::NAN);
        if sep == ":" && bare_unit == Some("hv") {
            return Some(done(b / a, "hv", None, None));
        }
        return Some(if b != 0.0 { done(a / b, "riserun", None, None) } else { fail("number") });
    }
    None
}

fn parse_abs(s: &str, kind: &str, bare_unit: Option<&str>) -> Parsed {
    if kind == "length"
        && (s.contains('\'') || s.contains('"'))
        && let Some(v) = feet_inches(s)
    {
        return done(to_base(v, "in"), "ft-in", Some(v), Some("in"));
    }
    if kind == "length" {
        static R: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
        let re = R.get_or_init(|| crate::js::js_regex("^(.+?)\\s*(?:ft|foot|feet)\\s*(.+?)\\s*(?:in|inch|inches)$", true));
        if let Some(m) = crate::js::exec(re.as_ref(), s) {
            let f = m.get(1).and_then(Option::as_deref).and_then(read_number);
            let i = m.get(2).and_then(Option::as_deref).and_then(read_number);
            if let (Some(f), Some(i)) = (f, i) {
                return done(to_base(f * 12.0 + i, "in"), "ft-in", Some(f * 12.0 + i), Some("in"));
            }
        }
    }
    if kind == "angle"
        && crate::js::test(re!(r#"['"]|°\s*\d|\d\s*d\s*\d|\d\s*d$"#, i), s)
        && let Some(v) = dms(s)
    {
        return done(to_base(v, "deg"), "dms", Some(v), Some("deg"));
    }
    if kind == "slope"
        && let Some(v) = slope(s, bare_unit)
    {
        return v;
    }
    static R: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    let re = R.get_or_init(|| {
        crate::js::js_regex(&format!("^({NUM}(?:(?:\\s+|\\s*-\\s*)\\d+\\s*/\\s*\\d+)?|\\d+\\s*/\\s*\\d+)\\s*(.*)$"), false)
    });
    let Some(m) = crate::js::exec(re.as_ref(), s) else { return fail("number") };
    let Some(n) = m.get(1).and_then(Option::as_deref).and_then(read_number) else { return fail("number") };
    let mark = m.get(2).and_then(Option::as_deref).unwrap_or("").trim();
    if mark.is_empty() {
        let Some(bu) = bare_unit else { return fail("bare") };
        let Some(u) = unit(bu).filter(|u| u.kind == kind) else { return fail("bare") };
        let b = u.bare.unwrap_or(bu);
        return done(to_base(n, b), bu, Some(n), Some(b));
    }
    let Some(id) = unit_of_mark(mark, kind) else { return fail("unit") };
    done(to_base(n, &id), &id, Some(n), Some(&id))
}

/// A typed value of a kind → `{ ok: true, value (base), unit, amount, per }` | `{ ok: false, code }`.
pub fn parse(text: &str, kind: &str, bare_unit: Option<&str>) -> Parsed {
    let s = clean(text);
    if s.is_empty() {
        return fail("empty");
    }
    let mut sign = 1.0;
    let mut body = s.as_str();
    if body.starts_with('-') || body.starts_with('+') {
        if body.starts_with('-') {
            sign = -1.0;
        }
        body = body.get(1..).unwrap_or("").trim();
    }
    if body.is_empty() {
        return fail("number");
    }
    let r = parse_abs(body, kind, bare_unit);
    match r {
        Parsed::Ok { value, unit: id, amount, per } if sign < 0.0 => {
            let amount = -amount;
            let value = if unit(&per).is_some_and(|u| u.pre != 0.0) { to_base(amount, &per) } else { -value };
            Parsed::Ok { value, unit: id, amount, per }
        }
        other => other,
    }
}

/// `parse()`, with the value in unit `to` (same kind) and one rounding.
pub fn parse_to(text: &str, kind: &str, to: &str, bare_unit: Option<&str>) -> Parsed {
    match parse(text, kind, bare_unit) {
        Parsed::Ok { value, unit, amount, per } => {
            let v = if kind == "slope" { from_base(value, to) } else { convert(amount, &per, to) };
            Parsed::Ok { value: v, unit, amount, per }
        }
        other => other,
    }
}

fn num(v: f64, dec: usize, trim: bool) -> String {
    let r = crate::js::round_fixed(v, dec);
    let r = if r == 0.0 { 0.0 } else { r };
    let mut s = crate::js::to_fixed(r, dec);
    if trim && s.contains('.') {
        s = crate::js::replace(re!(r"\.?0+$"), &s, "", true);
    }
    s
}

/// `format(value, id, { dec, den, mark, trim })`.
pub fn format(value: f64, id: &str, dec: Option<usize>, den: f64, mark: bool, trim: bool) -> String {
    let Some(u) = unit(id) else { return String::new() };
    if !value.is_finite() {
        return String::new();
    }
    let d = dec.unwrap_or(u.dec);
    if id == "ft-in" {
        let neg = value < 0.0;
        let mut n = crate::js::round(from_base(value, "in").abs() * den);
        let ft = (n / (12.0 * den)).floor();
        n -= ft * 12.0 * den;
        let inch = (n / den).floor();
        let mut fn_ = n - inch * den;
        let mut fd = den;
        while fn_ != 0.0 && fn_ % 2.0 == 0.0 && fd % 2.0 == 0.0 {
            fn_ /= 2.0;
            fd /= 2.0;
        }
        let zero = ft == 0.0 && inch == 0.0 && fn_ == 0.0;
        let mut out = String::new();
        if neg && !zero {
            out.push('-');
        }
        out.push_str(&crate::js::num_to_string(ft));
        out.push_str("'-");
        out.push_str(&crate::js::num_to_string(inch));
        if fn_ != 0.0 {
            out.push(' ');
            out.push_str(&crate::js::num_to_string(fn_));
            out.push('/');
            out.push_str(&crate::js::num_to_string(fd));
        }
        out.push('"');
        return out;
    }
    if id == "dms" {
        let neg = value < 0.0;
        let p = 10f64.powi(i32::try_from(d).unwrap_or(0));
        let mut t = crate::js::round(from_base(value, "deg").abs() * 3600.0 * p);
        let dg = (t / (3600.0 * p)).floor();
        t -= dg * 3600.0 * p;
        let mi = (t / (60.0 * p)).floor();
        t -= mi * 60.0 * p;
        let sec = crate::js::to_fixed(t / p, d);
        let nonzero = dg != 0.0 || mi != 0.0 || str_to_number(&sec) != 0.0;
        let mut out = String::new();
        if neg && nonzero {
            out.push('-');
        }
        out.push_str(&crate::js::num_to_string(dg));
        out.push('°');
        out.push_str(&crate::js::pad_start(&crate::js::num_to_string(mi), 2, '0'));
        out.push('\'');
        out.push_str(&crate::js::pad_start(&sec, if d > 0 { 3 + d } else { 2 }, '0'));
        out.push('"');
        return out;
    }
    if id == "hv" {
        return if value == 0.0 { "∞:1".to_string() } else { format!("{}:1", num(1.0 / value, d, trim)) };
    }
    if id == "riserun" {
        return if value.abs() >= 1.0 || value == 0.0 {
            format!("{}:1", num(value, d, trim))
        } else {
            format!("1:{}", num(1.0 / value, d, trim))
        };
    }
    let v = from_base(value, id);
    let s = num(v, d, trim);
    if !mark {
        return s;
    }
    if id == "pct" || id == "deg" || (u.kind == "temperature" && u.mark.starts_with('°')) {
        format!("{s}{}", u.mark)
    } else {
        format!("{s} {}", u.mark)
    }
}

/// The unit's name in the page's language: `shell.units.<id>` when the words are there, else the mark.
pub fn unit_name_with(id: &str, tr: Option<&dyn Fn(&str) -> Option<String>>) -> String {
    let Some(u) = unit(id) else { return id.to_string() };
    let key = format!("shell.units.{id}");
    if let Some(tr) = tr
        && let Some(w) = tr(&key)
        && w != key
    {
        return w;
    }
    if crate::i18n::has(&key) {
        let w = crate::i18n::t(&key, &[]);
        if w != key {
            return w;
        }
    }
    u.mark.to_string()
}
/// `unitName(id)` in CivilCraft's catalog (or the mark).
pub fn unit_name(id: &str) -> String {
    unit_name_with(id, None)
}

/// DWG / DXF `$INSUNITS` ↔ a length unit.
pub fn by_insunits(code: f64) -> Option<&'static str> {
    let c = crate::js::int32(code);
    UNITS.iter().find(|u| u.kind == "length" && u.ins.map(f64::from) == Some(c)).map(|u| u.id)
}
/// `insunitsOf(id)`.
pub fn insunits_of(id: &str) -> f64 {
    unit(id).and_then(|u| u.ins).map_or(0.0, f64::from)
}

//! unit-table.js — the one table of units every CadCraft app uses (0.7 UNITS; canonical in lib/units/, copied into
//! each app's dev/). No DOM. Kinds and their base unit (every value is held in the base unit): length metre, area
//! square metre, volume cubic metre, mass kilogram, temperature kelvin, angle radian, slope grade (rise / run).
//!
//! Exact factors: each unit's size is a fraction n / d of the base (× π for degrees and gons). The marks (what can be
//! typed after a number), the mixed forms (feet and inches, degrees-minutes-seconds, percent, H:V, rise:run), the
//! one-rounding conversions and the format rules follow `unit-table.js` function for function; the JavaScript's
//! `toFixed` / `Math.round` / `Math.hypot` come from [`crate::js`].
//!
//!   [`units`] · [`unit`] · [`units_of`] · [`factor`] · [`exact`] · [`convert`] · [`to_base`] / [`from_base`] ·
//!   [`parse`] / [`parse_to`] · [`format`] · [`unit_name`] · [`by_insunits`] / [`insunits_of`]

use crate::js;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Length,
    Area,
    Volume,
    Mass,
    Temperature,
    Angle,
    Slope,
}

impl Kind {
    /// `KINDS`: every kind, in list order.
    pub const ALL: [Kind; 7] = [Kind::Length, Kind::Area, Kind::Volume, Kind::Mass, Kind::Temperature, Kind::Angle, Kind::Slope];
    /// The kind's name as the JS uses it.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Length => "length",
            Kind::Area => "area",
            Kind::Volume => "volume",
            Kind::Mass => "mass",
            Kind::Temperature => "temperature",
            Kind::Angle => "angle",
            Kind::Slope => "slope",
        }
    }
    /// A kind by its name.
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// One row of `UNITS`.
#[derive(Clone, Debug)]
pub struct Unit {
    pub id: &'static str,
    pub kind: Kind,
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
    pub marks: Vec<String>,
}

/// The row table: `[id, kind, mark, n, d, extra]`. `extra` fields left out take the defaults of [`R0`].
struct Row {
    id: &'static str,
    kind: Kind,
    mark: &'static str,
    n: f64,
    d: f64,
    on: bool,
    dec: usize,
    pi: bool,
    ins: i32,
    sys: &'static str,
    pre: f64,
    bare: Option<&'static str>,
    src: &'static str,
    cs: bool,
    marks: &'static [&'static str],
    sq: Option<&'static str>,
    cu: Option<&'static str>,
}

const R0: Row = Row {
    id: "",
    kind: Kind::Length,
    mark: "",
    n: 1.0,
    d: 1.0,
    on: false,
    dec: 2,
    pi: false,
    ins: 0,
    sys: "any",
    pre: 0.0,
    bare: None,
    src: "",
    cs: false,
    marks: &[],
    sq: None,
    cu: None,
};

static ROWS: &[Row] = &[
    Row {
        id: "nm",
        kind: Kind::Length,
        mark: "nm",
        n: 1.0,
        d: 1000000000.0,
        dec: 0,
        ins: 12,
        sys: "metric",
        marks: &["nanometre", "nanometres", "nanometer", "nanometers"],
        src: "SI prefix nano 10^-9 (SI Brochure, 9th ed.)",
        ..R0
    },
    Row {
        id: "um",
        kind: Kind::Length,
        mark: "µm",
        n: 1.0,
        d: 1000000.0,
        on: true,
        dec: 1,
        ins: 13,
        sys: "metric",
        marks: &["μm", "um", "micron", "microns", "micrometre", "micrometres", "micrometer", "micrometers"],
        src: "SI prefix micro 10^-6",
        ..R0
    },
    Row {
        id: "mm",
        kind: Kind::Length,
        mark: "mm",
        n: 1.0,
        d: 1000.0,
        on: true,
        dec: 1,
        ins: 4,
        sys: "metric",
        marks: &["millimetre", "millimetres", "millimeter", "millimeters"],
        src: "SI prefix milli 10^-3",
        ..R0
    },
    Row {
        id: "cm",
        kind: Kind::Length,
        mark: "cm",
        n: 1.0,
        d: 100.0,
        on: true,
        ins: 5,
        sys: "metric",
        marks: &["centimetre", "centimetres", "centimeter", "centimeters"],
        src: "SI prefix centi 10^-2",
        ..R0
    },
    Row {
        id: "dm",
        kind: Kind::Length,
        mark: "dm",
        n: 1.0,
        d: 10.0,
        ins: 14,
        sys: "metric",
        marks: &["decimetre", "decimetres", "decimeter", "decimeters"],
        src: "SI prefix deci 10^-1",
        ..R0
    },
    Row {
        id: "m",
        kind: Kind::Length,
        mark: "m",
        n: 1.0,
        d: 1.0,
        on: true,
        dec: 3,
        ins: 6,
        sys: "metric",
        marks: &["metre", "metres", "meter", "meters"],
        src: "SI base unit",
        ..R0
    },
    Row {
        id: "dam",
        kind: Kind::Length,
        mark: "dam",
        n: 10.0,
        d: 1.0,
        dec: 3,
        ins: 15,
        sys: "metric",
        marks: &["decametre", "decametres", "decameter", "decameters"],
        src: "SI prefix deca 10^1",
        ..R0
    },
    Row {
        id: "hm",
        kind: Kind::Length,
        mark: "hm",
        n: 100.0,
        d: 1.0,
        dec: 3,
        ins: 16,
        sys: "metric",
        marks: &["hectometre", "hectometres", "hectometer", "hectometers"],
        src: "SI prefix hecto 10^2",
        ..R0
    },
    Row {
        id: "km",
        kind: Kind::Length,
        mark: "km",
        n: 1000.0,
        d: 1.0,
        on: true,
        dec: 3,
        ins: 7,
        sys: "metric",
        marks: &["kilometre", "kilometres", "kilometer", "kilometers"],
        src: "SI prefix kilo 10^3",
        ..R0
    },
    Row {
        id: "mil",
        kind: Kind::Length,
        mark: "mil",
        n: 254.0,
        d: 10000000.0,
        on: true,
        dec: 1,
        ins: 9,
        sys: "imperial",
        marks: &["mils", "thou"],
        src: "1/1000 in",
        ..R0
    },
    Row {
        id: "in",
        kind: Kind::Length,
        mark: "in",
        n: 254.0,
        d: 10000.0,
        on: true,
        dec: 3,
        ins: 1,
        sys: "imperial",
        marks: &["\"", "inch", "inches"],
        src: "25.4 mm exactly (International Yard and Pound Agreement, 1959)",
        ..R0
    },
    Row {
        id: "ft",
        kind: Kind::Length,
        mark: "ft",
        n: 3048.0,
        d: 10000.0,
        on: true,
        ins: 2,
        sys: "imperial",
        marks: &["'", "foot", "feet"],
        src: "12 in = 0.3048 m (1959)",
        ..R0
    },
    Row {
        id: "ft-in",
        kind: Kind::Length,
        mark: "ft-in",
        n: 3048.0,
        d: 10000.0,
        on: true,
        dec: 0,
        sys: "imperial",
        bare: Some("in"),
        src: "feet and inches (the international foot): 12'-6 1/2\"",
        ..R0
    },
    Row {
        id: "usft",
        kind: Kind::Length,
        mark: "US ft",
        n: 1200.0,
        d: 3937.0,
        on: true,
        ins: 21,
        sys: "us",
        marks: &[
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
        src: "1200/3937 m (Mendenhall Order, 1893; kept for surveys, Federal Register 85 FR 62698)",
        ..R0
    },
    Row {
        id: "yd",
        kind: Kind::Length,
        mark: "yd",
        n: 9144.0,
        d: 10000.0,
        on: true,
        ins: 10,
        sys: "imperial",
        marks: &["yard", "yards"],
        src: "0.9144 m exactly (1959) = 3 ft",
        ..R0
    },
    Row {
        id: "rod",
        kind: Kind::Length,
        mark: "rd",
        n: 50292.0,
        d: 10000.0,
        sys: "imperial",
        marks: &["rod", "rods", "pole", "perch"],
        src: "16.5 ft (NIST Handbook 44, 2023, App. C)",
        ..R0
    },
    Row {
        id: "link",
        kind: Kind::Length,
        mark: "li",
        n: 201168.0,
        d: 1000000.0,
        sys: "imperial",
        marks: &["lk", "link", "links"],
        src: "0.66 ft = 1/100 chain (NIST HB 44 App. C)",
        ..R0
    },
    Row {
        id: "chain",
        kind: Kind::Length,
        mark: "ch",
        n: 201168.0,
        d: 10000.0,
        sys: "imperial",
        marks: &["chain", "chains"],
        src: "66 ft = 4 rods (NIST HB 44 App. C)",
        ..R0
    },
    Row {
        id: "fur",
        kind: Kind::Length,
        mark: "fur",
        n: 201168.0,
        d: 1000.0,
        dec: 3,
        sys: "imperial",
        marks: &["furlong", "furlongs"],
        src: "660 ft = 10 chains (NIST HB 44 App. C)",
        ..R0
    },
    Row {
        id: "mi",
        kind: Kind::Length,
        mark: "mi",
        n: 1609344.0,
        d: 1000.0,
        on: true,
        dec: 3,
        ins: 3,
        sys: "imperial",
        marks: &["mile", "miles"],
        src: "5280 ft = 1609.344 m",
        ..R0
    },
    Row {
        id: "usmi",
        kind: Kind::Length,
        mark: "US mi",
        n: 6336000.0,
        d: 3937.0,
        dec: 3,
        ins: 24,
        sys: "us",
        marks: &["usmi", "mi US", "US survey mi", "US survey mile", "US survey miles", "survey mi", "survey mile", "survey miles"],
        src: "5280 US survey ft",
        ..R0
    },
    Row {
        id: "nmi",
        kind: Kind::Length,
        mark: "nmi",
        n: 1852.0,
        d: 1.0,
        dec: 3,
        sys: "nautical",
        cs: true,
        marks: &["NM", "n mile", "nautical mile", "nautical miles"],
        src: "1852 m exactly (International Hydrographic Conference, 1929; NIST SP 811)",
        ..R0
    },
    Row {
        id: "fathom",
        kind: Kind::Length,
        mark: "ftm",
        n: 18288.0,
        d: 10000.0,
        sys: "imperial",
        marks: &["fathom", "fathoms"],
        src: "6 ft = 2 yd (NIST HB 44 App. C)",
        ..R0
    },
    Row {
        id: "pt",
        kind: Kind::Length,
        mark: "pt",
        n: 254.0,
        d: 720000.0,
        dec: 1,
        marks: &["point", "points"],
        src: "1/72 in (the desktop / PDF point)",
        ..R0
    },
    Row { id: "pc", kind: Kind::Length, mark: "pc", n: 254.0, d: 60000.0, marks: &["pica", "picas"], src: "12 points = 1/6 in", ..R0 },
    Row {
        id: "mm2", kind: Kind::Area, mark: "mm²", n: 1.0, d: 1000000.0, dec: 0, sys: "metric", sq: Some("mm"), src: "(10^-3 m)^2", ..R0
    },
    Row { id: "cm2", kind: Kind::Area, mark: "cm²", n: 1.0, d: 10000.0, dec: 1, sys: "metric", sq: Some("cm"), src: "(10^-2 m)^2", ..R0 },
    Row {
        id: "m2",
        kind: Kind::Area,
        mark: "m²",
        n: 1.0,
        d: 1.0,
        on: true,
        sys: "metric",
        marks: &["sqm"],
        sq: Some("m"),
        src: "SI derived unit",
        ..R0
    },
    Row {
        id: "are",
        kind: Kind::Area,
        mark: "a",
        n: 100.0,
        d: 1.0,
        sys: "metric",
        marks: &["are", "ares"],
        src: "100 m² (SI Brochure, Table 8)",
        ..R0
    },
    Row {
        id: "ha",
        kind: Kind::Area,
        mark: "ha",
        n: 10000.0,
        d: 1.0,
        on: true,
        dec: 3,
        sys: "metric",
        marks: &["hectare", "hectares"],
        src: "100 a = 10^4 m² (SI Brochure, Table 8)",
        ..R0
    },
    Row { id: "km2", kind: Kind::Area, mark: "km²", n: 1000000.0, d: 1.0, dec: 4, sys: "metric", sq: Some("km"), src: "(10^3 m)^2", ..R0 },
    Row {
        id: "in2",
        kind: Kind::Area,
        mark: "in²",
        n: 16129.0,
        d: 25000000.0,
        dec: 1,
        sys: "imperial",
        marks: &["sqin"],
        sq: Some("in"),
        src: "(0.0254 m)^2 = 0.00064516 m²",
        ..R0
    },
    Row {
        id: "ft2",
        kind: Kind::Area,
        mark: "ft²",
        n: 9290304.0,
        d: 100000000.0,
        on: true,
        dec: 1,
        sys: "imperial",
        marks: &["sqft", "SF", "sf"],
        sq: Some("ft"),
        src: "(0.3048 m)^2 = 0.09290304 m²",
        ..R0
    },
    Row {
        id: "yd2",
        kind: Kind::Area,
        mark: "yd²",
        n: 52257960.0,
        d: 62500000.0,
        on: true,
        sys: "imperial",
        marks: &["sqyd", "SY", "sy"],
        sq: Some("yd"),
        src: "9 ft² = 0.83612736 m²",
        ..R0
    },
    Row {
        id: "square",
        kind: Kind::Area,
        mark: "sq",
        n: 9290304.0,
        d: 1000000.0,
        on: true,
        sys: "imperial",
        marks: &["SQ", "square", "squares"],
        src: "100 ft² (roofing)",
        ..R0
    },
    Row {
        id: "rood",
        kind: Kind::Area,
        mark: "ro",
        n: 10117141056.0,
        d: 10000000.0,
        dec: 3,
        sys: "imperial",
        marks: &["rood", "roods"],
        src: "1/4 acre = 1210 yd²",
        ..R0
    },
    Row {
        id: "acre",
        kind: Kind::Area,
        mark: "ac",
        n: 40468564224.0,
        d: 10000000.0,
        on: true,
        dec: 3,
        sys: "imperial",
        marks: &["acre", "acres"],
        src: "43 560 ft² = 10 square chains (international foot)",
        ..R0
    },
    Row {
        id: "mi2",
        kind: Kind::Area,
        mark: "mi²",
        n: 2589988110336.0,
        d: 1000000.0,
        dec: 4,
        sys: "imperial",
        marks: &["sqmi"],
        sq: Some("mi"),
        src: "640 acres = (1609.344 m)^2",
        ..R0
    },
    Row {
        id: "mm3",
        kind: Kind::Volume,
        mark: "mm³",
        n: 1.0,
        d: 1000000000.0,
        dec: 0,
        sys: "metric",
        cu: Some("mm"),
        src: "(10^-3 m)^3",
        ..R0
    },
    Row {
        id: "cm3",
        kind: Kind::Volume,
        mark: "cm³",
        n: 1.0,
        d: 1000000.0,
        dec: 1,
        sys: "metric",
        marks: &["cc", "ccm"],
        cu: Some("cm"),
        src: "(10^-2 m)^3",
        ..R0
    },
    Row {
        id: "ml",
        kind: Kind::Volume,
        mark: "mL",
        n: 1.0,
        d: 1000000.0,
        dec: 0,
        sys: "metric",
        marks: &["ml", "millilitre", "millilitres", "milliliter", "milliliters"],
        src: "1 cm³ (CGPM 1964)",
        ..R0
    },
    Row {
        id: "l",
        kind: Kind::Volume,
        mark: "L",
        n: 1.0,
        d: 1000.0,
        on: true,
        sys: "metric",
        marks: &["l", "litre", "litres", "liter", "liters"],
        src: "1 dm³ (CGPM 1964)",
        ..R0
    },
    Row {
        id: "m3",
        kind: Kind::Volume,
        mark: "m³",
        n: 1.0,
        d: 1.0,
        on: true,
        dec: 3,
        sys: "metric",
        cu: Some("m"),
        src: "SI derived unit",
        ..R0
    },
    Row {
        id: "in3",
        kind: Kind::Volume,
        mark: "in³",
        n: 2048383.0,
        d: 125000000000.0,
        dec: 1,
        sys: "imperial",
        cu: Some("in"),
        src: "(0.0254 m)^3 = 16.387064 cm³",
        ..R0
    },
    Row {
        id: "ft3",
        kind: Kind::Volume,
        mark: "ft³",
        n: 3539605824.0,
        d: 125000000000.0,
        on: true,
        sys: "imperial",
        marks: &["CF", "cf"],
        cu: Some("ft"),
        src: "(0.3048 m)^3 = 0.028316846592 m³",
        ..R0
    },
    Row {
        id: "yd3",
        kind: Kind::Volume,
        mark: "yd³",
        n: 95569357248.0,
        d: 125000000000.0,
        on: true,
        sys: "imperial",
        marks: &["CY", "cy", "cubic yards"],
        cu: Some("yd"),
        src: "27 ft³ = 0.764554857984 m³",
        ..R0
    },
    Row {
        id: "gal",
        kind: Kind::Volume,
        mark: "US gal",
        n: 473176473.0,
        d: 125000000000.0,
        on: true,
        sys: "us",
        marks: &["gal", "USgal", "gallon", "gallons", "US gallon", "US gallons"],
        src: "231 in³ (US liquid gallon) = 3.785411784 L",
        ..R0
    },
    Row {
        id: "impgal",
        kind: Kind::Volume,
        mark: "imp gal",
        n: 454609.0,
        d: 100000000.0,
        sys: "imperial",
        marks: &["impgal", "UK gal", "imperial gallon", "imperial gallons"],
        src: "4.54609 L exactly (UK Weights and Measures Act 1985)",
        ..R0
    },
    Row {
        id: "bf",
        kind: Kind::Volume,
        mark: "FBM",
        n: 294967152.0,
        d: 125000000000.0,
        dec: 1,
        sys: "us",
        marks: &["fbm", "BF", "bf", "bd ft", "bdft", "board foot", "board feet"],
        src: "144 in³ (1 ft × 1 ft × 1 in)",
        ..R0
    },
    Row {
        id: "acft",
        kind: Kind::Volume,
        mark: "ac-ft",
        n: 15418522969344.0,
        d: 12500000000.0,
        dec: 3,
        sys: "us",
        marks: &["ac ft", "acre-ft", "acre-foot", "acre-feet", "AF", "af"],
        src: "43 560 ft³ (an acre one foot deep)",
        ..R0
    },
    Row {
        id: "mg",
        kind: Kind::Mass,
        mark: "mg",
        n: 1.0,
        d: 1000000.0,
        dec: 1,
        sys: "metric",
        marks: &["milligram", "milligrams"],
        src: "SI prefix milli of the gram, 10^-6 kg",
        ..R0
    },
    Row {
        id: "g",
        kind: Kind::Mass,
        mark: "g",
        n: 1.0,
        d: 1000.0,
        on: true,
        dec: 1,
        sys: "metric",
        marks: &["gram", "grams", "gm"],
        src: "1/1000 kg (SI)",
        ..R0
    },
    Row {
        id: "kg",
        kind: Kind::Mass,
        mark: "kg",
        n: 1.0,
        d: 1.0,
        on: true,
        sys: "metric",
        marks: &["kilogram", "kilograms", "kilo", "kilos", "kgs"],
        src: "SI base unit",
        ..R0
    },
    Row {
        id: "tonne",
        kind: Kind::Mass,
        mark: "t",
        n: 1000.0,
        d: 1.0,
        on: true,
        dec: 3,
        sys: "metric",
        marks: &["tonne", "tonnes", "metric ton", "metric tons", "mt"],
        src: "1000 kg (SI Brochure, Table 8)",
        ..R0
    },
    Row {
        id: "oz",
        kind: Kind::Mass,
        mark: "oz",
        n: 28349523125.0,
        d: 1000000000000.0,
        on: true,
        sys: "imperial",
        marks: &["ounce", "ounces"],
        src: "1/16 lb (avoirdupois)",
        ..R0
    },
    Row {
        id: "lb",
        kind: Kind::Mass,
        mark: "lb",
        n: 45359237.0,
        d: 100000000.0,
        on: true,
        sys: "imperial",
        marks: &["lbs", "pound", "pounds", "#"],
        src: "0.45359237 kg exactly (International Yard and Pound Agreement, 1959)",
        ..R0
    },
    Row {
        id: "ton",
        kind: Kind::Mass,
        mark: "ton",
        n: 90718474.0,
        d: 100000.0,
        on: true,
        dec: 3,
        sys: "us",
        marks: &["tons", "short ton", "short tons", "US ton", "US tons", "tn"],
        src: "2000 lb (US short ton, NIST Handbook 44 App. C)",
        ..R0
    },
    Row {
        id: "lton",
        kind: Kind::Mass,
        mark: "long ton",
        n: 10160469088.0,
        d: 10000000.0,
        dec: 3,
        sys: "imperial",
        marks: &["long ton", "long tons", "UK ton", "UK tons", "imperial ton", "imperial tons"],
        src: "2240 lb (UK long ton, NIST Handbook 44 App. C)",
        ..R0
    },
    Row {
        id: "kelvin",
        kind: Kind::Temperature,
        mark: "K",
        n: 1.0,
        d: 1.0,
        sys: "metric",
        cs: true,
        marks: &["kelvin", "kelvins"],
        src: "SI base unit",
        ..R0
    },
    Row {
        id: "degc",
        kind: Kind::Temperature,
        mark: "°C",
        n: 1.0,
        d: 1.0,
        on: true,
        dec: 1,
        sys: "metric",
        pre: 273.15,
        marks: &["C", "degC", "deg C", "℃", "celsius", "centigrade", "degrees C", "degrees celsius"],
        src: "K − 273.15 (SI Brochure, 9th ed.)",
        ..R0
    },
    Row {
        id: "degf",
        kind: Kind::Temperature,
        mark: "°F",
        n: 5.0,
        d: 9.0,
        on: true,
        dec: 1,
        sys: "us",
        pre: 459.67,
        marks: &["F", "degF", "deg F", "℉", "fahrenheit", "degrees F", "degrees fahrenheit"],
        src: "(°F + 459.67) × 5/9 K",
        ..R0
    },
    Row {
        id: "degr",
        kind: Kind::Temperature,
        mark: "°R",
        n: 5.0,
        d: 9.0,
        dec: 1,
        sys: "us",
        marks: &["R", "degR", "deg R", "rankine"],
        src: "5/9 K, zero at absolute zero",
        ..R0
    },
    Row {
        id: "deg",
        kind: Kind::Angle,
        mark: "°",
        n: 1.0,
        d: 180.0,
        on: true,
        pi: true,
        marks: &["deg", "degree", "degrees"],
        src: "π/180 rad",
        ..R0
    },
    Row {
        id: "dms",
        kind: Kind::Angle,
        mark: "°'\"",
        n: 1.0,
        d: 180.0,
        on: true,
        dec: 0,
        pi: true,
        bare: Some("deg"),
        src: "degrees, minutes (1/60°) and seconds (1/3600°)",
        ..R0
    },
    Row {
        id: "gon",
        kind: Kind::Angle,
        mark: "gon",
        n: 1.0,
        d: 200.0,
        dec: 3,
        pi: true,
        marks: &["gons", "grad", "grads", "g", "ᵍ"],
        src: "π/200 rad (ISO 80000-3)",
        ..R0
    },
    Row {
        id: "rad",
        kind: Kind::Angle,
        mark: "rad",
        n: 1.0,
        d: 1.0,
        on: true,
        dec: 4,
        marks: &["radian", "radians"],
        src: "SI derived unit",
        ..R0
    },
    Row { id: "pct", kind: Kind::Slope, mark: "%", n: 1.0, d: 100.0, on: true, src: "rise / run × 100", ..R0 },
    Row { id: "hv", kind: Kind::Slope, mark: "H:V", n: 1.0, d: 1.0, on: true, src: "run : rise (3:1 = 3 across for 1 up)", ..R0 },
    Row { id: "riserun", kind: Kind::Slope, mark: "rise:run", n: 1.0, d: 1.0, src: "rise : run (1:3, 2:1, a roof pitch 6:12)", ..R0 },
];

fn build() -> Vec<Unit> {
    let mut out = Vec::with_capacity(ROWS.len());
    for r in ROWS {
        let mut marks: Vec<String> = Vec::new();
        marks.push(r.mark.to_string());
        for m in r.marks {
            marks.push((*m).to_string());
        }
        if let Some(sq) = r.sq {
            marks.push(format!("{sq}2"));
            marks.push(format!("{sq}^2"));
            marks.push(format!("sq {sq}"));
            marks.push(format!("sq. {sq}"));
            marks.push(format!("square {sq}"));
        }
        if let Some(cu) = r.cu {
            marks.push(format!("{cu}3"));
            marks.push(format!("{cu}^3"));
            marks.push(format!("cu {cu}"));
            marks.push(format!("cu. {cu}"));
            marks.push(format!("cubic {cu}"));
        }
        let factor = (if r.pi { PI } else { 1.0 }) * r.n / r.d;
        out.push(Unit {
            id: r.id,
            kind: r.kind,
            mark: r.mark,
            n: r.n,
            d: r.d,
            pi: r.pi,
            factor,
            on: r.on,
            dec: r.dec,
            ins: if r.ins == 0 { None } else { Some(r.ins) },
            sys: r.sys,
            pre: r.pre,
            bare: r.bare,
            src: r.src,
            cs: r.cs,
            marks,
        });
    }
    out
}

/// `UNITS`.
pub fn units() -> &'static [Unit] {
    static U: OnceLock<Vec<Unit>> = OnceLock::new();
    U.get_or_init(build)
}

/// `unit(id)`: a row, or none.
pub fn unit(id: &str) -> Option<&'static Unit> {
    units().iter().find(|u| u.id == id)
}

/// `unitsOf(kind)`: the rows of a kind, in table order.
pub fn units_of(kind: Kind) -> Vec<&'static Unit> {
    units().iter().filter(|u| u.kind == kind).collect()
}

/// `factor(id)`: base units in one (NaN when there is no such unit).
pub fn factor(id: &str) -> f64 {
    unit(id).map_or(f64::NAN, |u| u.factor)
}

/// `exact(id)`: the fraction `{ n, d, pi }` of a unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exact {
    pub n: f64,
    pub d: f64,
    pub pi: bool,
}

/// `exact(id)`.
pub fn exact(id: &str) -> Option<Exact> {
    unit(id).map(|u| Exact { n: u.n, d: u.d, pi: u.pi })
}

/// A value from one unit to another of the same kind (slopes: through the grade). NaN when they do not go together.
pub fn convert(v: f64, from: &str, to: &str) -> f64 {
    let (Some(a), Some(b)) = (unit(from), unit(to)) else { return f64::NAN };
    if a.kind != b.kind || !v.is_finite() {
        return f64::NAN;
    }
    if a.kind == Kind::Slope {
        return from_base(to_base(v, from), to);
    }
    if a.kind == Kind::Temperature {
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
    if u.pi { v * PI * u.n / u.d } else { v * u.n / u.d }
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
    if u.pi { v / PI * u.d / u.n } else { v * u.d / u.n }
}

/// An angle (radians) → a slope (grade).
pub fn angle_to_slope(rad: f64) -> f64 {
    js::tan(rad)
}

/// A slope (grade) → an angle (radians).
pub fn slope_to_angle(grade: f64) -> f64 {
    js::atan(grade)
}

// ---- marks ----

struct Marks {
    exact: HashMap<(Kind, String), &'static str>,
    lower: HashMap<(Kind, String), Vec<&'static str>>,
}

fn marks_table() -> &'static Marks {
    static M: OnceLock<Marks> = OnceLock::new();
    M.get_or_init(|| {
        let mut exact: HashMap<(Kind, String), &'static str> = HashMap::new();
        let mut lower: HashMap<(Kind, String), Vec<&'static str>> = HashMap::new();
        for u in units() {
            for m in &u.marks {
                let key = norm(m);
                exact.entry((u.kind, key.clone())).or_insert(u.id);
                let lk = key.to_lowercase();
                let set = lower.entry((u.kind, lk)).or_default();
                if !set.contains(&u.id) {
                    set.push(u.id);
                }
            }
        }
        Marks { exact, lower }
    })
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out
}

/// `norm(m)`: `String(m).replace(/\s+/g, ' ').replace(/\s*\.$/, '').trim()`.
fn norm(m: &str) -> String {
    let collapsed = collapse_ws(m);
    let stripped = match collapsed.strip_suffix('.') {
        Some(base) => base.trim_end_matches(|c: char| c.is_whitespace()),
        None => collapsed.as_str(),
    };
    stripped.trim().to_string()
}

/// The unit a mark names in a kind, or none ("nm" → nm, "NM" → nmi, "Nm" → none: it could be either).
pub fn unit_of_mark(mark: &str, kind: Kind) -> Option<&'static str> {
    let t = marks_table();
    let key = norm(mark);
    if let Some(id) = t.exact.get(&(kind, key.clone())) {
        return Some(id);
    }
    let set = t.lower.get(&(kind, key.to_lowercase()))?;
    if set.len() != 1 {
        return None;
    }
    let id = *set.first()?;
    // a case-sensitive unit only by its exact mark
    if unit(id).is_some_and(|u| u.cs) { None } else { Some(id) }
}

// ---- parse ----

/// The result of [`parse`]: the base value, the id of what was typed, the number in `per`.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub value: f64,
    pub unit: &'static str,
    pub amount: f64,
    pub per: &'static str,
}

/// The reason a text did not parse (the JS `code`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Nothing but spaces was given.
    Empty,
    /// A mark this kind does not have.
    Unit,
    /// Not a number in any form the table reads.
    Number,
    /// A bare number and no unit to read it in.
    Bare,
}

impl ParseError {
    pub fn code(self) -> &'static str {
        match self {
            ParseError::Empty => "empty",
            ParseError::Unit => "unit",
            ParseError::Number => "number",
            ParseError::Bare => "bare",
        }
    }
}

fn digits_at(c: &[char], i: usize) -> usize {
    c.iter().skip(i).take_while(|x| x.is_ascii_digit()).count()
}

fn ws_at(c: &[char], i: usize) -> usize {
    c.iter().skip(i).take_while(|x| x.is_whitespace()).count()
}

fn skip_ws(c: &[char], i: usize) -> usize {
    i.saturating_add(ws_at(c, i))
}

/// `NUM` at index `i`: `(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?`.
fn num_at(c: &[char], i: usize) -> Option<(f64, usize)> {
    let first = *c.get(i)?;
    let mut j = i;
    if first == '.' {
        j = j.saturating_add(1);
        let d = digits_at(c, j);
        if d == 0 {
            return None;
        }
        j = j.saturating_add(d);
    } else if first.is_ascii_digit() {
        let d = digits_at(c, j);
        j = j.saturating_add(d);
        if c.get(j) == Some(&'.') {
            let k = j.saturating_add(1);
            j = k.saturating_add(digits_at(c, k));
        }
    } else {
        return None;
    }
    if matches!(c.get(j), Some('e' | 'E')) {
        let mut k = j.saturating_add(1);
        if matches!(c.get(k), Some('+' | '-')) {
            k = k.saturating_add(1);
        }
        let d = digits_at(c, k);
        if d > 0 {
            j = k.saturating_add(d);
        }
    }
    let s: String = c.get(i..j)?.iter().collect();
    Some((js::str_num(&s), j))
}

/// `\d+(?:\.\d+)?` at index `i`.
fn dec_num_at(c: &[char], i: usize) -> Option<(f64, usize)> {
    let d = digits_at(c, i);
    if d == 0 {
        return None;
    }
    let mut j = i.saturating_add(d);
    if c.get(j) == Some(&'.') {
        let k = j.saturating_add(1);
        let d2 = digits_at(c, k);
        if d2 > 0 {
            j = k.saturating_add(d2);
        }
    }
    let s: String = c.get(i..j)?.iter().collect();
    Some((js::str_num(&s), j))
}

/// The mixed-fraction suffix `(?:\s+|\s*-\s*)(\d+)\s*/\s*(\d+)` at index `j`.
fn mixed_after(c: &[char], j: usize) -> Option<(f64, f64, usize)> {
    let try_from = |k: usize| -> Option<(f64, f64, usize)> {
        let d1 = digits_at(c, k);
        if d1 == 0 {
            return None;
        }
        let k1 = k.saturating_add(d1);
        let k2 = skip_ws(c, k1);
        if c.get(k2) != Some(&'/') {
            return None;
        }
        let k3 = skip_ws(c, k2.saturating_add(1));
        let d2 = digits_at(c, k3);
        if d2 == 0 {
            return None;
        }
        let end = k3.saturating_add(d2);
        let a: String = c.get(k..k1)?.iter().collect();
        let b: String = c.get(k3..end)?.iter().collect();
        Some((js::str_num(&a), js::str_num(&b), end))
    };
    let k = skip_ws(c, j);
    if k > j
        && let Some(r) = try_from(k)
    {
        return Some(r);
    }
    let k = skip_ws(c, j);
    if c.get(k) == Some(&'-') {
        let k2 = skip_ws(c, k.saturating_add(1));
        if let Some(r) = try_from(k2) {
            return Some(r);
        }
    }
    None
}

/// "6", "6.5", "6 1/2", "6-1/2", "1/2" → a number, else none.
pub fn read_number(s: &str) -> Option<f64> {
    let t: Vec<char> = s.trim().chars().collect();
    let n = t.len();
    if n == 0 {
        return None;
    }
    if let Some((num, j)) = num_at(&t, 0) {
        if j == n {
            return Some(num);
        }
        if let Some((a, b, k)) = mixed_after(&t, j)
            && k == n
        {
            if b == 0.0 {
                return None;
            }
            let num_text: String = t.get(..j)?.iter().collect();
            if num_text.contains(['.', 'e', 'E']) {
                return None;
            }
            return Some(num + a / b);
        }
    }
    // `^(\d+)\s*/\s*(\d+)$`
    let d1 = digits_at(&t, 0);
    if d1 == 0 {
        return None;
    }
    let i1 = skip_ws(&t, d1);
    if t.get(i1) != Some(&'/') {
        return None;
    }
    let i2 = skip_ws(&t, i1.saturating_add(1));
    let d2 = digits_at(&t, i2);
    if d2 == 0 {
        return None;
    }
    let end = i2.saturating_add(d2);
    if end != n {
        return None;
    }
    let a: String = t.get(..d1)?.iter().collect();
    let b: String = t.get(i2..end)?.iter().collect();
    if js::str_num(&b) == 0.0 { None } else { Some(js::str_num(&a) / js::str_num(&b)) }
}

/// `clean(text)`: typographic apostrophes and quotes to ASCII, `''` → `"`, dashes to `-`, spaces collapsed, trimmed.
fn clean(text: &str) -> String {
    let mut s: String = text
        .chars()
        .map(|c| match c {
            '′' | '’' | '‘' | '`' | '´' => '\'',
            '″' | '“' | '”' => '"',
            '−' | '–' | '—' => '-',
            other => other,
        })
        .collect();
    if s.contains("''") {
        s = s.replace("''", "\"");
    }
    collapse_ws(&s).trim().to_string()
}

fn fail(code: ParseError) -> Result<Parsed, ParseError> {
    Err(code)
}

/// `done(value, id, amount, per)`: the result when the value is finite.
fn done(value: f64, id: &'static str, amount: Option<f64>, per: Option<&'static str>) -> Result<Parsed, ParseError> {
    if !value.is_finite() {
        return fail(ParseError::Number);
    }
    let per = per.unwrap_or(id);
    Ok(Parsed { value, unit: id, amount: amount.unwrap_or_else(|| from_base(value, id)), per })
}

/// A typed value of a kind → the base value and the id of what was typed. A bare number is in `bare_unit`.
pub fn parse(text: &str, kind: Kind, bare_unit: Option<&str>) -> Result<Parsed, ParseError> {
    let s = clean(text);
    if s.is_empty() {
        return fail(ParseError::Empty);
    }
    let mut sign = 1.0;
    let mut s = s;
    if let Some(first) = s.chars().next()
        && (first == '-' || first == '+')
    {
        if first == '-' {
            sign = -1.0;
        }
        s = s.chars().skip(1).collect::<String>().trim().to_string();
    }
    if s.is_empty() {
        return fail(ParseError::Number);
    }
    let mut r = parse_abs(&s, kind, bare_unit)?;
    if sign < 0.0 {
        r.amount = -r.amount;
        // an offset scale (°C, °F) negates the amount, not the kelvin
        r.value = if unit(r.per).is_some_and(|u| u.pre != 0.0) { to_base(r.amount, r.per) } else { -r.value };
    }
    Ok(r)
}

/// [`parse`] with the value in unit `to` (same kind) and one rounding.
pub fn parse_to(text: &str, kind: Kind, to: &str, bare_unit: Option<&str>) -> Result<Parsed, ParseError> {
    let r = parse(text, kind, bare_unit)?;
    let value = if kind == Kind::Slope { from_base(r.value, to) } else { convert(r.amount, r.per, to) };
    Ok(Parsed { value, ..r })
}

fn parse_abs(s: &str, kind: Kind, bare_unit: Option<&str>) -> Result<Parsed, ParseError> {
    let c: Vec<char> = s.chars().collect();
    if kind == Kind::Length
        && (s.contains('\'') || s.contains('"'))
        && let Some(v) = feet_inches(s)
    {
        return done(to_base(v, "in"), "ft-in", Some(v), Some("in"));
    }
    if kind == Kind::Length
        && let Some((f, i)) = feet_word_form(&c)
    {
        return done(to_base(f * 12.0 + i, "in"), "ft-in", Some(f * 12.0 + i), Some("in"));
    }
    if kind == Kind::Angle
        && dms_trigger(&c)
        && let Some(v) = dms(&c)
    {
        return done(to_base(v, "deg"), "dms", Some(v), Some("deg"));
    }
    if kind == Kind::Slope
        && let Some(r) = slope(&c, bare_unit)
    {
        return r;
    }
    // a number and a mark
    let Some((_, num_end)) = num_at(&c, 0) else { return fail(ParseError::Number) };
    let end = match mixed_after(&c, num_end) {
        Some((_, _, k)) => k,
        None => num_end,
    };
    let m1: String = c.get(..end).map(|x| x.iter().collect()).unwrap_or_default();
    let Some(n) = read_number(&m1) else { return fail(ParseError::Number) };
    let rest: String = c.get(end..).map(|x| x.iter().collect()).unwrap_or_default();
    let mark = rest.trim();
    if mark.is_empty() {
        let Some(bu) = bare_unit else { return fail(ParseError::Bare) };
        let Some(u) = unit(bu) else { return fail(ParseError::Bare) };
        if u.kind != kind {
            return fail(ParseError::Bare);
        }
        let bu = u.id;
        let b = u.bare.unwrap_or(bu);
        return done(to_base(n, b), bu, Some(n), Some(b));
    }
    let Some(id) = unit_of_mark(mark, kind) else { return fail(ParseError::Unit) };
    done(to_base(n, id), id, Some(n), Some(id))
}

/// `s.replace(/\s*-\s*(?=\d+\s*\/)/g, ' ')`.
fn drop_fraction_hyphens(c: &[char]) -> Vec<char> {
    let mut r: Vec<char> = Vec::with_capacity(c.len());
    let mut i = 0usize;
    while i < c.len() {
        let k = skip_ws(c, i);
        if c.get(k) == Some(&'-') {
            let k2 = skip_ws(c, k.saturating_add(1));
            let d = digits_at(c, k2);
            let la = d > 0 && {
                let k3 = skip_ws(c, k2.saturating_add(d));
                c.get(k3) == Some(&'/')
            };
            if la {
                r.push(' ');
                i = k2;
                continue;
            }
        }
        if let Some(ch) = c.get(i) {
            r.push(*ch);
        }
        i = i.saturating_add(1);
    }
    r
}

fn is_ft_chars(ch: char) -> bool {
    ch.is_ascii_digit() || matches!(ch, '.' | '/' | ' ')
}

fn is_in_chars(ch: char) -> bool {
    ch.is_ascii_digit() || matches!(ch, '.' | '/' | ' ' | '-')
}

/// 12'  12'6"  12' 6 1/2"  12'-6-1/2"  12'-6  6"  6 1/2"  1/2" → inches, else none.
fn feet_inches(s: &str) -> Option<f64> {
    let orig: Vec<char> = s.chars().collect();
    if !orig.iter().any(|x| x.is_ascii_digit()) {
        return None;
    }
    let c = drop_fraction_hyphens(&orig);
    let apos = c.iter().position(|x| *x == '\'');
    if let Some(p) = apos {
        if c.iter().skip(p.saturating_add(1)).any(|x| *x == '\'') {
            return None;
        }
        let ft_part: Vec<char> = c.get(..p)?.to_vec();
        if ft_part.is_empty() || !ft_part.iter().copied().all(is_ft_chars) {
            return None;
        }
        let ft_text: String = ft_part.iter().collect();
        let ft = read_number(&ft_text)?;
        let rest: Vec<char> = c.get(p.saturating_add(1)..)?.to_vec();
        let mut k = skip_ws(&rest, 0);
        if rest.get(k) == Some(&'-') {
            k = skip_ws(&rest, k.saturating_add(1));
        }
        let rem: Vec<char> = rest.get(k..).unwrap_or(&[]).to_vec();
        let mut rem = rem;
        while rem.last().is_some_and(|x| x.is_whitespace()) {
            rem.pop();
        }
        if rem.last() == Some(&'"') {
            rem.pop();
            while rem.last().is_some_and(|x| x.is_whitespace()) {
                rem.pop();
            }
        }
        if !rem.iter().copied().all(is_in_chars) {
            return None;
        }
        let inch = if rem.is_empty() {
            0.0
        } else {
            let text: String = rem.iter().map(|x| if *x == '-' { ' ' } else { *x }).collect();
            read_number(&text)?
        };
        return Some(ft * 12.0 + inch);
    }
    // no feet part: the string must end with a quote
    if !s.ends_with('"') {
        return None;
    }
    let mut rem = c;
    rem.pop();
    let mut k = skip_ws(&rem, 0);
    if rem.get(k) == Some(&'-') {
        k = skip_ws(&rem, k.saturating_add(1));
    }
    let mut end = rem.len();
    while end > k && rem.get(end.saturating_sub(1)).is_some_and(|x| x.is_whitespace()) {
        end = end.saturating_sub(1);
    }
    if end <= k {
        return None;
    }
    let mid = rem.get(k..end)?;
    if !mid.iter().copied().all(is_in_chars) {
        return None;
    }
    let text: String = mid.iter().map(|x| if *x == '-' { ' ' } else { *x }).collect();
    let inch = read_number(&text)?;
    Some(inch)
}

/// A keyword of `list` at index `i` (case-insensitive), returning the end index of the first that matches.
fn keyword_at(c: &[char], i: usize, list: &[&str]) -> Option<usize> {
    for kw in list {
        let kc: Vec<char> = kw.chars().collect();
        let mut ok = true;
        for (n, ch) in kc.iter().enumerate() {
            match c.get(i.saturating_add(n)) {
                Some(x) if x.eq_ignore_ascii_case(ch) => {}
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            return Some(i.saturating_add(kc.len()));
        }
    }
    None
}

/// `/^(.+?)\s*(?:ft|foot|feet)\s*(.+?)\s*(?:in|inch|inches)$/i`.
fn feet_word_form(c: &[char]) -> Option<(f64, f64)> {
    let n = c.len();
    let mut i = 1usize;
    while i <= n {
        let k = skip_ws(c, i);
        if let Some(kw_end) = keyword_at(c, k, &["ft", "foot", "feet"]) {
            let k2 = skip_ws(c, kw_end);
            let mut m = k2.saturating_add(1);
            while m <= n {
                let k3 = skip_ws(c, m);
                if ["in", "inch", "inches"].iter().any(|kw| keyword_at(c, k3, &[*kw]) == Some(n)) {
                    let f_text: String = c.get(..i)?.iter().collect();
                    let i_text: String = c.get(k2..m)?.iter().collect();
                    let f = read_number(&f_text)?;
                    let inch = read_number(&i_text)?;
                    return Some((f, inch));
                }
                m = m.saturating_add(1);
            }
        }
        i = i.saturating_add(1);
    }
    None
}

/// The trigger of the DMS form: `/['"]|°\s*\d|\d\s*d\s*\d|\d\s*d$/i`.
fn dms_trigger(c: &[char]) -> bool {
    if c.iter().any(|x| *x == '\'' || *x == '"') {
        return true;
    }
    let mut i = 0usize;
    while let Some(ch) = c.get(i) {
        if *ch == '°' {
            let k = skip_ws(c, i.saturating_add(1));
            if c.get(k).is_some_and(|x| x.is_ascii_digit()) {
                return true;
            }
        }
        if ch.is_ascii_digit() {
            let k = skip_ws(c, i.saturating_add(1));
            if matches!(c.get(k), Some('d' | 'D')) {
                let k2 = skip_ws(c, k.saturating_add(1));
                if c.get(k2).is_some_and(|x| x.is_ascii_digit()) || k2 >= c.len() {
                    return true;
                }
            }
        }
        i = i.saturating_add(1);
    }
    false
}

/// 45°30'15"  45° 30'  45d30m15s  45° → degrees, else none.
fn dms(c: &[char]) -> Option<f64> {
    let (deg, mut i) = dec_num_at(c, 0)?;
    i = skip_ws(c, i);
    match c.get(i) {
        Some('°' | 'd' | 'D') => i = i.saturating_add(1),
        _ => return None,
    }
    i = skip_ws(c, i);
    let mut mi = 0.0;
    if let Some((v, j)) = dec_num_at(c, i) {
        let k = skip_ws(c, j);
        if matches!(c.get(k), Some('\'' | 'm' | 'M')) {
            mi = v;
            i = k.saturating_add(1);
        }
    }
    i = skip_ws(c, i);
    let mut se = 0.0;
    if let Some((v, j)) = dec_num_at(c, i) {
        let k = skip_ws(c, j);
        if matches!(c.get(k), Some('"' | 's' | 'S')) {
            se = v;
            i = k.saturating_add(1);
        }
    }
    i = skip_ws(c, i);
    if i != c.len() {
        return None;
    }
    if mi >= 60.0 || se >= 60.0 {
        return None;
    }
    Some(deg + mi / 60.0 + se / 3600.0)
}

/// 2%  3H:1V  1V:3H  3:1 (H:V field) / 1:3 (rise:run)  6/12  6 in 12 → a parsed value, else none.
fn slope(c: &[char], bare_unit: Option<&str>) -> Option<Result<Parsed, ParseError>> {
    // `^(NUM)\s*%$`
    if let Some((n, j)) = num_at(c, 0) {
        let k = skip_ws(c, j);
        if c.get(k) == Some(&'%') && k.saturating_add(1) == c.len() {
            return Some(done(n / 100.0, "pct", None, None));
        }
    }
    // `^(NUM)\s*H\s*:\s*(NUM)\s*V$`
    if let Some((n1, j)) = num_at(c, 0) {
        let k = skip_ws(c, j);
        if matches!(c.get(k), Some('h' | 'H')) {
            let k = skip_ws(c, k.saturating_add(1));
            if c.get(k) == Some(&':') {
                let k = skip_ws(c, k.saturating_add(1));
                if let Some((n2, j2)) = num_at(c, k) {
                    let e = skip_ws(c, j2);
                    if matches!(c.get(e), Some('v' | 'V')) && e.saturating_add(1) == c.len() {
                        return Some(done(n2 / n1, "hv", None, None));
                    }
                }
            }
        }
    }
    // `^(NUM)\s*V\s*:\s*(NUM)\s*H$`
    if let Some((n1, j)) = num_at(c, 0) {
        let k = skip_ws(c, j);
        if matches!(c.get(k), Some('v' | 'V')) {
            let k = skip_ws(c, k.saturating_add(1));
            if c.get(k) == Some(&':') {
                let k = skip_ws(c, k.saturating_add(1));
                if let Some((n2, j2)) = num_at(c, k) {
                    let e = skip_ws(c, j2);
                    if matches!(c.get(e), Some('h' | 'H')) && e.saturating_add(1) == c.len() {
                        return Some(done(n1 / n2, "riserun", None, None));
                    }
                }
            }
        }
    }
    // `^(NUM)\s*(:|/|in)\s*(NUM)$` (case-insensitive on `in`)
    let (n1, j) = num_at(c, 0)?;
    let k = skip_ws(c, j);
    let (sep, k2) = match c.get(k) {
        Some(':') => (':', k.saturating_add(1)),
        Some('/') => ('/', k.saturating_add(1)),
        Some(ch) if ch.eq_ignore_ascii_case(&'i') && c.get(k.saturating_add(1)).is_some_and(|x| x.eq_ignore_ascii_case(&'n')) => {
            ('i', k.saturating_add(2))
        }
        _ => return None,
    };
    let k2 = skip_ws(c, k2);
    let (n2, j2) = num_at(c, k2)?;
    if skip_ws(c, j2) != c.len() {
        return None;
    }
    Some(if sep == ':' && bare_unit == Some("hv") {
        done(n3_ratio(n1, n2), "hv", None, None)
    } else if n2 != 0.0 {
        done(n1 / n2, "riserun", None, None)
    } else {
        fail(ParseError::Number)
    })
}

/// `+m[3] / +m[1]` with zero kept as a number (done() refuses non-finite).
fn n3_ratio(n1: f64, n2: f64) -> f64 {
    n2 / n1
}

// ---- format ----

/// The options of [`format`].
#[derive(Clone, Copy, Debug)]
pub struct FormatOpts {
    /// Decimals (the unit's own by default).
    pub dec: Option<usize>,
    /// Feet and inches: inches to 1/den (16).
    pub den: f64,
    /// With the mark.
    pub mark: bool,
    /// Drop trailing zeros.
    pub trim: bool,
}

impl Default for FormatOpts {
    fn default() -> Self {
        FormatOpts { dec: None, den: 16.0, mark: true, trim: true }
    }
}

fn num(v: f64, dec: usize, trim: bool) -> String {
    let r = js::fixed_num(v, dec);
    let r = if r == 0.0 { 0.0 } else { r };
    let mut s = js::to_fixed(r, dec);
    if trim && s.contains('.') {
        let trimmed = s.trim_end_matches('0');
        s = match trimmed.strip_suffix('.') {
            Some(t) => t.to_string(),
            None => trimmed.to_string(),
        };
    }
    s
}

fn reduce(mut n: f64, mut d: f64) -> (f64, f64) {
    while n != 0.0 && n % 2.0 == 0.0 && d % 2.0 == 0.0 {
        n /= 2.0;
        d /= 2.0;
    }
    (n, d)
}

fn pad_start(s: &str, width: usize) -> String {
    let len = s.chars().count();
    if len >= width {
        return s.to_string();
    }
    let mut out = String::with_capacity(width);
    for _ in 0..width.saturating_sub(len) {
        out.push('0');
    }
    out.push_str(s);
    out
}

/// A value in the base unit as text in unit `id`.
pub fn format(value: f64, id: &str, o: FormatOpts) -> String {
    let Some(u) = unit(id) else { return String::new() };
    if !value.is_finite() {
        return String::new();
    }
    let d = o.dec.unwrap_or(u.dec);
    if id == "ft-in" {
        let neg = value < 0.0;
        let mut n = js::round(from_base(value, "in").abs() * o.den);
        let ft = (n / (12.0 * o.den)).floor();
        n -= ft * 12.0 * o.den;
        let inch = (n / o.den).floor();
        let (fn_, fd) = reduce(n - inch * o.den, o.den);
        let zero = ft == 0.0 && inch == 0.0 && fn_ == 0.0;
        let mut out = String::new();
        if neg && !zero {
            out.push('-');
        }
        out.push_str(&js::num_str(ft));
        out.push_str("'-");
        out.push_str(&js::num_str(inch));
        if fn_ != 0.0 {
            out.push(' ');
            out.push_str(&js::num_str(fn_));
            out.push('/');
            out.push_str(&js::num_str(fd));
        }
        out.push('"');
        return out;
    }
    if id == "dms" {
        let neg = value < 0.0;
        let p = 10f64.powf(js::f(d));
        let mut t = js::round(from_base(value, "deg").abs() * 3600.0 * p);
        let dg = (t / (3600.0 * p)).floor();
        t -= dg * 3600.0 * p;
        let mi = (t / (60.0 * p)).floor();
        t -= mi * 60.0 * p;
        let sec = js::to_fixed(t / p, d);
        let sec_nz = js::str_num(&sec) != 0.0;
        let width = if d > 0 { 3usize.saturating_add(d) } else { 2 };
        let mut out = String::new();
        if neg && (dg != 0.0 || mi != 0.0 || sec_nz) {
            out.push('-');
        }
        out.push_str(&js::num_str(dg));
        out.push('°');
        out.push_str(&pad_start(&js::num_str(mi), 2));
        out.push('\'');
        out.push_str(&pad_start(&sec, width));
        out.push('"');
        return out;
    }
    if id == "hv" {
        return if value == 0.0 { "∞:1".to_string() } else { format!("{}:1", num(1.0 / value, d, o.trim)) };
    }
    if id == "riserun" {
        return if value.abs() >= 1.0 || value == 0.0 {
            format!("{}:1", num(value, d, o.trim))
        } else {
            format!("1:{}", num(1.0 / value, d, o.trim))
        };
    }
    let v = from_base(value, id);
    let s = num(v, d, o.trim);
    if !o.mark {
        return s;
    }
    if id == "pct" || id == "deg" || (u.kind == Kind::Temperature && u.mark.starts_with('°')) {
        format!("{s}{}", u.mark)
    } else {
        format!("{s} {}", u.mark)
    }
}

/// The unit's name in the page's language: `tr("shell.units.<id>")` when the words are there, else the mark.
pub fn unit_name(id: &str, tr: Option<&dyn Fn(&str) -> Option<String>>) -> String {
    let Some(u) = unit(id) else { return id.to_string() };
    let key = format!("shell.units.{id}");
    if let Some(f) = tr
        && let Some(w) = f(&key)
        && !w.is_empty()
        && w != key
    {
        return w;
    }
    u.mark.to_string()
}

/// DWG / DXF `$INSUNITS` → a length unit (1 in, 2 ft, 4 mm, 6 m, 21 US survey ft …).
pub fn by_insunits(code: i32) -> Option<&'static str> {
    units().iter().find(|u| u.ins == Some(code) && u.kind == Kind::Length).map(|u| u.id)
}

/// A length unit → its `$INSUNITS` code (0 when it has none).
pub fn insunits_of(id: &str) -> i32 {
    unit(id).and_then(|u| u.ins).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(s: &str, kind: Kind, bare: Option<&str>) -> Parsed {
        match parse(s, kind, bare) {
            Ok(p) => p,
            Err(e) => panic!("parse({s:?}) failed with {:?}", e),
        }
    }
    fn err(s: &str, kind: Kind, bare: Option<&str>) -> ParseError {
        match parse(s, kind, bare) {
            Ok(p) => panic!("parse({s:?}) unexpectedly gave {p:?}"),
            Err(e) => e,
        }
    }

    #[test]
    fn the_table_has_the_reference_rows() {
        // the JS table's count and the first and last rows
        assert_eq!(units().len(), 69);
        let first = unit("nm").expect("nm");
        assert_eq!(first.kind, Kind::Length);
        assert_eq!(first.dec, 0);
        assert_eq!(first.ins, Some(12));
        assert_eq!(first.sys, "metric");
        assert_eq!(first.marks.len(), 5);
        let last = unit("riserun").expect("riserun");
        assert_eq!(last.kind, Kind::Slope);
        assert_eq!(last.factor, 1.0);
        assert_eq!(units_of(Kind::Length).len(), 25);
        assert_eq!(exact("ft"), Some(Exact { n: 3048.0, d: 10000.0, pi: false }));
        assert_eq!(factor("deg"), 0.017453292519943295);
        assert!(factor("zz").is_nan());
        assert_eq!(exact("zz"), None);
    }

    #[test]
    fn parse_reads_the_documented_forms() {
        let p = ok("5 mm", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.unit, p.amount, p.per), (0.005, "mm", 5.0, "mm"));
        let p = ok("12'6\"", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.unit, p.amount, p.per), (3.81, "ft-in", 150.0, "in"));
        let p = ok("12'-6 1/2\"", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.unit, p.amount, p.per), (3.8227, "ft-in", 150.5, "in"));
        let p = ok("3 ft 6 in", Kind::Length, None);
        assert_eq!((p.value, p.unit, p.amount, p.per), (1.0668, "ft-in", 42.0, "in"));
        let p = ok("1 foot 1/2 inch", Kind::Length, None);
        assert_eq!((p.value, p.unit, p.amount, p.per), (0.3175, "ft-in", 12.5, "in"));
        let p = ok("5 feet 3 inches", Kind::Length, None);
        assert_eq!((p.unit, p.amount), ("ft-in", 63.0));
        let p = ok("2%", Kind::Slope, Some("hv"));
        assert_eq!((p.value, p.unit, p.amount, p.per), (0.02, "pct", 2.0, "pct"));
        let p = ok("3:1", Kind::Slope, Some("hv"));
        assert_eq!((p.value, p.unit), (1.0 / 3.0, "hv"));
        let p = ok("1:3", Kind::Slope, Some("hv"));
        assert_eq!((p.value, p.unit), (3.0, "hv"));
        let p = ok("6/12", Kind::Slope, Some("hv"));
        assert_eq!((p.value, p.unit), (0.5, "riserun"));
        let p = ok("45°30'15\"", Kind::Angle, Some("deg"));
        assert_eq!((p.unit, p.per), ("dms", "deg"));
        assert!((p.amount - 45.50416666666667).abs() < 1e-12);
        let p = ok("45d30m15s", Kind::Angle, Some("deg"));
        assert!((p.value - 0.7941975317095864).abs() < 1e-15);
        let p = ok("3 yd", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.unit), (2.7432, "yd"));
        let p = ok("1.2e3 mm", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.amount), (1.2, 1200.0));
        let p = ok("+12 in", Kind::Length, None);
        assert_eq!((p.value, p.unit), (0.3048, "in"));
        let p = ok("6 1/2 in", Kind::Length, None);
        assert_eq!((p.value, p.amount), (0.1651, 6.5));
        let p = ok("6\"", Kind::Length, None);
        assert_eq!((p.value, p.unit, p.amount), (0.1524, "ft-in", 6.0));
        let p = ok("6'", Kind::Length, None);
        assert_eq!((p.value, p.unit, p.amount), (1.8288, "ft-in", 72.0));
        let p = ok("3H:1V", Kind::Slope, None);
        assert_eq!((p.value, p.unit), (1.0 / 3.0, "hv"));
        let p = ok("1V:3H", Kind::Slope, None);
        assert_eq!((p.value, p.unit), (1.0 / 3.0, "riserun"));
        let p = ok("6 in 12", Kind::Slope, None);
        assert_eq!((p.value, p.unit), (0.5, "riserun"));
        let p = ok("45'", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.unit, p.amount), (13.716, "ft-in", 540.0));
        let p = ok("5 ft.", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.unit), (1.524, "ft"));
        let p = ok(" 12'  6 1/2\" ", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.amount), (3.8227, 150.5));
        let p = ok("12′6″", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.amount), (3.81, 150.0));
        let p = ok("−3 mm", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.unit), (-0.003, "mm"));
        let p = ok("2.5e-1 in", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.amount), (0.00635, 0.25));
        let p = ok("5", Kind::Length, Some("mm"));
        assert_eq!((p.value, p.unit, p.per), (0.005, "mm", "mm"));
        let p = ok("5", Kind::Angle, Some("deg"));
        assert_eq!((p.value, p.unit), (0.08726646259971647, "deg"));
        let p = ok("5", Kind::Slope, Some("hv"));
        assert_eq!((p.value, p.unit), (0.2, "hv"));
    }

    #[test]
    fn parse_refuses_the_documented_forms() {
        assert_eq!(err("", Kind::Length, Some("mm")), ParseError::Empty);
        assert_eq!(err("abc", Kind::Length, Some("mm")), ParseError::Number);
        assert_eq!(err("5 zz", Kind::Length, Some("mm")), ParseError::Unit);
        assert_eq!(err("5", Kind::Length, None), ParseError::Bare);
        assert_eq!(err("5", Kind::Length, Some("deg")), ParseError::Bare);
        assert_eq!(err("1/2 in", Kind::Length, None), ParseError::Unit);
        assert_eq!(err("12''6\"", Kind::Length, None), ParseError::Unit);
        assert_eq!(err("−-3 %", Kind::Area, Some("m2")), ParseError::Number);
        assert_eq!(err("2%", Kind::Length, Some("mm")), ParseError::Unit);
        assert_eq!(err("5 mm", Kind::Angle, Some("deg")), ParseError::Unit);
        // -5 degC parses as a temperature (an offset scale)
        let p = ok("-5 degC", Kind::Temperature, None);
        assert_eq!((p.unit, p.per, p.amount), ("degc", "degc", -5.0));
        assert!((p.value - 268.15).abs() < 1e-12);
    }

    #[test]
    fn read_number_reads_mixed_fractions() {
        assert_eq!(read_number("6"), Some(6.0));
        assert_eq!(read_number("6.5"), Some(6.5));
        assert_eq!(read_number("6 1/2"), Some(6.5));
        assert_eq!(read_number("6-1/2"), Some(6.5));
        assert_eq!(read_number("1/2"), Some(0.5));
        assert_eq!(read_number("1/0"), None);
        assert_eq!(read_number("6 1/0"), None);
        assert_eq!(read_number(" 12 "), Some(12.0));
        assert_eq!(read_number("1.5 1/2"), None);
        assert_eq!(read_number("x"), None);
    }

    #[test]
    fn conversions_round_the_documented_way() {
        assert_eq!(convert(3.0, "yd", "ft"), 9.0);
        assert_eq!(convert(100.0, "degc", "degf"), 212.0);
        assert_eq!(convert(32.0, "degf", "degc"), 0.0);
        assert_eq!(convert(1.0, "m", "in"), 39.37007874015748);
        assert_eq!(convert(2.0, "pct", "hv"), 50.0);
        assert_eq!(convert(0.0, "deg", "rad"), 0.0);
        assert!(convert(1.0, "m", "kg").is_nan());
        assert_eq!(to_base(3.0, "hv"), 1.0 / 3.0);
        assert_eq!(from_base(1.0 / 3.0, "hv"), 3.0);
        assert_eq!(to_base(0.0, "hv"), f64::INFINITY);
        let p = parse_to("3 yd", Kind::Length, "ft", Some("mm")).expect("3 yd");
        assert_eq!(p.value, 9.0);
        let p = parse_to("12'6\"", Kind::Length, "in", Some("mm")).expect("12'6");
        assert_eq!(p.value, 150.0);
        let p = parse_to("0.5 m", Kind::Length, "mm", Some("mm")).expect("0.5 m");
        assert_eq!(p.value, 500.0);
    }

    #[test]
    fn format_writes_the_documented_text() {
        assert_eq!(format(3.81, "ft-in", FormatOpts::default()), "12'-6\"");
        assert_eq!(format(std::f64::consts::FRAC_PI_4, "dms", FormatOpts::default()), "45°00'00\"");
        assert_eq!(format(1.0 / 3.0, "hv", FormatOpts::default()), "3:1");
        assert_eq!(format(2.5, "riserun", FormatOpts::default()), "2.5:1");
        assert_eq!(format(0.5, "riserun", FormatOpts::default()), "1:2");
        assert_eq!(format(2.0, "pct", FormatOpts::default()), "200%");
        assert_eq!(format(273.15, "degc", FormatOpts::default()), "0°C");
        assert_eq!(format(32.0, "degf", FormatOpts::default()), "-402.1°F");
        assert_eq!(format(1.0, "m", FormatOpts::default()), "1 m");
        assert_eq!(format(0.3048, "ft", FormatOpts::default()), "1 ft");
        assert_eq!(format(3.81, "ft-in", FormatOpts { mark: false, ..FormatOpts::default() }), "12'-6\"");
        assert_eq!(format(1.234, "m", FormatOpts { trim: false, dec: Some(2), ..FormatOpts::default() }), "1.23 m");
        assert_eq!(format(0.5, "deg", FormatOpts { dec: Some(1), ..FormatOpts::default() }), "28.6°");
        assert_eq!(format(f64::NAN, "m", FormatOpts::default()), "");
        assert_eq!(format(1.0, "zz", FormatOpts::default()), "");
        assert_eq!(format(1.0, "m", FormatOpts { mark: false, ..FormatOpts::default() }), "1");
    }

    #[test]
    fn marks_and_insunits() {
        assert_eq!(unit_of_mark("NM", Kind::Length), Some("nmi"));
        assert_eq!(unit_of_mark("nmi", Kind::Length), Some("nmi"));
        assert_eq!(unit_of_mark("Nm", Kind::Length), None);
        assert_eq!(unit_of_mark("ft.", Kind::Length), Some("ft"));
        assert_eq!(unit_of_mark("mm", Kind::Mass), None);
        assert_eq!(unit_of_mark("square ft", Kind::Area), Some("ft2"));
        assert_eq!(unit_of_mark("sq. in", Kind::Area), Some("in2"));
        assert_eq!(by_insunits(1), Some("in"));
        assert_eq!(by_insunits(4), Some("mm"));
        assert_eq!(by_insunits(21), Some("usft"));
        assert_eq!(by_insunits(0), None);
        assert_eq!(insunits_of("mm"), 4);
        assert_eq!(insunits_of("zz"), 0);
        assert_eq!(unit_name("mm", None), "mm");
        assert_eq!(unit_name("zz", None), "zz");
        let tr = |k: &str| if k == "shell.units.mm" { Some("Millimetres".to_string()) } else { None };
        assert_eq!(unit_name("mm", Some(&tr)), "Millimetres");
        let tr2 = |k: &str| Some(k.to_string());
        assert_eq!(unit_name("mm", Some(&tr2)), "mm");
    }
}

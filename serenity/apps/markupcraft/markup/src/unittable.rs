//! `unit-table.js` — the one table of units every CadCraft app uses (MarkupCraft 0.7 UNITS; canonical in lib/units/).
//! No DOM, no imports. Kinds and their base unit (every value is held in the base unit):
//!   length metre · area square metre · volume cubic metre · mass kilogram · temperature kelvin · angle radian ·
//!   slope grade (rise / run)
//!
//! Exact factors: each unit's size is a fraction n / d of the base (× π for degrees and gons), written from its legal
//! definition. The international foot (0.3048 m, 1959) and the US survey foot (1200/3937 m) stay two different units.
//! Marks (what can be typed after a number): matched exactly first, otherwise without case and only when that finds one
//! unit ("nm" → nm, "NM" → nmi, "Nm" → refused).
//!
//! Landed so far: the table (`UNITS` data: `unit`, `units_of`, `factor`, `exact`), `convert`, `to_base`, `from_base`,
//! `angle_to_slope`, `slope_to_angle`, `unit_of_mark`, `unit_name`, `by_insunits`, `insunits_of`.
//! Open: `read_number`, `parse`, `parse_to` (feet-and-inches, dms, percent, H:V, rise:run), `format`.

use crate::js::num_to_string;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const KINDS: [&str; 7] = ["length", "area", "volume", "mass", "temperature", "angle", "slope"];

/// `BASE[kind]`: the base unit of a kind.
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

const UNITS_JSON: &str = r##"[{"id": "nm", "kind": "length", "mark": "nm", "n": 1, "d": 1000000000, "pi": false, "factor": 1e-09, "on": false, "dec": 0, "ins": 12, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix nano 10^-9 (SI Brochure, 9th ed.)", "cs": false, "marks": ["nm", "nanometre", "nanometres", "nanometer", "nanometers"]}, {"id": "um", "kind": "length", "mark": "µm", "n": 1, "d": 1000000, "pi": false, "factor": 1e-06, "on": true, "dec": 1, "ins": 13, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix micro 10^-6", "cs": false, "marks": ["µm", "μm", "um", "micron", "microns", "micrometre", "micrometres", "micrometer", "micrometers"]}, {"id": "mm", "kind": "length", "mark": "mm", "n": 1, "d": 1000, "pi": false, "factor": 0.001, "on": true, "dec": 1, "ins": 4, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix milli 10^-3", "cs": false, "marks": ["mm", "millimetre", "millimetres", "millimeter", "millimeters"]}, {"id": "cm", "kind": "length", "mark": "cm", "n": 1, "d": 100, "pi": false, "factor": 0.01, "on": true, "dec": 2, "ins": 5, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix centi 10^-2", "cs": false, "marks": ["cm", "centimetre", "centimetres", "centimeter", "centimeters"]}, {"id": "dm", "kind": "length", "mark": "dm", "n": 1, "d": 10, "pi": false, "factor": 0.1, "on": false, "dec": 2, "ins": 14, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix deci 10^-1", "cs": false, "marks": ["dm", "decimetre", "decimetres", "decimeter", "decimeters"]}, {"id": "m", "kind": "length", "mark": "m", "n": 1, "d": 1, "pi": false, "factor": 1, "on": true, "dec": 3, "ins": 6, "sys": "metric", "pre": 0, "bare": null, "src": "SI base unit", "cs": false, "marks": ["m", "metre", "metres", "meter", "meters"]}, {"id": "dam", "kind": "length", "mark": "dam", "n": 10, "d": 1, "pi": false, "factor": 10, "on": false, "dec": 3, "ins": 15, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix deca 10^1", "cs": false, "marks": ["dam", "decametre", "decametres", "decameter", "decameters"]}, {"id": "hm", "kind": "length", "mark": "hm", "n": 100, "d": 1, "pi": false, "factor": 100, "on": false, "dec": 3, "ins": 16, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix hecto 10^2", "cs": false, "marks": ["hm", "hectometre", "hectometres", "hectometer", "hectometers"]}, {"id": "km", "kind": "length", "mark": "km", "n": 1000, "d": 1, "pi": false, "factor": 1000, "on": true, "dec": 3, "ins": 7, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix kilo 10^3", "cs": false, "marks": ["km", "kilometre", "kilometres", "kilometer", "kilometers"]}, {"id": "mil", "kind": "length", "mark": "mil", "n": 254, "d": 10000000, "pi": false, "factor": 2.54e-05, "on": true, "dec": 1, "ins": 9, "sys": "imperial", "pre": 0, "bare": null, "src": "1/1000 in", "cs": false, "marks": ["mil", "mils", "thou"]}, {"id": "in", "kind": "length", "mark": "in", "n": 254, "d": 10000, "pi": false, "factor": 0.0254, "on": true, "dec": 3, "ins": 1, "sys": "imperial", "pre": 0, "bare": null, "src": "25.4 mm exactly (International Yard and Pound Agreement, 1959)", "cs": false, "marks": ["in", "\"", "inch", "inches"]}, {"id": "ft", "kind": "length", "mark": "ft", "n": 3048, "d": 10000, "pi": false, "factor": 0.3048, "on": true, "dec": 2, "ins": 2, "sys": "imperial", "pre": 0, "bare": null, "src": "12 in = 0.3048 m (1959)", "cs": false, "marks": ["ft", "'", "foot", "feet"]}, {"id": "ft-in", "kind": "length", "mark": "ft-in", "n": 3048, "d": 10000, "pi": false, "factor": 0.3048, "on": true, "dec": 0, "ins": null, "sys": "imperial", "pre": 0, "bare": "in", "src": "feet and inches (the international foot): 12'-6 1/2\"", "cs": false, "marks": ["ft-in"]}, {"id": "usft", "kind": "length", "mark": "US ft", "n": 1200, "d": 3937, "pi": false, "factor": 0.3048006096012192, "on": true, "dec": 2, "ins": 21, "sys": "us", "pre": 0, "bare": null, "src": "1200/3937 m (Mendenhall Order, 1893; kept for surveys, Federal Register 85 FR 62698)", "cs": false, "marks": ["US ft", "usft", "ftUS", "ft US", "sft", "US survey ft", "US survey foot", "US survey feet", "survey ft", "survey foot", "survey feet"]}, {"id": "yd", "kind": "length", "mark": "yd", "n": 9144, "d": 10000, "pi": false, "factor": 0.9144, "on": true, "dec": 2, "ins": 10, "sys": "imperial", "pre": 0, "bare": null, "src": "0.9144 m exactly (1959) = 3 ft", "cs": false, "marks": ["yd", "yard", "yards"]}, {"id": "rod", "kind": "length", "mark": "rd", "n": 50292, "d": 10000, "pi": false, "factor": 5.0292, "on": false, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "16.5 ft (NIST Handbook 44, 2023, App. C)", "cs": false, "marks": ["rd", "rod", "rods", "pole", "perch"]}, {"id": "link", "kind": "length", "mark": "li", "n": 201168, "d": 1000000, "pi": false, "factor": 0.201168, "on": false, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "0.66 ft = 1/100 chain (NIST HB 44 App. C)", "cs": false, "marks": ["li", "lk", "link", "links"]}, {"id": "chain", "kind": "length", "mark": "ch", "n": 201168, "d": 10000, "pi": false, "factor": 20.1168, "on": false, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "66 ft = 4 rods (NIST HB 44 App. C)", "cs": false, "marks": ["ch", "chain", "chains"]}, {"id": "fur", "kind": "length", "mark": "fur", "n": 201168, "d": 1000, "pi": false, "factor": 201.168, "on": false, "dec": 3, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "660 ft = 10 chains (NIST HB 44 App. C)", "cs": false, "marks": ["fur", "furlong", "furlongs"]}, {"id": "mi", "kind": "length", "mark": "mi", "n": 1609344, "d": 1000, "pi": false, "factor": 1609.344, "on": true, "dec": 3, "ins": 3, "sys": "imperial", "pre": 0, "bare": null, "src": "5280 ft = 1609.344 m", "cs": false, "marks": ["mi", "mile", "miles"]}, {"id": "usmi", "kind": "length", "mark": "US mi", "n": 6336000, "d": 3937, "pi": false, "factor": 1609.3472186944373, "on": false, "dec": 3, "ins": 24, "sys": "us", "pre": 0, "bare": null, "src": "5280 US survey ft", "cs": false, "marks": ["US mi", "usmi", "mi US", "US survey mi", "US survey mile", "US survey miles", "survey mi", "survey mile", "survey miles"]}, {"id": "nmi", "kind": "length", "mark": "nmi", "n": 1852, "d": 1, "pi": false, "factor": 1852, "on": false, "dec": 3, "ins": null, "sys": "nautical", "pre": 0, "bare": null, "src": "1852 m exactly (International Hydrographic Conference, 1929; NIST SP 811)", "cs": true, "marks": ["nmi", "NM", "n mile", "nautical mile", "nautical miles"]}, {"id": "fathom", "kind": "length", "mark": "ftm", "n": 18288, "d": 10000, "pi": false, "factor": 1.8288, "on": false, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "6 ft = 2 yd (NIST HB 44 App. C)", "cs": false, "marks": ["ftm", "fathom", "fathoms"]}, {"id": "pt", "kind": "length", "mark": "pt", "n": 254, "d": 720000, "pi": false, "factor": 0.00035277777777777776, "on": false, "dec": 1, "ins": null, "sys": "any", "pre": 0, "bare": null, "src": "1/72 in (the desktop / PDF point)", "cs": false, "marks": ["pt", "point", "points"]}, {"id": "pc", "kind": "length", "mark": "pc", "n": 254, "d": 60000, "pi": false, "factor": 0.004233333333333334, "on": false, "dec": 2, "ins": null, "sys": "any", "pre": 0, "bare": null, "src": "12 points = 1/6 in", "cs": false, "marks": ["pc", "pica", "picas"]}, {"id": "mm2", "kind": "area", "mark": "mm²", "n": 1, "d": 1000000, "pi": false, "factor": 1e-06, "on": false, "dec": 0, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "(10^-3 m)^2", "cs": false, "marks": ["mm²", "mm2", "mm^2", "sq mm", "sq. mm", "square mm"]}, {"id": "cm2", "kind": "area", "mark": "cm²", "n": 1, "d": 10000, "pi": false, "factor": 0.0001, "on": false, "dec": 1, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "(10^-2 m)^2", "cs": false, "marks": ["cm²", "cm2", "cm^2", "sq cm", "sq. cm", "square cm"]}, {"id": "m2", "kind": "area", "mark": "m²", "n": 1, "d": 1, "pi": false, "factor": 1, "on": true, "dec": 2, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "SI derived unit", "cs": false, "marks": ["m²", "sqm", "m2", "m^2", "sq m", "sq. m", "square m"]}, {"id": "are", "kind": "area", "mark": "a", "n": 100, "d": 1, "pi": false, "factor": 100, "on": false, "dec": 2, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "100 m² (SI Brochure, Table 8)", "cs": false, "marks": ["a", "are", "ares"]}, {"id": "ha", "kind": "area", "mark": "ha", "n": 10000, "d": 1, "pi": false, "factor": 10000, "on": true, "dec": 3, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "100 a = 10^4 m² (SI Brochure, Table 8)", "cs": false, "marks": ["ha", "hectare", "hectares"]}, {"id": "km2", "kind": "area", "mark": "km²", "n": 1000000, "d": 1, "pi": false, "factor": 1000000, "on": false, "dec": 4, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "(10^3 m)^2", "cs": false, "marks": ["km²", "km2", "km^2", "sq km", "sq. km", "square km"]}, {"id": "in2", "kind": "area", "mark": "in²", "n": 16129, "d": 25000000, "pi": false, "factor": 0.00064516, "on": false, "dec": 1, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "(0.0254 m)^2 = 0.00064516 m²", "cs": false, "marks": ["in²", "sqin", "in2", "in^2", "sq in", "sq. in", "square in"]}, {"id": "ft2", "kind": "area", "mark": "ft²", "n": 9290304, "d": 100000000, "pi": false, "factor": 0.09290304, "on": true, "dec": 1, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "(0.3048 m)^2 = 0.09290304 m²", "cs": false, "marks": ["ft²", "sqft", "SF", "sf", "ft2", "ft^2", "sq ft", "sq. ft", "square ft"]}, {"id": "yd2", "kind": "area", "mark": "yd²", "n": 52257960, "d": 62500000, "pi": false, "factor": 0.83612736, "on": true, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "9 ft² = 0.83612736 m²", "cs": false, "marks": ["yd²", "sqyd", "SY", "sy", "yd2", "yd^2", "sq yd", "sq. yd", "square yd"]}, {"id": "square", "kind": "area", "mark": "sq", "n": 9290304, "d": 1000000, "pi": false, "factor": 9.290304, "on": true, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "100 ft² (roofing)", "cs": false, "marks": ["sq", "SQ", "square", "squares"]}, {"id": "rood", "kind": "area", "mark": "ro", "n": 10117141056, "d": 10000000, "pi": false, "factor": 1011.7141056, "on": false, "dec": 3, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "1/4 acre = 1210 yd²", "cs": false, "marks": ["ro", "rood", "roods"]}, {"id": "acre", "kind": "area", "mark": "ac", "n": 40468564224, "d": 10000000, "pi": false, "factor": 4046.8564224, "on": true, "dec": 3, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "43 560 ft² = 10 square chains (international foot)", "cs": false, "marks": ["ac", "acre", "acres"]}, {"id": "mi2", "kind": "area", "mark": "mi²", "n": 2589988110336, "d": 1000000, "pi": false, "factor": 2589988.110336, "on": false, "dec": 4, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "640 acres = (1609.344 m)^2", "cs": false, "marks": ["mi²", "sqmi", "mi2", "mi^2", "sq mi", "sq. mi", "square mi"]}, {"id": "mm3", "kind": "volume", "mark": "mm³", "n": 1, "d": 1000000000, "pi": false, "factor": 1e-09, "on": false, "dec": 0, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "(10^-3 m)^3", "cs": false, "marks": ["mm³", "mm3", "mm^3", "cu mm", "cu. mm", "cubic mm"]}, {"id": "cm3", "kind": "volume", "mark": "cm³", "n": 1, "d": 1000000, "pi": false, "factor": 1e-06, "on": false, "dec": 1, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "(10^-2 m)^3", "cs": false, "marks": ["cm³", "cc", "ccm", "cm3", "cm^3", "cu cm", "cu. cm", "cubic cm"]}, {"id": "ml", "kind": "volume", "mark": "mL", "n": 1, "d": 1000000, "pi": false, "factor": 1e-06, "on": false, "dec": 0, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "1 cm³ (CGPM 1964)", "cs": false, "marks": ["mL", "ml", "millilitre", "millilitres", "milliliter", "milliliters"]}, {"id": "l", "kind": "volume", "mark": "L", "n": 1, "d": 1000, "pi": false, "factor": 0.001, "on": true, "dec": 2, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "1 dm³ (CGPM 1964)", "cs": false, "marks": ["L", "l", "litre", "litres", "liter", "liters"]}, {"id": "m3", "kind": "volume", "mark": "m³", "n": 1, "d": 1, "pi": false, "factor": 1, "on": true, "dec": 3, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "SI derived unit", "cs": false, "marks": ["m³", "m3", "m^3", "cu m", "cu. m", "cubic m"]}, {"id": "in3", "kind": "volume", "mark": "in³", "n": 2048383, "d": 125000000000, "pi": false, "factor": 1.6387064e-05, "on": false, "dec": 1, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "(0.0254 m)^3 = 16.387064 cm³", "cs": false, "marks": ["in³", "in3", "in^3", "cu in", "cu. in", "cubic in"]}, {"id": "ft3", "kind": "volume", "mark": "ft³", "n": 3539605824, "d": 125000000000, "pi": false, "factor": 0.028316846592, "on": true, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "(0.3048 m)^3 = 0.028316846592 m³", "cs": false, "marks": ["ft³", "CF", "cf", "ft3", "ft^3", "cu ft", "cu. ft", "cubic ft"]}, {"id": "yd3", "kind": "volume", "mark": "yd³", "n": 95569357248, "d": 125000000000, "pi": false, "factor": 0.764554857984, "on": true, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "27 ft³ = 0.764554857984 m³", "cs": false, "marks": ["yd³", "CY", "cy", "cubic yards", "yd3", "yd^3", "cu yd", "cu. yd", "cubic yd"]}, {"id": "gal", "kind": "volume", "mark": "US gal", "n": 473176473, "d": 125000000000, "pi": false, "factor": 0.003785411784, "on": true, "dec": 2, "ins": null, "sys": "us", "pre": 0, "bare": null, "src": "231 in³ (US liquid gallon) = 3.785411784 L", "cs": false, "marks": ["US gal", "gal", "USgal", "gallon", "gallons", "US gallon", "US gallons"]}, {"id": "impgal", "kind": "volume", "mark": "imp gal", "n": 454609, "d": 100000000, "pi": false, "factor": 0.00454609, "on": false, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "4.54609 L exactly (UK Weights and Measures Act 1985)", "cs": false, "marks": ["imp gal", "impgal", "UK gal", "imperial gallon", "imperial gallons"]}, {"id": "bf", "kind": "volume", "mark": "FBM", "n": 294967152, "d": 125000000000, "pi": false, "factor": 0.002359737216, "on": false, "dec": 1, "ins": null, "sys": "us", "pre": 0, "bare": null, "src": "144 in³ (1 ft × 1 ft × 1 in)", "cs": false, "marks": ["FBM", "fbm", "BF", "bf", "bd ft", "bdft", "board foot", "board feet"]}, {"id": "acft", "kind": "volume", "mark": "ac-ft", "n": 15418522969344, "d": 12500000000, "pi": false, "factor": 1233.48183754752, "on": false, "dec": 3, "ins": null, "sys": "us", "pre": 0, "bare": null, "src": "43 560 ft³ (an acre one foot deep)", "cs": false, "marks": ["ac-ft", "ac ft", "acre-ft", "acre-foot", "acre-feet", "AF", "af"]}, {"id": "mg", "kind": "mass", "mark": "mg", "n": 1, "d": 1000000, "pi": false, "factor": 1e-06, "on": false, "dec": 1, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "SI prefix milli of the gram, 10^-6 kg", "cs": false, "marks": ["mg", "milligram", "milligrams"]}, {"id": "g", "kind": "mass", "mark": "g", "n": 1, "d": 1000, "pi": false, "factor": 0.001, "on": true, "dec": 1, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "1/1000 kg (SI)", "cs": false, "marks": ["g", "gram", "grams", "gm"]}, {"id": "kg", "kind": "mass", "mark": "kg", "n": 1, "d": 1, "pi": false, "factor": 1, "on": true, "dec": 2, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "SI base unit", "cs": false, "marks": ["kg", "kilogram", "kilograms", "kilo", "kilos", "kgs"]}, {"id": "tonne", "kind": "mass", "mark": "t", "n": 1000, "d": 1, "pi": false, "factor": 1000, "on": true, "dec": 3, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "1000 kg (SI Brochure, Table 8)", "cs": false, "marks": ["t", "tonne", "tonnes", "metric ton", "metric tons", "mt"]}, {"id": "oz", "kind": "mass", "mark": "oz", "n": 28349523125, "d": 1000000000000, "pi": false, "factor": 0.028349523125, "on": true, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "1/16 lb (avoirdupois)", "cs": false, "marks": ["oz", "ounce", "ounces"]}, {"id": "lb", "kind": "mass", "mark": "lb", "n": 45359237, "d": 100000000, "pi": false, "factor": 0.45359237, "on": true, "dec": 2, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "0.45359237 kg exactly (International Yard and Pound Agreement, 1959)", "cs": false, "marks": ["lb", "lbs", "pound", "pounds", "#"]}, {"id": "ton", "kind": "mass", "mark": "ton", "n": 90718474, "d": 100000, "pi": false, "factor": 907.18474, "on": true, "dec": 3, "ins": null, "sys": "us", "pre": 0, "bare": null, "src": "2000 lb (US short ton, NIST Handbook 44 App. C)", "cs": false, "marks": ["ton", "tons", "short ton", "short tons", "US ton", "US tons", "tn"]}, {"id": "lton", "kind": "mass", "mark": "long ton", "n": 10160469088, "d": 10000000, "pi": false, "factor": 1016.0469088, "on": false, "dec": 3, "ins": null, "sys": "imperial", "pre": 0, "bare": null, "src": "2240 lb (UK long ton, NIST Handbook 44 App. C)", "cs": false, "marks": ["long ton", "long ton", "long tons", "UK ton", "UK tons", "imperial ton", "imperial tons"]}, {"id": "kelvin", "kind": "temperature", "mark": "K", "n": 1, "d": 1, "pi": false, "factor": 1, "on": false, "dec": 2, "ins": null, "sys": "metric", "pre": 0, "bare": null, "src": "SI base unit", "cs": true, "marks": ["K", "kelvin", "kelvins"]}, {"id": "degc", "kind": "temperature", "mark": "°C", "n": 1, "d": 1, "pi": false, "factor": 1, "on": true, "dec": 1, "ins": null, "sys": "metric", "pre": 273.15, "bare": null, "src": "K − 273.15 (SI Brochure, 9th ed.)", "cs": false, "marks": ["°C", "C", "degC", "deg C", "℃", "celsius", "centigrade", "degrees C", "degrees celsius"]}, {"id": "degf", "kind": "temperature", "mark": "°F", "n": 5, "d": 9, "pi": false, "factor": 0.5555555555555556, "on": true, "dec": 1, "ins": null, "sys": "us", "pre": 459.67, "bare": null, "src": "(°F + 459.67) × 5/9 K", "cs": false, "marks": ["°F", "F", "degF", "deg F", "℉", "fahrenheit", "degrees F", "degrees fahrenheit"]}, {"id": "degr", "kind": "temperature", "mark": "°R", "n": 5, "d": 9, "pi": false, "factor": 0.5555555555555556, "on": false, "dec": 1, "ins": null, "sys": "us", "pre": 0, "bare": null, "src": "5/9 K, zero at absolute zero", "cs": false, "marks": ["°R", "R", "degR", "deg R", "rankine"]}, {"id": "deg", "kind": "angle", "mark": "°", "n": 1, "d": 180, "pi": true, "factor": 0.017453292519943295, "on": true, "dec": 2, "ins": null, "sys": "any", "pre": 0, "bare": null, "src": "π/180 rad", "cs": false, "marks": ["°", "deg", "degree", "degrees"]}, {"id": "dms", "kind": "angle", "mark": "°'\"", "n": 1, "d": 180, "pi": true, "factor": 0.017453292519943295, "on": true, "dec": 0, "ins": null, "sys": "any", "pre": 0, "bare": "deg", "src": "degrees, minutes (1/60°) and seconds (1/3600°)", "cs": false, "marks": ["°'\""]}, {"id": "gon", "kind": "angle", "mark": "gon", "n": 1, "d": 200, "pi": true, "factor": 0.015707963267948967, "on": false, "dec": 3, "ins": null, "sys": "any", "pre": 0, "bare": null, "src": "π/200 rad (ISO 80000-3)", "cs": false, "marks": ["gon", "gons", "grad", "grads", "g", "ᵍ"]}, {"id": "rad", "kind": "angle", "mark": "rad", "n": 1, "d": 1, "pi": false, "factor": 1, "on": true, "dec": 4, "ins": null, "sys": "any", "pre": 0, "bare": null, "src": "SI derived unit", "cs": false, "marks": ["rad", "radian", "radians"]}, {"id": "pct", "kind": "slope", "mark": "%", "n": 1, "d": 100, "pi": false, "factor": 0.01, "on": true, "dec": 2, "ins": null, "sys": "any", "pre": 0, "bare": null, "src": "rise / run × 100", "cs": false, "marks": ["%"]}, {"id": "hv", "kind": "slope", "mark": "H:V", "n": 1, "d": 1, "pi": false, "factor": 1, "on": true, "dec": 2, "ins": null, "sys": "any", "pre": 0, "bare": null, "src": "run : rise (3:1 = 3 across for 1 up)", "cs": false, "marks": ["H:V"]}, {"id": "riserun", "kind": "slope", "mark": "rise:run", "n": 1, "d": 1, "pi": false, "factor": 1, "on": false, "dec": 2, "ins": null, "sys": "any", "pre": 0, "bare": null, "src": "rise : run (1:3, 2:1, a roof pitch 6:12)", "cs": false, "marks": ["rise:run"]}]"##;

fn all() -> &'static Vec<Value> {
    static UNITS: OnceLock<Vec<Value>> = OnceLock::new();
    UNITS.get_or_init(|| serde_json::from_str(UNITS_JSON).unwrap_or_default())
}

fn s_of<'a>(u: &'a Value, k: &str) -> &'a str {
    u.get(k).and_then(Value::as_str).unwrap_or("")
}
fn f_of(u: &Value, k: &str) -> f64 {
    u.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn b_of(u: &Value, k: &str) -> bool {
    u.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// `UNITS`: every unit, in list order.
pub fn units() -> &'static Vec<Value> {
    all()
}
/// `unit(id)`: a row, or None.
pub fn unit(id: &str) -> Option<&'static Value> {
    all().iter().find(|u| s_of(u, "id") == id)
}
/// `unitsOf(kind)`: the rows of a kind.
pub fn units_of(kind: &str) -> Vec<&'static Value> {
    all().iter().filter(|u| s_of(u, "kind") == kind).collect()
}
/// `factor(id)`: base units in one; NaN when the id is not a unit.
pub fn factor(id: &str) -> f64 {
    unit(id).map(|u| f_of(u, "factor")).unwrap_or(f64::NAN)
}
/// `exact(id)`: { n, d, pi } — the fraction, or None.
pub fn exact(id: &str) -> Option<Value> {
    unit(id).map(|u| json!({ "n": u.get("n").cloned().unwrap_or(Value::Null), "d": u.get("d").cloned().unwrap_or(Value::Null), "pi": b_of(u, "pi") }))
}

/// A value from one unit to another of the same kind (slopes through the grade). NaN when they do not go together.
pub fn convert(v: f64, from: &str, to: &str) -> f64 {
    let (Some(a), Some(b)) = (unit(from), unit(to)) else { return f64::NAN };
    if s_of(a, "kind") != s_of(b, "kind") || !v.is_finite() {
        return f64::NAN;
    }
    let kind = s_of(a, "kind");
    if kind == "slope" {
        return from_base(to_base(v, from), to);
    }
    if kind == "temperature" {
        if from == to {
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
    if from == to || f_of(a, "factor") == f_of(b, "factor") {
        return v;
    }
    if b_of(a, "pi") == b_of(b, "pi") {
        return v * (f_of(a, "n") * f_of(b, "d")) / (f_of(a, "d") * f_of(b, "n"));
    }
    v * f_of(a, "factor") / f_of(b, "factor")
}

/// A number in a unit → the base (slopes: H:V 3 → 1/3, percent 2 → 0.02).
pub fn to_base(v: f64, id: &str) -> f64 {
    let Some(u) = unit(id) else { return f64::NAN };
    if !v.is_finite() {
        return f64::NAN;
    }
    if s_of(u, "id") == "hv" {
        return if v == 0.0 { f64::INFINITY } else { 1.0 / v };
    }
    let (n, d) = (f_of(u, "n"), f_of(u, "d"));
    let pre = f_of(u, "pre");
    if pre != 0.0 {
        return (v + pre) * n / d;
    }
    if b_of(u, "pi") { v * std::f64::consts::PI * n / d } else { v * n / d }
}

/// The base → a number in a unit.
pub fn from_base(v: f64, id: &str) -> f64 {
    let Some(u) = unit(id) else { return f64::NAN };
    if v.is_nan() {
        return f64::NAN;
    }
    if s_of(u, "id") == "hv" {
        return if v == 0.0 { f64::INFINITY } else { 1.0 / v };
    }
    let (n, d) = (f_of(u, "n"), f_of(u, "d"));
    let pre = f_of(u, "pre");
    if pre != 0.0 {
        return v * d / n - pre;
    }
    if b_of(u, "pi") { v / std::f64::consts::PI * d / n } else { v * d / n }
}

/// An angle (radians) ↔ a slope (grade).
pub fn angle_to_slope(rad: f64) -> f64 {
    rad.tan()
}
pub fn slope_to_angle(grade: f64) -> f64 {
    grade.atan()
}

fn norm(m: &str) -> String {
    let mut collapsed = String::new();
    let mut space = false;
    for c in m.chars() {
        if c.is_whitespace() {
            if !space {
                collapsed.push(' ');
                space = true;
            }
        } else {
            collapsed.push(c);
            space = false;
        }
    }
    let t = collapsed.trim();
    let t = if let Some(i) = t.rfind('.') { if t[i + 1..].trim().is_empty() { &t[..i] } else { t } } else { t };
    t.trim().to_string()
}

type MarkMaps = (HashMap<String, String>, HashMap<String, Vec<String>>);
fn mark_maps() -> &'static MarkMaps {
    static MAPS: OnceLock<MarkMaps> = OnceLock::new();
    MAPS.get_or_init(|| {
        let mut exact: HashMap<String, String> = HashMap::new();
        let mut lower: HashMap<String, Vec<String>> = HashMap::new();
        for u in all() {
            let kind = s_of(u, "kind");
            let id = s_of(u, "id");
            for m in u.get("marks").and_then(Value::as_array).cloned().unwrap_or_default() {
                let k = format!("{kind}|{}", norm(m.as_str().unwrap_or("")));
                exact.entry(k.clone()).or_insert_with(|| id.to_string());
                let lk = k.to_lowercase();
                let e = lower.entry(lk).or_default();
                if !e.iter().any(|x| x == id) {
                    e.push(id.to_string());
                }
            }
        }
        (exact, lower)
    })
}

/// The unit a mark names in a kind, or None ("nm" → nm, "NM" → nmi, "Nm" → None: it could be either).
pub fn unit_of_mark(mark: &str, kind: &str) -> Option<String> {
    let k = format!("{kind}|{}", norm(mark));
    let (exact, lower) = mark_maps();
    if let Some(id) = exact.get(&k) {
        return Some(id.clone());
    }
    let set = lower.get(&k.to_lowercase())?;
    if set.len() != 1 {
        return None;
    }
    let id = &set[0];
    let cs = unit(id).is_some_and(|u| b_of(u, "cs"));
    if cs { None } else { Some(id.clone()) }
}

/// The unit's name in the page's language: tr("shell.units.<id>") when the words are there, else the mark.
pub fn unit_name(id: &str, tr: Option<&dyn Fn(&str) -> String>) -> String {
    let Some(u) = unit(id) else { return id.to_string() };
    let key = format!("shell.units.{id}");
    if let Some(f) = tr {
        let w = f(&key);
        if !w.is_empty() && w != key {
            return w;
        }
    }
    s_of(u, "mark").to_string()
}

/// DWG / DXF $INSUNITS ↔ length units (1 in, 2 ft, 4 mm, 6 m, 21 US survey ft …).
pub fn by_insunits(code: i64) -> Option<String> {
    all()
        .iter()
        .find(|u| s_of(u, "kind") == "length" && u.get("ins").and_then(Value::as_i64) == Some(code))
        .map(|u| s_of(u, "id").to_string())
}
/// The $INSUNITS code of a unit (0 when it has none).
pub fn insunits_of(id: &str) -> i64 {
    unit(id).and_then(|u| u.get("ins")).and_then(Value::as_i64).unwrap_or(0)
}

/// `String(n)` for a number, as the JS table prints them.
pub fn num_text(x: f64) -> String {
    num_to_string(x)
}

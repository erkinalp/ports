//! acoustics.js — room acoustics: reverberation time by octave band (0.8 EG.49, session bim-sim_PART_2; moved to
//! `lib/acoustics` by xe-sound_PART_3, XE.3; the JavaScript 0.14.0 `app/acoustics.js`). No DOM. SI units (m, m², m³,
//! s); six octave bands, 125 Hz – 4 kHz.
//!
//! The classical statistical room (a diffuse sound field):
//!   Sabine  T = 0.161 V / (A + 4mV)                      A = Σ Sᵢαᵢ (m² sabins), best while the room is not very absorbent
//!   Eyring  T = 0.161 V / (−S ln(1 − ᾱ) + 4mV)           ᾱ = A / S, better for dead rooms; the two agree as ᾱ → 0
//! m is the air's absorption of sound energy (1/m) from ISO 9613-1's formula at the room's temperature, humidity and
//! pressure. A guide for choosing finishes, not a prediction of how one particular room measures.
//!
//!   BANDS · MATERIALS · material_keys(kind) · furnishing_for(name)
//!   air_absorption(f, env) → dB per metre · air_m(f, env) → 1/m
//!   reverb(room, env) → volume, area, bands, mean, mid, notes (or the noroom / nomaterial refusal)
//!   rt_problems(rooms, target, say) → the mid-band reverberation over the person's own target

#![allow(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

use serde_json::Value as J;

use crate::js::{jn, num_str, round};

pub const BANDS: [f64; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];
const C: f64 = 0.161;

/// One typical absorption material: key, name, where it is meant to be used, and the six octave-band coefficients.
pub struct Material {
    pub key: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    pub alpha: [f64; 6],
}

/// The 13 typical octave-band absorption materials (defaults for review, not a product's data), in table order.
pub const MATERIALS: [Material; 13] = [
    Material { key: "concrete", name: "Concrete or masonry, painted", kind: "any", alpha: [0.01, 0.01, 0.02, 0.02, 0.02, 0.03] },
    Material { key: "brick", name: "Brick, unglazed", kind: "wall", alpha: [0.03, 0.03, 0.03, 0.04, 0.05, 0.07] },
    Material { key: "plaster", name: "Plaster on solid backing", kind: "any", alpha: [0.01, 0.02, 0.02, 0.03, 0.04, 0.05] },
    Material { key: "gypsum", name: "Gypsum board on studs", kind: "any", alpha: [0.29, 0.10, 0.05, 0.04, 0.07, 0.09] },
    Material { key: "wood-panel", name: "Wood paneling on battens", kind: "wall", alpha: [0.28, 0.22, 0.17, 0.09, 0.10, 0.11] },
    Material { key: "wood-floor", name: "Wood floor on joists", kind: "floor", alpha: [0.15, 0.11, 0.10, 0.07, 0.06, 0.07] },
    Material { key: "vinyl-floor", name: "Vinyl or tile floor on concrete", kind: "floor", alpha: [0.02, 0.03, 0.03, 0.03, 0.03, 0.02] },
    Material { key: "carpet", name: "Carpet, heavy, on concrete", kind: "floor", alpha: [0.02, 0.06, 0.14, 0.37, 0.60, 0.65] },
    Material { key: "ceiling-tile", name: "Suspended mineral-fibre ceiling tile", kind: "ceiling", alpha: [0.50, 0.60, 0.70, 0.75, 0.75, 0.70] },
    Material { key: "ceiling-board", name: "Plasterboard ceiling", kind: "ceiling", alpha: [0.29, 0.10, 0.05, 0.04, 0.07, 0.09] },
    Material { key: "glass", name: "Window glass", kind: "opening", alpha: [0.35, 0.25, 0.18, 0.12, 0.07, 0.04] },
    Material { key: "door", name: "Wood door", kind: "opening", alpha: [0.14, 0.10, 0.06, 0.08, 0.10, 0.10] },
    Material { key: "curtain", name: "Heavy curtain, draped", kind: "any", alpha: [0.07, 0.31, 0.49, 0.75, 0.70, 0.60] },
];

/// Sound absorbed by one seated adult, m² sabins per band (rough planning figures).
pub const PERSON_ABSORPTION: [f64; 6] = [0.25, 0.35, 0.42, 0.46, 0.50, 0.50];

/// One furniture keyword rule: key, case-insensitive regular expression, absorption per band.
pub struct Furnishing {
    pub key: &'static str,
    pub pattern: &'static str,
    pub a: [f64; 6],
}

/// People and furnishings absorption rules (0.8 EG.49), in match order.
pub const FURNISHINGS: [Furnishing; 5] = [
    Furnishing { key: "sofa", pattern: "(?i)sofa|couch|armchair|settee", a: [0.5, 0.7, 0.9, 0.9, 0.9, 0.8] },
    Furnishing { key: "bed", pattern: "(?i)bed\\b|mattress", a: [0.4, 0.6, 0.8, 0.9, 0.9, 0.8] },
    Furnishing { key: "wardrobe", pattern: "(?i)wardrobe|closet", a: [0.1, 0.15, 0.2, 0.25, 0.3, 0.3] },
    Furnishing { key: "chair", pattern: "(?i)chair|stool", a: [0.03, 0.04, 0.06, 0.08, 0.09, 0.09] },
    Furnishing { key: "hard", pattern: "(?i)table|desk|cabinet|shelf|sink|lavatory|wc\\b|toilet|bath|shower", a: [0.02, 0.03, 0.04, 0.05, 0.06, 0.06] },
];

/// The typical material with this key.
pub fn material(key: &str) -> Option<&'static Material> {
    MATERIALS.iter().find(|m| m.key == key)
}

/// `materialKeys(kind)`: the materials usable at `kind`, in table order (the `any` kind always applies).
pub fn material_keys(kind: &str) -> Vec<&'static str> {
    MATERIALS
        .iter()
        .filter(|m| m.kind == kind || m.kind == "any")
        .map(|m| m.key)
        .collect()
}

/// `furnishingFor(name)`: the first furnishing rule matching the name, or `None`.
pub fn furnishing_for(name: &str) -> Option<&'static Furnishing> {
    for f in &FURNISHINGS {
        if let Ok(re) = regex::Regex::new(f.pattern) {
            if re.is_match(name) {
                return Some(f);
            }
        }
    }
    None
}

/// Air temperature (°C), relative humidity (%), pressure (kPa) and whether air absorption is counted.
#[derive(Debug, Clone, PartialEq)]
pub struct Env {
    pub t: f64,
    pub rh: f64,
    pub p: f64,
    pub air: bool,
}

impl Default for Env {
    fn default() -> Self {
        Env { t: 20.0, rh: 50.0, p: 101.325, air: true }
    }
}

/// ISO 9613-1 pure-tone attenuation in dB per metre (temperature °C, relative humidity %, pressure kPa).
pub fn air_absorption(f: f64, e: &Env) -> f64 {
    let tk = e.t + 273.15;
    let t0 = 293.15;
    let pr = 101.325;
    let t01 = 273.16;
    let csat = -6.8346 * (t01 / tk).powf(1.261) + 4.6151;
    let psat = pr * 10f64.powf(csat);
    let h = e.rh * (psat / e.p);
    let fro = (e.p / pr) * (24.0 + 4.04e4 * h * (0.02 + h) / (0.391 + h));
    let frn = (e.p / pr)
        * (tk / t0).powf(-0.5)
        * (9.0 + 280.0 * h * (-4.170 * ((tk / t0).powf(-1.0 / 3.0) - 1.0)).exp());
    8.686
        * f
        * f
        * (1.84e-11 * (pr / e.p) * (tk / t0).sqrt()
            + (tk / t0).powf(-2.5)
                * (0.01275 * (-2239.1 / tk).exp() / (fro + f * f / fro)
                    + 0.1068 * (-3352.0 / tk).exp() / (frn + f * f / frn)))
}

/// Energy absorption of the air in 1/m: the dB figure over 10 log10(e).
pub fn air_m(f: f64, e: &Env) -> f64 {
    air_absorption(f, e) / 4.343
}

/// One room surface: a material key and/or an explicit alpha array, with its area in m².
#[derive(Debug, Clone, Default)]
pub struct Surface {
    pub key: Option<String>,
    pub name: Option<String>,
    pub area_m2: f64,
    pub alpha: Option<[f64; 6]>,
}

/// An extra absorber (people, a curtain, a furnishing): its m² sabins per band.
#[derive(Debug, Clone, Default)]
pub struct Extra {
    pub name: Option<String>,
    pub a: [f64; 6],
}

/// A room for the statistical calculation.
#[derive(Debug, Clone, Default)]
pub struct Room {
    pub volume_m3: f64,
    pub surfaces: Vec<Surface>,
    pub extra: Vec<Extra>,
    /// Length-to-height ratio for the aspect note.
    pub aspect: f64,
    /// Uneven absorption flag for the note.
    pub uneven: bool,
}

/// One band's result.
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub f: f64,
    /// Absorption A (m² sabins).
    pub a: f64,
    pub alpha: f64,
    pub air: f64,
    pub sabine: f64,
    pub eyring: f64,
    pub t: f64,
}

/// The two mid bands (500 Hz and 1 kHz) averaged.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mid {
    pub sabine: f64,
    pub eyring: f64,
    pub t: f64,
}

/// A note on the result: a lang key and its numeric variable (`V` or `ratio`).
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub key: &'static str,
    pub var: Option<(&'static str, f64)>,
}

/// The result of `reverb`: `ok` with volume/area/bands/mean/mid/notes, or a `reason` (`noroom`/`nomaterial`).
#[derive(Debug, Clone, PartialEq)]
pub struct Reverb {
    pub ok: bool,
    pub reason: Option<&'static str>,
    pub key: Option<String>,
    pub notes: Vec<Note>,
    pub volume: f64,
    pub area: f64,
    pub bands: Vec<Band>,
    pub mean: f64,
    pub mid: Mid,
    pub mean_free_path: f64,
    pub dims: f64,
}

impl Reverb {
    fn fail(reason: &'static str, key: Option<String>) -> Reverb {
        Reverb {
            ok: false,
            reason: Some(reason),
            key,
            notes: Vec::new(),
            volume: 0.0,
            area: 0.0,
            bands: Vec::new(),
            mean: 0.0,
            mid: Mid::default(),
            mean_free_path: 0.0,
            dims: 0.0,
        }
    }
}

/// `reverb(room, env)`.
pub fn reverb(room: &Room, env: &Env) -> Reverb {
    let v = room.volume_m3;
    let mut notes: Vec<Note> = Vec::new();
    // surfaces: material alpha when none is given, areas over 0 kept.
    let mut surfaces: Vec<(f64, Option<[f64; 6]>, Option<String>)> = Vec::new();
    for s in &room.surfaces {
        let alpha = s.alpha.or_else(|| s.key.as_deref().and_then(material).map(|m| m.alpha));
        if s.area_m2 > 0.0 {
            surfaces.push((s.area_m2, alpha, s.key.clone()));
        }
    }
    if !(v > 0.0) || surfaces.is_empty() {
        return Reverb::fail("noroom", None);
    }
    for (_, alpha, key) in &surfaces {
        if alpha.is_none() {
            return Reverb::fail("nomaterial", key.clone());
        }
    }
    let s_total: f64 = surfaces.iter().map(|(a, _, _)| *a).sum();
    let mut bands = Vec::new();
    for (i, f) in BANDS.iter().enumerate() {
        let mut sa: f64 = surfaces
            .iter()
            .filter_map(|(a, alpha, _)| alpha.map(|al| a * al.get(i).copied().unwrap_or(0.0)))
            .sum();
        sa += room.extra.iter().map(|x| x.a.get(i).copied().unwrap_or(0.0)).sum::<f64>();
        let alpha = (sa / s_total).min(0.999);
        let air = if env.air { 4.0 * air_m(*f, env) * v } else { 0.0 };
        let sabine = C * v / (sa + air);
        let eyring = C * v / (-s_total * (1.0 - alpha).ln() + air);
        bands.push(Band { f: *f, a: sa, alpha, air, sabine, eyring, t: 0.0 });
    }
    for b in &mut bands {
        b.t = if b.alpha > 0.2 { b.eyring } else { b.sabine };
    }
    let mean = bands.iter().map(|b| b.alpha).sum::<f64>() / bands.len() as f64;
    let (b2, b3) = (bands.get(2).cloned().unwrap_or_default(), bands.get(3).cloned().unwrap_or_default());
    let mid = Mid {
        sabine: (b2.sabine + b3.sabine) / 2.0,
        eyring: (b2.eyring + b3.eyring) / 2.0,
        t: (b2.t + b3.t) / 2.0,
    };
    let dims = v.cbrt();
    if v < 30.0 {
        notes.push(Note { key: "ac.note.small", var: Some(("V", round(v))) });
    }
    if room.aspect > 3.0 {
        notes.push(Note { key: "ac.note.aspect", var: Some(("ratio", round(room.aspect * 10.0) / 10.0)) });
    }
    if bands.iter().any(|b| b.alpha > 0.2) {
        notes.push(Note { key: "ac.note.dead", var: None });
    }
    if room.uneven {
        notes.push(Note { key: "ac.note.uneven", var: None });
    }
    Reverb {
        ok: true,
        reason: None,
        key: None,
        notes,
        volume: v,
        area: s_total,
        bands,
        mean,
        mid,
        mean_free_path: 4.0 * v / s_total,
        dims,
    }
}

/// Placeholder to keep `Band::default()` available through `#[derive(Default)]`-free struct: see `unwrap_or_default`.
impl Default for Band {
    fn default() -> Self {
        Band { f: 0.0, a: 0.0, alpha: 0.0, air: 0.0, sabine: 0.0, eyring: 0.0, t: 0.0 }
    }
}

/// One room the reverberation problems are checked for: its name, result and optional plan position.
pub struct RtRoom<'a> {
    pub name: &'a str,
    pub res: &'a Reverb,
    pub at: Option<[f64; 2]>,
}

/// `rtProblems`'s problem record, in the shared Problems shape.
#[derive(Debug, Clone, PartialEq)]
pub struct RtProblem {
    pub code: &'static str,
    pub severity: &'static str,
    pub msg_key: &'static str,
    pub vars: BTreeMap<&'static str, J>,
    pub text: String,
    pub target: f64,
    pub found: f64,
    pub at: Option<[f64; 2]>,
}

impl RtProblem {
    /// The JSON shape `rtProblems` returns.
    pub fn to_json(&self) -> J {
        let mut msg = serde_json::Map::new();
        msg.insert("key".into(), J::String(self.msg_key.into()));
        msg.insert("vars".into(), J::Object(self.vars.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect()));
        let mut o = serde_json::Map::new();
        o.insert("code".into(), J::String(self.code.into()));
        o.insert("severity".into(), J::String(self.severity.into()));
        o.insert("msg".into(), J::Object(msg));
        o.insert("text".into(), J::String(self.text.clone()));
        o.insert(
            "req".into(),
            serde_json::json!({"op": "<=", "value": jn(self.target), "unit": "s"}),
        );
        o.insert("found".into(), serde_json::json!({"value": jn(self.found), "unit": "s"}));
        o.insert("source".into(), serde_json::json!({"kind": "engine", "name": "bimcraft.acoustics"}));
        if let Some(at) = self.at {
            o.insert("where".into(), serde_json::json!({"space": "2d", "at": [jn(at[0]), jn(at[1])]}));
        }
        J::Object(o)
    }
}

/// `rtProblems(rooms, { target, t })`: the mid-band reverberation over the person's own target, with the absorption
/// that would meet it. `say(key, vars)` is the caller's translation of `ac.p.rt`; without it the English fallback
/// text is kept.
pub fn rt_problems(
    rooms: &[RtRoom<'_>],
    target: Option<f64>,
    say: Option<&dyn Fn(&str, &BTreeMap<String, String>) -> String>,
) -> Vec<RtProblem> {
    let Some(target) = target.filter(|t| *t > 0.0) else { return Vec::new() };
    let mut out = Vec::new();
    for r in rooms {
        if !r.res.ok {
            continue;
        }
        let t_val = round(r.res.mid.t * 100.0) / 100.0;
        if t_val > target + 1e-9 {
            let a2 = r.res.bands.get(2).map_or(0.0, |b| b.a);
            let a3 = r.res.bands.get(3).map_or(0.0, |b| b.a);
            let need = round((0.0f64).max(r.res.volume * C / target - (a2 + a3) / 2.0));
            let mut vars: BTreeMap<&'static str, J> = BTreeMap::new();
            vars.insert("room", J::String(r.name.to_string()));
            vars.insert("t", jn(t_val));
            vars.insert("target", jn(target));
            vars.insert("a", jn(need));
            let en = format!(
                "{}: reverberation {} s at mid frequencies, over your {} s target. About {} m² more absorption would bring it down.",
                r.name,
                num_str(t_val),
                num_str(target),
                num_str(need)
            );
            let text = match say {
                Some(f) => {
                    let sv: BTreeMap<String, String> = vars
                        .iter()
                        .map(|(k, v)| {
                            let s = match v {
                                J::Number(n) => n.as_f64().map_or_else(|| v.to_string(), num_str),
                                J::String(s) => s.clone(),
                                other => other.to_string(),
                            };
                            ((*k).to_string(), s)
                        })
                        .collect();
                    f("ac.p.rt", &sv)
                }
                None => en,
            };
            out.push(RtProblem {
                code: "acoustics.rt",
                severity: "warning",
                msg_key: "ac.p.rt",
                vars,
                text,
                target,
                found: t_val,
                at: r.at,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn concrete(area: f64) -> Surface {
        Surface { key: Some("concrete".into()), name: None, area_m2: area, alpha: None }
    }
    fn by_key(key: &str, area: f64) -> Surface {
        Surface { key: Some(key.into()), name: None, area_m2: area, alpha: None }
    }

    #[test]
    fn acoustics_air_materials_and_reverb() {
        // Node oracle values from app/acoustics.js (2026-12-20).
        assert_eq!(material_keys("floor"), vec!["concrete", "plaster", "gypsum", "wood-floor", "vinyl-floor", "carpet", "curtain"]);
        assert_eq!(material_keys("wall"), vec!["concrete", "brick", "plaster", "gypsum", "wood-panel", "curtain"]);
        assert_eq!(MATERIALS.len(), 13);
        assert_eq!(furnishing_for("Big Sofa").map(|f| f.key), Some("sofa"));
        assert_eq!(furnishing_for("a bedroom bed").map(|f| f.key), Some("bed"));
        assert_eq!(furnishing_for("plant").map(|f| f.key), None);
        assert_eq!(furnishing_for("WC").map(|f| f.key), Some("hard"));

        let env = Env::default();
        assert!(approx(air_absorption(1000.0, &env), 0.004664731873821476));
        assert!(approx(air_absorption(500.0, &Env { t: 20.0, rh: 50.0, p: 101.325, air: true }), 0.002728134134938444));
        assert!(approx(air_absorption(2000.0, &Env { t: 15.0, rh: 70.0, p: 95.0, air: true }), 0.008737664566535689));
        assert!(approx(air_m(1000.0, &env), 0.0010740805604009846));

        let room = Room {
            volume_m3: 60.0,
            surfaces: vec![by_key("concrete", 25.0), by_key("gypsum", 63.0), by_key("carpet", 25.0)],
            extra: vec![Extra { name: Some("people".into()), a: [1.5, 2.1, 2.52, 2.76, 3.0, 3.0] }],
            aspect: 0.0,
            uneven: false,
        };
        let r = reverb(&room, &env);
        assert!(r.ok);
        assert_eq!((r.volume, r.area), (60.0, 113.0));
        assert!(approx(r.mean, 0.15331858407079646));
        assert!(approx(r.mid.sabine, 0.8077539061125476));
        assert!(approx(r.mid.eyring, 0.7655378660706483));
        assert!(approx(r.mid.t, 0.8077539061125476));
        assert!(approx(r.mean_free_path, 2.1238938053097347));
        assert!(approx(r.dims, 3.9148676411688634));
        assert_eq!(r.notes.len(), 1);
        assert_eq!(r.notes[0].key, "ac.note.dead");
        assert_eq!(r.bands.len(), 6);
        assert!(approx(r.bands[0].a, 20.52));
        assert!(approx(r.bands[0].alpha, 0.1815929203539823));
        assert!(approx(r.bands[0].air, 0.024303383491512464));
        assert!(approx(r.bands[0].sabine, 0.4702033366467098));
        assert!(approx(r.bands[0].eyring, 0.42613288330615173));
        assert!(approx(r.bands[0].t, 0.4702033366467098));
        assert!(approx(r.bands[4].alpha, 0.2027433628318584));
        assert_eq!(r.bands[4].f, 2000.0);
        assert!(approx(r.bands[4].t, 0.3694106990981324));
        assert!(approx(r.bands[5].t, 0.3140569437639101));

        let room2 = Room {
            volume_m3: 20.0,
            surfaces: vec![by_key("concrete", 10.0), by_key("glass", 5.0)],
            extra: Vec::new(),
            aspect: 3.26,
            uneven: true,
        };
        let r2 = reverb(&room2, &Env { air: false, ..Env::default() });
        assert!(approx(r2.mean, 0.06833333333333334));
        assert!(approx(r2.mid.sabine, 3.476136363636364));
        assert!(approx(r2.mid.eyring, 3.3676316704051055));
        assert!(approx(r2.mid.t, 3.476136363636364));
        assert_eq!(r2.bands[0].air, 0.0);
        assert!(approx(r2.bands[0].sabine, 1.7405405405405405));
        let nk: Vec<&str> = r2.notes.iter().map(|n| n.key).collect();
        assert_eq!(nk, vec!["ac.note.small", "ac.note.aspect", "ac.note.uneven"]);
        assert_eq!(r2.notes[0].var, Some(("V", 20.0)));
        assert_eq!(r2.notes[1].var, Some(("ratio", 3.3)));

        // refusals.
        let empty = reverb(&Room { volume_m3: 0.0, ..Room::default() }, &env);
        assert!(!empty.ok);
        assert_eq!(empty.reason, Some("noroom"));
        let nomat = reverb(&Room { volume_m3: 10.0, surfaces: vec![by_key("nope", 5.0)], ..Room::default() }, &env);
        assert_eq!((nomat.ok, nomat.reason, nomat.key.as_deref()), (false, Some("nomaterial"), Some("nope")));
        let noarea = reverb(&Room { volume_m3: 10.0, surfaces: vec![concrete(0.0)], ..Room::default() }, &env);
        assert_eq!((noarea.ok, noarea.reason), (false, Some("noroom")));
    }

    #[test]
    fn acoustics_rt_problems() {
        // Node oracle values from app/acoustics.js (2026-12-20).
        let env = Env::default();
        let room = Room {
            volume_m3: 60.0,
            surfaces: vec![by_key("concrete", 25.0), by_key("gypsum", 63.0), by_key("carpet", 25.0)],
            extra: vec![Extra { name: Some("people".into()), a: [1.5, 2.1, 2.52, 2.76, 3.0, 3.0] }],
            ..Room::default()
        };
        let live = reverb(&room, &env);
        let quiet = reverb(
            &Room {
                volume_m3: 100.0,
                surfaces: vec![by_key("ceiling-tile", 100.0), by_key("carpet", 100.0), by_key("gypsum", 100.0)],
                ..Room::default()
            },
            &env,
        );
        let probs = rt_problems(
            &[RtRoom { name: "Living", res: &live, at: Some([1.0, 2.0]) }, RtRoom { name: "Quiet", res: &quiet, at: None }],
            Some(0.6),
            None,
        );
        assert_eq!(probs.len(), 1);
        let p = &probs[0];
        assert_eq!((p.code, p.severity, p.msg_key), ("acoustics.rt", "warning", "ac.p.rt"));
        assert_eq!(p.found, 0.81);
        assert_eq!(p.target, 0.6);
        assert_eq!(p.text, "Living: reverberation 0.81 s at mid frequencies, over your 0.6 s target. About 4 m² more absorption would bring it down.");
        let js = p.to_json();
        assert_eq!(js["msg"]["key"], "ac.p.rt");
        assert_eq!(js["msg"]["vars"], serde_json::json!({"a": 4.0, "room": "Living", "t": 0.81, "target": 0.6}));
        assert_eq!(js["req"], serde_json::json!({"op": "<=", "value": 0.6, "unit": "s"}));
        assert_eq!(js["found"], serde_json::json!({"value": 0.81, "unit": "s"}));
        assert_eq!(js["source"], serde_json::json!({"kind": "engine", "name": "bimcraft.acoustics"}));
        assert_eq!(js["where"], serde_json::json!({"space": "2d", "at": [1.0, 2.0]}));
        // the translation callback sees the key and its variables.
        let say = |key: &str, vars: &BTreeMap<String, String>| format!("{key}|{}|{}", vars.get("room").map(String::as_str).unwrap_or(""), vars.get("a").map(String::as_str).unwrap_or(""));
        let tr = rt_problems(&[RtRoom { name: "Living", res: &live, at: None }], Some(0.6), Some(&say));
        assert_eq!(tr[0].text, "ac.p.rt|Living|4");
        assert!(rt_problems(&[RtRoom { name: "Living", res: &live, at: None }], None, None).is_empty());
        assert!(rt_problems(&[RtRoom { name: "Living", res: &live, at: None }], Some(0.0), None).is_empty());
    }
}

//! pack.js — the future-climate DATA PACK (0.9 EG.46): CMIP6 downscaled data as a data add-on. DOM-free, no imports.
//! The engines never hold a climate number of their own: every figure comes from a pack, and every pack names its
//! source, licence and date.
//!
//!   FORMAT 'cadcraft-climate-futures' v1:
//!   { format, version: 1, id, name, sample: bool, note,
//!     source: { name, url, license, retrieved }, method, baseline: '1995-2014',
//!     locations: [{ id, name, lat, lon, coastal: bool,
//!       futures: { '<scenario>-<horizon>': { window: '2041-2060', models, years,
//!                  dTmean: [12 °C], dTmax: [12 °C], dTmin: [12 °C],     monthly change of the mean, the daily
//!                  maximum and the daily minimum
//!                  dRH: [12 % points], dGhiPct: [12 %] (optional),       monthly change of relative humidity (points)
//!                  and of sunshine (per cent)
//!                  slrM, slrBasis,                                          sea-level rise (m) against the baseline,
//!                  and where it came from
//!                  rx1dayPct, fwiPct } } }],                                wettest-day rainfall change (%) and
//!                  fire-weather index change (%)
//!     global: { futures: { '<scenario>-<horizon>': { dT, slrM, rx1dayPct, basis } } } }      the fallback far from
//!     every location, said as such
//!
//!   SCENARIOS ['ssp245', 'ssp585'], HORIZONS [2050, 2080]
//!   readPack(textOrObject)                     → { ok, pack, errors }   validated; values outside plain physical
//!                                                  ranges are refused, not clipped
//!   futureAt(pack, { lat, lon, locationId, scenario, horizon, maxKm }) → { ok, key, loc, distanceKm, global, d,
//!                                                  notes }   d = the deltas (monthly arrays filled)
//!   nearest(pack, lat, lon)                    → { loc, km } | null
//!   distanceKm(lat1, lon1, lat2, lon2)          great circle, R = 6371 km

use serde_json::Value as J;

use crate::js::{max, min, num_str};

pub const FORMAT: &str = "cadcraft-climate-futures";
pub const SCENARIOS: [&str; 2] = ["ssp245", "ssp585"];
pub const HORIZONS: [u32; 2] = [2050, 2080];

/// `WINDOWS`: the horizon → its 20-year window label.
pub fn window_of(horizon: u32) -> Option<&'static str> {
    match horizon {
        2050 => Some("2041-2060"),
        2080 => Some("2071-2090"),
        _ => None,
    }
}

const MONTHLY: [(&str, f64, f64); 5] =
    [("dTmean", -15.0, 20.0), ("dTmax", -15.0, 20.0), ("dTmin", -15.0, 20.0), ("dRH", -50.0, 50.0), ("dGhiPct", -60.0, 60.0)];
const SCALAR: [(&str, f64, f64); 4] = [("slrM", -2.0, 5.0), ("rx1dayPct", -80.0, 300.0), ("fwiPct", -90.0, 1000.0), ("dT", -5.0, 15.0)];

/// `Number(v)` over a JSON value: none/missing → NaN, null → 0, booleans → 0/1, trimmed strings parsed.
fn js_num(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => {
            let t = s.trim();
            if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) }
        }
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        _ => f64::NAN,
    }
}

fn js_str(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(0.0)),
        Some(J::Bool(b)) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        _ => String::new(),
    }
}

/// `clip(v, n)`: control characters blanked, whitespace collapsed to one space, trimmed, at most n characters.
fn clip(v: Option<&J>, n: usize) -> String {
    let s = js_str(v);
    let mut out = String::new();
    let mut space = false;
    for c in s.chars() {
        if c.is_control() || c.is_whitespace() {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    out.chars().take(n).collect()
}

fn jn(v: f64) -> J {
    match serde_json::Number::from_f64(v) {
        Some(n) => J::Number(n),
        None => J::Null,
    }
}

/// One validated future: the window, the model count, the monthly deltas and the scalars.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClimateFuture {
    pub window: String,
    pub models: Option<f64>,
    pub years: Option<f64>,
    pub slr_basis: String,
    pub basis: String,
    pub d_t_mean: Option<[f64; 12]>,
    pub d_t_max: Option<[f64; 12]>,
    pub d_t_min: Option<[f64; 12]>,
    pub d_rh: Option<[f64; 12]>,
    pub d_ghi_pct: Option<[f64; 12]>,
    pub slr_m: Option<f64>,
    pub rx1day_pct: Option<f64>,
    pub fwi_pct: Option<f64>,
    pub d_t: Option<f64>,
}

impl ClimateFuture {
    fn monthly(&self, k: &str) -> Option<[f64; 12]> {
        match k {
            "dTmean" => self.d_t_mean,
            "dTmax" => self.d_t_max,
            "dTmin" => self.d_t_min,
            "dRH" => self.d_rh,
            _ => self.d_ghi_pct,
        }
    }
    fn set_monthly(&mut self, k: &str, v: [f64; 12]) {
        match k {
            "dTmean" => self.d_t_mean = Some(v),
            "dTmax" => self.d_t_max = Some(v),
            "dTmin" => self.d_t_min = Some(v),
            "dRH" => self.d_rh = Some(v),
            _ => self.d_ghi_pct = Some(v),
        }
    }
    fn scalar(&self, k: &str) -> Option<f64> {
        match k {
            "slrM" => self.slr_m,
            "rx1dayPct" => self.rx1day_pct,
            "fwiPct" => self.fwi_pct,
            _ => self.d_t,
        }
    }
    fn set_scalar(&mut self, k: &str, v: f64) {
        match k {
            "slrM" => self.slr_m = Some(v),
            "rx1dayPct" => self.rx1day_pct = Some(v),
            "fwiPct" => self.fwi_pct = Some(v),
            _ => self.d_t = Some(v),
        }
    }
}

/// A pack's source line: name, url, licence and retrieval date.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PackSource {
    pub name: String,
    pub url: String,
    pub license: String,
    pub retrieved: String,
}

/// One pack location with its futures (in the pack's order).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PackLocation {
    pub id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub coastal: bool,
    pub futures: Vec<(String, ClimateFuture)>,
}

/// The pack's global fallback futures.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PackGlobal {
    pub futures: Vec<(String, ClimateFuture)>,
}

/// The validated pack.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClimatePack {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub name: String,
    pub sample: bool,
    pub note: String,
    pub method: String,
    pub baseline: String,
    pub source: PackSource,
    pub locations: Vec<PackLocation>,
    pub global: PackGlobal,
}

impl ClimatePack {
    fn future_at_loc(&self, li: usize, key: &str) -> Option<&ClimateFuture> {
        self.locations.get(li)?.futures.iter().find(|(k, _)| k == key).map(|(_, f)| f)
    }
    fn global_future(&self, key: &str) -> Option<&ClimateFuture> {
        self.global.futures.iter().find(|(k, _)| k == key).map(|(_, f)| f)
    }
}

/// `readPack`'s answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReadPack {
    pub ok: bool,
    pub pack: ClimatePack,
    pub errors: Vec<String>,
}

/// `distanceKm(lat1, lon1, lat2, lon2)`: the great-circle distance, R = 6371 km.
pub fn distance_km(a1: f64, o1: f64, a2: f64, o2: f64) -> f64 {
    let r = std::f64::consts::PI / 180.0;
    let da = (a2 - a1) * r;
    let d_o = (o2 - o1) * r;
    let h = (da / 2.0).sin().powi(2) + (a1 * r).cos() * (a2 * r).cos() * (d_o / 2.0).sin().powi(2);
    2.0 * 6371.0 * min(1.0, max(0.0, h).sqrt()).asin()
}

fn key_ok(k: &str) -> bool {
    k.len() == 11
        && k.starts_with("ssp")
        && k.as_bytes()[3..6].iter().all(|c| c.is_ascii_digit())
        && k.as_bytes()[6] == b'-'
        && k.as_bytes()[7..11].iter().all(|c| c.is_ascii_digit())
}

fn clean_future(f: Option<&J>, fk: &str, errors: &mut Vec<String>, global: bool) -> Option<ClimateFuture> {
    let Some(obj) = f.and_then(|v| v.as_object()) else {
        errors.push(format!("{fk}: not an object"));
        return None;
    };
    let mut out = ClimateFuture {
        window: clip(obj.get("window"), 20),
        models: {
            let v = js_num(obj.get("models"));
            if v.is_finite() && v != 0.0 { Some(v) } else { None }
        },
        years: {
            let v = js_num(obj.get("years"));
            if v.is_finite() && v != 0.0 { Some(v) } else { None }
        },
        slr_basis: clip(obj.get("slrBasis"), 200),
        basis: clip(obj.get("basis"), 200),
        ..ClimateFuture::default()
    };
    if !global {
        for (k, lo, hi) in MONTHLY {
            let Some(v) = obj.get(k).filter(|v| !v.is_null()) else { continue };
            let arr: Option<[f64; 12]> = match v.as_array() {
                Some(a) if a.len() == 12 => {
                    let mut r = [0.0_f64; 12];
                    let mut good = true;
                    for (i, x) in a.iter().enumerate() {
                        let n = js_num(Some(x));
                        if !n.is_finite() || n < lo || n > hi {
                            good = false;
                            break;
                        }
                        r[i] = n;
                    }
                    if good { Some(r) } else { None }
                }
                _ => None,
            };
            match arr {
                Some(r) => out.set_monthly(k, r),
                None => {
                    errors.push(format!("{fk}: {k} must be 12 numbers between {lo} and {hi}"));
                }
            }
        }
    }
    for (k, lo, hi) in SCALAR {
        let Some(v) = obj.get(k).filter(|v| !v.is_null()) else { continue };
        let n = js_num(Some(v));
        if !n.is_finite() || n < lo || n > hi {
            errors.push(format!("{fk}: {k} must be between {lo} and {hi}"));
            continue;
        }
        out.set_scalar(k, n);
    }
    Some(out)
}

/// `readPack(jsonValue)`: the pack validated (`ok` and the errors; ranges refused, not clipped).
pub fn read_pack_json(j: &J) -> ReadPack {
    let mut errors: Vec<String> = Vec::new();
    if !j.is_object() || j.get("format").and_then(|v| v.as_str()) != Some(FORMAT) {
        return ReadPack { ok: false, pack: ClimatePack::default(), errors: vec!["format".to_string()] };
    }
    if js_num(j.get("version")) != 1.0 {
        return ReadPack { ok: false, pack: ClimatePack::default(), errors: vec!["version".to_string()] };
    }
    let src = j.get("source").filter(|v| v.is_object()).unwrap_or(&J::Null);
    let mut pack = ClimatePack {
        format: FORMAT.to_string(),
        version: 1,
        id: {
            let s = clip(j.get("id"), 60);
            if s.is_empty() { "pack".to_string() } else { s }
        },
        name: clip(j.get("name"), 120),
        sample: j.get("sample").and_then(|v| v.as_bool()) == Some(true),
        note: clip(j.get("note"), 600),
        method: clip(j.get("method"), 900),
        baseline: {
            let s = clip(j.get("baseline"), 20);
            if s.is_empty() { "1995-2014".to_string() } else { s }
        },
        source: PackSource {
            name: clip(src.get("name"), 200),
            url: clip(src.get("url"), 300),
            license: clip(src.get("license"), 160),
            retrieved: clip(src.get("retrieved"), 20),
        },
        locations: Vec::new(),
        global: PackGlobal::default(),
    };
    if pack.source.name.is_empty() || pack.source.license.is_empty() {
        errors.push("source: name and license are required".to_string());
    }
    let locs: Vec<&J> = j.get("locations").and_then(|v| v.as_array()).map(|a| a.iter().take(5000).collect()).unwrap_or_default();
    for (i, l) in locs.iter().enumerate() {
        let lat = js_num(l.get("lat"));
        let lon = js_num(l.get("lon"));
        if !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
            errors.push(format!("location {}: lat/lon", i + 1));
            continue;
        }
        let id = {
            let s = clip(l.get("id"), 60);
            if s.is_empty() { format!("loc{}", i + 1) } else { s }
        };
        let mut loc = PackLocation {
            id,
            name: clip(l.get("name"), 120),
            lat,
            lon,
            coastal: l.get("coastal").and_then(|v| v.as_bool()) == Some(true),
            futures: Vec::new(),
        };
        if let Some(J::Object(fs)) = l.get("futures") {
            for (k, f) in fs {
                if !key_ok(k) {
                    errors.push(format!("{}: key {}", loc.id, k));
                    continue;
                }
                if let Some(c) = clean_future(Some(f), &format!("{} {}", loc.id, k), &mut errors, false) {
                    loc.futures.push((k.clone(), c));
                }
            }
        }
        pack.locations.push(loc);
    }
    if let Some(J::Object(gfs)) = j.pointer("/global/futures") {
        for (k, f) in gfs {
            if !key_ok(k) {
                errors.push(format!("global: key {k}"));
                continue;
            }
            if let Some(c) = clean_future(Some(f), &format!("global {k}"), &mut errors, true) {
                pack.global.futures.push((k.clone(), c));
            }
        }
    }
    if pack.locations.is_empty() && pack.global.futures.is_empty() {
        errors.push("empty".to_string());
    }
    let ok = errors.is_empty();
    ReadPack { ok, pack, errors }
}

/// `readPack(text)`: the pack text parsed and validated (`big` over 5 MB, `json` when it does not parse).
pub fn read_pack_str(text: &str) -> ReadPack {
    if text.len() > 5_000_000 {
        return ReadPack { ok: false, pack: ClimatePack::default(), errors: vec!["big".to_string()] };
    }
    match serde_json::from_str::<J>(text) {
        Ok(j) => read_pack_json(&j),
        Err(_) => ReadPack { ok: false, pack: ClimatePack::default(), errors: vec!["json".to_string()] },
    }
}

/// `nearest(pack, lat, lon)`: the location index and its distance in km, or none when the pack has no location.
pub fn nearest(pack: &ClimatePack, lat: f64, lon: f64) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64)> = None;
    for (i, loc) in pack.locations.iter().enumerate() {
        let km = distance_km(lat, lon, loc.lat, loc.lon);
        if best.is_none_or(|b| km < b.1) {
            best = Some((i, km));
        }
    }
    best
}

/// `futureAt`'s options. Defaults: scenario ssp245, horizon 2050, maxKm 100.
#[derive(Debug, Clone, PartialEq)]
pub struct FutureOpt {
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub location_id: Option<String>,
    pub scenario: String,
    pub horizon: u32,
    pub max_km: f64,
}

impl Default for FutureOpt {
    fn default() -> Self {
        FutureOpt { lat: None, lon: None, location_id: None, scenario: "ssp245".to_string(), horizon: 2050, max_km: 100.0 }
    }
}

/// The deltas of the chosen future (monthly arrays always filled).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FutureD {
    pub window: String,
    pub models: Option<f64>,
    pub years: Option<f64>,
    pub slr_basis: String,
    pub basis: String,
    pub d_t_mean: [f64; 12],
    pub d_t_max: [f64; 12],
    pub d_t_min: [f64; 12],
    pub d_rh: [f64; 12],
    pub d_ghi_pct: [f64; 12],
    pub slr_m: Option<f64>,
    pub rx1day_pct: Option<f64>,
    pub fwi_pct: Option<f64>,
}

/// `futureAt`'s answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FutureOut {
    pub ok: bool,
    pub key: String,
    pub scenario: String,
    pub horizon: u32,
    pub loc: Option<usize>,
    pub distance_km: Option<f64>,
    pub global: bool,
    pub d: Option<FutureD>,
    pub notes: Vec<&'static str>,
}

/// `futureAt(pack, { lat, lon, locationId, scenario, horizon, maxKm })`: the deltas for a place and a future.
pub fn future_at(pack: &ClimatePack, o: &FutureOpt) -> FutureOut {
    let key = format!("{}-{}", o.scenario, o.horizon);
    let mut notes: Vec<&'static str> = Vec::new();
    let mut loc: Option<usize> = None;
    let mut km: Option<f64> = None;
    if let Some(id) = &o.location_id
        && !id.is_empty()
    {
        loc = pack.locations.iter().position(|l| &l.id == id);
    }
    let has_ll = o.lat.is_some_and(|v| v.is_finite()) && o.lon.is_some_and(|v| v.is_finite());
    if loc.is_none() && has_ll {
        let (lat, lon) = (o.lat.unwrap_or(f64::NAN), o.lon.unwrap_or(f64::NAN));
        if let Some((i, k)) = nearest(pack, lat, lon) {
            if k <= o.max_km {
                loc = Some(i);
                km = Some(k);
            } else {
                notes.push("far");
            }
        }
    }
    if let Some(i) = loc
        && km.is_none()
        && has_ll
    {
        let l = &pack.locations[i];
        km = Some(distance_km(o.lat.unwrap_or(f64::NAN), o.lon.unwrap_or(f64::NAN), l.lat, l.lon));
    }
    if let Some(i) = loc
        && let Some(f) = pack.future_at_loc(i, &key)
        && let Some(dt) = f.d_t_mean
    {
        let mut d = FutureD {
            window: f.window.clone(),
            models: f.models,
            years: f.years,
            slr_basis: f.slr_basis.clone(),
            basis: f.basis.clone(),
            d_t_mean: dt,
            d_t_max: f.d_t_max.unwrap_or(dt),
            d_t_min: f.d_t_min.unwrap_or(dt),
            d_rh: f.d_rh.unwrap_or([0.0; 12]),
            d_ghi_pct: f.d_ghi_pct.unwrap_or([0.0; 12]),
            slr_m: f.slr_m,
            rx1day_pct: f.rx1day_pct,
            fwi_pct: f.fwi_pct,
        };
        if f.d_t_max.is_none() || f.d_t_min.is_none() {
            notes.push("shiftonly");
        }
        let g = pack.global_future(&key);
        if d.slr_m.is_none()
            && let Some(gv) = g.and_then(|g| g.slr_m)
        {
            d.slr_m = Some(gv);
            d.slr_basis =
                g.map(|g| if g.basis.is_empty() { "global".to_string() } else { g.basis.clone() }).unwrap_or_else(|| "global".to_string());
            notes.push("slrglobal");
        }
        if d.rx1day_pct.is_none()
            && let Some(rv) = g.and_then(|g| g.rx1day_pct)
        {
            d.rx1day_pct = Some(rv);
            notes.push("rainglobal");
        }
        return FutureOut {
            ok: true,
            key,
            scenario: o.scenario.clone(),
            horizon: o.horizon,
            loc: Some(i),
            distance_km: km,
            global: false,
            d: Some(d),
            notes,
        };
    }
    let Some(g) = pack.global_future(&key) else {
        notes.push("nodata");
        return FutureOut {
            ok: false,
            key,
            scenario: o.scenario.clone(),
            horizon: o.horizon,
            loc,
            distance_km: km,
            global: false,
            d: None,
            notes,
        };
    };
    let dt = g.d_t.unwrap_or(0.0);
    notes.push("global");
    let d = FutureD {
        window: g.window.clone(),
        models: g.models,
        years: g.years,
        slr_basis: g.basis.clone(),
        basis: g.basis.clone(),
        d_t_mean: [dt; 12],
        d_t_max: [dt; 12],
        d_t_min: [dt; 12],
        d_rh: [0.0; 12],
        d_ghi_pct: [0.0; 12],
        slr_m: g.slr_m,
        rx1day_pct: g.rx1day_pct,
        fwi_pct: g.fwi_pct,
    };
    FutureOut {
        ok: true,
        key,
        scenario: o.scenario.clone(),
        horizon: o.horizon,
        loc: None,
        distance_km: None,
        global: true,
        d: Some(d),
        notes,
    }
}

#[allow(dead_code)]
fn _j(v: f64) -> J {
    jn(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js::round;
    use serde_json::json;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * max(1.0, max(a.abs(), b.abs()))
    }

    fn m12(v: f64) -> [f64; 12] {
        let mut a = [0.0; 12];
        for (i, x) in a.iter_mut().enumerate() {
            *x = round((v + i as f64 * 0.1) * 100.0) / 100.0;
        }
        a
    }

    fn pack_json() -> J {
        let mm = |v: f64| json!(m12(v).to_vec());
        json!({
            "format": FORMAT, "version": 1, "id": "  test  pack ", "name": "Test\tPack", "sample": true,
            "note": "n".repeat(700), "method": "m\nethod", "baseline": "",
            "source": {"name": "Src", "url": "http://x", "license": "CC0", "retrieved": "2026-01-01"},
            "locations": [
                {"id": "LOC1", "name": "One", "lat": 40.5, "lon": -105.5, "coastal": false, "futures": {
                    "ssp245-2050": {"window": "2041-2060", "models": 20, "years": 20, "dTmean": mm(1.5), "dTmax": mm(3.0), "dTmin": mm(1.0), "dRH": mm(-2.0), "dGhiPct": mm(5.0), "slrM": 0.4, "slrBasis": "ipcc", "rx1dayPct": 8, "fwiPct": 15, "basis": "b", "extra": "dropped"},
                    "ssp585-2050": {"window": "2041-2060", "models": 20, "years": 20, "dTmean": mm(2.5), "dRH": mm(-3.0)},
                }},
                {"id": "LOC2", "name": "Two", "lat": 41.5, "lon": -104.5, "coastal": true, "futures": {}},
            ],
            "global": {"futures": {"ssp245-2050": {"dT": 2.1, "slrM": 0.45, "rx1dayPct": 6, "fwiPct": 12, "basis": "g"}, "ssp585-2080": {"dT": 3.5}}}
        })
    }

    #[test]
    fn climate_pack_as_the_js_oracle() {
        // Node oracle (app/climate/pack.js on the same inputs)
        assert!(close(distance_km(40.0, -105.0, 41.0, -104.0), 139.68863454686704));
        assert_eq!(distance_km(40.0, -105.0, 40.0, -105.0), 0.0);
        assert_eq!(FORMAT, "cadcraft-climate-futures");
        assert_eq!(SCENARIOS, ["ssp245", "ssp585"]);
        assert_eq!(HORIZONS, [2050, 2080]);
        assert_eq!(window_of(2050), Some("2041-2060"));
        assert_eq!(window_of(2080), Some("2071-2090"));
        assert_eq!(window_of(30), None);

        let r = read_pack_str(&pack_json().to_string());
        assert!(r.ok, "{:?}", r.errors);
        assert!(r.errors.is_empty());
        let p = &r.pack;
        assert_eq!(p.id, "test pack");
        assert_eq!(p.name, "Test Pack");
        assert_eq!((p.sample, p.note.len(), p.method.len()), (true, 600, 7));
        assert_eq!(p.baseline, "1995-2014");
        assert_eq!(p.source.name, "Src");
        assert_eq!(p.source.url, "http://x");
        assert_eq!(p.source.license, "CC0");
        assert_eq!(p.source.retrieved, "2026-01-01");
        assert_eq!(p.locations.len(), 2);
        let l0 = &p.locations[0];
        assert_eq!((l0.id.as_str(), l0.name.as_str(), l0.lat, l0.lon, l0.coastal), ("LOC1", "One", 40.5, -105.5, false));
        assert_eq!(l0.futures.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), vec!["ssp245-2050", "ssp585-2050"]);
        let l1 = &p.locations[1];
        assert_eq!(
            (l1.id.as_str(), l1.name.as_str(), l1.lat, l1.lon, l1.coastal, l1.futures.len()),
            ("LOC2", "Two", 41.5, -104.5, true, 0)
        );
        assert_eq!(p.global.futures.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), vec!["ssp245-2050", "ssp585-2080"]);
        let f0 = &l0.futures[0].1;
        assert_eq!(f0.window, "2041-2060");
        assert_eq!((f0.slr_basis.as_str(), f0.basis.as_str()), ("ipcc", "b"));
        assert_eq!((f0.models, f0.years), (Some(20.0), Some(20.0)));
        assert_eq!(
            (f0.d_t_mean, f0.d_t_max, f0.d_t_min, f0.d_rh, f0.d_ghi_pct),
            (Some(m12(1.5)), Some(m12(3.0)), Some(m12(1.0)), Some(m12(-2.0)), Some(m12(5.0)))
        );
        assert_eq!((f0.slr_m, f0.rx1day_pct, f0.fwi_pct), (Some(0.4), Some(8.0), Some(15.0)));
        let f1 = &l0.futures[1].1;
        assert_eq!(f1.window, "2041-2060");
        assert_eq!((f1.slr_basis.as_str(), f1.basis.as_str()), ("", ""));
        assert_eq!((f1.models, f1.years), (Some(20.0), Some(20.0)));
        assert_eq!((f1.d_t_mean, f1.d_t_max, f1.d_t_min, f1.d_rh, f1.d_ghi_pct), (Some(m12(2.5)), None, None, Some(m12(-3.0)), None));
        assert_eq!(f1.slr_m, None);

        // the refusals
        let e = |v: J| read_pack_json(&v).errors;
        assert_eq!(e(json!({})), vec!["format"]);
        assert_eq!(e(json!({"format": FORMAT, "version": 2})), vec!["version"]);
        assert_eq!(
            e(json!({"format": FORMAT, "version": 1, "locations": [{"lat": 95, "lon": 0}], "source": {"name": "s", "license": "l"}})),
            vec!["location 1: lat/lon", "empty"]
        );
        assert_eq!(
            e(
                json!({"format": FORMAT, "version": 1, "locations": [{"id": "A", "lat": 1, "lon": 2, "futures": {"ssp2-2050": {"window": "w"}}}], "source": {"name": "s", "license": "l"}})
            ),
            vec!["A: key ssp2-2050"]
        );
        assert_eq!(
            e(
                json!({"format": FORMAT, "version": 1, "locations": [{"id": "A", "lat": 1, "lon": 2, "futures": {"ssp245-2050": {"dTmean": [1, 2, 3]}}}], "source": {"name": "s", "license": "l"}})
            ),
            vec!["A ssp245-2050: dTmean must be 12 numbers between -15 and 20"]
        );
        assert_eq!(
            e(
                json!({"format": FORMAT, "version": 1, "locations": [{"id": "A", "lat": 1, "lon": 2, "futures": {"ssp245-2050": {"slrM": 9}}}], "source": {"name": "s", "license": "l"}})
            ),
            vec!["A ssp245-2050: slrM must be between -2 and 5"]
        );
        assert_eq!(e(json!({"format": FORMAT, "version": 1, "source": {"name": "s", "license": "l"}})), vec!["empty"]);
        assert_eq!(read_pack_str("{bad json").errors, vec!["json"]);
        assert_eq!(
            e(
                json!({"format": FORMAT, "version": 1, "source": {"name": "", "license": "l"}, "locations": [{"id": "A", "lat": 1, "lon": 2, "futures": {"ssp245-2050": {"dTmean": m12(1.0).to_vec()}}}]})
            ),
            vec!["source: name and license are required"]
        );

        // futureAt
        let a1 = future_at(p, &FutureOpt { location_id: Some("LOC1".into()), ..FutureOpt::default() });
        assert_eq!((a1.ok, a1.loc, a1.distance_km, a1.global), (true, Some(0), None, false));
        assert_eq!(a1.key, "ssp245-2050");
        assert!(a1.notes.is_empty());
        let d1 = a1.d.clone().expect("d");
        assert_eq!(d1.window, "2041-2060");
        assert_eq!((d1.slr_basis.as_str(), d1.basis.as_str()), ("ipcc", "b"));
        assert_eq!((d1.d_t_mean, d1.d_t_max, d1.d_t_min, d1.d_rh, d1.d_ghi_pct), (m12(1.5), m12(3.0), m12(1.0), m12(-2.0), m12(5.0)));
        assert_eq!((d1.slr_m, d1.rx1day_pct, d1.fwi_pct, d1.models, d1.years), (Some(0.4), Some(8.0), Some(15.0), Some(20.0), Some(20.0)));
        let a2 = future_at(p, &FutureOpt { lat: Some(40.4), lon: Some(-105.4), ..FutureOpt::default() });
        assert_eq!((a2.ok, a2.loc, a2.global), (true, Some(0), false));
        assert!(a2.notes.is_empty());
        assert!(close(a2.distance_km.unwrap(), 13.972909089699845));
        assert_eq!(a2.d, a1.d);
        let a3 = future_at(p, &FutureOpt { location_id: Some("LOC1".into()), scenario: "ssp585".into(), ..FutureOpt::default() });
        assert_eq!((a3.ok, a3.loc), (true, Some(0)));
        assert_eq!(a3.key, "ssp585-2050");
        assert_eq!(a3.notes, vec!["shiftonly"]);
        let d3 = a3.d.clone().expect("d");
        assert_eq!((d3.d_t_mean, d3.d_t_max, d3.d_t_min, d3.d_rh, d3.d_ghi_pct), (m12(2.5), m12(2.5), m12(2.5), m12(-3.0), [0.0; 12]));
        assert_eq!((d3.slr_basis.as_str(), d3.basis.as_str()), ("", ""));
        assert_eq!((d3.slr_m, d3.rx1day_pct, d3.fwi_pct, d3.models, d3.years), (None, None, None, Some(20.0), Some(20.0)));
        let a4 = future_at(p, &FutureOpt { lat: Some(0.0), lon: Some(0.0), max_km: 10.0, ..FutureOpt::default() });
        assert_eq!((a4.ok, a4.global, a4.loc, a4.distance_km), (true, true, None, None));
        assert_eq!(a4.notes, vec!["far", "global"]);
        let d4 = a4.d.clone().expect("d");
        assert_eq!((d4.window.as_str(), d4.basis.as_str(), d4.models, d4.years), ("", "g", None, None));
        assert_eq!((d4.slr_m, d4.slr_basis.as_str(), d4.rx1day_pct, d4.fwi_pct), (Some(0.45), "g", Some(6.0), Some(12.0)));
        assert_eq!((d4.d_t_mean, d4.d_t_max, d4.d_t_min, d4.d_rh, d4.d_ghi_pct), ([2.1; 12], [2.1; 12], [2.1; 12], [0.0; 12], [0.0; 12]));
        let a5 =
            future_at(p, &FutureOpt { location_id: Some("LOC1".into()), scenario: "ssp585".into(), horizon: 2080, ..FutureOpt::default() });
        assert_eq!((a5.ok, a5.global, a5.loc), (true, true, None));
        assert_eq!(a5.key, "ssp585-2080");
        assert_eq!(a5.notes, vec!["global"]);
        let d5 = a5.d.clone().expect("d");
        assert_eq!((d5.slr_basis.as_str(), d5.basis.as_str()), ("", ""));
        assert_eq!((d5.slr_m, d5.rx1day_pct, d5.fwi_pct), (None, None, None));
        assert_eq!((d5.d_t_mean, d5.d_t_max, d5.d_t_min), ([3.5; 12], [3.5; 12], [3.5; 12]));
        let a6 = future_at(p, &FutureOpt { lat: Some(41.4), lon: Some(-104.4), max_km: 1000.0, ..FutureOpt::default() });
        assert_eq!((a6.ok, a6.global, a6.loc, a6.distance_km), (true, true, None, None));
        assert_eq!(a6.notes, vec!["global"]);
        // the nearest locations
        let (i, km) = nearest(p, 40.6, -105.4).expect("a location");
        assert_eq!(i, 0);
        assert!(close(km, 13.96528006530102));
        assert_eq!(nearest(p, 41.4, -104.4).map(|n| n.0), Some(1));
        // an unknown location id and no place: the global fallback
        let a7 = future_at(p, &FutureOpt { location_id: Some("NOPE".into()), ..FutureOpt::default() });
        assert_eq!((a7.ok, a7.global, a7.loc), (true, true, None));
        assert_eq!(a7.notes, vec!["global"]);
        // a future the pack does not have at all
        let p2 = read_pack_json(&json!({"format": FORMAT, "version": 1, "source": {"name": "s", "license": "l"}, "locations": [{"id": "A", "lat": 1, "lon": 2, "futures": {"ssp245-2050": {"dTmean": m12(1.0).to_vec()}}}]})).pack;
        let a9 = future_at(&p2, &FutureOpt { location_id: Some("A".into()), scenario: "ssp585".into(), ..FutureOpt::default() });
        assert_eq!((a9.ok, a9.global, a9.loc), (false, false, Some(0)));
        assert_eq!(a9.notes, vec!["nodata"]);
    }
}

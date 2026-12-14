//! Building masses and zoning limits (massing.js, zoning.js; 0.7 LC.1) as `civil.mass` / `civil.zone` commands.
//!
//! `civil.mass` {name: JSON {add?: mass, remove?: id, set?: {id, floors?, floorHeight?, name?, use?, base?, ground?,
//!   parcel?}}} → adds, removes or edits a mass (one undo step each); empty lists the masses on the status line.
//! `civil.zone` {name: JSON {set?: zone, remove?: parcel, check?: parcel}} → sets the limits typed for a parcel, removes
//!   them, or checks the masses on it; empty lists the zones.
//!
//! The numbers are the engine's (`cc_civil::massing` / `cc_civil::zoning`); this module only parses the command,
//! makes the undo step and writes the words from the 0.14.0 catalog.

use cc_civil::i18n::{F, t, t0};
use cc_civil::js::J;
use cc_civil::units::{area_text, fixed, grouped, pct, unit_of};
use serde_json::{Value, json};

use crate::civilview::CivilView;

fn parse(cv_name: &str, name: &str) -> Result<Value, String> {
    if name.trim().is_empty() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    serde_json::from_str(name).map_err(|e| format!("{cv_name}: {e}"))
}

fn mass_name(m: &Value) -> String {
    m.get("name").and_then(Value::as_str).unwrap_or("").to_string()
}

/// `civil.mass` — a building mass on the site.
pub fn mass_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse("civil.mass", name)?;
    let units = cv.project.units().to_string();
    if let Some(add) = v.get("add") {
        let Some(mut c) = cc_civil::massing::clean_mass(add, &units) else {
            return Err("civil.mass: add = a mass with at least three corners ({ pts: [{x, y}], floors?, floorHeight?, ... })".into());
        };
        let existing = cv.project.state.get("masses").and_then(Value::as_array).cloned().unwrap_or_default();
        let dup = c.id.as_ref().is_some_and(|id| existing.iter().any(|m| m.get("id").and_then(Value::as_str) == Some(id.as_str())));
        if c.id.is_none() || dup {
            c.id = Some(cv.project.next_id("m"));
        }
        let j = c.j();
        let id = c.id.clone().unwrap_or_default();
        let nm = c.name.clone();
        let floors = c.floors;
        let gfa = cc_civil::massing::mass_gfa(&c);
        cv.project.change("Draw a mass", &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("masses").and_then(Value::as_array_mut) {
                a.push(j.clone());
            }
        });
        cv.message = t(
            "ms.drawn",
            &[
                ("name", F::from(nm)),
                ("floors", F::from(floors)),
                ("gfa", F::from(format!("{} {}", grouped(gfa, 0), unit_of(&units).area))),
            ],
        );
        let _ = id;
        return Ok(());
    }
    if let Some(rm) = v.get("remove").and_then(Value::as_str) {
        let existing = cv.project.state.get("masses").and_then(Value::as_array).cloned().unwrap_or_default();
        if !existing.iter().any(|m| m.get("id").and_then(Value::as_str) == Some(rm)) {
            return Err(format!("civil.mass: no mass {rm}"));
        }
        let rm = rm.to_string();
        let label = t0("ms.undo.delete");
        cv.project.change(&label, &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("masses").and_then(Value::as_array_mut) {
                a.retain(|m| m.get("id").and_then(Value::as_str) != Some(rm.as_str()));
            }
        });
        cv.message = format!("{} {rm}", t0("ms.undo.delete"));
        return Ok(());
    }
    if let Some(set) = v.get("set") {
        let Some(id) = set.get("id").and_then(Value::as_str) else {
            return Err("civil.mass: set.id is required".into());
        };
        let existing = cv.project.state.get("masses").and_then(Value::as_array).cloned().unwrap_or_default();
        let Some(old) = existing.iter().find(|m| m.get("id").and_then(Value::as_str) == Some(id)).cloned() else {
            return Err(format!("civil.mass: no mass {id}"));
        };
        let mut merged = old.clone();
        if let Some(o) = merged.as_object_mut() {
            for k in ["floors", "floorHeight", "name", "use", "base", "ground", "parcel"] {
                if let Some(x) = set.get(k) {
                    o.insert(k.into(), x.clone());
                }
            }
        }
        let Some(mut c) = cc_civil::massing::clean_mass(&merged, &units) else {
            return Err(format!("civil.mass: set made mass {id} invalid"));
        };
        c.id = Some(id.to_string());
        let j = c.j();
        let id = id.to_string();
        let floors = c.floors;
        let nm = c.name.clone();
        let label = t0("ms.undo.floors");
        cv.project.change(&label, &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("masses").and_then(Value::as_array_mut) {
                for m in a.iter_mut() {
                    if m.get("id").and_then(Value::as_str) == Some(id.as_str()) {
                        *m = j.clone();
                    }
                }
            }
        });
        cv.message = t("ms.pushed", &[("name", F::from(nm)), ("floors", F::from(floors))]);
        return Ok(());
    }
    // no op: list the masses
    let masses = cv.project.state.get("masses").and_then(Value::as_array).cloned().unwrap_or_default();
    if masses.is_empty() {
        cv.message = t0("ms.none");
        return Ok(());
    }
    let rows: Vec<String> = masses
        .iter()
        .map(|m| {
            let gfa = match cc_civil::massing::clean_mass(m, &units) {
                Some(c) => cc_civil::massing::mass_gfa(&c),
                None => 0.0,
            };
            let floors = m.get("floors").and_then(Value::as_f64).unwrap_or(0.0);
            let row =
                t("ms.row", &[("floors", F::from(floors)), ("gfa", F::from(format!("{} {}", grouped(gfa, 0), unit_of(&units).area)))]);
            format!(
                "{} {} ({}, {})",
                m.get("id").and_then(Value::as_str).unwrap_or(""),
                mass_name(m),
                row,
                m.get("base").and_then(Value::as_str).unwrap_or("")
            )
        })
        .collect();
    cv.message = rows.join(" | ");
    Ok(())
}

fn zone_area_text(a: f64, units: &str) -> String {
    area_text(a, units, 0)
}

/// `civil.zone` — the zoning limits typed for a parcel and the check against its masses.
pub fn zone_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse("civil.zone", name)?;
    let units = cv.project.units().to_string();
    if let Some(set) = v.get("set") {
        let Some(c) = cc_civil::zoning::clean_zone(set, &units) else {
            return Err("civil.zone: set = a zone with a parcel id (\"r1\") and the limits you typed".into());
        };
        let j = c.j();
        let parcel = c.parcel.clone();
        let label = t0("zn.undo.set");
        cv.project.change(&label, &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("zoning").and_then(Value::as_array_mut) {
                let mut found = false;
                for z in a.iter_mut() {
                    if z.get("parcel").and_then(Value::as_str) == Some(parcel.as_str()) {
                        *z = j.clone();
                        found = true;
                    }
                }
                if !found {
                    a.push(j.clone());
                }
            }
        });
        cv.message = zoning_summary(cv, &parcel, &units);
        return Ok(());
    }
    if let Some(rm) = v.get("remove").and_then(Value::as_str) {
        let existing = cv.project.state.get("zoning").and_then(Value::as_array).cloned().unwrap_or_default();
        if !existing.iter().any(|z| z.get("parcel").and_then(Value::as_str) == Some(rm)) {
            return Err(format!("civil.zone: no limits for parcel {rm}"));
        }
        let rm = rm.to_string();
        let label = t0("zn.undo.set");
        cv.project.change(&label, &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("zoning").and_then(Value::as_array_mut) {
                a.retain(|z| z.get("parcel").and_then(Value::as_str) != Some(rm.as_str()));
            }
        });
        cv.message = format!("{} {rm}", t0("zn.undo.set"));
        return Ok(());
    }
    if let Some(check) = v.get("check").and_then(Value::as_str) {
        let Some(zone_v) = cv
            .project
            .state
            .get("zoning")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|z| z.get("parcel").and_then(Value::as_str) == Some(check)))
            .cloned()
        else {
            return Err(format!("civil.zone: no limits for parcel {check}"));
        };
        let Some(parcel_v) = cv
            .project
            .state
            .get("parcels")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(check)))
            .cloned()
        else {
            return Err(format!("civil.zone: no parcel {check}"));
        };
        let Some(zone) = cc_civil::zoning::clean_zone(&zone_v, &units) else {
            return Err(format!("civil.zone: the limits of parcel {check} are not a zone"));
        };
        let corners = cc_civil::parcels::clean_parcel(&parcel_v).map(|p| p.pts).unwrap_or_default();
        let masses: Vec<cc_civil::massing::Mass> = cv
            .project
            .state
            .get("masses")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter(|m| m.get("parcel").and_then(Value::as_str) == Some(check))
                    .filter_map(|m| cc_civil::massing::clean_mass(m, &units))
                    .collect()
            })
            .unwrap_or_default();
        let res = cc_civil::zoning::check_masses(&corners, &zone, &masses);
        let env = res.get("envelope").cloned().unwrap_or(Value::Null);
        let mut lines: Vec<String> = Vec::new();
        let area = env.get("area").and_then(Value::as_f64).unwrap_or(0.0);
        let lot = env.get("lotArea").and_then(Value::as_f64).unwrap_or(0.0);
        if env.get("problem").and_then(Value::as_str).is_some()
            || env.get("poly").is_none() && area == 0.0 && zone.height_cap == 0.0 && zone.sky.is_none()
        {
            lines.push(t0("zn.res.fold"));
        } else {
            lines.push(t("zn.res.env", &[("area", F::from(zone_area_text(area, &units))), ("lot", F::from(zone_area_text(lot, &units)))]));
        }
        let name_of =
            |id: &str| masses.iter().find(|m| m.id.as_deref() == Some(id)).map(|m| m.name.clone()).unwrap_or_else(|| id.to_string());
        for item in res.get("items").and_then(Value::as_array).cloned().unwrap_or_default() {
            let key = item.get("key").and_then(Value::as_str).unwrap_or("");
            let ok = item.get("ok").and_then(Value::as_bool).unwrap_or(false);
            let mass_id = item.get("mass").and_then(Value::as_str).unwrap_or("").to_string();
            let name = name_of(&mass_id);
            match key {
                "setback" => {
                    if ok {
                        lines.push(t("zn.res.setback.ok", &[("name", F::from(&name))]));
                    } else if item.get("problem").is_some() {
                        lines.push(t("zn.res.setback.none", &[("name", F::from(&name))]));
                    } else {
                        let a = item.get("value").and_then(Value::as_f64).unwrap_or(0.0);
                        lines.push(t("zn.res.setback.bad", &[("name", F::from(&name)), ("area", F::from(zone_area_text(a, &units)))]));
                    }
                }
                "height" => {
                    let h = item.get("value").and_then(Value::as_f64).unwrap_or(0.0);
                    let limit = item.get("limit").and_then(Value::as_f64).unwrap_or(f64::INFINITY);
                    let by = match item.get("by").and_then(Value::as_str) {
                        Some("sky") => t0("zn.by.sky"),
                        Some("cap") => t0("zn.by.cap"),
                        _ => String::new(),
                    };
                    let vars = [
                        ("name", F::from(&name)),
                        ("h", F::from(format!("{} {}", fixed(h, 2), if units == "m" { "m" } else { "ft" }))),
                        (
                            "limit",
                            F::from(if limit.is_finite() {
                                format!("{} {}", fixed(limit, 2), if units == "m" { "m" } else { "ft" })
                            } else {
                                t0("zn.by.cap")
                            }),
                        ),
                        ("by", F::from(by)),
                    ];
                    lines.push(t(if ok { "zn.res.height.ok" } else { "zn.res.height.bad" }, &vars));
                }
                "far" => {
                    let val = item.get("value").and_then(Value::as_f64).unwrap_or(0.0);
                    let limit = item.get("limit").and_then(Value::as_f64).unwrap_or(0.0);
                    let vars = [("v", F::from(fixed(val, 3))), ("limit", F::from(fixed(limit, 3)))];
                    lines.push(t(if ok { "zn.res.far.ok" } else { "zn.res.far.bad" }, &vars));
                }
                "coverage" => {
                    let val = item.get("value").and_then(Value::as_f64).unwrap_or(0.0);
                    let limit = item.get("limit").and_then(Value::as_f64).unwrap_or(0.0);
                    let vars = [("v", F::from(pct(val, 1))), ("limit", F::from(pct(limit, 1)))];
                    lines.push(t(if ok { "zn.res.cov.ok" } else { "zn.res.cov.bad" }, &vars));
                }
                _ => {}
            }
        }
        cv.message = lines.join(" | ");
        return Ok(());
    }
    let zones = cv.project.state.get("zoning").and_then(Value::as_array).cloned().unwrap_or_default();
    if zones.is_empty() {
        cv.message = t0("zn.note");
        return Ok(());
    }
    cv.message = zones
        .iter()
        .filter_map(|z| z.get("parcel").and_then(Value::as_str))
        .map(|p| zoning_summary(cv, p, &units))
        .collect::<Vec<_>>()
        .join(" | ");
    Ok(())
}

fn zoning_summary(cv: &CivilView, parcel: &str, units: &str) -> String {
    let Some(zone_v) = cv
        .project
        .state
        .get("zoning")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|z| z.get("parcel").and_then(Value::as_str) == Some(parcel)))
    else {
        return format!("{parcel}: {}", t0("zn.note"));
    };
    let Some(zone) = cc_civil::zoning::clean_zone(zone_v, units) else {
        return format!("{parcel}: {}", t0("zn.note"));
    };
    let corners = cv
        .project
        .state
        .get("parcels")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(parcel)))
        .and_then(cc_civil::parcels::clean_parcel)
        .map(|p| p.pts)
        .unwrap_or_default();
    let env = cc_civil::zoning::envelope(&corners, &zone);
    let text = if env.problem.is_some() || env.poly.is_none() && env.area == 0.0 {
        t0("zn.res.fold")
    } else {
        t("zn.res.env", &[("area", F::from(zone_area_text(env.area, units))), ("lot", F::from(zone_area_text(env.lot_area, units)))])
    };
    format!("{parcel}: {text}")
}

/// JSON of a mass for a panel button (`civil.mass {add: ...}`).
pub fn add_json(pts: &Value, name: &str, floors: f64) -> String {
    json!({ "add": { "pts": pts, "floors": floors, "name": name } }).to_string()
}

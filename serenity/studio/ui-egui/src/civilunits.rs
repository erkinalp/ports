//! The shared unit table and unit preferences (unit-table.js, unit-prefs.js; 0.7 UNITS) as the `civil.units` command:
//!
//! `civil.units` {name: JSON `{convert?: {value, from, to}}` | `{parse?: text, kind, unit?}` | `{parseTo?: text, kind,
//!   to, unit?}` | `{format?: {value, id, dec?, den?, mark?, trim?}}` | `{unit?: id}` | `{list?: kind}` |
//!   `{unitOfMark?: mark, kind}` | `{byInsunits?: code}` | `{insunitsOf?: id}` | `{readNumber?: text}`} → the answer on
//!   the status line. The numbers are `cc_civil::unit_table`; the prefs model (Settings › Units) is
//!   `cc_civil::unit_prefs`.

use cc_civil::js::{num_to_string, string_of};
use cc_civil::unit_table as ut;
use serde_json::Value;

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.units: {e}"))
}

/// `civil.units`.
pub fn units_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(c) = v.get("convert") {
        let value = c.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let from = string_of(c.get("from"));
        let to = string_of(c.get("to"));
        let r = ut::convert(value, &from, &to);
        cv.message = if r.is_finite() {
            format!("{} {} = {} {}", num_to_string(value), from, num_to_string(r), to)
        } else {
            format!("civil.units: cannot convert {} from {from} to {to}", num_to_string(value))
        };
        return Ok(());
    }
    if let Some(c) = v.get("parse") {
        let text = string_of(Some(c));
        let kind = string_of(v.get("kind"));
        let bare = v.get("unit").filter(|u| !u.is_null()).map(|u| string_of(Some(u)));
        let r = ut::parse(&text, &kind, bare.as_deref());
        cv.message = match r {
            ut::Parsed::Ok { value, unit, amount, per } => {
                format!("{text} = {} ({} in {per}) [{}]", num_to_string(value), num_to_string(amount), unit)
            }
            ut::Parsed::Fail(code) => format!("civil.units: {text}: {code}"),
        };
        return Ok(());
    }
    if let Some(c) = v.get("parseTo") {
        let text = string_of(Some(c));
        let kind = string_of(v.get("kind"));
        let to = string_of(v.get("to"));
        let bare = v.get("unit").filter(|u| !u.is_null()).map(|u| string_of(Some(u)));
        let r = ut::parse_to(&text, &kind, &to, bare.as_deref());
        cv.message = match r {
            ut::Parsed::Ok { value, .. } => format!("{text} = {} {to}", num_to_string(value)),
            ut::Parsed::Fail(code) => format!("civil.units: {text}: {code}"),
        };
        return Ok(());
    }
    if let Some(c) = v.get("format") {
        let value = c.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let id = string_of(c.get("id"));
        let dec = c.get("dec").and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0).and_then(cc_civil::js::usize_of);
        let den = c.get("den").and_then(Value::as_f64).filter(|x| x.is_finite() && *x != 0.0).unwrap_or(16.0);
        let mark = c.get("mark").and_then(Value::as_bool).unwrap_or(true);
        let trim = c.get("trim").and_then(Value::as_bool).unwrap_or(true);
        cv.message = ut::format(value, &id, dec, den, mark, trim);
        return Ok(());
    }
    if let Some(c) = v.get("unit") {
        let id = string_of(Some(c));
        cv.message = match ut::unit(&id) {
            Some(u) => format!(
                "{}: {} ({}) · factor {} · {} decimals · IN$UNITS {} · {} · {}",
                u.id,
                u.kind,
                u.mark,
                num_to_string(u.factor),
                u.dec,
                u.ins.map_or("-".to_string(), |i| i.to_string()),
                u.sys,
                u.src
            ),
            None => format!("civil.units: no unit {id}"),
        };
        return Ok(());
    }
    if let Some(c) = v.get("list") {
        let kind = c.as_str().map(str::to_string).unwrap_or_default();
        let ids: Vec<String> = if kind.is_empty() {
            ut::UNITS.iter().map(|u| u.id.to_string()).collect()
        } else {
            ut::units_of(&kind).iter().map(|u| u.id.to_string()).collect()
        };
        cv.message = ids.join(", ");
        return Ok(());
    }
    if let Some(c) = v.get("unitOfMark") {
        let id = ut::unit_of_mark(&string_of(Some(c)), &string_of(v.get("kind")));
        cv.message = id.unwrap_or_else(|| "civil.units: no unit of that mark".to_string());
        return Ok(());
    }
    if let Some(c) = v.get("byInsunits") {
        let code = c.as_f64().unwrap_or(f64::NAN);
        cv.message = ut::by_insunits(code).unwrap_or("none").to_string();
        return Ok(());
    }
    if let Some(c) = v.get("insunitsOf") {
        let r = ut::insunits_of(&string_of(Some(c)));
        cv.message = num_to_string(r);
        return Ok(());
    }
    if let Some(c) = v.get("readNumber") {
        cv.message = ut::read_number(&string_of(Some(c))).map_or("civil.units: not a number".to_string(), num_to_string);
        return Ok(());
    }
    cv.message = "civil.units: {convert, parse, parseTo, format, unit, list, unitOfMark, byInsunits, insunitsOf, readNumber}".to_string();
    Ok(())
}

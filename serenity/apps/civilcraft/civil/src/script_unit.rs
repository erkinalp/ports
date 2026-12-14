//! The script ops of `unit-table.js` (`unit.*`) and `unit-prefs.js` (`unit.*`) for the call-script runner and tests.

use crate::js::{J, string_of};
use crate::script::{Call, Registry};
use crate::unit_prefs as up;
use crate::unit_table as ut;
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn strings(v: Option<&Value>) -> Vec<String> {
    crate::js::arr(v).iter().map(|x| string_of(Some(x))).collect()
}

pub fn handle(_reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "unit.list" => Some(Ok(c.arg(0).map_or_else(
            || Value::Array(ut::UNITS.iter().map(|u| Value::String(u.id.to_string())).collect()),
            |kind| {
                let k = string_of(Some(kind));
                Value::Array(ut::units_of(&k).iter().map(|u| Value::String(u.id.to_string())).collect())
            },
        ))),
        "unit.unit" => Some(Ok(c.arg(0).and_then(|v| ut::unit(&string_of(Some(v)))).map_or(Value::Null, |u| {
            json!({ "id": u.id, "kind": u.kind, "mark": u.mark, "n": u.n, "d": u.d, "pi": u.pi, "factor": crate::js::jnum(u.factor),
                "on": u.on, "dec": u.dec, "ins": u.ins, "sys": u.sys, "pre": u.pre, "bare": u.bare, "src": u.src, "cs": u.cs,
                "marks": u.marks.iter().map(|m| Value::String((*m).to_string())).collect::<Vec<_>>() })
        }))),
        "unit.factor" => Some(Ok(ut::factor(&string_of(c.arg(0))).j())),
        "unit.exact" => Some(Ok(ut::exact(&string_of(c.arg(0))).map_or(Value::Null, |(n, d, pi)| json!({ "n": n, "d": d, "pi": pi })))),
        "unit.convert" => Some(Ok(ut::convert(c.num(0), &string_of(c.arg(1)), &string_of(c.arg(2))).j())),
        "unit.toBase" => Some(Ok(ut::to_base(c.num(0), &string_of(c.arg(1))).j())),
        "unit.fromBase" => Some(Ok(ut::from_base(c.num(0), &string_of(c.arg(1))).j())),
        "unit.angleToSlope" => Some(Ok(ut::angle_to_slope(c.num(0)).j())),
        "unit.slopeToAngle" => Some(Ok(ut::slope_to_angle(c.num(0)).j())),
        "unit.unitOfMark" => Some(Ok(ut::unit_of_mark(&string_of(c.arg(0)), &string_of(c.arg(1))).map_or(Value::Null, Value::String))),
        "unit.readNumber" => Some(Ok(ut::read_number(&string_of(c.arg(0))).map_or(Value::Null, |v| v.j()))),
        "unit.parse" => {
            let o = c.arg(2);
            let bare = o.and_then(|o| o.get("unit")).map(|v| string_of(Some(v)));
            Some(Ok(ut::parse(&string_of(c.arg(0)), &string_of(c.arg(1)), bare.as_deref()).j()))
        }
        "unit.parseTo" => {
            let o = c.arg(3);
            let bare = o.and_then(|o| o.get("unit")).map(|v| string_of(Some(v)));
            Some(Ok(ut::parse_to(&string_of(c.arg(0)), &string_of(c.arg(1)), &string_of(c.arg(2)), bare.as_deref()).j()))
        }
        "unit.format" => {
            let o = c.arg(2);
            let dec =
                o.and_then(|o| o.get("dec")).and_then(Value::as_f64).filter(|v| v.is_finite() && *v >= 0.0).and_then(crate::js::usize_of);
            let den = o.and_then(|o| o.get("den")).and_then(Value::as_f64).filter(|v| v.is_finite() && *v != 0.0).unwrap_or(16.0);
            let mark = o.and_then(|o| o.get("mark")).and_then(Value::as_bool).unwrap_or(true);
            let trim = o.and_then(|o| o.get("trim")).and_then(Value::as_bool).unwrap_or(true);
            Some(Ok(Value::String(ut::format(c.num(0), &string_of(c.arg(1)), dec, den, mark, trim))))
        }
        "unit.unitName" => Some(Ok(Value::String(ut::unit_name(&string_of(c.arg(0)))))),
        "unit.byInsunits" => Some(Ok(ut::by_insunits(c.num(0)).map_or(Value::Null, |s| Value::String(s.to_string())))),
        "unit.insunitsOf" => Some(Ok(ut::insunits_of(&string_of(c.arg(0))).j())),
        // ---- prefs (unit-prefs.js) ----
        "unit.cleanPrefs" => Some(Ok(up::clean_prefs(c.arg(0).unwrap_or(&Value::Null)))),
        "unit.unitsOn" => Some(Ok(json!(up::units_on(c.arg(0).unwrap_or(&Value::Null), &string_of(c.arg(1)))))),
        "unit.isOn" => Some(Ok(Value::Bool(up::is_on(c.arg(0).unwrap_or(&Value::Null), &string_of(c.arg(1)))))),
        "unit.starOf" => Some(Ok(up::star_of(c.arg(0).unwrap_or(&Value::Null), &string_of(c.arg(1))).map_or(Value::Null, Value::String))),
        "unit.setOn" => {
            let mut p = c.arg(0).cloned().unwrap_or(Value::Null);
            up::set_on(&mut p, &string_of(c.arg(1)), c.arg(2).and_then(Value::as_bool).unwrap_or(false));
            Some(Ok(p))
        }
        "unit.setStar" => {
            let mut p = c.arg(0).cloned().unwrap_or(Value::Null);
            let id = c.arg(2).filter(|v| !v.is_null()).map(|v| string_of(Some(v)));
            up::set_star(&mut p, &string_of(c.arg(1)), id.as_deref());
            Some(Ok(p))
        }
        "unit.resetUnits" => {
            let mut p = c.arg(0).cloned().unwrap_or(Value::Null);
            let k = c.arg(1).filter(|v| !v.is_null()).map(|v| string_of(Some(v)));
            up::reset_units(&mut p, k.as_deref());
            Some(Ok(p))
        }
        "unit.choices" => {
            let offer = c.arg(2).filter(|v| v.is_array()).map(|v| strings(Some(v)));
            let keep = strings(c.arg(3));
            Some(Ok(json!(up::choices(c.arg(0).unwrap_or(&Value::Null), &string_of(c.arg(1)), offer.as_deref(), &keep))))
        }
        "unit.defaultUnit" => {
            let offer = c.arg(2).filter(|v| v.is_array()).map(|v| strings(Some(v)));
            let fb = c.arg(3).filter(|v| !v.is_null()).map(|v| string_of(Some(v)));
            Some(Ok(up::default_unit(c.arg(0).unwrap_or(&Value::Null), &string_of(c.arg(1)), offer.as_deref(), fb.as_deref())
                .map_or(Value::Null, Value::String)))
        }
        "unit.optionText" => Some(Ok(Value::String(up::option_text(&string_of(c.arg(0)))))),
        _ => None,
    }
}

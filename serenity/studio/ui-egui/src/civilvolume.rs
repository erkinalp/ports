//! Volume between two surfaces (`surface-volume.js`, MW.284) as the `civil.volsurface` command:
//!
//! `civil.volsurface` {name: JSON `{choices?: true}` | `{outlines?: true}` | `{compare?: {base, comp, outline?, method?, cell?,
//!   shrink?, swell?}}` | `{add?: {name, base, comp, method?, cell?, shrink?, swell?, outline?, spots?}, label?}` |
//!   `{set?: {id, patch}}` | `{remove?: id}` | `{result?: id}` | `{}`} → lists the surfaces that can be compared or the
//!   outlines, works out cut / fill / net between two surfaces, keeps or changes a volume surface (one undo step each), or
//!   reports a stored one worked out again. The panel (`surface-volume-ui.js`) is not ported.

use cc_civil::i18n::t;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.volsurface: {e}"))
}

fn why_text(why: &str) -> String {
    match why {
        "nosurface" => t("sv.err.nosurface", &[]),
        "empty" => t("sv.err.empty", &[]),
        "outline" => t("sv.err.outline", &[]),
        "nooutline" => t("sv.err.nooutline", &[]),
        _ => why.to_string(),
    }
}

fn summary(r: &Value) -> String {
    let f = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let method = r.get("method").and_then(Value::as_str).unwrap_or("");
    let extra = if method == "grid" {
        format!("{} cell(s) of {}", f("cells"), r.get("cell").and_then(Value::as_f64).map_or_else(|| "?".to_string(), |c| c.to_string()))
    } else {
        format!("{} piece(s)", f("count"))
    };
    format!(
        "cut {} · fill {} · net {} · area {} · largest cut {} / fill {} · {extra}",
        f("cut"),
        f("fill"),
        f("net"),
        f("area"),
        f("maxCut"),
        f("maxFill")
    )
}

/// `civil.volsurface`.
pub fn volsurface_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(rec) = v.get("compare") {
        let rec = rec.clone();
        if rec.get("base").is_none() || rec.get("comp").is_none() {
            return Err(format!("civil.volsurface: {}", t("sv.err.pick", &[])));
        }
        if rec.get("base") == rec.get("comp") {
            return Err(format!("civil.volsurface: {}", t("sv.err.same", &[])));
        }
        let keep = v.get("keep").and_then(Value::as_bool).unwrap_or(true);
        let r = cv.project.vol_compare(&rec, keep);
        if r.get("ok") != Some(&Value::Bool(true)) {
            return Err(format!("civil.volsurface: {}", why_text(r.get("why").and_then(Value::as_str).unwrap_or(""))));
        }
        cv.message = summary(&r);
        return Ok(());
    }
    if let Some(a) = v.get("add") {
        let label = v.get("label").and_then(Value::as_str).unwrap_or("Keep volume surface");
        let nm = a.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let Some(id) = cv.project.add_vol_surface(label, a) else {
            return Err(format!(
                "civil.volsurface: {} or a record needs a base and a comparison surface ({})",
                t("sv.keep.full", &[]),
                t("sv.err.pick", &[])
            ));
        };
        cv.message = format!("Kept {} as a volume surface ({id})", if nm.is_empty() { id.clone() } else { nm });
        return Ok(());
    }
    if let Some(s) = v.get("set") {
        let id = s.get("id").and_then(Value::as_str).ok_or("civil.volsurface: set.id is required")?;
        let patch = s.get("patch").cloned().unwrap_or(Value::Null);
        if !cv.project.set_vol_surface("Change volume surface", id, &patch) {
            return Err(format!("civil.volsurface: no volume surface {id}"));
        }
        cv.message = format!("volume surface {id} updated");
        return Ok(());
    }
    if let Some(rm) = v.get("remove").and_then(Value::as_str) {
        if !cv.project.remove_vol_surface("Remove a volume surface", rm) {
            return Err(format!("civil.volsurface: no volume surface {rm}"));
        }
        cv.message = format!("volume surface {rm} removed");
        return Ok(());
    }
    if let Some(id) = v.get("result").and_then(Value::as_str) {
        let Some(r) = cv.project.vol_result(id) else {
            return Err(format!("civil.volsurface: no volume surface {id}"));
        };
        if r.get("ok") != Some(&Value::Bool(true)) {
            cv.report = vec![why_text(r.get("why").and_then(Value::as_str).unwrap_or(""))];
            return Err(format!("civil.volsurface: {id}: {}", why_text(r.get("why").and_then(Value::as_str).unwrap_or(""))));
        }
        cv.message = format!("{id}: {}", summary(&r));
        return Ok(());
    }
    if v.get("choices").and_then(Value::as_bool) == Some(true) {
        let ch = cv.project.vol_choices();
        if ch.is_empty() {
            cv.message = "no surface to compare".to_string();
            return Ok(());
        }
        cv.message = ch
            .iter()
            .map(|c| {
                format!(
                    "{} = {} ({})",
                    c.get("key").and_then(Value::as_str).unwrap_or(""),
                    c.get("name").and_then(Value::as_str).unwrap_or(""),
                    c.get("kind").and_then(Value::as_str).unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        return Ok(());
    }
    if v.get("outlines").and_then(Value::as_bool) == Some(true) {
        let o = cv.project.vol_outlines();
        if o.is_empty() {
            cv.message = "no outline (no surface boundary, parcel or closed feature line)".to_string();
            return Ok(());
        }
        cv.message = o
            .iter()
            .map(|x| {
                format!(
                    "{} ({}) {}",
                    x.get("key").and_then(Value::as_str).unwrap_or(""),
                    x.get("kind").and_then(Value::as_str).unwrap_or(""),
                    x.get("name").and_then(Value::as_str).unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        return Ok(());
    }
    let list = cv.project.vol_surfaces();
    if list.is_empty() {
        cv.message = "no volume surfaces".to_string();
        return Ok(());
    }
    cv.message = format!(
        "{} volume surface(s): {}",
        list.len(),
        list.iter()
            .map(|x| {
                format!(
                    "{} {} ({} to {}, {})",
                    x.get("id").and_then(Value::as_str).unwrap_or(""),
                    x.get("name").and_then(Value::as_str).unwrap_or(""),
                    x.get("base").and_then(Value::as_str).unwrap_or(""),
                    x.get("comp").and_then(Value::as_str).unwrap_or(""),
                    x.get("method").and_then(Value::as_str).unwrap_or("prism")
                )
            })
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let hidden = list.iter().filter(|x| x.get("show") == Some(&Value::Bool(false))).count();
    if hidden > 0 {
        cv.message.push_str(&format!(" · {hidden} hidden"));
    }
    Ok(())
}

//! The survey check and level reader (`survey.js`, 0.8 LA.3; CivilCraft's copy of the shared `lib/survey` module) as
//! the `civil.survey` command:
//!
//! `civil.survey` {name: JSON `{level: "104.37"}` | `{text: "\\P104.37"}` | `{levels: model, scale?, layers?, tag?,
//!   minDecimals?}` | `{check: {header, points, layers, projectUnit, scale, crs}, file?}`} → reads one level or one
//!   plain text value, lists the levels a drawing model carries, or checks a drawing's data (one problem per kind on
//!   the status line, the rows kept in the report). An empty name gives the check's kinds.

use cc_civil::i18n::{F, t};
use cc_civil::js::{num_to_string, string_of};
use cc_civil::survey::{self, TagOpt};
use serde_json::Value;

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.survey: {e}"))
}

fn vars_of(v: Option<&Value>) -> Vec<(String, F)> {
    v.and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, x)| {
                    (
                        k.clone(),
                        match x {
                            Value::Number(n) => F::N(n.as_f64().unwrap_or(f64::NAN)),
                            Value::String(s) => F::S(s.clone()),
                            other => F::S(string_of(Some(other))),
                        },
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `civil.survey`.
pub fn survey_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(level) = v.get("level") {
        let raw = string_of(Some(level));
        cv.message = match survey::level_from_text(&raw, 1) {
            Some(z) => format!("{raw} = {}", num_to_string(z)),
            None => format!("{raw}: not a level"),
        };
        return Ok(());
    }
    if let Some(text) = v.get("text") {
        cv.message = survey::plain_text(&string_of(Some(text)));
        return Ok(());
    }
    if let Some(model) = v.get("levels") {
        let scale = v.get("scale").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(1.0);
        let tag = match v.get("tag") {
            None => TagOpt::Default,
            Some(Value::Null) => TagOpt::None,
            Some(x) => TagOpt::Some(string_of(Some(x))),
        };
        let min_dec = v
            .get("minDecimals")
            .and_then(Value::as_f64)
            .filter(|x| x.is_finite() && *x >= 0.0)
            .and_then(cc_civil::js::usize_of)
            .unwrap_or(1);
        let out = survey::survey_levels(model, scale, v.get("layers"), &tag, min_dec);
        let np = out.get("points").and_then(Value::as_array).map_or(0, Vec::len);
        let nl = out.get("layers").and_then(Value::as_array).map_or(0, Vec::len);
        let chosen = out.get("tag").and_then(Value::as_str).unwrap_or("");
        cv.message =
            format!("survey levels: {np} point(s) on {nl} layer(s); attribute tag: {}", if chosen.is_empty() { "none" } else { chosen });
        cv.report = out.get("notes").and_then(Value::as_array).map(|a| a.iter().map(|x| string_of(Some(x))).collect()).unwrap_or_default();
        return Ok(());
    }
    if let Some(check) = v.get("check") {
        let res = survey::check_survey(check);
        let issues = res.get("issues").cloned().unwrap_or(Value::Array(Vec::new()));
        let file = v.get("file").map(|f| string_of(Some(f))).unwrap_or_default();
        let probs = survey::to_problems(issues.as_array().map_or(&[][..], Vec::as_slice), &file);
        let rows = probs.as_array().cloned().unwrap_or_default();
        let mut lines: Vec<String> = Vec::new();
        let mut report: Vec<String> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let code = row.get("code").and_then(Value::as_str).unwrap_or("").trim_start_matches("survey.").to_string();
            let text = row.get("text").and_then(Value::as_str).unwrap_or("").to_string();
            report.push(text.clone());
            if i < 12 {
                let vars = vars_of(row.get("msg").and_then(|m| m.get("vars")));
                let vars_ref: Vec<(&str, F)> = vars.iter().map(|(k, f)| (k.as_str(), f.clone())).collect();
                let key = format!("survey.p.{code}");
                let worded = match t(&key, &vars_ref) {
                    w if w == key => text,
                    w => w,
                };
                lines.push(worded);
            }
        }
        cv.report = report;
        cv.message = if lines.is_empty() {
            "survey check: no problems found".to_string()
        } else {
            let more = rows.len().saturating_sub(lines.len());
            let mut s = lines.join(" | ");
            if more > 0 {
                s.push_str(&format!(" | +{more} more"));
            }
            s
        };
        return Ok(());
    }
    // no action: the kinds of problem the check reports
    cv.message = "civil.survey: {level, text, levels, check}".to_string();
    Ok(())
}

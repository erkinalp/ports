//! The script ops of `survey.js` (`survey.*`) for the call-script runner and tests.

use crate::js::{J, string_of};
use crate::script::{Call, Registry};
use crate::survey::{self, TagOpt};
use serde_json::Value;

type R = Option<Result<Value, String>>;

pub fn handle(_reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "survey.plainText" => Some(Ok(Value::String(survey::plain_text(&string_of(c.arg(0)))))),
        "survey.levelFromText" => {
            let raw = string_of(c.arg(0));
            let min_dec = c
                .arg(1)
                .and_then(|o| o.get("minDecimals"))
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .and_then(crate::js::usize_of)
                .unwrap_or(1);
            Some(Ok(survey::level_from_text(&raw, min_dec).map_or(Value::Null, |v| v.j())))
        }
        "survey.surveyLevels" => {
            let model = c.arg(0).cloned().unwrap_or(Value::Null);
            let o = c.arg(1);
            let scale = o.and_then(|o| o.get("scale")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(1.0);
            let layers = o.and_then(|o| o.get("layers"));
            let tag = match o.and_then(|o| o.get("tag")) {
                None => TagOpt::Default,
                Some(Value::Null) => TagOpt::None,
                Some(v) => TagOpt::Some(string_of(Some(v))),
            };
            let min_dec = o
                .and_then(|o| o.get("minDecimals"))
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .and_then(crate::js::usize_of)
                .unwrap_or(1);
            Some(Ok(survey::survey_levels(&model, scale, layers, &tag, min_dec)))
        }
        "survey.checkSurvey" => Some(Ok(survey::check_survey(c.arg(0).unwrap_or(&Value::Null)))),
        "survey.toProblems" => {
            let issues = crate::js::arr(c.arg(0));
            let file = c.arg(1).and_then(|o| o.get("file")).map(|v| string_of(Some(v))).unwrap_or_default();
            Some(Ok(survey::to_problems(issues, &file)))
        }
        "survey.fileKey" => Some(Ok(Value::String(survey::file_key(&string_of(c.arg(0)))))),
        "survey.rememberTag" => {
            let mut map = c.arg(0).and_then(Value::as_object).cloned().unwrap_or_default();
            let name = string_of(c.arg(1));
            let tag = c.arg(2).filter(|v| !v.is_null()).map(|v| string_of(Some(v)));
            survey::remember_tag(&mut map, &name, tag.as_deref());
            Some(Ok(Value::Object(map)))
        }
        "survey.recallTag" => {
            let map = c.arg(0).and_then(Value::as_object).cloned().unwrap_or_default();
            let name = string_of(c.arg(1));
            Some(Ok(survey::recall_tag(&map, &name).map_or(Value::Null, Value::String)))
        }
        _ => None,
    }
}

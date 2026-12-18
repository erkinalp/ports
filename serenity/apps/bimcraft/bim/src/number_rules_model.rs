//! number-rules-model.js: the model-side helpers of Number by rule (MW.291; the JavaScript 0.14.0
//! `app/number-rules-model.js`). `collect()` itself reads the IFC model walk; this module is the pure engine half:
//! `marksOp`'s row filter (which tags change, and the refusal when nothing changes) and the saved-rules document
//! (`CadCraft_NumberRules` JSON, Format `cadcraft-numberrules 1`) in and out.

use serde_json::{Map, Value as J, json};

use crate::number_rules::{NamedRule, Rule, clean_rules};

pub const RULES_PSET: &str = "CadCraft_NumberRules";
pub const RULES_FORMAT: &str = "cadcraft-numberrules 1";

/// One row of a numbering plan as `marksOp` takes it (`changed` absent counts as true).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuleRow {
    pub guid: String,
    pub mark: String,
    pub old: String,
    pub changed: Option<bool>,
}

/// One tag write: `mark` None clears the element's Tag (the JS `l.Tag = null`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkChange {
    pub guid: String,
    pub mark: Option<String>,
}

/// `marksOp(rows)`: the rows whose mark differs (only the given rows, a non-empty guid, changed not false), in order;
/// `Err("nr.err.nothing")` when nothing would be written.
pub fn mark_plan(rows: &[RuleRow]) -> Result<Vec<MarkChange>, &'static str> {
    let mut out: Vec<MarkChange> = Vec::new();
    for r in rows {
        if r.guid.is_empty() || r.changed == Some(false) || r.mark == r.old {
            continue;
        }
        out.push(MarkChange { guid: r.guid.clone(), mark: if r.mark.is_empty() { None } else { Some(r.mark.clone()) } });
    }
    if out.is_empty() { Err("nr.err.nothing") } else { Ok(out) }
}

fn rule_value(r: &Rule) -> J {
    json!({
        "pattern": r.pattern,
        "cls": r.cls,
        "scope": r.scope,
        "level": r.level,
        "order": r.order,
        "orderProp": r.order_prop,
        "rowTol": crate::js::jn(r.row_tol),
        "restart": r.restart,
        "keepExisting": r.keep_existing,
        "sameForLike": r.same_for_like,
    })
}

/// `saveRulesOp`'s stored JSON text: `{ format, version: 1, rules: [...] }`.
pub fn rules_doc_text(rules: &[NamedRule]) -> String {
    let list: Vec<J> = rules
        .iter()
        .map(|n| {
            let mut m = Map::new();
            m.insert("name".into(), J::String(n.name.clone()));
            if let Some(o) = rule_value(&n.rule).as_object() {
                for (k, v) in o {
                    m.insert(k.clone(), v.clone());
                }
            }
            J::Object(m)
        })
        .collect();
    serde_json::to_string(&json!({ "format": "cadcraft-numberrules", "version": 1, "rules": list })).unwrap_or_default()
}

/// `readSavedRules(w)`'s parse of the stored text (cleanRules over the JSON string); empty when absent/broken.
pub fn rules_from_text(text: Option<&str>) -> Vec<NamedRule> {
    let Some(t) = text else { return Vec::new() };
    clean_rules(Some(&J::String(t.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::number_rules::clean_rule;

    #[test]
    fn marks_and_saved_rules() {
        let rows = vec![
            RuleRow { guid: "g1".into(), mark: "D-1".into(), old: "".into(), changed: None },
            RuleRow { guid: "g2".into(), mark: "".into(), old: "D-2".into(), changed: Some(true) },
            RuleRow { guid: "g3".into(), mark: "X".into(), old: "X".into(), changed: Some(true) },
            RuleRow { guid: "g4".into(), mark: "Y".into(), old: "".into(), changed: Some(false) },
            RuleRow { guid: "".into(), mark: "Z".into(), old: "".into(), changed: None },
        ];
        let plan = mark_plan(&rows).unwrap();
        assert_eq!(plan, vec![MarkChange { guid: "g1".into(), mark: Some("D-1".into()) }, MarkChange { guid: "g2".into(), mark: None }]);
        assert_eq!(mark_plan(&[RuleRow { guid: "a".into(), mark: "".into(), old: "".into(), changed: Some(true) }]), Err("nr.err.nothing"));
        let rules = vec![
            NamedRule {
                name: "Doors".into(),
                rule: clean_rule(Some(&json!({ "pattern": "D-{counter 1 1 3}", "restart": "level", "keepExisting": true }))),
            },
            NamedRule { name: "Rooms".into(), rule: Rule::default() },
        ];
        let txt = rules_doc_text(&rules);
        let v: J = serde_json::from_str(&txt).unwrap();
        assert_eq!(v.get("format").and_then(J::as_str), Some("cadcraft-numberrules"));
        assert_eq!(v.get("version").and_then(J::as_i64), Some(1));
        assert_eq!(v.get("rules").and_then(J::as_array).map(Vec::len), Some(2));
        let back = rules_from_text(Some(&txt));
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].name, "Doors");
        assert_eq!(back[0].rule.pattern, "D-{counter 1 1 3}");
        assert_eq!(back[0].rule.restart, "level");
        assert!(back[0].rule.keep_existing);
        assert!(rules_from_text(None).is_empty());
        assert!(rules_from_text(Some("broken")).is_empty());
        assert_eq!(RULES_FORMAT, "cadcraft-numberrules 1");
        assert_eq!(RULES_PSET, "CadCraft_NumberRules");
    }
}

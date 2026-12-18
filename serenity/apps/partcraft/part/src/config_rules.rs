//! config-rules.js — configuration rules: which values and combinations of a part's parameters may be made
//! (0.14 MW.145; DOM-free). The app, the variant pack and the command line all judge with these.
//!
//! `part.rules` (optional; written only when not empty; no file version bump) is
//! `[{ id, when, then: 'refuse' | 'set' | 'off', target?, value?, message, on?: false }]`:
//! `when` is an expression over the parameters (expr.js); `refuse` keeps a change that makes it hold from being
//! made; `set` makes parameter `target` (a driving one) take the value of `value`; `off` turns feature `target`
//! (its id) off while it holds, and on again when it stops holding.
//!
//! Judging is one pass, never a loop: the holding `set` rules are worked out on the values given and applied, then
//! every rule is read once more on the result. A `set` rule that still holds after its own set, or two sets of one
//! parameter with different values, is a conflict, and a conflict sets nothing.
//!
//! Note: `allVars` in the 0.14 JS also walks `params.shared` (a shared parameter file, 0.14 MW.227), which this
//! crate's [`Params`] does not carry yet; the rule functions here see the part's own variables only.

use crate::expr::{self, ExprError, Values};
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::omap::OMap;
use crate::params::{self, LIMIT_EXPR, Params};
use serde_json::Value;
use std::collections::HashSet;

pub const RULES_MAX: usize = 200;
pub const MESSAGE_MAX: usize = 200;
pub const RULE_THEN: [&str; 3] = ["refuse", "set", "off"];
const FEATURE_ID_MAX: usize = 60;

/// One rule of `part.rules`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub id: String,
    pub when: String,
    pub then: String,
    pub target: Option<String>,
    pub value: Option<String>,
    pub message: String,
    /// `on: false` when switched off; none when it is on (the key is written only for false).
    pub on: Option<bool>,
}

impl Rule {
    /// The rule as the JS object: `{ id, when, then, target?, value?, message, on? }`, keys in that order.
    pub fn to_json(&self) -> Value {
        let mut o =
            jv::obj(vec![("id", self.id.as_str().into()), ("when", self.when.as_str().into()), ("then", self.then.as_str().into())]);
        if self.then == "set" {
            if let Some(t) = &self.target {
                jv::set(&mut o, "target", t.as_str().into());
            }
            if let Some(v) = &self.value {
                jv::set(&mut o, "value", v.as_str().into());
            }
        } else if self.then == "off"
            && let Some(t) = &self.target
        {
            jv::set(&mut o, "target", t.as_str().into());
        }
        jv::set(&mut o, "message", self.message.as_str().into());
        if self.on == Some(false) {
            jv::set(&mut o, "on", false.into());
        }
        o
    }
}

/// `cleanMessage(s)`.
pub fn clean_message(s: Option<&str>) -> String {
    let raw = s.unwrap_or("");
    let cleaned: String = raw.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    js::slice16(js::trim(&cleaned), MESSAGE_MAX)
}

fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 24 && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

/// `nextRuleId(rules)`: the first `r<n>` no rule uses.
pub fn next_rule_id_ids(ids: &[String]) -> String {
    let used: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut n = 1usize;
    loop {
        let cand = format!("r{n}");
        if !used.contains(cand.as_str()) {
            return cand;
        }
        n = n.saturating_add(1);
        if n > 1_000_000 {
            return cand;
        }
    }
}

/// `nextRuleId(rules)`.
pub fn next_rule_id(rules: &[Rule]) -> String {
    let ids: Vec<String> = rules.iter().map(|r| r.id.clone()).collect();
    next_rule_id_ids(&ids)
}

fn good_expr(s: &str) -> bool {
    js::len16(s) <= LIMIT_EXPR && expr::parse(s, None).is_ok()
}

/// `readRules(raw)`: untrusted file data → clean rules, or none (`Ok(None)` = no rules). `Err` is the message in words.
pub fn read_rules(raw: Option<&Value>) -> Result<Option<Vec<Rule>>, String> {
    let Some(raw) = raw.filter(|v| !v.is_null()) else { return Ok(None) };
    let Some(arr) = raw.as_array() else {
        return Err(t("rules.err.list", &[("n", F::N(js::f(RULES_MAX)))]));
    };
    if arr.len() > RULES_MAX {
        return Err(t("rules.err.list", &[("n", F::N(js::f(RULES_MAX)))]));
    }
    let mut out: Vec<Rule> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (i, r) in arr.iter().enumerate() {
        let n = i.saturating_add(1);
        let nn = F::N(js::f(n));
        let Some(o) = r.as_object() else {
            return Err(t("rules.err.rule", &[("n", nn)]));
        };
        let then = match o.get("then").and_then(Value::as_str) {
            Some(s) if RULE_THEN.contains(&s) => s.to_string(),
            _ => return Err(t("rules.err.then", &[("n", nn)])),
        };
        let when = match o.get("when").and_then(Value::as_str) {
            Some(s) if good_expr(s) => s.to_string(),
            _ => return Err(t("rules.err.when", &[("n", nn)])),
        };
        if let Some(msg) = o.get("message")
            && (!msg.is_string() || js::len16(msg.as_str().unwrap_or("")) > MESSAGE_MAX)
        {
            return Err(t("rules.err.message", &[("n", nn), ("max", F::N(js::f(MESSAGE_MAX)))]));
        }
        let id = match o.get("id").and_then(Value::as_str) {
            Some(id) if id_ok(id) && !seen.contains(id) => id.to_string(),
            _ => {
                let mut ids: Vec<String> = out.iter().map(|x| x.id.clone()).collect();
                for x in arr {
                    if let Some(id) = x.get("id").and_then(Value::as_str) {
                        ids.push(id.to_string());
                    }
                }
                next_rule_id_ids(&ids)
            }
        };
        seen.insert(id.clone());
        let mut rule =
            Rule { id, when, then, target: None, value: None, message: clean_message(o.get("message").and_then(Value::as_str)), on: None };
        if rule.then == "set" {
            let target = o.get("target").and_then(Value::as_str).filter(|s| expr::name_ok(s));
            let Some(target) = target else { return Err(t("rules.err.target", &[("n", nn)])) };
            let value = o.get("value").and_then(Value::as_str).filter(|s| good_expr(s));
            let Some(value) = value else { return Err(t("rules.err.value", &[("n", nn)])) };
            rule.target = Some(target.to_string());
            rule.value = Some(value.to_string());
        } else if rule.then == "off" {
            let target = o.get("target").and_then(Value::as_str).filter(|s| !s.is_empty() && js::len16(s) <= FEATURE_ID_MAX);
            let Some(target) = target else { return Err(t("rules.err.target", &[("n", nn)])) };
            rule.target = Some(target.to_string());
        }
        if o.get("on").is_some_and(|v| *v == Value::Bool(false)) {
            rule.on = Some(false);
        }
        out.push(rule);
    }
    Ok(if out.is_empty() { None } else { Some(out) })
}

/// The rules as the JSON array `part.rules` holds.
pub fn rules_to_json(rules: &[Rule]) -> Value {
    Value::Array(rules.iter().map(Rule::to_json).collect())
}

/// The names a rule reads, plus its target for a set.
fn uses_of_rule(rule: &Rule) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        if !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    };
    if let Ok(p) = expr::parse(&rule.when, None) {
        for n in &p.uses {
            add(n);
        }
    }
    if rule.then == "set" {
        if let Ok(p) = expr::parse(rule.value.as_deref().unwrap_or(""), None) {
            for n in &p.uses {
                add(n);
            }
        }
        if let Some(t) = &rule.target {
            add(t);
        }
    }
    names
}

fn feature_id(f: &Value) -> Option<&str> {
    f.get("id").and_then(Value::as_str)
}

fn has_var(params: Option<&Params>, name: &str) -> bool {
    params.is_some_and(|p| p.vars.iter().any(|v| v.name == name))
}

/// `ruleProblem(rule, params, features)`: why a rule is broken (a name or feature it uses is gone …), or none.
pub fn rule_problem(rule: &Rule, params: Option<&Params>, features: Option<&[Value]>) -> Option<String> {
    let w = match expr::parse(&rule.when, None) {
        Ok(p) => p,
        Err(e) => return Some(e.message),
    };
    let v = if rule.then == "set" {
        match expr::parse(rule.value.as_deref().unwrap_or(""), None) {
            Ok(p) => Some(p),
            Err(e) => return Some(e.message),
        }
    } else {
        None
    };
    for n in w.uses.iter().chain(v.iter().flat_map(|p| p.uses.iter())) {
        if !has_var(params, n) {
            return Some(t("rules.broken.name", &[("name", F::S(n.clone()))]));
        }
    }
    if rule.then == "set" {
        let target = rule.target.as_deref().unwrap_or("");
        let Some(target_var) = params.and_then(|p| p.vars.iter().find(|v| v.name == target)) else {
            return Some(t("rules.broken.name", &[("name", F::S(target.to_string()))]));
        };
        if !params::is_driving(target_var) {
            return Some(t("rules.broken.driven", &[("name", F::S(target.to_string()))]));
        }
    }
    if rule.then == "off" {
        let target = rule.target.as_deref().unwrap_or("");
        if !features.is_some_and(|fs| fs.iter().any(|f| feature_id(f) == Some(target))) {
            return Some(t("rules.broken.feature", &[]));
        }
    }
    None
}

/// `usableRules`: the rules that are switched on and not broken.
pub fn usable_rules<'a>(rules: &'a [Rule], params: Option<&Params>, features: Option<&[Value]>) -> Vec<&'a Rule> {
    rules.iter().filter(|r| r.on != Some(false) && rule_problem(r, params, features).is_none()).collect()
}

/// `messageOf(rule)`.
pub fn message_of(rule: &Rule) -> String {
    if rule.message.is_empty() { t("rules.default_message", &[("when", F::S(rule.when.clone()))]) } else { rule.message.clone() }
}

fn differs(a: f64, b: f64) -> bool {
    let tol = 1e-12 * js::max(1.0, js::max(a.abs(), b.abs()));
    !((a - b).abs() <= tol)
}

/// A rule that holds: `{ rule, message }`.
#[derive(Clone, Debug)]
pub struct Breach {
    pub rule: Rule,
    pub message: String,
}

/// A parameter a rule set: `{ rule, target, value }`.
#[derive(Clone, Debug)]
pub struct SetBy {
    pub rule: Rule,
    pub target: String,
    pub value: f64,
}

/// A feature a rule turns off: `{ rule, target }`.
#[derive(Clone, Debug)]
pub struct OffBy {
    pub rule: Rule,
    pub target: String,
}

/// Two or more rules that set one parameter differently: `{ target, rules }`.
#[derive(Clone, Debug)]
pub struct Conflict {
    pub target: String,
    pub rules: Vec<String>,
}

/// A rule whose condition or value could not be worked out: `{ rule, message }`.
#[derive(Clone, Debug)]
pub struct RuleError {
    pub rule: Rule,
    pub message: String,
}

/// `checkRules(...)`'s result.
#[derive(Clone, Debug, Default)]
pub struct CheckResult {
    pub breaches: Vec<Breach>,
    pub sets: OMap<f64>,
    pub set_by: Vec<SetBy>,
    pub off: Vec<String>,
    pub off_by: Vec<OffBy>,
    pub conflicts: Vec<Conflict>,
    pub errors: Vec<RuleError>,
}

fn run_rule(rule: &Rule, src: &str, vals: &dyn Values, errors: &mut OMap<RuleError>) -> Option<f64> {
    let p = match expr::parse(src, None) {
        Ok(p) => p,
        Err(e) => {
            errors.set(&rule.id, RuleError { rule: rule.clone(), message: e.message });
            return None;
        }
    };
    match expr::evaluate(&p.ast, vals) {
        Ok(v) => Some(v),
        Err(ExprError { message, .. }) => {
            errors.set(&rule.id, RuleError { rule: rule.clone(), message });
            None
        }
    }
}

fn holds(rule: &Rule, src: &str, vals: &dyn Values, errors: &mut OMap<RuleError>) -> bool {
    match run_rule(rule, src, vals, errors) {
        Some(x) => x != 0.0,
        None => false,
    }
}

fn merge_sets(base: &OMap<f64>, sets: &OMap<f64>) -> OMap<f64> {
    let mut out = base.clone();
    for (k, v) in sets.iter() {
        out.set(k, *v);
    }
    out
}

/// `checkRules(rules, values, features, { again })` → breaches, sets, off, conflicts, errors.
pub fn check_rules(
    rules: &[Rule],
    values: &OMap<f64>,
    features: Option<&[Value]>,
    again: Option<&dyn Fn(&OMap<f64>) -> OMap<f64>>,
) -> CheckResult {
    let live: Vec<&Rule> = rules.iter().filter(|r| r.on != Some(false)).collect();
    let base = values;
    let mut errors: OMap<RuleError> = OMap::new();
    let mut conflicts: OMap<Vec<String>> = OMap::new();
    let conflict = |conflicts: &mut OMap<Vec<String>>, target: &str, ids: &[String]| {
        let key = target;
        if !conflicts.has(key) {
            conflicts.set(key, Vec::new());
        }
        if let Some(c) = conflicts.get_mut(key) {
            for id in ids {
                if !c.contains(id) {
                    c.push(id.clone());
                }
            }
        }
    };

    // pass 1: the sets that apply to the values given
    let mut wanted: OMap<Vec<(Rule, f64)>> = OMap::new();
    for rule in &live {
        if rule.then != "set" {
            continue;
        }
        let Some(target) = rule.target.as_deref() else { continue };
        if !base.has(target) {
            continue;
        }
        if !holds(rule, &rule.when, base, &mut errors) {
            continue;
        }
        let value = run_rule(rule, rule.value.as_deref().unwrap_or(""), base, &mut errors);
        if let Some(value) = value {
            if !wanted.has(target) {
                wanted.set(target, Vec::new());
            }
            if let Some(list) = wanted.get_mut(target) {
                list.push(((*rule).clone(), value));
            }
        }
    }
    let targets: Vec<String> = wanted.iter().map(|(k, _)| k.to_string()).collect();
    for target in targets {
        let list = wanted.get(&target).cloned().unwrap_or_default();
        let Some(first) = list.first() else { continue };
        if list.iter().any(|x| differs(x.1, first.1)) {
            let ids: Vec<String> = list.iter().map(|x| x.0.id.clone()).collect();
            conflict(&mut conflicts, &target, &ids);
            wanted.delete(&target);
        }
    }
    let result_of = |wanted: &OMap<Vec<(Rule, f64)>>| -> OMap<f64> {
        let mut sets: OMap<f64> = OMap::new();
        for (k, list) in wanted.iter() {
            if let Some(first) = list.first() {
                sets.set(k, first.1);
            }
        }
        if sets.is_empty() {
            return base.clone();
        }
        match again {
            Some(f) => f(&sets),
            None => merge_sets(base, &sets),
        }
    };
    // pass 2: a set must have put right what made its rule hold
    let mut result = result_of(&wanted);
    let stuck_targets: Vec<String> = wanted
        .iter()
        .filter(|(_, list)| list.iter().any(|(rule, _)| holds(rule, &rule.when, &result, &mut errors)))
        .map(|(k, _)| k.to_string())
        .collect();
    for target in &stuck_targets {
        let list = wanted.get(target).cloned().unwrap_or_default();
        let ids: Vec<String> = list.iter().map(|x| x.0.id.clone()).collect();
        conflict(&mut conflicts, target, &ids);
        wanted.delete(target);
    }
    if !stuck_targets.is_empty() {
        result = result_of(&wanted);
    }

    let mut sets: OMap<f64> = OMap::new();
    let mut set_by: Vec<SetBy> = Vec::new();
    for (target, list) in wanted.iter() {
        let Some(first) = list.first() else { continue };
        if !differs(base.get(target).copied().unwrap_or(f64::NAN), first.1) {
            continue;
        }
        sets.set(target, first.1);
        for (rule, value) in list {
            set_by.push(SetBy { rule: rule.clone(), target: target.to_string(), value: *value });
        }
    }
    let mut breaches: Vec<Breach> = Vec::new();
    let mut off_by: Vec<OffBy> = Vec::new();
    let mut off: Vec<String> = Vec::new();
    let ids: Option<HashSet<&str>> = features.map(|fs| fs.iter().filter_map(feature_id).collect());
    for rule in &live {
        if rule.then == "refuse" && holds(rule, &rule.when, &result, &mut errors) {
            breaches.push(Breach { rule: (*rule).clone(), message: message_of(rule) });
        }
        if rule.then == "off"
            && let Some(target) = rule.target.as_deref()
            && ids.as_ref().is_none_or(|set| set.contains(target))
            && holds(rule, &rule.when, &result, &mut errors)
        {
            if !off.iter().any(|x| x == target) {
                off.push(target.to_string());
            }
            off_by.push(OffBy { rule: (*rule).clone(), target: target.to_string() });
        }
    }
    let conflicts_v: Vec<Conflict> =
        conflicts.iter().map(|(target, rules)| Conflict { target: target.to_string(), rules: rules.clone() }).collect();
    let errors_v: Vec<RuleError> = errors.iter().map(|(_, e)| e.clone()).collect();
    CheckResult { breaches, sets, set_by, off, off_by, conflicts: conflicts_v, errors: errors_v }
}

/// `checkParams(rules, params, features)`: checkRules over a part's parameters.
pub fn check_params(rules: &[Rule], params: Option<&Params>, features: Option<&[Value]>) -> CheckResult {
    let empty = Params::default();
    let p = params.unwrap_or(&empty);
    let owned: Vec<Rule> = usable_rules(rules, Some(p), features).into_iter().cloned().collect();
    let values = params::evaluate_vars(p, None).values;
    let again = |sets: &OMap<f64>| params::evaluate_vars(p, Some(sets)).values;
    check_rules(&owned, &values, features, Some(&again))
}

/// `checkRow(rules, params, features, row)`: checkParams for a configuration row on top of the current values.
pub fn check_row(rules: &[Rule], params: Option<&Params>, features: Option<&[Value]>, values: &[(String, f64)]) -> CheckResult {
    let mut p = params.cloned().unwrap_or_default();
    for (k, v) in values {
        if let Some(w) = p.vars.iter_mut().find(|x| x.name == *k) {
            w.expr = expr::format_number(*v);
        }
    }
    check_params(rules, Some(&p), features)
}

/// Parameters renamed in place (same position, new name): old → new, as configs.js `followParams` reads them.
fn renames(before: Option<&Params>, after: Option<&Params>) -> OMap<String> {
    let b: &[params::Var] = before.map(|p| p.vars.as_slice()).unwrap_or(&[]);
    let a: &[params::Var] = after.map(|p| p.vars.as_slice()).unwrap_or(&[]);
    let mut out: OMap<String> = OMap::new();
    if b.len() == a.len() {
        for (v, w) in b.iter().zip(a) {
            if v.name != w.name {
                out.set(&v.name, w.name.clone());
            }
        }
    }
    out
}

fn renamed(ren: &OMap<String>, name: &str) -> String {
    ren.get(name).cloned().unwrap_or_else(|| name.to_string())
}

/// The result of [`settle`].
#[derive(Clone, Debug)]
pub enum SettleResult {
    Refused {
        refused: Vec<Breach>,
    },
    Ok {
        off: Vec<String>,
        release: Vec<String>,
        sets: OMap<f64>,
        set_by: Vec<SetBy>,
        off_by: Vec<OffBy>,
        conflicts: Vec<Conflict>,
        still: Vec<Breach>,
    },
}

/// `settle({ rules, rulesWas, was, params, features, strict })`: judge a change from `was` to `params` and make
/// its sets in `params`. `rules_was` is the rules before (the JS defaults it to `rules`).
pub fn settle(
    rules: Option<&[Rule]>,
    rules_was: Option<&[Rule]>,
    was: Option<&Params>,
    now: &mut Params,
    features: Option<&[Value]>,
    strict: bool,
) -> SettleResult {
    let no_rules: &[Rule] = &[];
    let rules = rules.unwrap_or(no_rules);
    let rules_was = rules_was.unwrap_or(rules);
    let res = check_params(rules, Some(now), features);
    let sets = res.sets.clone();
    let ren = renames(was, Some(now));
    let mut before: OMap<f64> = OMap::new();
    if let Some(w) = was {
        for (k, v) in params::evaluate_vars(w, None).values.iter() {
            before.set(&renamed(&ren, k), *v);
        }
    }
    let after = params::evaluate_vars(now, if sets.is_empty() { None } else { Some(&sets) }).values;
    let changed: Vec<String> = after
        .iter()
        .filter(|(k, v)| !before.has(k) || differs(before.get(k).copied().unwrap_or(f64::NAN), **v))
        .map(|(k, _)| k.to_string())
        .collect();
    let held_before = |rule: &Rule| -> bool {
        match expr::parse(&rule.when, None) {
            Err(_) => false,
            Ok(p) => expr::evaluate(&p.ast, &before).is_ok_and(|x| x != 0.0),
        }
    };
    let asked = match was {
        None => true,
        Some(_) => params::evaluate_vars(now, None)
            .values
            .iter()
            .any(|(k, v)| !before.has(k) || differs(before.get(k).copied().unwrap_or(f64::NAN), *v)),
    };
    let refused: Vec<Breach> = res
        .breaches
        .iter()
        .filter(|b| {
            strict
                || (asked
                    && (!held_before(&b.rule)
                        || expr::parse(&b.rule.when, None).map(|p| p.uses.iter().any(|n| changed.iter().any(|c| c == n))).unwrap_or(false)))
        })
        .cloned()
        .collect();
    if !refused.is_empty() {
        return SettleResult::Refused { refused };
    }
    for (k, v) in sets.iter() {
        if let Some(w) = now.vars.iter_mut().find(|x| x.name == *k) {
            w.expr = expr::format_number(*v);
        }
    }
    let off_was: Vec<String> = match was {
        Some(w) => check_params(rules_was, Some(w), features).off,
        None => Vec::new(),
    };
    let off = res.off.clone();
    let release: Vec<String> = off_was.into_iter().filter(|id| !off.iter().any(|o| o == id)).collect();
    SettleResult::Ok { off, release, sets: res.sets, set_by: res.set_by, off_by: res.off_by, conflicts: res.conflicts, still: res.breaches }
}

/// `valuesChanged(before, after)`: did any parameter value change (a rename alone is not a change)?
pub fn values_changed(before: Option<&Params>, after: Option<&Params>) -> bool {
    let ren = renames(before, after);
    let mut was: OMap<f64> = OMap::new();
    if let Some(b) = before {
        for (k, v) in params::evaluate_vars(b, None).values.iter() {
            was.set(&renamed(&ren, k), *v);
        }
    }
    let empty = Params::default();
    let now = params::evaluate_vars(after.unwrap_or(&empty), None).values;
    was.len() != now.len() || now.iter().any(|(k, v)| !was.has(k) || differs(was.get(k).copied().unwrap_or(f64::NAN), *v))
}

/// `followRules(rules, before, after)`: renamed parameters are renamed inside the rules; a rule using a deleted
/// one is switched off (it shows as broken). None when there are no rules.
pub fn follow_rules(rules: &[Rule], before: Option<&Params>, after: Option<&Params>) -> Option<Vec<Rule>> {
    if rules.is_empty() {
        return None;
    }
    let ren = renames(before, after);
    let had: HashSet<&str> = before.map(|p| p.vars.iter().map(|v| v.name.as_str()).collect()).unwrap_or_default();
    let has: HashSet<&str> = after.map(|p| p.vars.iter().map(|v| v.name.as_str()).collect()).unwrap_or_default();
    let mut out: Vec<Rule> = Vec::new();
    for r in rules {
        let mut o = r.clone();
        let uses = uses_of_rule(r);
        let gone = uses.iter().any(|n| had.contains(n.as_str()) && !has.contains(renamed(&ren, n).as_str()));
        if gone {
            o.on = Some(false);
            out.push(o);
            continue;
        }
        for (from, to) in ren.iter() {
            if !uses.iter().any(|n| n == from) {
                continue;
            }
            o.when = expr::rename_in(&o.when, from, to);
            if o.then == "set" {
                o.value = Some(expr::rename_in(o.value.as_deref().unwrap_or(""), from, to));
                if o.target.as_deref() == Some(from) {
                    o.target = Some(to.clone());
                }
            }
        }
        out.push(o);
    }
    Some(out)
}

/// A rule's state in [`rule_states`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleState {
    /// `"ok" | "breached" | "conflict" | "broken" | "off"`.
    pub state: &'static str,
    pub why: Option<String>,
}

/// `ruleStates(rules, params, features)`: Map(id → { state, why? }).
pub fn rule_states(rules: &[Rule], params: Option<&Params>, features: Option<&[Value]>) -> OMap<RuleState> {
    let mut out: OMap<RuleState> = OMap::new();
    let res = check_params(rules, params, features);
    let mut in_conflict: HashSet<String> = res.conflicts.iter().flat_map(|c| c.rules.iter().cloned()).collect();
    // two sets of one parameter under the same condition with different values conflict whether or not it holds now
    let sets: Vec<Rule> = usable_rules(rules, params, features).into_iter().filter(|r| r.then == "set").cloned().collect();
    let empty = OMap::new();
    let values = params.map(|p| params::evaluate_vars(p, None).values).unwrap_or(empty);
    let value_of = |r: &Rule| -> f64 {
        match expr::parse(r.value.as_deref().unwrap_or(""), None) {
            Err(_) => f64::NAN,
            Ok(p) => expr::evaluate(&p.ast, &values).unwrap_or(f64::NAN),
        }
    };
    let bare = |r: &Rule| -> String { r.when.chars().filter(|c| !c.is_whitespace()).collect() };
    for (i, a) in sets.iter().enumerate() {
        for (j, b) in sets.iter().enumerate() {
            if i != j && a.target == b.target && bare(a) == bare(b) && differs(value_of(a), value_of(b)) {
                in_conflict.insert(a.id.clone());
            }
        }
    }
    let refused: HashSet<&str> = res.breaches.iter().map(|b| b.rule.id.as_str()).collect();
    let to_set: HashSet<&str> = res.set_by.iter().map(|s| s.rule.id.as_str()).collect();
    let to_off: HashSet<&str> = res
        .off_by
        .iter()
        .filter(|o| {
            let found = features.and_then(|fs| fs.iter().find(|f| feature_id(f) == Some(o.target.as_str())));
            let suppressed = found.and_then(|f| f.get("suppressed")).is_some_and(|v| jv::truthy(Some(v)));
            !suppressed
        })
        .map(|o| o.rule.id.as_str())
        .collect();
    let failed: OMap<String> = {
        let mut m: OMap<String> = OMap::new();
        for e in &res.errors {
            m.set(&e.rule.id, e.message.clone());
        }
        m
    };
    for r in rules {
        let why = rule_problem(r, params, features).or_else(|| failed.get(&r.id).cloned());
        let state = if why.is_some() {
            RuleState { state: "broken", why }
        } else if r.on == Some(false) {
            RuleState { state: "off", why: None }
        } else if in_conflict.contains(&r.id) {
            RuleState { state: "conflict", why: None }
        } else if refused.contains(r.id.as_str()) || to_set.contains(r.id.as_str()) || to_off.contains(r.id.as_str()) {
            RuleState { state: "breached", why: None }
        } else {
            RuleState { state: "ok", why: None }
        };
        out.set(&r.id, state);
    }
    out
}

/// `rangeExpr(name, min, max)`: "name is outside min … max" (one end may be left empty), or none.
pub fn range_expr(name: &str, min: &str, max: &str) -> Option<String> {
    let lo = js::trim(min);
    let hi = js::trim(max);
    let mut parts: Vec<String> = Vec::new();
    if !lo.is_empty() {
        parts.push(format!("{name} < {lo}"));
    }
    if !hi.is_empty() {
        parts.push(format!("{name} > {hi}"));
    }
    let out = parts.join(" or ");
    if out.is_empty() || expr::parse(&out, None).is_err() { None } else { Some(out) }
}

/// `oneOfExpr(name, list)`: "name is not one of these" for a list written "1, 2, 3", or none.
pub fn one_of_expr(name: &str, list: &str) -> Option<String> {
    let items: Vec<&str> = list.split([',', ';']).map(js::trim).filter(|x| !x.is_empty()).collect();
    if items.is_empty() || items.iter().any(|x| expr::parse(x, None).is_err()) {
        return None;
    }
    let out = format!("not ({})", items.iter().map(|x| format!("{name} == {x}")).collect::<Vec<_>>().join(" or "));
    if js::len16(&out) <= LIMIT_EXPR && expr::parse(&out, None).is_ok() { Some(out) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{Link, Var};

    fn params(vars: &[(&str, &str)]) -> Params {
        Params {
            vars: vars.iter().map(|(n, e)| Var { name: (*n).to_string(), expr: (*e).to_string(), ..Var::default() }).collect(),
            links: Vec::<Link>::new(),
            ..Params::default()
        }
    }
    fn num(p: &Params, name: &str) -> Option<f64> {
        params::evaluate_vars(p, None).values.get(name).copied()
    }
    fn black() -> Rule {
        Rule {
            id: "r1".into(),
            when: "finish == 2 and len > 1000".into(),
            then: "refuse".into(),
            target: None,
            value: None,
            message: "Black is not made longer than 1000 mm".into(),
            on: None,
        }
    }
    fn features(holes_id: &str) -> Vec<Value> {
        vec![jv::obj(vec![("id", holes_id.into()), ("type", "extrude".into())])]
    }
    fn one() -> Vec<Rule> {
        vec![black()]
    }

    #[test]
    fn refusal_and_states() {
        let mut p = params(&[("len", "800"), ("finish", "2"), ("twice", "len*2")]);
        let rules = one();
        // finish 2 at 800 is accepted
        let before = p.clone();
        p.vars.iter_mut().find(|v| v.name == "finish").expect("finish").expr = "2".into();
        let r = settle(Some(&rules), None, Some(&before), &mut p, None, false);
        assert!(matches!(r, SettleResult::Ok { .. }));
        // len 1200 is refused with the reason; len stays 800
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "1200".into();
        let r = settle(Some(&rules), None, Some(&p), &mut trial, None, false);
        match r {
            SettleResult::Refused { refused } => assert_eq!(refused[0].message, "Black is not made longer than 1000 mm"),
            _ => panic!("expected refusal"),
        }
        assert_eq!(num(&p, "len"), Some(800.0));
        assert_eq!(rule_states(&rules, Some(&p), None).get("r1").map(|s| s.state), Some("ok"));
        // a rule already broken: unrelated changes pass, another refused value does not, putting it right does
        p.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "1200".into();
        let mut rules2 = rules.clone();
        rules2.push(Rule {
            id: "r2".into(),
            when: "len > 5000".into(),
            then: "refuse".into(),
            target: None,
            value: None,
            message: "Too long".into(),
            on: None,
        });
        p.vars.push(Var { name: "other".into(), expr: "1".into(), ..Var::default() });
        assert_eq!(rule_states(&rules2, Some(&p), None).get("r1").map(|s| s.state), Some("breached"));
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "other").expect("other").expr = "2".into();
        assert!(matches!(settle(Some(&rules2), None, Some(&p), &mut trial, None, false), SettleResult::Ok { .. }));
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "1100".into();
        assert!(matches!(settle(Some(&rules2), None, Some(&p), &mut trial, None, false), SettleResult::Refused { .. }));
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "900".into();
        let r = settle(Some(&rules2), None, Some(&p), &mut trial, None, false);
        assert!(matches!(r, SettleResult::Ok { .. }));
        assert_eq!(num(&trial, "len"), Some(900.0));
        rules2[0].on = Some(false);
        assert_eq!(rule_states(&rules2, Some(&trial), None).get("r1").map(|s| s.state), Some("off"));
    }

    #[test]
    fn set_off_and_conflicts() {
        let holes = features("f3");
        let p = params(&[("len", "800"), ("finish", "2"), ("twice", "len*2")]);
        let r1 = Rule {
            id: "r1".into(),
            when: "finish == 2 and len > 1000".into(),
            then: "set".into(),
            target: Some("len".into()),
            value: Some("1000".into()),
            message: "Black is not made longer than 1000 mm".into(),
            on: None,
        };
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "1200".into();
        let r = settle(Some(std::slice::from_ref(&r1)), None, Some(&p), &mut trial, Some(&holes), false);
        match r {
            SettleResult::Ok { set_by, .. } => {
                assert_eq!(num(&trial, "len"), Some(1000.0));
                assert_eq!(set_by[0].target, "len");
                assert_eq!(num(&trial, "twice"), Some(2000.0));
            }
            _ => panic!("expected set"),
        }
        // off
        let r2 = Rule {
            id: "r2".into(),
            when: "len > 1200".into(),
            then: "off".into(),
            target: Some("f3".into()),
            value: None,
            message: "Long shelves have no holes".into(),
            on: None,
        };
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "1300".into();
        let r = settle(Some(std::slice::from_ref(&r2)), None, Some(&p), &mut trial, Some(&holes), false);
        match r {
            SettleResult::Ok { off, .. } => assert_eq!(off, ["f3"]),
            _ => panic!("expected off"),
        }
        // a condition on a formula is put right by setting what drives it
        let ra = Rule {
            id: "a".into(),
            when: "twice > 2000".into(),
            then: "set".into(),
            target: Some("len".into()),
            value: Some("1000".into()),
            message: String::new(),
            on: None,
        };
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "1500".into();
        let r = settle(Some(&[ra]), None, Some(&p), &mut trial, Some(&holes), false);
        assert!(matches!(r, SettleResult::Ok { .. }));
        assert_eq!(num(&trial, "len"), Some(1000.0));
        // same condition, different values: both show conflict before it ever holds, and neither is applied
        let two = vec![
            Rule {
                id: "a".into(),
                when: "len > 1000".into(),
                then: "set".into(),
                target: Some("len".into()),
                value: Some("900".into()),
                message: String::new(),
                on: None,
            },
            Rule {
                id: "b".into(),
                when: "len > 1000".into(),
                then: "set".into(),
                target: Some("len".into()),
                value: Some("950".into()),
                message: String::new(),
                on: None,
            },
        ];
        let st = rule_states(&two, Some(&p), Some(&holes));
        assert_eq!(st.get("a").map(|s| s.state), Some("conflict"));
        assert_eq!(st.get("b").map(|s| s.state), Some("conflict"));
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "1200".into();
        let r = settle(Some(&two), None, Some(&p), &mut trial, Some(&holes), false);
        match r {
            SettleResult::Ok { conflicts, .. } => {
                assert_eq!(conflicts[0].target, "len");
                assert_eq!(conflicts[0].rules, ["a", "b"]);
                assert_eq!(num(&trial, "len"), Some(1200.0));
            }
            _ => panic!("expected conflict result"),
        }
        // a rule still true after its own set is a conflict and sets nothing (no loop)
        let stuck_rule = vec![Rule {
            id: "x".into(),
            when: "len > 100".into(),
            then: "set".into(),
            target: Some("len".into()),
            value: Some("len - 10".into()),
            message: String::new(),
            on: None,
        }];
        let mut vals: OMap<f64> = OMap::new();
        vals.set("len", 500.0);
        let stuck = check_rules(&stuck_rule, &vals, None, None);
        assert_eq!(stuck.conflicts.len(), 1);
        assert!(stuck.sets.is_empty());
        // two rules that agree set once
        let mut vals2: OMap<f64> = OMap::new();
        vals2.set("len", 1200.0);
        let agree = check_rules(&[two[0].clone(), Rule { id: "c".into(), ..two[0].clone() }], &vals2, None, None);
        assert_eq!(agree.sets.get("len"), Some(&900.0));
        assert!(agree.conflicts.is_empty());
        // refuse rules are read on the values after the sets
        let after = check_rules(
            &[
                two[0].clone(),
                Rule {
                    id: "z".into(),
                    when: "len > 800".into(),
                    then: "refuse".into(),
                    target: None,
                    value: None,
                    message: "still too long".into(),
                    on: None,
                },
            ],
            &vals2,
            None,
            None,
        );
        assert_eq!(after.breaches.len(), 1);
    }

    #[test]
    fn broken_renamed_and_deleted() {
        let holes = features("f3");
        let p = params(&[("len", "800"), ("finish", "1"), ("twice", "len*2")]);
        let rules = vec![
            Rule {
                id: "r1".into(),
                when: "finish == 2 and len > 1000".into(),
                then: "refuse".into(),
                target: None,
                value: None,
                message: "Black".into(),
                on: None,
            },
            Rule {
                id: "r2".into(),
                when: "len > 1200".into(),
                then: "off".into(),
                target: Some("f3".into()),
                value: None,
                message: String::new(),
                on: None,
            },
            Rule {
                id: "r3".into(),
                when: "len > 3000".into(),
                then: "set".into(),
                target: Some("len".into()),
                value: Some("len - len + 3000".into()),
                message: String::new(),
                on: None,
            },
        ];
        // a rename (same position) renames conditions, values and targets
        let mut renamed = p.clone();
        renamed.vars[0].name = "length".into();
        // setVar's rename rewrites the formulas that use it
        renamed.vars[2].expr = "length*2".into();
        let f = follow_rules(&rules, Some(&p), Some(&renamed)).expect("rules");
        assert_eq!(f[0].when, "finish == 2 and length > 1000");
        assert_eq!(f[1].when, "length > 1200");
        assert_eq!(f[2].target.as_deref(), Some("length"));
        assert_eq!(f[2].value.as_deref(), Some("length - length + 3000"));
        assert!(f.iter().all(|x| x.on != Some(false)));
        assert!(!values_changed(Some(&p), Some(&renamed)));
        // a deleted parameter breaks its rules and switches them off
        let mut gone = p.clone();
        gone.vars.retain(|v| v.name != "finish");
        let g = follow_rules(&rules, Some(&p), Some(&gone)).expect("rules");
        let st = rule_states(&g, Some(&gone), Some(&holes));
        assert_eq!(g[0].on, Some(false));
        assert_eq!(st.get("r1").map(|s| s.state), Some("broken"));
        assert_ne!(g[1].on, Some(false));
        assert_eq!(st.get("r2").map(|s| s.state), Some("ok"));
        // a deleted feature breaks its rule
        assert_eq!(rule_states(&rules, Some(&p), Some(&[])).get("r2").map(|s| s.state), Some("broken"));
        // a set on a formula parameter is broken, never writes over it
        let bad = vec![Rule {
            id: "q".into(),
            when: "len > 1".into(),
            then: "set".into(),
            target: Some("twice".into()),
            value: Some("5".into()),
            message: String::new(),
            on: None,
        }];
        assert_eq!(rule_states(&bad, Some(&p), Some(&holes)).get("q").map(|s| s.state), Some("broken"));
    }

    #[test]
    fn helpers_limits_and_the_file() {
        assert_eq!(range_expr("len", "100", "2000").as_deref(), Some("len < 100 or len > 2000"));
        assert_eq!(range_expr("len", "", "2000").as_deref(), Some("len > 2000"));
        assert_eq!(range_expr("len", "", ""), None);
        assert_eq!(one_of_expr("finish", "1, 2,3").as_deref(), Some("not (finish == 1 or finish == 2 or finish == 3)"));
        assert_eq!(one_of_expr("finish", " "), None);
        assert_eq!(one_of_expr("finish", "1, ("), None);
        // messages used for bad rules are translated words, not keys
        let bad = read_rules(Some(&serde_json::json!({}))).err().unwrap_or_default();
        assert!(!bad.is_empty() && !bad.starts_with("rules."), "{bad}");
        // a list of at most 200
        let arr = |n: usize| Value::Array(vec![black().to_json(); n]);
        assert!(read_rules(Some(&arr(201))).is_err());
        assert_eq!(read_rules(Some(&arr(200))).expect("200 rules").map(|r| r.len()), Some(200));
        // repeated ids are renumbered
        let five = read_rules(Some(&arr(5))).expect("5 rules").unwrap_or_default();
        let ids: HashSet<&str> = five.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids.len(), 5);
        // bad rules are refused in words
        let mut bad_rule = black().to_json();
        jv::set(&mut bad_rule, "when", "len >".into());
        assert!(read_rules(Some(&Value::Array(vec![bad_rule]))).is_err());
        let mut bad_rule = black().to_json();
        jv::set(&mut bad_rule, "when", "x".repeat(1001).into());
        assert!(read_rules(Some(&Value::Array(vec![bad_rule]))).is_err());
        let mut bad_rule = black().to_json();
        jv::set(&mut bad_rule, "message", "m".repeat(201).into());
        assert!(read_rules(Some(&Value::Array(vec![bad_rule]))).is_err());
        let mut bad_rule = black().to_json();
        jv::set(&mut bad_rule, "then", "delete".into());
        assert!(read_rules(Some(&Value::Array(vec![bad_rule]))).is_err());
        assert!(
            read_rules(Some(&Value::Array(vec![serde_json::json!({"id":"a","when":"1","then":"set","target":"len","message":""})])))
                .is_err()
        );
        assert!(read_rules(Some(&Value::Array(vec![Value::Null]))).is_err());
        assert_eq!(read_rules(Some(&Value::Array(vec![]))).expect("empty"), None);
        assert_eq!(read_rules(None).expect("none"), None);
        // read → wrote keeps the rule, including on: false
        let raw = serde_json::json!([
            {"id":"r1","when":"finish == 2 and len > 1000","then":"refuse","message":"Black is not made longer than 1000 mm"},
            {"id":"r2","when":"len > 1200","then":"refuse","message":"No","on":false}
        ]);
        let rl = read_rules(Some(&raw)).expect("rules").unwrap_or_default();
        assert_eq!(rules_to_json(&rl), raw);
        // message control characters become spaces and are cut to 200
        let msg = format!("\u{1}ab\u{7f} {}", "x".repeat(300));
        let cleaned = clean_message(Some(&msg));
        assert_eq!(js::len16(&cleaned), 200);
        assert!(cleaned.starts_with("ab  "));
        // a row is judged: (1500, 2) breaks the rule; judging a row does not change the part
        let p = params(&[("len", "800"), ("finish", "1"), ("twice", "len*2")]);
        let rules = one();
        assert_eq!(check_row(&rules, Some(&p), None, &[("len".into(), 800.0), ("finish".into(), 2.0)]).breaches.len(), 0);
        assert_eq!(check_row(&rules, Some(&p), None, &[("len".into(), 1500.0), ("finish".into(), 2.0)]).breaches.len(), 1);
        assert_eq!(num(&p, "len"), Some(800.0));
        // strict refuses a row even when the rule read no changed value
        let mut trial = p.clone();
        trial.vars.iter_mut().find(|v| v.name == "len").expect("len").expr = "1500".into();
        trial.vars.iter_mut().find(|v| v.name == "finish").expect("finish").expr = "2".into();
        let r = settle(Some(&rules), None, Some(&p), &mut trial, None, true);
        assert!(matches!(r, SettleResult::Refused { .. }));
    }

    #[test]
    fn the_part_file_keeps_rules_without_a_version_bump() {
        let mut part = crate::part::new_part("Shelf");
        jv::set(
            &mut part,
            "params",
            serde_json::json!({"vars":[{"name":"len","expr":"800"},{"name":"finish","expr":"1"},{"name":"twice","expr":"len*2"}],"links":[]}),
        );
        let plain = crate::part::to_json(&part);
        assert!(!plain.contains("\"rules\""));
        let raw = serde_json::json!([
            {"id":"r1","when":"finish == 2 and len > 1000","then":"refuse","message":"Black is not made longer than 1000 mm"},
            {"id":"r2","when":"len > 1200","then":"refuse","message":"No","on":false}
        ]);
        let rl = read_rules(Some(&raw)).expect("rules").unwrap_or_default();
        jv::set(&mut part, "rules", rules_to_json(&rl));
        let json = crate::part::to_json(&part);
        assert!(json.contains("\"rules\""));
        let back = crate::part::read_part(&Value::String(json.clone())).expect("read back");
        assert_eq!(back.get("rules").cloned().unwrap_or_default(), raw);
        // the file version is unchanged
        let jv1 = serde_json::from_str::<Value>(&json).ok().unwrap_or(Value::Null);
        let jv2 = serde_json::from_str::<Value>(&plain).ok().unwrap_or(Value::Null);
        assert_eq!(jv::int(jv1.get("version")), jv::int(jv2.get("version")));
        // an old file reads without rules and writes the same again
        let once = crate::part::to_json(&crate::part::read_part(&Value::String(plain.clone())).expect("read"));
        assert!(!once.contains("\"rules\""));
        assert_eq!(crate::part::to_json(&crate::part::read_part(&Value::String(once.clone())).expect("read")), once);
    }
}

//! point-groups.js (0.12 CV.8): named point groups — the pure model: `parseRanges` / `rangesText`, `cleanRules` /
//! `cleanGroup` / `cleanGroups` (the untrusted file), `hasRules`, `matcher`, `members` / `memberNames` / `groupCount`,
//! and the design-point source (`isDesign` / `sourceOf` from design-points.js). The project editing functions
//! (`addGroup`, `updateGroup`, `deleteGroup`, `bulkEdit`, the reports, `visibleTable`) follow.

use crate::i18n;
use crate::js::{is_integer, jnum, string_or_empty, strip_controls, to_fixed, to_js_string, truthy};
use serde_json::{Map, Value, json};

/// The most point groups a project keeps.
pub const MAX_GROUPS: usize = 500;

fn text_of(v: Option<&Value>, n: usize) -> String {
    strip_controls(&string_or_empty(v), " ").trim().chars().take(n).collect()
}

/// JS `num(v)`: null / undefined / '' → null (NaN stays null); a number is kept when finite; else the trimmed text
/// without commas as a number when finite.
fn num_of(v: Option<&Value>) -> Value {
    let Some(v) = v else { return Value::Null };
    match v {
        Value::Null => Value::Null,
        Value::String(s) if s.is_empty() => Value::Null,
        Value::Number(n) => match n.as_f64() {
            Some(x) if x.is_finite() => jnum(x),
            _ => Value::Null,
        },
        other => {
            let s = to_js_string(other).trim().replace(',', "");
            let x = crate::js::str_to_number(&s);
            if x.is_finite() { jnum(x) } else { Value::Null }
        }
    }
}

/// `parseRanges(text)`: "1-100, 205" → `[(1, 100), (205, 205)]`; a bad token is the error text; over 5000 ranges is
/// the error "…".
pub fn parse_ranges(text: &str) -> Result<Vec<(f64, f64)>, String> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for tok in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|t| !t.is_empty()) {
        let ok_part = |s: &str| !s.is_empty() && s.len() <= 15 && s.bytes().all(|b| b.is_ascii_digit());
        let (a, b) = match tok.split_once('-') {
            Some((a, b)) => (a, Some(b)),
            None => (tok, None),
        };
        if !ok_part(a) || b.is_some_and(|x| !ok_part(x)) {
            return Err(tok.to_string());
        }
        let lo: f64 = a.parse().map_err(|_| tok.to_string())?;
        let hi = match b {
            None => lo,
            Some(x) => x.parse().map_err(|_| tok.to_string())?,
        };
        if hi < lo {
            return Err(tok.to_string());
        }
        out.push((lo, hi));
        if out.len() > 5000 {
            return Err("…".to_string());
        }
    }
    Ok(out)
}

/// `rangesText(r)`: "1-100, 205" (a one-number range as itself).
pub fn ranges_text(r: &[(f64, f64)]) -> String {
    r.iter()
        .map(|(a, b)| {
            let sa = crate::js::num_to_string(*a);
            if a == b { sa } else { format!("{sa}-{}", crate::js::num_to_string(*b)) }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `cleanRules(o)`: the untrusted group rules — code (400 chars), raw (400), numbers (2000, kept only when every token
/// parses), source any / survey / design, zMin / zMax (numbers or null).
pub fn clean_rules(o: Option<&Value>) -> Value {
    let empty = Map::new();
    let r = o.filter(|v| v.is_object()).and_then(Value::as_object).unwrap_or(&empty);
    let numbers = text_of(r.get("numbers"), 2000);
    let numbers_ok = if parse_ranges(&numbers).is_ok() { numbers } else { String::new() };
    let source = match r.get("source").and_then(Value::as_str) {
        Some(s) if s == "survey" || s == "design" => s,
        _ => "any",
    };
    json!({
        "code": text_of(r.get("code"), 400),
        "raw": text_of(r.get("raw"), 400),
        "numbers": numbers_ok,
        "source": source,
        "zMin": num_of(r.get("zMin")),
        "zMax": num_of(r.get("zMax"))
    })
}

fn lines_of(v: Option<&Value>, max: usize) -> Vec<Value> {
    let Some(a) = v.and_then(Value::as_array) else { return Vec::new() };
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Value> = Vec::new();
    for x in a.iter().take(max * 2) {
        let s0 = string_or_empty(Some(x));
        let s: String = strip_controls(&s0, "").trim().chars().take(40).collect();
        if !s.is_empty() && !seen.contains(&s) {
            seen.push(s.clone());
            out.push(Value::String(s));
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

fn is_group_id(s: &str) -> bool {
    s.strip_prefix("pg").is_some_and(|r| !r.is_empty() && r.len() <= 16 && r.bytes().all(|b| b.is_ascii_digit()))
}

/// `cleanGroup(o)`: the untrusted group — a `pg<digits>` id or null, the trimmed 120-char name or `Point group`, show
/// unless false, the cleaned rules, the include / exclude number names (40 chars, deduped, up to 20000); null for a
/// non-object.
pub fn clean_group(o: Option<&Value>) -> Option<Value> {
    let o = o.filter(|v| crate::js::is_object(Some(v)))?;
    let id_s = crate::js::string_of(o.get("id"));
    let id = if is_group_id(&id_s) { Value::String(id_s) } else { Value::Null };
    let name = {
        let n = text_of(o.get("name"), 120);
        if n.is_empty() { i18n::t("pg.name.default", &[]) } else { n }
    };
    let show = !matches!(o.get("show"), Some(Value::Bool(false)));
    Some(json!({
        "id": id,
        "name": name,
        "show": show,
        "rules": clean_rules(o.get("rules")),
        "include": lines_of(o.get("include"), 20000),
        "exclude": lines_of(o.get("exclude"), 20000)
    }))
}

/// `cleanGroups(list)`: the project's groups — up to MAX_GROUPS, each with an id and no duplicate id; a non-array [].
pub fn clean_groups(list: Option<&Value>) -> Vec<Value> {
    let Some(arr) = list.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    for x in arr.iter().take(MAX_GROUPS) {
        if let Some(g) = clean_group(Some(x))
            && let Some(id) = g.get("id").filter(|v| truthy(Some(v))).cloned()
            && !out.iter().any(|q| q.get("id") == Some(&id))
        {
            out.push(g);
        }
    }
    out
}

fn fin_v(v: Option<&Value>) -> bool {
    v.and_then(Value::as_f64).is_some_and(f64::is_finite)
}

/// `hasRules(g)`: any code, raw, numbers, a source other than any, or a finite zMin / zMax.
pub fn has_rules(g: &Value) -> bool {
    let r = g.get("rules");
    let f = |k: &str| r.and_then(|x| x.get(k));
    truthy(f("code"))
        || truthy(f("raw"))
        || truthy(f("numbers"))
        || (truthy(f("source")) && f("source") != Some(&json!("any")))
        || fin_v(f("zMin"))
        || fin_v(f("zMax"))
}

/// `isDesign(p)` (design-points.js): the point's side record is `{ src: 'design' }`.
pub fn is_design(p: &Value) -> bool {
    p.get("blk").and_then(|b| b.get("src")).and_then(Value::as_str) == Some("design")
}

/// `sourceOf(p)` (design-points.js): `design` or `survey`.
pub fn point_source(p: &Value) -> &'static str {
    if is_design(p) { "design" } else { "survey" }
}

/// `wild(p)`: the pattern with the regex specials escaped, `*` → `.*` and `?` → `.`, anchored, case-blind.
fn wild(p: &str) -> Option<fancy_regex::Regex> {
    let mut e = String::new();
    for c in p.chars() {
        if ".+^${}()|[]\\/#-".contains(c) {
            e.push('\\');
        }
        e.push(c);
    }
    let e = e.replace('*', ".*").replace('?', ".");
    crate::js::js_regex(&format!("^{e}$"), true)
}

fn split_ws_delim(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|t| !t.is_empty()).map(str::to_string).collect()
}

fn code_of(d: &str) -> String {
    let s = d.trim();
    match s.find(char::is_whitespace) {
        Some(i) => s[..i].to_string(),
        None => s.to_string(),
    }
}

fn number_str(p: &Value) -> String {
    match p.get("n") {
        Some(v) => to_js_string(v),
        None => "undefined".to_string(),
    }
}

fn whole_number(s: &str) -> bool {
    !s.is_empty() && s.len() <= 15 && s.bytes().all(|b| b.is_ascii_digit())
}

/// `matcher(g)`: the predicate `(point) → boolean` for a group — exclude wins, then include, then all set rules
/// (description code / raw wildcards, the source, the number ranges, the elevation bounds); a group with no rule set
/// and no include matches nothing.
pub fn matcher(g: &Value) -> impl Fn(&Value) -> bool {
    let empty = Map::new();
    let r = g.get("rules").and_then(Value::as_object).unwrap_or(&empty);
    let strings = |k: &str| -> Vec<String> { crate::js::arr(g.get(k)).iter().filter_map(|v| v.as_str().map(str::to_string)).collect() };
    let inc = strings("include");
    let exc = strings("exclude");
    let set = has_rules(g);
    let code_s = match r.get("code") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    let code_rx: Vec<fancy_regex::Regex> = split_ws_delim(&code_s).iter().filter_map(|p| wild(p)).collect();
    let raw_s = match r.get("raw") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    let raw_rx: Vec<fancy_regex::Regex> = raw_s.split(';').map(str::trim).filter(|x| !x.is_empty()).filter_map(wild).collect();
    let nums_s = match r.get("numbers") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    let ranges: Vec<(f64, f64)> = if nums_s.is_empty() { Vec::new() } else { parse_ranges(&nums_s).unwrap_or_default() };
    let source_v = r.get("source").filter(|v| truthy(Some(v))).cloned();
    let z_min = r.get("zMin").and_then(Value::as_f64).filter(|z| z.is_finite());
    let z_max = r.get("zMax").and_then(Value::as_f64).filter(|z| z.is_finite());
    let desc_ok = move |d: &str| -> bool {
        let c = code_of(d);
        let code_ok = code_rx.is_empty() || code_rx.iter().any(|rx| crate::js::test(Some(rx), &c));
        if !code_ok {
            return false;
        }
        let raw_t = d.trim();
        raw_rx.is_empty() || raw_rx.iter().any(|rx| crate::js::test(Some(rx), raw_t))
    };
    move |p: &Value| -> bool {
        let n_s = number_str(p);
        if exc.iter().any(|x| x == &n_s) {
            return false;
        }
        if inc.iter().any(|x| x == &n_s) {
            return true;
        }
        if !set {
            return false;
        }
        let d = string_or_empty(p.get("d"));
        if !desc_ok(&d) {
            return false;
        }
        if let Some(sv) = &source_v
            && sv != &json!("any")
            && &Value::String(point_source(p).to_string()) != sv
        {
            return false;
        }
        if !ranges.is_empty() {
            if !whole_number(&n_s) {
                return false;
            }
            let v: f64 = n_s.parse().unwrap_or(f64::NAN);
            if !ranges.iter().any(|(a, b)| v >= *a && v <= *b) {
                return false;
            }
        }
        if z_min.is_some() || z_max.is_some() {
            let Some(z) = p.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()) else { return false };
            if let Some(lo) = z_min
                && z < lo
            {
                return false;
            }
            if let Some(hi) = z_max
                && z > hi
            {
                return false;
            }
        }
        true
    }
}

/// `byNumber(a, b)` (points.js): numeric when both point numbers are numbers, else the numeric locale order.
pub fn by_number(a: &Value, b: &Value) -> f64 {
    let na = match a.get("n") {
        Some(v) => crate::js::str_to_number(&to_js_string(v)),
        None => f64::NAN,
    };
    let nb = match b.get("n") {
        Some(v) => crate::js::str_to_number(&to_js_string(v)),
        None => f64::NAN,
    };
    if na.is_finite() && nb.is_finite() {
        return na - nb;
    }
    crate::js::locale_compare_num(&number_str(a), &number_str(b))
}

/// `members(table, g)`: the points the group matches, in point-number order.
pub fn members(points: &[Value], g: &Value) -> Vec<Value> {
    let m = matcher(g);
    let mut out: Vec<Value> = points.iter().filter(|p| m(p)).cloned().collect();
    out.sort_by(|a, b| crate::js::ord(by_number(a, b)));
    out
}

/// `memberNames(table, g)`: the matched points' number strings, in the same order.
pub fn member_names(points: &[Value], g: &Value) -> Vec<String> {
    members(points, g).iter().map(number_str).collect()
}

/// `groupCount(table, g)`: how many points the group matches.
pub fn group_count(points: &[Value], g: &Value) -> usize {
    let m = matcher(g);
    points.iter().filter(|p| m(p)).count()
}

#[allow(dead_code)]
fn _keep_is_integer(x: f64) -> bool {
    is_integer(x)
}

// ---- editing (each ONE undo step) and the reports (point-groups.js) ----
use crate::i18n::F;
use crate::js::J;
use crate::points::{Pt, write_points};
use crate::project::Project;

fn find_group(state: &Value, id: &str) -> Option<Value> {
    crate::js::arr(state.get("pointGroups")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id)).cloned()
}

/// `addGroup(project, spec)`: a new group with a `pg<n>` id from the project's counter and the name defaulted to
/// `pg.name` with n = count + 1; one undo step; returns the cleaned group.
pub fn add_group(project: &mut Project, spec: Option<&Value>) -> Option<Value> {
    let id = project.next_id("pg");
    let count = crate::js::arr(project.state.get("pointGroups")).len();
    let mut spec_o = match spec.filter(|v| v.is_object()) {
        Some(Value::Object(o)) => o.clone(),
        _ => Map::new(),
    };
    if !spec_o.get("name").is_some_and(|v| truthy(Some(v))) {
        let n = i18n::t("pg.name", &[("n", F::from(count + 1))]);
        spec_o.insert("name".into(), json!(n));
    }
    spec_o.insert("id".into(), json!(id));
    let g = clean_group(Some(&Value::Object(spec_o)))?;
    let gname = g.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let label = i18n::t("pg.undo.new", &[("name", F::from(gname.as_str()))]);
    let gc = g.clone();
    project.change(&label, &mut |s| {
        if let Some(m) = s.as_object_mut() {
            match m.get_mut("pointGroups") {
                Some(Value::Array(a)) => a.push(gc.clone()),
                _ => {
                    m.insert("pointGroups".into(), json!([gc.clone()]));
                }
            }
        }
    });
    Some(g)
}

/// `updateGroup(project, id, patch, label)`: the group with the patch merged over it (its rules merged key by key
/// when the patch has rules), cleaned and written back in one undo step; null when the id is unknown.
pub fn update_group(project: &mut Project, id: &str, patch: Option<&Value>, label: Option<&str>) -> Option<Value> {
    find_group(&project.state, id)?;
    let label_s = match label {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => i18n::t("pg.undo.edit", &[]),
    };
    let patch_o = patch.filter(|v| v.is_object()).and_then(Value::as_object).cloned().unwrap_or_default();
    project.change(&label_s, &mut |s| {
        let Some(g) = s
            .get_mut("pointGroups")
            .and_then(Value::as_array_mut)
            .and_then(|a| a.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id)))
        else {
            return;
        };
        let mut merged = match g.as_object() {
            Some(o) => o.clone(),
            None => Map::new(),
        };
        for (k, v) in &patch_o {
            merged.insert(k.clone(), v.clone());
        }
        let rules_val = match patch_o.get("rules") {
            Some(v) if truthy(Some(v)) => {
                let mut r = match g.get("rules").and_then(Value::as_object) {
                    Some(o) => o.clone(),
                    None => Map::new(),
                };
                if let Some(po) = v.as_object() {
                    for (k, x) in po {
                        r.insert(k.clone(), x.clone());
                    }
                }
                Value::Object(r)
            }
            _ => g.get("rules").cloned().unwrap_or(Value::Null),
        };
        merged.insert("rules".into(), rules_val);
        merged.insert("id".into(), json!(id));
        let n = clean_group(Some(&Value::Object(merged))).unwrap_or(Value::Null);
        if let (Some(go), Some(no)) = (g.as_object_mut(), n.as_object()) {
            for (k, v) in no {
                go.insert(k.clone(), v.clone());
            }
        }
    });
    find_group(&project.state, id)
}

/// `renameGroup(project, id, name)`: `updateGroup` with the rename label.
pub fn rename_group(project: &mut Project, id: &str, name: &str) -> Option<Value> {
    update_group(project, id, Some(&json!({ "name": name })), Some(&i18n::t("pg.undo.rename", &[])))
}

/// `deleteGroup(project, id)`: removes the group in one undo step (the key goes when none remain); false when the id is
/// unknown.
pub fn delete_group(project: &mut Project, id: &str) -> bool {
    if find_group(&project.state, id).is_none() {
        return false;
    }
    let label = i18n::t("pg.undo.delete", &[]);
    project.change(&label, &mut |s| {
        if let Some(m) = s.as_object_mut() {
            let had = matches!(m.get("pointGroups"), Some(Value::Array(_)));
            if had {
                let out: Vec<Value> = match m.get("pointGroups") {
                    Some(Value::Array(a)) => a.iter().filter(|x| x.get("id").and_then(Value::as_str) != Some(id)).cloned().collect(),
                    _ => Vec::new(),
                };
                if out.is_empty() {
                    m.remove("pointGroups");
                } else {
                    m.insert("pointGroups".into(), Value::Array(out));
                }
            }
        }
    });
    true
}

/// `bulkEdit(project, id, { desc, dz })`: the member points' descriptions (set, find/replace, prefix, suffix — then
/// control chars blanked, trimmed, cut to 200) and elevations (raised or lowered by dz, points without one left) in one
/// undo step; returns `{ n }` or `{ n: 0, error }` (unknown group, bad dz).
pub fn bulk_edit(project: &mut Project, id: &str, opts: Option<&Value>) -> Value {
    let Some(g) = find_group(&project.state, id) else {
        return json!({ "n": jnum(0.0), "error": i18n::t("pg.err.gone", &[]) });
    };
    let m = matcher(&g);
    let o = opts.filter(|v| v.is_object());
    let desc: Option<Map<String, Value>> = match o.and_then(|x| x.get("desc")).filter(|v| truthy(Some(v))) {
        Some(Value::Object(d)) => Some(d.clone()),
        Some(_) => Some(Map::new()),
        None => None,
    };
    let dz_val = o.and_then(|x| x.get("dz"));
    let has_dz = match dz_val {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) if s.is_empty() => false,
        Some(_) => true,
    };
    let dd_val = num_of(dz_val);
    if has_dz && dd_val.is_null() {
        return json!({ "n": jnum(0.0), "error": i18n::t("pg.err.dz", &[]) });
    }
    let dd = if dd_val.is_null() { 0.0 } else { dd_val.as_f64().unwrap_or(0.0) };
    let gname = g.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let label = i18n::t("pg.undo.bulk", &[("name", F::from(gname.as_str()))]);
    let mut changed: usize = 0;
    project.edit_points(&label, &mut |mut pts: Vec<Pt>, _s: &mut Value| {
        let rows: Vec<usize> = pts.iter().enumerate().filter(|(_, p)| m(&p.j())).map(|(i, _)| i).collect();
        for at in rows {
            let Some(p) = pts.get(at).cloned() else { continue };
            let mut q = p.clone();
            if let Some(dv) = &desc {
                let mut d = p.d.clone();
                let set_ok = dv.get("set").is_some_and(|v| !v.is_null() && v.as_str() != Some(""));
                if set_ok {
                    d = to_js_string(dv.get("set").unwrap_or(&Value::Null));
                } else if dv.get("find").is_some_and(|v| truthy(Some(v))) {
                    let find_s = to_js_string(dv.get("find").unwrap_or(&Value::Null));
                    let rep = match dv.get("replace") {
                        None | Some(Value::Null) => String::new(),
                        Some(v) => to_js_string(v),
                    };
                    d = d.replace(&find_s, &rep);
                }
                if let Some(px) = dv.get("prefix").filter(|v| truthy(Some(v))) {
                    d = format!("{}{d}", to_js_string(px));
                }
                if let Some(sx) = dv.get("suffix").filter(|v| truthy(Some(v))) {
                    d = format!("{d}{}", to_js_string(sx));
                }
                q.d = strip_controls(&d, " ").trim().chars().take(200).collect();
            }
            if dd != 0.0
                && let Some(z) = p.z.filter(|z| z.is_finite())
            {
                q.z = Some(z + dd);
            }
            if q.d != p.d || q.z != p.z {
                if let Some(slot) = pts.get_mut(at) {
                    *slot = q;
                }
                changed += 1;
            }
        }
        if changed == 0 { None } else { Some(pts) }
    });
    json!({ "n": jnum(changed as f64) })
}

/// `reportRows(points)`: the rows in point-number order — `{ n, y, x, z (null when no finite elevation), d (or ''), source }`.
pub fn report_rows(points: &[Value]) -> Vec<Value> {
    let mut sorted: Vec<&Value> = points.iter().collect();
    sorted.sort_by(|a, b| crate::js::ord(by_number(a, b)));
    sorted
        .iter()
        .map(|p| {
            let n = match p.get("n") {
                Some(v) => to_js_string(v),
                None => "undefined".to_string(),
            };
            json!({
                "n": n,
                "y": p.get("y").cloned().unwrap_or(Value::Null),
                "x": p.get("x").cloned().unwrap_or(Value::Null),
                "z": p.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()).map_or(Value::Null, jnum),
                "d": match p.get("d") { Some(v) if truthy(Some(v)) => v.clone(), _ => json!("") },
                "source": point_source(p)
            })
        })
        .collect()
}

fn csv_cell(v: &str) -> String {
    if v.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", v.replace('"', "\"\"")) } else { v.to_string() }
}

/// `q(v)` of reportCsv: formula-like text (`= + - @ TAB CR`) prefixed `'` unless a plain number.
fn formula_guard(s: &str) -> String {
    let formula = s.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let t = s.strip_prefix('-').unwrap_or(s);
    let (mant, exp) = match t.find(['e', 'E']) {
        Some(i) => (&t[..i], Some(&t[i + 1..])),
        None => (t, None),
    };
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    let mant_ok = match mant.find(['.', ',']) {
        Some(i) => digits(&mant[..i]) && digits(&mant[i + 1..]),
        None => digits(mant),
    };
    let exp_ok = exp.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        digits(e)
    });
    if formula && !(mant_ok && exp_ok) { format!("'{s}") } else { s.to_string() }
}

/// `reportCsv(points, { dec })`: the report as a CSV — the `pg.c.*` header, point-number order, y / x / z to `dec`
/// decimals (z empty when none), formula-guarded n and d, every cell quoted when it has a quote, comma, CR or LF,
/// lines joined with CRLF and a trailing CRLF.
pub fn report_csv(points: &[Value], dec: Option<usize>) -> String {
    let dec = dec.unwrap_or(3);
    let header: Vec<String> =
        ["pg.c.n", "pg.c.y", "pg.c.x", "pg.c.z", "pg.c.d", "pg.c.source"].iter().map(|k| csv_cell(&i18n::t(k, &[]))).collect();
    let mut lines = vec![header.join(",")];
    for r in report_rows(points) {
        let n = r.get("n").and_then(Value::as_str).unwrap_or("").to_string();
        let d = r.get("d").and_then(Value::as_str).unwrap_or("").to_string();
        let y = r.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let x = r.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let z = match r.get("z").and_then(Value::as_f64) {
            Some(zv) => to_fixed(zv, dec),
            None => String::new(),
        };
        let src = r.get("source").and_then(Value::as_str).unwrap_or("");
        let row = [
            csv_cell(&formula_guard(&n)),
            csv_cell(&to_fixed(y, dec)),
            csv_cell(&to_fixed(x, dec)),
            csv_cell(&z),
            csv_cell(&formula_guard(&d)),
            csv_cell(src),
        ];
        lines.push(row.join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

/// `pnezdCsv(points, dec)`: the points in point-number order as a PNEZD comma file (points.js `writePoints`).
pub fn pnezd_csv(points: &[Value], dec: Option<usize>) -> String {
    let dec = dec.unwrap_or(3);
    let mut sorted: Vec<&Value> = points.iter().collect();
    sorted.sort_by(|a, b| crate::js::ord(by_number(a, b)));
    let pts: Vec<Pt> = sorted.iter().map(|p| crate::points::read_pt(p)).collect();
    write_points(&pts, dec)
}

/// `visibleTable(project)` (point-groups.js): the points to draw — while any group is hidden (`show === false`), a
/// table without the points those groups match.
pub fn visible_table(project: &Project) -> crate::point_table::PointTable {
    use crate::js::J;
    let hidden: Vec<Value> = crate::js::arr(project.state.get("pointGroups"))
        .iter()
        .filter(|g| matches!(g.get("show"), Some(Value::Bool(false))))
        .cloned()
        .collect();
    if hidden.is_empty() {
        return crate::point_table::PointTable::from_points(project.points.clone());
    }
    let ms: Vec<_> = hidden.iter().map(matcher).collect();
    let keep: Vec<Pt> = project
        .points
        .iter()
        .filter(|p| {
            let pv = p.j();
            !ms.iter().any(|m| m(&pv))
        })
        .cloned()
        .collect();
    crate::point_table::PointTable::from_points(keep)
}

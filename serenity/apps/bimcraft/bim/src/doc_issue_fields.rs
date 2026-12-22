//! issue-fields.js (MW.235) — what the Issues tab does with an issue's fields, views and made issues: closed/late
//! checks, people/labels/statuses lists, filtering and sorting, topic edits with their modified stamp, adding /
//! removing / moving viewpoints (a removed view's comment links go), IDS and clash items, and merging made issues
//! (match by ReferenceLinks, keep a person's edited title/description, regrouped clash issues dropped when untouched).
//! No DOM, no model (the JavaScript 0.14.0 `app/issue-fields.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::collapsible_if
)]

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value as J};

use crate::js::{self, locale_cmp_plain, num_str};

const IDS: &str = "urn:cadcraft:ids:";
const CLASH: &str = "urn:cadcraft:clash:";
const MADE: &str = "urn:cadcraft:made:";
const VIEW: &str = "urn:cadcraft:view:";
const MAX_COMPONENTS: usize = 20000;
const FIELDS: [&str; 8] = ["title", "description", "status", "type", "priority", "labels", "assignedTo", "dueDate"];

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn jobj(pairs: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
/// `String(v ?? '')`: null/missing is empty.
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn truthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(J::String(s)) => !s.is_empty(),
        _ => true,
    }
}
/// `String(v || '')`.
fn truthy_str(v: Option<&J>) -> String {
    if truthy(v) { sval(v) } else { String::new() }
}

/// `dueDay(text)`: the day written in the text (first ten characters when YYYY-MM-DD).
pub fn due_day(v: Option<&J>) -> String {
    let s = sval(v);
    let t = s.trim();
    let cs: Vec<char> = t.chars().collect();
    if cs.len() < 10 {
        return String::new();
    }
    let d = |i: usize| cs[i].is_ascii_digit();
    if d(0) && d(1) && d(2) && d(3) && cs[4] == '-' && d(5) && d(6) && cs[7] == '-' && d(8) && d(9) {
        cs[..10].iter().collect()
    } else {
        String::new()
    }
}

/// `isClosed(status)`: closed, resolved or done (case-blind, trimmed).
pub fn is_closed(status: Option<&J>) -> bool {
    let s = truthy_str(status).trim().to_lowercase();
    matches!(s.as_str(), "closed" | "resolved" | "done")
}

/// `isLate(t, today)`: a due day before today and not closed.
pub fn is_late(t: &J, today: &str) -> bool {
    let d = due_day(t.get("dueDate"));
    !d.is_empty() && d.as_str() < today && !is_closed(t.get("status"))
}

fn uniq(list: Vec<String>) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for v in list {
        if !v.is_empty() && seen.insert(v.clone()) {
            out.push(v);
        }
    }
    out.sort_by(|a, b| locale_cmp_plain(a, b));
    out
}

/// `peopleOf(topics)`: assignedTo and author names.
pub fn people_of(topics: &[J]) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for t in topics {
        list.push(truthy_str(t.get("assignedTo")));
        list.push(truthy_str(t.get("author")));
    }
    uniq(list)
}

/// `labelsOf(topics)`: every label.
pub fn labels_of(topics: &[J]) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for t in topics {
        if let Some(ls) = t.get("labels").and_then(J::as_array) {
            for l in ls {
                if truthy(Some(l)) {
                    list.push(sval(Some(l)));
                }
            }
        }
    }
    uniq(list)
}

/// `statusesOf(topics)`: every status.
pub fn statuses_of(topics: &[J]) -> Vec<String> {
    let list: Vec<String> = topics.iter().map(|t| truthy_str(t.get("status"))).collect();
    uniq(list)
}

fn strict_eq(a: Option<&J>, b: &str) -> bool {
    match a {
        Some(J::String(s)) => s == b,
        _ => false,
    }
}

/// `filterSort(topics, { person, label, status, due, sort }, today)`.
pub fn filter_sort(topics: &[J], opts: &J, today: &str) -> Vec<J> {
    let person = sval(opts.get("person"));
    let label = sval(opts.get("label"));
    let status = sval(opts.get("status"));
    let due = sval(opts.get("due"));
    let sort = sval(opts.get("sort"));
    let mut out: Vec<J> = Vec::new();
    for t in topics {
        if !person.is_empty() && !strict_eq(t.get("assignedTo"), &person) {
            continue;
        }
        if !label.is_empty() {
            let has = t.get("labels").and_then(J::as_array).is_some_and(|ls| ls.iter().any(|l| strict_eq(Some(l), &label)));
            if !has {
                continue;
            }
        }
        if !status.is_empty() && !strict_eq(t.get("status"), &status) {
            continue;
        }
        if !due.is_empty() {
            let ok = match due.as_str() {
                "late" => is_late(t, today),
                "dated" => !due_day(t.get("dueDate")).is_empty(),
                _ => due_day(t.get("dueDate")).is_empty(),
            };
            if !ok {
                continue;
            }
        }
        out.push(t.clone());
    }
    let key = |t: &J| -> String {
        match sort.as_str() {
            "due" => due_day(t.get("dueDate")),
            "person" => truthy_str(t.get("assignedTo")),
            "label" => {
                let mut ls: Vec<String> =
                    t.get("labels").and_then(J::as_array).map(|a| a.iter().map(|x| sval(Some(x))).collect()).unwrap_or_default();
                ls.sort();
                ls.join(", ")
            }
            "status" => truthy_str(t.get("status")),
            "title" => truthy_str(t.get("title")),
            _ => String::new(),
        }
    };
    if !matches!(sort.as_str(), "due" | "person" | "label" | "status" | "title") {
        return out;
    }
    let mut rows: Vec<(J, String, usize)> = out
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            let k = key(&t);
            (t, k, i)
        })
        .collect();
    rows.sort_by(|a, b| {
        let ea = a.1.is_empty();
        let eb = b.1.is_empty();
        ea.cmp(&eb).then_with(|| locale_cmp_plain(&a.1, &b.1)).then_with(|| a.2.cmp(&b.2))
    });
    rows.into_iter().map(|(t, _, _)| t).collect()
}

fn json_text(v: &J) -> String {
    serde_json::to_string(v).unwrap_or_default()
}
fn norm_nullish(v: Option<&J>) -> J {
    match v {
        None | Some(J::Null) => J::String(String::new()),
        Some(x) => x.clone(),
    }
}
fn same_value(a: Option<&J>, b: Option<&J>) -> bool {
    if json_text(&norm_nullish(a)) == json_text(&norm_nullish(b)) {
        return true;
    }
    let a_arr_or_nil = matches!(a, None | Some(J::Null) | Some(J::Array(_)));
    let b_arr = matches!(b, Some(J::Array(_)));
    if a_arr_or_nil && b_arr {
        let blen = b.and_then(J::as_array).map(Vec::len).unwrap_or(0);
        let alen = match a {
            Some(J::Array(v)) => v.len(),
            _ => 0,
        };
        if blen == 0 && alen == 0 {
            return true;
        }
    }
    false
}

fn stamp(t: &J, who: &J) -> J {
    let mut m = match t {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    m.insert("modified".into(), who.get("now").cloned().unwrap_or(J::Null));
    m.insert("modifiedAuthor".into(), who.get("author").cloned().unwrap_or(J::Null));
    J::Object(m)
}

/// `editTopic(t, changes, who)`: a changed copy with ModifiedDate/ModifiedAuthor, or the same object when nothing differs.
pub fn edit_topic(t: &J, changes: &J, who: &J) -> J {
    let Some(ch) = changes.as_object() else { return t.clone() };
    let diff: Vec<&str> = FIELDS.iter().filter(|f| ch.contains_key(**f) && !same_value(t.get(**f), changes.get(**f))).copied().collect();
    if diff.is_empty() {
        return t.clone();
    }
    let mut m = match t {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    for f in diff {
        if let Some(v) = changes.get(f) {
            m.insert(f.to_string(), v.clone());
        }
    }
    stamp(&J::Object(m), who)
}

/// `addView(t, view, who)`: the view appended, stamped.
pub fn add_view(t: &J, view: &J, who: &J) -> J {
    let mut m = match t {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    let mut vps: Vec<J> = t.get("viewpoints").and_then(J::as_array).cloned().unwrap_or_default();
    vps.push(view.clone());
    m.insert("viewpoints".into(), J::Array(vps));
    stamp(&J::Object(m), who)
}

/// `removeView(t, index, who)`: the view out; comments pointing at it lose their link.
pub fn remove_view(t: &J, index: i64, who: &J) -> J {
    let vps: Vec<J> = t.get("viewpoints").and_then(J::as_array).cloned().unwrap_or_default();
    if index < 0 || index as usize >= vps.len() {
        return t.clone();
    }
    let idx = index as usize;
    let gone = vps[idx].clone();
    let mut next_vps: Vec<J> = Vec::new();
    for (i, v) in vps.iter().enumerate() {
        if i != idx {
            next_vps.push(v.clone());
        }
    }
    let mut m = match t {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    m.insert("viewpoints".into(), J::Array(next_vps));
    if let Some(comments) = t.get("comments").and_then(J::as_array) {
        let gone_guid = gone.get("guid").cloned();
        let next_comments: Vec<J> = comments
            .iter()
            .map(|c| {
                let linked = match (c.get("viewpoint"), gone_guid.as_ref()) {
                    (Some(a), Some(b)) => a == b,
                    _ => false,
                };
                if linked {
                    let mut cm = match c {
                        J::Object(o) => o.clone(),
                        _ => Map::new(),
                    };
                    cm.insert("viewpoint".into(), J::Null);
                    J::Object(cm)
                } else {
                    c.clone()
                }
            })
            .collect();
        m.insert("comments".into(), J::Array(next_comments));
    }
    stamp(&J::Object(m), who)
}

/// `moveView(t, index, by, who)`: the view swapped with the one at index + by.
pub fn move_view(t: &J, index: i64, by: i64, who: &J) -> J {
    let mut vps: Vec<J> = t.get("viewpoints").and_then(J::as_array).cloned().unwrap_or_default();
    let to = index + by;
    if index < 0 || to < 0 || index as usize >= vps.len() || to as usize >= vps.len() {
        return t.clone();
    }
    vps.swap(index as usize, to as usize);
    let mut m = match t {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    m.insert("viewpoints".into(), J::Array(vps));
    stamp(&J::Object(m), who)
}

/// `encodeURIComponent`: unreserved characters kept, the rest percent-encoded UTF-8 (uppercase hex).
pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')') {
            out.push(c);
        } else {
            out.push_str(&format!("%{:02X}", *b));
        }
    }
    out
}

fn base36(mut n: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut tmp: Vec<char> = Vec::new();
    while n > 0 {
        tmp.push(digits[(n % 36) as usize] as char);
        n /= 36;
    }
    tmp.iter().rev().collect()
}

/// `fnv(s)`: FNV-1a 32 bit over the JS string's UTF-16 code units, base 36.
pub fn fnv(s: &str) -> String {
    let mut h: u32 = 2166136261;
    for u in s.encode_utf16() {
        h ^= u32::from(u);
        h = h.wrapping_mul(16777619);
    }
    base36(h)
}

fn ifc_guid(s: &str) -> bool {
    let cs: Vec<char> = s.chars().collect();
    cs.len() == 22 && cs.iter().all(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
}

fn elements_of(list: Vec<String>) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for g in list {
        if ifc_guid(&g) && seen.insert(g.clone()) {
            out.push(g);
        }
    }
    out.sort();
    out.truncate(MAX_COMPONENTS);
    out
}

/// `idsItems(result, { ids, describe })`: one item per failing specification of an ids/check.js result.
pub fn ids_items(result: &J, ids: &str, describe: &dyn Fn(&J, &[String]) -> String) -> Vec<J> {
    let mut out: Vec<J> = Vec::new();
    let mut seen: HashMap<String, i64> = HashMap::new();
    let Some(specs) = result.get("specs").and_then(J::as_array) else { return out };
    for s in specs {
        let idx1 = s.get("index").and_then(J::as_f64).map(|x| x + 1.0).unwrap_or(f64::NAN);
        let hash_name = format!("#{}", num_str(idx1));
        let rule = if truthy(s.get("identifier")) {
            sval(s.get("identifier"))
        } else if truthy(s.get("name")) {
            sval(s.get("name"))
        } else {
            hash_name.clone()
        };
        let n = seen.get(&rule).copied().unwrap_or(0) + 1;
        seen.insert(rule.clone(), n);
        if s.get("status").and_then(J::as_str) != Some("fail") {
            continue;
        }
        let mut requirements: Vec<String> = Vec::new();
        let mut comps: Vec<String> = Vec::new();
        if let Some(failures) = s.get("failures").and_then(J::as_array) {
            for f in failures {
                comps.push(sval(f.get("guid")));
                if let Some(facets) = f.get("facets").and_then(J::as_array) {
                    for x in facets {
                        let t = sval(x.get("text"));
                        if !t.is_empty() && !requirements.contains(&t) && requirements.len() < 20 {
                            requirements.push(t);
                        }
                    }
                }
            }
        }
        let mut key = format!("{IDS}{}:{}", encode_uri_component(ids), encode_uri_component(&rule));
        if n > 1 {
            key.push_str(&format!(":{n}"));
        }
        let title: String = if truthy(s.get("name")) { sval(s.get("name")) } else { hash_name }.chars().take(200).collect();
        let description = describe(s, &requirements);
        out.push(jobj(vec![
            ("kind", jstr("ids")),
            ("keys", J::Array(vec![jstr(&key)])),
            ("title", jstr(&title)),
            ("description", jstr(&description)),
            ("type", jstr("Issue")),
            ("components", J::Array(elements_of(comps).into_iter().map(J::String).collect())),
        ]));
    }
    out
}

/// `clashItems(topics)`: one item per clash group or lone hit.
pub fn clash_items(topics: &[J]) -> Vec<J> {
    topics
        .iter()
        .map(|t| {
            let keys: Vec<J> = t
                .get("pairs")
                .and_then(J::as_array)
                .map(|a| a.iter().map(|p| jstr(&format!("{CLASH}{}", encode_uri_component(&sval(Some(p)))))).collect())
                .unwrap_or_default();
            let title: String = sval(t.get("title")).chars().take(200).collect();
            let type_s = if truthy(t.get("type")) { sval(t.get("type")) } else { "Clash".to_string() };
            let selection: Vec<String> = t
                .get("viewpoints")
                .and_then(J::as_array)
                .and_then(|a| a.first())
                .and_then(|v| v.get("selection"))
                .and_then(J::as_array)
                .map(|a| a.iter().map(|x| sval(Some(x))).collect())
                .unwrap_or_default();
            let mut m = Map::new();
            m.insert("kind".into(), jstr("clash"));
            m.insert("keys".into(), J::Array(keys));
            m.insert("title".into(), jstr(&title));
            if let Some(d) = t.get("description") {
                if !d.is_null() {
                    m.insert("description".into(), d.clone());
                }
            }
            m.insert("type".into(), jstr(&type_s));
            if let Some(st) = t.get("status") {
                if !st.is_null() {
                    m.insert("status".into(), st.clone());
                }
            }
            m.insert("components".into(), J::Array(elements_of(selection).into_iter().map(J::String).collect()));
            J::Object(m)
        })
        .collect()
}

fn str_list(v: Option<&J>) -> Vec<String> {
    v.and_then(J::as_array).map(|a| a.iter().map(|x| sval(Some(x))).collect()).unwrap_or_default()
}

fn read_made(t: &J) -> (Option<String>, Option<String>, Option<String>) {
    let refs = str_list(t.get("refs"));
    let m = refs.iter().find(|r| r.starts_with(MADE));
    match m {
        None => (None, None, None),
        Some(r) => {
            let rest = &r[MADE.len()..];
            let parts: Vec<&str> = rest.split(':').collect();
            (parts.first().map(|s| (*s).to_string()), parts.get(1).map(|s| (*s).to_string()), parts.get(2).map(|s| (*s).to_string()))
        }
    }
}

fn has_prefix(list: &[String], p: &str) -> bool {
    list.iter().any(|r| r.starts_with(p))
}
fn find_view_id(refs: &[String]) -> String {
    for r in refs {
        if r.starts_with(VIEW) {
            return r[VIEW.len()..].to_string();
        }
    }
    String::new()
}

/// As Make issues left it: nobody gave it a person, date, priority, label, comment, view or other words.
fn untouched(t: &J) -> bool {
    let was = read_made(t);
    let title_or = truthy_str(t.get("title"));
    let desc_or = truthy_str(t.get("description"));
    let labels_len = t.get("labels").and_then(J::as_array).map(Vec::len).unwrap_or(0);
    let comments_len = t.get("comments").and_then(J::as_array).map(Vec::len).unwrap_or(0);
    let vps_len = t.get("viewpoints").and_then(J::as_array).map(Vec::len).unwrap_or(0);
    !truthy(t.get("assignedTo"))
        && !truthy(t.get("dueDate"))
        && !truthy(t.get("priority"))
        && labels_len == 0
        && comments_len == 0
        && vps_len <= 1
        && t.get("status").and_then(J::as_str) == Some("Open")
        && was.0.as_deref() == Some(fnv(&title_or).as_str())
        && was.1.as_deref() == Some(fnv(&desc_or).as_str())
}

#[derive(Clone)]
struct Marks {
    title: String,
    description: String,
    components: String,
}

fn refs_with(old: &[String], item_keys: &[String], m: &Marks, view_id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in old {
        if !r.starts_with(IDS) && !r.starts_with(CLASH) && !r.starts_with(MADE) && !r.starts_with(VIEW) {
            out.push(r.clone());
        }
    }
    out.extend(item_keys.iter().cloned());
    out.push(format!("{MADE}{}:{}:{}", m.title, m.description, m.components));
    if !view_id.is_empty() {
        out.push(format!("{VIEW}{view_id}"));
    }
    out
}

fn sorted_join(v: &[String]) -> String {
    let mut x = v.to_vec();
    x.sort();
    x.join("\n")
}

/// `mergeMade(topics, items, { author, now, guid, view })`.
pub fn merge_made(
    topics: &[J],
    items: &[J],
    author: &str,
    now: &str,
    guid: &dyn Fn() -> String,
    view: &dyn Fn(&[String]) -> Option<J>,
) -> J {
    let item_keys: Vec<Vec<String>> = items.iter().map(|it| str_list(it.get("keys"))).collect();
    let item_comps: Vec<Vec<String>> = items.iter().map(|it| str_list(it.get("components"))).collect();
    let topic_refs: Vec<Vec<String>> = topics.iter().map(|t| str_list(t.get("refs"))).collect();
    let mut pairs: Vec<(usize, usize, usize)> = Vec::new();
    for (i, keys) in item_keys.iter().enumerate() {
        let want: HashSet<&str> = keys.iter().map(String::as_str).collect();
        for (j, refs) in topic_refs.iter().enumerate() {
            let n = refs.iter().filter(|r| want.contains(r.as_str())).count();
            if n > 0 {
                pairs.push((n, i, j));
            }
        }
    }
    let choices: Vec<usize> = (0..items.len()).map(|i| pairs.iter().filter(|p| p.1 == i).count()).collect();
    pairs.sort_by(|a, b| {
        b.0.cmp(&a.0).then_with(|| choices[a.1].cmp(&choices[b.1])).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2))
    });
    let mut of: Vec<Option<usize>> = vec![None; items.len()];
    let mut taken: HashSet<usize> = HashSet::new();
    for (_, i, j) in &pairs {
        if of[*i].is_none() && !taken.contains(j) {
            of[*i] = Some(*j);
            taken.insert(*j);
        }
    }
    let mut list: Vec<J> = topics.to_vec();
    let mut made_idx: Vec<usize> = Vec::new();
    let mut added = 0usize;
    let mut updated = 0usize;
    let mut same = 0usize;
    let who = jobj(vec![("author", jstr(author)), ("now", jstr(now))]);
    for (i, item) in items.iter().enumerate() {
        let comp_join = item_comps[i].join(",");
        let marks = Marks {
            title: fnv(&truthy_str(item.get("title"))),
            description: fnv(&truthy_str(item.get("description"))),
            components: fnv(&comp_join),
        };
        let keys = &item_keys[i];
        if let Some(j) = of[i] {
            let old = list[j].clone();
            let was = read_made(&old);
            let mut next_map = match &old {
                J::Object(o) => o.clone(),
                _ => Map::new(),
            };
            let mut keep = marks.clone();
            let old_title = truthy_str(old.get("title"));
            if was.0.as_deref() == Some(fnv(&old_title).as_str()) {
                if let Some(t) = item.get("title") {
                    next_map.insert("title".into(), t.clone());
                } else if let Some(o) = old.get("title") {
                    next_map.insert("title".into(), o.clone());
                }
            } else if let Some(wt) = &was.0 {
                if !wt.is_empty() {
                    keep.title = wt.clone();
                }
            }
            let old_desc = truthy_str(old.get("description"));
            if was.1.as_deref() == Some(fnv(&old_desc).as_str()) {
                if let Some(d) = item.get("description") {
                    next_map.insert("description".into(), d.clone());
                } else if let Some(o) = old.get("description") {
                    next_map.insert("description".into(), o.clone());
                }
            } else if let Some(wd) = &was.1 {
                if !wd.is_empty() {
                    keep.description = wd.clone();
                }
            }
            let old_refs = str_list(old.get("refs"));
            let mut view_id = find_view_id(&old_refs);
            let mut viewpoints_changed = false;
            if was.2.as_deref() != Some(marks.components.as_str()) {
                if let Some(mut vp) = view(&item_comps[i]) {
                    let old_vps: Vec<J> = old.get("viewpoints").and_then(J::as_array).cloned().unwrap_or_default();
                    let at = old_vps.iter().position(|v| strict_eq(v.get("guid"), &view_id));
                    match at {
                        Some(k) => {
                            let mut vm = match &vp {
                                J::Object(o) => o.clone(),
                                _ => Map::new(),
                            };
                            vm.insert("guid".into(), jstr(&view_id));
                            vp = J::Object(vm);
                            let mut next_vps: Vec<J> = old_vps.clone();
                            next_vps[k] = vp;
                            next_map.insert("viewpoints".into(), J::Array(next_vps));
                        }
                        None => {
                            view_id = truthy_str(vp.get("guid"));
                            let mut next_vps: Vec<J> = vec![vp.clone()];
                            next_vps.extend(old_vps.iter().cloned());
                            next_map.insert("viewpoints".into(), J::Array(next_vps));
                        }
                    }
                    viewpoints_changed = true;
                }
            }
            let next_refs = refs_with(&old_refs, keys, &keep, &view_id);
            next_map.insert("refs".into(), J::Array(next_refs.iter().map(|r| jstr(r)).collect()));
            let next = J::Object(next_map);
            let refs_changed = sorted_join(&next_refs) != sorted_join(&old_refs);
            let changed = next.get("title") != old.get("title")
                || next.get("description") != old.get("description")
                || viewpoints_changed
                || refs_changed;
            if changed {
                list[j] = stamp(&next, &who);
                updated += 1;
            } else {
                same += 1;
            }
            made_idx.push(j);
        } else {
            let vp = view(&item_comps[i]);
            let vp_guid = vp.as_ref().map(|v| truthy_str(v.get("guid"))).unwrap_or_default();
            let status_s = if truthy(item.get("status")) { sval(item.get("status")) } else { "Open".to_string() };
            let mut m = Map::new();
            m.insert("guid".into(), jstr(&guid()));
            m.insert("title".into(), item.get("title").cloned().unwrap_or(J::Null));
            m.insert("status".into(), jstr(&status_s));
            if let Some(t) = item.get("type") {
                if !t.is_null() {
                    m.insert("type".into(), t.clone());
                }
            }
            m.insert("author".into(), jstr(author));
            m.insert("created".into(), jstr(now));
            if let Some(d) = item.get("description") {
                if !d.is_null() {
                    m.insert("description".into(), d.clone());
                }
            }
            m.insert("labels".into(), J::Array(vec![]));
            m.insert("assignedTo".into(), jstr(""));
            m.insert("dueDate".into(), jstr(""));
            m.insert("priority".into(), jstr(""));
            m.insert("comments".into(), J::Array(vec![]));
            m.insert(
                "viewpoints".into(),
                J::Array(match &vp {
                    Some(v) => vec![v.clone()],
                    None => vec![],
                }),
            );
            let refs = refs_with(&[], keys, &marks, &vp_guid);
            m.insert("refs".into(), J::Array(refs.iter().map(|r| jstr(r)).collect()));
            list.push(J::Object(m));
            let idx = list.len() - 1;
            made_idx.push(idx);
            added += 1;
        }
    }
    let mut covered: HashSet<String> = HashSet::new();
    for it in items {
        if it.get("kind").and_then(J::as_str) == Some("clash") {
            for k in str_list(it.get("keys")) {
                covered.insert(k);
            }
        }
    }
    let mine: HashSet<usize> = made_idx.iter().copied().collect();
    let mut out: Vec<J> = Vec::new();
    for (i, t) in list.iter().enumerate() {
        let refs = str_list(t.get("refs"));
        let has_clash = has_prefix(&refs, CLASH);
        let every_ok = refs.iter().all(|r| !r.starts_with(CLASH) || covered.contains(r));
        let keep = mine.contains(&i) || !untouched(t) || !has_clash || !every_ok;
        if keep {
            out.push(t.clone());
        }
    }
    let removed = list.len() - out.len();
    let made: Vec<J> = made_idx.iter().map(|i| list[*i].clone()).collect();
    jobj(vec![
        ("topics", J::Array(out)),
        ("made", J::Array(made)),
        ("added", jnum(added as f64)),
        ("updated", jnum(updated as f64)),
        ("same", jnum(same as f64)),
        ("removed", jnum(removed as f64)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    fn strs(a: Vec<String>) -> J {
        J::Array(a.into_iter().map(J::String).collect())
    }
    fn topics() -> Vec<J> {
        j(
            r#"[{"guid":"t1","title":"Door clash","description":"Wall A","status":"Open","type":"Clash","assignedTo":"Bob","author":"Ann","labels":["mep","struct"],"dueDate":"2026-12-25","priority":"High","comments":[{"text":"hi","viewpoint":"v1"}],"viewpoints":[{"guid":"v1","selection":["0aBcDeFgHiJkLmNoPqRsTu"]},{"guid":"v2"}],"refs":["urn:cadcraft:clash:a","urn:cadcraft:clash:b"]},
            {"guid":"t2","title":"Ids issue","description":"Report","status":"Resolved","assignedTo":"Ann","author":"Bob","labels":["fire"],"dueDate":"2026-01-01","refs":[]},
            {"guid":"t3","title":"","description":"no status","status":"","assignedTo":"Bob","viewpoints":[]}]"#,
        )
        .as_array()
        .cloned()
        .unwrap_or_default()
    }

    #[test]
    fn issue_fields_lists_filters_edits_views_items_match_the_js_oracle() {
        let o = j(include_str!("doc_issue_fields_oracle.json"));
        let ts = topics();
        let closed_in = [json!("Open"), json!(" Closed "), json!("RESOLVED"), json!("done"), json!("closed-ish"), json!(""), J::Null];
        let closed = J::Array(closed_in.iter().map(|x| J::Bool(is_closed(Some(x)))).collect());
        assert_eq!(closed, o["closed"]);
        let late = json!([
            is_late(&j(r#"{"dueDate":"2026-01-01T12:00:00Z","status":"Open"}"#), "2026-12-20"),
            is_late(&j(r#"{"dueDate":"2026-12-20","status":"Open"}"#), "2026-12-20"),
            is_late(&j(r#"{"dueDate":"2026-01-01","status":"Closed"}"#), "2026-12-20"),
            is_late(&j(r#"{"dueDate":"not a date","status":"Open"}"#), "2026-12-20"),
            is_late(&j(r#"{"status":"Open"}"#), "2026-12-20"),
        ]);
        assert_eq!(late, o["late"]);
        assert_eq!(strs(people_of(&ts)), o["people"]);
        assert_eq!(strs(labels_of(&ts)), o["labels"]);
        assert_eq!(strs(statuses_of(&ts)), o["statuses"]);
        let guids = |opts: J| -> J {
            J::Array(filter_sort(&ts, &opts, "2026-12-20").iter().map(|t| t.get("guid").cloned().unwrap_or(J::Null)).collect())
        };
        assert_eq!(
            json!({
                "person": guids(json!({"person": "Bob"})),
                "label": guids(json!({"label": "mep"})),
                "status": guids(json!({"status": "Open"})),
                "late": guids(json!({"due": "late"})),
                "dated": guids(json!({"due": "dated"})),
                "undated": guids(json!({"due": "undated"})),
                "sortDue": guids(json!({"sort": "due"})),
                "sortPerson": guids(json!({"sort": "person"})),
                "sortLabel": guids(json!({"sort": "label"})),
                "sortStatus": guids(json!({"sort": "status"})),
                "sortTitle": guids(json!({"sort": "title"})),
                "none": guids(json!({})),
            }),
            o["filter"]
        );
        let who = json!({"author": "Me", "now": "2026-12-20T10:00:00Z"});
        assert_eq!(
            json!([
                edit_topic(&ts[0], &json!({"title": "Door clash", "labels": ["mep", "struct"]}), &who),
                edit_topic(&ts[0], &json!({"title": "Door clash", "labels": ["mep"]}), &who),
                edit_topic(&ts[1], &json!({"status": "Open", "dueDate": ""}), &who),
                edit_topic(&ts[2], &json!({"labels": []}), &who),
            ]),
            o["edit"]
        );
        let same_ref = edit_topic(&ts[0], &json!({"title": "Door clash", "labels": ["mep", "struct"]}), &who);
        assert_eq!(same_ref, ts[0]);
        let changed_ref = edit_topic(&ts[0], &json!({"title": "x", "nope": 1}), &who);
        assert_eq!(changed_ref.get("title"), Some(&json!("x")));
        assert_eq!(o["editSame"], json!(false));
        assert_eq!(
            json!([
                add_view(&ts[0], &json!({"guid": "v3"}), &who),
                remove_view(&ts[0], 0, &who),
                remove_view(&ts[0], 9, &who),
                move_view(&ts[0], 0, 1, &who),
                move_view(&ts[0], 0, 5, &who),
                move_view(&ts[0], 1, -1, &who)
            ]),
            json!([o["addView"], o["removeView"][0], o["removeView"][1], o["moveView"][0], o["moveView"][1], o["moveView"][2]])
        );
        let ids_result = j(
            r#"{"specs":[{"identifier":"R.1","name":"Fire rating","index":0,"status":"fail","failures":[{"guid":"0aBcDeFgHiJkLmNoPqRsTu","facets":[{"text":"FireRating"},{"text":"2h"}]},{"guid":"1aBcDeFgHiJkLmNoPqRsTu","facets":[{"text":"FireRating"}]}]},{"name":"Fire rating","index":1,"status":"fail","failures":[{"guid":"bad-guid","facets":[{"text":"Width"}]}]},{"identifier":"R.1","name":"Fire rating","index":2,"status":"fail","failures":[{"guid":"2aBcDeFgHiJkLmNoPqRsTu","facets":[{"text":""},{"text":"Height"}]}]},{"identifier":"R.2","name":"Passed","index":3,"status":"pass"},{"index":4,"status":"fail","failures":[]}]}"#,
        );
        let describe = |s: &J, reqs: &[String]| -> String {
            let name = if truthy(s.get("name")) {
                sval(s.get("name"))
            } else {
                format!("#{}", num_str(s.get("index").and_then(J::as_f64).unwrap_or(f64::NAN) + 1.0))
            };
            format!("{name} | {}", reqs.join("; "))
        };
        assert_eq!(J::Array(ids_items(&ids_result, "checks/123", &describe)), o["idsItems"]);
        assert_eq!(J::Array(ids_items(&J::Null, "x", &describe)), o["idsItemsEmpty"]);
        let clash_topics = json!([
            {"title": "Clash 1", "description": "desc", "status": "Open", "pairs": ["a", "b/c"], "viewpoints": [{"selection": ["0aBcDeFgHiJkLmNoPqRsTu", "x"]}]},
            {"title": "Clash 2", "type": "Issue", "description": "d2", "pairs": [], "viewpoints": []}
        ]);
        assert_eq!(J::Array(clash_items(clash_topics.as_array().cloned().unwrap_or_default().as_slice())), o["clashItems"]);
    }

    #[test]
    fn merge_made_matches_the_js_oracle() {
        let o = j(include_str!("doc_issue_fields_oracle.json"));
        let counter = Cell::new(0usize);
        let guid = || {
            let n = counter.get() + 1;
            counter.set(n);
            format!("g{n}")
        };
        let view = |comps: &[String]| -> Option<J> {
            if comps.is_empty() {
                return None;
            }
            let joined = comps.join("_");
            let short: String = joined.chars().take(8).collect();
            Some(json!({"guid": format!("view-{short}"), "selection": comps}))
        };
        let items1 = json!([
            {"kind": "ids", "keys": ["urn:cadcraft:ids:x:R.1"], "title": "Rule 1", "description": "Needs 2h", "type": "Issue", "components": ["0aBcDeFgHiJkLmNoPqRsTu"]},
            {"kind": "clash", "keys": ["urn:cadcraft:clash:a", "urn:cadcraft:clash:b"], "title": "Clash 1", "description": "d", "type": "Clash", "status": "Open", "components": ["0aBcDeFgHiJkLmNoPqRsTu"]}
        ]);
        let ia = items1.as_array().cloned().unwrap_or_default();
        let m1 = merge_made(&[], &ia, "Me", "2026-12-20T10:00:00Z", &guid, &view);
        assert_eq!(m1, o["merge1"]);
        let after = m1["topics"].as_array().cloned().unwrap_or_default();
        let m2 = merge_made(&after, &ia, "Me", "2026-12-20T10:00:00Z", &guid, &view);
        assert_eq!(
            json!({"added": m2["added"], "updated": m2["updated"], "same": m2["same"], "removed": m2["removed"], "madeCount": m2["made"].as_array().map(Vec::len), "topicCount": m2["topics"].as_array().map(Vec::len)}),
            o["merge2"]
        );
        let edited: Vec<J> = after
            .iter()
            .enumerate()
            .map(|(i, t)| {
                if i == 0 {
                    let mut m = match t {
                        J::Object(o) => o.clone(),
                        _ => Map::new(),
                    };
                    m.insert("title".into(), jstr("My title"));
                    m.insert("assignedTo".into(), jstr("Bo"));
                    J::Object(m)
                } else {
                    t.clone()
                }
            })
            .collect();
        let items3 = json!([
            {"kind": "ids", "keys": ["urn:cadcraft:ids:x:R.1"], "title": "Rule 1", "description": "Needs 2h", "type": "Issue", "components": ["0aBcDeFgHiJkLmNoPqRsTu"]},
            {"kind": "clash", "keys": ["urn:cadcraft:clash:a", "urn:cadcraft:clash:b"], "title": "Clash 1 renamed", "description": "d", "type": "Clash", "status": "Open", "components": ["0aBcDeFgHiJkLmNoPqRsTu", "1aBcDeFgHiJkLmNoPqRsTu"]}
        ]);
        let i3 = items3.as_array().cloned().unwrap_or_default();
        let m3 = merge_made(&edited, &i3, "Me", "2026-12-20T10:00:00Z", &guid, &view);
        let titles: Vec<J> =
            m3["topics"].as_array().map(|a| a.iter().map(|t| t.get("title").cloned().unwrap_or(J::Null)).collect()).unwrap_or_default();
        let views: Vec<J> = m3["topics"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|t| {
                        J::Array(
                            t.get("viewpoints")
                                .and_then(J::as_array)
                                .map(|v| v.iter().map(|x| x.get("guid").cloned().unwrap_or(J::Null)).collect())
                                .unwrap_or_default(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(
            json!({"added": m3["added"], "updated": m3["updated"], "same": m3["same"], "removed": m3["removed"], "titles": J::Array(titles), "views": J::Array(views)}),
            o["merge3"]
        );
        let old_ref = |title: &str, desc: &str| format!("urn:cadcraft:made:{}:{}:{}", fnv(title), fnv(desc), fnv(""));
        let twin = |g: &str| json!({"guid": g, "title": "Dup clash", "description": "same", "status": "Open", "type": "Clash", "assignedTo": "", "dueDate": "", "priority": "", "labels": [], "comments": [], "viewpoints": [], "refs": ["urn:cadcraft:clash:a", old_ref("Dup clash", "same")]});
        let regroup = vec![twin("r1"), twin("r2")];
        let no_view = |_: &[String]| -> Option<J> { None };
        let m4 = merge_made(
            &regroup,
            &[
                json!({"kind": "clash", "keys": ["urn:cadcraft:clash:a"], "title": "Dup clash", "description": "same", "type": "Clash", "status": "Open", "components": []}),
            ],
            "Me",
            "2026-12-20T10:00:00Z",
            &guid,
            &no_view,
        );
        let guids: Vec<J> =
            m4["topics"].as_array().map(|a| a.iter().map(|t| t.get("guid").cloned().unwrap_or(J::Null)).collect()).unwrap_or_default();
        assert_eq!(
            json!({"added": m4["added"], "updated": m4["updated"], "same": m4["same"], "removed": m4["removed"], "guids": J::Array(guids)}),
            o["merge4"]
        );
    }
}

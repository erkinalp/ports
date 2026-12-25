//! packver.js — the version and changelog rule for packs and documents (BK.153 versioning, BK.154 changelog).
//! Host-free, no imports. The PHP twin is core/classes/PackVersioning.php; both give the same errors word for word.
//! Rule: MAJOR.MINOR.PATCH; 0.x = for discussion; 1.0.0 and up only when the owner adopts (`adopted {by: "owner",
//! date}`); `changelog` = [{version, date, added[], changed[], fixed[]}] newest first, first = the current version.
//!
//! - [`validate_pack_version`] → (ok, errors)
//! - [`is_version`], [`parse_version`], [`compare_versions`], [`version_status`], [`version_label`]
//! - [`changelog_newest_first`], [`parse_changelog_markdown`] → (changelog, errors), [`changelog_to_markdown`]

use std::sync::OnceLock;

use serde_json::{Map, Value as J};

use super::{js_str, msg, own_keys};

/// The changelog sections, in the reference's order (`CHANGE_KINDS`).
pub const CHANGE_KINDS: [(&str, &str); 3] = [("added", "Added"), ("changed", "Changed"), ("fixed", "Fixed")];
pub const MAX_ENTRIES: usize = 200;
pub const MAX_LINES: usize = 100;
pub const MAX_TEXT: usize = 500;

fn version_part(p: &str) -> bool {
    let b = p.as_bytes();
    if b == b"0" {
        return true;
    }
    (1..=6).contains(&b.len()) && b.first().is_some_and(|c| (b'1'..=b'9').contains(c)) && b.iter().all(|c| c.is_ascii_digit())
}

/// `isVersion(v)`: MAJOR.MINOR.PATCH (no "v", no words after it; each part up to 6 digits).
pub fn is_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| version_part(p))
}

/// `parseVersion(v)`: `[major, minor, patch]`, or None.
pub fn parse_version(v: &str) -> Option<[u32; 3]> {
    if !is_version(v) {
        return None;
    }
    let mut it = v.split('.');
    let a = it.next()?.parse::<u32>().ok()?;
    let b = it.next()?.parse::<u32>().ok()?;
    let c = it.next()?.parse::<u32>().ok()?;
    Some([a, b, c])
}

/// `compareVersions(a, b)`: -1, 0 or 1 (an unparseable version counts as 0.0.0).
pub fn compare_versions(a: &str, b: &str) -> i32 {
    let x = parse_version(a).unwrap_or([0, 0, 0]);
    let y = parse_version(b).unwrap_or([0, 0, 0]);
    for i in 0..3 {
        let (xa, yb) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if xa != yb {
            return if xa < yb { -1 } else { 1 };
        }
    }
    0
}

/// `versionStatus(v)`: `adopted` from 1.0.0 on, else `discussion`.
pub fn version_status(v: &str) -> &'static str {
    if parse_version(v).is_some_and(|p| p[0] >= 1) { "adopted" } else { "discussion" }
}

/// `versionLabel(v, adopted)`: the version and its status in words.
pub fn version_label(v: &str, adopted: bool) -> String {
    let Some(p) = parse_version(v) else { return v.to_string() };
    let status = if p[0] >= 1 {
        msg(if adopted { "packver.status.adopted.owner" } else { "packver.status.adopted" }, &[])
    } else {
        msg("packver.status.discussion", &[])
    };
    msg("packver.label", &[("version", v.to_string()), ("status", status)])
}

fn is_obj(x: Option<&J>) -> bool {
    matches!(x, Some(J::Object(_)))
}
fn truthy(x: Option<&J>) -> bool {
    match x {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(J::String(s)) => !s.is_empty(),
        Some(J::Array(_)) => true,
        Some(J::Object(_)) => true,
    }
}

/// `changelogNewestFirst(list)`: the entries that carry a version, newest first (stable).
pub fn changelog_newest_first(list: &J) -> Vec<J> {
    let Some(a) = list.as_array() else { return Vec::new() };
    let mut out: Vec<J> =
        a.iter().filter(|e| e.is_object() && e.get("version").and_then(J::as_str).is_some_and(is_version)).cloned().collect();
    out.sort_by(|x, y| {
        let xv = x.get("version").and_then(J::as_str).unwrap_or("");
        let yv = y.get("version").and_then(J::as_str).unwrap_or("");
        compare_versions(yv, xv).cmp(&0)
    });
    out
}

/// `validDate(d)`: `YYYY-MM-DD` and a real calendar day (`Date.UTC` keeps it: years 0–99 count as 1900–1999 and fail).
fn valid_date(d: Option<&J>) -> bool {
    let Some(s) = d.and_then(J::as_str) else { return false };
    let b = s.as_bytes();
    if b.len() != 10 || b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') {
        return false;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return false;
    }
    let Some(y) = s.get(0..4).and_then(|x| x.parse::<i64>().ok()) else { return false };
    let Some(mo) = s.get(5..7).and_then(|x| x.parse::<i64>().ok()) else { return false };
    let Some(da) = s.get(8..10).and_then(|x| x.parse::<i64>().ok()) else { return false };
    // Date.UTC(year 0..99) maps to 1900 + year, and getUTCFullYear() === year then fails
    if y < 100 || !(1..=12).contains(&mo) {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match mo {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        _ => 0,
    };
    (1..=days).contains(&da)
}

fn perr(e: &mut Vec<String>, p: &str, m: String) {
    if e.len() < 50 {
        e.push(format!("{p}: {m}"));
    }
}

/// `validatePackVersion(doc, path)`: (ok, errors).
pub fn validate_pack_version(doc: &J, path: &str) -> (bool, Vec<String>) {
    let mut errors: Vec<String> = Vec::new();
    let J::Object(doc) = doc else {
        return (false, vec![format!("{path}: is not an object with a version and a changelog")]);
    };
    let has = |k: &str| doc.contains_key(k);
    let version = doc.get("version");
    if !has("version") {
        perr(&mut errors, &format!("{path}.version"), "is required: write it as MAJOR.MINOR.PATCH, for example 0.1.0".to_string());
    } else if !version.and_then(J::as_str).is_some_and(is_version) {
        perr(
            &mut errors,
            &format!("{path}.version"),
            "must be MAJOR.MINOR.PATCH, three whole numbers like 0.3.1 (no \"v\", no words after it)".to_string(),
        );
    }
    let p = version.and_then(J::as_str).and_then(parse_version);
    if has("adopted") {
        let a = doc.get("adopted");
        if !is_obj(a) {
            perr(&mut errors, &format!("{path}.adopted"), "must be {\"by\": \"owner\", \"date\": \"YYYY-MM-DD\"}".to_string());
        } else if let Some(a) = a.and_then(J::as_object) {
            for k in own_keys(a) {
                if !["by", "date"].contains(&k.as_str()) {
                    perr(&mut errors, &format!("{path}.adopted.{k}"), "is not a field of an adoption (by, date)".to_string());
                }
            }
            if a.get("by").and_then(J::as_str) != Some("owner") {
                perr(&mut errors, &format!("{path}.adopted.by"), "must be \"owner\": only the owner adopts a version".to_string());
            }
            if !valid_date(a.get("date")) {
                perr(&mut errors, &format!("{path}.adopted.date"), "must be a date written YYYY-MM-DD".to_string());
            }
        }
    }
    if let Some(p) = p {
        if p[0] >= 1 && !has("adopted") {
            perr(
                &mut errors,
                &format!("{path}.adopted"),
                "is required from version 1.0.0 on: 1.0.0 is only for what the owner has adopted (adopted {\"by\": \"owner\", \"date\": \"YYYY-MM-DD\"}); until then stay on 0.x, for discussion".to_string(),
            );
        }
        if p[0] == 0 && has("adopted") {
            perr(
                &mut errors,
                &format!("{path}.adopted"),
                "must be left out on a 0.x version: 0.x means for discussion, not adopted".to_string(),
            );
        }
    }
    if !has("changelog") {
        perr(
            &mut errors,
            &format!("{path}.changelog"),
            "is required: every version records what was added, changed and fixed, newest first".to_string(),
        );
    } else if !matches!(doc.get("changelog"), Some(J::Array(_))) {
        perr(&mut errors, &format!("{path}.changelog"), "must be a list of versions, newest first".to_string());
    } else if let Some(J::Array(log)) = doc.get("changelog") {
        if log.is_empty() {
            perr(
                &mut errors,
                &format!("{path}.changelog"),
                "is empty: record what the current version added, changed or fixed".to_string(),
            );
        } else {
            if log.len() > MAX_ENTRIES {
                perr(&mut errors, &format!("{path}.changelog"), format!("has more than {MAX_ENTRIES} versions"));
            }
            let mut prev: Option<String> = None;
            let mut prev_date: Option<String> = None;
            for (i, e) in log.iter().take(MAX_ENTRIES).enumerate() {
                let q = format!("{path}.changelog[{i}]");
                let Some(e) = e.as_object() else {
                    perr(&mut errors, &q, "must be {\"version\", \"date\", \"added\", \"changed\", \"fixed\"}".to_string());
                    prev = None;
                    continue;
                };
                for k in own_keys(e) {
                    if !["version", "date", "added", "changed", "fixed"].contains(&k.as_str()) {
                        perr(
                            &mut errors,
                            &format!("{q}.{k}"),
                            "is not a field of a changelog entry (version, date, added, changed, fixed)".to_string(),
                        );
                    }
                }
                let ev = e.get("version").and_then(J::as_str);
                if !ev.is_some_and(is_version) {
                    perr(&mut errors, &format!("{q}.version"), "must be MAJOR.MINOR.PATCH, like 0.3.1".to_string());
                    prev = None;
                } else if let Some(ev) = ev {
                    if let Some(px) = prev.as_deref() {
                        if compare_versions(ev, px) == 0 {
                            perr(&mut errors, &format!("{q}.version"), format!("is listed twice ({ev})"));
                        } else if compare_versions(ev, px) > 0 {
                            perr(
                                &mut errors,
                                &format!("{q}.version"),
                                format!("{ev} is newer than the entry above it ({px}): write the newest version first"),
                            );
                        }
                    }
                    prev = Some(ev.to_string());
                }
                if !valid_date(e.get("date")) {
                    perr(&mut errors, &format!("{q}.date"), "must be a date written YYYY-MM-DD".to_string());
                } else if let Some(date) = e.get("date").and_then(J::as_str) {
                    if let Some(pd) = prev_date.as_deref()
                        && date > pd
                    {
                        perr(&mut errors, &format!("{q}.date"), "is later than the entry above it: newest first".to_string());
                    }
                    prev_date = Some(date.to_string());
                }
                let mut said = 0usize;
                for (k, _) in CHANGE_KINDS {
                    let Some(x) = e.get(k) else { continue };
                    let Some(lines) = x.as_array() else {
                        perr(&mut errors, &format!("{q}.{k}"), "must be a list of short sentences".to_string());
                        continue;
                    };
                    if lines.len() > MAX_LINES {
                        perr(&mut errors, &format!("{q}.{k}"), format!("has more than {MAX_LINES} lines"));
                    }
                    for (j, line) in lines.iter().take(MAX_LINES).enumerate() {
                        let Some(s) = line.as_str().filter(|s| !crate::js::trim(s).is_empty()) else {
                            perr(&mut errors, &format!("{q}.{k}[{j}]"), "must be a sentence".to_string());
                            continue;
                        };
                        if s.chars().count() > MAX_TEXT {
                            perr(&mut errors, &format!("{q}.{k}[{j}]"), format!("is longer than {MAX_TEXT} characters"));
                        } else {
                            said = said.saturating_add(1);
                        }
                    }
                }
                if said == 0 {
                    perr(&mut errors, &q, "says nothing: list what this version added, changed or fixed".to_string());
                }
            }
            if let Some(v) = version.and_then(J::as_str).filter(|v| is_version(v))
                && let Some(first) = log.first().and_then(J::as_object)
                && let Some(fv) = first.get("version").and_then(J::as_str).filter(|v| is_version(v))
                && fv != v
            {
                perr(
                    &mut errors,
                    &format!("{path}.changelog[0].version"),
                    format!("must be the current version ({v}): the newest entry comes first"),
                );
            }
        }
    }
    (errors.is_empty(), errors)
}

fn h2_re() -> Option<&'static regex::Regex> {
    static RX: OnceLock<Option<regex::Regex>> = OnceLock::new();
    RX.get_or_init(|| regex::Regex::new(r"^##\s+\[?v?([^\]\s]+)\]?\s*(?:[-–—]\s*(\S+))?\s*$").ok()).as_ref()
}
fn h3_re() -> Option<&'static regex::Regex> {
    static RX: OnceLock<Option<regex::Regex>> = OnceLock::new();
    RX.get_or_init(|| regex::Regex::new(r"(?i)^###\s+(Added|Changed|Fixed)\s*$").ok()).as_ref()
}
fn bullet_re() -> Option<&'static regex::Regex> {
    static RX: OnceLock<Option<regex::Regex>> = OnceLock::new();
    RX.get_or_init(|| regex::Regex::new(r"^\s*[-*]\s+(.+?)\s*$").ok()).as_ref()
}

/// `parseChangelogMarkdown(md)`: (changelog, errors). The changelog entries keep the reference's field order.
pub fn parse_changelog_markdown(md: &str) -> (Vec<J>, Vec<String>) {
    let mut log: Vec<J> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let norm = md.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut cur: Option<Map<String, J>> = None;
    let mut kind: Option<String> = None;
    for (n, line) in lines.iter().enumerate() {
        if let Some(rx) = h2_re()
            && let Some(caps) = rx.captures(line)
        {
            if let Some(c) = cur.take() {
                log.push(J::Object(c));
            }
            let ver = caps.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
            let date = caps.get(2).map(|m| m.as_str().to_string()).unwrap_or_default();
            let mut o = Map::new();
            o.insert("version".to_string(), J::String(ver.clone()));
            o.insert("date".to_string(), J::String(date));
            cur = Some(o);
            kind = None;
            if !is_version(&ver) {
                errors.push(format!("line {}: \"{ver}\" is not MAJOR.MINOR.PATCH", n.saturating_add(1)));
            }
            continue;
        }
        if let Some(rx) = h3_re()
            && let Some(caps) = rx.captures(line)
        {
            let word = caps.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
            kind = Some(word.to_lowercase());
            if cur.is_none() {
                errors.push(format!("line {}: \"### {word}\" comes before any \"## version - date\" heading", n.saturating_add(1)));
            }
            continue;
        }
        if let (Some(c), Some(k)) = (cur.as_mut(), kind.as_deref())
            && let Some(rx) = bullet_re()
            && let Some(caps) = rx.captures(line)
        {
            let text = caps.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
            match c.get_mut(k) {
                Some(J::Array(a)) => a.push(J::String(text)),
                _ => {
                    c.insert(k.to_string(), J::Array(vec![J::String(text)]));
                }
            }
        }
    }
    if let Some(c) = cur.take() {
        log.push(J::Object(c));
    }
    if log.is_empty() {
        errors.push("no \"## 1.2.0 - 2026-11-11\" headings found".to_string());
    }
    (log, errors)
}

/// `changelogToMarkdown(list)`: the changelog as Markdown, newest first.
pub fn changelog_to_markdown(list: &J) -> String {
    let mut out = String::from("# Changelog\n");
    for e in changelog_newest_first(list) {
        let version = js_str(e.get("version"));
        let date = if truthy(e.get("date")) { js_str(e.get("date")) } else { String::new() };
        out.push_str(&format!("\n## {version} - {date}\n"));
        for (k, label) in CHANGE_KINDS {
            if let Some(J::Array(lines)) = e.get(k)
                && !lines.is_empty()
            {
                out.push_str(&format!("\n### {label}\n"));
                for l in lines {
                    out.push_str(&format!("- {}\n", js_str(Some(l))));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oracle() -> J {
        serde_json::from_str(include_str!("../libitem_validate_oracle.json")).unwrap_or(J::Null)
    }
    fn cases(key: &str) -> Vec<J> {
        oracle().get(key).and_then(J::as_array).cloned().unwrap_or_default()
    }

    #[test]
    fn validate_pack_version_matches_the_js_oracle() {
        let cs = cases("packver");
        assert!(cs.len() > 20);
        for c in cs {
            let label = c.get("label").and_then(J::as_str).unwrap_or("");
            let path = c.get("path").and_then(J::as_str).unwrap_or("pack");
            let (ok, errors) = validate_pack_version(c.get("doc").unwrap_or(&J::Null), path);
            let want = c.get("out").cloned().unwrap_or(J::Null);
            assert_eq!(J::Bool(ok), want.get("ok").cloned().unwrap_or(J::Null), "ok: {label}");
            let got = J::Array(errors.into_iter().map(J::String).collect());
            assert_eq!(got, want.get("errors").cloned().unwrap_or(J::Null), "errors: {label}");
        }
    }

    #[test]
    fn version_helpers_match_the_js_oracle() {
        for c in cases("versionLabel") {
            let v = c.get("v").and_then(J::as_str).unwrap_or("");
            let adopted = c.get("adopted").and_then(J::as_bool).unwrap_or(false);
            assert_eq!(J::String(version_label(v, adopted)), c.get("out").cloned().unwrap_or(J::Null), "versionLabel {v}");
        }
        for c in cases("isVersion") {
            let v = c.get("v").and_then(J::as_str).unwrap_or("");
            assert_eq!(J::Bool(is_version(v)), c.get("out").cloned().unwrap_or(J::Null), "isVersion {v}");
        }
        for c in cases("parseVersion") {
            let v = c.get("v").and_then(J::as_str).unwrap_or("");
            let out = match parse_version(v) {
                Some(p) => J::Array(vec![J::from(p[0]), J::from(p[1]), J::from(p[2])]),
                None => J::Null,
            };
            assert_eq!(out, c.get("out").cloned().unwrap_or(J::Null), "parseVersion {v}");
        }
        for c in cases("versionStatus") {
            let v = c.get("v").and_then(J::as_str).unwrap_or("");
            assert_eq!(J::String(version_status(v).to_string()), c.get("out").cloned().unwrap_or(J::Null), "versionStatus {v}");
        }
        for c in cases("compareVersions") {
            let a = c.get("a").and_then(J::as_str).unwrap_or("");
            let b = c.get("b").and_then(J::as_str).unwrap_or("");
            assert_eq!(J::from(compare_versions(a, b)), c.get("out").cloned().unwrap_or(J::Null), "compareVersions {a} {b}");
        }
        for c in cases("changelogNewestFirst") {
            let label = c.get("label").and_then(J::as_str).unwrap_or("");
            let list = c.get("list").cloned().unwrap_or(J::Null);
            assert_eq!(J::Array(changelog_newest_first(&list)), c.get("out").cloned().unwrap_or(J::Null), "changelogNewestFirst {label}");
        }
    }

    #[test]
    fn changelog_markdown_matches_the_js_oracle() {
        for c in cases("parseChangelogMarkdown") {
            let label = c.get("label").and_then(J::as_str).unwrap_or("");
            let md = c.get("md").and_then(J::as_str).unwrap_or("");
            let (log, errors) = parse_changelog_markdown(md);
            let mut out = Map::new();
            out.insert("changelog".to_string(), J::Array(log));
            out.insert("errors".to_string(), J::Array(errors.into_iter().map(J::String).collect()));
            assert_eq!(J::Object(out), c.get("out").cloned().unwrap_or(J::Null), "parseChangelogMarkdown {label}");
        }
        for c in cases("changelogToMarkdown") {
            let label = c.get("label").and_then(J::as_str).unwrap_or("");
            let list = c.get("list").cloned().unwrap_or(J::Null);
            assert_eq!(J::String(changelog_to_markdown(&list)), c.get("out").cloned().unwrap_or(J::Null), "changelogToMarkdown {label}");
        }
    }

    #[test]
    fn hostile_versions_and_documents_do_not_panic() {
        for v in ["", ".", "..", "1..2", "-1.0.0", "9999999.0.0", "0.0.999999"] {
            let _ = is_version(v);
            let _ = parse_version(v);
            let _ = version_label(v, true);
            let _ = version_status(v);
            let _ = compare_versions(v, "1.2.3");
        }
        let _ = validate_pack_version(&J::Null, "kit");
        let _ = validate_pack_version(&J::Array(vec![J::Null]), "kit");
        let _ = parse_changelog_markdown("");
        let _ = parse_changelog_markdown("## \u{2028}\n### Added\n-\n");
        let _ = changelog_to_markdown(&J::Null);
        let _ = changelog_newest_first(&J::String("x".into()));
    }
}

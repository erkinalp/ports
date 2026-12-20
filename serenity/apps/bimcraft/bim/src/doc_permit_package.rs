//! permit-package.js — a permit package with the comments a reviewer is likely to make (0.8 EG.44, session bim_PART_2;
//! the JavaScript 0.14.0 `app/permit-package.js`). No DOM.
//!
//! It gathers what the model already knows into one folder for the plan examiner: the regulation check (the `regs`
//! add-on's report data), the other problems in the Problems list (IDS, model checks), the sheets and forms the person
//! lists, and a cover that says what is in it. "Likely review comments" are written from the checks, not guessed: a
//! rule the drawing fails is a comment; a rule it meets by a hair is a heads-up; a rule that could not be checked is a
//! question. Each cites its pack and clause as the report has it. A guide only: the registered professional and the
//! local authority decide. Nothing is sent anywhere; the person gets a zip.
//!
//!   review_comments(rows, margin) → [{ kind, where, rule, clause, required, found, source, text, fix }]
//!   problem_comments(problems, skip) → [{ kind: 'problem', where, text, source, n }]
//!   permit_markdown(spec) → the cover + checklist + comments
//!   comments_csv(comments) → CSV (formula cells neutralised)
//!   package_entries(list) · package_files({ cover, comments, ifc, reportPdf, extra }) · NAMES

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::{BTreeMap, HashMap};

use serde_json::Value as J;

use crate::js::{num_str, round, slice16};

/// The English source of the keys below (the 0.14.0 catalogs carry the same keys in en and es-MX).
pub const MESSAGES: [(&str, &str); 35] = [
    ("permit.fix.reduce", "Reduce it to the limit or below, or show the authority why a relaxation applies."),
    ("permit.fix.increase", "Increase it to the limit or above, or show the authority why a relaxation applies."),
    ("permit.fix.inside_range", "Bring it inside the range, or show the authority why a relaxation applies."),
    ("permit.comment.fail", "{head}: required {required}, the drawing has {found}{clause}."),
    ("permit.fix.change_drawing", "Change the drawing to meet the rule, or show why a relaxation applies."),
    ("permit.comment.unchecked", "{head}: this could not be checked from the model{clause}. A reviewer will ask for it."),
    ("permit.fix.add_information", "Add the missing information to the model or the drawing set (a note, a schedule or a detail)."),
    (
        "permit.comment.borderline",
        "{head}: meets the rule by {pct}% of the limit ({found} against {required}){clause}. A reviewer measuring on the sheet may call it a miss.",
    ),
    ("permit.fix.dimension", "Dimension it on the sheet, or leave more margin."),
    ("permit.md.title_default", "Permit package"),
    ("permit.md.address", "Address: {value}"),
    ("permit.md.applicant", "Applicant: {value}"),
    ("permit.md.date", "Date: {value}"),
    ("permit.md.heading_contents", "## What is in this package"),
    ("permit.md.heading_regulation", "## Regulation check"),
    ("permit.md.rules_summary", "Rules met: {met}. Rules failed: {failed}. Rules not checked: {none}."),
    ("permit.md.heading_comments", "## Comments a reviewer is likely to make"),
    (
        "permit.md.written_from_checks",
        "Written from the checks above: {fail} the drawing fails, {borderline} it meets by a hair, {unchecked} it could not be checked.",
    ),
    ("permit.md.none_found", "None found by the checks run."),
    ("permit.md.table_head", "| Kind | Where | Comment | What to do |"),
    ("permit.md.heading_problems", "## Other problems in the model"),
    ("permit.md.heading_sheets", "## Sheets"),
    ("permit.md.none_listed", "None listed."),
    ("permit.md.heading_forms", "## Forms"),
    (
        "permit.md.disclaimer",
        "This package is a guide made from the model. The registered professional and the local authority decide what is required and what is accepted. No representation is made that any requirement is met.",
    ),
    ("permit.problem.elements", "{text} ({n} elements)"),
    ("permit.csv.kind", "kind"),
    ("permit.csv.where", "where"),
    ("permit.csv.rule", "rule"),
    ("permit.csv.clause", "clause"),
    ("permit.csv.required", "required"),
    ("permit.csv.found", "found"),
    ("permit.csv.source", "source"),
    ("permit.csv.comment", "comment"),
    ("permit.csv.what_to_do", "what to do"),
];

/// A translation callback: returns the translated text for a key and its fills, or `None` to use the English table.
pub type Say<'a> = &'a dyn Fn(&str, &BTreeMap<String, String>) -> Option<String>;

fn template_of(key: &str) -> Option<&'static str> {
    MESSAGES.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// `makeMsg`'s fill: `{name}` replaced when present, `{{` / `}}` unescaped, unknown names kept as written.
pub fn fill(template: &str, fills: &BTreeMap<String, String>) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if chars.get(i + 1) == Some(&'{') {
                out.push('{');
                i += 2;
                continue;
            }
            // find the closing brace
            let mut j = i + 1;
            let mut name = String::new();
            let mut valid = true;
            while j < chars.len() && chars[j] != '}' {
                let ch = chars[j];
                if (name.is_empty() && !(ch.is_ascii_alphabetic() || ch == '_'))
                    || (!name.is_empty() && !(ch.is_ascii_alphanumeric() || ch == '_'))
                {
                    valid = false;
                }
                name.push(ch);
                j += 1;
            }
            if valid && !name.is_empty() && j < chars.len() && chars[j] == '}' {
                match fills.get(&name) {
                    Some(v) => out.push_str(v),
                    None => {
                        for ch in &chars[i..=j] {
                            out.push(*ch);
                        }
                    }
                }
                i = j + 1;
                continue;
            }
            out.push(c);
            i += 1;
        } else if c == '}' {
            if chars.get(i + 1) == Some(&'}') {
                out.push('}');
                i += 2;
            } else {
                out.push('}');
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// `msg(key, fills)`: the caller's translation when given, else the English table (`key` itself when unknown).
pub fn say(t: Option<Say<'_>>, key: &str, fills: &BTreeMap<String, String>) -> String {
    if let Some(f) = t {
        if let Some(s) = f(key, fills) {
            return s;
        }
    }
    match template_of(key) {
        Some(tpl) => fill(tpl, fills),
        None => key.to_string(),
    }
}

fn say0(t: Option<Say<'_>>, key: &str) -> String {
    say(t, key, &BTreeMap::new())
}

fn sayv(t: Option<Say<'_>>, key: &str, pairs: &[(&str, &str)]) -> String {
    let fills: BTreeMap<String, String> = pairs.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
    say(t, key, &fills)
}

fn clip(s: Option<&str>, n: usize) -> String {
    let raw = s.unwrap_or("");
    let mut cleaned = String::new();
    let mut in_space = false;
    for c in raw.chars() {
        if c <= '\u{1f}' || c == '\u{7f}' {
            cleaned.push(' ');
            in_space = true;
        } else if c.is_whitespace() {
            if !in_space {
                cleaned.push(' ');
                in_space = true;
            }
        } else {
            cleaned.push(c);
            in_space = false;
        }
    }
    slice16(cleaned.trim(), n)
}

fn esc(s: Option<&str>) -> String {
    clip(s, 400).replace('|', "/")
}

fn js_string(v: &J) -> String {
    match v {
        J::String(s) => s.clone(),
        J::Number(n) => n.as_f64().map_or_else(|| n.to_string(), num_str),
        J::Bool(b) => b.to_string(),
        J::Null => "null".to_string(),
        other => other.to_string(),
    }
}

/// The raw check values a report row carries (`{ id, ok, req, found, op, unit }`).
#[derive(Debug, Clone, Default)]
pub struct Raw {
    pub ok: Option<bool>,
    pub found: Option<f64>,
    pub op: Option<String>,
    pub req: Option<f64>,
}

/// One row of the regulation report: its strings plus the optional raw check.
#[derive(Debug, Clone, Default)]
pub struct ReviewRow {
    pub place: Option<String>,
    pub label: Option<String>,
    pub clause: Option<String>,
    pub required: Option<String>,
    pub found: Option<String>,
    pub source: Option<String>,
    pub result: Option<String>,
    pub raw: Option<Raw>,
}

/// A likely review comment.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewComment {
    pub kind: &'static str,
    pub place: String,
    pub rule: String,
    pub clause: String,
    pub required: String,
    pub found: String,
    pub source: String,
    pub text: String,
    pub fix: String,
}

impl ReviewComment {
    /// The JS shape of a review comment.
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("kind".into(), J::String(self.kind.into()));
        for (k, v) in [
            ("where", &self.place),
            ("rule", &self.rule),
            ("clause", &self.clause),
            ("required", &self.required),
            ("found", &self.found),
            ("source", &self.source),
            ("text", &self.text),
            ("fix", &self.fix),
        ] {
            o.insert(k.into(), J::String(v.clone()));
        }
        J::Object(o)
    }
}

fn fail_fix(op: Option<&str>, t: Option<Say<'_>>) -> String {
    match op {
        Some("<=") => say0(t, "permit.fix.reduce"),
        Some(">=") => say0(t, "permit.fix.increase"),
        Some("between") => say0(t, "permit.fix.inside_range"),
        _ => say0(t, "permit.fix.change_drawing"),
    }
}

fn yes_meets(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    l.contains("meets") || l.contains("pass") || l.contains("yes")
}
fn has_fail(s: &str) -> bool {
    s.to_ascii_lowercase().contains("fail")
}

/// `reviewComments(rows, { margin })`: a rule the drawing fails is a comment; a rule it meets by a hair (within
/// `margin` of the limit) is a heads-up; a rule that could not be checked is a question. Fail, borderline, unchecked.
pub fn review_comments(rows: &[ReviewRow], margin: f64, t: Option<Say<'_>>) -> Vec<ReviewComment> {
    let mut out: Vec<ReviewComment> = Vec::new();
    for r in rows {
        let raw = r.raw.clone().unwrap_or_default();
        let ok = raw.ok.or_else(|| {
            let res = r.result.as_deref().unwrap_or("");
            if yes_meets(res) {
                Some(true)
            } else if has_fail(res) {
                Some(false)
            } else {
                None
            }
        });
        let place = clip(r.place.as_deref(), 120);
        let rule = clip(r.label.as_deref(), 160);
        let clause = clip(r.clause.as_deref(), 80);
        let required = clip(r.required.as_deref(), 80);
        let found = clip(r.found.as_deref(), 80);
        let source = clip(r.source.as_deref(), 200);
        let head = if place.is_empty() { rule.clone() } else { format!("{rule} ({place})") };
        let cl = if clause.is_empty() { String::new() } else { format!(" [{clause}]") };
        if ok == Some(false) {
            let text = sayv(t, "permit.comment.fail", &[("head", &head), ("required", &required), ("found", &found), ("clause", &cl)]);
            let fix = fail_fix(raw.op.as_deref(), t);
            out.push(ReviewComment { kind: "fail", place, rule, clause, required, found, source, text, fix });
        } else if ok.is_none() {
            let text = sayv(t, "permit.comment.unchecked", &[("head", &head), ("clause", &cl)]);
            out.push(ReviewComment {
                kind: "unchecked",
                place,
                rule,
                clause,
                required,
                found,
                source,
                text,
                fix: say0(t, "permit.fix.add_information"),
            });
        } else if let (Some(found_raw), Some(req)) = (raw.found, raw.req) {
            let is_le = raw.op.as_deref() == Some("<=");
            let is_ge = raw.op.as_deref() == Some(">=");
            if ok == Some(true) && (is_le || is_ge) && req > 0.0 && found_raw.is_finite() && req.is_finite() {
                let room = if is_le { (req - found_raw) / req } else { (found_raw - req) / req };
                if room >= 0.0 && room <= margin {
                    let pct = num_str(round(room * 1000.0) / 10.0);
                    let text = sayv(
                        t,
                        "permit.comment.borderline",
                        &[("head", &head), ("pct", &pct), ("found", &found), ("required", &required), ("clause", &cl)],
                    );
                    out.push(ReviewComment {
                        kind: "borderline",
                        place,
                        rule,
                        clause,
                        required,
                        found,
                        source,
                        text,
                        fix: say0(t, "permit.fix.dimension"),
                    });
                }
            }
        }
    }
    let rank = |k: &str| match k {
        "fail" => 0,
        "borderline" => 1,
        "unchecked" => 2,
        _ => 3,
    };
    out.sort_by_key(|c| rank(c.kind));
    out
}

/// A problem from the Problems list.
#[derive(Debug, Clone, Default)]
pub struct ProblemInput {
    pub source_kind: Option<String>,
    pub kind: Option<String>,
    pub severity: Option<String>,
    pub text: Option<String>,
    pub message: Option<String>,
    pub code: Option<String>,
    pub source_name: Option<String>,
}

/// A grouped problem comment.
#[derive(Debug, Clone, PartialEq)]
pub struct ProblemComment {
    pub kind: &'static str,
    pub place: String,
    pub text: String,
    pub source: String,
    pub n: usize,
}

impl ProblemComment {
    pub fn to_json(&self) -> J {
        serde_json::json!({"kind": self.kind, "where": self.place, "text": self.text, "source": self.source, "n": self.n})
    }
}

/// `problemComments(problems, { skip })`: non-regulation Problems, one per message, counted.
pub fn problem_comments(problems: &[ProblemInput], skip: &[&str], t: Option<Say<'_>>) -> Vec<ProblemComment> {
    let mut by: Vec<(String, ProblemComment)> = Vec::new();
    for p in problems {
        let sk = p.source_kind.as_deref().filter(|s| !s.is_empty()).or(p.kind.as_deref()).unwrap_or("");
        if skip.contains(&sk) {
            continue;
        }
        if p.severity.as_deref() == Some("note") {
            continue;
        }
        let said = p.text.as_deref().or(p.message.as_deref()).unwrap_or("");
        let src_name =
            p.source_name.as_deref().filter(|s| !s.is_empty()).or(p.source_kind.as_deref().filter(|s| !s.is_empty())).unwrap_or("");
        let key = format!("{}|{}|{}", src_name, p.code.as_deref().unwrap_or(""), clip(Some(said), 120));
        if let Some(entry) = by.iter_mut().find(|(k, _)| *k == key) {
            entry.1.n += 1;
        } else {
            by.push((
                key,
                ProblemComment {
                    kind: "problem",
                    place: String::new(),
                    text: clip(Some(said), 300),
                    source: clip(Some(src_name), 80),
                    n: 1,
                },
            ));
        }
    }
    let mut out: Vec<ProblemComment> = by
        .into_iter()
        .map(|(_, mut b)| {
            if b.n > 1 {
                let n = b.n.to_string();
                b.text = sayv(t, "permit.problem.elements", &[("text", &b.text), ("n", &n)]);
            }
            b
        })
        .collect();
    out.sort_by(|a, b| b.n.cmp(&a.n));
    out
}

/// Project information for the cover.
#[derive(Debug, Clone, Default)]
pub struct ProjectInfo {
    pub name: Option<String>,
    pub address: Option<String>,
    pub applicant: Option<String>,
    pub date: Option<String>,
}

/// The regulation report's summary counts.
#[derive(Debug, Clone, Default)]
pub struct ReportSum {
    pub meets: J,
    pub fails: J,
    pub none: J,
}

/// The regulation report data the cover reads.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub sum: Option<ReportSum>,
}

/// A sheet line on the cover (`included` ticked).
#[derive(Debug, Clone, Default)]
pub struct SheetInfo {
    pub included: bool,
    pub name: String,
    pub note: Option<String>,
}

/// A form line on the cover (`done` ticked).
#[derive(Debug, Clone, Default)]
pub struct FormInfo {
    pub done: bool,
    pub name: String,
    pub note: Option<String>,
}

/// A file line of "What is in this package".
#[derive(Debug, Clone, Default)]
pub struct FileNote {
    pub name: String,
    pub note: Option<String>,
}

/// The permit package cover inputs.
#[derive(Debug, Clone, Default)]
pub struct PermitInput {
    pub project: ProjectInfo,
    pub comments: Vec<ReviewComment>,
    pub problems: Vec<ProblemComment>,
    pub report: Option<Report>,
    pub sheets: Vec<SheetInfo>,
    pub forms: Vec<FormInfo>,
    pub files: Vec<FileNote>,
    pub checklist: String,
}

/// `permitMarkdown(spec, t?)`: the cover + checklist + comments.
pub fn permit_markdown(spec: &PermitInput, t: Option<Say<'_>>) -> String {
    let mut l: Vec<String> = Vec::new();
    let name = esc(spec.project.name.as_deref());
    l.push(format!("# {}", if name.is_empty() { say0(t, "permit.md.title_default") } else { name }));
    l.push(String::new());
    let mut people: Vec<String> = Vec::new();
    if let Some(a) = spec.project.address.as_deref().filter(|s| !s.is_empty()) {
        people.push(sayv(t, "permit.md.address", &[("value", &esc(Some(a)))]));
    }
    if let Some(a) = spec.project.applicant.as_deref().filter(|s| !s.is_empty()) {
        people.push(sayv(t, "permit.md.applicant", &[("value", &esc(Some(a)))]));
    }
    if let Some(a) = spec.project.date.as_deref().filter(|s| !s.is_empty()) {
        people.push(sayv(t, "permit.md.date", &[("value", &esc(Some(a)))]));
    }
    l.push(people.join("  \n"));
    l.push(String::new());
    l.push(say0(t, "permit.md.heading_contents"));
    l.push(String::new());
    for f in &spec.files {
        let mut line = format!("- {}", esc(Some(f.name.as_str())));
        if let Some(note) = f.note.as_deref().filter(|s| !s.is_empty()) {
            line.push_str(&format!(" — {}", esc(Some(note))));
        }
        l.push(line);
    }
    l.push(String::new());
    if let Some(rep) = &spec.report {
        if let Some(sum) = &rep.sum {
            l.push(say0(t, "permit.md.heading_regulation"));
            l.push(String::new());
            let met = js_string(&sum.meets);
            let failed = js_string(&sum.fails);
            let none = js_string(&sum.none);
            l.push(sayv(t, "permit.md.rules_summary", &[("met", &met), ("failed", &failed), ("none", &none)]));
            l.push(String::new());
        }
    }
    let mut n_fail = 0usize;
    let mut n_border = 0usize;
    let mut n_unchecked = 0usize;
    for c in &spec.comments {
        match c.kind {
            "fail" => n_fail += 1,
            "borderline" => n_border += 1,
            "unchecked" => n_unchecked += 1,
            _ => {}
        }
    }
    l.push(say0(t, "permit.md.heading_comments"));
    l.push(String::new());
    let sf = n_fail.to_string();
    let sb = n_border.to_string();
    let su = n_unchecked.to_string();
    l.push(sayv(t, "permit.md.written_from_checks", &[("fail", &sf), ("borderline", &sb), ("unchecked", &su)]));
    l.push(String::new());
    if spec.comments.is_empty() {
        l.push(say0(t, "permit.md.none_found"));
        l.push(String::new());
    } else {
        l.push(say0(t, "permit.md.table_head"));
        l.push("|---|---|---|---|".to_string());
        for c in &spec.comments {
            l.push(format!(
                "| {} |",
                [Some(c.kind), Some(c.place.as_str()), Some(c.text.as_str()), Some(c.fix.as_str())].map(esc).join(" | ")
            ));
        }
        l.push(String::new());
    }
    if !spec.problems.is_empty() {
        l.push(say0(t, "permit.md.heading_problems"));
        l.push(String::new());
        for p in &spec.problems {
            let mut line = format!("- {}", esc(Some(p.text.as_str())));
            if !p.source.is_empty() {
                line.push_str(&format!(" ({})", esc(Some(p.source.as_str()))));
            }
            l.push(line);
        }
        l.push(String::new());
    }
    if !spec.checklist.is_empty() {
        l.push(spec.checklist.trim().to_string());
        l.push(String::new());
    }
    l.push(say0(t, "permit.md.heading_sheets"));
    l.push(String::new());
    if spec.sheets.is_empty() {
        l.push(say0(t, "permit.md.none_listed"));
    } else {
        for s in &spec.sheets {
            let mut line = format!("- [{}] {}", if s.included { "x" } else { " " }, esc(Some(s.name.as_str())));
            if let Some(note) = s.note.as_deref().filter(|x| !x.is_empty()) {
                line.push_str(&format!(" — {}", esc(Some(note))));
            }
            l.push(line);
        }
    }
    l.push(String::new());
    l.push(say0(t, "permit.md.heading_forms"));
    l.push(String::new());
    if spec.forms.is_empty() {
        l.push(say0(t, "permit.md.none_listed"));
    } else {
        for s in &spec.forms {
            let mut line = format!("- [{}] {}", if s.done { "x" } else { " " }, esc(Some(s.name.as_str())));
            if let Some(note) = s.note.as_deref().filter(|x| !x.is_empty()) {
                line.push_str(&format!(" — {}", esc(Some(note))));
            }
            l.push(line);
        }
    }
    l.push(String::new());
    l.push("---".to_string());
    l.push(String::new());
    l.push(say0(t, "permit.md.disclaimer"));
    l.join("\n")
}

/// `csvCell(v)`: a CSV cell with the formula guard and quoting.
pub fn csv_cell(s: &str) -> String {
    let mut v = s.to_string();
    if let Some(c) = v.chars().next() {
        if matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r') {
            v = format!("'{v}");
        }
    }
    if v.contains('"') || v.contains(',') || v.contains('\r') || v.contains('\n') { format!("\"{}\"", v.replace('"', "\"\"")) } else { v }
}

fn csv_cell_opt(s: Option<&str>) -> String {
    csv_cell(s.unwrap_or(""))
}

/// `commentsCsv(comments)`: header and rows, formula cells neutralised, CRLF line ends.
pub fn comments_csv(comments: &[ReviewComment], t: Option<Say<'_>>) -> String {
    let head: Vec<String> = [
        "permit.csv.kind",
        "permit.csv.where",
        "permit.csv.rule",
        "permit.csv.clause",
        "permit.csv.required",
        "permit.csv.found",
        "permit.csv.source",
        "permit.csv.comment",
        "permit.csv.what_to_do",
    ]
    .iter()
    .map(|k| csv_cell(&say0(t, k)))
    .collect();
    let mut rows: Vec<Vec<String>> = vec![head];
    for c in comments {
        let row = [
            Some(c.kind),
            Some(c.place.as_str()),
            Some(c.rule.as_str()),
            Some(c.clause.as_str()),
            Some(c.required.as_str()),
            Some(c.found.as_str()),
            Some(c.source.as_str()),
            Some(c.text.as_str()),
            Some(c.fix.as_str()),
        ];
        rows.push(row.iter().map(|v| csv_cell_opt(*v)).collect());
    }
    let mut out = String::new();
    for r in rows {
        out.push_str(&r.join(","));
        out.push_str("\r\n");
    }
    out
}

/// The fixed names of the package files.
pub const NAME_COVER: &str = "00-cover.md";
pub const NAME_COMMENTS: &str = "01-review-comments.csv";
pub const NAME_REPORT: &str = "02-regulation-report.pdf";
pub const NAME_IFC: &str = "03-model.ifc";
pub const NAME_DOCUMENTS: &str = "04-supporting-documents.csv";

/// A file's data: text (UTF-8) or bytes.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryData {
    Text(String),
    Bytes(Vec<u8>),
}

impl EntryData {
    fn bytes(&self) -> Vec<u8> {
        match self {
            EntryData::Text(s) => s.as_bytes().to_vec(),
            EntryData::Bytes(b) => b.clone(),
        }
    }
}

/// One entry given to the packager.
#[derive(Debug, Clone, Default)]
pub struct PackageInput {
    pub name: Option<String>,
    pub data: Option<EntryData>,
}

/// One packaged file: a relative forward-slash path and its bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageEntry {
    pub name: String,
    pub data: Vec<u8>,
}

fn clean_package_name(raw: Option<&str>) -> String {
    let s = raw.unwrap_or("");
    let s: String = s.chars().filter(|c| !(*c <= '\u{1f}' || *c == '\u{7f}')).collect();
    let s = s.replace('\\', "/");
    let parts: Vec<&str> = s.split('/').map(str::trim).filter(|p| !p.is_empty() && *p != "." && *p != "..").collect();
    slice16(&parts.join("/"), 200)
}

/// `packageEntries(list)`: the one packager (0.10 BK.49). Text becomes UTF-8; an entry with no name or no data is left
/// out; a name is a relative path with forward slashes (no `..`, no leading slash, no control characters); a name used
/// twice keeps both files (`name (2).ext`).
pub fn package_entries(list: &[PackageInput]) -> Vec<PackageEntry> {
    let mut out: Vec<PackageEntry> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for e in list {
        let Some(data) = &e.data else { continue };
        let mut name = clean_package_name(e.name.as_deref());
        if name.is_empty() {
            continue;
        }
        let lower = name.to_lowercase();
        let n = seen.get(&lower).copied().unwrap_or(0) + 1;
        seen.insert(lower, n);
        if n > 1 {
            let idx = name.rfind('.');
            let ext_ok = idx.map_or(false, |i| {
                let tail = name.get(i + 1..).unwrap_or("");
                !tail.is_empty() && !tail.contains('.') && !tail.contains('/')
            });
            if ext_ok {
                if let Some(i) = name.rfind('.') {
                    let (head, tail) = name.split_at(i);
                    name = format!("{head} ({n}){tail}");
                }
            } else {
                name = format!("{name} ({n})");
            }
        }
        out.push(PackageEntry { name, data: data.bytes() });
    }
    out
}

/// An extra file for `package_files`.
#[derive(Debug, Clone, Default)]
pub struct ExtraEntry {
    pub name: Option<String>,
    pub data: Option<EntryData>,
}

/// `packageFiles({ cover, comments, ifc, reportPdf, extra })`: the permit package's own list through the packager.
pub fn package_files(
    cover: &str,
    comments: &str,
    ifc: Option<&[u8]>,
    report_pdf: Option<&[u8]>,
    extra: &[ExtraEntry],
) -> Vec<PackageEntry> {
    let mut list: Vec<PackageInput> = vec![
        PackageInput { name: Some(NAME_COVER.into()), data: Some(EntryData::Text(cover.to_string())) },
        PackageInput { name: Some(NAME_COMMENTS.into()), data: Some(EntryData::Text(comments.to_string())) },
    ];
    if let Some(r) = report_pdf {
        list.push(PackageInput { name: Some(NAME_REPORT.into()), data: Some(EntryData::Bytes(r.to_vec())) });
    }
    if let Some(i) = ifc {
        list.push(PackageInput { name: Some(NAME_IFC.into()), data: Some(EntryData::Bytes(i.to_vec())) });
    }
    for e in extra {
        let Some(name) = e.name.as_deref().filter(|s| !s.is_empty()) else { continue };
        let Some(data) = &e.data else { continue };
        let truthy = match data {
            EntryData::Text(s) => !s.is_empty(),
            EntryData::Bytes(_) => true,
        };
        if !truthy {
            continue;
        }
        let clean: String =
            name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ' ' | '-') { c } else { '_' }).collect();
        list.push(PackageInput { name: Some(slice16(&clean, 80)), data: Some(data.clone()) });
    }
    package_entries(&list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(place: &str, label: &str, clause: &str, required: &str, found: &str, source: &str, result: &str, raw: Option<Raw>) -> ReviewRow {
        ReviewRow {
            place: Some(place.into()),
            label: Some(label.into()),
            clause: Some(clause.into()),
            required: Some(required.into()),
            found: Some(found.into()),
            source: Some(source.into()),
            result: Some(result.into()),
            raw,
        }
    }

    fn sample_rows() -> Vec<ReviewRow> {
        vec![
            row(
                "Kitchen",
                "Egress width",
                "R311.6",
                "36 in",
                "35 in",
                "IBC 2021",
                "Meets",
                Some(Raw { ok: Some(true), found: Some(35.0), op: Some(">=".into()), req: Some(36.0) }),
            ),
            row(
                "Stair A",
                "Riser height",
                "R311.7",
                "7.75 in",
                "8 in",
                "IBC 2021",
                "Fails",
                Some(Raw { ok: Some(false), found: Some(8.0), op: Some("<=".into()), req: Some(7.75) }),
            ),
            row("Bath", "Ventilation", "R303.3", "3 sf", "", "IBC", "?", None),
            row("Hall", "Width", "R311.6", "36 in", "40 in", "IBC", "meets", None),
            row(
                "Closet",
                "Head height",
                "",
                "80 in",
                "79 in",
                "IBC",
                "pass",
                Some(Raw { ok: Some(true), found: Some(79.0), op: Some("between".into()), req: Some(80.0) }),
            ),
        ]
    }

    #[test]
    fn permit_review_and_problem_comments() {
        // Node oracle values from app/permit-package.js (2026-12-20).
        let rc = review_comments(&sample_rows(), 0.05, None);
        assert_eq!(rc.len(), 2);
        assert_eq!(rc[0].kind, "fail");
        assert_eq!(rc[0].text, "Riser height (Stair A): required 7.75 in, the drawing has 8 in [R311.7].");
        assert_eq!(rc[0].fix, "Reduce it to the limit or below, or show the authority why a relaxation applies.");
        assert_eq!(
            rc[1].to_json(),
            serde_json::json!({"kind":"unchecked","where":"Bath","rule":"Ventilation","clause":"R303.3","required":"3 sf","found":"","source":"IBC","text":"Ventilation (Bath): this could not be checked from the model [R303.3]. A reviewer will ask for it.","fix":"Add the missing information to the model or the drawing set (a note, a schedule or a detail)."})
        );
        // borderline: meets <= within 5 % of the limit.
        let b = review_comments(
            &[row(
                "Deck",
                "Guard height",
                "R312",
                "36 in",
                "35 in",
                "IBC",
                "pass",
                Some(Raw { ok: Some(true), found: Some(35.0), op: Some("<=".into()), req: Some(36.0) }),
            )],
            0.05,
            None,
        );
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].kind, "borderline");
        assert_eq!(
            b[0].text,
            "Guard height (Deck): meets the rule by 2.8% of the limit (35 in against 36 in) [R312]. A reviewer measuring on the sheet may call it a miss."
        );
        assert_eq!(b[0].fix, "Dimension it on the sheet, or leave more margin.");
        // a missing clause and place fold away; the caller's translation is used when it answers.
        let say = |k: &str, f: &BTreeMap<String, String>| Some(format!("{k}:{}", f.get("head").cloned().unwrap_or_default()));
        let t = review_comments(&[row("", "Rule X", "", "10", "5", "S", "fails", None)], 0.05, Some(&say));
        assert_eq!(t[0].text, "permit.comment.fail:Rule X");
        assert_eq!(t[0].fix, "permit.fix.change_drawing:");

        let probs = vec![
            ProblemInput {
                severity: Some("error".into()),
                source_kind: Some("ids".into()),
                code: Some("E1".into()),
                text: Some("Door too narrow".into()),
                source_name: Some("IDS".into()),
                ..Default::default()
            },
            ProblemInput {
                severity: Some("error".into()),
                source_kind: Some("ids".into()),
                code: Some("E1".into()),
                text: Some("Door too narrow".into()),
                source_name: Some("IDS".into()),
                ..Default::default()
            },
            ProblemInput {
                severity: Some("warning".into()),
                source_kind: Some("regulation".into()),
                text: Some("ignored".into()),
                ..Default::default()
            },
            ProblemInput {
                severity: Some("note".into()),
                source_kind: Some("ids".into()),
                text: Some("note ignored".into()),
                ..Default::default()
            },
            ProblemInput {
                severity: Some("warning".into()),
                kind: Some("clash".into()),
                message: Some("Wall clashes with duct".into()),
                source_kind: Some("clash".into()),
                ..Default::default()
            },
        ];
        let pc = problem_comments(&probs, &["regulation"], None);
        assert_eq!(pc.len(), 2);
        assert_eq!(
            pc[0].to_json(),
            serde_json::json!({"kind":"problem","where":"","text":"Door too narrow (2 elements)","source":"IDS","n":2})
        );
        assert_eq!(
            pc[1].to_json(),
            serde_json::json!({"kind":"problem","where":"","text":"Wall clashes with duct","source":"clash","n":1})
        );
    }

    #[test]
    fn permit_markdown_csv_and_packages() {
        // Node oracle values from app/permit-package.js (2026-12-20).
        let rc = review_comments(&sample_rows(), 0.05, None);
        let probs = vec![
            ProblemInput {
                severity: Some("error".into()),
                source_kind: Some("ids".into()),
                code: Some("E1".into()),
                text: Some("Door too narrow".into()),
                source_name: Some("IDS".into()),
                ..Default::default()
            },
            ProblemInput {
                severity: Some("error".into()),
                source_kind: Some("ids".into()),
                code: Some("E1".into()),
                text: Some("Door too narrow".into()),
                source_name: Some("IDS".into()),
                ..Default::default()
            },
            ProblemInput {
                severity: Some("warning".into()),
                kind: Some("clash".into()),
                message: Some("Wall clashes with duct".into()),
                source_kind: Some("clash".into()),
                ..Default::default()
            },
        ];
        let pc = problem_comments(&probs, &["regulation"], None);
        let input = PermitInput {
            project: ProjectInfo {
                name: Some("House|One".into()),
                address: Some("1 Main St".into()),
                applicant: Some("A. Person".into()),
                date: Some("2026-12-20".into()),
            },
            comments: rc.clone(),
            problems: pc,
            report: Some(Report { sum: Some(ReportSum { meets: J::from(3), fails: J::from(1), none: J::from(2) }) }),
            sheets: vec![
                SheetInfo { included: true, name: "A-101".into(), note: Some("plan".into()) },
                SheetInfo { included: false, name: "A-102".into(), note: None },
            ],
            forms: vec![FormInfo { done: true, name: "Application".into(), note: None }],
            files: vec![
                FileNote { name: "03-model.ifc".into(), note: Some("the model".into()) },
                FileNote { name: "00-cover.md".into(), note: None },
            ],
            checklist: "## Supporting documents\n- [x] Survey".into(),
        };
        // the key-only callback (as the JS default t) gives the key fills; None gives the English words.
        let md = permit_markdown(&input, None);
        assert!(md.starts_with(
            "# House/One\n\nAddress: 1 Main St  \nApplicant: A. Person  \nDate: 2026-12-20\n\n## What is in this package\n\n"
        ));
        assert!(md.contains(
            "- 03-model.ifc — the model\n- 00-cover.md\n\n## Regulation check\n\nRules met: 3. Rules failed: 1. Rules not checked: 2.\n"
        ));
        assert!(md.contains("Written from the checks above: 1 the drawing fails, 0 it meets by a hair, 1 it could not be checked.\n"));
        assert!(md.contains("| fail | Stair A | Riser height (Stair A): required 7.75 in, the drawing has 8 in [R311.7]. | Reduce it to the limit or below, or show the authority why a relaxation applies. |\n"));
        assert!(md.contains("## Other problems in the model\n\n- Door too narrow (2 elements) (IDS)\n- Wall clashes with duct (clash)\n"));
        assert!(md.contains(
            "## Supporting documents\n- [x] Survey\n\n## Sheets\n\n- [x] A-101 — plan\n- [ ] A-102\n\n## Forms\n\n- [x] Application\n"
        ));
        assert!(md.ends_with("---\n\nThis package is a guide made from the model. The registered professional and the local authority decide what is required and what is accepted. No representation is made that any requirement is met."));
        // the translated callback answers for the two comment messages.
        let say = |k: &str, _f: &BTreeMap<String, String>| if k.starts_with("permit.comment.") { Some(k.to_string()) } else { None };
        let md2 = permit_markdown(&input, Some(&say));
        assert_eq!(md2, md);

        let cs = comments_csv(&rc, None);
        assert_eq!(
            cs,
            "kind,where,rule,clause,required,found,source,comment,what to do\r\nfail,Stair A,Riser height,R311.7,7.75 in,8 in,IBC 2021,\"Riser height (Stair A): required 7.75 in, the drawing has 8 in [R311.7].\",\"Reduce it to the limit or below, or show the authority why a relaxation applies.\"\r\nunchecked,Bath,Ventilation,R303.3,3 sf,,IBC,Ventilation (Bath): this could not be checked from the model [R303.3]. A reviewer will ask for it.,\"Add the missing information to the model or the drawing set (a note, a schedule or a detail).\"\r\n"
        );
        // formula guard and quoting.
        assert_eq!(csv_cell("=1+1"), "'=1+1");
        assert_eq!(csv_cell("a\"b,c"), "\"a\"\"b,c\"");

        let pe = package_entries(&[
            PackageInput { name: Some("/a/../b\\c.pdf".into()), data: Some(EntryData::Text("hi".into())) },
            PackageInput { name: Some("b/c.pdf".into()), data: Some(EntryData::Bytes(vec![1, 2])) },
            PackageInput { name: Some("no data".into()), data: None },
            PackageInput { name: Some("  ...  ".into()), data: Some(EntryData::Text("x".into())) },
            PackageInput { name: Some(".hidden".into()), data: Some(EntryData::Text(String::new())) },
        ]);
        let names: Vec<&str> = pe.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["a/b/c.pdf", "b/c.pdf", "...", ".hidden"]);
        assert_eq!(pe[0].data, b"hi");
        assert_eq!(pe[1].data, vec![1u8, 2]);
        assert!(pe[3].data.is_empty());
        // duplicate names keep both files.
        let dup = package_entries(&[
            PackageInput { name: Some("x.txt".into()), data: Some(EntryData::Text("a".into())) },
            PackageInput { name: Some("X.TXT".into()), data: Some(EntryData::Text("b".into())) },
            PackageInput { name: Some("name".into()), data: Some(EntryData::Text("c".into())) },
            PackageInput { name: Some("name".into()), data: Some(EntryData::Text("d".into())) },
        ]);
        assert_eq!(dup.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), vec!["x.txt", "X (2).TXT", "name", "name (2)"]);

        let pf = package_files(
            "# C",
            "kind",
            Some(&[3u8]),
            Some(&[4u8]),
            &[
                ExtraEntry { name: Some("my file!.txt".into()), data: Some(EntryData::Bytes(vec![5])) },
                ExtraEntry { name: Some(String::new()), data: Some(EntryData::Text("x".into())) },
                ExtraEntry { name: Some("ok.txt".into()), data: None },
            ],
        );
        let pfn: Vec<&str> = pf.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(pfn, vec!["00-cover.md", "01-review-comments.csv", "02-regulation-report.pdf", "03-model.ifc", "my file_.txt"]);
        assert_eq!(pf[0].data, b"# C");
        assert_eq!(pf[2].data, vec![4u8]);
        assert_eq!(pf[3].data, vec![3u8]);
        assert_eq!(pf[4].data, vec![5u8]);
        assert_eq!(
            (NAME_COVER, NAME_COMMENTS, NAME_REPORT, NAME_IFC, NAME_DOCUMENTS),
            ("00-cover.md", "01-review-comments.csv", "02-regulation-report.pdf", "03-model.ifc", "04-supporting-documents.csv")
        );
    }
}

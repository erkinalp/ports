//! appraisal.js (0.14 MW.132) — a development appraisal from the person's own figures (the JavaScript 0.14.0
//! `app/appraisal.js`). No DOM, no model writes: areas in m², money in the person's own text, no rate shipped.
//!
//!   build = build_per_m2 × gross · value = sale × net, or rent × net ÷ (yield_pct/100)
//!   fees/other/contingency = percentage of the priced uses' build · finance = (land + half of (build + fees + other +
//!   contingency)) × finance_pct/100 × months/12 · cost = land + build + fees + other + contingency + finance
//!   profit = value − cost · break-even land = (value − C (1 + r/2)) / (1 + r)
//! A use with no build rate or no value (no sale and no rent with yield > 0) is MISSING and left out of every total.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

pub const RATE_FIELDS: [&str; 4] = ["build_per_m2", "sale_per_m2", "rent_per_m2_year", "yield_pct"];
pub const DEAL_FIELDS: [&str; 6] = ["land", "fees_pct", "other_pct", "contingency_pct", "finance_pct", "months"];
pub const CSV_HEAD: [&str; 5] = ["use", "build_per_m2", "sale_per_m2", "rent_per_m2_year", "yield_pct"];
pub const RESULT_LINES: [&str; 11] =
    ["build", "fees", "other", "contingency", "land", "finance", "cost", "value", "profit", "profit_on_cost_pct", "breakeven_land"];
const LIMIT_USES: usize = 200;
const LIMIT_NAME: usize = 60;
const LIMIT_FIGURE: f64 = 1e15;

/// `cleanUse(s)`: control characters as spaces, whitespace collapsed, trimmed, at most 60 characters.
pub fn clean_use(s: &str) -> String {
    let c: String = s.chars().map(|c| if ('\u{0000}'..='\u{001f}').contains(&c) || c == '\u{007f}' { ' ' } else { c }).collect();
    let mut out = String::new();
    let mut ws = false;
    for ch in c.chars() {
        if ch.is_whitespace() {
            if !ws {
                out.push(' ');
                ws = true;
            }
        } else {
            ws = false;
            out.push(ch);
        }
    }
    out.trim().chars().take(LIMIT_NAME).collect()
}

pub fn use_key(s: &str) -> String {
    clean_use(s).to_lowercase()
}

fn figure(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite() && *x >= 0.0 && *x <= LIMIT_FIGURE)
}

/// What a person typed: a number, empty (null), or not a figure (undefined).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParsedFigure {
    Num(f64),
    Empty,
    Bad,
}

/// `parseFigure(text)`: "500000", "500 000", "500,000", "2,5" (decimal comma), "" (nothing).
pub fn parse_figure(text: &str) -> ParsedFigure {
    let s: String = text.chars().filter(|c| !(c.is_whitespace() || matches!(c, '\u{00a0}' | '\u{202f}' | '\''))).collect();
    if s.is_empty() {
        return ParsedFigure::Empty;
    }
    let s = if regex::Regex::new(r"^\d{1,3}(,\d{3})+(\.\d*)?$").is_ok_and(|rx| rx.is_match(&s)) {
        s.replace(',', "")
    } else if regex::Regex::new(r"^\d*,\d*$").is_ok_and(|rx| rx.is_match(&s)) {
        s.replacen(',', ".", 1)
    } else {
        s
    };
    if !regex::Regex::new(r"^(\d+(\.\d*)?|\.\d+)$").is_ok_and(|rx| rx.is_match(&s)) {
        return ParsedFigure::Bad;
    }
    let n = crate::js::str_num(&s);
    if n <= LIMIT_FIGURE { ParsedFigure::Num(n) } else { ParsedFigure::Bad }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Area {
    pub use_name: String,
    pub gross_m2: f64,
    pub net_m2: f64,
    pub derived: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rate {
    pub build_per_m2: Option<f64>,
    pub sale_per_m2: Option<f64>,
    pub rent_per_m2_year: Option<f64>,
    pub yield_pct: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deal {
    pub land: Option<f64>,
    pub fees_pct: Option<f64>,
    pub other_pct: Option<f64>,
    pub contingency_pct: Option<f64>,
    pub finance_pct: Option<f64>,
    pub months: Option<f64>,
}

/// Rates by use name in insertion order (the JS object order).
pub type Rates = Vec<(String, Rate)>;

pub fn rate_for<'a>(rates: &'a Rates, use_name: &str) -> Option<&'a Rate> {
    let k = use_key(use_name);
    rates.iter().find(|(name, _)| use_key(name) == k).map(|(_, r)| r)
}

/// `mergeAreas(areas)`: areas of one use added; zero-area and unnamed rows kept.
pub fn merge_areas(areas: &[Area]) -> Vec<Area> {
    let mut out: Vec<(String, Area)> = Vec::new();
    for a in areas {
        let use_name = clean_use(&a.use_name);
        let k = use_key(&use_name);
        let g = if a.gross_m2 > 0.0 { a.gross_m2 } else { 0.0 };
        let n = if a.net_m2 > 0.0 { a.net_m2 } else { 0.0 };
        if let Some((_, e)) = out.iter_mut().find(|(key, _)| *key == k) {
            e.gross_m2 += g;
            e.net_m2 += n;
            e.derived = e.derived || a.derived;
        } else {
            out.push((k, Area { use_name, gross_m2: g, net_m2: n, derived: a.derived }));
        }
    }
    out.into_iter().map(|(_, a)| a).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppraisalLine {
    pub use_name: String,
    pub gross_m2: f64,
    pub net_m2: f64,
    pub derived: bool,
    pub efficiency: Option<f64>,
    pub basis: Option<&'static str>,
    pub priced: bool,
    pub build: Option<f64>,
    pub value: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Appraisal {
    pub lines: Vec<AppraisalLine>,
    pub missing: Vec<String>,
    pub lacks: BTreeMap<String, Vec<&'static str>>,
    pub not_typed: Vec<&'static str>,
    pub build: Option<f64>,
    pub fees: Option<f64>,
    pub other: Option<f64>,
    pub contingency: Option<f64>,
    pub finance: Option<f64>,
    pub land: Option<f64>,
    pub cost: Option<f64>,
    pub value: Option<f64>,
    pub profit: Option<f64>,
    pub profit_on_cost_pct: Option<f64>,
    pub breakeven_land: Option<f64>,
    pub gross_m2: f64,
    pub net_m2: f64,
}

/// `appraise({ areas, rates, ...deal })`
pub fn appraise(areas: &[Area], rates: &Rates, deal: &Deal) -> Appraisal {
    let mut lines: Vec<AppraisalLine> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut lacks: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
    for a in &merge_areas(areas) {
        let r = rate_for(rates, &a.use_name).cloned().unwrap_or_default();
        let build = figure(r.build_per_m2);
        let sale = figure(r.sale_per_m2);
        let rent = figure(r.rent_per_m2_year);
        let y = figure(r.yield_pct);
        let mut need: Vec<&'static str> = Vec::new();
        if build.is_none() {
            need.push("build");
        }
        if sale.is_none() && rent.is_none() {
            need.push("value");
        } else if sale.is_none() && !y.is_some_and(|y| y > 0.0) {
            need.push("yield");
        }
        let basis = if sale.is_some() {
            Some("sale")
        } else if rent.is_some() && y.is_some_and(|y| y > 0.0) {
            Some("rent")
        } else {
            None
        };
        let value = match basis {
            Some("sale") => sale.map(|s| s * a.net_m2),
            Some("rent") => Some(rent.unwrap_or(0.0) * a.net_m2 / (y.unwrap_or(0.0) / 100.0)),
            _ => None,
        };
        let efficiency = if a.gross_m2 > 0.0 { Some(a.net_m2 / a.gross_m2) } else { None };
        let priced = need.is_empty();
        let line = AppraisalLine {
            use_name: a.use_name.clone(),
            gross_m2: a.gross_m2,
            net_m2: a.net_m2,
            derived: a.derived,
            efficiency,
            basis,
            priced,
            build: if priced { build.map(|b| b * a.gross_m2) } else { None },
            value: if priced { value } else { None },
        };
        if !need.is_empty() {
            missing.push(a.use_name.clone());
            lacks.insert(a.use_name.clone(), need);
        }
        lines.push(line);
    }
    let priced: Vec<&AppraisalLine> = lines.iter().filter(|l| l.priced).collect();
    let any = !priced.is_empty();
    let sum = |k: fn(&AppraisalLine) -> Option<f64>| -> f64 { priced.iter().filter_map(|l| k(l)).sum() };
    let not_typed: Vec<&'static str> = [
        ("fees_pct", figure(deal.fees_pct)),
        ("other_pct", figure(deal.other_pct)),
        ("contingency_pct", figure(deal.contingency_pct)),
        ("finance_pct", figure(deal.finance_pct)),
        ("months", figure(deal.months)),
    ]
    .iter()
    .filter(|(_, v)| v.is_none())
    .map(|(k, _)| *k)
    .collect();
    let l = figure(deal.land);
    let build_total = if any { Some(mean_sum_build(&priced)) } else { None };
    let value_total = if any { Some(sum(|l| l.value)) } else { None };
    let share = |p: Option<f64>| if any { Some(build_total.unwrap_or(0.0) * p.unwrap_or(0.0) / 100.0) } else { None };
    let fees = share(figure(deal.fees_pct));
    let other = share(figure(deal.other_pct));
    let contingency = share(figure(deal.contingency_pct));
    let c =
        if any { Some(build_total.unwrap_or(0.0) + fees.unwrap_or(0.0) + other.unwrap_or(0.0) + contingency.unwrap_or(0.0)) } else { None };
    let rate = (figure(deal.finance_pct).unwrap_or(0.0) / 100.0) * (figure(deal.months).unwrap_or(0.0) / 12.0);
    let full = any && l.is_some();
    let finance = if full { Some((l.unwrap_or(0.0) + c.unwrap_or(0.0) / 2.0) * rate) } else { None };
    let cost = if full { Some(l.unwrap_or(0.0) + c.unwrap_or(0.0) + finance.unwrap_or(0.0)) } else { None };
    let profit = if full { Some(value_total.unwrap_or(0.0) - cost.unwrap_or(0.0)) } else { None };
    let breakeven_land = if any { Some((value_total.unwrap_or(0.0) - c.unwrap_or(0.0) * (1.0 + rate / 2.0)) / (1.0 + rate)) } else { None };
    let profit_on_cost_pct =
        if full && cost.unwrap_or(0.0) > 0.0 { Some((profit.unwrap_or(0.0) / cost.unwrap_or(0.0)) * 100.0) } else { None };
    Appraisal {
        lines: lines.clone(),
        missing,
        lacks,
        not_typed,
        build: build_total,
        fees,
        other,
        contingency,
        finance,
        land: l,
        cost,
        value: value_total,
        profit,
        profit_on_cost_pct,
        breakeven_land,
        gross_m2: lines.iter().map(|l| l.gross_m2).sum(),
        net_m2: lines.iter().map(|l| l.net_m2).sum(),
    }
}

fn mean_sum_build(priced: &[&AppraisalLine]) -> f64 {
    priced.iter().filter_map(|l| l.build).sum()
}

fn share_of(pct: Option<f64>) -> Option<f64> {
    pct.filter(|p| *p > 0.0 && *p <= 100.0).map(|p| p / 100.0)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OptionInput {
    pub gross_m2: f64,
    pub use_name: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProgRoom {
    pub name: String,
    pub count: Option<f64>,
    pub area_m2: f64,
}

fn room_count(r: &ProgRoom) -> f64 {
    r.count.unwrap_or(1.0)
}

/// `optionAreas(option, { share_pct, split, rooms, uses, fallback })`
pub fn option_areas(
    option: &OptionInput,
    share_pct: Option<f64>,
    split: bool,
    rooms: &[ProgRoom],
    uses: &BTreeMap<String, String>,
    fallback: &str,
) -> Vec<Area> {
    let gross = if option.gross_m2 > 0.0 { option.gross_m2 } else { 0.0 };
    let k = share_of(share_pct).unwrap_or(0.0);
    let own_clean = clean_use(&option.use_name);
    let own = if own_clean.is_empty() { fallback.to_string() } else { own_clean };
    let total: f64 = if split { rooms.iter().filter(|r| r.area_m2 > 0.0).map(|r| r.area_m2 * room_count(r)).sum() } else { 0.0 };
    if !(total > 0.0) {
        return vec![Area { use_name: own, gross_m2: gross, net_m2: gross * k, derived: false }];
    }
    let given: Vec<(String, String)> = uses.iter().map(|(n, u)| (use_key(n), clean_use(u))).collect();
    let parts: Vec<Area> = rooms
        .iter()
        .filter(|r| r.area_m2 > 0.0)
        .map(|r| {
            let g = (gross * r.area_m2 * room_count(r)) / total;
            let use_name = given.iter().find(|(k, _)| *k == use_key(&r.name)).map(|(_, u)| u.clone()).unwrap_or_else(|| own.clone());
            Area { use_name, gross_m2: g, net_m2: g * k, derived: false }
        })
        .collect();
    merge_areas(&parts)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawnArea {
    pub scheme: String,
    pub type_: String,
    pub name: String,
    /// mm²
    pub area: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawnRoom {
    pub name: String,
    /// mm²
    pub area: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelAreas {
    /// "areas", "rooms" or "none"
    pub from: &'static str,
    pub rows: Vec<Area>,
}

/// `modelAreas({ areas, rooms }, { share_pct, fallback })`
pub fn model_areas(areas: &[DrawnArea], rooms: &[DrawnRoom], share_pct: Option<f64>, fallback: &str) -> ModelAreas {
    let k = share_of(share_pct);
    let drawn: Vec<&DrawnArea> = areas.iter().filter(|a| a.area > 0.0).collect();
    if !drawn.is_empty() {
        let mut m: Vec<(String, String, f64, f64)> = Vec::new();
        for a in drawn {
            let use_name = {
                let t = clean_use(&a.type_);
                if !t.is_empty() {
                    t
                } else {
                    let n = clean_use(&a.name);
                    if !n.is_empty() { n } else { fallback.to_string() }
                }
            };
            let key = use_key(&use_name);
            if let Some(e) = m.iter_mut().find(|(k2, _, _, _)| *k2 == key) {
                if a.scheme == "rentable" {
                    e.3 += a.area / 1e6;
                } else {
                    e.2 += a.area / 1e6;
                }
            } else {
                let (g, n) = if a.scheme == "rentable" { (0.0, a.area / 1e6) } else { (a.area / 1e6, 0.0) };
                m.push((key, use_name, g, n));
            }
        }
        let rows = m
            .iter()
            .map(|(_, use_name, g, n)| {
                let gross = if *g > 0.0 { *g } else { k.map_or(0.0, |k| n / k) };
                let net = if *n > 0.0 { *n } else { k.map_or(0.0, |k| g * k) };
                Area { use_name: use_name.clone(), gross_m2: gross, net_m2: net, derived: !(*g > 0.0 && *n > 0.0) }
            })
            .collect();
        return ModelAreas { from: "areas", rows };
    }
    let list: Vec<Area> = rooms
        .iter()
        .filter(|r| r.area > 0.0)
        .map(|r| {
            let n = clean_use(&r.name);
            let use_name = if n.is_empty() { fallback.to_string() } else { n };
            let net = r.area / 1e6;
            Area { use_name, gross_m2: k.map_or(0.0, |k| net / k), net_m2: net, derived: true }
        })
        .collect();
    let from = if list.is_empty() { "none" } else { "rooms" };
    ModelAreas { from, rows: merge_areas(&list) }
}

fn quote(v: &str) -> String {
    let formula = v.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'));
    let numeric = regex::Regex::new(r"^-?\d+([.,]\d+)?([eE][+-]?\d+)?$").is_ok_and(|rx| rx.is_match(v));
    let mut s = if formula && !numeric { format!("'{v}") } else { v.to_string() };
    if s.contains(['"', ',', '\r', '\n']) {
        s = format!("\"{}\"", s.replace('"', "\"\""));
    }
    s
}

/// `reportCsv(rows)`
pub fn report_csv(rows: &[Vec<String>]) -> String {
    format!(
        "\u{feff}{}\r\n",
        rows.iter().map(|r| r.iter().map(|c| quote(c)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\r\n")
    )
}

fn rate_value(r: &Rate, field: &str) -> Option<f64> {
    match field {
        "build_per_m2" => r.build_per_m2,
        "sale_per_m2" => r.sale_per_m2,
        "rent_per_m2_year" => r.rent_per_m2_year,
        _ => r.yield_pct,
    }
}

/// `ratesToCsv(rates)`: heading, no empty use, a formula name defused.
pub fn rates_to_csv(rates: &Rates) -> String {
    let mut rows: Vec<Vec<String>> = vec![CSV_HEAD.iter().map(|s| s.to_string()).collect()];
    for (use_name, r) in rates {
        if RATE_FIELDS.iter().any(|f| figure(rate_value(r, f)).is_some()) {
            let mut row = vec![use_name.clone()];
            for f in RATE_FIELDS {
                let v = figure(rate_value(r, f));
                row.push(v.map_or(String::new(), crate::js::num_str));
            }
            rows.push(row);
        }
    }
    report_csv(&rows)
}

#[derive(Debug, Clone, PartialEq)]
pub struct RatesResult {
    pub rates: Rates,
    pub bad: usize,
}

fn parse_csv_rows(text: &str) -> Vec<Vec<String>> {
    let s = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = s.split(['\n', '\r']).next().unwrap_or("");
    let sep = if !first.contains(',') && first.contains(';') { ';' } else { ',' };
    let chars: Vec<char> = s.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut q = false;
    let mut i = 0usize;
    while let Some(&c) = chars.get(i) {
        if q {
            if c == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    cell.push('"');
                    i += 1;
                } else {
                    q = false;
                }
            } else {
                cell.push(c);
            }
        } else if c == '"' {
            q = true;
        } else if c == sep {
            row.push(std::mem::take(&mut cell));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            row.push(std::mem::take(&mut cell));
            rows.push(std::mem::take(&mut row));
        } else {
            cell.push(c);
        }
        i += 1;
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

/// `ratesFromCsv(text)`: None when there is no "use" heading with a rate column.
pub fn rates_from_csv(text: &str) -> Option<RatesResult> {
    let rows = parse_csv_rows(text);
    let head: Vec<String> = rows.first()?.iter().map(|h| h.trim().to_lowercase()).collect();
    let at = |h: &str| head.iter().position(|x| x == h);
    let use_i = at("use")?;
    if !RATE_FIELDS.iter().any(|f| at(f).is_some()) {
        return None;
    }
    let mut rates: Rates = Vec::new();
    let mut bad = 0usize;
    for row in rows.iter().skip(1).take(LIMIT_USES) {
        let raw = row.get(use_i).cloned().unwrap_or_default();
        let stripped =
            raw.strip_prefix('\'').filter(|rest| rest.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@'))).unwrap_or(&raw);
        let use_name = clean_use(stripped);
        if use_name.is_empty() || use_name == "__proto__" {
            continue;
        }
        let mut r = Rate::default();
        for f in RATE_FIELDS {
            let v = match at(f) {
                Some(idx) => match parse_figure(row.get(idx).map_or("", String::as_str)) {
                    ParsedFigure::Num(n) => Some(n),
                    ParsedFigure::Empty => None,
                    ParsedFigure::Bad => {
                        bad += 1;
                        None
                    }
                },
                None => None,
            };
            match f {
                "build_per_m2" => r.build_per_m2 = v,
                "sale_per_m2" => r.sale_per_m2 = v,
                "rent_per_m2_year" => r.rent_per_m2_year = v,
                _ => r.yield_pct = v,
            }
        }
        rates.push((use_name, r));
    }
    Some(RatesResult { rates, bad })
}

/// The words the report is printed with (the page supplies its catalog).
pub trait ReportWords {
    fn t(&self, key: &str, vars: &[(&str, String)]) -> String;
    fn money(&self, n: Option<f64>) -> String;
    fn area(&self, m2: f64) -> String;
    fn pct(&self, n: f64) -> String;
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReportCol {
    pub name: String,
    pub result: Appraisal,
    pub deal: Deal,
    pub rates: Rates,
    pub share_pct: Option<f64>,
}

fn deal_field(d: &Deal, f: &str) -> Option<f64> {
    match f {
        "land" => d.land,
        "fees_pct" => d.fees_pct,
        "other_pct" => d.other_pct,
        "contingency_pct" => d.contingency_pct,
        "finance_pct" => d.finance_pct,
        _ => d.months,
    }
}

/// `reportRows(cols, words)`
pub fn report_rows(cols: &[ReportCol], w: &dyn ReportWords, currency: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![vec![w.t("appr.title", &[])], vec![w.t("appr.sentence", &[])], Vec::new()];
    let pair = |label: String, f: &dyn Fn(&ReportCol) -> String, cols: &[ReportCol]| -> Vec<String> {
        let mut r = vec![label];
        r.extend(cols.iter().map(f));
        r
    };
    let typed = |v: Option<f64>| v.map_or_else(|| w.t("appr.nottyped", &[]), crate::js::num_str);
    out.push(pair(w.t("appr.report.source", &[]), &|c| c.name.clone(), cols));
    out.push(pair(w.t("appr.share", &[]), &|c| typed(c.share_pct), cols));
    out.push(vec![w.t("appr.currency", &[]), if currency.is_empty() { w.t("appr.nottyped", &[]) } else { currency.to_string() }]);
    out.push(Vec::new());
    out.push(vec![w.t("appr.report.inputs", &[])]);
    for f in DEAL_FIELDS {
        out.push(pair(w.t(&format!("appr.deal.{f}"), &[]), &|c| typed(deal_field(&c.deal, f)), cols));
    }
    let mut uses: Vec<(String, String)> = Vec::new();
    for c in cols {
        for l in &c.result.lines {
            let k = use_key(&l.use_name);
            if !uses.iter().any(|(k2, _)| *k2 == k) {
                uses.push((k, l.use_name.clone()));
            }
        }
    }
    out.push(Vec::new());
    let mut rhead = vec![w.t("appr.col.use", &[])];
    rhead.extend(RATE_FIELDS.iter().map(|f| w.t(&format!("appr.rate.{f}"), &[])));
    out.push(rhead);
    for (k, use_name) in &uses {
        let mut row = vec![use_name.clone()];
        let r0 = cols.first().and_then(|c| c.rates.iter().find(|(name, _)| use_key(name) == *k)).map(|(_, r)| r);
        for f in RATE_FIELDS {
            row.push(typed(r0.and_then(|r| rate_value(r, f))));
        }
        out.push(row);
    }
    for c in cols {
        out.push(Vec::new());
        out.push(vec![w.t("appr.report.areas", &[("name", c.name.clone())])]);
        let mut h = vec![w.t("appr.col.use", &[])];
        for k in ["gross", "net", "eff", "build", "value", "basis"] {
            h.push(w.t(&format!("appr.col.{k}"), &[]));
        }
        out.push(h);
        for l in &c.result.lines {
            out.push(vec![
                l.use_name.clone(),
                w.area(l.gross_m2),
                w.area(l.net_m2),
                l.efficiency.map_or("–".to_string(), |e| w.pct(e * 100.0)),
                w.money(l.build),
                w.money(l.value),
                if l.priced { w.t(&format!("appr.basis.{}", l.basis.unwrap_or("")), &[]) } else { w.t("appr.leftout", &[]) },
            ]);
        }
    }
    out.push(Vec::new());
    let mut rr = vec![w.t("appr.report.result", &[])];
    rr.extend(cols.iter().map(|c| c.name.clone()));
    out.push(rr);
    for k in RESULT_LINES {
        out.push(pair(
            w.t(&format!("appr.line.{k}"), &[]),
            &|c: &ReportCol| {
                let v = match k {
                    "build" => c.result.build,
                    "fees" => c.result.fees,
                    "other" => c.result.other,
                    "contingency" => c.result.contingency,
                    "land" => c.result.land,
                    "finance" => c.result.finance,
                    "cost" => c.result.cost,
                    "value" => c.result.value,
                    "profit" => c.result.profit,
                    "profit_on_cost_pct" => c.result.profit_on_cost_pct,
                    _ => c.result.breakeven_land,
                };
                if k == "profit_on_cost_pct" && v.is_none() { "–".to_string() } else { w.money(v) }
            },
            cols,
        ));
    }
    for c in cols {
        if !c.result.missing.is_empty() {
            out.push(vec![w.t("appr.missing", &[("name", c.name.clone()), ("uses", c.result.missing.join(", "))])]);
        }
    }
    out.push(Vec::new());
    for k in ["build", "value", "share", "finance", "breakeven"] {
        out.push(vec![w.t(&format!("appr.rule.{k}"), &[])]);
    }
    out.push(Vec::new());
    out.push(vec![w.t("appr.sentence", &[])]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-6
    }
    fn deal() -> Deal {
        Deal {
            land: Some(500_000.0),
            fees_pct: Some(10.0),
            other_pct: None,
            contingency_pct: Some(5.0),
            finance_pct: Some(6.0),
            months: Some(18.0),
        }
    }
    fn areas() -> Vec<Area> {
        vec![Area { use_name: "Flats".into(), gross_m2: 1000.0, net_m2: 800.0, derived: false }]
    }
    fn rates() -> Rates {
        vec![("flats".into(), Rate { build_per_m2: Some(2000.0), sale_per_m2: Some(4000.0), rent_per_m2_year: None, yield_pct: None })]
    }

    #[test]
    fn sums_and_figures_as_the_js() {
        let r = appraise(&areas(), &rates(), &deal());
        assert!(near(r.build.unwrap(), 2_000_000.0) && near(r.value.unwrap(), 3_200_000.0) && near(r.fees.unwrap(), 200_000.0));
        assert_eq!(r.other, Some(0.0));
        assert!(near(r.contingency.unwrap(), 100_000.0));
        assert!(near(r.finance.unwrap(), 148_500.0) && near(r.cost.unwrap(), 2_948_500.0) && near(r.profit.unwrap(), 251_500.0));
        assert!(near(r.profit_on_cost_pct.unwrap(), 251_500.0 / 2_948_500.0 * 100.0));
        assert!(near(r.breakeven_land.unwrap(), 796_500.0 / 1.09));
        assert!(r.missing.is_empty() && r.not_typed.join(",") == "other_pct");
        assert!(near(r.lines[0].efficiency.unwrap(), 0.8));
        assert_eq!(r.lines[0].basis, Some("sale"));
        let r = appraise(
            &areas(),
            &vec![(
                "Flats".into(),
                Rate { build_per_m2: Some(2000.0), sale_per_m2: None, rent_per_m2_year: Some(200.0), yield_pct: Some(5.0) },
            )],
            &deal(),
        );
        assert!(near(r.value.unwrap(), 800.0 * 200.0 / 0.05) && r.lines[0].basis == Some("rent"));
        let r = appraise(&areas(), &vec![("Flats".into(), Rate::default())], &Deal::default());
        assert_eq!(r.missing.join(","), "Flats");
        assert_eq!(r.lacks.get("Flats").map(|v| v.join(",")), Some("build,value".to_string()));
        for k in [r.build, r.value, r.cost, r.profit, r.breakeven_land, r.fees, r.finance] {
            assert!(k.is_none());
        }
        let r = appraise(
            &areas(),
            &vec![(
                "Flats".into(),
                Rate { build_per_m2: Some(2000.0), sale_per_m2: None, rent_per_m2_year: Some(200.0), yield_pct: Some(0.0) },
            )],
            &deal(),
        );
        assert_eq!(r.lacks.get("Flats").map(|v| v.join(",")), Some("yield".to_string()));
        let mut more = areas();
        more.push(Area { use_name: "Shops".into(), gross_m2: 500.0, net_m2: 400.0, derived: false });
        let r = appraise(&more, &rates(), &deal());
        assert_eq!(r.missing.join(","), "Shops");
        assert!(
            near(r.build.unwrap(), 2_000_000.0)
                && near(r.value.unwrap(), 3_200_000.0)
                && near(r.profit.unwrap(), 251_500.0)
                && near(r.gross_m2, 1500.0)
        );
        let r = appraise(&areas(), &rates(), &Deal { fees_pct: Some(10.0), ..Deal::default() });
        assert!(r.land.is_none() && r.cost.is_none() && r.profit.is_none() && r.finance.is_none() && near(r.build.unwrap(), 2_000_000.0));
        assert!(near(r.breakeven_land.unwrap(), 3_200_000.0 - 2_200_000.0));
        let r = appraise(&[Area { use_name: "Flats".into(), gross_m2: 0.0, net_m2: 0.0, derived: false }], &rates(), &deal());
        assert_eq!(r.build, Some(0.0));
        assert!(r.lines[0].efficiency.is_none() && near(r.profit.unwrap(), -500_000.0 * 1.09) && near(r.breakeven_land.unwrap(), 0.0));
        assert!(appraise(&[], &Rates::new(), &Deal::default()).build.is_none());

        assert_eq!(parse_figure(""), ParsedFigure::Empty);
        assert_eq!(parse_figure(" "), ParsedFigure::Empty);
        assert_eq!(parse_figure("500000"), ParsedFigure::Num(500_000.0));
        assert_eq!(parse_figure("500 000"), ParsedFigure::Num(500_000.0));
        assert_eq!(parse_figure("500,000"), ParsedFigure::Num(500_000.0));
        assert_eq!(parse_figure("1,234,567.5"), ParsedFigure::Num(1_234_567.5));
        assert_eq!(parse_figure("2,5"), ParsedFigure::Num(2.5));
        assert_eq!(parse_figure("abc"), ParsedFigure::Bad);
        assert_eq!(parse_figure("-5"), ParsedFigure::Bad);
        assert_eq!(parse_figure("1e9"), ParsedFigure::Bad);
    }

    #[test]
    fn areas_and_csv_as_the_js() {
        let opt = OptionInput { gross_m2: 1000.0, use_name: String::new() };
        let oa = option_areas(&opt, Some(80.0), false, &[], &BTreeMap::new(), "Building");
        assert_eq!(oa, vec![Area { use_name: "Building".into(), gross_m2: 1000.0, net_m2: 800.0, derived: false }]);
        let rooms = vec![
            ProgRoom { name: "Flat".into(), count: Some(3.0), area_m2: 100.0 },
            ProgRoom { name: "Shop".into(), count: Some(1.0), area_m2: 100.0 },
            ProgRoom { name: "Store".into(), count: Some(1.0), area_m2: 100.0 },
        ];
        let uses = BTreeMap::from([("flat".to_string(), "Homes".to_string()), ("Shop".to_string(), "Retail".to_string())]);
        let sp = option_areas(&opt, Some(80.0), true, &rooms, &uses, "Building");
        assert_eq!(sp.iter().map(|x| x.use_name.as_str()).collect::<Vec<_>>().join(","), "Homes,Retail,Building");
        assert!(near(sp[0].gross_m2, 600.0) && near(sp[1].net_m2, 160.0));
        assert!(near(sp.iter().map(|x| x.gross_m2).sum::<f64>(), 1000.0));
        let m = model_areas(
            &[
                DrawnArea { scheme: "gross".into(), type_: "Office".into(), name: String::new(), area: 200e6 },
                DrawnArea { scheme: "rentable".into(), type_: "office".into(), name: String::new(), area: 150e6 },
                DrawnArea { scheme: "gross".into(), type_: String::new(), name: "Core".into(), area: 50e6 },
            ],
            &[],
            Some(80.0),
            "Building",
        );
        assert_eq!(m.from, "areas");
        assert_eq!(m.rows.len(), 2);
        assert!(near(m.rows[0].gross_m2, 200.0) && near(m.rows[0].net_m2, 150.0) && !m.rows[0].derived);
        assert_eq!(m.rows[1].use_name, "Core");
        assert!(near(m.rows[1].net_m2, 40.0) && m.rows[1].derived);
        let m = model_areas(
            &[],
            &[DrawnRoom { name: "Office".into(), area: 40e6 }, DrawnRoom { name: "Office".into(), area: 40e6 }],
            Some(80.0),
            "Building",
        );
        assert_eq!(m.from, "rooms");
        assert_eq!(m.rows.len(), 1);
        assert!(near(m.rows[0].net_m2, 80.0) && near(m.rows[0].gross_m2, 100.0));
        assert_eq!(model_areas(&[], &[], None, "Building").from, "none");

        let kept: Rates = vec![
            ("Flats".into(), Rate { build_per_m2: Some(2000.0), sale_per_m2: Some(4000.0), rent_per_m2_year: None, yield_pct: None }),
            (
                "Shops, \"ground\"".into(),
                Rate { build_per_m2: Some(1800.5), sale_per_m2: None, rent_per_m2_year: Some(200.0), yield_pct: Some(5.0) },
            ),
            ("=HYPERLINK(1)".into(), Rate { build_per_m2: Some(1.0), sale_per_m2: None, rent_per_m2_year: None, yield_pct: None }),
            ("Empty".into(), Rate::default()),
        ];
        let csv = rates_to_csv(&kept);
        assert!(csv.starts_with("\u{feff}use,build_per_m2,sale_per_m2,rent_per_m2_year,yield_pct\r\n"));
        assert!(!csv.contains("Empty") && csv.contains("'=HYPERLINK"));
        let back = rates_from_csv(&csv).unwrap();
        assert_eq!(back.bad, 0);
        assert_eq!(back.rates.iter().map(|(u, _)| u.as_str()).collect::<Vec<_>>().join("|"), "Flats|Shops, \"ground\"|=HYPERLINK(1)");
        assert_eq!(back.rates[1].1.build_per_m2, Some(1800.5));
        assert_eq!(back.rates[0].1.sale_per_m2, Some(4000.0));
        assert_eq!(back.rates[0].1.yield_pct, None);
        assert_eq!(appraise(&areas(), &back.rates, &deal()).profit, appraise(&areas(), &kept, &deal()).profit);
        assert!(rates_from_csv("a,b\n1,2").is_none());
        let semi = rates_from_csv("use;build_per_m2\nFlats;1800,5").unwrap();
        assert_eq!(semi.rates[0].1.build_per_m2, Some(1800.5));
        assert_eq!(rates_from_csv("use,build_per_m2\nFlats,abc").unwrap().bad, 1);

        struct W;
        impl ReportWords for W {
            fn t(&self, key: &str, _vars: &[(&str, String)]) -> String {
                key.to_string()
            }
            fn money(&self, n: Option<f64>) -> String {
                n.map_or_else(|| "nottyped".into(), crate::js::num_str)
            }
            fn area(&self, m2: f64) -> String {
                crate::js::num_str(m2)
            }
            fn pct(&self, n: f64) -> String {
                crate::js::num_str(n)
            }
        }
        let full_deal = deal();
        let col = ReportCol {
            name: "Bar".into(),
            result: appraise(&areas(), &rates(), &full_deal),
            deal: full_deal.clone(),
            rates: rates(),
            share_pct: Some(80.0),
        };
        let rows = report_rows(&[col], &W, "CUR");
        let text = report_csv(&rows);
        assert!(rows.iter().filter(|r| r.first().map(String::as_str) == Some("appr.sentence")).count() == 2);
        assert!(text.contains("CUR") && text.contains("2000") && text.contains("500000"));
        assert!(DEAL_FIELDS.iter().all(|f| rows.iter().any(|r| r.first().map(String::as_str) == Some(format!("appr.deal.{f}").as_str()))));
        assert!(
            RESULT_LINES
                .iter()
                .all(|f| rows.iter().any(|r| r.first().map(String::as_str) == Some(format!("appr.line.{f}").as_str()) && r.len() == 2))
        );
    }
}

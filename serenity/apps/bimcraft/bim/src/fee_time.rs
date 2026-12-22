//! fee-time.js — the hours of each work stage against its fee and hours budget (the JavaScript 0.14.0
//! `app/fee-time.js`, 0.13 MW.115). No DOM, no storage and no clock of its own: the time is handed in, so every rule
//! can be checked. A record keeps six plain stages (usable as i18n keys), the seconds counted (`days`: day →
//! stage → seconds), the manual corrections (`edits`), the idle limit, currency and current stage. `Clock` adds the
//! gap between ticks only while the page is open, visible, focused and recently used; `totals` works out the hours,
//! budget use, cost, fee left and overruns; `byDay`, `addEdit`, CSV in/out and `mergeRecords` cover the list and
//! storage. `dayOf` reads the calendar day in the host's local zone (through `cc-clock`, as JS's `new Date(ms)`).
//!
//! Spec gaps: JS objects enumerate integer-like keys (stage ids such as "1") first in ascending numeric order and the
//! rest in insertion order; `js_object_keys` does the same here for every plain-object walk (days rows, CSV rows and
//! cleanRecord), while the `Map` of `byDay` and `stageSeconds` keeps insertion order as JS does. `addEdit` and
//! `Clock.tick` mutate the record in JS; here they return the changed record and leave the caller's value alone.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::HashSet;

use serde_json::{Map, Value as J, json};

use crate::js::{OMap, num_str, round, slice16, str_num, trim};

pub const MAX_STAGES: usize = 40;
const MAX_NAME: usize = 60;
const MAX_MONEY: f64 = 1e9;
const MAX_HOURS: f64 = 1e6;
const MAX_DAY_SECONDS: f64 = 86_400.0;
const MAX_EDIT_SECONDS: f64 = 1e7;
const MAX_DAYS: usize = 5000;
const MAX_EDITS: usize = 2000;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stage {
    pub id: String,
    pub name: String,
    pub fee: Option<f64>,
    pub hours: Option<f64>,
    pub rate: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Edit {
    pub day: String,
    pub stage: String,
    pub seconds: f64,
    pub note: String,
    pub at: f64,
}

/// The record shape of fee-time.js: `days` keeps JS insertion order (day, then the row's own key order).
#[derive(Debug, Clone, Default)]
pub struct FeeRecord {
    pub v: i64,
    pub project: String,
    pub currency: String,
    pub idle_min: f64,
    pub current: String,
    pub stages: Vec<Stage>,
    pub days: OMap<String, OMap<String, f64>>,
    pub edits: Vec<Edit>,
}

fn bad_id(id: &str) -> bool {
    matches!(id, "__proto__" | "constructor" | "prototype")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') && !bad_id(id)
}

/// `validDay`: a `YYYY-MM-DD` text whose day Date.parse accepts (month 01–12, day 01–31; an over-long month day
/// rolls over in JS's ISO parser, so 2026-02-30/29 pass, while day 00/32 and month 00/13 do not).
fn valid_day(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    for (i, c) in b.iter().enumerate() {
        if i != 4 && i != 7 && !c.is_ascii_digit() {
            return false;
        }
    }
    let two = |a: u8, c: u8| u32::from(a - b'0') * 10 + u32::from(c - b'0');
    let mo = two(b[5], b[6]);
    let d = two(b[8], b[9]);
    (1..=12).contains(&mo) && (1..=31).contains(&d)
}

fn round3(n: f64) -> f64 {
    round(n * 1000.0) / 1000.0
}

/// `String(v)` for a JSON value (arrays join with commas, null/undefined elements empty).
fn js_to_string(v: &J) -> String {
    match v {
        J::Null => "null".into(),
        J::Bool(b) => b.to_string(),
        J::Number(n) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        J::String(s) => s.clone(),
        J::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { js_to_string(x) }).collect::<Vec<_>>().join(","),
        J::Object(_) => "[object Object]".into(),
    }
}

/// `String(v ?? '')`.
fn js_nullish_string(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(x) => js_to_string(x),
    }
}

fn js_truthy(v: &J) -> bool {
    match v {
        J::Null => false,
        J::Bool(b) => *b,
        J::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        J::String(s) => !s.is_empty(),
        J::Array(_) | J::Object(_) => true,
    }
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if (c as u32) <= 0x1f { ' ' } else { c }).collect()
}

/// `text(v, max)`: control characters to spaces, then `slice(0, max)` in UTF-16 units.
fn text_val(v: Option<&J>, max: usize) -> String {
    slice16(&sanitize(&js_nullish_string(v)), max)
}

fn text_str(s: &str, max: usize) -> String {
    slice16(&sanitize(s), max)
}

/// `num(v, lo, hi)`: null/undefined/'' and anything that is not a finite number in bounds is None.
fn num_val(v: Option<&J>, lo: f64, hi: f64) -> Option<f64> {
    let v = v?;
    if v.is_null() {
        return None;
    }
    if let J::String(s) = v
        && s.is_empty()
    {
        return None;
    }
    let n = match v {
        J::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        _ => str_num(trim(&js_to_string(v))),
    };
    (n.is_finite() && n >= lo && n <= hi).then_some(n)
}

fn array_index(k: &str) -> Option<u32> {
    if k.is_empty() || (k.len() > 1 && k.starts_with('0')) || !k.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let v: u32 = k.parse().ok()?;
    if v == u32::MAX {
        return None;
    }
    (v.to_string() == k).then_some(v)
}

/// JS `Object.keys` order: array-index keys ascending, then the other keys in insertion order.
fn js_object_keys(keys: &[String]) -> Vec<String> {
    let mut idx: Vec<(u32, String)> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    for k in keys {
        if let Some(i) = array_index(k) {
            idx.push((i, k.clone()));
        } else {
            rest.push(k.clone());
        }
    }
    idx.sort_by_key(|x| x.0);
    idx.into_iter().map(|x| x.1).chain(rest).collect()
}

fn js_keys_fmap(m: &OMap<String, f64>) -> Vec<String> {
    js_object_keys(&m.keys)
}

fn js_keys_jmap(m: &Map<String, J>) -> Vec<String> {
    let keys: Vec<String> = m.keys().cloned().collect();
    js_object_keys(&keys)
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn storage_key(project_id: Option<&str>) -> String {
    format!("bimcraft.feeTime.{}", project_id.unwrap_or(""))
}

/// `dayOf(ms)`: the local calendar day of an instant (`new Date(ms)`'s year, month, day).
pub fn day_of(ms: f64) -> String {
    if !ms.is_finite() || ms.abs() > 8.64e15 {
        return "NaN-NaN-NaN".into();
    }
    let local = cc_clock::local_ms(ms);
    let days = (local / 86_400_000.0).floor();
    let (y, mo, d) = civil_from_days(days as i64);
    format!("{y}-{mo:02}-{d:02}")
}

pub fn new_record(project: &str) -> FeeRecord {
    let mut stages = Vec::new();
    for i in 1..=6 {
        stages.push(Stage { id: format!("s{i}"), name: format!("fee.stage.{i}"), fee: None, hours: None, rate: None });
    }
    FeeRecord {
        v: 1,
        project: text_str(project, 200),
        currency: String::new(),
        idle_min: 5.0,
        current: "s1".into(),
        stages,
        days: OMap::new(),
        edits: Vec::new(),
    }
}

/// `cleanRecord(raw)`: a record read from outside (JSON), every number bounded and every bad entry dropped.
pub fn clean_record(raw: &J) -> FeeRecord {
    let project = if raw.is_object() || raw.is_array() { raw.get("project") } else { None };
    let mut out = new_record(&text_val(project, 200));
    if !raw.is_object() {
        return out;
    }
    out.currency = text_val(raw.get("currency"), 12);
    out.idle_min = num_val(raw.get("idleMin"), 1.0, 120.0).unwrap_or(5.0);
    if let Some(J::Array(arr)) = raw.get("stages")
        && !arr.is_empty()
    {
        let mut seen: HashSet<String> = HashSet::new();
        let mut stages: Vec<Stage> = Vec::new();
        for s in arr.iter().take(MAX_STAGES) {
            if !s.is_object() {
                continue;
            }
            let id = match s.get("id").and_then(J::as_str) {
                Some(id) if valid_id(id) => id.to_string(),
                _ => continue,
            };
            if !seen.insert(id.clone()) {
                continue;
            }
            stages.push(Stage {
                name: text_val(s.get("name"), MAX_NAME),
                fee: num_val(s.get("fee"), 0.0, MAX_MONEY),
                hours: num_val(s.get("hours"), 0.0, MAX_HOURS),
                rate: num_val(s.get("rate"), 0.0, MAX_MONEY),
                id,
            });
        }
        if !stages.is_empty() {
            out.stages = stages;
        }
    }
    let ids: HashSet<String> = out.stages.iter().map(|s| s.id.clone()).collect();
    out.current = match raw.get("current").and_then(J::as_str) {
        Some(c) if ids.contains(c) => c.to_string(),
        _ => out.stages.first().map(|s| s.id.clone()).unwrap_or_default(),
    };
    if let Some(J::Object(days)) = raw.get("days") {
        let mut n = 0usize;
        for day in days.keys() {
            if n >= MAX_DAYS {
                break;
            }
            if !valid_day(day) {
                continue;
            }
            let Some(row) = days.get(day) else { continue };
            let pairs: Vec<(String, &J)> = match row {
                J::Object(m) => js_keys_jmap(m).into_iter().filter_map(|k| m.get(&k).map(|v| (k, v))).collect(),
                J::Array(a) => (0..a.len()).map(|i| (i.to_string(), &a[i])).collect(),
                _ => continue,
            };
            let mut keep: OMap<String, f64> = OMap::new();
            for (id, v) in pairs {
                let Some(sec) = num_val(Some(v), 0.0, MAX_DAY_SECONDS) else { continue };
                if ids.contains(&id) && sec > 0.0 {
                    keep.set(id, round3(sec));
                }
            }
            if !keep.is_empty() {
                out.days.set(day.clone(), keep);
                n += 1;
            }
        }
    }
    if let Some(J::Array(arr)) = raw.get("edits") {
        for e in arr.iter().take(MAX_EDITS) {
            if !e.is_object() {
                continue;
            }
            let Some(day) = e.get("day").and_then(J::as_str) else { continue };
            let Some(stage) = e.get("stage").and_then(J::as_str) else { continue };
            if !valid_day(day) || !ids.contains(stage) {
                continue;
            }
            let Some(sec) = num_val(e.get("seconds"), -MAX_EDIT_SECONDS, MAX_EDIT_SECONDS) else { continue };
            if sec == 0.0 {
                continue;
            }
            out.edits.push(Edit {
                day: day.to_string(),
                stage: stage.to_string(),
                seconds: round3(sec),
                note: text_val(e.get("note"), 200),
                at: num_val(e.get("at"), 0.0, 8.64e15).unwrap_or(0.0),
            });
        }
    }
    out
}

/// `Clock` of fee-time.js: counts the seconds between ticks only while the page is open, visible, focused and used.
#[derive(Debug, Clone)]
pub struct Clock {
    pub gap_max: f64,
    pub last: Option<f64>,
}

impl Default for Clock {
    fn default() -> Clock {
        Clock { gap_max: 90.0, last: None }
    }
}

impl Clock {
    pub fn new(gap_max: f64) -> Clock {
        Clock { gap_max, last: None }
    }
    pub fn reset(&mut self) {
        self.last = None;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TickOpts {
    pub visible: bool,
    pub focused: bool,
    pub last_input: Option<f64>,
    pub open: bool,
}

impl Default for TickOpts {
    fn default() -> TickOpts {
        TickOpts { visible: true, focused: true, last_input: None, open: true }
    }
}

#[derive(Debug, Clone)]
pub struct TickOut {
    pub record: Option<FeeRecord>,
    pub running: bool,
    pub why: &'static str,
}

/// `tick(record, now, {visible, focused, lastInput, open})`: adds the gap to today's row and the current stage
/// when everything allows it, and returns the record (None when there was no project).
pub fn tick(clock: &mut Clock, record: Option<&FeeRecord>, now: f64, opts: &TickOpts) -> TickOut {
    let prev = clock.last;
    clock.last = Some(now);
    let last_input = opts.last_input.unwrap_or(now);
    let why = if !opts.open || record.is_none() {
        "no-project"
    } else if let Some(r) = record
        && !r.stages.iter().any(|s| s.id == r.current)
    {
        "no-stage"
    } else if !opts.visible {
        "hidden"
    } else if !opts.focused {
        "no-focus"
    } else if let Some(r) = record
        && !(now - last_input < r.idle_min * 60_000.0)
    {
        "idle"
    } else {
        "running"
    };
    if why != "running" {
        return TickOut { record: record.cloned(), running: false, why };
    }
    let Some(mut rec) = record.cloned() else {
        return TickOut { record: None, running: false, why: "no-project" };
    };
    let gap = prev.map_or(0.0, |p| (now - p) / 1000.0);
    if gap > 0.0 && gap <= clock.gap_max {
        let day = day_of(now);
        let cur = rec.current.clone();
        if let Some(row) = rec.days.entry(day, OMap::new) {
            let have = row.get(&cur).copied().unwrap_or(0.0);
            row.set(cur, round3(crate::js::min(MAX_DAY_SECONDS, have + gap)));
        }
    }
    TickOut { record: Some(rec), running: true, why: "running" }
}

/// `stageSeconds(record)`: seconds per stage id (days plus edits), in the stage order of the record's Map.
fn stage_seconds(record: &FeeRecord) -> OMap<String, f64> {
    let mut m: OMap<String, f64> = OMap::new();
    for s in &record.stages {
        m.set(s.id.clone(), 0.0);
    }
    for (_day, row) in record.days.iter() {
        for id in js_keys_fmap(row) {
            if m.has(&id) {
                let v = m.get(&id).copied().unwrap_or(0.0);
                let sec = row.get(&id).copied().unwrap_or(0.0);
                m.set(id, v + sec);
            }
        }
    }
    for e in &record.edits {
        if m.has(&e.stage) {
            let v = m.get(&e.stage).copied().unwrap_or(0.0);
            m.set(e.stage.clone(), v + e.seconds);
        }
    }
    m
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StageTotal {
    pub id: String,
    pub name: String,
    pub seconds: f64,
    pub hours: f64,
    pub budget: Option<f64>,
    pub pct: Option<f64>,
    pub cost: Option<f64>,
    pub fee: Option<f64>,
    pub left: Option<f64>,
    pub over: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SumTotal {
    pub seconds: f64,
    pub hours: f64,
    pub budget: f64,
    pub fee: f64,
    pub cost: f64,
    pub left: Option<f64>,
    pub pct: Option<f64>,
    pub over: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Totals {
    pub stages: Vec<StageTotal>,
    pub sum: SumTotal,
}

pub fn totals(record: &FeeRecord) -> Totals {
    let secs = stage_seconds(record);
    let mut stages: Vec<StageTotal> = Vec::new();
    let mut sum = SumTotal::default();
    let mut any_fee = false;
    for s in &record.stages {
        let seconds = crate::js::max(0.0, secs.get(&s.id).copied().unwrap_or(0.0));
        let hours = seconds / 3600.0;
        let budget = s.hours.filter(|h| *h != 0.0).or(None);
        let fee = s.fee;
        let pct = budget.map(|b| (hours / b) * 100.0);
        let cost = s.rate.map(|r| hours * r);
        let left = match (fee, cost) {
            (Some(f), Some(c)) => Some(f - c),
            _ => None,
        };
        let over = pct.is_some_and(|p| p > 100.0) || left.is_some_and(|l| l < 0.0);
        stages.push(StageTotal { id: s.id.clone(), name: s.name.clone(), seconds, hours, budget, pct, cost, fee, left, over });
        sum.seconds += seconds;
        sum.hours += hours;
        sum.budget += budget.unwrap_or(0.0);
        sum.cost += cost.unwrap_or(0.0);
        if let Some(f) = fee {
            sum.fee += f;
            any_fee = true;
        }
    }
    sum.left = if any_fee { Some(sum.fee - sum.cost) } else { None };
    sum.pct = if sum.budget != 0.0 && !sum.budget.is_nan() { Some((sum.hours / sum.budget) * 100.0) } else { None };
    sum.over = stages.iter().any(|s| s.over);
    Totals { stages, sum }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayStageRow {
    pub stage: String,
    pub seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayRows {
    pub day: String,
    pub rows: Vec<DayStageRow>,
    pub seconds: f64,
}

/// `byDay(record)`: rows by day, newest first, the counted time plus the corrections of that day; rows whose
/// seconds cancel out to within 0.0005 are dropped, and a day with no rows is left out.
pub fn by_day(record: &FeeRecord) -> Vec<DayRows> {
    let mut map: OMap<String, OMap<String, f64>> = OMap::new();
    let add = |map: &mut OMap<String, OMap<String, f64>>, day: &str, stage: &str, sec: f64| {
        if let Some(r) = map.entry(day.to_string(), OMap::new) {
            let have = r.get(&stage.to_string()).copied().unwrap_or(0.0);
            r.set(stage.to_string(), have + sec);
        }
    };
    for (day, row) in record.days.iter() {
        for id in js_keys_fmap(row) {
            let sec = row.get(&id).copied().unwrap_or(0.0);
            add(&mut map, day, &id, sec);
        }
    }
    for e in &record.edits {
        add(&mut map, &e.day, &e.stage, e.seconds);
    }
    let mut keys: Vec<String> = map.keys.clone();
    keys.sort();
    keys.reverse();
    let mut out: Vec<DayRows> = Vec::new();
    for day in keys {
        let Some(r) = map.get(&day) else { continue };
        let mut rows: Vec<DayStageRow> = Vec::new();
        for (stage, seconds) in r.iter() {
            if seconds.abs() > 0.0005 {
                rows.push(DayStageRow { stage: stage.clone(), seconds: *seconds });
            }
        }
        if rows.is_empty() {
            continue;
        }
        let mut total = 0.0;
        for row in &rows {
            total += row.seconds;
        }
        out.push(DayRows { day, rows, seconds: total });
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct AddEditOut {
    pub ok: bool,
    pub record: Option<FeeRecord>,
    pub error: Option<&'static str>,
    pub have: Option<f64>,
}

/// `hours` of addEdit: a number as it is, else `Number(String(hours ?? '').trim().replace(',', '.'))` (the first
/// comma only), as the UI's text field hands it in.
pub fn parse_hours(hours: &J) -> f64 {
    if let J::Number(n) = hours {
        return n.as_f64().unwrap_or(f64::NAN);
    }
    let s = if hours.is_null() { String::new() } else { js_to_string(hours) };
    let t = trim(&s).replacen(',', ".", 1);
    str_num(&t)
}

/// `addEdit(record, { day, stage, hours, note, at })`: book or take off hours for a day and stage; a stage never
/// goes below zero. Returns the record with the edit added, or the error key ('day' | 'stage' | 'hours' | 'full' |
/// 'negative', with `have` the stage's hours when the subtraction would go below zero).
pub fn add_edit(record: &FeeRecord, day: &str, stage: &str, hours: &J, note: &str, at: f64) -> AddEditOut {
    if !valid_day(day) {
        return AddEditOut { error: Some("day"), ..AddEditOut::default() };
    }
    if !record.stages.iter().any(|s| s.id == stage) {
        return AddEditOut { error: Some("stage"), ..AddEditOut::default() };
    }
    let h = parse_hours(hours);
    if !h.is_finite() || h == 0.0 || h.abs() * 3600.0 > MAX_EDIT_SECONDS {
        return AddEditOut { error: Some("hours"), ..AddEditOut::default() };
    }
    if record.edits.len() >= MAX_EDITS {
        return AddEditOut { error: Some("full"), ..AddEditOut::default() };
    }
    let seconds = round3(h * 3600.0);
    let have = stage_seconds(record).get(&stage.to_string()).copied().unwrap_or(0.0);
    if have + seconds < -0.0005 {
        return AddEditOut { error: Some("negative"), have: Some(have / 3600.0), ..AddEditOut::default() };
    }
    let mut rec = record.clone();
    rec.edits.push(Edit {
        day: day.to_string(),
        stage: stage.to_string(),
        seconds,
        note: text_str(note, 200),
        at: if at == 0.0 || at.is_nan() { 0.0 } else { at },
    });
    AddEditOut { ok: true, record: Some(rec), error: None, have: None }
}

fn csv_q(v: &str) -> String {
    if v.contains(['"', '\n', '\r', ',']) { format!("\"{}\"", v.replace('"', "\"\"")) } else { v.to_string() }
}

fn csv_line(cells: &[String]) -> String {
    cells.iter().map(|c| csv_q(c)).collect::<Vec<_>>().join(",")
}

/// `n9(n)`: '' for none, else `String(Math.round(n * 1e9) / 1e9)`.
fn n9(n: Option<f64>) -> String {
    match n {
        None => String::new(),
        Some(v) => num_str(round(v * 1_000_000_000.0) / 1_000_000_000.0),
    }
}

/// `toCsv(record)`: two blocks in one file (the stages, then the days), CRLF line endings.
pub fn to_csv(record: &FeeRecord) -> String {
    let mut l: Vec<String> = vec![
        csv_line(&["Project".into(), record.project.clone()]),
        csv_line(&["Currency".into(), record.currency.clone()]),
        csv_line(&["Idle limit (minutes)".into(), num_str(record.idle_min)]),
        csv_line(&["Current stage".into(), record.current.clone()]),
        "Stage,Name,Fee,Hours budget,Rate".into(),
    ];
    for s in &record.stages {
        l.push(csv_line(&[s.id.clone(), s.name.clone(), n9(s.fee), n9(s.hours), n9(s.rate)]));
    }
    l.push(String::new());
    l.push("Day,Stage,Hours,Note,Edited".into());
    let mut days: Vec<String> = record.days.keys.clone();
    days.sort();
    for day in days {
        let Some(row) = record.days.get(&day) else { continue };
        for id in js_keys_fmap(row) {
            let sec = row.get(&id).copied().unwrap_or(0.0);
            l.push(csv_line(&[day.clone(), id, n9(Some(sec / 3600.0)), String::new(), String::new()]));
        }
    }
    for e in &record.edits {
        let at = if e.at == 0.0 || e.at.is_nan() { 1.0 } else { e.at };
        l.push(csv_line(&[e.day.clone(), e.stage.clone(), n9(Some(e.seconds / 3600.0)), e.note.clone(), n9(Some(at))]));
    }
    format!("{}\r\n", l.join("\r\n"))
}

/// The CSV rows of fee-time.js `rows()`: a None for an empty line.
fn csv_rows(text: &str) -> Vec<Option<Vec<String>>> {
    let mut out: Vec<Option<Vec<String>>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    let mut any = false;
    let chars: Vec<char> = text.strip_prefix('\u{feff}').unwrap_or(text).chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if in_q {
            if c == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    cur.push('"');
                    i += 1;
                } else {
                    in_q = false;
                }
            } else {
                cur.push(c);
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_q = true;
            any = true;
        } else if c == ',' {
            row.push(cur.clone());
            cur.clear();
            any = true;
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            if any || !cur.is_empty() {
                row.push(cur.clone());
                out.push(Some(row.clone()));
            } else {
                out.push(None);
            }
            row.clear();
            cur.clear();
            any = false;
        } else {
            cur.push(c);
            any = true;
        }
        i += 1;
    }
    if any || !cur.is_empty() {
        row.push(cur);
        out.push(Some(row));
    }
    out
}

/// `fromCsv(text)`: what toCsv wrote, cleaned; None when the stages header is missing.
pub fn from_csv(text: &str) -> Option<FeeRecord> {
    let mut raw: Map<String, J> = Map::new();
    raw.insert("v".into(), json!(1));
    raw.insert("project".into(), json!(""));
    raw.insert("currency".into(), json!(""));
    raw.insert("idleMin".into(), json!(5));
    raw.insert("current".into(), json!(""));
    raw.insert("stages".into(), J::Array(Vec::new()));
    raw.insert("days".into(), J::Object(Map::new()));
    raw.insert("edits".into(), J::Array(Vec::new()));
    let mut block = "meta";
    let mut found = false;
    for r in csv_rows(text) {
        let Some(r) = r else { continue };
        let cell = |i: usize| -> Option<&str> { r.get(i).map(String::as_str) };
        if cell(0) == Some("Stage") && cell(1) == Some("Name") {
            block = "stages";
            found = true;
            continue;
        }
        if cell(0) == Some("Day") && cell(1) == Some("Stage") {
            block = "days";
            continue;
        }
        if block == "meta" {
            match cell(0) {
                Some("Project") => {
                    raw.insert("project".into(), json!(cell(1).unwrap_or("")));
                }
                Some("Currency") => {
                    raw.insert("currency".into(), json!(cell(1).unwrap_or("")));
                }
                Some("Idle limit (minutes)") => {
                    raw.insert("idleMin".into(), cell(1).map_or(J::Null, |s| json!(s)));
                }
                Some("Current stage") => {
                    raw.insert("current".into(), json!(cell(1).unwrap_or("")));
                }
                _ => {}
            }
        } else if block == "stages" {
            let mut st = Map::new();
            if let Some(v) = cell(0) {
                st.insert("id".into(), json!(v));
            }
            if let Some(v) = cell(1) {
                st.insert("name".into(), json!(v));
            }
            if let Some(v) = cell(2) {
                st.insert("fee".into(), json!(v));
            }
            if let Some(v) = cell(3) {
                st.insert("hours".into(), json!(v));
            }
            if let Some(v) = cell(4) {
                st.insert("rate".into(), json!(v));
            }
            if let Some(J::Array(a)) = raw.get_mut("stages") {
                a.push(J::Object(st));
            }
        } else {
            let h = cell(2).map_or(f64::NAN, str_num);
            if !h.is_finite() {
                continue;
            }
            let sec = round(h * 3600.0 * 1000.0) / 1000.0;
            let day = cell(0).unwrap_or("");
            let stage = cell(1).unwrap_or("");
            if let Some(e4) = cell(4)
                && !e4.is_empty()
            {
                let n4 = str_num(e4);
                let at = if n4 == 1.0 { 0.0 } else { n4 };
                let mut ed = Map::new();
                ed.insert("day".into(), json!(day));
                ed.insert("stage".into(), json!(stage));
                ed.insert("seconds".into(), json!(sec));
                ed.insert("note".into(), json!(cell(3).unwrap_or("")));
                ed.insert("at".into(), json!(at));
                if let Some(J::Array(a)) = raw.get_mut("edits") {
                    a.push(J::Object(ed));
                }
                continue;
            }
            if let Some(J::Object(days)) = raw.get_mut("days") {
                if let Some(J::Object(row)) = days.get_mut(day) {
                    row.insert(stage.to_string(), json!(sec));
                } else {
                    let mut m = Map::new();
                    m.insert(stage.to_string(), json!(sec));
                    days.insert(day.to_string(), J::Object(m));
                }
            }
        }
    }
    if !found {
        return None;
    }
    Some(clean_record(&J::Object(raw)))
}

fn edit_key(e: &Edit) -> String {
    format!("{}|{}|{}|{}|{}", e.day, e.stage, num_str(e.seconds), num_str(e.at), e.note)
}

/// `mergeRecords(stored, mine)`: the larger seconds of each day and stage, every correction of either; settings
/// are mine's. A nullish stored record leaves mine as it is.
pub fn merge_records(stored: Option<&J>, mine: FeeRecord) -> FeeRecord {
    let Some(stored) = stored else { return mine };
    if !js_truthy(stored) {
        return mine;
    }
    let other = clean_record(stored);
    let mut mine = mine;
    let ids: HashSet<String> = mine.stages.iter().map(|s| s.id.clone()).collect();
    for (day, row) in other.days.iter() {
        if let Some(t) = mine.days.entry(day.clone(), OMap::new) {
            for id in js_keys_fmap(row) {
                if !ids.contains(&id) {
                    continue;
                }
                let sec = row.get(&id).copied().unwrap_or(0.0);
                let cur = t.get(&id).copied().unwrap_or(0.0);
                if sec > cur {
                    t.set(id, sec);
                }
            }
        }
    }
    let have: HashSet<String> = mine.edits.iter().map(edit_key).collect();
    for e in other.edits {
        if ids.contains(&e.stage) && !have.contains(&edit_key(&e)) && mine.edits.len() < MAX_EDITS {
            mine.edits.push(e);
        }
    }
    mine
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq_record(a: &FeeRecord, b: &FeeRecord) -> bool {
        if a.v != b.v
            || a.project != b.project
            || a.currency != b.currency
            || a.idle_min != b.idle_min
            || a.current != b.current
            || a.stages != b.stages
            || a.edits != b.edits
            || a.days.keys != b.days.keys
        {
            return false;
        }
        for day in &a.days.keys {
            let (Some(ra), Some(rb)) = (a.days.get(day), b.days.get(day)) else { return false };
            if js_keys_fmap(ra) != js_keys_fmap(rb) {
                return false;
            }
            for k in js_keys_fmap(ra) {
                if ra.get(&k) != rb.get(&k) {
                    return false;
                }
            }
        }
        true
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} vs {b}");
    }

    fn raw_input() -> J {
        json!({
            "project": " A\u{0001}B ", "currency": " USD ", "idleMin": "0", "current": "bad",
            "stages": [
                {"id": "s1", "name": "Design", "fee": "1000", "hours": 10, "rate": 50},
                {"id": "s1", "name": "dup"}, {"id": "__proto__"}, {"id": "a b"},
                {"id": "s2", "fee": 2000, "hours": "20", "rate": ""}
            ],
            "days": {"2026-01-02": {"s1": "3600", "s2": 0, "x": 5}, "bad": {"s1": 3}, "2026-01-03": {"s2": 1800}},
            "edits": [
                {"day": "2026-01-02", "stage": "s1", "seconds": 1800, "note": " extra ", "at": 1.5},
                {"day": "2026-13-01", "stage": "s1", "seconds": 5},
                {"day": "2026-01-03", "stage": "nope", "seconds": 5},
                {"day": "2026-01-03", "stage": "s2", "seconds": 0}
            ]
        })
    }

    #[test]
    fn fee_time_clock_totals_csv_and_merge_as_the_js() {
        // Node oracle: TZ=UTC node … app/fee-time.js
        let rec = new_record("P1");
        assert_eq!((rec.v, rec.project.as_str(), rec.idle_min, rec.current.as_str()), (1, "P1", 5.0, "s1"));
        assert_eq!(rec.stages.len(), 6);
        assert_eq!((rec.stages[0].id.as_str(), rec.stages[0].name.as_str()), ("s1", "fee.stage.1"));
        assert_eq!((rec.stages[5].id.as_str(), rec.stages[5].name.as_str()), ("s6", "fee.stage.6"));
        assert!(rec.stages.iter().all(|s| s.fee.is_none() && s.hours.is_none() && s.rate.is_none()));
        assert_eq!(storage_key(Some("P1")), "bimcraft.feeTime.P1");
        assert_eq!(storage_key(None), "bimcraft.feeTime.");
        cc_clock::with_offset(0, || {
            assert_eq!(day_of(0.0), "1970-01-01");
            assert_eq!(day_of(1_770_000_000_000.0), "2026-02-02");
            assert_eq!(day_of(f64::NAN), "NaN-NaN-NaN");
        });

        let clean = clean_record(&raw_input());
        assert_eq!(
            (clean.project.as_str(), clean.currency.as_str(), clean.idle_min, clean.current.as_str()),
            (" A B ", " USD ", 5.0, "s1")
        );
        assert_eq!(clean.stages.len(), 2);
        assert_eq!(
            clean.stages[0],
            Stage { id: "s1".into(), name: "Design".into(), fee: Some(1000.0), hours: Some(10.0), rate: Some(50.0) }
        );
        assert_eq!(clean.stages[1], Stage { id: "s2".into(), name: String::new(), fee: Some(2000.0), hours: Some(20.0), rate: None });
        assert_eq!(clean.days.keys, vec!["2026-01-02", "2026-01-03"]);
        assert_eq!(clean.days.get(&"2026-01-02".to_string()).and_then(|r| r.get(&"s1".to_string())), Some(&3600.0));
        assert_eq!(clean.days.get(&"2026-01-03".to_string()).and_then(|r| r.get(&"s2".to_string())), Some(&1800.0));
        assert_eq!(clean.edits.len(), 1);
        assert_eq!(clean.edits[0], Edit { day: "2026-01-02".into(), stage: "s1".into(), seconds: 1800.0, note: " extra ".into(), at: 1.5 });
        assert_eq!(clean_record(&json!(null)).stages.len(), 6);
        assert_eq!(clean_record(&json!([])).stages.len(), 6);

        let t = totals(&clean);
        assert_eq!(t.stages.len(), 2);
        assert_eq!((t.stages[0].seconds, t.stages[0].hours, t.stages[0].budget, t.stages[0].pct), (5400.0, 1.5, Some(10.0), Some(15.0)));
        assert_eq!((t.stages[0].cost, t.stages[0].fee, t.stages[0].left, t.stages[0].over), (Some(75.0), Some(1000.0), Some(925.0), false));
        assert_eq!(
            (t.stages[1].seconds, t.stages[1].hours, t.stages[1].pct, t.stages[1].cost, t.stages[1].left),
            (1800.0, 0.5, Some(2.5), None, None)
        );
        assert_eq!((t.sum.seconds, t.sum.hours, t.sum.budget, t.sum.fee, t.sum.cost), (7200.0, 2.0, 30.0, 3000.0, 75.0));
        assert_eq!((t.sum.left, t.sum.over), (Some(2925.0), false));
        close(t.sum.pct.unwrap_or(f64::NAN), 6.666666666666667);

        // the Clock: t0 = 2026-01-02T10:00:00Z, offset 0
        cc_clock::with_offset(0, || {
            let t0 = 1_767_348_000_000.0_f64;
            let mut clock = Clock::default();
            let mut rec = new_record("P2");
            rec.stages[0] = Stage { id: "s1".into(), name: "fee.stage.1".into(), fee: Some(1000.0), hours: Some(2.0), rate: Some(50.0) };
            let mut whys: Vec<&str> = Vec::new();
            let mut r = tick(&mut clock, Some(&rec), t0, &TickOpts::default());
            whys.push(r.why);
            rec = r.record.clone().unwrap_or_default();
            r = tick(&mut clock, Some(&rec), t0 + 30_000.0, &TickOpts::default());
            whys.push(r.why);
            rec = r.record.clone().unwrap_or_default();
            r = tick(&mut clock, Some(&rec), t0 + 60_000.0, &TickOpts { visible: false, ..TickOpts::default() });
            whys.push(r.why);
            r = tick(&mut clock, Some(&rec), t0 + 90_000.0, &TickOpts { focused: false, ..TickOpts::default() });
            whys.push(r.why);
            r = tick(&mut clock, Some(&rec), t0 + 120_000.0, &TickOpts { last_input: Some(t0), ..TickOpts::default() });
            whys.push(r.why);
            rec = r.record.clone().unwrap_or_default();
            r = tick(&mut clock, Some(&rec), t0 + 130_000.0, &TickOpts { last_input: Some(t0 + 129_000.0), ..TickOpts::default() });
            whys.push(r.why);
            rec = r.record.clone().unwrap_or_default();
            r = tick(&mut clock, Some(&rec), t0 + 400_000.0, &TickOpts { last_input: Some(t0 + 400_000.0), ..TickOpts::default() });
            whys.push(r.why);
            rec = r.record.clone().unwrap_or_default();
            assert_eq!(whys, vec!["running", "running", "hidden", "no-focus", "running", "running", "running"]);
            assert_eq!(rec.days.keys, vec!["2026-01-02"]);
            assert_eq!(rec.days.get(&"2026-01-02".to_string()).and_then(|row| row.get(&"s1".to_string())), Some(&70.0));
            let t = totals(&rec);
            assert_eq!((t.stages[0].seconds, t.stages[0].budget), (70.0, Some(2.0)));
            close(t.stages[0].hours, 0.019444444444444445);
            close(t.stages[0].pct.unwrap_or(f64::NAN), 0.9722222222222222);
            close(t.stages[0].cost.unwrap_or(f64::NAN), 0.9722222222222222);
            close(t.stages[0].left.unwrap_or(f64::NAN), 999.0277777777778);
            assert_eq!(t.stages[1].seconds, 0.0);
            close(t.sum.cost, 0.9722222222222222);
            close(t.sum.left.unwrap_or(f64::NAN), 999.0277777777778);
            close(t.sum.pct.unwrap_or(f64::NAN), 0.9722222222222222);
            assert_eq!(t.sum.over, false);
            let bd = by_day(&rec);
            assert_eq!(bd.len(), 1);
            assert_eq!((bd[0].day.as_str(), bd[0].seconds), ("2026-01-02", 70.0));
            assert_eq!(bd[0].rows, vec![DayStageRow { stage: "s1".into(), seconds: 70.0 }]);
            // no record / no stage
            let mut c2 = Clock::default();
            assert_eq!(tick(&mut c2, None, t0, &TickOpts::default()).why, "no-project");
            let mut bad = new_record("P3");
            bad.current = "zz".into();
            assert_eq!(tick(&mut c2, Some(&bad), t0, &TickOpts::default()).why, "no-stage");
        });

        // addEdit and CSV
        let mut r2 = clean_record(&raw_input());
        let e = add_edit(&r2, "2026-02-30", "s1", &json!(1), "", 0.0);
        assert!(e.ok);
        r2 = e.record.unwrap_or_default();
        let e = add_edit(&r2, "2026-02-29", "s1", &json!(1), "", 0.0);
        assert!(e.ok);
        r2 = e.record.unwrap_or_default();
        assert_eq!(add_edit(&r2, "2026-02-28", "nope", &json!(1), "", 0.0).error, Some("stage"));
        assert_eq!(add_edit(&r2, "2026-02-28", "s1", &json!(0), "", 0.0).error, Some("hours"));
        let e = add_edit(&r2, "2026-02-28", "s1", &json!("1,5"), " n ", 2.0);
        assert!(e.ok);
        r2 = e.record.unwrap_or_default();
        let e = add_edit(&r2, "2026-02-28", "s2", &json!(-100), "", 0.0);
        assert_eq!((e.ok, e.error, e.have), (false, Some("negative"), Some(0.5)));
        assert_eq!(r2.edits.len(), 4);
        assert_eq!(r2.edits[3], Edit { day: "2026-02-28".into(), stage: "s1".into(), seconds: 5400.0, note: " n ".into(), at: 2.0 });
        let t = totals(&r2);
        assert_eq!((t.stages[0].seconds, t.stages[0].hours, t.stages[0].cost), (18000.0, 5.0, Some(250.0)));
        assert_eq!((t.sum.seconds, t.sum.hours, t.sum.cost, t.sum.left), (19800.0, 5.5, 250.0, Some(2750.0)));
        close(t.sum.pct.unwrap_or(f64::NAN), 18.333333333333332);

        let csv = "Project, A B \r\nCurrency, USD \r\nIdle limit (minutes),5\r\nCurrent stage,s1\r\nStage,Name,Fee,Hours budget,Rate\r\ns1,Design,1000,10,50\r\ns2,,2000,20,\r\n\r\nDay,Stage,Hours,Note,Edited\r\n2026-01-02,s1,1,,\r\n2026-01-03,s2,0.5,,\r\n2026-01-02,s1,0.5, extra ,1.5\r\n2026-02-30,s1,1,,1\r\n2026-02-29,s1,1,,1\r\n2026-02-28,s1,1.5, n ,2\r\n";
        assert_eq!(to_csv(&r2), csv);
        let back = from_csv(csv).expect("fromCsv");
        assert!(eq_record(&r2, &back), "fromCsv(toCsv(r)) must round-trip: {}", to_csv(&back));
        assert!(from_csv("hello,world\n1,2").is_none());

        // mergeRecords
        let mut mine = new_record("P2");
        mine.stages = vec![
            Stage { id: "s1".into(), name: "A".into(), fee: None, hours: None, rate: None },
            Stage { id: "s2".into(), name: "B".into(), fee: None, hours: None, rate: None },
        ];
        if let Some(row) = mine.days.entry("2026-01-02".into(), OMap::new) {
            row.set("s1".into(), 100.0);
        }
        mine.edits.push(Edit { day: "2026-01-02".into(), stage: "s1".into(), seconds: 10.0, note: String::new(), at: 0.0 });
        let stored = json!({
            "project": "P2", "stages": [{"id": "s1"}, {"id": "s2"}],
            "days": {"2026-01-02": {"s1": 200, "s2": 50}, "2026-01-03": {"s1": 300}},
            "edits": [
                {"day": "2026-01-02", "stage": "s1", "seconds": 10, "note": "", "at": 0},
                {"day": "2026-01-03", "stage": "s1", "seconds": 20, "note": "e", "at": 0},
                {"day": "2026-01-03", "stage": "s9", "seconds": 30, "note": "", "at": 0}
            ]
        });
        let merged = merge_records(Some(&stored), mine.clone());
        assert_eq!(merged.days.keys, vec!["2026-01-02", "2026-01-03"]);
        assert_eq!(merged.days.get(&"2026-01-02".to_string()).and_then(|r| r.get(&"s1".to_string())), Some(&200.0));
        assert_eq!(merged.days.get(&"2026-01-02".to_string()).and_then(|r| r.get(&"s2".to_string())), Some(&50.0));
        assert_eq!(merged.days.get(&"2026-01-03".to_string()).and_then(|r| r.get(&"s1".to_string())), Some(&300.0));
        assert_eq!(merged.edits.len(), 2);
        assert_eq!(merged.edits[1], Edit { day: "2026-01-03".into(), stage: "s1".into(), seconds: 20.0, note: "e".into(), at: 0.0 });
        assert!(eq_record(&merge_records(None, mine.clone()), &mine));
    }
}

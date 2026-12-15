//! `estimate-layout.js` — TakeoffCraft's tables in the office layout (0.10 BK.149). No DOM. A thin adapter over
//! `tables::table` (the ONE layout engine) and `defaults::schedule_standard()` (the ONE reading of the office standard).
//!
//! What takes the standard: the estimate (Quantities › By item, the CSV and XLSX exports) and the quantities by sheet.
//! What keeps its own: Quantities › By area states its own grouping; the job total always stays.
//!
//!   estimate_table(state, est) / sheet_table(rows, sheet_label) → a table of `tables` (ids = the row's index)
//!   lay_out(table, layout, standard) → LaidOut { value: { laid, from, active, plan, title, groupedBy }, mode }
//!       plan = [{ kind: 'group', label, count } | { kind: 'row', index } | { kind: 'subtotal', label, count, sums }]
//!   estimate_layout(state, est, standard?) · sheet_layout(rows, sheet_label, standard?)
//!   layout_answer(laid, sums) → what the assistant tools add to their answer, or null when nothing is set

use crate::defaults::schedule_standard;
use crate::i18n::t;
use crate::jv;
use crate::model::TYPES;
use crate::tables::{apply_layout, heading_case, with_standard};
use crate::units::{format_cents, type_label};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// The words for the assistant: `from` keys → the names it reads.
const WORD: [(&str, &str); 4] = [("groupBy", "grouping"), ("totals", "totals"), ("title", "title"), ("headings", "headings")];

fn type_label_known(ty: &str) -> String {
    if TYPES.contains(&ty) { type_label(ty) } else { String::new() }
}

/// `estimateTable(state, est)` → the estimate as a `tables` table (type column, money formats, the subcontract group).
pub fn estimate_table(state: &Value, est: &Value) -> Value {
    let type_of: HashMap<String, String> = state
        .get("items")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|i| Some((jv::to_string(i.get("id")), jv::to_string(i.get("type"))))).collect())
        .unwrap_or_default();
    let group = |r: &Value| -> String {
        if r.get("kind").and_then(Value::as_str) == Some("subcontract") {
            return t("x.sub");
        }
        let item_ty = type_of.get(&jv::to_string(r.get("itemId"))).cloned().unwrap_or_default();
        let lab = type_label_known(&item_ty);
        if !lab.is_empty() {
            return lab;
        }
        type_label_known(&jv::to_string(r.get("type")))
    };
    let has_err = |r: &Value| jv::truthy(r.get("error"));
    let cents = |r: &Value, k: &str| -> Value {
        if has_err(r) || !r.get(k).is_some_and(Value::is_number) { Value::Null } else { r.get(k).cloned().unwrap_or(Value::Null) }
    };
    let money = |r: &Value, k: &str| -> String {
        if has_err(r) {
            return String::new();
        }
        let raw = r.get(k);
        let v = if jv::truthy(raw) { jv::to_number(raw) } else { 0.0 };
        format_cents(v)
    };
    let rows = est.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let order: Vec<Value> = TYPES.iter().map(|k| Value::from(type_label(k))).chain(std::iter::once(Value::from(t("x.sub")))).collect();
    let head: Vec<Value> = [t("x.head.item"), t("x.head.type"), t("x.head.mat"), t("x.head.lab"), t("x.head.total")]
        .iter()
        .map(|x| Value::from(x.clone()))
        .collect();
    let out_rows: Vec<Value> = rows
        .iter()
        .map(|r| json!([jv::to_string_or_empty(r.get("name")), group(r), money(r, "matExt"), money(r, "labExt"), money(r, "total")]))
        .collect();
    let out_vals: Vec<Value> =
        rows.iter().map(|r| json!([Value::Null, Value::Null, cents(r, "matExt"), cents(r, "labExt"), cents(r, "total")])).collect();
    let ids: Vec<Value> = (0..rows.len()).map(|i| json!([i])).collect();
    let cols = vec![
        json!({ "id": "item", "kind": "text" }),
        json!({ "id": "type", "kind": "text", "role": "type", "order": order }),
        json!({ "id": "mat", "kind": "money" }),
        json!({ "id": "lab", "kind": "money" }),
        json!({ "id": "total", "kind": "money" }),
    ];
    json!({
        "key": "estimate",
        "title": t("lay.estimate"),
        "head": head,
        "cols": cols,
        "rows": out_rows,
        "vals": out_vals,
        "ids": ids,
        "total": Value::Null,
        "note": "",
    })
}

/// `sheetTable(rows, sheetLabel)` → the quantities by sheet as a `tables` table (grouped by sheet in first-seen order).
pub fn sheet_table(rows: &Value, sheet_label: &dyn Fn(&str) -> String) -> Value {
    let list = rows.as_array().cloned().unwrap_or_default();
    let mut order: Vec<Value> = Vec::new();
    for r in &list {
        let lab = sheet_label(&jv::to_string(r.get("sheet")));
        let v = Value::from(lab);
        if !order.contains(&v) {
            order.push(v);
        }
    }
    let head: Vec<Value> = ["sheet", "item", "qty", "unit", "marks"].iter().map(|k| Value::from(t(&format!("x.head.{k}")))).collect();
    let num_text = |v: Option<&Value>| -> String { jv::to_string(Some(&Value::from(jv::to_number(v)))) };
    let out_rows: Vec<Value> = list
        .iter()
        .map(|r| {
            json!([
                sheet_label(&jv::to_string(r.get("sheet"))),
                jv::to_string_or_empty(r.get("name")),
                num_text(r.get("qty")),
                jv::to_string_or_empty(r.get("unit")),
                num_text(r.get("marks"))
            ])
        })
        .collect();
    let out_vals: Vec<Value> = list
        .iter()
        .map(|r| json!([Value::Null, Value::Null, jv::to_number(r.get("qty")), Value::Null, jv::to_number(r.get("marks"))]))
        .collect();
    let ids: Vec<Value> = (0..list.len()).map(|i| json!([i])).collect();
    let cols = vec![
        json!({ "id": "sheet", "kind": "text", "role": "level", "order": order }),
        json!({ "id": "item", "kind": "text" }),
        json!({ "id": "qty", "kind": "number" }),
        json!({ "id": "unit", "kind": "text" }),
        json!({ "id": "marks", "kind": "count" }),
    ];
    json!({
        "key": "sheets",
        "title": t("lay.sheets"),
        "head": head,
        "cols": cols,
        "rows": out_rows,
        "vals": out_vals,
        "ids": ids,
        "total": Value::Null,
        "note": "",
    })
}

/// A laid-out table with the heading mode its `caseOf` used.
pub struct LaidOut {
    pub value: Value,
    pub mode: String,
}

impl LaidOut {
    pub fn laid(&self) -> &Value {
        self.value.get("laid").unwrap_or(&Value::Null)
    }
    /// `caseOf(text)`: the heading case the standard or layout asked for.
    pub fn case_of(&self, text: &str) -> String {
        heading_case(text, &self.mode)
    }
}

/// `layOut(table, layout, standard)`: the table laid out in the office standard, the plan of its lines and what the
/// standard set.
pub fn lay_out(table: &Value, layout: &Value, standard: &Value) -> LaidOut {
    let s = with_standard(layout, standard, table);
    let s_layout = s.get("layout").cloned().unwrap_or_else(|| json!({}));
    let from = s.get("from").cloned().unwrap_or_else(|| json!({}));
    let fmt = |kind: &str, n: f64| -> Option<String> {
        match kind {
            "money" => Some(format_cents(n)),
            "count" => Some(jv::to_string(Some(&Value::from(n)))),
            _ => None,
        }
    };
    let title_word = table.get("title").map(|v| jv::to_string(Some(v))).unwrap_or_default();
    let words = json!({ "total": t("x.total"), "subtotal": t("lay.subtotal"), "none": t("lay.novalue") });
    let vars = json!({ "schedule": title_word, "project": "" });
    let laid = apply_layout(table, &s_layout, &fmt, Some(&words), Some(&vars));
    let col_ids: Vec<String> =
        laid.get("colIds").and_then(Value::as_array).map(|a| a.iter().map(|v| jv::to_string(Some(v))).collect()).unwrap_or_default();
    let mut plan: Vec<Value> = Vec::new();
    for l in laid.get("lines").and_then(Value::as_array).cloned().unwrap_or_default() {
        match l.get("kind").and_then(Value::as_str) {
            Some("group") => plan.push(json!({ "kind": "group", "label": l.get("label").cloned().unwrap_or(Value::Null), "count": l.get("count").cloned().unwrap_or(Value::Null) })),
            Some("row") => plan.push(json!({ "kind": "row", "index": l.get("ids").and_then(|ids| ids.get(0)).cloned().unwrap_or(Value::Null) })),
            Some("subtotal") => {
                let vals = l.get("vals").and_then(Value::as_array).cloned().unwrap_or_default();
                let mut sums = Map::new();
                for (j, id) in col_ids.iter().enumerate() {
                    if let Some(v) = vals.get(j).filter(|v| v.is_number()) {
                        sums.insert(id.clone(), v.clone());
                    }
                }
                plan.push(json!({ "kind": "subtotal", "label": l.get("cells").and_then(|c| c.get(0)).cloned().unwrap_or(Value::Null), "count": l.get("count").cloned().unwrap_or(Value::Null), "sums": Value::Object(sums) }));
            }
            _ => {}
        }
    }
    let mode = s_layout.get("headings").and_then(|h| h.get("case")).and_then(Value::as_str).unwrap_or("asis").to_string();
    let from_keys = from.as_object().map(|o| o.len()).unwrap_or(0);
    let title = if from.get("title").is_some_and(|v| jv::truthy(Some(v))) {
        laid.get("title").cloned().unwrap_or(Value::Null)
    } else {
        Value::from("")
    };
    let value = json!({
        "laid": laid,
        "from": from,
        "active": from_keys > 0,
        "plan": plan,
        "title": title,
        "groupedBy": laid.get("groupBy").cloned().unwrap_or(Value::Null),
    });
    LaidOut { value, mode }
}

/// `estimateLayout(state, est, standard?)`: the estimate table laid out.
pub fn estimate_layout(state: &Value, est: &Value, standard: Option<&Value>) -> LaidOut {
    let std = match standard {
        Some(s) => s.clone(),
        None => schedule_standard(),
    };
    lay_out(&estimate_table(state, est), &json!({}), &std)
}

/// `sheetLayout(rows, sheetLabel, standard?)`: the quantities by sheet laid out.
pub fn sheet_layout(rows: &Value, sheet_label: &dyn Fn(&str) -> String, standard: Option<&Value>) -> LaidOut {
    let std = match standard {
        Some(s) => s.clone(),
        None => schedule_standard(),
    };
    lay_out(&sheet_table(rows, sheet_label), &json!({}), &std)
}

/// `layoutAnswer(L, sumKeys)`: what the assistant tools add to their answer, or null when no standard is set.
pub fn layout_answer(l: &LaidOut, sums: &Value) -> Value {
    let active = l.value.get("active").and_then(Value::as_bool).unwrap_or(false);
    if !active {
        return Value::Null;
    }
    let from_office: Vec<Value> = l
        .value
        .get("from")
        .and_then(Value::as_object)
        .map(|o| {
            o.keys().map(|k| WORD.iter().find(|(a, _)| *a == k.as_str()).map(|(_, b)| Value::from(*b)).unwrap_or(Value::Null)).collect()
        })
        .unwrap_or_default();
    let sums_obj = sums.as_object().cloned().unwrap_or_default();
    let lines: Vec<Value> = l
        .value
        .get("plan")
        .and_then(Value::as_array)
        .map(|plans| {
            plans
                .iter()
                .map(|p| match p.get("kind").and_then(Value::as_str) {
                    Some("row") => json!({ "kind": "row", "row": p.get("index").cloned().unwrap_or(Value::Null) }),
                    Some("group") => json!({ "kind": "group", "label": p.get("label").cloned().unwrap_or(Value::Null), "rows": p.get("count").cloned().unwrap_or(Value::Null) }),
                    _ => {
                        let mut obj = Map::new();
                        obj.insert("kind".into(), Value::from("subtotal"));
                        obj.insert("label".into(), p.get("label").cloned().unwrap_or(Value::Null));
                        let psums = p.get("sums").and_then(Value::as_object).cloned().unwrap_or_default();
                        for (id, name) in &sums_obj {
                            if let Some(v) = psums.get(id).filter(|v| v.is_number()) {
                                obj.insert(jv::to_string(Some(name)), v.clone());
                            }
                        }
                        Value::Object(obj)
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let title = l
        .value
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| jv::to_string(l.laid().get("title")));
    json!({
        "title": title,
        "groupedBy": l.value.get("groupedBy").cloned().unwrap_or(Value::Null),
        "fromOfficeStandard": from_office,
        "lines": lines,
        "note": "The office standard (Default Policies) lays the table out this way; rows are named by their index in this answer. The job total is unchanged.",
    })
}

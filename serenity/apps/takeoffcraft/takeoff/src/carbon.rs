//! `carbon.js` — embodied carbon and the 5D price table from a takeoff (TakeoffCraft 0.8 EG.14 and EG.17). DOM-free.
//!
//! EG.14: each item's quantity (with waste) is turned into the factor table's basis (m, m², m³, item; kg when the factor
//! has a density and the quantity is a volume) and multiplied by the matching factor row's figures (A1–A3 product
//! stage, A4 transport, A5 site waste, per the modules the person counts). The table is [`crate::carbon_factors`]; the
//! shipped rows are STARTER VALUES (STARTER_LABEL goes beside every figure). Kept in the takeoff's file under an
//! optional key `carbon` (v 1).
//!
//! EG.17: the takeoff's rates as a price table (`cadcraft-price-table` v 1, the file BimCraft's 5D pane reads), one row
//! per priced item.

use crate::carbon_factors::{self, STARTER_LABEL, cell, norm, plain};
use crate::jv::{self, n, s};
use cc_m3d::js::round;
use serde_json::{Map, Value, json};

pub const MODULES: [&str; 3] = ["a1a3", "a4", "a5"];
pub const LIMIT_ROWS: usize = 200;
pub const LIMIT_PICKS: usize = 2000;
pub const PRICE_FORMAT: &str = "cadcraft-price-table";
pub const PRICE_HEADER: [&str; 10] = ["id", "match", "classes", "unit", "density", "mat", "lab", "waste", "source", "note"];

/// A TakeoffCraft unit → the factor table's basis and how many basis units one of it is.
pub fn basis_of(unit: &str) -> Option<(&'static str, f64)> {
    Some(match unit {
        "LF" => ("m", 0.3048),
        "m" => ("m", 1.0),
        "SF" => ("m2", 0.092_903_04),
        "SY" => ("m2", 0.836_127_36),
        "SQ" => ("m2", 9.290_304),
        "ac" => ("m2", 4046.856_422_4),
        "m²" => ("m2", 1.0),
        "ha" => ("m2", 10000.0),
        "EA" => ("item", 1.0),
        "CY" => ("m3", 0.764_554_858),
        "m³" => ("m3", 1.0),
        _ => return None,
    })
}

/// The 5D price table's unit: TakeoffCraft unit → (price-table unit, how many).
pub fn price_unit(unit: &str) -> Option<(&'static str, f64)> {
    Some(match unit {
        "LF" => ("lf", 1.0),
        "m" => ("m", 1.0),
        "SF" => ("sf", 1.0),
        "SY" => ("sf", 1.0 / 9.0),
        "SQ" => ("sf", 1.0 / 100.0),
        "m²" => ("m2", 1.0),
        "EA" => ("item", 1.0),
        "CY" => ("cy", 1.0),
        "m³" => ("m3", 1.0),
        _ => return None,
    })
}

fn id_ok(v: &str) -> bool {
    let b = v.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b.first().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-'))
}

/// `emptyCarbon()`.
pub fn empty_carbon() -> Value {
    let mut m = Map::new();
    m.insert("v".into(), n(1.0));
    m.insert("rows".into(), Value::Array(Vec::new()));
    m.insert("pick".into(), Value::Object(Map::new()));
    m.insert("modules".into(), json!(["a1a3"]));
    Value::Object(m)
}

/// `readCarbon(json)`: None when it is not a carbon record with anything in it.
pub fn read_carbon(json: &Value) -> Option<Value> {
    let o = json.as_object()?;
    if o.get("v").and_then(Value::as_f64) != Some(1.0) {
        return None;
    }
    let mut rows: Vec<Value> = Vec::new();
    if let Some(Value::Array(list)) = o.get("rows") {
        for raw in list.iter().take(LIMIT_ROWS) {
            let (row, _errs) = carbon_factors::clean_row(raw);
            if let Some(row) = row {
                let id = jv::str(row.get("id")).unwrap_or("").to_string();
                if !rows.iter().any(|x| jv::str(x.get("id")) == Some(id.as_str())) {
                    rows.push(row);
                }
            }
        }
    }
    let mut pick: Map<String, Value> = Map::new();
    if let Some(Value::Object(p)) = o.get("pick") {
        for (k, v) in p.iter().take(LIMIT_PICKS) {
            if k.len() > 40 {
                continue;
            }
            if let Some(x) = v.as_str() {
                if x == "none" || id_ok(x) {
                    pick.insert(k.clone(), s(x));
                }
            }
        }
    }
    let mut mods: Vec<String> = Vec::new();
    if let Some(Value::Array(list)) = o.get("modules") {
        for m in list {
            let x = jv::str(Some(m)).unwrap_or("");
            if MODULES.contains(&x) && !mods.iter().any(|y| y == x) {
                mods.push(x.to_string());
            }
        }
    }
    let default_mods = mods.is_empty();
    let final_mods: Vec<String> = if default_mods {
        vec!["a1a3".to_string()]
    } else {
        MODULES.iter().filter(|m| **m == "a1a3" || mods.iter().any(|x| x == *m)).map(|m| (*m).to_string()).collect()
    };
    let used = !rows.is_empty() || !pick.is_empty() || final_mods.iter().map(String::as_str).collect::<Vec<_>>() != ["a1a3"];
    let mut out = Map::new();
    out.insert("v".into(), n(1.0));
    out.insert("rows".into(), Value::Array(rows));
    out.insert("pick".into(), Value::Object(pick));
    out.insert("modules".into(), Value::Array(final_mods.into_iter().map(Value::String).collect()));
    if used { Some(Value::Object(out)) } else { None }
}

/// `writeCarbon(s)` = a deep copy.
pub fn write_carbon(c: &Value) -> Value {
    c.clone()
}

/// The table in force: the starter rows with the person's laid over (each row has `origin`).
pub fn table_of(carbon: Option<&Value>) -> Vec<Value> {
    let user: &[Value] = carbon.and_then(|c| c.get("rows")).and_then(Value::as_array).map_or(&[], Vec::as_slice);
    carbon_factors::merge_table(user)
}

/// The quantity of an est row in the row's basis: the qty, or the reason (unit/noqty).
fn in_basis(r: &Value, row: &Value) -> Result<f64, &'static str> {
    let unit = jv::str(r.get("unit")).unwrap_or("");
    let Some((b_kind, b_mul)) = basis_of(unit) else { return Err("unit") };
    let row_basis = jv::str(row.get("basis")).unwrap_or("");
    let qty_w = jv::num(r.get("qtyW")).unwrap_or(f64::NAN);
    if b_kind == row_basis {
        return Ok(qty_w * b_mul);
    }
    if row_basis == "m2" {
        if let Some(wa) = r.get("wallArea").and_then(Value::as_object) {
            let wu = jv::str(wa.get("unit")).unwrap_or("");
            if let Some((wk, wm)) = basis_of(wu) {
                if wk == "m2" {
                    let qty = jv::num(r.get("qty")).unwrap_or(f64::NAN);
                    let qty_den = if qty == 0.0 || qty.is_nan() { 1.0 } else { qty };
                    return Ok(jv::num(wa.get("value")).unwrap_or(f64::NAN) * (qty_w / qty_den) * wm);
                }
            }
        }
    }
    if row_basis == "kg" && b_kind == "m3" {
        let dens = jv::num(row.get("density")).unwrap_or(0.0);
        if dens > 0.0 {
            return Ok(qty_w * b_mul * dens);
        }
    }
    Err("noqty")
}

/// `calcCarbon(est, items, carbon)` → { lines, left, total, modules, unchecked, label }.
pub fn calc_carbon(est: &Value, items: &[Value], carbon: Option<&Value>) -> Value {
    let modules: Vec<String> = match carbon.and_then(|c| c.get("modules")).and_then(Value::as_array) {
        Some(list) if !list.is_empty() => list.iter().map(|x| jv::to_string(Some(x))).collect(),
        _ => vec!["a1a3".to_string()],
    };
    let rows = table_of(carbon);
    let by_id: Vec<(String, Value)> = rows.iter().map(|r| (jv::str(r.get("id")).unwrap_or("").to_string(), r.clone())).collect();
    let item_of = |id: &str| items.iter().find(|i| jv::str(i.get("id")) == Some(id)).cloned();
    let pick_of = |key: &str| carbon.and_then(|c| c.get("pick")).and_then(Value::as_object).and_then(|p| p.get(key)).cloned();
    let mut lines: Vec<Value> = Vec::new();
    let mut left: Vec<Value> = Vec::new();
    let mut total = 0.0f64;
    let mut unchecked = 0usize;
    if let Some(est_rows) = est.get("rows").and_then(Value::as_array) {
        for r in est_rows {
            let kind = jv::str(r.get("kind")).unwrap_or("");
            if (kind != "item" && kind != "condition") || r.get("error").is_some_and(|e| jv::truthy(Some(e))) {
                continue;
            }
            let qty_w = jv::num(r.get("qtyW")).unwrap_or(f64::NAN);
            if !(qty_w > 0.0) {
                continue;
            }
            let item_id = jv::str(r.get("itemId")).unwrap_or("").to_string();
            let it = item_of(&item_id);
            let r_name = jv::str(r.get("name")).unwrap_or("").to_string();
            let name = if kind == "condition" { format!("{r_name} ({})", jv::str(r.get("type")).unwrap_or("")) } else { r_name.clone() };
            let cond = jv::str(r.get("cond")).unwrap_or("");
            let key = if kind == "condition" { format!("{item_id}#{cond}") } else { item_id.clone() };
            let pick = pick_of(&key);
            if pick.as_ref().and_then(Value::as_str) == Some("none") {
                continue;
            }
            let picked =
                pick.as_ref().and_then(Value::as_str).and_then(|p| by_id.iter().find(|(id, _)| id == p).map(|(_, row)| row.clone()));
            let row = match picked {
                Some(row) => row,
                None => {
                    let nm = it.as_ref().and_then(|i| i.get("name")).and_then(Value::as_str).unwrap_or(&r_name).to_string();
                    carbon_factors::match_row(&rows, "", &nm, "").unwrap_or(Value::Null)
                }
            };
            if row.is_null() {
                left.push(json!({ "itemId": item_id, "key": key, "name": name, "why": "nofactor" }));
                continue;
            }
            let q = match in_basis(r, &row) {
                Ok(x) => x,
                Err(why) => {
                    left.push(json!({ "itemId": item_id, "key": key, "name": name, "why": why,
                        "need": jv::str(row.get("basis")).unwrap_or(""), "row": jv::str(row.get("id")).unwrap_or("") }));
                    continue;
                }
            };
            let a1a3_factor = jv::num(row.get("a1a3")).unwrap_or(f64::NAN);
            let a1a3 = q * a1a3_factor;
            let a4_row = jv::num(row.get("a4"));
            let a5_row = jv::num(row.get("a5"));
            let a4 = if modules.iter().any(|m| m == "a4") && a4_row.is_some_and(f64::is_finite) { q * a4_row.unwrap_or(0.0) } else { 0.0 };
            let a5 = if modules.iter().any(|m| m == "a5") && a5_row.is_some_and(f64::is_finite) { q * a5_row.unwrap_or(0.0) } else { 0.0 };
            let kg = a1a3 + a4 + a5;
            total += kg;
            let checked = row.get("checked") == Some(&Value::Bool(true));
            if !checked {
                unchecked = unchecked.saturating_add(1);
            }
            let auto = !(picked_present(&pick, &by_id));
            let row_name =
                row.get("match").and_then(Value::as_array).and_then(|a| a.first()).map(|x| jv::to_string(Some(x))).unwrap_or_default();
            lines.push(json!({ "itemId": item_id, "key": key, "name": name, "unit": jv::str(r.get("unit")).unwrap_or(""),
                "qty": jv::num(r.get("qty")).map_or(Value::Null, n), "qtyW": n(qty_w), "basis": jv::str(row.get("basis")).unwrap_or(""),
                "row": jv::str(row.get("id")).unwrap_or(""), "rowName": row_name, "a1a3": n(a1a3), "a4": n(a4), "a5": n(a5),
                "kg": n(kg), "auto": auto, "checked": checked }));
        }
    }
    lines.sort_by(|a, b| {
        let ka = jv::num(a.get("kg")).unwrap_or(0.0);
        let kb = jv::num(b.get("kg")).unwrap_or(0.0);
        kb.partial_cmp(&ka).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out = Map::new();
    out.insert("lines".into(), Value::Array(lines));
    out.insert("left".into(), Value::Array(left));
    out.insert("total".into(), n(total));
    out.insert("modules".into(), Value::Array(modules.into_iter().map(Value::String).collect()));
    out.insert("unchecked".into(), n(unchecked as f64));
    out.insert("label".into(), s(STARTER_LABEL));
    Value::Object(out)
}

fn picked_present(pick: &Option<Value>, by_id: &[(String, Value)]) -> bool {
    pick.as_ref().and_then(Value::as_str).is_some_and(|p| by_id.iter().any(|(id, _)| id == p))
}

fn num_text(v: f64) -> String {
    jv::num_str(round(v * 100.0) / 100.0)
}

/// `carbonCsv(res, { head })`: the result lines as CSV, CRLF.
pub fn carbon_csv(res: &Value, head: Option<&[&str]>) -> String {
    let default_head = ["Item", "Quantity", "Unit", "Factor", "kgCO2e"];
    let h: Vec<&str> = head.unwrap_or(&default_head).to_vec();
    let mut out: Vec<String> = vec![h.iter().map(|c| cell(&Value::String((*c).to_string()))).collect::<Vec<_>>().join(",")];
    if let Some(lines) = res.get("lines").and_then(Value::as_array) {
        for l in lines {
            let q = jv::num(l.get("qtyW")).unwrap_or(0.0);
            let kg = jv::num(l.get("kg")).unwrap_or(0.0);
            out.push(
                [
                    cell(l.get("name").unwrap_or(&Value::Null)),
                    num_text(q),
                    cell(l.get("unit").unwrap_or(&Value::Null)),
                    cell(l.get("row").unwrap_or(&Value::Null)),
                    num_text(kg),
                ]
                .join(","),
            );
        }
    }
    format!("{}\r\n", out.join("\r\n"))
}

fn slug(v: &str) -> String {
    let n: String = norm(v).replace(' ', "-");
    let cut = cc_m3d::js::slice16(&n, 56);
    if cut.is_empty() { "item".to_string() } else { cut }
}

/// `priceRows(est, items)`: the takeoff's rates as price-table rows; skipped with why (unit/norate).
pub fn price_rows(est: &Value, items: &[Value]) -> Value {
    let mut rows: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    if let Some(est_rows) = est.get("rows").and_then(Value::as_array) {
        for r in est_rows {
            let kind = jv::str(r.get("kind")).unwrap_or("");
            if (kind != "item" && kind != "condition") || r.get("error").is_some_and(|e| jv::truthy(Some(e))) {
                continue;
            }
            let item_id = jv::str(r.get("itemId")).unwrap_or("");
            let r_name = jv::str(r.get("name")).unwrap_or("").to_string();
            let item_name = items
                .iter()
                .find(|i| jv::str(i.get("id")) == Some(item_id))
                .and_then(|i| i.get("name"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let name = item_name.clone().unwrap_or(r_name);
            let label = if kind == "condition" { format!("{name} {}", jv::str(r.get("type")).unwrap_or("")) } else { name.clone() };
            let unit = jv::str(r.get("unit")).unwrap_or("");
            let Some((u_unit, u_mul)) = price_unit(unit) else {
                skipped.push(json!({ "name": label, "why": "unit" }));
                continue;
            };
            let mat0 = jv::num(r.get("mat")).unwrap_or(0.0) / 10000.0;
            let lab0 = jv::num(r.get("lab")).unwrap_or(0.0) / 10000.0;
            if !(mat0 > 0.0 || lab0 > 0.0) {
                skipped.push(json!({ "name": label, "why": "norate" }));
                continue;
            }
            let mut id = slug(&label);
            let mut k = 2usize;
            while seen.iter().any(|x| *x == id) {
                let base = cc_m3d::js::slice16(&slug(&label), 52);
                id = format!("{base}-{k}");
                k = k.saturating_add(1);
            }
            seen.push(id.clone());
            let norm_name = cc_m3d::js::slice16(&norm(&name), 60);
            let match_kw: Vec<Value> = if norm_name.is_empty() { Vec::new() } else { vec![s(norm_name)] };
            let waste = ((jv::num(r.get("waste")).unwrap_or(0.0) / 10000.0).max(0.0)).min(5.0);
            let mut m = Map::new();
            m.insert("id".into(), s(id));
            m.insert("match".into(), Value::Array(match_kw));
            m.insert("classes".into(), Value::Array(Vec::new()));
            m.insert("unit".into(), s(u_unit));
            m.insert("density".into(), Value::Null);
            m.insert("mat".into(), n(round(mat0 * u_mul * 1e6) / 1e6));
            m.insert("lab".into(), n(round(lab0 * u_mul * 1e6) / 1e6));
            m.insert("waste".into(), n(waste));
            m.insert("source".into(), s("TakeoffCraft rates"));
            m.insert("note".into(), s(""));
            rows.push(Value::Object(m));
        }
    }
    let rows: Vec<Value> = rows.into_iter().filter(|x| x.get("match").and_then(Value::as_array).is_some_and(|a| !a.is_empty())).collect();
    json!({ "rows": Value::Array(rows), "skipped": Value::Array(skipped) })
}

/// `priceTableJson(rows)`.
pub fn price_table_json(rows: &[Value]) -> String {
    let mut top = Map::new();
    top.insert("format".into(), s(PRICE_FORMAT));
    top.insert("version".into(), json!(1));
    top.insert("rows".into(), Value::Array(rows.to_vec()));
    serde_json::to_string_pretty(&Value::Object(top)).unwrap_or_default()
}

/// `priceTableCsv(rows)`.
pub fn price_table_csv(rows: &[Value]) -> String {
    let mut lines: Vec<String> = vec![PRICE_HEADER.join(",")];
    for r in rows {
        let join = |k: &str| match r.get(k) {
            Some(Value::Array(a)) => a.iter().map(plain).collect::<Vec<_>>().join("|"),
            _ => String::new(),
        };
        let dens = match r.get("density") {
            Some(Value::Number(x)) if x.as_f64().is_some_and(f64::is_finite) => plain(r.get("density").unwrap_or(&Value::Null)),
            _ => String::new(),
        };
        let cells = [
            cell(r.get("id").unwrap_or(&Value::Null)),
            cell(&Value::String(join("match"))),
            cell(&Value::String(join("classes"))),
            plain(r.get("unit").unwrap_or(&Value::Null)),
            dens,
            plain(r.get("mat").unwrap_or(&Value::Null)),
            plain(r.get("lab").unwrap_or(&Value::Null)),
            plain(r.get("waste").unwrap_or(&Value::Null)),
            cell(r.get("source").unwrap_or(&Value::Null)),
            cell(r.get("note").unwrap_or(&Value::Null)),
        ];
        lines.push(cells.join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

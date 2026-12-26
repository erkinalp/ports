//! TakeoffCraft for assistants — the app's 0.16 `agents.js` (takeoffSummary, takeoffQuantities, takeoffEstimate,
//! itemsList, addItemsTo, addMarksTo, the CAD helpers, the price/supply/carbon answers) and tools/cli/headless/takeoff.mjs
//! on cc-takeoff: the same answers as the live window.

use cc_takeoff::cad_ui::CountDialog;
use cc_takeoff::estimate_layout;
use cc_takeoff::estimate_signoff;
use cc_takeoff::geom::P;
use cc_takeoff::jv as tkv;
use cc_takeoff::model::{self, QOpts, Takeoff};
use cc_takeoff::{cadcount, cadgeom, cadmarks, carbon, prices, supply, units};
use serde_json::{Map, Value, json};

/// An open takeoff (a validated project and the file it came from).
#[derive(Debug, Clone)]
pub struct TakeoffDoc {
    pub state: Value,
    pub name: String,
    pub warnings: Vec<String>,
}

/// `Math.round(n * 1e4) / 1e4` for finite numbers.
fn r4(n: f64) -> Value {
    if n.is_finite() { cc_cad::num(cc_cad::js::round(n * 1e4) / 1e4) } else { Value::Null }
}

/// `(cents < 0 ? '-' : '') + '$' + (|cents| / 100).toLocaleString('en-US', {min 2, max 2})`.
pub fn money(cents: f64) -> String {
    let neg = if cents < 0.0 { "-" } else { "" };
    let fixed = cc_cad::js::to_fixed(cents.abs() / 100.0, 2);
    let (int, frac) = fixed.split_once('.').unwrap_or((&fixed, "00"));
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && int.len().saturating_sub(i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{neg}${grouped}.{frac}")
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// takeoff.mjs `sheetLabel(key)`.
pub fn sheet_label(state: &Value, key: &str) -> String {
    let (hash, page) = key.split_once(':').unwrap_or((key, ""));
    let files = state.get("files").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let p = cc_cad::js::str_to_number(page);
    let n = if p.is_finite() && p != 0.0 { p } else { 0.0 } + 1.0;
    let n = cc_cad::js::num_to_string(n);
    match files.iter().find(|f| s(f, "hash") == hash) {
        Some(f) => {
            let pages = f.get("pages").and_then(Value::as_f64).filter(|x| *x != 0.0).unwrap_or(1.0);
            if files.len() > 1 || pages > 1.0 { format!("{}, page {n}", s(f, "name")) } else { s(f, "name").to_string() }
        }
        None => format!("Sheet {}, page {n}", hash.chars().take(8).collect::<String>()),
    }
}

/// `{file, ...takeoffSummary(state, sheetLabel), warnings}`.
pub fn summary(t: &TakeoffDoc) -> Value {
    let mut v = summary_with(&t.state, &|k| sheet_label(&t.state, k));
    if let Some(o) = v.as_object_mut() {
        let mut out = Map::new();
        out.insert("file".into(), Value::String(t.name.clone()));
        out.extend(std::mem::take(o));
        out.insert("warnings".into(), json!(t.warnings));
        return Value::Object(out);
    }
    v
}

/// agents.js `itemsList(state)`.
pub fn items_list(state: &Value) -> Value {
    let items: Vec<Value> = state
        .get("items")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .map(|it| {
            let f = |k: &str| it.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let comps: Vec<Value> = it
                .get("components")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .map(|c| json!({"name": c.get("name"), "unit": c.get("unit"), "formula": c.get("formula")}))
                .collect();
            json!({
                "id": it.get("id"), "name": it.get("name"), "type": it.get("type"), "unit": cc_takeoff::units::unit_label(s(it, "unit")),
                "color": it.get("color"), "heightFt": r4(f("heightFt")), "wastePercent": r4(f("waste") / 100.0),
                "materialPerUnit": cc_takeoff::units::format_rate(f("mat")), "laborPerUnit": cc_takeoff::units::format_rate(f("lab")), "components": comps,
            })
        })
        .collect();
    Value::Array(items)
}

/// agents.js `takeoffSummary(state, sheetLabel)`.
pub fn summary_with(st: &Value, label: &dyn Fn(&str) -> String) -> Value {
    let q = model::quantities(st, &QOpts::default());
    let unscaled: f64 = q.list.iter().map(|(_, x)| x.unscaled).sum();
    let arr = |k: &str| st.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let files: Vec<Value> =
        arr("files").iter().map(|f| json!({"name": f.get("name"), "pages": f.get("pages"), "sha256": f.get("hash")})).collect();
    let scaled: Vec<Value> = st
        .get("sheets")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter(|(_, v)| v.get("scale").is_some_and(|x| cc_cad::js::truthy(Some(x))))
                .map(|(k, v)| {
                    let sc = &v["scale"];
                    let sc_label = sc
                        .get("label")
                        .filter(|x| cc_cad::js::truthy(Some(x)))
                        .or_else(|| sc.get("preset").filter(|x| cc_cad::js::truthy(Some(x))))
                        .cloned();
                    json!({"sheet": label(k), "scale": sc_label})
                })
                .collect()
        })
        .unwrap_or_default();
    let areas: Vec<Value> = arr("areas").iter().map(|a| a.get("name").cloned().unwrap_or(Value::Null)).collect();
    json!({
        "name": st.get("name"), "items": arr("items").len(), "marks": arr("marks").len(), "files": files,
        "scaledSheets": scaled, "unscaledMarks": unscaled, "bidAreas": areas,
    })
}

/// agents.js `takeoffQuantities(state, sheetLabel, {by})` with takeoff.mjs's sheet labels.
pub fn quantities(t: &TakeoffDoc, by: &str) -> Value {
    quantities_with(&t.state, &|k| sheet_label(&t.state, k), by)
}

/// agents.js `takeoffQuantities(state, sheetLabel, {by})`.
pub fn quantities_with(st: &Value, sheet_label: &dyn Fn(&str) -> String, by: &str) -> Value {
    let q = model::quantities(st, &QOpts::default());
    if by == "sheet" {
        let sb = model::sheet_breakdown(st, &q);
        let rows: Vec<Value> = sb
            .iter()
            .map(|r| {
                json!({"sheet": sheet_label(s(r, "sheet")), "item": r.get("name"), "quantity": r4(r.get("qty").and_then(Value::as_f64).unwrap_or(f64::NAN)),
                    "unit": r.get("unit"), "marks": r.get("marks")})
            })
            .collect();
        // 0.10 BK.149: the office standard on what the tools answer (only when one is set)
        let lay = estimate_layout::sheet_layout(&Value::Array(sb), sheet_label, None);
        let answer = estimate_layout::layout_answer(&lay, &json!({"marks": "marks"}));
        let mut out = Map::new();
        out.insert("rows".into(), Value::Array(rows));
        if !answer.is_null() {
            out.insert("layout".into(), answer);
        }
        return Value::Object(out);
    }
    let items: Vec<Value> = st
        .get("items")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .map(|it| {
            let id = s(it, "id");
            let ty = s(it, "type");
            let mut o = Map::new();
            o.insert("id".into(), json!(id));
            o.insert("name".into(), it.get("name").cloned().unwrap_or(Value::Null));
            o.insert("type".into(), json!(ty));
            o.insert("unit".into(), json!(cc_takeoff::units::unit_label(s(it, "unit"))));
            match q.get(id) {
                Some(t) => {
                    o.insert("quantity".into(), r4(model::item_qty(it, &t.tot)));
                    o.insert("marks".into(), cc_cad::num(t.tot.marks));
                    o.insert("unscaledMarks".into(), cc_cad::num(t.unscaled));
                    o.insert("sheets".into(), json!(t.by_sheet.iter().map(|(k, _)| sheet_label(k)).collect::<Vec<_>>()));
                    if ty == "area" {
                        o.insert("perimeterFt".into(), r4(t.tot.perimeter_ft));
                    }
                }
                None => {
                    o.insert("quantity".into(), r4(0.0));
                }
            }
            let h = it.get("heightFt").and_then(Value::as_f64).unwrap_or(0.0);
            if ty == "linear" && h > 0.0 {
                o.insert("heightFt".into(), r4(h));
            }
            Value::Object(o)
        })
        .collect();
    json!({"items": items})
}

/// agents.js `takeoffEstimate(state)`.
pub fn estimate(t: &TakeoffDoc) -> Value {
    estimate_of(&t.state)
}

/// agents.js `takeoffEstimate(state)`.
pub fn estimate_of(state: &Value) -> Value {
    let e = model::estimate_all(state);
    let e_json = e.to_json();
    let rate = |r: &Value, k: &str| units::format_rate(r.get(k).and_then(Value::as_f64).unwrap_or(0.0));
    let mut rows: Vec<Value> = e
        .rows
        .iter()
        .map(|r| {
            let f = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            if r.get("error").is_some_and(|x| cc_cad::js::truthy(Some(x))) {
                return json!({"kind": r.get("kind"), "name": r.get("name"), "unit": r.get("unit"), "formula": r.get("formula"), "error": r.get("error")});
            }
            let mut o = Map::new();
            for k in ["kind", "name", "unit"] {
                o.insert(k.into(), r.get(k).cloned().unwrap_or(Value::Null));
            }
            if let Some(fm) = r.get("formula").filter(|x| cc_cad::js::truthy(Some(x))) {
                o.insert("formula".into(), fm.clone());
            }
            o.insert("quantity".into(), r4(f("qty")));
            o.insert("wastePercent".into(), r4(f("waste") / 100.0));
            o.insert("quantityWithWaste".into(), r4(f("qtyW")));
            o.insert("materialPerUnit".into(), json!(rate(r, "mat")));
            o.insert("laborPerUnit".into(), json!(rate(r, "lab")));
            o.insert("materialCents".into(), r.get("matExt").cloned().unwrap_or(Value::Null));
            o.insert("laborCents".into(), r.get("labExt").cloned().unwrap_or(Value::Null));
            o.insert("totalCents".into(), r.get("total").cloned().unwrap_or(Value::Null));
            o.insert("total".into(), json!(money(f("total"))));
            if let Some(u) = r.get("unscaled").filter(|x| cc_cad::js::truthy(Some(x))) {
                o.insert("unscaledMarks".into(), u.clone());
            }
            if r.get("noRate").is_some_and(|x| cc_cad::js::truthy(Some(x))) {
                o.insert("missingRate".into(), Value::Bool(true));
            }
            Value::Object(o)
        })
        .collect();
    // 0.10 BK.142: every line names the marks its figures came from (marks_select shows them); a component's are its item's
    let marks_of: Vec<(String, Vec<Value>)> = {
        let mut m: Vec<(String, Vec<Value>)> = Vec::new();
        for mk in state.get("marks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            let item = tkv::to_string(mk.get("item"));
            let id = mk.get("id").cloned().unwrap_or(Value::Null);
            match m.iter_mut().find(|x| x.0 == item) {
                Some(x) => x.1.push(id),
                None => m.push((item, vec![id])),
            }
        }
        m
    };
    for (i, r) in e.rows.iter().enumerate() {
        let ids: Vec<Value> = marks_of
            .iter()
            .find(|x| Some(x.0.as_str()) == tkv::str(r.get("itemId")))
            .map(|x| x.1.iter().take(200).cloned().collect())
            .unwrap_or_default();
        if let Some(o) = rows.get_mut(i).and_then(Value::as_object_mut) {
            o.insert("itemId".into(), r.get("itemId").cloned().unwrap_or(Value::Null));
            o.insert(
                "markCount".into(),
                json!(marks_of.iter().find(|x| Some(x.0.as_str()) == tkv::str(r.get("itemId"))).map_or(0, |x| x.1.len())),
            );
            o.insert("marks".into(), Value::Array(ids));
        }
    }
    // 0.10 BK.62: the lines with a quantity and no rate, and the person's sign-off (only while it holds for these figures)
    let missing: Vec<Value> = estimate_signoff::missing_rates(&e_json)
        .iter()
        .map(|x| {
            json!({"kind": x.get("kind"), "name": x.get("name"), "unit": x.get("unit"),
                "quantity": r4(x.get("qty").and_then(Value::as_f64).unwrap_or(f64::NAN))})
        })
        .collect();
    let missing_count = missing.len();
    let so = state.get("signoff").filter(|x| cc_cad::js::truthy(Some(x))).filter(|_| estimate_signoff::signoff_holds(state));
    let signoff = match so {
        Some(so) => {
            let mut o = Map::new();
            o.insert("signedOff".into(), Value::Bool(true));
            o.insert("by".into(), so.get("by").cloned().unwrap_or(Value::Null));
            if let Some(role) = so.get("role").filter(|v| cc_cad::js::truthy(Some(v))) {
                o.insert("role".into(), role.clone());
            }
            o.insert("at".into(), so.get("at").cloned().unwrap_or(Value::Null));
            let total = so.get("total").and_then(Value::as_f64).unwrap_or(f64::NAN);
            o.insert("totalCents".into(), so.get("total").cloned().unwrap_or(Value::Null));
            o.insert("total".into(), json!(money(total)));
            o.insert("linesWithNoRateWhenSigned".into(), so.get("missing").cloned().unwrap_or(Value::Null));
            Value::Object(o)
        }
        None => json!({"signedOff": false}),
    };
    // MW.446: the hand-over state is readable; only a person hands over (Quantities › Hand over), no tool does
    let handover = match state.get("handover").filter(|v| cc_cad::js::truthy(Some(v))) {
        Some(h) => {
            let seal_ok = h.get("sealOk").and_then(Value::as_bool).unwrap_or_else(|| {
                let seal = h.get("seal").and_then(Value::as_str);
                let print = h.get("signoff").and_then(|s| s.get("print")).and_then(Value::as_str);
                seal.is_some() && seal == print && estimate_signoff::signoff_holds(state)
            });
            json!({"handedOver": true, "readOnly": true, "by": h.get("by"), "at": h.get("at"),
                "sealIntact": seal_ok, "review": h.get("review")})
        }
        None => {
            let mut o = Map::new();
            o.insert("handedOver".into(), Value::Bool(false));
            if let Some(c) = state.get("copyOf").filter(|v| cc_cad::js::truthy(Some(v))) {
                o.insert("workingCopyOf".into(), json!({"by": c.get("by"), "at": c.get("at")}));
            }
            Value::Object(o)
        }
    };
    let mut out = Map::new();
    out.insert("rows".into(), Value::Array(rows));
    out.insert("materialCents".into(), cc_cad::num(e.mat_total));
    out.insert("laborCents".into(), cc_cad::num(e.lab_total));
    out.insert("totalCents".into(), cc_cad::num(e.total));
    out.insert("total".into(), json!(money(e.total)));
    out.insert("errors".into(), cc_cad::num(e.errors));
    out.insert("unscaledMarks".into(), cc_cad::num(e.unscaled));
    out.insert("incomplete".into(), Value::Bool(e.incomplete));
    out.insert("missingRates".into(), Value::Array(missing));
    out.insert("missingRateCount".into(), json!(missing_count));
    // 0.10 BK.149: the office standard on what the tools answer (only when one is set)
    let lay = estimate_layout::estimate_layout(state, &e_json, None);
    let answer = estimate_layout::layout_answer(&lay, &json!({"mat": "materialCents", "lab": "laborCents", "total": "totalCents"}));
    if !answer.is_null() {
        out.insert("layout".into(), answer);
    }
    out.insert("signoff".into(), signoff);
    out.insert(
        "signoffNote".into(),
        json!("Only a person signs an estimate off, in TakeoffCraft (Quantities › Sign off the estimate). No tool signs. Any change to a quantity, a rate or a line clears the sign-off."),
    );
    out.insert("handover".into(), handover);
    Value::Object(out)
}

/// takeoff.mjs `export(kind)`: a CSV (with the BOM, as the app writes it) or the XLSX workbook.
pub fn export(t: &TakeoffDoc, kind: &str, now_ms: f64) -> Result<Vec<u8>, String> {
    match kind {
        "csv" => {
            let e = model::base_estimate(&t.state);
            Ok(format!("\u{feff}{}", cc_io_takeoff::export::estimate_csv(&t.state, &e)).into_bytes())
        }
        "xlsx" => {
            let label = |k: &str| sheet_label(&t.state, k);
            let stamp = cc_io_takeoff::xlsx::Stamp::from_ms(now_ms);
            let local = cc_io_takeoff::xlsx::Stamp::local(now_ms, cc_clock::Zone::System);
            Ok(cc_io_takeoff::export::estimate_xlsx(&t.state, &label, true, &stamp, &local))
        }
        _ => Err("Exports: csv, xlsx.".into()),
    }
}

/// estimate-signoff-ui.js `estimateTsv`: the estimate CSV as tab-separated text, for pasting into a spreadsheet.
pub fn estimate_tsv(state: &Value) -> String {
    let est = model::base_estimate(state);
    let csv = cc_io_takeoff::export::estimate_csv(state, &est);
    let lines: Vec<String> = cc_takeoff::library::parse_csv(&csv)
        .into_iter()
        .map(|row| row.iter().map(|c| c.replace(['\t', '\r', '\n'], " ")).collect::<Vec<_>>().join("\t"))
        .collect();
    format!("{}\n", lines.join("\n"))
}

/// agents.js `takeoff_export` with `format: "sheets"`: the estimate as tab-separated text (at most 200000 UTF-16 units).
pub fn export_sheets(state: &Value) -> Value {
    let text = estimate_tsv(state);
    json!({
        "exported": "sheets", "text": cc_m3d::js::slice16(&text, 200000),
        "how": "Open a Google Sheet (sheets.new makes an empty one in the person's own account), click cell A1 and paste this text. Nothing was sent to Google.",
    })
}

fn truthy(v: Option<&Value>) -> bool {
    cc_cad::js::truthy(v)
}

/// The sheet's scale record in the takeoff's state (`model.scaleOf(key)`).
fn state_scale<'a>(state: &'a Value, key: &str) -> Option<&'a Value> {
    state.get("sheets").and_then(|s| s.get(key)).and_then(|s| s.get("scale")).filter(|s| truthy(Some(s)))
}

/// `model.state.items.find((i) => i.id === item || i.name.toLowerCase() === String(item).toLowerCase())`.
fn find_item<'a>(state: &'a Value, item: &str) -> Option<&'a Value> {
    let want = item.to_lowercase();
    let list = state.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    list.iter()
        .find(|i| tkv::str(i.get("id")) == Some(item))
        .or_else(|| list.iter().find(|i| tkv::to_string(i.get("name")).to_lowercase() == want))
}

/// agents.js `addItemsTo`'s list: items as the assistant gives them → the fields `model.addItems` takes (rates in
/// 1/10000 of a dollar per unit, waste in basis points, the unit checked against the item's type).
pub fn items_for_add(items: &[Value]) -> Result<Vec<Value>, String> {
    // UNITS_FOR in units.js (the reference's list, which carries SQ/ac/ha too)
    let units_for = |ty: &str| -> &'static [&'static str] {
        match ty {
            "linear" => &["LF", "m"],
            "area" => &["SF", "SY", "SQ", "ac", "m²", "ha"],
            "count" => &["EA"],
            _ => &["LS", "EA", "CY", "m³", "lb", "TON", "kg", "t", "LF", "m", "SF", "SY", "SQ", "ac", "m²", "ha"],
        }
    };
    let mut list: Vec<Value> = Vec::new();
    for x in items {
        let name = tkv::to_string(x.get("name"));
        let ty0 = tkv::str(x.get("type")).unwrap_or("");
        let Some(ty) = model::TYPES.iter().find(|t| **t == ty0).copied() else {
            return Err(format!("Item \"{name}\": type is {}.", model::TYPES.join(", ")));
        };
        let unit = x.get("unit").and_then(Value::as_str).filter(|u| !u.is_empty());
        if let Some(u) = unit
            && !units_for(ty).contains(&u)
        {
            return Err(format!("Item \"{name}\": a {ty} item's unit is {}.", units_for(ty).join(", ")));
        }
        let rate = |v: Option<&Value>, what: &str| -> Result<f64, String> {
            match v {
                None => Ok(0.0),
                Some(v) => {
                    let text = cc_cad::js::to_js_string(v);
                    units::parse_rate(&text).map_err(|e| format!("Item \"{name}\": {what} {e}"))
                }
            }
        };
        let waste = match x.get("waste") {
            None => 0.0,
            Some(v) => {
                let text = cc_cad::js::to_js_string(v);
                units::parse_percent(&text).map_err(|e| format!("Item \"{name}\": waste {e}"))?
            }
        };
        let mat = rate(x.get("material"), "material")?;
        let lab = rate(x.get("labor"), "labor")?;
        let mut o = Map::new();
        o.insert("name".into(), x.get("name").cloned().unwrap_or(Value::Null));
        o.insert("type".into(), json!(ty));
        if let Some(u) = unit {
            o.insert("unit".into(), json!(u));
        }
        if let Some(c) = x.get("color").filter(|c| truthy(Some(c))) {
            o.insert("color".into(), c.clone());
        }
        if let Some(h) = x.get("heightFt").and_then(Value::as_f64).filter(|h| h.is_finite()) {
            o.insert("heightFt".into(), cc_cad::num(h));
        }
        o.insert("waste".into(), cc_cad::num(waste));
        o.insert("mat".into(), cc_cad::num(mat));
        o.insert("lab".into(), cc_cad::num(lab));
        list.push(Value::Object(o));
    }
    Ok(list)
}

/// agents.js `addItemsTo(model, items)`: items as the assistant gives them → ONE undo step → `{ ids, undo }`.
pub fn add_items_to(tk: &mut Takeoff, items: &[Value]) -> Result<Value, String> {
    let list = items_for_add(items)?;
    let label = format!("Assistant: add {} {}", list.len(), if list.len() == 1 { "item" } else { "items" });
    let ids = tk.add_items(&list, Some(&label))?;
    Ok(json!({"ids": ids, "undo": label}))
}

/// agents.js `addMarksTo(model, { item, sheet, marks, units }, box)`: marks of one item on one sheet → ONE undo step.
pub fn add_marks_to(
    tk: &mut Takeoff,
    item: &str,
    sheet_key: &str,
    marks: &[Value],
    units_arg: &str,
    view: Option<[f64; 4]>,
) -> Result<Value, String> {
    let state = &tk.state;
    let it = find_item(state, item).cloned().ok_or_else(|| format!("There is no item \"{item}\" (items_list shows them)."))?;
    let ty = tkv::to_string(it.get("type"));
    if ty == "fixed" {
        return Err(format!("{} is a fixed (lump sum) item: it takes no marks.", tkv::to_string(it.get("name"))));
    }
    if ty != "count" && state_scale(state, sheet_key).is_none() {
        return Err("That sheet has no scale yet: the person calibrates it (or picks a preset) first, then lengths and areas count.".into());
    }
    let box_ = match view {
        Some(v) => v,
        None if units_arg == "fraction" => {
            return Err("This sheet's page box is not known here: give the points in PDF points (units \"pt\").".into());
        }
        None => [0.0; 4],
    };
    let map_pt = |p: &Value| -> Value {
        let x = p.get(0).and_then(Value::as_f64);
        let y = p.get(1).and_then(Value::as_f64);
        let (px, py) = if units_arg == "fraction" {
            (box_[0] + x.unwrap_or(f64::NAN) * (box_[2] - box_[0]), box_[1] + y.unwrap_or(f64::NAN) * (box_[3] - box_[1]))
        } else {
            (x.unwrap_or(f64::NAN), y.unwrap_or(f64::NAN))
        };
        json!({"x": cc_cad::num(px), "y": cc_cad::num(py)})
    };
    let mut list: Vec<Value> = Vec::new();
    for (i, m) in marks.iter().enumerate() {
        let pts_in = m.get("pts").and_then(Value::as_array).cloned().unwrap_or_default();
        let pts: Vec<Value> = pts_in.iter().map(map_pt).collect();
        if ty == "count" {
            for p in &pts {
                list.push(json!({"sheet": sheet_key, "pts": [p]}));
            }
            continue;
        }
        if ty == "linear" && pts.len() < 2 {
            return Err(format!("Mark {}: a run needs two points at least.", i.saturating_add(1)));
        }
        if ty == "area" {
            let ps: Vec<P> = pts
                .iter()
                .map(|p| {
                    P::new(p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN))
                })
                .collect();
            if let Some(why) = cc_takeoff::geom::outline_problem(&ps, "area") {
                return Err(format!("Mark {}: {why}", i.saturating_add(1)));
            }
        }
        let mut o = Map::new();
        o.insert("sheet".into(), json!(sheet_key));
        o.insert("pts".into(), Value::Array(pts));
        if ty == "area"
            && let Some(hs) = m.get("holes").filter(|h| truthy(Some(h)))
        {
            let holes: Vec<Value> = hs
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .map(|h| {
                    let pts: Vec<Value> = h.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().map(map_pt).collect();
                    Value::Array(pts)
                })
                .collect();
            o.insert("holes".into(), Value::Array(holes));
        }
        list.push(Value::Object(o));
    }
    let label = format!("Assistant: add {} {ty} {}", list.len(), if list.len() == 1 { "mark" } else { "marks" });
    let item_id = tkv::to_string(it.get("id"));
    let ids = tk.add_marks(&item_id, &list, Some(&label), None)?;
    Ok(json!({"ids": ids, "item": it.get("name"), "undo": label}))
}

/// agents.js `drawingScales(set, model)`: the scales a drawing gives its sheets, for the sheets that have none yet.
pub fn drawing_scales(set: &Value, state: &Value) -> Value {
    cc_takeoff::cad_ui::drawing_scales(set, state)
}

/// agents.js `cadSheetRows(set, model)`: the drawing's sheets as the assistant sees them.
pub fn cad_sheet_rows(set: &Value, state: &Value) -> Vec<Value> {
    let hash = tkv::to_string(set.get("hash"));
    let file = tkv::to_string(set.get("name"));
    let marks = state.get("marks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let sheets = set.get("cad").and_then(|c| c.get("sheets")).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    sheets
        .iter()
        .map(|sh| {
            let index = sh.get("index").and_then(Value::as_f64).unwrap_or(0.0);
            let key = model::sheet_key(&hash, index);
            let sc = state_scale(state, &key);
            let mut o = Map::new();
            o.insert("key".into(), json!(key));
            o.insert("sheet".into(), sh.get("name").cloned().unwrap_or(Value::Null));
            o.insert("kind".into(), sh.get("kind").cloned().unwrap_or(Value::Null));
            o.insert("file".into(), json!(file));
            let scale = match sc {
                Some(sc) => {
                    let label = sc.get("label").and_then(Value::as_str).filter(|s| !s.is_empty());
                    let preset = sc.get("preset").and_then(Value::as_str).filter(|s| !s.is_empty());
                    label.map(Value::from).or_else(|| preset.map(Value::from)).unwrap_or_else(|| Value::from("scaled"))
                }
                None => Value::Null,
            };
            o.insert("scale".into(), scale);
            if sc.is_none() {
                let note = tkv::str(sh.get("note")).filter(|n| !n.is_empty()).map_or_else(|| "not set".to_string(), str::to_string);
                o.insert("noScale".into(), json!(note));
            }
            o.insert("viewports".into(), json!(sh.get("viewports").and_then(Value::as_array).map_or(0, Vec::len)));
            o.insert("marks".into(), json!(marks.iter().filter(|m| tkv::str(m.get("sheet")) == Some(key.as_str())).count()));
            Value::Object(o)
        })
        .collect()
}

/// A drawing's sheet the assistant named (agents.js `findSheet` + `cadSheet`).
fn cad_sheet_arg<'a>(
    sheets: &'a [LiveSheet],
    current: Option<&str>,
    cad_sets: &'a [Value],
    q: &Value,
) -> Result<(&'a LiveSheet, &'a Value, usize), String> {
    let sh = find_sheet(sheets, current, q)?;
    let (hash, idx) = sh.key.split_once(':').unwrap_or((sh.key.as_str(), ""));
    let set = cad_sets.iter().find(|f| tkv::str(f.get("hash")) == Some(hash)).ok_or_else(|| {
        format!(
            "{} is a PDF page: these tools count and measure on the sheets of a DWG or DXF drawing (open one in TakeoffCraft).",
            sh.title
        )
    })?;
    let i = idx.parse::<usize>().unwrap_or(0);
    Ok((sh, set, i))
}

/// agents.js `runCount(set, i, q)`: a query as the assistant gave it → cadcount.js's call and its answer.
struct CountRun {
    kind: &'static str,
    what: String,
    r: Value,
}
fn run_count(set: &Value, i: usize, q: &Value) -> Result<CountRun, String> {
    let scope = q.get("scope").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("sheet");
    let block = q.get("block").filter(|v| truthy(Some(v)));
    let text = q.get("text").filter(|v| truthy(Some(v)));
    let layer = q.get("layer").filter(|v| truthy(Some(v)));
    let ty = q.get("type").filter(|v| truthy(Some(v)));
    let hidden = q.get("hidden").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("skip");
    let mut ix = CountDialog::index(set);
    let refs = CountDialog::refs(set, &ix, i, scope);
    if let Some(b) = block {
        let names: Vec<Value> = match b {
            Value::Array(a) => a.clone(),
            other => vec![other.clone()],
        };
        let what = names.iter().map(|v| tkv::to_string(Some(v))).collect::<Vec<_>>().join(", ");
        let mut query = Map::new();
        query.insert("names".into(), Value::Array(names));
        if let Some(st) = q.get("state") {
            query.insert("variant".into(), st.clone());
        }
        let nested = q.get("nested").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("all");
        query.insert("nested".into(), json!(nested));
        query.insert("layers".into(), layer.map_or(Value::Null, |l| json!([l])));
        query.insert("hidden".into(), json!(hidden));
        let r = cadcount::count_blocks(&ix, &refs, &Value::Object(query));
        return Ok(CountRun { kind: "block", what, r });
    }
    if let Some(t) = text {
        let what = tkv::to_string(Some(t));
        let mode = q.get("mode").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("exact");
        let query = json!({
            "text": what, "mode": mode,
            "attribute": q.get("attribute").filter(|v| truthy(Some(v))).cloned().unwrap_or(Value::Null),
            "layers": layer.map_or(Value::Null, |l| json!([l])), "hidden": hidden,
        });
        let r = cadcount::count_texts(&ix, &refs, &query);
        return Ok(CountRun { kind: "text", what, r });
    }
    if layer.is_some() || ty.is_some() {
        let what =
            [layer, ty].iter().filter_map(|v| v.map(|x| tkv::to_string(Some(x)))).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        let query = json!({
            "layer": layer.cloned().unwrap_or(Value::Null), "type": ty.cloned().unwrap_or(Value::Null), "hidden": hidden,
        });
        let r = cadcount::count_shapes(&mut ix, &refs, &query);
        return Ok(CountRun { kind: "shape", what, r });
    }
    Err("Say what to count: block (names), text, or layer and/or type (shapes).".into())
}

/// agents.js `cadCatalog(set, i, scope)`: what a person can count on a sheet (or in the whole drawing).
pub fn cad_catalog(set: &Value, i: usize, scope: &str) -> Value {
    let ix = CountDialog::index(set);
    let refs = CountDialog::refs(set, &ix, i, scope);
    let c = cadcount::catalog(&ix, &refs);
    let top = |k: &str, n: usize| -> Vec<Value> {
        c.get(k).and_then(Value::as_array).map(|a| a.iter().take(n).cloned().collect()).unwrap_or_default()
    };
    let blocks: Vec<Value> = top("blocks", 500)
        .iter()
        .map(|b| {
            let mut o = Map::new();
            o.insert("name".into(), b.get("name").cloned().unwrap_or(Value::Null));
            o.insert("count".into(), b.get("count").cloned().unwrap_or(Value::Null));
            o.insert("top".into(), b.get("top").cloned().unwrap_or(Value::Null));
            o.insert("nested".into(), b.get("nested").cloned().unwrap_or(Value::Null));
            if truthy(b.get("dynamic")) {
                o.insert("states".into(), b.get("variants").cloned().unwrap_or_else(|| Value::Array(Vec::new())));
            }
            let layers: Vec<Value> =
                b.get("layers").and_then(Value::as_array).map(|a| a.iter().take(10).cloned().collect()).unwrap_or_default();
            o.insert("layers".into(), Value::Array(layers));
            Value::Object(o)
        })
        .collect();
    let layers: Vec<Value> = top("layers", 500)
        .iter()
        .map(|l| json!({"name": l.get("name"), "count": l.get("count"), "hidden": truthy(l.get("hidden"))}))
        .collect();
    let mut out = Map::new();
    out.insert("scope".into(), json!(scope));
    out.insert("blocks".into(), Value::Array(blocks));
    out.insert("shapes".into(), Value::Array(top("shapes", 500)));
    out.insert("layers".into(), Value::Array(layers));
    out.insert("texts".into(), Value::Array(top("texts", 300)));
    out.insert("attributes".into(), Value::Array(top("attributes", 300)));
    Value::Object(out)
}

/// agents.js `cadCount(set, i, q)`: the total, by dynamic state and by layer, what hidden layers left out.
pub fn cad_count(set: &Value, i: usize, q: &Value) -> Result<Value, String> {
    let run = run_count(set, i, q)?;
    let scope = q.get("scope").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("sheet");
    let r = &run.r;
    let mut o = Map::new();
    o.insert("kind".into(), json!(run.kind));
    o.insert("scope".into(), json!(scope));
    o.insert("total".into(), r.get("total").cloned().unwrap_or_else(|| json!(0)));
    o.insert("hiddenSkipped".into(), r.get("hiddenSkipped").cloned().unwrap_or_else(|| json!(0)));
    // FX.1124: symbols drawn inside the drawing's legend box are samples, not objects; cadcount.js counted them out
    o.insert("legendSkipped".into(), json!(r.get("legendSkipped").and_then(Value::as_f64).unwrap_or(0.0)));
    if r.get("byVariant").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        o.insert("byState".into(), r.get("byVariant").cloned().unwrap_or_else(|| Value::Array(Vec::new())));
    }
    if let Some(bl) = r.get("byLayer").and_then(Value::as_array) {
        o.insert("byLayer".into(), Value::Array(bl.iter().take(50).cloned().collect()));
    }
    Ok(Value::Object(o))
}

/// agents.js `cadCountAdd(model, set, i, q, { item, name })`: count and add a mark per object found: ONE undo step.
pub fn cad_count_add(tk: &mut Takeoff, set: &Value, i: usize, q: &Value, item: Option<&str>, name: &str) -> Result<Value, String> {
    let run = run_count(set, i, q)?;
    let it: Option<Value> = match item {
        Some(arg) => {
            let found = find_item(&tk.state, arg).cloned().ok_or_else(|| format!("There is no item \"{arg}\" (items_list shows them)."))?;
            Some(found)
        }
        None => None,
    };
    let existing: Vec<Value> = match &it {
        Some(it) => {
            let id = tkv::to_string(it.get("id"));
            tk.state
                .get("marks")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .filter(|m| tkv::str(m.get("item")) == Some(id.as_str()) && tkv::str(m.get("kind")) == Some("count"))
                .cloned()
                .collect()
        }
        None => Vec::new(),
    };
    let scope = q.get("scope").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("sheet");
    let found = run.r.get("found").and_then(Value::as_array).cloned().unwrap_or_default();
    let plan = cadmarks::plan_marks(set, i, scope, &found, &existing, 0.25);
    let list = plan.get("list").and_then(Value::as_array).cloned().unwrap_or_default();
    let what = if name.is_empty() { run.what.as_str() } else { name };
    let label = format!("Assistant: count {} {what}", list.len());
    let it_id = it.as_ref().and_then(|x| tkv::str(x.get("id"))).map(str::to_string);
    let create = if it_id.is_none() {
        let nm = if name.is_empty() { if run.what.is_empty() { "Count".to_string() } else { run.what.clone() } } else { name.to_string() };
        let mut o = Map::new();
        o.insert("name".into(), json!(nm));
        o.insert("type".into(), json!("count"));
        Some(o)
    } else {
        None
    };
    let out = tk.add_counted(it_id.as_deref(), create.as_ref(), &list, &label)?;
    let mut o = Map::new();
    o.insert("item".into(), out.get("item").cloned().unwrap_or(Value::Null));
    o.insert("found".into(), run.r.get("total").cloned().unwrap_or_else(|| json!(0)));
    o.insert("added".into(), json!(list.len()));
    o.insert("alreadyCounted".into(), plan.get("already").cloned().unwrap_or_else(|| json!(0)));
    o.insert("stacked".into(), plan.get("stacked").cloned().unwrap_or_else(|| json!(0)));
    o.insert("unplaced".into(), plan.get("unplaced").cloned().unwrap_or_else(|| json!(0)));
    o.insert("hiddenSkipped".into(), run.r.get("hiddenSkipped").cloned().unwrap_or_else(|| json!(0)));
    if !list.is_empty() {
        o.insert("undo".into(), json!(label));
    }
    Ok(Value::Object(o))
}

/// agents.js `cadMeasure(model, set, i, { item, layers, types, handles })`: measure from the drawing's own geometry.
pub fn cad_measure(tk: &mut Takeoff, set: &Value, i: usize, args: &Value) -> Result<Value, String> {
    let item_arg = args.get("item").and_then(Value::as_str).unwrap_or("");
    let it = find_item(&tk.state, item_arg)
        .cloned()
        .ok_or_else(|| format!("There is no item \"{item_arg}\" (items_list shows them; items_add makes one)."))?;
    let ty = tkv::to_string(it.get("type"));
    if ty != "linear" && ty != "area" {
        return Err(format!(
            "{} is a {ty} item: measuring from geometry takes a linear or an area item (count with cad_count_add).",
            tkv::to_string(it.get("name"))
        ));
    }
    let key = model::sheet_key(&tkv::to_string(set.get("hash")), i as f64);
    if state_scale(&tk.state, &key).is_none() {
        return Err("That sheet has no scale: the drawing gives it none (no units or no viewport). The person sets one (Calibrate or a preset) first; lengths and areas are never counted as zero.".into());
    }
    let g = cadgeom::collect_geometry(set, i);
    let items = g.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let set_of = |k: &str, upper: bool| -> Vec<String> {
        args.get(k)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| {
                        let s = cc_cad::js::to_js_string(x);
                        if upper { s.to_uppercase() } else { s.to_lowercase() }
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let lset = set_of("layers", false);
    let tset = set_of("types", true);
    let hset = set_of("handles", true);
    let picked: Vec<Value> = items
        .iter()
        .filter(|x| {
            let ok_l = lset.is_empty() || lset.iter().any(|l| *l == tkv::to_string(x.get("layer")).to_lowercase());
            let ok_t = tset.is_empty() || tset.iter().any(|t| *t == tkv::to_string(x.get("type")));
            let ok_h = hset.is_empty() || hset.iter().any(|h| *h == tkv::to_string(x.get("handle")).to_uppercase());
            ok_l && ok_t && ok_h
        })
        .cloned()
        .collect();
    if picked.is_empty() {
        return Err(format!("Nothing measurable on that sheet matches ({} measurable objects in all).", items.len()));
    }
    let mk = cadgeom::marks_for(&picked, &ty);
    let mk_list = mk.get("list").and_then(Value::as_array).cloned().unwrap_or_default();
    let label = format!("Assistant: measure {} {ty} {}", mk_list.len(), if mk_list.len() == 1 { "mark" } else { "marks" });
    let item_id = tkv::to_string(it.get("id"));
    let ids: Vec<Value> = if mk_list.is_empty() {
        Vec::new()
    } else {
        let list: Vec<Value> = mk_list.iter().map(|m| json!({"sheet": key, "pts": m.get("pts"), "holes": m.get("holes")})).collect();
        tk.add_marks(&item_id, &list, Some(&label), Some(&ty))?.into_iter().map(Value::String).collect()
    };
    let q = model::quantities(&tk.state, &QOpts::default());
    let qty = q.get(&item_id).map_or(f64::NAN, |t| model::item_qty(&it, &t.tot));
    let mut o = Map::new();
    o.insert("item".into(), json!(item_id));
    o.insert("name".into(), it.get("name").cloned().unwrap_or(Value::Null));
    o.insert("picked".into(), json!(picked.len()));
    o.insert("added".into(), json!(ids.len()));
    o.insert("skipped".into(), mk.get("skipped").cloned().unwrap_or(Value::Null));
    o.insert("approximate".into(), mk.get("approx").cloned().unwrap_or_else(|| json!(0)));
    if g.get("skipped").and_then(Value::as_object).is_some_and(|m| !m.is_empty()) {
        o.insert("notMeasurable".into(), g.get("skipped").cloned().unwrap_or(Value::Null));
    }
    if truthy(g.get("truncated")) {
        o.insert("truncated".into(), Value::Bool(true));
    }
    o.insert("quantity".into(), r4(qty));
    o.insert("unit".into(), json!(units::unit_label(&tkv::to_string(it.get("unit")))));
    if !ids.is_empty() {
        o.insert("undo".into(), json!(label));
    }
    Ok(Value::Object(o))
}

/// prices-ui.js `drive.list()` + prices_list's answer: the items with a remembered price.
pub fn prices_list(store: &Value, items: &[Value], limit: usize) -> Value {
    let all: Vec<Value> = items
        .iter()
        .filter(|it| tkv::str(it.get("type")) != Some("fixed"))
        .filter_map(|it| {
            let f = prices::find(store, it);
            let rec = f.exact.clone().or_else(|| f.similar.first().cloned())?;
            let st = prices::stats_of(&rec);
            let last = st.get("last").cloned().unwrap_or(Value::Null);
            let last_unit = last.get("unit").and_then(Value::as_str).unwrap_or("");
            let unit = tkv::to_string(it.get("unit"));
            Some(json!({
                "id": it.get("id"), "name": it.get("name"), "unit": it.get("unit"), "exact": f.exact.is_some(),
                "remembered": rec.get("name"), "jobs": st.get("jobs"), "last": last, "typical": st.get("median"),
                "lowestTotal": st.get("min"), "highestTotal": st.get("max"), "now": {"mat": it.get("mat"), "lab": it.get("lab")},
                "unitDiffers": !last_unit.is_empty() && last_unit != unit,
            }))
        })
        .collect();
    let returned = all.len().min(limit);
    json!({"total": all.len(), "returned": returned, "items": all.iter().take(limit).collect::<Vec<_>>(), "remembered": prices::count(store)})
}

/// agents.js `prices_apply`: sets the rates of the takeoff items from the prices remembered from past jobs.
pub fn prices_apply(store: &Value, tk: &mut Takeoff, mode: &str, only: &str, similar: bool) -> Result<Value, String> {
    let (plan, skipped) = prices::plan(store, tk.items(), mode, only, similar);
    if plan.is_empty() {
        let tail = if only == "unpriced" { " (only unpriced items were considered)" } else { "" };
        return Err(format!("Nothing to price: no item has a remembered price that differs from its own{tail}."));
    }
    let label = format!("Assistant: price {} {} from memory", plan.len(), if plan.len() == 1 { "item" } else { "items" });
    let patches: Vec<(String, tkv::Obj)> = plan
        .iter()
        .filter_map(|p| match &p.patch {
            Value::Object(o) => Some((p.id.clone(), o.clone())),
            _ => None,
        })
        .collect();
    tk.update_items(&patches, Some(&label))?;
    let items: Vec<Value> = plan.iter().map(|p| json!({"name": p.name, "from": p.from, "jobs": p.jobs})).collect();
    let skipped: Vec<Value> = skipped.iter().map(|s| json!({"id": s.id, "name": s.name, "why": s.why, "was": s.was, "is": s.is})).collect();
    Ok(json!({"priced": plan.len(), "items": items, "skipped": skipped, "undo": label}))
}

/// supply-ui.js `drive.check()`: the stock and lead-time check of the takeoff's needs against its supplier files.
pub fn supply_check(state: &Value, status: Option<&str>, limit: usize) -> Result<Value, String> {
    let Some(sup) = state.get("supply").filter(|s| truthy(Some(s))) else {
        return Err("No supplier file has been added to this takeoff.".into());
    };
    let est = model::estimate_all(state).to_json();
    let res = supply::check(&est, sup);
    let round2 = |x: f64| cc_cad::num(cc_cad::js::round(x * 100.0) / 100.0);
    let rows_all: Vec<Value> = res
        .get("rows")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .map(|x| {
            json!({
                "id": x.get("id"), "name": x.get("name"), "unit": x.get("unit"),
                "need": round2(x.get("need").and_then(Value::as_f64).unwrap_or(f64::NAN)),
                "status": x.get("status"), "stock": x.get("stock"),
                "short": x.get("short").cloned().unwrap_or_else(|| json!(0)),
                "leadDays": x.get("lead"), "backorder": x.get("backorder"), "supplier": x.get("supplier"),
                "exact": x.get("exact"), "matchedTo": x.get("row").and_then(|r| r.get("name")),
            })
        })
        .collect();
    let filtered: Vec<Value> = match status {
        Some(st) => rows_all.iter().filter(|x| x.get("status").and_then(Value::as_str) == Some(st)).cloned().collect(),
        None => rows_all,
    };
    let critical = res.get("critical").filter(|c| truthy(Some(c))).map(|c| json!({"name": c.get("name"), "days": c.get("lead")}));
    let files: Vec<Value> = sup
        .get("sources")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter().map(|q| json!({"name": q.get("name"), "rows": q.get("rows").and_then(Value::as_array).map_or(0, Vec::len)})).collect()
        })
        .unwrap_or_default();
    // agents.js `supply_check`: `{ ...r, total, returned, rows }` over supply-ui.js drive.check()'s
    // `{ leadDays, critical, rows, unmatched, files }` — the spread keeps rows' own position, so `total` and
    // `returned` come after `files`
    let mut o = Map::new();
    o.insert("leadDays".into(), res.get("leadDays").cloned().unwrap_or(Value::Null));
    o.insert("critical".into(), critical.unwrap_or(Value::Null));
    o.insert("rows".into(), Value::Array(filtered.iter().take(limit).cloned().collect()));
    o.insert("unmatched".into(), json!(res.get("unmatched").and_then(Value::as_array).map_or(0, Vec::len)));
    o.insert("files".into(), Value::Array(files));
    o.insert("total".into(), json!(filtered.len()));
    o.insert("returned".into(), json!(filtered.len().min(limit)));
    Ok(Value::Object(o))
}

/// carbon-ui.js `drive.check({ limit })`: the embodied carbon of the takeoff from the open factor table.
pub fn carbon_check(state: &Value, limit: usize) -> Value {
    let est = model::estimate_all(state).to_json();
    let items: Vec<Value> = state.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let carbon_state = state.get("carbon").filter(|v| truthy(Some(v)));
    let r = carbon::calc_carbon(&est, &items, carbon_state);
    let p = carbon::price_rows(&est, &items);
    let round2 = |x: f64| cc_cad::num(cc_cad::js::round(x * 100.0) / 100.0);
    let lines: Vec<Value> = r
        .get("lines")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .take(limit)
        .map(|l| {
            json!({
                "item": l.get("name"), "quantity": round2(l.get("qtyW").and_then(Value::as_f64).unwrap_or(f64::NAN)), "unit": l.get("unit"),
                "factor": l.get("row"), "basis": l.get("basis"),
                "kgCO2e": round2(l.get("kg").and_then(Value::as_f64).unwrap_or(f64::NAN)), "chosenByPerson": !truthy(l.get("auto")),
            })
        })
        .collect();
    let left: Vec<Value> = r
        .get("left")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .take(limit)
        // carbon-ui.js drive.check: `needs: l.need || null` (a 0 becomes null)
        .map(|l| {
            let needs = l.get("need").filter(|v| truthy(Some(v))).cloned().unwrap_or(Value::Null);
            json!({"item": l.get("name"), "why": l.get("why"), "needs": needs})
        })
        .collect();
    let mut o = Map::new();
    o.insert("totalKgCO2e".into(), round2(r.get("total").and_then(Value::as_f64).unwrap_or(f64::NAN)));
    o.insert("modules".into(), r.get("modules").cloned().unwrap_or(Value::Null));
    o.insert("factorsNote".into(), r.get("label").cloned().unwrap_or(Value::Null));
    o.insert("linesUsingUncheckedFactors".into(), r.get("unchecked").cloned().unwrap_or_else(|| json!(0)));
    o.insert("lines".into(), Value::Array(lines));
    o.insert("leftOut".into(), Value::Array(left));
    o.insert(
        "priceTable".into(),
        json!({"rows": p.get("rows").and_then(Value::as_array).map_or(0, Vec::len), "skipped": p.get("skipped").and_then(Value::as_array).map_or(0, Vec::len)}),
    );
    Value::Object(o)
}

/// One open sheet of the plan set, as the window's tools see it (`app.sheets()` in agents.js).
#[derive(Debug, Clone)]
pub struct LiveSheet {
    pub key: String,
    pub title: String,
    pub view: Option<[f64; 4]>,
}

/// agents.js `findSheet(q)`: the sheet the assistant named (a number from 1, part of its title, or its key; default the
/// sheet shown).
pub fn find_sheet<'a>(sheets: &'a [LiveSheet], current: Option<&str>, q: &Value) -> Result<&'a LiveSheet, String> {
    let none = || "No sheet is open.".to_string();
    if q.is_null() || q.as_str() == Some("") {
        let k = current.ok_or_else(none)?;
        return sheets.iter().find(|s| s.key == k).ok_or_else(none);
    }
    if let Some(n) = q.as_f64().filter(|n| n.fract() == 0.0) {
        let mut k = 1.0f64;
        for s in sheets {
            if n == k {
                return Ok(s);
            }
            k += 1.0;
        }
        return Err(format!("Sheets are numbered 1 to {}.", sheets.len()));
    }
    let raw = match q {
        Value::String(x) => x.clone(),
        other => cc_cad::js::to_js_string(other),
    };
    let lc = raw.to_lowercase();
    sheets
        .iter()
        .find(|s| s.key == raw)
        .or_else(|| sheets.iter().find(|s| s.title.to_lowercase() == lc))
        .or_else(|| sheets.iter().find(|s| s.title.to_lowercase().contains(&lc)))
        .ok_or_else(|| format!("No sheet \"{raw}\". sheets_list shows them."))
}

/// What the window's TakeoffCraft tools act on: the takeoff, the open sheets, the sheet shown, the allowed groups,
/// the open DWG / DXF drawings and the price memory.
pub struct Live<'a> {
    pub tk: &'a mut Takeoff,
    pub sheets: &'a [LiveSheet],
    pub current: Option<&'a str>,
    pub allowed: &'a [String],
    pub cad_sets: &'a [Value],
    pub prices: &'a mut Value,
}

/// TakeoffCraft's live tools (agents.js `installAgents`) on the window's takeoff. `takeoff_export`, `marks_select` and
/// the Count everything / USD tools the window's own glue runs are answered here or refused with the reason.
pub fn live_run(w: &mut Live<'_>, name: &str, a: &Value) -> Result<Value, String> {
    let state = w.tk.state.clone();
    let label = |k: &str| w.sheets.iter().find(|x| x.key == k).map_or_else(|| sheet_label(&state, k), |s| s.title.clone());
    match name {
        "app_info" => {
            let mut o = Map::new();
            o.insert("app".into(), json!("takeoffcraft"));
            o.insert("title".into(), json!("TakeoffCraft"));
            o.insert("allowed".into(), json!(w.allowed));
            o.insert("sheet".into(), w.current.map_or(Value::Null, |k| Value::String(label(k))));
            if let Value::Object(s) = summary_with(&state, &label) {
                o.extend(s);
            }
            Ok(Value::Object(o))
        }
        "sheets_list" => {
            let marks = state.get("marks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            let list: Vec<Value> = w
                .sheets
                .iter()
                .map(|s| {
                    let scale = state_scale(&state, &s.key).and_then(|sc| sc.get("label")).filter(|x| truthy(Some(x))).cloned();
                    json!({"key": s.key, "sheet": s.title, "scale": scale, "marks": marks.iter().filter(|m| m.get("sheet").and_then(Value::as_str) == Some(s.key.as_str())).count()})
                })
                .collect();
            Ok(json!({"sheets": list}))
        }
        "items_list" => Ok(json!({"items": items_list(&state)})),
        "takeoff_quantities" => Ok(quantities_with(&state, &label, a.get("by").and_then(Value::as_str).unwrap_or("item"))),
        "takeoff_estimate" => Ok(estimate_of(&state)),
        "items_add" => {
            let items = a.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            add_items_to(w.tk, items)
        }
        "marks_add" => {
            let sh = find_sheet(w.sheets, w.current, a.get("sheet").unwrap_or(&Value::Null))?;
            let item = a.get("item").and_then(Value::as_str).unwrap_or("");
            let marks = a.get("marks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            let units_arg = a.get("units").and_then(Value::as_str).unwrap_or("pt");
            let r = add_marks_to(w.tk, item, &sh.key, marks, units_arg, sh.view)?;
            let mut o = Map::new();
            o.insert("sheet".into(), json!(sh.title));
            if let Value::Object(m) = r {
                o.extend(m);
            }
            Ok(Value::Object(o))
        }
        "prices_list" => {
            let limit = a.get("limit").and_then(Value::as_u64).map_or(100usize, |n| usize::try_from(n).unwrap_or(100));
            Ok(prices_list(w.prices, w.tk.items(), limit))
        }
        "prices_apply" => {
            let mode = if a.get("mode").and_then(Value::as_str) == Some("typical") { "median" } else { "last" };
            let only = if a.get("only").and_then(Value::as_str) == Some("all") { "all" } else { "unpriced" };
            let similar = a.get("similar").and_then(Value::as_bool).unwrap_or(false);
            prices_apply(w.prices, w.tk, mode, only, similar)
        }
        "supply_check" => {
            let limit = a.get("limit").and_then(Value::as_u64).map_or(100usize, |n| usize::try_from(n).unwrap_or(100));
            supply_check(&state, a.get("status").and_then(Value::as_str), limit)
        }
        "carbon_check" => {
            let limit = a.get("limit").and_then(Value::as_u64).map_or(100usize, |n| usize::try_from(n).unwrap_or(100));
            Ok(carbon_check(&state, limit))
        }
        "cad_sheets" => {
            let drawings: Vec<Value> = w
                .cad_sets
                .iter()
                .map(|set| {
                    let cad = set.get("cad").cloned().unwrap_or(Value::Null);
                    let units_name =
                        cad.get("units").and_then(|u| u.get("name")).cloned().filter(|v| truthy(Some(v))).unwrap_or(Value::Null);
                    json!({
                        "file": set.get("name"), "format": cad.get("format"), "units": units_name,
                        "warnings": cad.get("warnings").cloned().unwrap_or_else(|| Value::Array(Vec::new())),
                        "sheets": cad_sheet_rows(set, &state),
                    })
                })
                .collect();
            Ok(json!({"drawings": drawings}))
        }
        "cad_catalog" => {
            let (sh, set, i) = cad_sheet_arg(w.sheets, w.current, w.cad_sets, a.get("sheet").unwrap_or(&Value::Null))?;
            let scope = a.get("scope").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("sheet");
            let mut r = cad_catalog(set, i, scope);
            if let Some(o) = r.as_object_mut() {
                let mut out = Map::new();
                out.insert("sheet".into(), json!(sh.title));
                out.extend(std::mem::take(o));
                return Ok(Value::Object(out));
            }
            Ok(r)
        }
        "cad_count" => {
            let (sh, set, i) = cad_sheet_arg(w.sheets, w.current, w.cad_sets, a.get("sheet").unwrap_or(&Value::Null))?;
            let r = cad_count(set, i, a)?;
            let mut o = Map::new();
            o.insert("sheet".into(), json!(sh.title));
            if let Value::Object(m) = r {
                o.extend(m);
            }
            Ok(Value::Object(o))
        }
        "cad_count_add" => {
            let (sh, set, i) = cad_sheet_arg(w.sheets, w.current, w.cad_sets, a.get("sheet").unwrap_or(&Value::Null))?;
            let item = a.get("item").and_then(Value::as_str).filter(|s| !s.is_empty());
            let nm = a.get("name").and_then(Value::as_str).unwrap_or("");
            let r = cad_count_add(w.tk, set, i, a, item, nm)?;
            let mut o = Map::new();
            o.insert("sheet".into(), json!(sh.title));
            if let Value::Object(m) = r {
                o.extend(m);
            }
            Ok(Value::Object(o))
        }
        "cad_measure" => {
            let (sh, set, i) = cad_sheet_arg(w.sheets, w.current, w.cad_sets, a.get("sheet").unwrap_or(&Value::Null))?;
            let r = cad_measure(w.tk, set, i, a)?;
            let mut o = Map::new();
            o.insert("sheet".into(), json!(sh.title));
            if let Value::Object(m) = r {
                o.extend(m);
            }
            Ok(Value::Object(o))
        }
        "takeoff_export" => Err("takeoff_export writes a file: the window runs it.".into()),
        "marks_select" => Err("marks_select selects in the window: the window runs it.".into()),
        "legend_open" | "legend_count_start" | "legend_count_status" | "legend_count_result" | "legend_count_add" => {
            // the window's own glue (cadcraft control.rs, over cc-ui-egui's countall_ui) reads the legend box and
            // runs the search on the open PDFs; called without a window there are no sheets to rasterize
            Err("Count everything needs the window's open PDF sheets: call it on the window (legend_open, then legend_count_start / legend_count_status / legend_count_result / legend_count_add).".into())
        }
        "usd_export" => Err("USD export (usd-takeoffcraft.js and the 3D view's export) is not ported to this window.".into()),
        other => Err(format!("{other} is not one of TakeoffCraft's tools.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_takeoff::i18n::{F, tf};
    use cc_takeoff::jv::stringify;

    fn want(s: &str) -> Value {
        serde_json::from_str(s).unwrap_or(Value::Null)
    }

    /// The oracle fixture (`/tmp/oracle.mjs`, the 0.16 app modules under node).
    fn state() -> Value {
        json!({
            "name": "Job 1", "seq": 7,
            "files": [{"hash": "h1", "name": "plan.pdf", "pages": 2, "size": 1000}],
            "sheets": {
                "h1:0": {"scale": {"method": "preset", "ftPerUnit": 0.5, "preset": "m100", "label": "1:100", "cal": null}},
                "h1:1": {}
            },
            "items": [
                {"id": "i1", "name": "Wall", "type": "linear", "unit": "LF", "color": "#D62728", "mat": 12000, "lab": 5000, "waste": 500, "heightFt": 9, "components": []},
                {"id": "i2", "name": "Slab", "type": "area", "unit": "SF", "color": "#1F77B4", "mat": 3000, "lab": 1000, "waste": 100, "components": [{"id": "c1", "name": "Concrete", "unit": "CY", "formula": "A*0.037", "mat": 0, "lab": 0, "waste": 0}]},
                {"id": "i3", "name": "Door", "type": "count", "unit": "EA", "color": "#2CA02C", "mat": 0, "lab": 0, "waste": 0, "components": []},
                {"id": "i4", "name": "Misc", "type": "fixed", "unit": "LS", "color": "#9467BD", "qty": 1, "mat": 5000, "lab": 0, "waste": 0, "components": []}
            ],
            "marks": [
                {"id": "m1", "item": "i1", "kind": "linear", "sheet": "h1:0", "pts": [{"x": 0, "y": 0}, {"x": 10, "y": 0}]},
                {"id": "m2", "item": "i2", "kind": "area", "sheet": "h1:0", "pts": [{"x": 0, "y": 0}, {"x": 10, "y": 0}, {"x": 10, "y": 10}, {"x": 0, "y": 10}], "holes": []},
                {"id": "m3", "item": "i3", "kind": "count", "sheet": "h1:0", "pts": [{"x": 5, "y": 5}]},
                {"id": "m4", "item": "i1", "kind": "linear", "sheet": "h1:1", "pts": [{"x": 0, "y": 0}, {"x": 4, "y": 0}]}
            ],
            "areas": [], "groups": []
        })
    }

    fn signoff() -> Value {
        want(
            r#"{"format":"cc-signoff","version":1,"by":"Sam","role":"Estimator","at":"2026-12-17T10:00:00.000Z","total":1954,"currency":"$","lines":5,"missing":2,"print":"edb5a82d2ee56dab"}"#,
        )
    }

    fn drawing_set() -> Value {
        want(
            r##"{"hash":"h1","name":"drawing.dwg","cad":{"sheets":[
            {"index":0,"name":"Model","kind":"model","scale":{"ftPerUnit":0.5,"label":"Feet"},"viewports":[],"note":""},
            {"index":1,"name":"K-101","kind":"paper","scale":{"ftPerUnit":0.11574074074074074,"label":""},"viewports":[{},{}],"note":""},
            {"index":2,"name":"K-102","kind":"paper","scale":{"ftPerUnit":0.3333,"label":""},"viewports":[{}],"note":""},
            {"index":3,"name":"K-103","kind":"paper","scale":null,"viewports":[],"note":"nounits"}
        ]}}"##,
        )
    }

    #[test]
    fn answers_match_the_js_oracle() {
        let st = state();
        assert_eq!(
            stringify(&items_list(&st)),
            stringify(&want(
                r##"[{"id":"i1","name":"Wall","type":"linear","unit":"LF","color":"#D62728","heightFt":9,"wastePercent":5,"materialPerUnit":"$1.20","laborPerUnit":"$0.50","components":[]},{"id":"i2","name":"Slab","type":"area","unit":"SF","color":"#1F77B4","heightFt":0,"wastePercent":1,"materialPerUnit":"$0.30","laborPerUnit":"$0.10","components":[{"name":"Concrete","unit":"CY","formula":"A*0.037"}]},{"id":"i3","name":"Door","type":"count","unit":"EA","color":"#2CA02C","heightFt":0,"wastePercent":0,"materialPerUnit":"$0.00","laborPerUnit":"$0.00","components":[]},{"id":"i4","name":"Misc","type":"fixed","unit":"LS","color":"#9467BD","heightFt":0,"wastePercent":0,"materialPerUnit":"$0.50","laborPerUnit":"$0.00","components":[]}]"##
            ))
        );
        let label = |k: &str| sheet_label(&st, k);
        let q_item = quantities_with(&st, &label, "item");
        assert_eq!(
            stringify(&q_item),
            stringify(&want(
                r#"{"items":[{"id":"i1","name":"Wall","type":"linear","unit":"LF","quantity":5,"marks":2,"unscaledMarks":1,"sheets":["plan.pdf, page 1"],"heightFt":9},{"id":"i2","name":"Slab","type":"area","unit":"SF","quantity":25,"marks":1,"unscaledMarks":0,"sheets":["plan.pdf, page 1"],"perimeterFt":20},{"id":"i3","name":"Door","type":"count","unit":"EA","quantity":1,"marks":1,"unscaledMarks":0,"sheets":["plan.pdf, page 1"]},{"id":"i4","name":"Misc","type":"fixed","unit":"LS","quantity":1,"marks":0,"unscaledMarks":0,"sheets":[]}]}"#
            ))
        );
        let q_sheet = quantities_with(&st, &label, "sheet");
        assert_eq!(
            stringify(&q_sheet),
            stringify(&want(
                r#"{"rows":[{"sheet":"plan.pdf, page 1","item":"Wall","quantity":5,"unit":"LF","marks":1},{"sheet":"plan.pdf, page 1","item":"Slab","quantity":25,"unit":"SF","marks":1},{"sheet":"plan.pdf, page 1","item":"Door","quantity":1,"unit":"EA","marks":1}]}"#
            ))
        );
        // the estimate: the rows with their marks, missing rates, sign-off note and hand-over state
        let e = estimate_of(&st);
        assert_eq!(
            stringify(&e),
            stringify(&want(
                r#"{"rows":[{"kind":"item","name":"Wall","unit":"LF","quantity":5,"wastePercent":5,"quantityWithWaste":5.25,"materialPerUnit":"$1.20","laborPerUnit":"$0.50","materialCents":630,"laborCents":263,"totalCents":893,"total":"$8.93","unscaledMarks":1,"itemId":"i1","markCount":2,"marks":["m1","m4"]},{"kind":"item","name":"Slab","unit":"SF","quantity":25,"wastePercent":1,"quantityWithWaste":25.25,"materialPerUnit":"$0.30","laborPerUnit":"$0.10","materialCents":758,"laborCents":253,"totalCents":1011,"total":"$10.11","itemId":"i2","markCount":1,"marks":["m2"]},{"kind":"component","name":"Concrete","unit":"CY","formula":"A*0.037","quantity":0.925,"wastePercent":0,"quantityWithWaste":0.925,"materialPerUnit":"$0.00","laborPerUnit":"$0.00","materialCents":0,"laborCents":0,"totalCents":0,"total":"$0.00","missingRate":true,"itemId":"i2","markCount":1,"marks":["m2"]},{"kind":"item","name":"Door","unit":"EA","quantity":1,"wastePercent":0,"quantityWithWaste":1,"materialPerUnit":"$0.00","laborPerUnit":"$0.00","materialCents":0,"laborCents":0,"totalCents":0,"total":"$0.00","missingRate":true,"itemId":"i3","markCount":1,"marks":["m3"]},{"kind":"item","name":"Misc","unit":"LS","quantity":1,"wastePercent":0,"quantityWithWaste":1,"materialPerUnit":"$0.50","laborPerUnit":"$0.00","materialCents":50,"laborCents":0,"totalCents":50,"total":"$0.50","itemId":"i4","markCount":0,"marks":[]}],"materialCents":1438,"laborCents":516,"totalCents":1954,"total":"$19.54","errors":0,"unscaledMarks":1,"incomplete":true,"missingRates":[{"kind":"component","name":"Concrete","unit":"CY","quantity":0.925},{"kind":"item","name":"Door","unit":"EA","quantity":1}],"missingRateCount":2,"signoff":{"signedOff":false},"signoffNote":"Only a person signs an estimate off, in TakeoffCraft (Quantities › Sign off the estimate). No tool signs. Any change to a quantity, a rate or a line clears the sign-off.","handover":{"handedOver":false}}"#
            ))
        );
        // signed: signoff holds for these figures
        let mut signed = st.clone();
        signed["signoff"] = signoff();
        let es = estimate_of(&signed);
        assert_eq!(
            stringify(es.get("signoff").unwrap_or(&Value::Null)),
            stringify(&want(
                r#"{"signedOff":true,"by":"Sam","role":"Estimator","at":"2026-12-17T10:00:00.000Z","totalCents":1954,"total":"$19.54","linesWithNoRateWhenSigned":2}"#
            ))
        );
        assert_eq!(stringify(es.get("handover").unwrap_or(&Value::Null)), stringify(&want(r#"{"handedOver":false}"#)));
        // a changed figure clears the sign-off
        let mut changed = signed.clone();
        changed["items"][0]["mat"] = json!(13000);
        assert_eq!(stringify(estimate_of(&changed).get("signoff").unwrap_or(&Value::Null)), stringify(&want(r#"{"signedOff":false}"#)));
        // handed over: read only, the seal intact, the review counts
        let mut ho = signed.clone();
        ho["handover"] = want(
            r#"{"by":"Sam","at":"2026-12-17T11:00:00Z","sealOk":true,"review":{"marks":4,"seen":0,"noRate":1,"pages":2,"emptyPages":0},"seal":"edb5a82d2ee56dab","signoff":{"format":"cc-signoff","version":1,"by":"Sam","role":"Estimator","at":"2026-12-17T10:00:00.000Z","total":1954,"currency":"$","lines":5,"missing":2,"print":"edb5a82d2ee56dab"}}"#,
        );
        let eh = estimate_of(&ho);
        assert_eq!(
            stringify(eh.get("handover").unwrap_or(&Value::Null)),
            stringify(&want(
                r#"{"handedOver":true,"readOnly":true,"by":"Sam","at":"2026-12-17T11:00:00Z","sealIntact":true,"review":{"marks":4,"seen":0,"noRate":1,"pages":2,"emptyPages":0}}"#
            ))
        );
        // a working copy names the hand-over it came from
        let mut cp = signed.clone();
        cp["copyOf"] = want(r#"{"by":"Sam","at":"2026-12-17T11:00:00Z"}"#);
        assert_eq!(
            stringify(estimate_of(&cp).get("handover").unwrap_or(&Value::Null)),
            stringify(&want(r#"{"handedOver":false,"workingCopyOf":{"by":"Sam","at":"2026-12-17T11:00:00Z"}}"#))
        );
    }

    #[test]
    fn add_items_and_marks_match_the_js_oracle() {
        let mut tk = Takeoff::new(state());
        let r = add_items_to(
            &mut tk,
            &want(r##"[{"name":"Paint","type":"area","unit":"SF","material":"$1,250.50","labor":3.5,"waste":"7.5%","heightFt":8,"color":"#abcdef"},{"name":"Posts","type":"count","material":"0","lab":"12"}]"##)
                .as_array()
                .cloned()
                .unwrap_or_default(),
        );
        // the list addItemsTo hands `model.addItems`: agents.js's own output for these arguments (run under node)
        assert_eq!(
            stringify(&Value::Array(
                items_for_add(
                    &want(r##"[{"name":"Paint","type":"area","unit":"SF","material":"$1,250.50","labor":3.5,"waste":"7.5%","heightFt":8,"color":"#abcdef"},{"name":"Posts","type":"count","material":"0","lab":"12"}]"##)
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                )
                .expect("items normalized")
            )),
            stringify(&want(
                r##"[{"name":"Paint","type":"area","unit":"SF","color":"#abcdef","heightFt":8,"waste":750,"mat":12505000,"lab":35000},{"name":"Posts","type":"count","waste":0,"mat":0,"lab":0}]"##
            ))
        );
        let r = r.expect("items added");
        assert_eq!(r.get("undo").and_then(Value::as_str), Some("Assistant: add 2 items"));
        assert_eq!(r.get("ids").and_then(Value::as_array).map(Vec::len), Some(2));
        let items = tk.items();
        let (a, b) = (items.get(4).cloned().unwrap_or(Value::Null), items.get(5).cloned().unwrap_or(Value::Null));
        let fields = |it: &Value| {
            json!({"name": it.get("name"), "type": it.get("type"), "unit": it.get("unit"), "color": it.get("color"),
                "heightFt": it.get("heightFt"), "waste": it.get("waste"), "mat": it.get("mat"), "lab": it.get("lab")})
        };
        assert_eq!(
            stringify(&fields(&a)),
            stringify(&want(
                r##"{"name":"Paint","type":"area","unit":"SF","color":"#ABCDEF","heightFt":8,"waste":750,"mat":12505000,"lab":35000}"##
            ))
        );
        assert_eq!(
            stringify(&fields(&b)),
            stringify(&want(r##"{"name":"Posts","type":"count","unit":"EA","color":"#8C564B","heightFt":0,"waste":0,"mat":0,"lab":0}"##))
        );
        // refusals (the JS oracle: type is linear, area, count, fixed. / a count item's unit is EA. / material rate.err.read / waste pct.err.read)
        let err = |tk: &mut Takeoff, x: Value| add_items_to(tk, &[x]).err().unwrap_or_default();
        assert_eq!(err(&mut tk, want(r#"{"name":"X","type":"bogus"}"#)), "Item \"X\": type is linear, area, count, fixed.");
        assert_eq!(err(&mut tk, want(r#"{"name":"X","type":"count","unit":"LF"}"#)), "Item \"X\": a count item's unit is EA.");
        assert!(err(&mut tk, want(r#"{"name":"X","type":"count","material":"abc"}"#)).starts_with("Item \"X\": material "));
        assert!(err(&mut tk, want(r#"{"name":"X","type":"count","waste":"abc"}"#)).starts_with("Item \"X\": waste "));

        // marks_add: linear on a scaled sheet, counts on any sheet, an area as fractions of the page box with a hole
        let mut tk = Takeoff::new(state());
        let m =
            add_marks_to(&mut tk, "Wall", "h1:0", &want(r#"[{"pts":[[0,0],[10,0]]}]"#).as_array().cloned().unwrap_or_default(), "pt", None)
                .expect("linear");
        assert_eq!(stringify(&m), stringify(&want(r#"{"ids":["m8"],"item":"Wall","undo":"Assistant: add 1 linear mark"}"#)));
        let m = add_marks_to(
            &mut tk,
            "i3",
            "h1:1",
            &want(r#"[{"pts":[[0,0],[5,5],[9,9]]}]"#).as_array().cloned().unwrap_or_default(),
            "pt",
            None,
        )
        .expect("counts");
        assert_eq!(m.get("undo").and_then(Value::as_str), Some("Assistant: add 3 count marks"));
        assert_eq!(m.get("ids").and_then(Value::as_array).map(Vec::len), Some(3));
        let area = want(r#"[{"pts":[[0,0],[0.5,0],[0.5,0.5],[0,0.5]],"holes":[[[0.1,0.1],[0.2,0.1],[0.2,0.2]]]}]"#);
        let m =
            add_marks_to(&mut tk, "i2", "h1:0", &area.as_array().cloned().unwrap_or_default(), "fraction", Some([0.0, 0.0, 200.0, 100.0]))
                .expect("area");
        assert_eq!(m.get("undo").and_then(Value::as_str), Some("Assistant: add 1 area mark"));
        let marks = tk.marks();
        let last = marks.last().cloned().unwrap_or(Value::Null);
        assert_eq!(
            stringify(last.get("pts").unwrap_or(&Value::Null)),
            stringify(&want(r#"[{"x":0,"y":0},{"x":100,"y":0},{"x":100,"y":50},{"x":0,"y":50}]"#))
        );
        assert_eq!(
            stringify(last.get("holes").unwrap_or(&Value::Null)),
            stringify(&want(r#"[[{"x":20,"y":10},{"x":40,"y":10},{"x":40,"y":20}]]"#))
        );
        assert_eq!(stringify(&m.get("ids").cloned().unwrap_or(Value::Null)), stringify(&want(r#"["m12"]"#)));
        // refusals (the JS oracle: fixed item / no scale / no item / a run of one point / no page box / a crossed area)
        let e1 = add_marks_to(&mut tk, "i4", "h1:0", &want(r#"[{"pts":[[0,0]]}]"#).as_array().cloned().unwrap_or_default(), "pt", None)
            .err()
            .unwrap_or_default();
        assert_eq!(e1, "Misc is a fixed (lump sum) item: it takes no marks.");
        let e2 =
            add_marks_to(&mut tk, "Wall", "h1:1", &want(r#"[{"pts":[[0,0],[1,1]]}]"#).as_array().cloned().unwrap_or_default(), "pt", None)
                .err()
                .unwrap_or_default();
        assert_eq!(e2, "That sheet has no scale yet: the person calibrates it (or picks a preset) first, then lengths and areas count.");
        let e3 =
            add_marks_to(&mut tk, "Nope", "h1:0", &want(r#"[{"pts":[[0,0],[1,1]]}]"#).as_array().cloned().unwrap_or_default(), "pt", None)
                .err()
                .unwrap_or_default();
        assert_eq!(e3, "There is no item \"Nope\" (items_list shows them).");
        let e4 = add_marks_to(&mut tk, "Wall", "h1:0", &want(r#"[{"pts":[[0,0]]}]"#).as_array().cloned().unwrap_or_default(), "pt", None)
            .err()
            .unwrap_or_default();
        assert_eq!(e4, "Mark 1: a run needs two points at least.");
        let e5 = add_marks_to(
            &mut tk,
            "Wall",
            "h1:0",
            &want(r#"[{"pts":[[0,0],[0.5,0]]}]"#).as_array().cloned().unwrap_or_default(),
            "fraction",
            None,
        )
        .err()
        .unwrap_or_default();
        assert_eq!(e5, "This sheet's page box is not known here: give the points in PDF points (units \"pt\").");
        let e6 = add_marks_to(
            &mut tk,
            "i2",
            "h1:0",
            &want(r#"[{"pts":[[0,0],[1,1],[1,0],[0,1]]}]"#).as_array().cloned().unwrap_or_default(),
            "pt",
            None,
        )
        .err()
        .unwrap_or_default();
        assert!(e6.starts_with("Mark 1: "), "{e6}");
    }

    #[test]
    fn drawing_scales_and_sheet_rows_match_the_js_oracle() {
        let set = drawing_set();
        let fresh = drawing_scales(&set, &json!({"sheets": {}, "marks": []}));
        let viewport_label = tf("cad.scale.viewport", &[("scale", F::S(units::describe_scale(0.3333, 1.0)))]);
        let mut expected = want(
            r#"{"h1:0":{"method":"drawing","ftPerUnit":0.5,"preset":null,"label":"Feet","cal":null},"h1:1":{"method":"preset","ftPerUnit":0.11574074074074074,"preset":"m100","label":"1:100","cal":null},"h1:2":{"method":"drawing","ftPerUnit":0.3333,"preset":null,"label":"x","cal":null}}"#,
        );
        expected["h1:2"]["label"] = json!(viewport_label);
        assert_eq!(stringify(&fresh), stringify(&expected));
        // a sheet that already has a scale is left alone
        let existing = drawing_scales(&set, &state());
        assert_eq!(stringify(&existing), stringify(&want(r#"{"h1:1":{"method":"preset","ftPerUnit":0.11574074074074074,"preset":"m100","label":"1:100","cal":null},"h1:2":{"method":"drawing","ftPerUnit":0.3333,"preset":null,"label":"x","cal":null}}"#).as_object().map(|o| { let mut o = o.clone(); o.insert("h1:2".into(), json!({"method":"drawing","ftPerUnit":0.3333,"preset":null,"label":viewport_label,"cal":null})); Value::Object(o) }).unwrap_or(Value::Null)));
        let rows = Value::Array(cad_sheet_rows(&set, &state()));
        assert_eq!(
            stringify(&rows),
            stringify(&want(
                r#"[{"key":"h1:0","sheet":"Model","kind":"model","file":"drawing.dwg","scale":"1:100","viewports":0,"marks":3},{"key":"h1:1","sheet":"K-101","kind":"paper","file":"drawing.dwg","scale":null,"noScale":"not set","viewports":2,"marks":1},{"key":"h1:2","sheet":"K-102","kind":"paper","file":"drawing.dwg","scale":null,"noScale":"not set","viewports":1,"marks":0},{"key":"h1:3","sheet":"K-103","kind":"paper","file":"drawing.dwg","scale":null,"noScale":"nounits","viewports":0,"marks":0}]"#
            ))
        );
    }

    /// agents.js's `prices_list` and `prices_apply` answers, pinned to `prices.js` (`recordJob`, `find`, `statsOf`,
    /// `plan`) and `prices-ui.js` drive at takeoffcraft-v0.16.0 under Node: a previous job left Wall, Slab, Door and
    /// Misc in memory; the current takeoff has Door unpriced.
    #[test]
    fn prices_answers_match_the_js_oracle() {
        let mut prev = state();
        prev["items"][2]["mat"] = json!(2500);
        prev["items"][2]["lab"] = json!(1200);
        let rec = prices::record_job(&prices::empty_store(), &prev, "j0123456789abcdef", "2026-12-17T00:00:00Z");
        let store = rec.store;
        let st = state();
        let items = st["items"].as_array().cloned().unwrap_or_default();
        assert_eq!(
            stringify(&prices_list(&store, &items, 100)),
            stringify(&want(
                r#"{"total":3,"returned":3,"items":[{"id":"i1","name":"Wall","unit":"LF","exact":true,"remembered":"Wall","jobs":1,"last":{"mat":12000,"lab":5000,"waste":500,"unit":"LF"},"typical":{"mat":12000,"lab":5000,"waste":500},"lowestTotal":17000,"highestTotal":17000,"now":{"mat":12000,"lab":5000},"unitDiffers":false},{"id":"i2","name":"Slab","unit":"SF","exact":true,"remembered":"Slab","jobs":1,"last":{"mat":3000,"lab":1000,"waste":100,"unit":"SF"},"typical":{"mat":3000,"lab":1000,"waste":100},"lowestTotal":4000,"highestTotal":4000,"now":{"mat":3000,"lab":1000},"unitDiffers":false},{"id":"i3","name":"Door","unit":"EA","exact":true,"remembered":"Door","jobs":1,"last":{"mat":2500,"lab":1200,"waste":0,"unit":"EA"},"typical":{"mat":2500,"lab":1200,"waste":0},"lowestTotal":3700,"highestTotal":3700,"now":{"mat":0,"lab":0},"unitDiffers":false}],"remembered":4}"#
            ))
        );
        // prices_apply: only unpriced items are considered, so Door gets its remembered rates as one undo step
        let mut tk = Takeoff::new(st);
        let r = prices_apply(&store, &mut tk, "last", "unpriced", false).expect("prices applied");
        assert_eq!(
            stringify(&r),
            stringify(&want(
                r#"{"priced":1,"items":[{"name":"Door","from":"Door","jobs":1}],"skipped":[],"undo":"Assistant: price 1 item from memory"}"#
            ))
        );
        let door = tk.items().iter().find(|it| it.get("id").and_then(Value::as_str) == Some("i3")).cloned().unwrap_or(Value::Null);
        assert_eq!((door.get("mat").and_then(Value::as_f64), door.get("lab").and_then(Value::as_f64)), (Some(2500.0), Some(1200.0)));
        assert_eq!(tk.undo_stack.last().map(|s| s.label.as_str()), Some("Assistant: price 1 item from memory"));
    }

    /// agents.js's `supply_check` and `carbon_check` answers on the fixture, pinned to the JS run under Node
    /// (`supply.js` `check` over `readSupply`, `supply-ui.js` drive.check, `carbon.js` calcCarbon/priceRows and
    /// `carbon-ui.js` drive.check at takeoffcraft-v0.16.0).
    #[test]
    fn supply_and_carbon_answers_match_the_js_oracle() {
        let mut st = state();
        st["supply"] = want(
            r#"{"v":1,"leadDays":14,"sources":[{"name":"a.csv","at":"2026-12-17T00:00:00Z","rows":[{"name":"Door","sku":"","unit":"EA","stock":5,"inStock":null,"lead":10,"backorder":false,"price":0,"supplier":"","eta":""},{"name":"Wall","sku":"","unit":"LF","stock":2,"inStock":null,"lead":20,"backorder":false,"price":0,"supplier":"","eta":""},{"name":"Misc","sku":"","unit":"LS","stock":0,"inStock":null,"lead":30,"backorder":true,"price":0,"supplier":"","eta":""}]}],"ignore":[]}"#,
        );
        // agents.js `supply_check`: `{ ...r, total, returned, rows }` — the key order is leadDays, critical, rows,
        // unmatched, files, total, returned
        assert_eq!(
            stringify(&supply_check(&st, None, 100).expect("supply")),
            stringify(&want(
                r#"{"leadDays":14,"critical":{"name":"Wall","days":20},"rows":[{"id":"i1","name":"Wall","unit":"LF","need":5.25,"status":"short","stock":2,"short":3.25,"leadDays":20,"backorder":false,"supplier":"a.csv","exact":true,"matchedTo":"Wall"},{"id":"i3","name":"Door","unit":"EA","need":1,"status":"ok","stock":5,"short":0,"leadDays":10,"backorder":false,"supplier":"a.csv","exact":true,"matchedTo":"Door"}],"unmatched":2,"files":[{"name":"a.csv","rows":3}],"total":2,"returned":2}"#
            ))
        );
        // status filters the rows; total and returned count the filtered rows
        assert_eq!(
            stringify(&supply_check(&st, Some("ok"), 100).expect("supply ok")),
            stringify(&want(
                r#"{"leadDays":14,"critical":{"name":"Wall","days":20},"rows":[{"id":"i3","name":"Door","unit":"EA","need":1,"status":"ok","stock":5,"short":0,"leadDays":10,"backorder":false,"supplier":"a.csv","exact":true,"matchedTo":"Door"}],"unmatched":2,"files":[{"name":"a.csv","rows":3}],"total":1,"returned":1}"#
            ))
        );
        // carbon_check with the shipped starter table: no starter row matches these items, so every line is left out
        // with `needs: null` (drive.check: `needs: l.need || null`); the price table has a row per priced item
        assert_eq!(
            stringify(&carbon_check(&st, 100)),
            stringify(&want(
                r#"{"totalKgCO2e":0,"modules":["a1a3"],"factorsNote":"Starter values: generic order-of-magnitude figures, not from any licensed database, unverified. Replace them with your source.","linesUsingUncheckedFactors":0,"lines":[],"leftOut":[{"item":"Wall","why":"nofactor","needs":null},{"item":"Slab","why":"nofactor","needs":null},{"item":"Door","why":"nofactor","needs":null},{"item":"Misc","why":"nofactor","needs":null}],"priceTable":{"rows":2,"skipped":2}}"#
            ))
        );
        // a matched factor in another basis: why "noqty" and needs = the factor's basis ("m2"), not omitted
        let mut c2 = st.clone();
        c2["carbon"] = want(r#"{"v":1,"rows":[{"id":"door-m2","match":["Door"],"basis":"m2","a1a3":10}],"pick":{},"modules":["a1a3"]}"#);
        assert_eq!(
            stringify(&carbon_check(&c2, 100)),
            stringify(&want(
                r#"{"totalKgCO2e":0,"modules":["a1a3"],"factorsNote":"Starter values: generic order-of-magnitude figures, not from any licensed database, unverified. Replace them with your source.","linesUsingUncheckedFactors":0,"lines":[],"leftOut":[{"item":"Wall","why":"nofactor","needs":null},{"item":"Slab","why":"nofactor","needs":null},{"item":"Door","why":"noqty","needs":"m2"},{"item":"Misc","why":"nofactor","needs":null}],"priceTable":{"rows":2,"skipped":2}}"#
            ))
        );
    }

    #[test]
    fn live_tools_are_the_016_agents() {
        let defs = crate::defs::live_defs("takeoffcraft");
        let names: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "app_info",
                "sheets_list",
                "items_list",
                "takeoff_quantities",
                "takeoff_estimate",
                "takeoff_export",
                "marks_select",
                "items_add",
                "marks_add",
                "legend_open",
                "legend_count_start",
                "legend_count_status",
                "legend_count_result",
                "legend_count_add",
                "prices_list",
                "prices_apply",
                "supply_check",
                "carbon_check",
                "cad_sheets",
                "cad_catalog",
                "cad_count",
                "cad_count_add",
                "cad_measure",
                "usd_export"
            ]
        );
        // the per-tool flags agents.js registers: untrusted (text from a PDF or a drawing), rollbackPreview, preview
        let flag = |n: &str, f: fn(&crate::rpc::ToolDef) -> bool| defs.iter().find(|d| d.name == n).is_some_and(f);
        let untrusted: Vec<&str> = defs.iter().filter(|d| d.untrusted).map(|d| d.name.as_str()).collect();
        assert_eq!(
            untrusted,
            [
                "sheets_list",
                "items_list",
                "takeoff_quantities",
                "takeoff_estimate",
                "legend_open",
                "legend_count_result",
                "prices_list",
                "supply_check",
                "carbon_check"
            ]
        );
        let rollback: Vec<&str> = defs.iter().filter(|d| d.rollback_preview).map(|d| d.name.as_str()).collect();
        assert_eq!(rollback, ["items_add", "marks_add", "prices_apply", "cad_count_add", "cad_measure"]);
        let preview: Vec<&str> = defs.iter().filter(|d| d.preview).map(|d| d.name.as_str()).collect();
        assert_eq!(preview, ["legend_count_add"]);
        // and the definition carries them in core.mjs's _meta ("com.getcadcraft/tool") so a client can act on them
        let def = |n: &str| defs.iter().find(|d| d.name == n).map(|d| d.definition()).unwrap_or(Value::Null);
        assert_eq!(def("sheets_list")["_meta"]["com.getcadcraft/tool"], json!({"group":"read","untrusted":true}));
        assert_eq!(def("cad_count_add")["_meta"]["com.getcadcraft/tool"], json!({"group":"edit","rollbackPreview":true}));
        assert_eq!(def("legend_count_add")["_meta"]["com.getcadcraft/tool"], json!({"group":"edit","preview":true}));
        assert!(def("cad_count").get("_meta").is_none(), "a tool with no flag has no _meta");
        assert!(flag("sheets_list", |d| d.untrusted) && !flag("cad_count", |d| d.rollback_preview));
        // the names, titles, descriptions and schemas are the 0.16 data file's, read as the window's agents.js registers them
        let all = crate::defs::live_defs("cadcraft");
        assert!(all.iter().any(|d| d.name == "drawing_describe"));
        // the Count everything, USD and window tools the window does not run answer with the reason
        let st = state();
        let mut tk = Takeoff::new(st);
        let mut prices = prices::empty_store();
        let sheets = [LiveSheet { key: "h1:0".into(), title: "plan.pdf, page 1".into(), view: Some([0.0, 0.0, 100.0, 100.0]) }];
        let allowed: Vec<String> = vec!["read".into()];
        let mut live = Live { tk: &mut tk, sheets: &sheets, current: Some("h1:0"), allowed: &allowed, cad_sets: &[], prices: &mut prices };
        assert!(live_run(&mut live, "legend_open", &json!({})).is_err());
        assert!(live_run(&mut live, "usd_export", &json!({})).is_err());
        assert!(live_run(&mut live, "takeoff_export", &json!({})).is_err());
        assert!(live_run(&mut live, "nope", &json!({})).is_err());
        // supply_check with no supplier file
        assert_eq!(
            live_run(&mut live, "supply_check", &json!({})).err().unwrap_or_default(),
            "No supplier file has been added to this takeoff."
        );
        // carbon_check on the fixture: the shipped starter table, the concrete component and the door have no factor
        let c = live_run(&mut live, "carbon_check", &json!({})).expect("carbon");
        assert_eq!(c.get("modules"), Some(&json!(["a1a3"])));
        assert!(c.get("totalKgCO2e").and_then(Value::as_f64).is_some());
        assert_eq!(c.get("priceTable").and_then(|p| p.get("rows")).and_then(Value::as_u64), Some(2));
        // prices_list on an empty memory
        let p = live_run(&mut live, "prices_list", &json!({})).expect("prices");
        assert_eq!(p.get("total").and_then(Value::as_u64), Some(0));
        assert_eq!(p.get("remembered").and_then(Value::as_u64), Some(0));
        // items_add through the dispatcher's arguments, marks_add through the sheet lookup
        let r = live_run(&mut live, "items_add", &json!({"items":[{"name":"Trim","type":"linear","unit":"LF","material":2}]}))
            .expect("items_add");
        assert_eq!(r.get("undo").and_then(Value::as_str), Some("Assistant: add 1 item"));
        let r = live_run(&mut live, "marks_add", &json!({"item":"Trim","sheet":"1","marks":[{"pts":[[0,0],[10,0]]}]})).expect("marks_add");
        assert_eq!(r.get("sheet").and_then(Value::as_str), Some("plan.pdf, page 1"));
        assert_eq!(r.get("undo").and_then(Value::as_str), Some("Assistant: add 1 linear mark"));
        let r = live_run(&mut live, "marks_add", &json!({"item":"Trim","sheet":"nope","marks":[{"pts":[[0,0],[10,0]]}]}));
        assert_eq!(r.err().unwrap_or_default(), "No sheet \"nope\". sheets_list shows them.");
        // prices_apply with an empty memory: the reference's conflict sentence
        let e = live_run(&mut live, "prices_apply", &json!({"mode":"last","only":"unpriced"})).err().unwrap_or_default();
        assert_eq!(e, "Nothing to price: no item has a remembered price that differs from its own (only unpriced items were considered).");
    }
}

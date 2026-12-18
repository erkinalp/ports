//! TakeoffCraft's embodied-carbon / 5D price-table dialog (0.8 EG.14, EG.17; `carbon-ui.js`), over
//! `cc_takeoff::carbon`: the total, counted lines, left-out lines with their reasons, the module switches, a per-line
//! factor pick, CSV exports and the factor-table import.

use egui::RichText;
use serde_json::{Value, json};

use cc_takeoff::carbon::{calc_carbon, table_of};
use cc_takeoff::i18n::{F, t as tx, tf};
use cc_takeoff::jv;
use cc_takeoff::model::base_estimate;

use crate::takeofftools::TakeoffMode;

/// The Carbon dialog's per-window UI state.
#[derive(Default)]
pub struct CarbonUi {
    pub open: bool,
    pub msg: String,
    /// an export requested by the dialog (`csv` | `price-csv` | `factors`), applied by the PdfView after the dialog
    pub export: Option<String>,
    /// the Import button asked for the host file picker
    pub want_import: bool,
}

impl TakeoffMode {
    fn carbon_state(&self) -> Value {
        self.tk.state.get("carbon").cloned().unwrap_or_else(|| json!({"v":1,"rows":[],"pick":{},"modules":["a1a3"]}))
    }

    /// The dialog (widgets only collect an action; `takeoff_carbon_act` applies it after the borrows end).
    pub fn carbon_dialog(&mut self, ctx: &egui::Context, tok: &crate::theme::Tokens) {
        if !self.carbon.open {
            return;
        }
        let state = self.tk.state.clone();
        let est = base_estimate(&state).to_json();
        let items = jv::arr(state.get("items")).cloned().unwrap_or_default();
        let carbon = state.get("carbon").cloned();
        let res = calc_carbon(&est, &items, carbon.as_ref());
        let rows = table_of(carbon.as_ref());
        let modules: Vec<String> = carbon
            .as_ref()
            .and_then(|c| c.get("modules"))
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_else(|| vec!["a1a3".into()]);
        let mut open = true;
        let mut act: Option<String> = None;
        let mut select: Option<String> = None;
        crate::shell::Dialog::new(tx("eg14.h")).collapsible(false).show(ctx, |ui| {
            ui.set_max_width(760.0);
            ui.label(RichText::new(tx("eg14.lead.text")).small().color(tok.text_dim));
            let total = res.get("total").and_then(Value::as_f64).unwrap_or(0.0);
            let lines_n = res.get("lines").and_then(Value::as_array).map_or(0, Vec::len);
            let left_n = res.get("left").and_then(Value::as_array).map_or(0, Vec::len);
            ui.label(
                RichText::new(tf(
                    "eg14.summary",
                    &[("kg", F::S(format!("{total:.2}"))), ("n", F::N(lines_n as f64)), ("left", F::N(left_n as f64))],
                ))
                .strong(),
            );
            ui.horizontal_wrapped(|ui| {
                for m in ["a1a3", "a4", "a5"] {
                    let mut on = modules.iter().any(|x| x == m);
                    let enabled = m != "a1a3";
                    if ui.add_enabled(enabled, egui::Checkbox::new(&mut on, tx(&format!("eg14.mod.{m}")))).changed() {
                        act = Some(format!("module:{m}:{}", if on { "on" } else { "off" }));
                    }
                }
                if ui.button(tx("eg14.import")).clicked() {
                    act = Some("import".into());
                }
                if ui.button(tx("eg14.export")).clicked() {
                    act = Some("factors".into());
                }
                if ui.button(tx("eg14.csv")).clicked() {
                    act = Some("csv".into());
                }
                if ui.button(tx("eg17.csv")).clicked() {
                    act = Some("price-csv".into());
                }
            });
            egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                for l in res.get("lines").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
                    let key = l.get("key").and_then(Value::as_str).unwrap_or("").to_string();
                    let name = l.get("name").and_then(Value::as_str).unwrap_or("");
                    let kg = l.get("kg").and_then(Value::as_f64).unwrap_or(0.0);
                    let row = l.get("row").and_then(Value::as_str).unwrap_or("");
                    ui.horizontal(|ui| {
                        ui.label(format!("{name}  {kg:.1} kg"));
                        let mut pick = row.to_string();
                        egui::ComboBox::from_id_salt(format!("carbon-pick-{key}"))
                            .selected_text(if row.is_empty() { tx("eg14.auto") } else { row.into() })
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(row.is_empty(), tx("eg14.auto")).clicked() {
                                    pick = "-".into();
                                }
                                for r in &rows {
                                    let id = r.get("id").and_then(Value::as_str).unwrap_or("");
                                    if ui
                                        .selectable_label(
                                            id == row,
                                            format!("{id} ({})", r.get("basis").and_then(Value::as_str).unwrap_or("")),
                                        )
                                        .clicked()
                                    {
                                        pick = id.to_string();
                                    }
                                }
                            });
                        if pick != row {
                            act = Some(format!("pick:{key}:{pick}"));
                        }
                        if ui.small_button(tx("eg51.select")).clicked() {
                            select = l.get("itemId").and_then(Value::as_str).map(str::to_string);
                        }
                    });
                }
                for l in res.get("left").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
                    let name = l.get("name").and_then(Value::as_str).unwrap_or("");
                    let why = l.get("why").and_then(Value::as_str).unwrap_or("nofactor");
                    ui.label(RichText::new(format!("{name} — {}", tx(&format!("eg14.why.{why}")))).small().color(tok.text_dim));
                }
            });
            ui.label(RichText::new(&self.carbon.msg).small().color(tok.text_dim));
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(tx("btn.close"))).clicked() {
                    open = false;
                }
            });
        });
        self.carbon.open = open;
        if let Some(id) = select {
            self.item = Some(id);
            self.carbon.open = false;
        }
        if let Some(a) = act {
            if let Err(e) = self.takeoff_carbon_act(&a) {
                self.carbon.msg = e;
            }
        }
    }

    /// The Carbon dialog's actions (also reachable through `takeoff.carbon`).
    pub fn takeoff_carbon_act(&mut self, name: &str) -> Result<(), String> {
        if name == "import" {
            self.carbon.want_import = true;
            return Ok(());
        }
        if name == "csv" || name == "price-csv" || name == "factors" {
            self.carbon.export = Some(name.to_string());
            return Ok(());
        }
        let (k, rest) = name.split_once(':').unwrap_or((name, ""));
        match k {
            "open" => self.carbon.open = true,
            "close" => self.carbon.open = false,
            "module" => {
                let (m, val) = rest.split_once(':').ok_or("takeoff.carbon: module:<a4|a5>:on|off")?;
                if m != "a4" && m != "a5" {
                    return Err("takeoff.carbon: only a4 and a5 can be switched".into());
                }
                let on = matches!(val, "on" | "true" | "1");
                let mut c = self.carbon_state();
                let mut mods: Vec<Value> = c.get("modules").and_then(|v| v.as_array()).cloned().unwrap_or_else(|| vec![json!("a1a3")]);
                mods.retain(|x| x.as_str() != Some(m));
                if on {
                    mods.push(json!(m));
                }
                if !mods.iter().any(|x| x.as_str() == Some("a1a3")) {
                    mods.push(json!("a1a3"));
                }
                if let Some(o) = c.as_object_mut() {
                    o.insert("modules".into(), Value::Array(mods));
                }
                self.tk.set_carbon(&c, &tx("eg14.undo.modules"))?;
            }
            "pick" => {
                let (item, val) = rest.split_once(':').ok_or("takeoff.carbon: pick:<itemId>:<rowId|none>")?;
                let mut c = self.carbon_state();
                if let Some(pk) = c.get_mut("pick").and_then(|v| v.as_object_mut()) {
                    if val == "-" || val == "auto" {
                        pk.remove(item);
                    } else {
                        pk.insert(item.to_string(), json!(val));
                    }
                }
                self.tk.set_carbon(&c, &tx("eg14.undo.pick"))?;
            }
            "clear" => {
                self.tk.set_carbon(&Value::Null, &tx("undo.carbon"))?;
            }
            "set" => {
                let raw: Value = serde_json::from_str(rest).map_err(|_| "takeoff.carbon: set:<JSON>")?;
                self.tk.set_carbon(&raw, &tx("undo.carbon"))?;
            }
            other => return Err(format!("takeoff.carbon: unknown action {other}")),
        }
        Ok(())
    }
}

impl crate::pdfview::PdfView {
    /// A carbon factor file chosen in the Carbon dialog: read JSON/CSV rows, overlay by id and store via `set_carbon`.
    pub fn takeoff_carbon_import(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let text = String::from_utf8(bytes.to_vec()).map_err(|_| "takeoff.carbon: the file is not text".to_string())?;
        let (rows, errors) = if name.to_ascii_lowercase().ends_with(".csv") {
            cc_takeoff::carbon_factors::read_table_csv(&text)
        } else {
            cc_takeoff::carbon_factors::read_table_json(&text)
        };
        if rows.is_empty() {
            return Err(format!(
                "takeoff.carbon: {name} has no factor rows ({})",
                errors.first().and_then(|e| e.get("code")).and_then(|v| v.as_str()).unwrap_or("empty")
            ));
        }
        self.sync_takeoff();
        let base = self.takeoff.tk.state.get("carbon").cloned().unwrap_or_else(cc_takeoff::carbon::empty_carbon);
        let mut c = cc_takeoff::carbon::read_carbon(&base).unwrap_or_else(cc_takeoff::carbon::empty_carbon);
        let mut existing: Vec<serde_json::Value> = c.get("rows").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for r in rows.iter().take(cc_takeoff::carbon::LIMIT_ROWS) {
            let id = r.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(slot) = existing.iter_mut().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id)) {
                *slot = r.clone();
            } else {
                existing.push(r.clone());
            }
        }
        existing.truncate(cc_takeoff::carbon::LIMIT_ROWS);
        if let Some(o) = c.as_object_mut() {
            o.insert("rows".into(), serde_json::Value::Array(existing));
        }
        self.takeoff.tk.set_carbon(&c, &tx("eg14.undo.import"))?;
        self.takeoff.message = format!("Carbon factors: {} rows imported.", rows.len());
        Ok(())
    }
}

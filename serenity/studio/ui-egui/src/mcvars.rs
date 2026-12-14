//! Model › Variables… (0.14 MW.274; variables-ui.js): a panel over the view (not modal) to add, rename, change and
//! delete the model's named sizes, with the computed value of each, Copy as CSV and Paste from CSV. The store and its
//! rules are cc_m3d::variables; the length fields and value box read the names through mcact's parse helpers.
//!
//! Actions (`model.edit=<action>`): variables (opens), vars-close, vars-add:{"name","value"},
//! vars-rename:{"from","to"}, vars-set:{"name","text"}, vars-delete:<name>, vars-copy:<n> (the dialog has put the CSV on
//! the clipboard), vars-paste-toggle, vars-paste-go (reads the dialog's CSV box), vars-copied:<n>.

use cc_m3d::variables::{
    MAX_NAME, MAX_TEXT, OpResult, SkippedRow, Variable, add_variable, closest, eval_all, import_rows, name_key, parse_csv, remove_variable,
    rename_variable, set_text, to_csv, used_in,
};
use serde_json::Value;

use crate::modelcraft::{ModelView, mt};

#[derive(Clone, Debug)]
pub struct VarRow {
    pub orig: String,
    pub name: String,
    pub text: String,
}

/// The Variables panel: its rows, the new-variable fields, status and paste box.
#[derive(Clone, Debug, Default)]
pub struct VarsDlg {
    pub rows: Vec<VarRow>,
    pub new_name: String,
    pub new_text: String,
    pub status: String,
    pub bad: bool,
    pub paste_open: bool,
    pub csv: String,
    /// what was typed in this visit that used a name: key → the text
    pub last_used: std::collections::HashMap<String, String>,
}

fn why(model: &cc_m3d::Model, code: &str, text: &str, chain: &[String], pos: Option<usize>) -> String {
    if code == "loop" {
        return mt("vars.err.loop", &[("chain", &chain.join(" → "))]);
    }
    if code == "name" {
        let names: Vec<String> = model.variables.iter().map(|v| v.name.clone()).collect();
        return match closest(text, &names) {
            Some(near) => mt("m3d.vars.err.name_near", &[("pos", "1"), ("text", text), ("near", &near)]),
            None => mt("m3d.vars.err.name", &[("pos", "1"), ("text", text)]),
        };
    }
    if code == "broken" {
        return mt("m3d.vars.err.broken", &[("pos", "1"), ("text", text)]);
    }
    if code.starts_with("badname_") || matches!(code, "exists" | "novalue" | "full") {
        return mt(&format!("vars.err.{code}"), &[("text", text)]);
    }
    mt(&format!("calc.err.{code}"), &[("pos", &(pos.unwrap_or(0) + 1).to_string()), ("text", text)])
}

impl ModelView {
    /// A length typed in a panel or the value box, with the model's variables in play.
    pub fn parse_len(&self, text: &str) -> Option<f64> {
        let model = &self.tools.host.model;
        let u = model.units.clone();
        let names = cc_m3d_tools::units::variable_names(&model.variables, &u);
        cc_m3d_tools::units::parse_length_named(text, &u, names.as_ref())
    }

    pub fn vars_act(&mut self, name: &str, arg: &str) -> Option<Result<(), String>> {
        let r = match name {
            "variables" => {
                self.vars_open();
                Ok(())
            }
            "vars-close" => {
                self.vars_dlg = None;
                Ok(())
            }
            "vars-add" => {
                let j: Value = match serde_json::from_str(arg) {
                    Ok(j) => j,
                    Err(_) => return Some(Err("model.edit: vars-add:{\"name\",\"value\"}".into())),
                };
                let n = j.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                let tx = j.get("value").and_then(Value::as_str).unwrap_or("").to_string();
                let u = self.tools.host.model.units.clone();
                let vars = self.tools.host.model.variables.clone();
                let mut atom = |x: &str| cc_m3d_tools::units::length_atom_value(x, &u);
                let res = add_variable(&vars, &n, &tx, &mut atom, cc_m3d::units::unit_scale(&u), &cc_m3d_tools::units::taken_name);
                self.vars_done(res, mt("vars.set", &[("name", &n.trim()), ("value", &tx.trim().trim_start_matches('=').trim_start())]));
                Ok(())
            }
            "vars-rename" => {
                let j: Value = match serde_json::from_str(arg) {
                    Ok(j) => j,
                    Err(_) => return Some(Err("model.edit: vars-rename:{\"from\",\"to\"}".into())),
                };
                let from = j.get("from").and_then(Value::as_str).unwrap_or("").to_string();
                let to = j.get("to").and_then(Value::as_str).unwrap_or("").to_string();
                let vars = self.tools.host.model.variables.clone();
                let res = rename_variable(&vars, &from, &to, &cc_m3d_tools::units::taken_name);
                let old_text = vars.iter().find(|v| name_key(&v.name) == name_key(&from)).map(|v| v.text.clone()).unwrap_or_default();
                let ok = res.ok;
                let to_clean = to.trim().to_string();
                self.vars_done(res, mt("vars.set", &[("name", &to_clean), ("value", &old_text)]));
                if ok {
                    self.vars_refresh_rows();
                }
                Ok(())
            }
            "vars-set" => {
                let j: Value = match serde_json::from_str(arg) {
                    Ok(j) => j,
                    Err(_) => return Some(Err("model.edit: vars-set:{\"name\",\"text\"}".into())),
                };
                let n = j.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                let tx = j.get("text").and_then(Value::as_str).unwrap_or("").to_string();
                let u = self.tools.host.model.units.clone();
                let vars = self.tools.host.model.variables.clone();
                let mut atom = |x: &str| cc_m3d_tools::units::length_atom_value(x, &u);
                let res = set_text(&vars, &n, &tx, &mut atom, cc_m3d::units::unit_scale(&u));
                self.vars_done(res, mt("vars.set", &[("name", &n), ("value", &tx.trim())]));
                self.vars_refresh_rows();
                Ok(())
            }
            "vars-delete" => {
                let vars = self.tools.host.model.variables.clone();
                let res = remove_variable(&vars, arg);
                let msg = mt("vars.deleted", &[("name", arg)]);
                self.vars_done(res, msg);
                self.vars_refresh_rows();
                Ok(())
            }
            "vars-copied" => {
                let msg = mt("vars.copied", &[("n", arg)]);
                if let Some(d) = self.vars_dlg.as_mut() {
                    d.status = msg.clone();
                    d.bad = false;
                }
                self.print(msg);
                Ok(())
            }
            "vars-paste-toggle" => {
                if let Some(d) = self.vars_dlg.as_mut() {
                    d.paste_open = !d.paste_open;
                    if d.paste_open {
                        d.csv.clear();
                    }
                }
                Ok(())
            }
            "vars-paste-go" => {
                let csv = self.vars_dlg.as_ref().map(|d| d.csv.clone()).unwrap_or_default();
                let rows = parse_csv(&csv);
                let u = self.tools.host.model.units.clone();
                let vars = self.tools.host.model.variables.clone();
                let mut atom = |x: &str| cc_m3d_tools::units::length_atom_value(x, &u);
                let r = import_rows(&vars, &rows, &mut atom, cc_m3d::units::unit_scale(&u), &cc_m3d_tools::units::taken_name);
                if r.added > 0 || r.changed > 0 {
                    let next = r.vars.clone();
                    let _ = self.tools.host.model.change(&mt("vars.undo", &[]), |m| {
                        m.variables = next;
                        Ok(())
                    });
                }
                let mut parts = vec![mt("vars.paste.done", &[("added", &r.added.to_string()), ("changed", &r.changed.to_string())])];
                if !r.skipped.is_empty() {
                    let list: Vec<String> = r
                        .skipped
                        .iter()
                        .take(10)
                        .map(|s: &SkippedRow| format!("{} ({})", s.name, why(&self.tools.host.model, &s.code, &s.text, &s.chain, s.pos)))
                        .collect();
                    parts.push(mt("vars.paste.skipped", &[("list", &list.join("; "))]));
                }
                let msg = parts.join(" ");
                if let Some(d) = self.vars_dlg.as_mut() {
                    d.status = msg.clone();
                    d.bad = !r.skipped.is_empty();
                    if r.skipped.is_empty() {
                        d.paste_open = false;
                    }
                }
                if r.skipped.is_empty() {
                    self.print(msg);
                }
                self.vars_refresh_rows();
                Ok(())
            }
            _ => return None,
        };
        Some(r)
    }

    fn vars_open(&mut self) {
        if self.vars_dlg.is_some() {
            return;
        }
        let mut d = VarsDlg::default();
        for v in &self.tools.host.model.variables {
            d.rows.push(VarRow { orig: v.name.clone(), name: v.name.clone(), text: v.text.clone() });
        }
        self.vars_dlg = Some(d);
    }

    fn vars_refresh_rows(&mut self) {
        let vars = self.tools.host.model.variables.clone();
        if let Some(d) = self.vars_dlg.as_mut() {
            d.rows = vars.iter().map(|v| VarRow { orig: v.name.clone(), name: v.name.clone(), text: v.text.clone() }).collect();
        }
    }

    fn vars_done(&mut self, r: OpResult, ok_msg: String) {
        if !r.ok {
            let msg = why(&self.tools.host.model, &r.code, &r.text, &r.chain, r.pos);
            if let Some(d) = self.vars_dlg.as_mut() {
                d.status = msg;
                d.bad = true;
            }
            return;
        }
        let next = r.vars;
        let _ = self.tools.host.model.change(&mt("vars.undo", &[]), |m| {
            m.variables = next;
            Ok(())
        });
        if let Some(d) = self.vars_dlg.as_mut() {
            d.status = ok_msg.clone();
            d.bad = false;
        }
        self.print(ok_msg);
    }

    /// The Variables panel.
    pub fn vars_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(mut d) = self.vars_dlg.clone() else { return };
        let u = self.tools.host.model.units.clone();
        let model_vars = self.tools.host.model.variables.clone();
        let mut a: Option<String> = None;
        crate::shell::Dialog::new(mt("vars.title", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(mt("vars.intro", &[])).small());
                if model_vars.is_empty() {
                    ui.label(mt("vars.none", &[]));
                } else {
                    let eval = {
                        let mut atom = |x: &str| cc_m3d_tools::units::length_atom_value(x, &u);
                        eval_all(&model_vars, &mut atom, cc_m3d::units::unit_scale(&u))
                    };
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        egui::Grid::new("mc-vars").striped(true).num_columns(5).show(ui, |ui| {
                            for h in ["vars.name", "vars.value", "vars.result", "vars.used", ""] {
                                ui.label(egui::RichText::new(mt(h, &[])).strong());
                            }
                            ui.end_row();
                            for (i, row) in d.rows.iter_mut().enumerate() {
                                let orig = row.orig.clone();
                                let rn = ui.add(crate::shell::field(&mut row.name).desired_width(100.0).id_salt(("varn", i)));
                                if rn.lost_focus() && row.name.trim() != orig {
                                    a = Some(format!("vars-rename:{}", serde_json::json!({"from": orig, "to": row.name.trim()})));
                                }
                                let rt = ui.add(crate::shell::field(&mut row.text).desired_width(140.0).id_salt(("vart", i)));
                                if rt.lost_focus() && row.text.trim() != orig {
                                    a = Some(format!("vars-set:{}", serde_json::json!({"name": orig, "text": row.text.trim()})));
                                }
                                let key = name_key(&orig);
                                let result = match (eval.values.get(&key), eval.errors.get(&key)) {
                                    (Some(v), _) => {
                                        if v.unit {
                                            cc_m3d::units::format_length(v.value, &u)
                                        } else {
                                            cc_m3d::js::num_str(v.value)
                                        }
                                    }
                                    (_, Some(e)) => why(&self.tools.host.model, &e.code, &e.text, &e.chain, e.pos),
                                    _ => String::new(),
                                };
                                ui.label(result);
                                let last = self.vars_last.get(&key).cloned().unwrap_or_else(|| mt("vars.used.none", &[]));
                                ui.label(egui::RichText::new(last).small());
                                if ui.small_button("×").on_hover_text(mt("vars.delete", &[("name", &orig)])).clicked() {
                                    a = Some(format!("vars-delete:{orig}"));
                                }
                                ui.end_row();
                            }
                        });
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add(crate::shell::field(&mut d.new_name).hint_text(mt("vars.name", &[])).desired_width(100.0).char_limit(MAX_NAME));
                    ui.add(crate::shell::field(&mut d.new_text).hint_text(mt("vars.value", &[])).desired_width(140.0).char_limit(MAX_TEXT));
                    if ui.add(crate::shell::Btn::primary(mt("vars.add", &[]))).clicked() {
                        a = Some(format!("vars-add:{}", serde_json::json!({"name": d.new_name, "value": d.new_text})));
                    }
                });
                if !d.status.is_empty() {
                    if d.bad {
                        ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), &d.status);
                    } else {
                        ui.label(egui::RichText::new(&d.status).small());
                    }
                }
                if d.paste_open {
                    ui.label(egui::RichText::new(mt("vars.paste.label", &[])).small());
                    ui.add(egui::TextEdit::multiline(&mut d.csv).desired_rows(4).desired_width(300.0));
                    if ui.add(crate::shell::Btn::primary(mt("vars.paste.go", &[]))).clicked() {
                        a = Some("vars-paste-go".into());
                    }
                }
                ui.label(egui::RichText::new(mt("vars.note", &[])).small());
                ui.label(egui::RichText::new(mt("vars.note.save", &[])).small());
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(mt("vars.paste", &[]))).clicked() {
                        a = Some("vars-paste-toggle".into());
                    }
                    if ui.add(crate::shell::Btn::new(mt("vars.copy", &[]))).clicked() {
                        let vars: Vec<Variable> = model_vars.clone();
                        ui.ctx().copy_text(to_csv(&vars));
                        a = Some(format!("vars-copied:{}", vars.len()));
                    }
                    if ui.add(crate::shell::Btn::new(mt("vars.close", &[]))).clicked() {
                        a = Some("vars-close".into());
                    }
                });
            });
        self.vars_dlg = Some(d);
        if a.is_some() {
            *act = a;
        }
        let _ = used_in;
    }
}

#[cfg(test)]
mod tests {
    use crate::mcedit::testkit::groups;

    #[test]
    fn variables_panel_add_set_rename_delete_paste() {
        let mut v = groups(&[0.0]);
        v.act("units:mm").unwrap();
        v.act("variables").unwrap();
        assert!(v.vars_dlg.is_some());
        v.act(r#"vars-add:{"name":"width","value":"2.4m"}"#).unwrap();
        assert_eq!(v.tools.host.model.variables.len(), 1);
        v.act(r#"vars-add:{"name":"shelf","value":"18mm"}"#).unwrap();
        assert_eq!(v.tools.host.model.variables.len(), 2);
        v.act(r#"vars-add:{"name":"width","value":"1"}"#).unwrap();
        assert!(v.vars_dlg.as_ref().is_some_and(|d| d.bad), "a taken name is refused in the panel");
        v.act(r#"vars-add:{"name":"half","value":"width/2"}"#).unwrap();
        v.act(r#"vars-set:{"name":"width","text":"half*2"}"#).unwrap();
        assert!(v.vars_dlg.as_ref().is_some_and(|d| d.bad), "a loop is refused");
        v.act(r#"vars-set:{"name":"width","text":"3m"}"#).unwrap();
        assert_eq!(v.tools.host.model.variables[0].text, "3m");
        v.act(r#"vars-rename:{"from":"width","to":"breite"}"#).unwrap();
        assert_eq!(v.tools.host.model.variables[0].name, "breite");
        assert!(v.tools.host.model.variables.iter().any(|x| x.name == "half" && x.text == "breite/2"));
        v.act("vars-delete:shelf").unwrap();
        assert_eq!(v.tools.host.model.variables.len(), 2);
        v.act("vars-paste-toggle").unwrap();
        if let Some(d) = v.vars_dlg.as_mut() {
            d.csv = "a,1\nb,2\n".into();
        }
        v.act("vars-paste-go").unwrap();
        assert!(v.tools.host.model.variables.len() >= 3);
        // a length field reads the names
        assert!(v.parse_len("breite/2").is_some());
        v.act("vars-close").unwrap();
        assert!(v.vars_dlg.is_none());
    }
}

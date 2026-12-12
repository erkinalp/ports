//! CadCraft's Print dialog: the settings one print job carries, ported in shape from `craft-libs`' `craft-print`
//! (`Job`, `Duplex`, `OutputColor`, its saved presets) — the print dialog the Craft apps share so a print never goes
//! through the system's. The job model is `cc-print`'s; this file is only the dialog over it.
//!
//! The page itself is the drawing's page setup: paper, area, scale, offset and plot style are the Plot dialog's, so
//! printing never keeps a second set of them. This slice saves that page as a PDF (the Plot dialog's own path, with
//! the job's colour); the IPP transport reads the same `PrintJob` once it lands, and the preset row carries over
//! unchanged.
//!
//! Every control is a `print.*` command, so the CLI and assistants reach the same job.

use cc_print::{Colour, Duplex, Presets, PrintJob};

use crate::{Params, UiApp};

/// The dialog's settings (craft-print's job, plus the preset row's state).
#[derive(Clone, Debug)]
pub struct PrintDlg {
    pub open: bool,
    /// What the dialog's controls edit; the PDF path uses its colour, the transport its whole set.
    pub job: PrintJob,
    /// This session's named presets (the drawing's own saved ones come with the transport, where a job can be resent).
    pub presets: Presets,
    /// The name typed in the preset row's Save field.
    pub preset_name: String,
    /// The preset the row shows.
    pub sel: String,
    /// The last action's line, under the controls.
    pub status: String,
}

impl Default for PrintDlg {
    fn default() -> PrintDlg {
        PrintDlg {
            open: false,
            job: PrintJob::default(),
            presets: Presets::new(),
            preset_name: String::new(),
            sel: String::new(),
            status: String::new(),
        }
    }
}

/// UI commands of the dialog.
pub const COMMANDS: &[(&str, &str, &str, &str)] = &[
    ("print.open", "Print", "", "{} → opens the Print dialog (the PRINT command does the same)"),
    ("print.close", "Close the Print dialog", "", "{}"),
    (
        "print.set",
        "Print: set an option",
        "",
        "{name: \"copies=<1-999>\" | \"collate=on|off\" | \"duplex=default|off|long-edge|short-edge\" | \"ink=default|colour|monochrome\" | \"printer=<queue>\"}",
    ),
    ("print.doc", "Print: save the job as a PDF", "", "{} → the page setup's sheet as a PDF, in the job's colour"),
    ("print.preset.save", "Print: save the settings as a preset", "", "{name: string}"),
    ("print.preset.apply", "Print: use a preset", "", "{name: string}"),
    ("print.preset.delete", "Print: delete a preset", "", "{name: string}"),
];

fn t(k: &str) -> String {
    crate::edit::lang_text(k, &[])
}

/// The dialog's commands.
pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    match id {
        "print.open" => {
            app.print.open = true;
            Ok(())
        }
        "print.close" => {
            app.print.open = false;
            Ok(())
        }
        "print.set" => set(app, params.name.as_deref().unwrap_or("")),
        "print.doc" => doc(app),
        "print.preset.save" => {
            let name = params.name.clone().unwrap_or_else(|| app.print.preset_name.clone());
            print_preset_save(app, &name)
        }
        "print.preset.apply" => {
            let name = params.name.clone().unwrap_or_else(|| app.print.sel.clone());
            print_preset_apply(app, &name)
        }
        "print.preset.delete" => {
            let name = params.name.clone().unwrap_or_else(|| app.print.sel.clone());
            print_preset_delete(app, &name)
        }
        _ => Err(format!("print: unknown command {id}")),
    }
}

/// `print.set`: one option, as `plot.set` takes them.
fn set(app: &mut UiApp, spec: &str) -> Result<(), String> {
    let (key, value) = spec.split_once('=').ok_or_else(|| format!("print.set: expected key=value, got {spec:?}"))?;
    let d = &mut app.print;
    match key {
        "copies" => d.job.copies = value.trim().parse::<u32>().map_err(|_| format!("print.set: copies={value:?} is not a number"))?,
        "collate" => d.job.collate = !matches!(value.trim(), "off" | "false" | "0" | "no"),
        "duplex" => {
            let v = value.trim();
            d.job.duplex = if v.is_empty() || v == "default" {
                None
            } else {
                Some(Duplex::parse(v).ok_or_else(|| format!("print.set: duplex={v:?}"))?)
            };
        }
        "ink" | "colour" | "color" => {
            let v = value.trim();
            d.job.colour =
                if v.is_empty() || v == "default" { None } else { Some(Colour::parse(v).ok_or_else(|| format!("print.set: ink={v:?}"))?) };
        }
        "printer" => {
            let v = value.trim();
            d.job.printer = if v.is_empty() { None } else { Some(v.to_string()) };
        }
        other => return Err(format!("print.set: unknown option {other:?}")),
    }
    d.status.clear();
    Ok(())
}

/// `print.doc`: the current sheet as a PDF, in the job's colour (copies, duplex and collation are the transport's;
/// the PDF is the page the transport sends).
fn doc(app: &mut UiApp) -> Result<(), String> {
    if app.editor.is_none() {
        app.print.status = t("app.print.nothing");
        return Ok(());
    }
    let mono = app.print.job.colour == Some(Colour::Monochrome);
    let before = app.plot.mono;
    app.plot.mono = mono;
    let outcome = crate::plotdlg::save(app, None);
    app.plot.mono = before;
    match outcome {
        Ok(()) => {
            app.print.status = app.plot.status.clone();
            Ok(())
        }
        Err(e) => {
            app.print.status = e.clone();
            Err(e)
        }
    }
}

fn print_preset_save(app: &mut UiApp, name: &str) -> Result<(), String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("print.preset.save: the preset needs a name".into());
    }
    let job = app.print.job.clone();
    let d = &mut app.print;
    if !d.presets.set(&name, job) {
        return Err("print.preset.save: the preset needs a name".into());
    }
    d.sel = name.clone();
    d.preset_name = name;
    d.status = String::new();
    Ok(())
}

fn print_preset_apply(app: &mut UiApp, name: &str) -> Result<(), String> {
    let d = &mut app.print;
    let job = d.presets.get(name).cloned().ok_or_else(|| format!("print.preset.apply: no preset named {name:?}"))?;
    d.job = job;
    d.sel = name.to_string();
    d.status = String::new();
    Ok(())
}

fn print_preset_delete(app: &mut UiApp, name: &str) -> Result<(), String> {
    let d = &mut app.print;
    if !d.presets.remove(name) {
        return Err(format!("print.preset.delete: no preset named {name:?}"));
    }
    if d.sel == name {
        d.sel = d.presets.names().first().map(|n| (*n).to_string()).unwrap_or_default();
    }
    d.status = String::new();
    Ok(())
}

/// The dialog.
pub fn window(app: &mut UiApp, ctx: &egui::Context) {
    if !app.print.open {
        return;
    }
    let tok = app.tokens;
    let mut open = true;
    let mut close = false;
    let mut do_doc = false;
    {
        let p = &mut app.print;
        crate::shell::Dialog::new(t("app.print.title"))
            .open(&mut open)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .collapsible(false)
            .show(ctx, |ui| {
                ui.set_width(330.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                crate::shell::note(ui, &tok, &t("app.print.destination.pdf"));
                egui::Grid::new("print_job").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(t("app.print.copies"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut p.job.copies).range(1..=cc_print::MAX_COPIES));
                        ui.checkbox(&mut p.job.collate, t("app.print.collate"));
                    });
                    ui.end_row();
                    ui.label(t("app.print.duplex"));
                    let cur = match p.job.duplex {
                        None => t("app.print.duplex.default"),
                        Some(Duplex::Off) => t("app.print.duplex.off"),
                        Some(Duplex::LongEdge) => t("app.print.duplex.long"),
                        Some(Duplex::ShortEdge) => t("app.print.duplex.short"),
                    };
                    egui::ComboBox::from_id_salt("print_duplex").width(190.0).selected_text(cur).show_ui(ui, |ui| {
                        if ui.selectable_label(p.job.duplex.is_none(), t("app.print.duplex.default")).clicked() {
                            p.job.duplex = None;
                        }
                        for (v, k) in [
                            (Duplex::Off, "app.print.duplex.off"),
                            (Duplex::LongEdge, "app.print.duplex.long"),
                            (Duplex::ShortEdge, "app.print.duplex.short"),
                        ] {
                            if ui.selectable_label(p.job.duplex == Some(v), t(k)).clicked() {
                                p.job.duplex = Some(v);
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(t("app.print.colour"));
                    let cur = match p.job.colour {
                        None => t("app.print.colour.default"),
                        Some(Colour::Colour) => t("app.print.colour.colour"),
                        Some(Colour::Monochrome) => t("app.print.colour.mono"),
                    };
                    egui::ComboBox::from_id_salt("print_colour").width(190.0).selected_text(cur).show_ui(ui, |ui| {
                        if ui.selectable_label(p.job.colour.is_none(), t("app.print.colour.default")).clicked() {
                            p.job.colour = None;
                        }
                        for (v, k) in [(Colour::Colour, "app.print.colour.colour"), (Colour::Monochrome, "app.print.colour.mono")] {
                            if ui.selectable_label(p.job.colour == Some(v), t(k)).clicked() {
                                p.job.colour = Some(v);
                            }
                        }
                    });
                    ui.end_row();
                });
                ui.add_space(8.0);
                crate::shell::sec_break_in(ui, &tok);
                egui::Grid::new("print_presets").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(t("app.print.presets"));
                    let names: Vec<String> = p.presets.names().into_iter().map(str::to_string).collect();
                    let sel = if p.sel.is_empty() { names.first().cloned().unwrap_or_default() } else { p.sel.clone() };
                    egui::ComboBox::from_id_salt("print_preset_sel")
                        .width(150.0)
                        .selected_text(if sel.is_empty() { t("app.print.preset.none") } else { sel.clone() })
                        .show_ui(ui, |ui| {
                            for n in &names {
                                if ui.selectable_label(sel == *n, n).clicked() {
                                    p.sel = n.clone();
                                }
                            }
                        });
                    ui.end_row();
                    ui.label(t("app.print.preset.name"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut p.preset_name).desired_width(150.0).hint_text(t("app.print.preset.ph")));
                        if ui.add_enabled(!p.preset_name.trim().is_empty(), crate::shell::Btn::new(t("app.print.preset.save"))).clicked() {
                            let name = p.preset_name.clone();
                            p.presets.set(&name, p.job.clone());
                            p.sel = name;
                        }
                    });
                    ui.end_row();
                    ui.label("");
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!sel.is_empty(), crate::shell::Btn::new(t("app.print.preset.apply"))).clicked() {
                            if let Some(job) = p.presets.get(&sel).cloned() {
                                p.job = job;
                            }
                        }
                        if ui.add_enabled(!sel.is_empty(), crate::shell::Btn::new(t("app.print.preset.delete"))).clicked() {
                            p.presets.remove(&sel);
                            p.sel = p.presets.names().first().map(|n| (*n).to_string()).unwrap_or_default();
                        }
                    });
                    ui.end_row();
                });
                if !p.status.is_empty() {
                    ui.add_space(6.0);
                    ui.label(&p.status);
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.add(crate::shell::Btn::primary(t("app.print.pdf"))).clicked() {
                        do_doc = true;
                    }
                    if ui.add(crate::shell::Btn::new(t("ui.close"))).clicked() {
                        close = true;
                    }
                });
            });
    }
    if !open || close {
        app.print.open = false;
    }
    if do_doc {
        let _ = run(app, "print.doc", &Params::default());
    }
}

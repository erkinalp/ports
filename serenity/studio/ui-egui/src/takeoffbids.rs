//! TakeoffCraft's bid packages, leveling and the send-for-bids dialog (bids-ui.js + dialogs-ui.js `levelDialog`), on the
//! sheet view: the Bid leveling button in the panel opens the packages window (one per CSI division: scope CSV, Send for
//! bids…, Get prices, each request's line and review summary, the bids side by side on the same scope with plugs, the
//! low bid, bid edits, the left-out items, Use / remove, and the add-a-bid row), and Send for bids… opens the send
//! dialog (title, project, message, due, seal + opening time, the sheets checkbox enabled only when the package has
//! marks, invitees, the subcontractor contacts when connected, the connection line, Send). The state and actions are
//! `cc_takeoff::bids_ui` (tested there with a stub transport); this file is the widgets and the `takeoff.bids` command.
//!
//! `takeoff.bids` name = one of:
//! - `level` — open the Bid packages and leveling window (the button in the panel does the same); `close` closes both.
//! - `open:<pkg key>` — the Send for bids dialog for a package (`open:` for the no-CSI package); `field:<name>=<text>`
//!   (title, project, message, due, seal, opens, sheets, people); `pick:<sub uuid>:<email>=on|off`;
//!   `connect` (the Connect button); `subs` (load the subcontractor list); `send`.
//! - `get:<pkg key>` (or `getall`) — Get prices: the requests' reviews into the bids (`merge_review`).
//! - `review:<request uuid>|<the review JSON>` — merge one review the same way (a scratch response, for tests).
//! - `csv:<pkg key>` — the package's scope CSV (saved through the view's outbox).
//! - `addbid:<pkg key>|<bidder>|<amount>`, `bidder:<bid id>=<text>`, `amount:<bid id>=<text>`,
//!   `left:<bid id>:<item id>=on|off`, `removebid:<bid id>`, `award:<pkg key>|<bid id or ->`.
//!
//! There is no shell sign-in in this build: the dialog's connection is none and the Connect button says a tab opened
//! (the browser tab's token and the shell's cloud bridge are not wired here), so Send and Get prices say to connect
//! first, as 0.7 does in an unsigned-in browser tab. The engine's send and get-prices flows are complete over any
//! `BidsTransport` (`cc_live::bids::BidsHttp` on the desktop).

use std::collections::HashMap;

use cc_io_takeoff::bidsheets::{SheetsFile, package_sheets_pdf};
use cc_takeoff::bids_ui::{SheetPdf, get_prices_text, review_info_text};
use cc_takeoff::bidsend::{BidRequest, BidResponse, BidsTransport, TransportError};
use cc_takeoff::i18n::{F, t, tf, tn};
use cc_takeoff::jv;
use cc_takeoff::level::{add_bid, bid_packages, leveling, package_csv, remove_bid, set_award, update_bid};
use cc_takeoff::model::base_estimate;
use cc_takeoff::units as U;
use egui::RichText;
use serde_json::{Value, json};

use crate::pdfview::PdfView;
use crate::takeofftools::{TakeoffMode, safe_name};
use crate::theme::Tokens;

/// The transport this build calls the bid API with: none (every call fails offline). The engine takes any
/// `BidsTransport`; a shell with an account passes `cc_live::bids::BidsHttp` there.
struct NoTransport;
impl BidsTransport for NoTransport {
    fn call(&self, _req: &BidRequest) -> Result<BidResponse, TransportError> {
        Err(TransportError::Failed("offline".into()))
    }
}

/// The form's time zone name (`Intl.DateTimeFormat().resolvedOptions().timeZone`): the zone `TZ` names, else the
/// system's `/etc/timezone` / `/etc/localtime`, else UTC.
pub fn tz_name() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(tz) = std::env::var("TZ")
            && !tz.trim().is_empty()
        {
            return tz.trim().trim_start_matches(':').to_string();
        }
        if let Ok(text) = std::fs::read_to_string("/etc/timezone") {
            let name = text.trim();
            if !name.is_empty() {
                return name.to_string();
            }
        }
        if let Ok(link) = std::fs::read_link("/etc/localtime")
            && let Some(name) = link.to_str().and_then(|p| p.split("zoneinfo/").nth(1))
            && !name.is_empty()
        {
            return name.to_string();
        }
    }
    "UTC".to_string()
}

/// A text field that keeps what is typed while it differs from the model's value and commits on losing focus (Enter):
/// `(the committed text, the text now in the field)`.
fn edit_field(
    ui: &mut egui::Ui,
    edits: &mut HashMap<String, (String, String)>,
    key: &str,
    value: &str,
    width: f32,
) -> (Option<String>, String) {
    let e = edits.entry(key.to_string()).or_insert_with(|| (value.to_string(), value.to_string()));
    if e.0 != value {
        *e = (value.to_string(), value.to_string());
    }
    let r = ui.add(crate::shell::field(&mut e.1).desired_width(width));
    let commit = (r.lost_focus() && e.1 != e.0).then(|| e.1.clone());
    (commit, e.1.clone())
}

fn division_title(k: &str) -> String {
    if k.is_empty() { t("csi.div.none") } else { cc_io_takeoff::export::division_title(k) }
}

fn pkg_label(pkg: &Value) -> String {
    let key = jv::str(pkg.get("key")).unwrap_or("");
    let title = jv::to_string(pkg.get("title"));
    if key.is_empty() { title } else { format!("{key} {title}") }
}

fn cents(text: &str) -> Result<f64, String> {
    let r = U::parse_rate(text)?;
    Ok(cc_m3d::js::round(r / 100.0))
}

impl TakeoffMode {
    /// The panel's Bid leveling row (the window itself is drawn by [`PdfView::bids_windows`]).
    pub fn bids_row(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        ui.separator();
        if ui.add(crate::shell::Btn::new(t("lvl.sheet"))).on_hover_text(t("lvl.h")).clicked() {
            self.bids_level = true;
        }
        if !self.bids_msg.is_empty() {
            ui.label(RichText::new(&self.bids_msg).small().color(tok.text_dim));
        }
    }
}

impl PdfView {
    /// One `takeoff.bids` action (headless, the control channel, scripts) or a widget's deferred action.
    pub fn bid_act(&mut self, name: &str) -> Result<(), String> {
        let (id, rest) = name.split_once(':').unwrap_or((name, ""));
        match id {
            "level" => {
                self.takeoff.bids_level = true;
                let has_reqs = jv::arr(self.takeoff.tk.state.get("bidreqs")).is_some_and(|a| !a.is_empty());
                if has_reqs && self.takeoff.bids.connected() {
                    let out = self.takeoff.bids.get_prices(&mut self.takeoff.tk, &NoTransport, None, true);
                    if out.added.saturating_add(out.updated) > 0 {
                        self.takeoff.bids_msg =
                            tf("lvl.get.done", &[("added", F::N(out.added as f64)), ("updated", F::N(out.updated as f64))]);
                    }
                }
            }
            "close" => {
                self.takeoff.bids_level = false;
                self.takeoff.bids.open = false;
            }
            "open" => {
                let state = self.takeoff.tk.state.clone();
                let title = |k: &str| division_title(k);
                let est = base_estimate(&state).to_json();
                let pkgs = bid_packages(&state, &est, Some(&title));
                let pkg = pkgs
                    .iter()
                    .find(|p| jv::str(p.get("key")).unwrap_or("") == rest)
                    .cloned()
                    .ok_or_else(|| format!("takeoff.bids: no bid package {rest}"))?;
                let now = cc_clock::now_ms();
                let locale = cc_lang::locale().code().to_string();
                let zone = self.zone;
                self.takeoff.bids.open_send(&state, &pkg, now, zone, &locale, "", &tz_name());
                if self.takeoff.bids.connected() && self.takeoff.bids.subs.is_none() {
                    self.takeoff.bids.load_subcontractors(&NoTransport);
                }
            }
            "field" => {
                let (field, value) = rest.split_once('=').ok_or("takeoff.bids: field:<name>=<text>")?;
                if !self.takeoff.bids.set_field(field, value) {
                    return Err(format!("takeoff.bids: unknown field {field} (title, project, message, due, seal, opens, sheets, people)"));
                }
            }
            "pick" => {
                let (key, on) = rest.rsplit_once('=').ok_or("takeoff.bids: pick:<uuid>:<email>=on|off")?;
                let (uuid, email) = key.split_once(':').ok_or("takeoff.bids: pick:<uuid>:<email>=on|off")?;
                self.takeoff.bids.pick(uuid, email, on == "on");
            }
            "connect" => self.takeoff.bids.connect_clicked(),
            "subs" => self.takeoff.bids.load_subcontractors(&NoTransport),
            "send" => {
                // the open PDFs and the takeoff as the caller of packageSheetsPdf gives them
                let files: Vec<SheetsFile> = self.files().into_iter().map(|f| SheetsFile::pdf(f.hash(), (*f.bytes).clone())).collect();
                let state = self.takeoff.tk.state.clone();
                let item_ids: Vec<String> = self
                    .takeoff
                    .bids
                    .pkg
                    .get("items")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|x| jv::str(x.get("itemId")).map(str::to_string)).collect())
                    .unwrap_or_default();
                let mut labels: HashMap<String, String> = HashMap::new();
                if let Some(items) = self.takeoff.bids.pkg.get("items").and_then(Value::as_array) {
                    for x in items {
                        if let Some(sheets) = x.get("sheets").and_then(Value::as_array) {
                            for sh in sheets {
                                let k = jv::to_string(Some(sh));
                                labels.entry(k.clone()).or_insert_with(|| self.takeoff.sheet_label(&k));
                            }
                        }
                    }
                }
                if let Some(sheets) = self.takeoff.bids.pkg.get("sheets").and_then(Value::as_array) {
                    for sh in sheets {
                        let k = jv::to_string(Some(sh));
                        labels.entry(k.clone()).or_insert_with(|| self.takeoff.sheet_label(&k));
                    }
                }
                let label = |k: &str| labels.get(k).cloned().unwrap_or_else(|| k.to_string());
                let mut sheet_pdf = |_pkg: &Value| {
                    package_sheets_pdf(&files, &state, &item_ids, true).map(|o| o.map(|s| SheetPdf { bytes: s.bytes, pages: s.pages }))
                };
                let out = self.takeoff.bids.send(&mut self.takeoff.tk, &NoTransport, Some(&label), &mut sheet_pdf);
                if let Some(o) = out {
                    self.takeoff.message = o.message;
                } else if !self.takeoff.bids.status.is_empty() {
                    self.takeoff.message = self.takeoff.bids.status.clone();
                }
            }
            "get" => {
                let key = (!rest.is_empty()).then_some(rest);
                let out = self.takeoff.bids.get_prices(&mut self.takeoff.tk, &NoTransport, key, false);
                self.takeoff.bids_msg = get_prices_text(&out);
                if !self.takeoff.bids.status.is_empty() {
                    self.takeoff.message = self.takeoff.bids.status.clone();
                }
            }
            "getall" => {
                let out = self.takeoff.bids.get_prices(&mut self.takeoff.tk, &NoTransport, None, false);
                self.takeoff.bids_msg = get_prices_text(&out);
                if !self.takeoff.bids.status.is_empty() {
                    self.takeoff.message = self.takeoff.bids.status.clone();
                }
            }
            "review" => {
                let (uuid, text) = rest.split_once('|').ok_or("takeoff.bids: review:<uuid>|<review JSON>")?;
                let review: Value = serde_json::from_str(text).map_err(|e| format!("takeoff.bids: review JSON: {e}"))?;
                match self.takeoff.bids.review_into(&mut self.takeoff.tk, uuid, &review) {
                    Ok(o) => self.takeoff.bids_msg = get_prices_text(&o),
                    Err(e) => self.takeoff.bids_msg = e,
                }
            }
            "csv" => {
                let state = self.takeoff.tk.state.clone();
                let title = |k: &str| division_title(k);
                let est = base_estimate(&state).to_json();
                let pkgs = bid_packages(&state, &est, Some(&title));
                let pkg = pkgs
                    .iter()
                    .find(|p| jv::str(p.get("key")).unwrap_or("") == rest)
                    .cloned()
                    .ok_or_else(|| format!("takeoff.bids: no bid package {rest}"))?;
                let name = jv::str(state.get("name")).unwrap_or("Takeoff");
                let file =
                    format!("{}.csv", tf("pkg.csv.file", &[("name", F::S(safe_name(name))), ("pkg", F::S(safe_name(&pkg_label(&pkg))))]));
                let mut labels: HashMap<String, String> = HashMap::new();
                let mut all: Vec<String> = Vec::new();
                for x in pkg.get("items").and_then(Value::as_array).into_iter().flatten() {
                    for sh in x.get("sheets").and_then(Value::as_array).into_iter().flatten() {
                        all.push(jv::to_string(Some(sh)));
                    }
                }
                for sh in pkg.get("sheets").and_then(Value::as_array).into_iter().flatten() {
                    all.push(jv::to_string(Some(sh)));
                }
                for k in all {
                    labels.entry(k.clone()).or_insert_with(|| self.takeoff.sheet_label(&k));
                }
                let label = |k: &str| labels.get(k).cloned().unwrap_or_else(|| k.to_string());
                let csv = package_csv(&pkg, Some(&label));
                self.outbox.push((file.clone(), format!("\u{feff}{csv}").into_bytes()));
                self.takeoff.bids_msg = tf("pkg.csv.done", &[("file", F::S(file))]);
            }
            "addbid" => {
                let (pkg_key, rest) = rest.split_once('|').ok_or("takeoff.bids: addbid:<pkg key>|<bidder>|<amount>")?;
                let (bidder, amount) = rest.split_once('|').ok_or("takeoff.bids: addbid:<pkg key>|<bidder>|<amount>")?;
                if bidder.trim().is_empty() {
                    self.takeoff.bids_msg = t("lvl.err.bidder");
                    return Ok(());
                }
                let c = match cents(amount) {
                    Ok(c) => c,
                    Err(e) => {
                        self.takeoff.bids_msg = e;
                        return Ok(());
                    }
                };
                let state = self.takeoff.tk.state.clone();
                let title = |k: &str| division_title(k);
                let est = base_estimate(&state).to_json();
                let pkg_title = bid_packages(&state, &est, Some(&title))
                    .iter()
                    .find(|p| jv::str(p.get("key")).unwrap_or("") == pkg_key)
                    .and_then(|p| jv::str(p.get("key")).map(str::to_string))
                    .unwrap_or_default();
                match add_bid(&mut self.takeoff.tk, &json!({ "pkg": pkg_key, "bidder": bidder, "amount": c }))? {
                    Some(_) => {
                        self.takeoff.bids_msg = tf("lvl.added", &[("bidder", F::S(bidder.trim().to_string())), ("pkg", F::S(pkg_title))]);
                        self.takeoff.edits.remove(&format!("newbid:{pkg_key}:bidder"));
                        self.takeoff.edits.remove(&format!("newbid:{pkg_key}:amount"));
                    }
                    None => self.takeoff.bids_msg = t("lvl.err.bidder"),
                }
            }
            "bidder" => {
                let (id, text) = rest.split_once('=').ok_or("takeoff.bids: bidder:<bid id>=<text>")?;
                update_bid(&mut self.takeoff.tk, id, &json!({ "bidder": text }), None)?;
            }
            "amount" => {
                let (id, text) = rest.split_once('=').ok_or("takeoff.bids: amount:<bid id>=<text>")?;
                let c = match cents(text) {
                    Ok(c) => c,
                    Err(e) => {
                        self.takeoff.bids_msg = e;
                        return Ok(());
                    }
                };
                update_bid(&mut self.takeoff.tk, id, &json!({ "amount": c }), None)?;
            }
            "left" => {
                let (key, on) = rest.rsplit_once('=').ok_or("takeoff.bids: left:<bid id>:<item id>=on|off")?;
                let (bid_id, item_id) = key.split_once(':').ok_or("takeoff.bids: left:<bid id>:<item id>=on|off")?;
                let bids = jv::arr(self.takeoff.tk.state.get("bids")).cloned().unwrap_or_default();
                let Some(bid) = bids.iter().find(|b| jv::str(b.get("id")) == Some(bid_id)) else {
                    return Err(format!("takeoff.bids: no bid {bid_id}"));
                };
                let mut excl: Vec<Value> = jv::arr(bid.get("excl")).map_or(&[][..], Vec::as_slice).iter().cloned().collect();
                if on == "on" {
                    if !excl.iter().any(|x| x.as_str() == Some(item_id)) {
                        excl.push(Value::String(item_id.to_string()));
                    }
                } else {
                    excl.retain(|x| x.as_str() != Some(item_id));
                }
                update_bid(&mut self.takeoff.tk, bid_id, &json!({ "excl": excl }), Some(&t("undo.bid.left")))?;
            }
            "removebid" => {
                remove_bid(&mut self.takeoff.tk, rest)?;
            }
            "award" => {
                let (pkg, bid) = rest.split_once('|').ok_or("takeoff.bids: award:<pkg key>|<bid id or ->")?;
                let bid = if bid.is_empty() || bid == "-" { None } else { Some(bid) };
                set_award(&mut self.takeoff.tk, pkg, bid, None)?;
            }
            other => return Err(format!("takeoff.bids: unknown action {other}")),
        }
        Ok(())
    }

    /// The Bid packages and leveling window and the Send for bids dialog (bids-ui.js's dialogs and dialogs-ui.js's
    /// `levelDialog`). Widgets only defer their action (`bid_act`) until after the frame's borrows end.
    pub fn bids_windows(&mut self, ctx: &egui::Context, tok: &Tokens) {
        if self.takeoff.bids_level {
            let state = self.takeoff.tk.state.clone();
            let locale = cc_lang::locale().code().to_string();
            let zone = self.zone;
            let title = |k: &str| division_title(k);
            let est = base_estimate(&state).to_json();
            let pkgs = bid_packages(&state, &est, Some(&title));
            let lvl = leveling(&state, &est, Some(&title));
            let req_state = json!({ "bidreqs": state.get("bidreqs").cloned().unwrap_or(json!([])) });
            let awards = state.get("awards").cloned().unwrap_or(Value::Null);
            let mut open = true;
            let mut act: Option<String> = None;
            crate::shell::Dialog::new(t("lvl.h")).open(&mut open).show(ctx, |ui| {
                ui.set_max_width(900.0);
                ui.label(RichText::new(t("lvl.text")).small().color(tok.text_dim));
                ui.label(RichText::new(&self.takeoff.bids_msg).small().color(tok.text_dim));
                egui::ScrollArea::vertical().max_height(540.0).show(ui, |ui| {
                    let bid = &mut self.takeoff.bids;
                    let edits = &mut self.takeoff.edits;
                    for p in &pkgs {
                        let key = jv::str(p.get("key")).unwrap_or("").to_string();
                        let heading = pkg_label(p);
                        ui.add_space(6.0);
                        ui.label(RichText::new(heading).strong().family(crate::theme::bold_family()).color(tok.text_strong));
                        let items_n = jv::arr(p.get("items")).map_or(0, Vec::len);
                        let sheets_n = jv::arr(p.get("sheets")).map_or(0, Vec::len);
                        let cost = jv::num(p.get("cost")).unwrap_or(0.0);
                        let facts = tf(
                            "lvl.pkg.facts",
                            &[
                                ("items", F::S(tn("n.items", items_n as f64))),
                                ("sheets", F::S(tn("n.sheets", sheets_n as f64))),
                                ("cost", F::S(U::format_cents(cost))),
                            ],
                        );
                        let reqs = bid.requests(&req_state, Some(&key));
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(facts).small().color(tok.text_dim));
                            if ui.add(crate::shell::Btn::new(t("pkg.csv.btn"))).clicked() {
                                act = Some(format!("csv:{key}"));
                            }
                            if ui.add(crate::shell::Btn::new(t("lvl.send"))).clicked() {
                                act = Some(format!("open:{key}"));
                            }
                            if !reqs.is_empty() && ui.add(crate::shell::Btn::new(t("lvl.get"))).clicked() {
                                act = Some(format!("get:{key}"));
                            }
                        });
                        for r in &reqs {
                            let line = match &r.info {
                                Some(info) => {
                                    format!("✉ {} {}", r.text, review_info_text(info, &locale, zone))
                                }
                                None => format!("✉ {}", r.text),
                            };
                            ui.label(RichText::new(line).small().color(tok.text_dim));
                        }
                        let p_items = jv::arr(p.get("items")).cloned().unwrap_or_default();
                        let l = lvl.iter().find(|x| jv::str(x.get("pkg").and_then(|q| q.get("key"))) == Some(key.as_str()));
                        let rows = l.and_then(|x| x.get("bids")).and_then(Value::as_array).cloned().unwrap_or_default();
                        let low = l.and_then(|x| jv::str(x.get("low"))).unwrap_or("").to_string();
                        let chosen = awards
                            .as_array()
                            .and_then(|a| a.iter().find(|x| jv::str(x.get("pkg")) == Some(key.as_str())))
                            .and_then(|x| jv::str(x.get("bid")))
                            .map(str::to_string);
                        // the bids of the package side by side on the same scope
                        for r in &rows {
                            let b = r.get("bid").cloned().unwrap_or(Value::Null);
                            let id = jv::to_string(b.get("id"));
                            let bidder = jv::to_string(b.get("bidder"));
                            let amount = jv::num(b.get("amount")).unwrap_or(0.0);
                            let excl: Vec<String> =
                                jv::arr(b.get("excl")).map_or(&[][..], Vec::as_slice).iter().map(|x| jv::to_string(Some(x))).collect();
                            ui.horizontal_wrapped(|ui| {
                                let (commit, _) = edit_field(ui, edits, &format!("bid:{id}:bidder"), &bidder, 140.0);
                                if let Some(v) = commit {
                                    act = Some(format!("bidder:{id}={v}"));
                                }
                                if let Some(src) = b.get("src").filter(|s| s.is_object()) {
                                    let label = if src.get("late").and_then(Value::as_bool).unwrap_or(false) {
                                        t("lvl.web.late")
                                    } else {
                                        t("lvl.web")
                                    };
                                    ui.label(RichText::new(label).small().color(tok.text_dim)).on_hover_text(t("lvl.web.title"));
                                }
                                let (commit, _) = edit_field(ui, edits, &format!("bid:{id}:amount"), &U::format_cents(amount), 110.0);
                                if let Some(v) = commit {
                                    act = Some(format!("amount:{id}={v}"));
                                }
                                ui.label(RichText::new(t("lvl.head.left")).small().color(tok.text_dim));
                                let left_label =
                                    if excl.is_empty() { t("lvl.left.none") } else { tf("lvl.left.n", &[("n", F::N(excl.len() as f64))]) };
                                egui::CollapsingHeader::new(RichText::new(left_label).small()).id_salt(format!("tk_lvl_left_{id}")).show(
                                    ui,
                                    |ui| {
                                        for x in &p_items {
                                            let item_id = jv::to_string(x.get("itemId"));
                                            let mut checked = excl.contains(&item_id);
                                            let name = jv::to_string(x.get("name"));
                                            if ui.checkbox(&mut checked, name).changed() {
                                                act = Some(format!("left:{id}:{item_id}:{}", if checked { "on" } else { "off" }));
                                            }
                                        }
                                    },
                                );
                                let plug = jv::num(r.get("plug")).unwrap_or(0.0);
                                let leveled = jv::num(r.get("leveled")).unwrap_or(0.0);
                                let diff = jv::num(r.get("diff")).unwrap_or(0.0);
                                ui.label(format!("{} {}", t("lvl.head.plug"), U::format_cents(plug)));
                                ui.label(format!("{} {}", t("lvl.head.leveled"), U::format_cents(leveled)));
                                ui.label(format!(
                                    "{} {}{}",
                                    t("lvl.head.diff"),
                                    if diff >= 0.0 { "+" } else { "−" },
                                    U::format_cents(diff.abs())
                                ));
                                if id == low {
                                    ui.label(RichText::new(t("lvl.low")).strong().color(tok.text_strong));
                                }
                                let on = chosen.as_deref() == Some(id.as_str());
                                let award_label = if on { t("lvl.award.on") } else { t("lvl.award") };
                                let hover = if on { t("lvl.award.off.title") } else { t("lvl.award.title") };
                                if ui.add(crate::shell::Btn::new(award_label)).on_hover_text(hover).clicked() {
                                    act = Some(if on { format!("award:{key}|-") } else { format!("award:{key}|{id}") });
                                }
                                if ui.small_button("✕").on_hover_text(tf("lvl.remove", &[("bidder", F::S(bidder.clone()))])).clicked() {
                                    act = Some(format!("removebid:{id}"));
                                }
                            });
                        }
                        // the add-a-bid row
                        ui.horizontal_wrapped(|ui| {
                            let (_, nb) = edit_field(ui, edits, &format!("newbid:{key}:bidder"), "", 140.0);
                            let (_, na) = edit_field(ui, edits, &format!("newbid:{key}:amount"), "", 100.0);
                            if ui.add(crate::shell::Btn::new(t("lvl.add"))).clicked() {
                                act = Some(format!("addbid:{key}|{nb}|{na}"));
                            }
                        });
                        ui.separator();
                    }
                });
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(t("btn.close"))).clicked() {
                        act = Some("close".into());
                    }
                });
            });
            self.takeoff.bids_level = open;
            if let Some(a) = act {
                let _ = self.bid_act(&a);
            }
        }
        if self.takeoff.bids.open {
            let mut open = true;
            let mut act: Option<String> = None;
            crate::shell::Dialog::new(t("bids.send.h")).open(&mut open).show(ctx, |ui| {
                ui.set_max_width(620.0);
                let b = &mut self.takeoff.bids;
                b.zone = self.zone;
                b.now_ms = cc_clock::now_ms();
                b.locale = cc_lang::locale().code().to_string();
                let lead = tf(
                    "bids.send.lead",
                    &[("pkg", F::S(pkg_label(&b.pkg))), ("n", F::N(jv::arr(b.pkg.get("items")).map_or(0, Vec::len) as f64))],
                );
                ui.label(RichText::new(lead).small().color(tok.text_dim));
                let view = b.connection_view();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(view.note).small().color(tok.text_dim));
                    if let Some(btn) = view.button
                        && ui.add(crate::shell::Btn::new(btn)).clicked()
                    {
                        act = Some("connect".into());
                    }
                });
                ui.label(RichText::new(t("bids.f.title")).small());
                ui.add(crate::shell::field(&mut b.title).desired_width(f32::INFINITY));
                ui.label(RichText::new(t("bids.f.project")).small());
                ui.add(crate::shell::field(&mut b.project).desired_width(f32::INFINITY));
                ui.label(RichText::new(t("bids.f.message")).small());
                ui.add(egui::TextEdit::multiline(&mut b.message).desired_rows(3).desired_width(f32::INFINITY));
                ui.label(RichText::new(t("bids.f.message.hint")).small().color(tok.text_dim));
                ui.label(RichText::new(t("bids.f.due")).small());
                ui.add(crate::shell::field(&mut b.due).desired_width(f32::INFINITY));
                ui.label(RichText::new(tf("bids.f.due.hint", &[("zone", F::S(b.timezone.clone()))])).small().color(tok.text_dim));
                ui.checkbox(&mut b.seal, t("bids.f.seal"));
                ui.label(RichText::new(t("bids.f.opens")).small());
                ui.add_enabled(b.seal, crate::shell::field(&mut b.opens).desired_width(f32::INFINITY));
                ui.label(RichText::new(t("bids.f.opens.hint")).small().color(tok.text_dim));
                ui.add_enabled(b.sheets_enabled, egui::Checkbox::new(&mut b.sheets, t("bids.f.sheets")));
                ui.label(RichText::new(t("bids.f.people")).small());
                ui.add(
                    egui::TextEdit::multiline(&mut b.people).desired_rows(4).desired_width(f32::INFINITY).hint_text(t("bids.people.ph")),
                );
                ui.label(RichText::new(t("bids.f.people.hint")).small().color(tok.text_dim));
                if let Some(subs) = b.subs.clone() {
                    if subs.is_empty() {
                        ui.label(RichText::new(t("bids.subs.none")).small().color(tok.text_dim));
                    } else {
                        ui.label(RichText::new(t("bids.subs.h")).small().color(tok.text_dim));
                        for s in b.subs_sorted() {
                            let uuid = jv::to_string(s.get("uuid"));
                            let company = jv::to_string(s.get("company"));
                            let trades = jv::to_string(s.get("trades"));
                            let flag = jv::str(s.get("flag")).unwrap_or("");
                            let contacts: Vec<Value> = s
                                .get("contacts")
                                .and_then(Value::as_array)
                                .map(|cs| cs.iter().filter(|c| jv::str(c.get("email")).is_some_and(|e| !e.is_empty())).cloned().collect())
                                .unwrap_or_default();
                            if contacts.is_empty() {
                                continue;
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(company).strong().color(tok.text_strong));
                                if !trades.is_empty() {
                                    ui.label(RichText::new(format!("· {trades}")).small().color(tok.text_dim));
                                }
                                if flag == "expired" {
                                    ui.label(RichText::new(t("bids.subs.expired")).small().color(tok.text_dim));
                                } else if flag == "soon" {
                                    ui.label(RichText::new(t("bids.subs.soon")).small().color(tok.text_dim));
                                }
                            });
                            for c in contacts {
                                let email = jv::to_string(c.get("email"));
                                let name = jv::to_string(c.get("name"));
                                let k = format!("{uuid}:{email}");
                                let mut checked = b.picked.contains(&k);
                                let label = if name.is_empty() { format!("<{email}>") } else { format!("{name} <{email}>") };
                                if ui.checkbox(&mut checked, label).changed() {
                                    act = Some(format!("pick:{uuid}:{email}:{}", if checked { "on" } else { "off" }));
                                }
                            }
                        }
                    }
                } else if b.connected() {
                    act = Some("subs".into());
                }
                ui.label(RichText::new(t("bids.send.privacy")).small().color(tok.text_dim));
                if !b.send_hidden && ui.add(crate::shell::Btn::primary(t("bids.send"))).clicked() {
                    act = Some("send".into());
                }
                ui.label(RichText::new(&b.msg).color(tok.text_dim));
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(t("btn.close"))).clicked() {
                        act = Some("close".into());
                    }
                });
            });
            self.takeoff.bids.open = open;
            if let Some(a) = act {
                let _ = self.bid_act(&a);
            }
        }
    }
}

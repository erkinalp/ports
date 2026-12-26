//! The desktop app's control channel (AGENTS.md § 9, § 15; desktop-shell control.rs): the HTTP server runs on its own
//! threads (cc_mcp::http); each JSON-RPC message is queued here and answered on the UI thread, where the window's
//! tools act on `UiApp` (cc_mcp::live). Started with `--control [port]` (or CADCRAFT_CONTROL_PORT / APP_CONTROL_PORT),
//! off otherwise; the token is printed on stderr and written 0600 to `control.token` in the config folder.

use std::collections::VecDeque;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cc_mcp::live::{Control, Window, app_title};
use cc_mcp::{CallCtx, ToolDef, ToolError, ToolOut, Tools};
use cc_ui_egui::UiApp;
use serde_json::{Value, json};

/// How long a request waits for the window (control.rs ANSWER_WAIT).
const ANSWER_WAIT: Duration = Duration::from_secs(120);

struct Job {
    msg: Value,
    session: String,
    reply: Sender<Option<Value>>,
}

type Queue = Arc<Mutex<VecDeque<Job>>>;

/// The running channel.
pub struct Channel {
    pub server: cc_mcp::http::Server,
    queue: Queue,
    /// the UI's context (to wake it when a request arrives)
    pub ctx: Arc<Mutex<Option<egui::Context>>>,
    pub control: Control,
    pub token_path: Option<std::path::PathBuf>,
    /// a `view_screenshot` call waiting for the window's next frame (egui's viewport screenshot), and when it was asked
    waiting: Option<(Job, std::time::Instant)>,
    /// the frame the screenshot callback delivered
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
}

impl Channel {
    /// Start on 127.0.0.1:`port` (or the next free one) with the permission groups the person allowed; the token file
    /// goes into `config` (the config folder).
    pub fn start(port: u16, groups: Vec<String>, config: Option<std::path::PathBuf>) -> Result<Channel, String> {
        let token = cc_mcp::token::random_token()?;
        let queue: Queue = Arc::new(Mutex::new(VecDeque::new()));
        let ctx: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
        let (q2, c2) = (queue.clone(), ctx.clone());
        let forward = Arc::new(move |msg: &Value, session: &str| -> Result<Option<Value>, ()> {
            let (tx, rx) = channel();
            q2.lock().unwrap_or_else(PoisonError::into_inner).push_back(Job { msg: msg.clone(), session: session.to_string(), reply: tx });
            if let Some(c) = c2.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                c.request_repaint();
            }
            match rx.recv_timeout(ANSWER_WAIT) {
                Ok(a) => Ok(a),
                Err(_) => Ok(msg.get("id").map(|id| json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32003, "message": "The app window did not answer in time."}}))),
            }
        });
        let server = cc_mcp::http::start(port, token.clone(), forward)?;
        let token_path = config.and_then(|d| cc_mcp::token::write_token_file(&d, &token).ok());
        // AGENTS.md § 9: the token goes to stderr (for the person setting up an assistant) and to the token file
        eprintln!("CadCraft control channel: {}  (allowed: {})", server.url(), groups.join(", "));
        eprintln!("Token: {token}");
        match &token_path {
            Some(p) => eprintln!("Token file: {}", p.display()),
            None => eprintln!("Token file: not written (no config folder)"),
        }
        let control = Control::new(groups, env!("CARGO_PKG_VERSION"));
        Ok(Channel { server, queue, ctx, control, token_path, waiting: None, shot: Arc::new(Mutex::new(None)) })
    }

    /// The line the status bar shows while the channel is on (never the token itself).
    pub fn status_line(&self) -> String {
        match &self.token_path {
            Some(p) => format!("Assistants can connect at {} (token in {})", self.server.url(), p.display()),
            None => format!("Assistants can connect at {} (token on the terminal)", self.server.url()),
        }
    }

    /// Answer every queued request (call once per frame, on the UI thread). A `view_screenshot` waits for the next frame
    /// of the window (asked through egui's viewport screenshot), at most 3 s; the requests after it wait their turn.
    pub fn pump(&mut self, app: &mut UiApp) {
        if let Some((job, at)) = self.waiting.take() {
            let ready = self.shot.lock().unwrap_or_else(PoisonError::into_inner).is_some();
            if !ready && at.elapsed() < Duration::from_secs(3) {
                self.waiting = Some((job, at));
                return;
            }
            self.answer(job, app);
        }
        loop {
            let job = self.queue.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
            let Some(job) = job else { break };
            let wants_shot = job.msg.get("method").and_then(Value::as_str) == Some("tools/call")
                && job.msg.get("params").and_then(|p| p.get("name")).and_then(Value::as_str) == Some("view_screenshot");
            let ctx = self.ctx.lock().unwrap_or_else(PoisonError::into_inner).clone();
            if wants_shot && let Some(ctx) = ctx {
                *self.shot.lock().unwrap_or_else(PoisonError::into_inner) = None;
                let (slot, c2) = (self.shot.clone(), ctx.clone());
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(img);
                    c2.request_repaint();
                })));
                ctx.request_repaint();
                self.waiting = Some((job, std::time::Instant::now()));
                return;
            }
            self.answer(job, app);
        }
    }

    fn answer(&mut self, job: Job, app: &mut UiApp) {
        let groups = self.control.groups.clone();
        let shot = self.shot.lock().unwrap_or_else(PoisonError::into_inner).take();
        let ctx = self.ctx.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let mut win = Win { app: &mut *app, groups, shot, ctx };
        // a tool must never take the window down: a panic becomes an error answer
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.control.handle(&job.msg, &job.session, &mut win)))
            .unwrap_or_else(|_| {
                job.msg.get("id").map(|id| json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error"}}))
            });
        let _ = job.reply.send(answer);
    }
}

/// The window as the control channel sees it.
pub struct Win<'a> {
    pub app: &'a mut UiApp,
    pub groups: Vec<String>,
    /// the window's last frame, for `view_screenshot`
    pub shot: Option<Arc<egui::ColorImage>>,
    pub ctx: Option<egui::Context>,
}

impl Win<'_> {
    /// `view_screenshot` (0.5 agents.js of CadCraft and ModelCraft): the view as shown, at most `maxSize` (1200) pixels
    /// on its long side, as an MCP image with a line of text; ModelCraft's carries no text.
    fn view_screenshot(&self, args: &Value, cad: bool) -> Result<ToolOut, String> {
        let none = || "No view to take a picture of.".to_string();
        let (shot, ctx) = (self.shot.as_ref().ok_or_else(none)?, self.ctx.as_ref().ok_or_else(none)?);
        let rect = cc_ui_egui::viewshot::view_rect(ctx).ok_or_else(none)?;
        let max = args.get("maxSize").and_then(Value::as_u64).unwrap_or(1200).clamp(200, 1600);
        let (png, w, h) =
            cc_ui_egui::viewshot::crop_png(shot, rect, ctx.pixels_per_point(), u32::try_from(max).unwrap_or(1200)).ok_or_else(none)?;
        let data = cc_ui_egui::viewshot::b64(&png);
        let image = json!({"type": "image", "data": data, "mimeType": "image/png"});
        if !cad {
            return Ok(ToolOut::Raw { content: vec![image], structured: Some(json!({"width": w, "height": h})) });
        }
        let space = self.app.editor.as_ref().and_then(|e| e.eng.doc().layout().map(|l| l.name.clone())).unwrap_or_else(|| "model".into());
        let what = if space == "model" { "model".to_string() } else { format!("sheet {space}") };
        let text = json!({"type": "text", "text": format!("The {what} as shown, {w} × {h} px.")});
        Ok(ToolOut::Raw { content: vec![image, text], structured: Some(json!({"width": w, "height": h, "space": space})) })
    }
}

/// The apps whose 0.5 windows have live tools (agents.js); the others list only `app_info`.
const LIVE_APPS: [&str; 6] = ["cadcraft", "takeoffcraft", "markupcraft", "modelcraft", "detailcraft", "civilcraft"];

impl Win<'_> {
    /// CadCraft's tools work on the drawing open for editing: a drawing only viewed is opened for editing first.
    fn cad_engine(&mut self) -> Result<&mut cc_engine::Engine, String> {
        if self.app.editor.is_none() {
            if self.app.source.is_none() {
                return Err("No drawing is open in CadCraft.".into());
            }
            self.app.run("file.edit", &cc_ui_egui::Params::default())?;
        }
        self.app.editor.as_mut().map(|e| &mut e.eng).ok_or_else(|| "No drawing is open in CadCraft.".to_string())
    }

    fn view_info(&self) -> Option<cc_mcp::cad::ViewInfo> {
        let v = self.app.views.get(self.app.space).copied().flatten()?;
        let corners = [v.to_world(0.0, 0.0), v.to_world(v.width, 0.0), v.to_world(0.0, v.height), v.to_world(v.width, v.height)];
        let (mut a, mut b) = ((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY));
        for (x, y) in corners {
            a = (a.0.min(x), a.1.min(y));
            b = (b.0.max(x), b.1.max(y));
        }
        Some(cc_mcp::cad::ViewInfo { min_x: a.0, min_y: a.1, max_x: b.0, max_y: b.1, zoom: v.zoom })
    }

    /// CadCraft's own Save: in place when the drawing has a file (desktop), else through the app's save service.
    fn cad_save(&mut self, format: Option<&str>) -> Result<Value, String> {
        let busy = self.app.editor.as_ref().is_some_and(|e| e.eng.busy());
        if busy {
            return Err("A command is running; try again when it is done.".into());
        }
        self.cad_engine()?;
        let src = self.app.source.clone();
        let ext = src.as_ref().map(|f| f.name.rsplit_once('.').map_or("", |(_, e)| e).to_ascii_lowercase()).unwrap_or_default();
        let last = self.app.save_format.clone();
        let fmt = match format {
            Some("dxf") => "dxf12".to_string(),
            Some("dxf2000") => "dxf2000".to_string(),
            // dwg: the version saved last, else 2018
            Some(_) => {
                if last.starts_with("dxf") {
                    "2018".to_string()
                } else {
                    last
                }
            }
            None if ext == "dxf" => "dxf2000".to_string(),
            None => last,
        };
        let ed = self.app.editor.as_mut().ok_or("No drawing is open in CadCraft.")?;
        let (bytes, out_ext, _report) = cc_io_cad_save(&ed.eng.doc(), &fmt)?;
        let printed;
        match src.as_ref().and_then(|f| f.dir.as_ref().map(|d| (d.clone(), f.name.clone()))) {
            Some((dir, name)) if !name.is_empty() => {
                let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
                let path = std::path::Path::new(&dir).join(format!("{stem}.{out_ext}"));
                cc_mcp::confine::write_file_atomic(&path, &bytes)?;
                ed.mark_saved();
                ed.eng.doc_mut().mark_saved();
                printed = vec![format!("Saved {}", path.display())];
            }
            _ => {
                let name = format!("{}.{out_ext}", ed.name);
                let save = self.app.services.save.as_mut().ok_or("Saving is not available here.")?;
                match save(&name, bytes)? {
                    Some(to) => {
                        if let Some(ed) = self.app.editor.as_mut() {
                            ed.mark_saved();
                            ed.eng.doc_mut().mark_saved();
                        }
                        printed = vec![format!("Saved {to}")];
                    }
                    None => printed = vec!["Not saved.".to_string()],
                }
            }
        }
        let saved = self.app.editor.as_ref().is_some_and(|e| !e.dirty());
        self.app.sync_editor();
        Ok(json!({"saved": saved, "printed": printed}))
    }

    /// agents.js `drawing_plot` in the window: plotPdf on the drawing, saved where the person chooses (the 0.5 page
    /// downloads it), "Plotted <name>" on the command line.
    fn cad_plot(&mut self, a: &Value) -> Result<Value, String> {
        self.cad_engine()?;
        let ed = self.app.editor.as_mut().ok_or("No drawing is open in CadCraft.")?;
        let opts = cc_mcp::cad::plot_opts(a, cc_mcp::rpc::now_ms());
        let r = cc_io_cad::plot::plot_pdf(&ed.eng.doc(), &opts)?;
        let doc_name = {
            let d = ed.eng.doc();
            match d.meta.get("name") {
                Some(v) if cc_cad::js::truthy(Some(v)) => cc_cad::js::to_js_string(v),
                _ => "Drawing1".into(),
            }
        };
        let base = match a.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            Some(n) => n.to_string(),
            None => format!("{doc_name}{}", opts.layout.as_ref().map(|l| format!("-{l}")).unwrap_or_default()),
        };
        // [\\/:*?"<>|]+ → "_", then a ".pdf" ending dropped and put back
        let mut clean = String::new();
        let mut run = false;
        for ch in base.chars() {
            if matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                if !run {
                    clean.push('_');
                }
                run = true;
            } else {
                clean.push(ch);
                run = false;
            }
        }
        if clean.to_ascii_lowercase().ends_with(".pdf") {
            clean.truncate(clean.len().saturating_sub(4));
        }
        let name = format!("{clean}.pdf");
        let bytes_len = r.pdf.bytes.len();
        let save = self.app.services.save.as_mut().ok_or("Saving is not available here.")?;
        let _ = save(&name, r.pdf.bytes.clone())?;
        if let Some(ed) = self.app.editor.as_mut() {
            let msg = cc_ui_egui::edit::lang_text("agents.plotted", &[("name", name.clone())]);
            ed.hs.borrow_mut().log.push_back(msg);
        }
        let sheet = r.sheet_value();
        Ok(json!({
            "name": name, "bytes": bytes_len,
            "sheetMm": { "w": sheet.get("w").cloned().unwrap_or(Value::Null), "h": sheet.get("h").cloned().unwrap_or(Value::Null) },
            "scale": r.scale, "fitsOnPaper": r.fits, "unprintableCharacters": r.pdf.missing,
        }))
    }

    fn pdf_sheets(&self) -> Vec<cc_mcp::markups::LiveSheet> {
        let Some(p) = self.app.pdf.as_ref() else { return Vec::new() };
        // every PDF of the plan set (M9.15), in file order f1, f2, …; sheets are "<file id>:<page index>"
        let mut files: Vec<&cc_ui_egui::pdfview::PdfFile> = std::iter::once(&p.cur).chain(p.others.iter()).collect();
        files.sort_by_key(|f| f.id.trim_start_matches('f').parse::<u64>().unwrap_or(u64::MAX));
        files
            .into_iter()
            .flat_map(|f| {
                let stem = f.name.rsplit_once('.').map_or(f.name.as_str(), |(s, _)| s).to_string();
                f.pages.iter().map(move |pg| {
                    let title =
                        if pg.number.is_empty() { format!("{stem} — page {}", pg.index.saturating_add(1)) } else { pg.number.clone() };
                    cc_mcp::markups::LiveSheet {
                        key: format!("{}:{}", f.id, pg.index),
                        title,
                        width: pg.width,
                        height: pg.height,
                        view: pg.view,
                        file: Some(f.name.clone()),
                    }
                })
            })
            .collect()
    }
}

/// CivilCraft's live tools (civil-agent.js civilTools): those of the groups Settings › CivilCraft › Assistants allows,
/// none while it is off.
fn civil_defs(app: &UiApp) -> Vec<ToolDef> {
    let Some(cv) = app.civil.as_ref() else { return Vec::new() };
    if !cv.pt_settings.assist {
        return Vec::new();
    }
    cc_civil::civil_agent::tools()
        .into_iter()
        .filter(|t| cv.pt_settings.assist_groups.iter().any(|g| g == t.group))
        .map(|t| ToolDef::new(t.name, t.group, t.title, t.description, t.input_schema))
        .collect()
}

impl Win<'_> {
    /// A CivilCraft tool on the open site (civil-agent.js run); points_select changes the selection only.
    fn civil_run(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        let cv = self.app.civil.as_mut().ok_or("No CivilCraft site is open.")?;
        if !cv.pt_settings.assist {
            return Err("CivilCraft does not take assistants: they are turned off in its Settings › Assistants.".into());
        }
        let def = cc_civil::civil_agent::tools()
            .into_iter()
            .find(|t| t.name == name)
            .ok_or_else(|| format!("{name} is not a CivilCraft tool."))?;
        if !cv.pt_settings.assist_groups.iter().any(|g| g == def.group) {
            return Err(format!("{name} needs the {} permission, which CivilCraft's Settings › Assistants does not allow.", def.group));
        }
        let mut picked = cv.points.picked.clone();
        let mut changed = false;
        let mut select = |nums: &[String], mode: &str| -> usize {
            if mode == "replace" {
                picked = nums.iter().cloned().collect();
            } else {
                for n in nums {
                    if mode == "add" {
                        picked.insert(n.clone());
                    } else {
                        picked.remove(n);
                    }
                }
            }
            changed = true;
            picked.len()
        };
        let r = cc_civil::civil_agent::run(name, &mut cv.project, args, &mut select);
        if changed {
            let n = picked.len();
            // one picked point is the selected point (set_picked keeps it there)
            cv.set_picked(picked);
            cv.message = cc_civil::tr!("cv.pts.selected", n = n, count = cc_civil::units::grouped(n as f64, 0));
        }
        r
    }
}

/// Save a drawing in one of CadCraft's save formats.
/// What the person is in the middle of in DetailCraft (detailcraft.js installAgents' `busy`).
fn detail_busy(dv: &cc_ui_egui::detailview::DetailView) -> Option<&'static str> {
    if dv.tools.pending.is_some() {
        Some("placing a member")
    } else if dv.tools.move_refs.is_some() {
        Some("moving parts")
    } else if dv.tools.tool == "paste" {
        Some("pasting")
    } else {
        None
    }
}

impl Win<'_> {
    /// DetailCraft's live tools (agents.js through cc_detail::agents) on the window's model: the model moves into the
    /// tools' app for the call and back (one undo step per edit, "Assistant: …"), the selection is the window's, Save
    /// and the exports are the window's own (detail.save / detail.export).
    fn detail_run(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "model_save" => {
                self.app.run("detail.save", &cc_ui_egui::Params::default())?;
                let dv = self.app.detail.as_ref().ok_or("No DetailCraft model is open.")?;
                return Ok(json!({"saved": dv.model.state.get("name").cloned().unwrap_or(Value::Null), "unsaved": dv.model.dirty()}));
            }
            "model_export" => {
                let f = args.get("format").and_then(Value::as_str).unwrap_or("").to_string();
                if !["ifc", "nc", "bom", "bending", "kiss", "cutlist"].contains(&f.as_str()) {
                    return Err(format!("model_export: no format {f}"));
                }
                self.app.run("detail.export", &cc_ui_egui::Params { name: Some(f.clone()), ..Default::default() })?;
                return Ok(json!({"exported": f}));
            }
            _ => {}
        }
        let dv = self.app.detail.as_mut().ok_or("No DetailCraft model is open.")?;
        let busy = detail_busy(dv);
        if let (Some(why), "member_add" | "connection_add") = (busy, name) {
            return Err(format!("The person is {why}: try again when they finish."));
        }
        let model = std::mem::take(&mut dv.model);
        let mut ag = cc_detail::agents::AgentApp::new(model);
        ag.selected = dv.selected().iter().map(cc_ui_egui::detailtools::ref_json).collect();
        let r = ag.run(name, args);
        let picked = ag.selected.clone();
        dv.model = ag.model;
        dv.recompute();
        let mut r = r?;
        match name {
            "app_info" => {
                if let Some(o) = r.as_object_mut() {
                    o.insert("busy".into(), busy.map_or(Value::Null, Value::from));
                }
            }
            "selection_set" => {
                // detailcraft.js app.select(refs): the Select tool, the selection set, how many are selected
                let refs: Vec<cc_ui_egui::detail3d::Ref> = picked.iter().filter_map(cc_ui_egui::detailtools::ref_of_json).collect();
                let _ = dv.set_tool("select");
                dv.set_selection(refs);
                r = json!({"selected": dv.selected().len()});
            }
            _ => {}
        }
        Ok(r)
    }
}

fn cc_io_cad_save(doc: &cc_cad::Doc, fmt: &str) -> Result<(Vec<u8>, &'static str, Value), String> {
    cc_io_cad::save_bytes(doc, fmt, None).map_err(|e| e.0)
}

/// The open sheets as `app.sheets()` lists them (every open PDF, in the order opened), for a TakeoffCraft tool.
fn takeoff_live_sheets(p: &cc_ui_egui::pdfview::PdfView) -> Vec<cc_mcp::takeoff::LiveSheet> {
    let files = p.files();
    let multi = files.len() > 1;
    let mut v = Vec::new();
    for f in files {
        for (i, pg) in f.pages.iter().enumerate() {
            let key = format!("{}:{i}", f.hash());
            let title = f.takeoff_title(&p.store, i, multi);
            v.push(cc_mcp::takeoff::LiveSheet { key, title, view: Some(pg.view) });
        }
    }
    v
}

/// Count everything's tools (agents.js `legend_open`, `legend_count_start`, `legend_count_status`,
/// `legend_count_result`, `legend_count_add`) on the window's plan set: the session is `CountAllUi` in the
/// TakeoffMode, the legend read and the search are `cc_ui_egui::countall_ui` (countall-ui.js).
fn legend_run(p: &mut cc_ui_egui::pdfview::PdfView, name: &str, a: &Value) -> Result<Value, String> {
    use cc_ui_egui::countall_ui::Phase;
    let need = |p: &cc_ui_egui::pdfview::PdfView, want: Option<Phase>| -> Result<(), String> {
        let Some(ca) = p.takeoff.ca.as_ref() else { return Err("No legend has been read yet.".into()) };
        if let Some(want) = want
            && ca.phase != want
        {
            let what = if ca.phase == Phase::Run { "still running" } else { "not finished" };
            return Err(format!("The count is {what}."));
        }
        Ok(())
    };
    p.poll_countall();
    match name {
        "legend_open" => {
            let sheets = takeoff_live_sheets(p);
            let current = p.takeoff.sheet(p.page);
            let sh = cc_mcp::takeoff::find_sheet(&sheets, Some(&current), a.get("sheet").unwrap_or(&Value::Null))?.clone();
            let v = sh.view.ok_or_else(|| "This sheet's page box is not known (it is not a PDF page).".to_string())?;
            let b = a.get("box").ok_or("legend_open: box is required")?;
            let f = |k: &str| b.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let (left, bottom, right, top) = (f("left"), f("bottom"), f("right"), f("top"));
            if right <= left || top <= bottom {
                return Err("The box is empty: right must be larger than left and top larger than bottom.".into());
            }
            let pt = |fx: f64, fy: f64| [v[0] + fx * (v[2] - v[0]), v[1] + fy * (v[3] - v[1])];
            let (a0, b0) = (pt(left, bottom), pt(right, top));
            p.countall_read_box(&sh.key, a0, b0)?;
            let ca = p.takeoff.ca.as_ref().ok_or("No legend has been read yet.")?;
            Ok(json!({
                "sheet": sh.title,
                "symbols": ca.symbols(),
                "next": "legend_count_start counts them on every open sheet.",
            }))
        }
        "legend_count_start" => {
            need(p, Some(Phase::Review))?;
            if let Some(list) = a.get("symbols").and_then(Value::as_array)
                && let Some(ca) = p.takeoff.ca.as_mut()
            {
                ca.choose(list);
            }
            if let Some(level) = a.get("level").and_then(Value::as_f64)
                && let Some(ca) = p.takeoff.ca.as_mut()
            {
                ca.set_level(level);
            }
            if let Some(any) = a.get("anyAngle").and_then(Value::as_bool)
                && let Some(ca) = p.takeoff.ca.as_mut()
            {
                ca.any_angle = any;
            }
            let sheets = p.takeoff.sheet_order().len();
            if !p.start_countall(true) {
                return Err(if sheets == 0 { "No sheet is open.".into() } else { "A count is already running.".into() });
            }
            Ok(json!({
                "started": true,
                "sheets": sheets,
                "next": "Poll legend_count_status until state is done, then call legend_count_result.",
            }))
        }
        "legend_count_status" => {
            let Some(ca) = p.takeoff.ca.as_ref() else { return Err("No legend has been read yet.".into()) };
            let state = match ca.phase {
                Phase::Run => "running",
                Phase::Results => "done",
                Phase::Review => "ready",
            };
            Ok(json!({
                "state": state,
                "progress": (ca.progress * 100.0).round() / 100.0,
                "sheets": p.takeoff.sheet_order().len(),
            }))
        }
        "legend_count_result" => {
            need(p, Some(Phase::Results))?;
            if let Some(level) = a.get("level").and_then(Value::as_f64)
                && let Some(ca) = p.takeoff.ca.as_mut()
            {
                ca.set_level(level);
            }
            let limit = a.get("limit").and_then(Value::as_u64).map_or(50usize, |n| usize::try_from(n).unwrap_or(50).clamp(1, 500));
            let sheets = takeoff_live_sheets(p);
            let order: Vec<String> = sheets.iter().map(|s| s.key.clone()).collect();
            let titles: std::collections::HashMap<String, String> = sheets.iter().map(|s| (s.key.clone(), s.title.clone())).collect();
            let title_of = |k: &str| titles.get(k).cloned().unwrap_or_else(|| k.to_string());
            let ca = p.takeoff.ca.as_ref().ok_or("No legend has been read yet.")?;
            let mut r = ca.summary(&order, &title_of).ok_or("The count is not finished.")?;
            if let Value::Object(o) = &mut r
                && let Some(Value::Array(syms)) = o.get_mut("symbols")
            {
                for x in syms.iter_mut() {
                    let list = x.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
                    let len = list.len();
                    let keep: Vec<Value> = list.into_iter().take(limit).collect();
                    if let Some(xo) = x.as_object_mut() {
                        xo.insert("sheetsWithThis".into(), json!(len));
                        xo.insert("sheets".into(), Value::Array(keep));
                    }
                }
            }
            Ok(r)
        }
        "legend_count_add" => {
            need(p, Some(Phase::Results))?;
            let label = "Assistant: count everything (legend)";
            let Some(r) = p.takeoff.accept_countall_label(Some(label)) else {
                return Err("Nothing to add: no symbol was found, or the marks are already there.".into());
            };
            Ok(json!({
                "added": r.get("n").cloned().unwrap_or(Value::Null),
                "items": r.get("items").cloned().unwrap_or(Value::Null),
                "undo": label,
            }))
        }
        other => Err(format!("{other} is not a Count everything tool.")),
    }
}

impl Win<'_> {
    /// TakeoffCraft's live tools (0.16 agents.js `installAgents`): the pure answers and edits in `cc_mcp::takeoff` with
    /// the window's sheets, Sheet views, drawings and price memory; `takeoff_export` and `marks_select` are the window's own.
    fn takeoff_run(&mut self, name: &str, args: &Value, groups: &[String]) -> Result<Value, String> {
        let p = self.app.pdf.as_mut().ok_or("No plan set is open.")?;
        // Count everything (countall-ui.js, 0.8 EG.67): the window's own glue reads the legend's box from the PDF's
        // positioned text and ink and runs the search on every open sheet; the answers are agents.js's
        if matches!(name, "legend_open" | "legend_count_start" | "legend_count_status" | "legend_count_result" | "legend_count_add") {
            return legend_run(p, name, args);
        }
        if name == "takeoff_export" {
            if p.takeoff.tk.items().is_empty() {
                return Err("The takeoff has no items yet.".into());
            }
            let fmt = args.get("format").and_then(Value::as_str).unwrap_or("xlsx").to_string();
            if fmt == "sheets" {
                return Ok(cc_mcp::takeoff::export_sheets(&p.takeoff.tk.state));
            }
            let id = if fmt == "csv" { "csv" } else { "xlsx" };
            return self
                .app
                .run("takeoff.export", &cc_ui_egui::Params { name: Some(id.into()), ..Default::default() })
                .map(|()| json!({"exported": fmt}));
        }
        if name == "marks_select" {
            // item-list-ui.js `selectMarks(id)`: the item's marks on the sheet shown (opening the sheet that holds them)
            let st = p.takeoff.tk.state.clone();
            let item_arg = args.get("item").and_then(Value::as_str).unwrap_or("");
            let want = item_arg.to_lowercase();
            let items = st.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            let it = items
                .iter()
                .find(|i| i.get("id").and_then(Value::as_str) == Some(item_arg))
                .or_else(|| {
                    items.iter().find(|i| i.get("name").and_then(Value::as_str).map(str::to_lowercase).as_deref() == Some(want.as_str()))
                })
                .cloned();
            let Some(it) = it else {
                return Err(format!("No item \"{item_arg}\"."));
            };
            let id = it.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let item_name = it.get("name").cloned().unwrap_or(Value::Null);
            let marks: Vec<Value> = st
                .get("marks")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .filter(|m| m.get("item").and_then(Value::as_str) == Some(id.as_str()))
                .cloned()
                .collect();
            let total = marks.len();
            let note = "This item has no marks on an open sheet (a typed quantity has none).";
            if total == 0 {
                return Ok(json!({"item": item_name, "selected": 0, "total": 0, "note": note}));
            }
            let on_sheet = |key: &str| -> Vec<String> {
                marks
                    .iter()
                    .filter(|m| m.get("sheet").and_then(Value::as_str) == Some(key))
                    .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_string))
                    .collect()
            };
            if on_sheet(&format!("{}:{}", p.cur.hash(), p.page)).is_empty() {
                let mut target: Option<(String, usize)> = None;
                for f in p.files() {
                    for i in 0..f.pages.len() {
                        let key = format!("{}:{i}", f.hash());
                        if marks.iter().any(|m| m.get("sheet").and_then(Value::as_str) == Some(key.as_str())) {
                            target = Some((f.id.clone(), i));
                            break;
                        }
                    }
                    if target.is_some() {
                        break;
                    }
                }
                if let Some((fid, i)) = target {
                    p.go_file(&fid, i);
                }
            }
            let ids = on_sheet(&format!("{}:{}", p.cur.hash(), p.page));
            let n = ids.len();
            p.takeoff.item = Some(id);
            let _ = p.takeoff.set_tool("select");
            p.takeoff.set_selection(&ids);
            if n == 0 {
                return Ok(json!({"item": item_name, "selected": 0, "total": total, "note": note}));
            }
            return Ok(json!({"item": item_name, "selected": n, "total": total}));
        }
        // the open sheets as app.sheets() lists them (every open PDF, in the order opened) and the open drawings
        let sheets: Vec<cc_mcp::takeoff::LiveSheet> = takeoff_live_sheets(p);
        let cad_sets: Vec<Value> = p.files().iter().filter_map(|f| f.cad.clone()).collect();
        let current = p.takeoff.sheet(p.page);
        let allowed = groups.to_vec();
        let tk = &mut p.takeoff.tk;
        let prices = &mut p.takeoff.prices;
        let mut live =
            cc_mcp::takeoff::Live { tk, sheets: &sheets, current: Some(&current), allowed: &allowed, cad_sets: &cad_sets, prices };
        cc_mcp::takeoff::live_run(&mut live, name, args)
    }
}

impl Tools for Win<'_> {
    fn tools(&self) -> Vec<ToolDef> {
        let slug = self.app.active_app();
        if slug == "civilcraft" {
            return civil_defs(self.app);
        }
        if slug == "detailcraft" {
            // 0.16.0: the window registers all of DetailCraft's tools (agents.js detailTools, cc_detail::agents), not the 0.5 list.
            return cc_detail::agents::tool_defs()
                .iter()
                .map(|t| ToolDef::new(t.name, t.group, t.title, t.description, t.input_schema.clone()))
                .collect();
        }
        if LIVE_APPS.contains(&slug) {
            return cc_mcp::defs::live_defs(slug);
        }
        let app = app_title(slug);
        vec![ToolDef::new(
            "app_info",
            "read",
            "About this window",
            &format!("{app}'s window: what is open, whether it has unsaved changes, and the permissions the person allowed."),
            None,
        )]
    }
    fn run(&mut self, name: &str, args: Value, ctx: &CallCtx) -> Result<ToolOut, ToolError> {
        let slug = self.app.active_app();
        let groups = self.groups.clone();
        if name == "view_screenshot" && matches!(slug, "cadcraft" | "modelcraft") {
            return self.view_screenshot(&args, slug == "cadcraft").map_err(ToolError::new);
        }
        let out = match slug {
            "cadcraft" => match name {
                "drawing_save" => self.cad_save(args.get("format").and_then(Value::as_str)),
                "drawing_plot" => self.cad_plot(&args),
                _ => {
                    let view = self.view_info();
                    let r = self.cad_engine().and_then(|eng| cc_mcp::cad::live_run(eng, name, &args, &groups, view));
                    self.app.sync_editor();
                    r
                }
            },
            "takeoffcraft" => self.takeoff_run(name, &args, &groups),
            "markupcraft" => {
                let sheets = self.pdf_sheets();
                let p = self.app.pdf.as_mut().ok_or("No plan set is open.")?;
                let current = format!("f1:{}", p.page);
                let r = cc_mcp::markups::live_run(&mut p.store, &sheets, Some(&current), "", ctx.client.as_deref(), name, &args, &groups);
                match r {
                    Ok((v, go)) => {
                        if let Some(k) = go
                            && let Some(i) = k.strip_prefix("f1:").and_then(|i| i.parse::<f64>().ok())
                        {
                            let _ = self.app.run("pdf.page", &cc_ui_egui::Params { factor: Some(i + 1.0), ..Default::default() });
                        }
                        Ok(v)
                    }
                    Err(e) => Err(e),
                }
            }
            "modelcraft" => {
                let mc = self.app.mc.as_mut().ok_or("No model is open for editing in ModelCraft.")?;
                cc_mcp::modelcraft::run(&mut mc.tools.host.model, name, &args, &groups)
            }
            "civilcraft" => self.civil_run(name, &args),
            "detailcraft" => self.detail_run(name, &args),
            other => match name {
                "app_info" => Ok(json!({"app": other, "title": app_title(other), "allowed": groups})),
                n => Err(format!("{n} is not available in {}.", app_title(other))),
            },
        };
        out.map(ToolOut::Json).map_err(ToolError::new)
    }
    fn info(&mut self) -> Option<Value> {
        let slug = self.app.active_app();
        let mut v =
            json!({"app": slug, "title": app_title(slug), "version": env!("CARGO_PKG_VERSION"), "enabled": true, "groups": self.groups});
        // civilcraft.js control.configure({ info: () => ({ site, points, unsaved }) })
        if let (Some(cv), Some(m)) = (self.app.civil.as_ref(), v.as_object_mut()) {
            m.insert("site".into(), cv.project.state.get("name").cloned().unwrap_or(Value::Null));
            m.insert("points".into(), json!(cv.project.points.len()));
            m.insert("unsaved".into(), json!(cv.project.dirty()));
        }
        // detailcraft.js control.configure({ info: () => modelSummary(…) })
        if let (Some(dv), Some(m)) = (self.app.detail.as_ref().filter(|_| slug == "detailcraft"), v.as_object_mut()) {
            m.insert("name".into(), dv.model.state.get("name").cloned().unwrap_or(Value::Null));
            m.insert("unsaved".into(), json!(dv.model.dirty()));
            m.insert("parts".into(), json!(dv.built.parts.len()));
        }
        Some(v)
    }
}

impl Window for Win<'_> {
    fn app(&self) -> &'static str {
        self.app.active_app()
    }
    fn title(&self) -> String {
        app_title(self.app.active_app()).to_string()
    }
    fn busy(&self) -> Option<String> {
        // civilcraft.js control.configure({ busy }): a line being drawn, points being pasted
        if let Some(cv) = self.app.civil.as_ref().filter(|_| self.app.active_app() == "civilcraft") {
            return if !cv.tools.draft.is_empty() {
                Some("drawing on the plan".into())
            } else if cv.points.paste.is_some() {
                Some("pasting points".into())
            } else {
                None
            };
        }
        if let Some(dv) = self.app.detail.as_ref().filter(|_| self.app.active_app() == "detailcraft") {
            return detail_busy(dv).map(str::to_string);
        }
        let ed = self.app.editor.as_ref()?;
        if ed.eng.busy() { ed.eng.running().map(str::to_string) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole path: an assistant's HTTP request → the queue → the UI thread's pump → the answer.
    #[test]
    fn requests_reach_the_window() {
        let dir = std::env::temp_dir().join(format!("cc-control-app-{}", std::process::id()));
        let mut ch = Channel::start(0, vec!["read".into()], Some(dir.clone())).unwrap();
        assert_eq!(cc_mcp::token::read_token_file(&dir.join("control.token")).unwrap(), *ch.server.run.token.lock().unwrap());
        let port = ch.server.port();
        let token = ch.server.run.token.lock().unwrap().clone();
        let auth = format!("Bearer {token}");
        let t = std::thread::spawn(move || {
            let init = cc_mcp::http::request(
                port,
                "POST",
                "/mcp",
                &[("Authorization", &auth), ("Content-Type", "application/json")],
                br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"test"}}}"#,
            )
            .unwrap();
            let sid = init.1.iter().find(|(k, _)| k == "Mcp-Session-Id").map(|(_, v)| v.clone()).unwrap();
            let call = cc_mcp::http::request(
                port,
                "POST",
                "/mcp",
                &[("Authorization", &auth), ("Content-Type", "application/json"), ("Mcp-Session-Id", &sid)],
                br#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"windows_list"}}"#,
            )
            .unwrap();
            serde_json::from_slice::<Value>(&call.2).unwrap()
        });
        let mut app = UiApp::default();
        let t0 = std::time::Instant::now();
        while !t.is_finished() && t0.elapsed() < Duration::from_secs(20) {
            ch.pump(&mut app);
            std::thread::sleep(Duration::from_millis(5));
        }
        let v = t.join().unwrap();
        assert_eq!(v["result"]["structuredContent"]["windows"][0]["app"], "studio");
        assert_eq!(v["result"]["structuredContent"]["windows"][0]["tools"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn ask(c: &mut Control, app: &mut UiApp, m: Value) -> Value {
        let mut w = Win { app, groups: c.groups.clone(), shot: None, ctx: None };
        c.handle(&m, "t", &mut w).unwrap_or(Value::Null)
    }
    fn call(c: &mut Control, app: &mut UiApp, name: &str, args: Value) -> Value {
        let r = ask(c, app, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}));
        r["result"].clone()
    }

    /// A one-page, no-text PDF (the plan set a drawing joins in these tests).
    fn tiny_pdf() -> Vec<u8> {
        let objs: Vec<&[u8]> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
            b"<< /Length 0 >>\nstream\n\nendstream",
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objs.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }

    /// 0.16 sheetTitle names a drawing's sheets by their layout ("Model", "K-101"), and the new CAD tools look sheets
    /// up by that name: sheets_list and cad_catalog resolve "Model" on the sample drawing.
    #[test]
    fn takeoff_tools_name_drawing_sheets_like_js_and_find_them_by_name() {
        let all: Vec<String> = ["read", "edit", "save", "export"].iter().map(|s| s.to_string()).collect();
        let mut c = Control::new(all, "t");
        let mut app = UiApp::default();
        app.pdf = Some(cc_ui_egui::pdfview::PdfView::open("blank.pdf", &tiny_pdf()).expect("the blank plan set opens"));
        app.run("takeoff.mode", &cc_ui_egui::Params { name: Some("takeoff".into()), ..Default::default() }).unwrap();
        app.open_bytes("plan.dxf", include_bytes!("../../../apps/cadcraft/cadcraft-serenity/sample/plan.dxf"));
        assert!(app.error.is_none(), "{:?}", app.error);
        let sheets = call(&mut c, &mut app, "sheets_list", json!({}));
        let list = sheets["structuredContent"]["sheets"].as_array().cloned().unwrap_or_default();
        let titles: Vec<&str> = list.iter().filter_map(|s| s["sheet"].as_str()).collect();
        // two files are open, so pdfset.js `sheetTitle` appends " — <file>": the drawing's layout is "Model — plan",
        // not "plan.dxf, page 2" (the PDF's own page has no label, so it keeps "<file>, page N")
        assert_eq!(titles, ["blank, page 1", "Model — plan"], "the drawing's sheet is named by its layout: {sheets}");
        // by name, lowercase, by part of the title, and by number: cad_catalog resolves and names the sheet like 0.16
        for q in [json!({"sheet": "Model"}), json!({"sheet": "model — plan"}), json!({"sheet": "model"}), json!({"sheet": 2})] {
            let cat = call(&mut c, &mut app, "cad_catalog", q.clone());
            assert_eq!(cat["structuredContent"]["sheet"], "Model — plan", "{q}: {cat}");
            assert!(cat["structuredContent"]["blocks"].is_array(), "{q}: {cat}");
        }
        // marks_add finds the drawing's sheet by its name too and answers with that title
        let added = call(&mut c, &mut app, "items_add", json!({"items":[{"name":"Run","type":"linear","unit":"LF","material":2}]}));
        assert_eq!(added["structuredContent"]["undo"], "Assistant: add 1 item", "{added}");
        let marks = call(&mut c, &mut app, "marks_add", json!({"item":"Run","sheet":"Model","marks":[{"pts":[[0,0],[10,0]]}]}));
        assert_eq!(marks["structuredContent"]["sheet"], "Model — plan", "{marks}");
        assert_eq!(marks["structuredContent"]["undo"], "Assistant: add 1 linear mark", "{marks}");
        // marks_select selects that mark on the sheet shown (the window's own tool)
        let sel = call(&mut c, &mut app, "marks_select", json!({"item":"Run"}));
        assert_eq!(sel["structuredContent"]["item"], "Run", "{sel}");
        assert_eq!(
            (sel["structuredContent"]["selected"].as_u64(), sel["structuredContent"]["total"].as_u64()),
            (Some(1), Some(1)),
            "{sel}"
        );
        // takeoff_export {format:"sheets"}: the estimate as tab-separated text, in the answer
        let ex = call(&mut c, &mut app, "takeoff_export", json!({"format":"sheets"}));
        assert_eq!(ex["structuredContent"]["exported"], "sheets", "{ex}");
        let text = ex["structuredContent"]["text"].as_str().unwrap_or("");
        assert!(text.contains("Run") && text.contains('\t'), "{ex}");
        assert!(ex["structuredContent"]["how"].as_str().unwrap_or("").contains("Google"), "{ex}");
    }

    /// The live tools on the real window state: CadCraft's on the sample drawing, ModelCraft's on the sample model.
    #[test]
    fn live_tools_act_on_the_window() {
        let all: Vec<String> = ["read", "edit", "save", "export"].iter().map(|s| s.to_string()).collect();
        let mut c = Control::new(all, "t");
        let mut app = UiApp::default();
        app.run("file.sample", &cc_ui_egui::Params::default()).unwrap();
        let list = ask(&mut c, &mut app, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), 14, "{names:?}");
        assert!(names.contains(&"command_run") && names.contains(&"view_describe"));
        let info = call(&mut c, &mut app, "app_info", json!({}));
        assert_eq!(info["structuredContent"]["app"], "cadcraft");
        let run = call(&mut c, &mut app, "command_run", json!({"input": ["LINE", "0,0", "@100,0", ""]}));
        assert_eq!(run["structuredContent"]["undo"], "Assistant: LINE", "{run}");
        let id = run["structuredContent"]["added"][0].as_u64().unwrap();
        let sel = call(&mut c, &mut app, "selection_set", json!({"ids": [id]}));
        assert_eq!(sel["structuredContent"]["count"], 1);
        let got = call(&mut c, &mut app, "selection_get", json!({}));
        assert_eq!(got["structuredContent"]["objects"][0]["type"], "line");
        let bad = call(&mut c, &mut app, "selection_set", json!({"ids": [999999]}));
        assert_eq!(bad["content"][0]["text"], "No objects 999999 in the space shown.");
        let undo = call(&mut c, &mut app, "undo", json!({}));
        assert_eq!(undo["structuredContent"]["undone"], json!(["Assistant: LINE"]));
        let plot = call(&mut c, &mut app, "drawing_plot", json!({}));
        assert_eq!(plot["isError"], true);
        // ModelCraft
        app.run("view.model.sample", &cc_ui_egui::Params::default()).unwrap();
        let list = ask(&mut c, &mut app, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 9);
        let boxed = call(&mut c, &mut app, "box_add", json!({"size": [1, 2, 3], "at": [10, 0]}));
        assert_eq!(boxed["structuredContent"]["closed"], true, "{boxed}");
        assert!(boxed["structuredContent"]["volume"].as_f64().unwrap() > 0.0, "a 1 × 2 × 3 box in the model's display unit");
        let d = call(&mut c, &mut app, "model_describe", json!({}));
        assert!(d["structuredContent"]["instances"].as_array().unwrap().iter().any(|i| i["name"] == "Box"));
        let u = call(&mut c, &mut app, "undo", json!({}));
        assert_eq!(u["structuredContent"]["undone"], json!(["Assistant: box"]));
    }

    /// DetailCraft's tools (agents.js) on the window's model: reads, an edit as one "Assistant:" undo step, the selection
    /// shown in the window, the busy refusal.
    #[test]
    fn detailcraft_tools_act_on_the_window() {
        let all: Vec<String> = ["read", "edit", "save", "export"].iter().map(|s| s.to_string()).collect();
        let mut c = Control::new(all, "t");
        let mut app = UiApp::default();
        app.run("detail.sample", &cc_ui_egui::Params::default()).unwrap();
        let list = ask(&mut c, &mut app, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 33, "windows_list + DetailCraft's 32");
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"footing_check") && names.contains(&"connection_autopilot"), "{names:?}");
        let info = call(&mut c, &mut app, "app_info", json!({}));
        assert_eq!(info["structuredContent"]["members"], 11, "{info}");
        assert_eq!(info["structuredContent"]["busy"], Value::Null);
        let parts = call(&mut c, &mut app, "parts_list", json!({"type": "beam"}));
        assert!(parts["structuredContent"]["total"].as_u64().unwrap() >= 1, "{parts}");
        let added = call(&mut c, &mut app, "member_add", json!({"type": "beam", "start": [0, 7000, 4000], "end": [6000, 7000, 0]}));
        let id = added["structuredContent"]["id"].as_str().unwrap().to_string();
        assert_eq!(app.detail.as_ref().unwrap().model.undo_stack.last().unwrap().label, "Assistant: add beam");
        let sel = call(&mut c, &mut app, "selection_set", json!({"refs": [{"kind": "member", "id": id}, {"kind": "member", "id": id}]}));
        assert_eq!(sel["structuredContent"]["selected"], 1, "{sel}");
        assert_eq!(app.detail.as_ref().unwrap().selected().len(), 1);
        let got = call(&mut c, &mut app, "selection_get", json!({}));
        assert_eq!(got["structuredContent"]["selected"][0]["type"], "beam");
        let undo = call(&mut c, &mut app, "undo", json!({}));
        assert_eq!(undo["structuredContent"]["undone"], json!(["Assistant: add beam"]));
        app.run("detail.tool", &cc_ui_egui::Params { name: Some("beam".into()), ..Default::default() }).unwrap();
        app.run("detail.node", &cc_ui_egui::Params { name: Some("A/1/Level 2".into()), ..Default::default() }).unwrap();
        let refused = call(&mut c, &mut app, "member_add", json!({"type": "beam", "start": [0, 0, 0], "end": [1000, 0, 0]}));
        assert_eq!(refused["isError"], true, "{refused}");
        let info = call(&mut c, &mut app, "app_info", json!({}));
        assert_eq!(info["structuredContent"]["busy"], "placing a member");
    }

    /// CivilCraft's tools (civil-agent.js) through the channel: none until Settings › Assistants is on, then those of
    /// its groups; points_select changes the window's selection only.
    #[test]
    fn civilcraft_tools_follow_its_settings() {
        let all: Vec<String> = ["read", "edit", "save", "export"].iter().map(|s| s.to_string()).collect();
        let mut c = Control::new(all, "t");
        let mut app = UiApp::default();
        app.run("civil.sample", &cc_ui_egui::Params::default()).unwrap();
        let list = ask(&mut c, &mut app, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 1, "assistants off: windows_list only");
        app.run("civil.settings", &cc_ui_egui::Params { name: Some("assist=on".into()), ..Default::default() }).unwrap();
        let list = ask(&mut c, &mut app, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"site_describe") && !names.contains(&"points_select"), "{names:?}");
        let d = call(&mut c, &mut app, "site_describe", json!({}));
        assert_eq!(d["structuredContent"]["points"]["count"], 276, "{d}");
        let refused = call(&mut c, &mut app, "points_select", json!({"numbers": ["1"]}));
        assert!(refused.is_null() || refused["isError"] == true, "edit is not allowed yet: {refused}");
        app.run("civil.settings", &cc_ui_egui::Params { name: Some("assist.edit=on".into()), ..Default::default() }).unwrap();
        let sel = call(&mut c, &mut app, "points_select", json!({"numbers": ["1", "2"]}));
        assert_eq!(sel["structuredContent"]["selected"], 2, "{sel}");
        assert_eq!(app.civil.as_ref().unwrap().points.picked.len(), 2);
        let one = call(&mut c, &mut app, "points_select", json!({"numbers": ["1"]}));
        assert_eq!(one["structuredContent"]["selected"], 1);
        assert_eq!(app.civil.as_ref().unwrap().picked_numbers().len(), 1, "one point stays selected");
    }

    /// A two-page PDF for Count everything: page 1 is a legend (a square beside "Fire door", a triangle beside
    /// "Window"), page 2 a plan sheet with two copies of the square.
    fn legend_pdf() -> Vec<u8> {
        let legend = "0 0 0 RG 1 w 25 143 20 20 re S\nBT /F1 10 Tf 60 150 Td (Fire door) Tj ET\n25 103 m 45 103 l 35 123 l h S\nBT /F1 10 Tf 60 110 Td (Window) Tj ET\n";
        let plan = "0 0 0 RG 1 w 150 100 20 20 re S\n150 40 20 20 re S\n";
        let contents = [legend, plan];
        let mut objs: Vec<Vec<u8>> = vec![Vec::new(); 3];
        objs[2] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec();
        let mut kids = Vec::new();
        for content in contents {
            let mut st = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            st.extend_from_slice(content.as_bytes());
            st.extend_from_slice(b"\nendstream");
            objs.push(st);
            let c = objs.len();
            objs.push(
                format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 3 0 R >> >> /Contents {c} 0 R >>")
                    .into_bytes(),
            );
            kids.push(objs.len());
        }
        objs[1] = format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.iter().map(|k| format!("{k} 0 R")).collect::<Vec<_>>().join(" "),
            kids.len()
        )
        .into_bytes();
        objs[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objs.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }

    /// Count everything's tools (agents.js `legend_open`, `legend_count_start/status/result/add`) on a plan set with a
    /// legend: the window's glue reads the legend's box from the page's text and ink, counts its symbols on every open
    /// sheet, and adds them as one "Assistant: count everything (legend)" undo step.
    #[test]
    fn count_everything_tools_read_the_legend_and_add_one_undo_step() {
        let all: Vec<String> = ["read", "edit", "save", "export"].iter().map(|s| s.to_string()).collect();
        let mut c = Control::new(all, "t");
        let mut app = UiApp::default();
        app.pdf = Some(cc_ui_egui::pdfview::PdfView::open("legend.pdf", &legend_pdf()).expect("the legend plan set opens"));
        app.run("takeoff.mode", &cc_ui_egui::Params { name: Some("takeoff".into()), ..Default::default() }).unwrap();
        // an existing count item of the same name as the first symbol is reused, not duplicated
        let added = call(&mut c, &mut app, "items_add", json!({"items":[{"name":"Fire door","type":"count"}]}));
        assert_eq!(added["structuredContent"]["undo"], "Assistant: add 1 item", "{added}");
        // not read yet
        let none = call(&mut c, &mut app, "legend_count_status", json!({}));
        assert_eq!(none["content"][0]["text"], "No legend has been read yet.", "{none}");
        // an empty box is refused with the JS words
        let bad = call(&mut c, &mut app, "legend_open", json!({"box": {"left": 0.5, "bottom": 0.5, "right": 0.5, "top": 0.5}}));
        assert_eq!(bad["content"][0]["text"], "The box is empty: right must be larger than left and top larger than bottom.", "{bad}");
        // the legend is the left column of page 1 (user box 15..150 × 95..175 of a 300 × 200 page)
        let open =
            call(&mut c, &mut app, "legend_open", json!({"sheet": 1, "box": {"left": 0.05, "bottom": 0.475, "right": 0.5, "top": 0.875}}));
        let oc = &open["structuredContent"];
        assert_eq!(oc["sheet"], "legend, page 1", "{open}");
        let syms = oc["symbols"].as_array().cloned().unwrap_or_default();
        let names: Vec<&str> = syms.iter().filter_map(|s| s["name"].as_str()).collect();
        assert_eq!(names, ["Fire door", "Window"], "{open}");
        assert!(syms.iter().all(|s| s["searchable"] == true), "{open}");
        assert_eq!(syms[0]["id"], "s1");
        // the result before the run is refused ("The count is not finished.")
        let early = call(&mut c, &mut app, "legend_count_result", json!({}));
        assert_eq!(early["content"][0]["text"], "The count is not finished.", "{early}");
        // count only the first symbol; the status starts at ready, then runs, then is done
        let started = call(&mut c, &mut app, "legend_count_start", json!({"symbols": [{"id": "s2", "on": false}]}));
        assert_eq!(started["structuredContent"]["started"], true, "{started}");
        assert_eq!(started["structuredContent"]["sheets"], 2, "{started}");
        let mut state = String::new();
        let t0 = std::time::Instant::now();
        while t0.elapsed() < Duration::from_secs(30) {
            let st = call(&mut c, &mut app, "legend_count_status", json!({}));
            state = st["structuredContent"]["state"].as_str().unwrap_or("").to_string();
            if state == "done" {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(state, "done", "the count finishes");
        let res = call(&mut c, &mut app, "legend_count_result", json!({}));
        let rc = &res["structuredContent"];
        assert_eq!(rc["total"].as_f64(), Some(2.0), "{res}");
        assert_eq!(rc["sheetsWithCounts"].as_f64(), Some(1.0), "{res}");
        assert_eq!(rc["skippedLarge"].as_f64(), Some(0.0), "{res}");
        let rs = rc["symbols"].as_array().cloned().unwrap_or_default();
        assert_eq!(rs.len(), 1, "Window was unticked: {res}");
        assert_eq!(rs[0]["name"], "Fire door", "{res}");
        assert_eq!(rs[0]["total"].as_f64(), Some(2.0), "{res}");
        assert_eq!(rs[0]["sheetsWithThis"].as_f64(), Some(1.0), "{res}");
        let links = rs[0]["sheets"].as_array().cloned().unwrap_or_default();
        assert_eq!(links[0]["sheet"], "legend, page 2", "the two squares are on the plan sheet: {res}");
        assert_eq!(links[0]["count"].as_f64(), Some(2.0), "{res}");
        // moving the level does not need a new search; at 0.99 the score (about 0.96) is under it
        let hi = call(&mut c, &mut app, "legend_count_result", json!({"level": 0.99}));
        assert_eq!(hi["structuredContent"]["total"].as_f64(), Some(0.0), "{hi}");
        let lo = call(&mut c, &mut app, "legend_count_result", json!({"level": 0.75}));
        assert_eq!(lo["structuredContent"]["total"].as_f64(), Some(2.0), "{lo}");
        // add: one undo step, the existing "Fire door" item reused, two count marks on page 2
        let add = call(&mut c, &mut app, "legend_count_add", json!({}));
        assert_eq!(add["structuredContent"], json!({"added": 2, "items": 1, "undo": "Assistant: count everything (legend)"}), "{add}");
        let p = app.pdf.as_mut().expect("the plan set is open");
        assert_eq!(p.takeoff.tk.marks().len(), 2);
        assert_eq!(p.takeoff.tk.marks()[0]["item"], "i1", "the existing count item by name: {:?}", p.takeoff.tk.marks());
        assert_eq!(p.takeoff.tk.marks()[0]["sheet"].as_str().map(|s| s.ends_with(":1")), Some(true), "on page 2");
        assert_eq!(p.takeoff.tk.items().len(), 1, "no duplicate item");
        assert_eq!(p.takeoff.tk.undo().as_deref(), Some("Assistant: count everything (legend)"));
        assert!(p.takeoff.tk.marks().is_empty());
    }

    /// Price memory (`prices-ui.js` `saved()`): a saved takeoff's priced, used items become the job's prices in the
    /// window's shared store (the page's localStorage `takeoffcraft.prices`), and the assistant's `prices_list` and
    /// `prices_apply` see them instead of an empty list — also in a fresh window that loads the memory from the store.
    #[test]
    fn price_memory_saved_with_the_project_is_seen_by_the_prices_tools() {
        let all: Vec<String> = ["read", "edit", "save", "export"].iter().map(|s| s.to_string()).collect();
        let mut c = Control::new(all, "t");
        let (svc, _mem) = cc_recovery::memory();
        let shared = cc_ui_egui::SharedStore::new(svc);
        let mut app = UiApp::default();
        app.services.store = Some(shared.clone());
        app.pdf = Some(cc_ui_egui::pdfview::PdfView::open("blank.pdf", &tiny_pdf()).expect("the blank plan set opens"));
        app.run("takeoff.mode", &cc_ui_egui::Params { name: Some("takeoff".into()), ..Default::default() }).unwrap();
        let store = app.services.store.clone();
        if let Some(p) = app.pdf.as_mut() {
            p.takeoff.prices_attach(store);
        }
        // an assistant-added takeoff: Door is priced and used (one count mark on the sheet)
        let added = call(
            &mut c,
            &mut app,
            "items_add",
            json!({"items":[{"name":"Door","type":"count","unit":"EA","material":"$10.00","labor":"$5.00"}]}),
        );
        assert_eq!(added["structuredContent"]["undo"], "Assistant: add 1 item", "{added}");
        let marked = call(&mut c, &mut app, "marks_add", json!({"item":"Door","sheet":"blank, page 1","marks":[{"pts":[[100,100]]}]}));
        assert_eq!(marked["structuredContent"]["undo"], "Assistant: add 1 count mark", "{marked}");
        let list = call(&mut c, &mut app, "prices_list", json!({}));
        assert_eq!(list["structuredContent"]["remembered"].as_u64(), Some(0), "nothing is remembered before a save: {list}");
        // the project save (project-ui.js saveProject → ST.pricesUi?.saved())
        let saved = app.pdf.as_mut().expect("the plan set is open").takeoff.prices_saved();
        assert_eq!(saved, 1, "Door's rates are remembered");
        assert!(shared.get("takeoffcraft.prices").is_some_and(|t| t.contains("\"door\"")), "the memory is saved to the shared store");
        let list = call(&mut c, &mut app, "prices_list", json!({}));
        let lc = &list["structuredContent"];
        assert_eq!(lc["remembered"].as_u64(), Some(1), "{list}");
        let items = lc["items"].as_array().cloned().unwrap_or_default();
        assert_eq!(items.len(), 1, "{list}");
        assert_eq!(items[0]["name"], "Door", "{list}");
        assert_eq!(items[0]["exact"], true, "{list}");
        assert_eq!(items[0]["jobs"].as_f64(), Some(1.0), "{list}");
        assert_eq!(items[0]["last"]["mat"].as_f64(), Some(100000.0), "{list}");
        assert_eq!(items[0]["last"]["lab"].as_f64(), Some(50000.0), "{list}");
        // clear Door's own rates and let the assistant price it from memory: one undo step, the remembered rates
        let id = {
            let p = app.pdf.as_mut().expect("the plan set is open");
            let id = p.takeoff.tk.items().first().and_then(|it| it.get("id")).and_then(Value::as_str).unwrap_or("").to_string();
            let mut patch = serde_json::Map::new();
            patch.insert("mat".into(), json!(0.0));
            patch.insert("lab".into(), json!(0.0));
            p.takeoff.tk.update_item(&id, &patch, Some("test: clear the rates")).unwrap();
            id
        };
        assert!(!id.is_empty());
        let applied = call(&mut c, &mut app, "prices_apply", json!({"mode":"last","only":"unpriced"}));
        assert_eq!(applied["structuredContent"]["priced"].as_u64(), Some(1), "{applied}");
        assert_eq!(applied["structuredContent"]["undo"], "Assistant: price 1 item from memory", "{applied}");
        let it = app.pdf.as_mut().expect("the plan set is open").takeoff.tk.items().first().cloned().unwrap_or(Value::Null);
        assert_eq!((it.get("mat").and_then(Value::as_f64), it.get("lab").and_then(Value::as_f64)), (Some(100000.0), Some(50000.0)));
        // a fresh window loads the memory from the shared store: the same job is still remembered and can be used
        let mut app2 = UiApp::default();
        app2.services.store = Some(shared.clone());
        app2.pdf = Some(cc_ui_egui::pdfview::PdfView::open("blank.pdf", &tiny_pdf()).expect("the blank plan set opens"));
        app2.run("takeoff.mode", &cc_ui_egui::Params { name: Some("takeoff".into()), ..Default::default() }).unwrap();
        let store2 = app2.services.store.clone();
        if let Some(p) = app2.pdf.as_mut() {
            p.takeoff.prices_attach(store2);
        }
        let added = call(&mut c, &mut app2, "items_add", json!({"items":[{"name":"Door","type":"count","unit":"EA"}]}));
        assert_eq!(added["structuredContent"]["undo"], "Assistant: add 1 item", "{added}");
        let list = call(&mut c, &mut app2, "prices_list", json!({}));
        assert_eq!(list["structuredContent"]["remembered"].as_u64(), Some(1), "the memory came from the store: {list}");
        assert_eq!(list["structuredContent"]["items"][0]["jobs"].as_f64(), Some(1.0), "{list}");
        let applied = call(&mut c, &mut app2, "prices_apply", json!({"mode":"last","only":"unpriced"}));
        assert_eq!(applied["structuredContent"]["priced"].as_u64(), Some(1), "{applied}");
        let it = app2.pdf.as_mut().expect("the plan set is open").takeoff.tk.items().first().cloned().unwrap_or(Value::Null);
        assert_eq!((it.get("mat").and_then(Value::as_f64), it.get("lab").and_then(Value::as_f64)), (Some(100000.0), Some(50000.0)));
    }
}

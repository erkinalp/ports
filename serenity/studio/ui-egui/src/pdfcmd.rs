//! The sheet view's `takeoff.*` and `markup.*` commands beyond the first few (which stay in lib.rs): each is the action a
//! panel widget or a click runs, reachable headless (`cadcraft-shot --run ID=NAME`), the control channel and scripts.
//!
//! TakeoffCraft:
//! - `takeoff.select` name = item id: the current item (Draw uses it).
//! - `takeoff.set` name = `field=text`: a field of the current item's settings (see `TakeoffMode::item_field`).
//! - `takeoff.comp` name = `add` | `remove:<id>` | `<id>:<field>=<text>`: the item's assembly.
//! - `takeoff.itemact` name = up | down | delete | dup.
//! - `takeoff.tool` name = select | draw | cutout | circle | cutcircle | note | cloud | highlight.
//! - `takeoff.note` name = add:TEXT (the asked text of a new markup; `\n` = a new line) | cancel | select:<id> |
//!   text:TEXT | status:open|answered|closed | remove | open-only:on|off.
//! - `takeoff.group` name = new:NAME|REPEAT (a typical group of the selected marks) | cancel | rename:<id>:NAME |
//!   repeat:<id>:N | select:<id> | delete:<id>.
//! - `takeoff.arc` name = on | off (no name: toggles) | method:3P|SCE|SCA|SCL|SEA|SED|SER|CSE|CSA|CSL (the arc method
//!   for runs / areas / cut-outs): arc mode (R).
//! - `takeoff.drag` name = `x1,y1:x2,y2`: a press, the pointer moved, the release (Select drags a corner of the
//!   selected mark or the middle of one of its arcs).
//! - `takeoff.compare` name = `<file>:<page>` (the older sheet, e.g. "f1:0", over the open one) | align (the next four
//!   clicks: old, new, old, new) | find (Find changes) | move (Move takeoff here; a scales-differ question is answered
//!   "Move them anyway") | close. `takeoff.flag` name = next (the next flagged mark); `takeoff.mark=flag.checked`.
//! - `takeoff.view3d` name = on | off (no name: toggles) | pick:<mark id>[,shift] (a click on its object) | glb |
//!   stack:on|off | levels:<file>:<page>=<length>;… (a blank length takes the sheet out of the stack).
//! - `takeoff.edit` name = copy | cut | paste | paste-in-place | duplicate | select-all | select-none | delete | escape.
//! - `takeoff.deduct` name = on | off (no name: toggles).
//! - `takeoff.pointer` name = `x,y[,shift]`: a click through pointFor (Snap to the drawing's linework, 45°);
//!   `takeoff.hover` the same, where the pointer rests (typed lengths go toward it); `takeoff.pdrag` name =
//!   `x1,y1:x2,y2[,shift]`: a corner of the selected mark dragged, its end through pointFor.
//! - `takeoff.snap` name = on | off (F3); `takeoff.snap45` name = on | off (Settings › Snap to 45° without Shift);
//!   `takeoff.type` name = TEXT: the typed entry of the run, outline, cut-out or circle being drawn (Enter; an empty
//!   text finishes it).
//! - `takeoff.click` name = `x,y[,shift]` (PDF user space of the open sheet): a click with the tool.
//! - `takeoff.mark` name = `select:<id>` | `field=text` (see `TakeoffMode::mark_field`).
//! - `takeoff.area` name = see `TakeoffMode::area_edit`.
//! - `takeoff.undo`, `takeoff.redo`.
//! - `takeoff.bids` name = the bid packages and leveling actions (takeoffbids.rs): `level` | `close` (the windows) |
//!   `open:<pkg key>` | `field:<name>=<text>` | `pick:<uuid>:<email>=on|off` | `connect` | `subs` | `send` (the send
//!   dialog) | `get:<pkg key>` | `getall` | `review:<request uuid>|<review JSON>` | `csv:<pkg key>` |
//!   `addbid:<pkg>|<bidder>|<amount>` | `bidder:<bid id>=<text>` | `amount:<bid id>=<text>` |
//!   `left:<bid id>:<item id>=on|off` | `removebid:<bid id>` | `award:<pkg>|<bid id or ->`.
//!
//! MarkupCraft (points in PDF user space of the open sheet):
//! - `pdf.zoom` factor = screen pixels per PDF point; `markup.clock` factor = ms (a fixed clock for ids and dates;
//!   `app.tz` fixes the zone of the local-time fields: zip dates, list dates).
//! - `markup.down | move | up | dbl` name = `x,y[,shift]`: the pointer with the current tool (dbl = a double-click's
//!   second press); `markup.enter`, `markup.esc`.
//! - `markup.type` name = the editor's text; `markup.commit` (Ctrl+Enter).
//! - `markup.style` name = `key=value` (color, width, fill on|off|#hex, fillOpacity, opacity, fontSize): the
//!   selection, or the tool's next markups; `markup.prop` name = `field=value` (status, subject, layer, text,
//!   comment, label, stamp).
//! - `pdf.file` name = a file id ("f2"): open that file of the plan set (another PDF joins by opening it).
//! - `markup.compare` name = the old sheet's key ("f1:0") against the open sheet, `cloud`, `stop`, `mode:picture|lines`,
//!   `nudge:x,y` (steps), `step:N` (pt), `align` (the next four clicks), `reset`, `balance:0–100`, `set:f1>f2` (compare
//!   two sets), `set-cloud`.
//! - `markup.export=bcf` (the listed markups as BCF 2.1); `markup.bcf` name = PATH (import a BCF file).
//! - `markup.cal` name = the calibrate line's real distance; `markup.delete`, `markup.redo`, `markup.save`.
//! - `markup.edit` name = copy | cut | paste | paste-in-place | paste-at:x,y (the pointer's place) | duplicate |
//!   select-all | select-none.
//! - `markup.reply` name = the reply's text (the selected markup's thread); `markup.tab` name = the right panel's tab.
//! - `markup.chest` name = save:NAME (the selected markup's look) | use:I | remove:I | import:PATH | export.
//! - `markup.cutout` name = start (in the selected area) | remove; `markup.space` name = start | name:NAME (names the
//!   outline just finished) | cancel; `markup.legend` name = x,y (its top-right corner; else the view's);
//!   `markup.link` name = follow (the selected markup's link) | back; `markup.punch` name = add | assignee=… | due=… |
//!   status=… | remove (the selected markup) | export.
//! - `markup.picture` name = PATH (a PNG or JPEG for the stamp tool); `markup.signature` name = PATH (a PNG used as the
//!   signature, as the signature pad makes it); `markup.photo` name = `PATH|caption` (a photo on the thread).
//! - `markup.rename` name = `number|title` of the open sheet (both empty: what the file says).
//! - `markup.pages` name = rotate-cw | rotate-ccw | move-up | move-down | insert-blank | add-blank | delete:PAGES |
//!   extract:PAGES (saved) | insert-pdf:PATH (PAGES as "1-3, 5").
//! - `markup.filter` name = `key=value` (sheet: "" | current | a sheet key; author, status, type, layer, space, field,
//!   sort); `markup.jump` name = a row of the list (0-based) or a markup id; `markup.export` name = csv | xlsx | pdf.
//! - `markup.slip` name = open:PATH[|PATH] (the revised set joins; the review opens) | skip:on|off | stamp:on|off |
//!   ok | ok:I,J… | cancel; `markup.flatten` (the window) | all | sel | cancel; `markup.clean` (MRK-015: the clean copy,
//!   0.16.0 `save-ui.js` `saveClean`: no notes, private notes or pasteboard items, "<name> (clean).pdf" to the outbox);
//!   `markup.print` (this sheet, or the window with several sheets) | pages (the window) | sheet | file | set |
//!   pages:LIST | cancel; `markup.close` (the unsaved question when there are changes) | discard | save | cancel.
//! - `markup.prop` name = `field:<column key>=value`: the selected markup's value in a custom column.
//! - `markup.sidecar` name = `save` (the tasks file `<name>.markups.json` to the host's save) | `open:PATH` (read a
//!   tasks file through the host and put its tasks on the markups it names; one undo step).
//! - `markup.new` (MRK-014) name = empty (the New blank pages dialog, `blank-ui.js` `askBlank`: paper, orientation,
//!   grid, pages, remembered in the prefs' `blank`) | JSON `{paper, orient, grid, pages}` (`newBlank(given)`, made at
//!   once): a blank PDF named `Untitled-N.pdf` (after the open files' names) opened like any other file.
//! - `tasks_list` name = JSON filter options (`state`, `assignee`, `open`, `overdue`, `sheet`, `offset`, `limit`):
//!   the task rows as `{total, offset, tasks}` (agents.js `tasks_list`), written to the trace note.
//! - `tasks_set` name = JSON task patch (`id`, `title`, `assignee`, `assigneeKind`, `due`, `state`, `link`, `element`,
//!   `elementApp`, `elementFile`, `elementState`, `tolerance`): make a markup a task or change its task (agents.js
//!   `task_set`); the result `{id, task, undo}` is the trace note.
//! - `tasks_check` name = JSON (`ids`, `elements`, `tolerance`): check open tasks against the reported element states
//!   and the newer sheets; the first element state is kept as the baseline, what changed is closed (agents.js
//!   `tasks_check`); the result object is the trace note.
//! - `markup.redline` (MRK-008) name = `export[:REV]` (the open markups as `<set>[-REV].redline.json` in the outbox) |
//!   `answers:PATH` (a redline answers file through the host: status Accepted/Rejected/Completed, one undo step).
//! - `markup.permit` name = PATH (BimCraft's `01-review-comments.csv` → notes down the open sheet's left margin);
//!   `markup.progress` name = PATH (CivilCraft's progress JSON → notes); `markup.hazop` name = PATH (CadCraft's
//!   `cadcraft-hazop-markers` JSON → rectangles at the typed HAZOP print scale); `markup.voice` name = PATH (a
//!   recording → a voice note at the middle of the open sheet); `markup.decision` name = TEXT (pin a decision there).
//! - `markup.changes` (MRK-008): the plain list of changes between the first and last open files, kept in
//!   `cmp.changes`/`cmp.changes_text` (Compare › Compare two sets › List the changes).
//! - `markup.find` name = go=TEXT (Find) | scope=all|sheet | case=on|off | word=on|off | show=I (the hit's sheet,
//!   zoomed) | cloud (Cloud all); `markup.autolink` (look for sheet callouts: the review opens) | ok | ok:I,J… (only
//!   those rows ticked) | cancel; `markup.bookmarks` name = build | add:TITLE | rename:I:TITLE | remove:I | go:I (the
//!   open file's bookmarks, I = the panel's row); `markup.columns` (the editor) or name = a JSON list of columns
//!   [{key?, name, type: text|choice|number|date, choices}] (Save columns).
//! - `markup.batchlinks` (M.6) name = start | refresh | edit:I:NUMBER|TITLE | fix:NO=SHEET | view:I=VIEWID | ok |
//!   ok:I,J… | cancel: the two-step batch links review over `cc_markup::batchlink` (the sheet list from the title
//!   blocks, then the plan of new / keep / update / broken / miss / hand callout links made in one undo step;
//!   existing `linkView`s are cleaned as hostile input).
//! - `markup.arc` (M.7) name = method:3P|SCE|SCA|SCL|SEA|SED|SER|CSE|CSA|CSL | type:TEXT | back | cancel: the Arc tool's
//!   ten-method state machine (clicks come through `markup.tool=arc` and `markup.down` / `markup.move`).
//! - `markup.area` (MRK-006) name = shape:rect|ellipse|free | markups:on|off | dpi:screen|72|150|300 | tint:#rrggbb|none |
//!   opacity:V | copy | overlay | png | clear: the Copy area tool's bar and actions; the drag comes through
//!   `markup.tool=areacopy` and `markup.down` / `markup.move` / `markup.up` (screen pixels from the page's top-left),
//!   Enter copies and Esc clears the area.
//! - `markup.notes` (MRK-011) name = open | close | toggle | shown:on|off | board | scope:regular|note|private |
//!   new:regular|note|private | seal | adopt | file: the Notes UI (notes-ui.js) — the Notes tab, the Show notes switch,
//!   the pasteboard view, the selection's scope and what new markups are, plus the port's direct seal/adopt/file.
//! - `markup.layers` (MRK-013) name = new:NAME | rename:FROM|TO | current:NAME (empty = No layer) | hide:NAME |
//!   show:NAME | lock:NAME | unlock:NAME | color:NAME|#rrggbb: the Layers panel (layers-ui.js) — a new layer made
//!   current, a rename (its state moves and its markups follow in one undo step `undo.layer.rename`), the current
//!   layer (`layer_current`: a hidden one shows), hiding/showing and locking/unlocking (the selection keeps only what
//!   is still open), and a layer's own colour (`cleanLayerColor`, or the palette's by its place).
//! - `markup.issues` (M.8) name = open | issue | issue:{json} | issue-cancel | changes:ID | changes-close | record |
//!   record:ID | record-cancel | record-save:{json} | record-remove:ID | issue-remove:ID | mark | export | csv |
//!   import-json:TEXT | import:PATH: the Issues panel and issues-markup glue over `cc_markup::issuelog` (the history
//!   is kept per open set; the PDF shell is not written yet).
//! - `markup.myobjects` name = open | close | refresh | keep | signout | signin | remove-no | search:<TEXT> |
//!   token:<ccu_…> | remove:<UUID> | remove-yes:<UUID> | move:<UUID>|<FOLDER> | use:<UUID> |
//!   folder:new:<PARENT>|<NAME> | folder:rename:<PATH>|<NAME> | folder:move:<FROM>|<INTO> | folder:remove:<PATH> |
//!   base:<http://host:port> (MarkupCraft's My objects panel: list, folders, Keep a file, Remove, Stamp it).

use crate::{Params, UiApp};

fn pt(spec: &str, what: &str) -> Result<[f64; 2], String> {
    let v: Vec<f64> = spec.split(',').filter_map(|x| x.trim().parse().ok()).filter(|x: &f64| x.is_finite()).collect();
    match v[..] {
        [x, y] => Ok([x, y]),
        _ => Err(format!("{what}: name = x,y (PDF user space)")),
    }
}

/// Run one of the sheet view's commands.
pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    let name = params.name.clone().unwrap_or_default();
    if id == "markup.myobjects" {
        return crate::markupmyobj::run(app, &name);
    }
    if id == "markup.new" {
        // MRK-014: File › New (blank-ui.js newBlank): no PDF is needed yet — the blank set makes the first one
        return crate::markupblank::run(app, &name);
    }
    if id == "markup.save" {
        // Save marked-up PDF through the host's save
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64);
        let outs = app.pdf.as_mut().ok_or("markup.save: open a PDF first")?.save_files(now)?;
        let save = app.services.save.as_mut().ok_or("markup.save: saving is not available here")?;
        let mut done = Vec::new();
        for (file, bytes) in outs {
            if let Some(to) = save(&file, bytes)? {
                done.push(to);
            }
        }
        // markupcraft.js save: save.done with the files saved
        if !done.is_empty() {
            app.message = crate::lang::t(&crate::lang::MARKUPCRAFT, "save.done", &[("list", done.join("; "))]);
        }
        return Ok(());
    }
    // commands that read a file by its path, through the host
    let file_arg = match id {
        "markup.picture" | "markup.signature" | "markup.bcf" => Some(name.as_str()),
        "markup.photo" => Some(name.split_once('|').map_or(name.as_str(), |(a, _)| a)),
        "markup.chest" => name.strip_prefix("import:"),
        "markup.record" => name.strip_prefix("merge:"),
        "markup.sidecar" => name.strip_prefix("open:"),
        "markup.redline" => name.strip_prefix("answers:"),
        "markup.permit" | "markup.progress" | "markup.hazop" | "markup.voice" => Some(name.as_str()),
        _ => None,
    };
    if let Some(path) = file_arg {
        let read = app.services.read_path.as_mut().ok_or_else(|| format!("{id}: reading files is not available here"))?;
        let f = read(path)?;
        let p = app.pdf.as_mut().ok_or_else(|| format!("{id}: open a PDF first"))?;
        match id {
            "markup.picture" => p.set_picture(&f.name, &f.bytes),
            "markup.signature" => {
                let src =
                    cc_markup::imagestamp::clean_image(&format!("data:image/png;base64,{}", cc_markup::imagestamp::b64_encode(&f.bytes)));
                p.set_signature(&src)?;
            }
            "markup.photo" => p.photo_reply(&f.name, &f.bytes, name.split_once('|').map_or("", |(_, c)| c))?,
            "markup.bcf" => p.import_bcf(&f.name, &f.bytes),
            "markup.record" => p.field_merge_bytes(&f.name, &f.bytes),
            "markup.sidecar" => p.sidecar_open(&f.name, &f.bytes)?,
            "markup.redline" => p.redline_answers(&String::from_utf8_lossy(&f.bytes)),
            "markup.permit" => p.import_permit_csv(&String::from_utf8_lossy(&f.bytes)),
            "markup.progress" => p.import_progress_json(&String::from_utf8_lossy(&f.bytes)),
            "markup.hazop" => p.import_hazop_json(&String::from_utf8_lossy(&f.bytes)),
            "markup.voice" => p.voice_add(&f.name, &f.bytes)?,
            _ => p.import_chest(&f.name, &f.bytes),
        }
        if p.tools.prefs_dirty {
            p.tools.prefs_dirty = false;
            let old = app.mc_prefs.clone();
            app.mc_prefs = p.tools.prefs_json();
            crate::markupblank::keep_prefs(&old, &mut app.mc_prefs);
        }
        return Ok(());
    }
    if id == "markup.slip"
        && let Some(paths) = name.strip_prefix("open:")
    {
        // the revised set, read through the host (several files: PATH|PATH)
        let read = app.services.read_path.as_mut().ok_or("markup.slip: reading files is not available here")?;
        let mut list = Vec::new();
        for path in paths.split('|').filter(|p| !p.is_empty()) {
            let f = read(path)?;
            list.push((f.name, f.bytes));
        }
        let p = app.pdf.as_mut().ok_or("markup.slip: open a PDF first")?;
        p.slip_open(&list);
        return Ok(());
    }
    if id == "markup.issues"
        && let Some(path) = name.strip_prefix("import:")
    {
        // an issue history JSON file, read through the host
        let read = app.services.read_path.as_mut().ok_or("markup.issues: reading files is not available here")?;
        let f = read(path)?;
        let p = app.pdf.as_mut().ok_or("markup.issues: open a PDF first")?;
        match String::from_utf8(f.bytes) {
            Ok(text) => p.issue_import_json(&text),
            Err(_) => {
                p.issues.msg = cc_markup::i18n::t0("issues.err.import.format");
                p.issues.err = true;
            }
        }
        return Ok(());
    }
    if id == "markup.pages"
        && let Some(path) = name.strip_prefix("insert-pdf:")
    {
        // the picked PDF, read through the host
        let read = app.services.read_path.as_mut().ok_or("markup.pages: reading files is not available here")?;
        let f = read(path)?;
        let p = app.pdf.as_mut().ok_or("markup.pages: open a PDF first")?;
        p.pages_op("insert-pdf", "", Some((&f.name, &f.bytes)))?;
        return Ok(());
    }
    if id == "takeoff.carbon" && (name.starts_with("import:") || name.starts_with("text:")) {
        // carbon factor rows from a JSON/CSV file (or text), read through the host and overlaid on the takeoff's carbon table
        let (text, file_name) = if let Some(t) = name.strip_prefix("text:") {
            (t.to_string(), "text".to_string())
        } else {
            let path = name.strip_prefix("import:").unwrap_or("");
            let read = app.services.read_path.as_mut().ok_or("takeoff.carbon: reading files is not available here")?;
            let f = read(path)?;
            (String::from_utf8(f.bytes).map_err(|_| "takeoff.carbon: the file is not text")?, f.name)
        };
        let (rows, errors) = if file_name.to_ascii_lowercase().ends_with(".csv") {
            cc_takeoff::carbon_factors::read_table_csv(&text)
        } else {
            cc_takeoff::carbon_factors::read_table_json(&text)
        };
        if rows.is_empty() {
            return Err(format!(
                "takeoff.carbon: {} has no factor rows ({})",
                file_name,
                errors.first().and_then(|e| e.get("code")).and_then(|v| v.as_str()).unwrap_or("empty")
            ));
        }
        let p = app.pdf.as_mut().ok_or("takeoff.carbon: open a PDF first")?;
        p.sync_takeoff();
        let base = p.takeoff.tk.state.get("carbon").cloned().unwrap_or_else(cc_takeoff::carbon::empty_carbon);
        let mut c = cc_takeoff::carbon::read_carbon(&base).unwrap_or_else(cc_takeoff::carbon::empty_carbon);
        let mut existing: Vec<serde_json::Value> = c.get("rows").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for r in rows.iter().take(cc_takeoff::carbon::LIMIT_ROWS) {
            let id = r.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if existing.iter().any(|x| x.get("id").and_then(|v| v.as_str()) == Some(id)) {
                if let Some(slot) = existing.iter_mut().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id)) {
                    *slot = r.clone();
                }
            } else {
                existing.push(r.clone());
            }
        }
        existing.truncate(cc_takeoff::carbon::LIMIT_ROWS);
        if let Some(o) = c.as_object_mut() {
            o.insert("rows".into(), serde_json::Value::Array(existing));
        }
        p.takeoff.tk.set_carbon(&c, &cc_takeoff::i18n::t("eg14.undo.import"))?;
        let n = rows.len();
        let skipped = errors.len();
        p.takeoff.message =
            format!("Carbon factors: {n} rows imported{}", if skipped > 0 { format!(", {skipped} skipped") } else { String::new() });
        return Ok(());
    }
    if id == "takeoff.supply" && (name.starts_with("import:") || name.starts_with("text:")) {
        // a supplier's stock/lead CSV (or text), read through the host and joined to the project's supply sources
        let (text, file_name) = if let Some(t) = name.strip_prefix("text:") {
            (t.to_string(), "text".to_string())
        } else {
            let path = name.strip_prefix("import:").unwrap_or("");
            let read = app.services.read_path.as_mut().ok_or("takeoff.supply: reading files is not available here")?;
            let f = read(path)?;
            (String::from_utf8(f.bytes).map_err(|_| "takeoff.supply: the file is not text")?, f.name)
        };
        let parsed = cc_takeoff::supply::read_supply_csv(&text);
        let rows = parsed.get("rows").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        if rows.is_empty() {
            return Err(format!(
                "takeoff.supply: {} has no stock rows ({})",
                file_name,
                parsed.get("error").and_then(|v| v.as_str()).unwrap_or("empty")
            ));
        }
        let p = app.pdf.as_mut().ok_or("takeoff.supply: open a PDF first")?;
        p.sync_takeoff();
        let state = p.takeoff.tk.state.clone();
        let est = cc_takeoff::model::base_estimate(&state).to_json();
        let src = serde_json::json!({"name": file_name, "at": cc_takeoff::bids_ui::to_iso(cc_clock::now_ms()), "rows": rows});
        let res = cc_takeoff::supply::add_source(state.get("supply"), &src, Some(&est));
        p.takeoff.tk.set_supply(&res.supply, &cc_takeoff::i18n::t("eg51.undo.import"))?;
        p.takeoff.message = format!("Supply: {} rows kept, {} dropped, {} matched.", res.kept, res.dropped, res.matched);
        return Ok(());
    }
    if (id == "takeoff.quantities" || id == "takeoff.tagqty")
        && (name.starts_with("text:") || name.starts_with("import:") || name.starts_with("open:"))
    {
        // a quantities file / a tag-schedule CSV, read through the host or given as text, imported into the open takeoff
        let text = if let Some(t) = name.strip_prefix("text:") {
            t.to_string()
        } else {
            let path = name
                .strip_prefix("import:")
                .or_else(|| name.strip_prefix("open:"))
                .ok_or("takeoff.quantities: name = import:PATH | text:TEXT")?;
            let read = app.services.read_path.as_mut().ok_or("takeoff.quantities: reading files is not available here")?;
            let f = read(path)?;
            String::from_utf8(f.bytes).map_err(|_| "takeoff.quantities: the file is not text")?
        };
        let now = cc_takeoff::bids_ui::to_iso(cc_clock::now_ms());
        let p = app.pdf.as_mut().ok_or("takeoff.quantities: open a PDF first")?;
        p.sync_takeoff();
        let project = p.takeoff.tk.state.get("name").and_then(|v| v.as_str()).unwrap_or("Takeoff").to_string();
        let qf = if id == "takeoff.tagqty" {
            let sched = cc_takeoff::tagqty::read_schedule(&text);
            let g = cc_takeoff::tagqty::guess(&sched);
            let name_col = g.get("nameCol").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let qty_col = g.get("qtyCol").and_then(|v| v.as_u64()).map(|v| v as usize);
            let unit = g.get("unit").and_then(|v| v.as_str()).unwrap_or("EA");
            let mult = g.get("mult").and_then(|v| v.as_f64()).unwrap_or(1.0);
            let b = cc_takeoff::tagqty::build(&sched, name_col, qty_col, unit, mult, &project, "Tag schedule", &now);
            if b.get("ok") != Some(&serde_json::json!(true)) {
                return Err(format!("takeoff.tagqty: {}", b.get("error").and_then(|v| v.as_str()).unwrap_or("error")));
            }
            cc_takeoff::fixedqty::read_quantities(b.get("file").unwrap_or(&serde_json::json!({})))
        } else {
            let v: serde_json::Value = serde_json::from_str(&text).map_err(|_| "takeoff.quantities: not JSON")?;
            if !cc_takeoff::fixedqty::is_quantities(&v) {
                return Err("takeoff.quantities: not a cadcraft-quantities file".into());
            }
            cc_takeoff::fixedqty::read_quantities(&v)
        };
        if qf.get("ok") != Some(&serde_json::json!(true)) {
            return Err(format!("takeoff.quantities: {}", qf.get("error").and_then(|v| v.as_str()).unwrap_or("refused")));
        }
        let res = cc_takeoff::fixedqty::import_quantities(&mut p.takeoff.tk, &qf, &now)?;
        let n = |k: &str| res.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        p.takeoff.message = format!("Added {:.0} quantities, updated {:.0}, unchanged {:.0}.", n("added"), n("updated"), n("same"));
        return Ok(());
    }
    let r = if id == "takeoff.bids" {
        let p = app.pdf.as_mut().ok_or("takeoff.bids: open a PDF first")?;
        p.sync_takeoff();
        p.bid_act(&name)
    } else {
        run_pdf(app, id, params, &name)
    };
    host(app)?;
    if let Some(p) = app.pdf.as_mut() {
        p.sync_takeoff();
        // the 3D view follows every change, as 0.5's model listener rebuilds it
        if p.d3.is_some() && id.starts_with("takeoff.") && id != "takeoff.view3d" {
            p.update3d();
        }
    }
    if let Some(p) = app.pdf.as_mut()
        && p.tools.prefs_dirty
    {
        p.tools.prefs_dirty = false;
        let old = app.mc_prefs.clone();
        app.mc_prefs = p.tools.prefs_json();
        crate::markupblank::keep_prefs(&old, &mut app.mc_prefs);
    }
    // files the command made (exports, extracted pages) go to the host's save
    if let Some(p) = app.pdf.as_mut() {
        let outs = std::mem::take(&mut p.outbox);
        if !outs.is_empty() {
            let save = app.services.save.as_mut().ok_or_else(|| format!("{id}: saving is not available here"))?;
            for (file, bytes) in outs {
                save(&file, bytes)?;
            }
        }
    }
    r
}

/// What the sheet view asked of the host: a PDF to print (`Services::open_pdf`, else saved), or the set closed (the
/// files with changes saved first when asked; the set stays open if they could not be).
pub fn host(app: &mut UiApp) -> Result<(), String> {
    let Some(act) = app.pdf.as_mut().and_then(|p| p.host_act.take()) else { return Ok(()) };
    match act {
        crate::markupslip::HostAct::Print(name, bytes) => {
            if let Some(open) = app.services.open_pdf.as_mut() {
                open(&name, &bytes)?;
            } else if let Some(save) = app.services.save.as_mut() {
                save(&name, bytes)?;
            } else {
                return Err("markup.print: printing is not available here".into());
            }
        }
        crate::markupslip::HostAct::Close { save } => {
            if save {
                let now = app.pdf.as_ref().map_or(0.0, |p| p.now());
                let outs = app.pdf.as_mut().map(|p| p.save_files(now)).transpose()?.unwrap_or_default();
                let saver = app.services.save.as_mut().ok_or("markup.close: saving is not available here")?;
                for (file, bytes) in outs {
                    saver(&file, bytes)?;
                }
                if app.pdf.as_ref().is_some_and(|p| !p.store.dirty_sheets.is_empty()) {
                    return Ok(());
                }
            }
            app.pdf = None;
            app.message = cc_markup::i18n::t0("close.done");
        }
    }
    Ok(())
}

fn run_pdf(app: &mut UiApp, id: &str, params: &Params, name: &str) -> Result<(), String> {
    let name = name.to_string();
    let p = app.pdf.as_mut().ok_or_else(|| format!("{id}: open a PDF first"))?;
    p.sync_takeoff();
    let tk = &mut p.takeoff;
    if id.starts_with("takeoff.") {
        // each command says its own status line (or none)
        tk.message.clear();
    }
    match id {
        "takeoff.select" => {
            if tk.tk.item(&name).is_none() {
                return Err(format!("takeoff.select: no item {name}"));
            }
            tk.item = Some(name);
            tk.pts.clear();
            tk.ded.clear();
            if tk.tool == "select" {
                tk.tool = "draw";
            }
            Ok(())
        }
        "takeoff.set" => {
            let (f, v) = name.split_once('=').ok_or("takeoff.set: name = field=text")?;
            tk.item_field(f, v)
        }
        "takeoff.comp" => tk.comp_edit(&name),
        "takeoff.itemact" => tk.item_action(&name),
        "takeoff.tool" => {
            let tool = match name.as_str() {
                "select" => "select",
                "draw" => "draw",
                "cutout" => "cutout",
                "circle" => "circle",
                "cutcircle" => "cutcircle",
                "note" => "note",
                "cloud" => "cloud",
                "highlight" => "highlight",
                _ => {
                    return Err(format!(
                        "takeoff.tool: unknown tool {name} (select, draw, cutout, circle, cutcircle, note, cloud, highlight)"
                    ));
                }
            };
            tk.set_tool(tool);
            Ok(())
        }
        "takeoff.tagqty" => {
            match name.as_str() {
                "open" => p.takeoff.tagqty.open = true,
                "close" => p.takeoff.tagqty.open = false,
                other => return Err(format!("takeoff.tagqty: unknown action {other} (open, close, import:PATH, text:TEXT)")),
            }
            Ok(())
        }
        "takeoff.quantities" => {
            if name.as_str() == "pick" {
                p.takeoff.want_quantities_pick = true;
                Ok(())
            } else {
                Err("takeoff.quantities: pick | import:PATH | text:TEXT".into())
            }
        }
        "takeoff.cad" => {
            let (k, rest) = name.as_str().split_once(':').unwrap_or((name.as_str(), ""));
            match k {
                "open" => p.takeoff.cad.open = true,
                "close" => p.takeoff.cad.open = false,
                "tab" => {
                    if !matches!(rest, "block" | "shape" | "text") {
                        return Err("takeoff.cad: tab = block | shape | text".into());
                    }
                    p.takeoff.cad.count.tab = rest.to_string();
                }
                "scope" => {
                    if !matches!(rest, "sheet" | "drawing") {
                        return Err("takeoff.cad: scope = sheet | drawing".into());
                    }
                    p.takeoff.cad.count.scope = rest.to_string();
                }
                "block" => p.takeoff.cad.count.block = Some(rest.to_string()),
                "text" => p.takeoff.cad.count.text = rest.to_string(),
                "target" => p.takeoff.cad.count.target = rest.to_string(),
                "layer" => {
                    let (layer, val) = rest.rsplit_once(':').ok_or("takeoff.cad: layer:<name>:on|off|reset")?;
                    let on = match val {
                        "on" | "true" | "1" => Some(true),
                        "off" | "false" | "0" => Some(false),
                        "reset" => None,
                        _ => return Err("takeoff.cad: layer = <name>:on|off|reset".into()),
                    };
                    p.set_cad_layer(layer, on)?;
                }
                "layers" => {
                    if rest != "reset" {
                        return Err("takeoff.cad: layers = reset".into());
                    }
                    let names: Vec<String> = p
                        .cur
                        .cad
                        .as_ref()
                        .and_then(|s| s.get("cad"))
                        .and_then(|c| c.get("layerOverride"))
                        .and_then(|o| o.as_object())
                        .map(|o| o.keys().cloned().collect())
                        .unwrap_or_default();
                    for n in names {
                        p.set_cad_layer(&n, None)?;
                    }
                }
                other => {
                    return Err(format!(
                        "takeoff.cad: unknown action {other} (open, close, tab, scope, block, text, target, layer, layers)"
                    ));
                }
            }
            Ok(())
        }
        "takeoff.supply" => {
            let (k, _rest) = name.as_str().split_once(':').unwrap_or((name.as_str(), ""));
            match k {
                "open" => p.takeoff.supply.open = true,
                "close" => p.takeoff.supply.open = false,
                "check" => {
                    let state = p.takeoff.tk.state.clone();
                    let est = cc_takeoff::model::base_estimate(&state).to_json();
                    let supply = state.get("supply").cloned().unwrap_or_else(cc_takeoff::supply::empty_supply);
                    let res = cc_takeoff::supply::check(&est, &supply);
                    let n = |k: &str| res.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
                    p.takeoff.message = format!(
                        "Supply check: {} short, {} late, {} unknown, {} unit, {} unmatched.",
                        n("short"),
                        n("late"),
                        n("unknown"),
                        n("unit"),
                        n("unmatched")
                    );
                }
                "clear" => {
                    p.takeoff.tk.set_supply(&serde_json::Value::Null, &cc_takeoff::i18n::t("eg51.undo.clear"))?;
                }
                "order-csv" => {
                    let state = p.takeoff.tk.state.clone();
                    let text = crate::takeoffsupply::order_csv(&state);
                    p.outbox.push(("supply-order.csv".into(), text.into_bytes()));
                }
                other => return Err(format!("takeoff.supply: unknown action {other} (check, clear, import:PATH)")),
            }
            Ok(())
        }
        "takeoff.carbon" => {
            let (k, rest) = name.as_str().split_once(':').unwrap_or((name.as_str(), ""));
            match k {
                "open" => p.takeoff.carbon.open = true,
                "close" => p.takeoff.carbon.open = false,
                "module" => {
                    let (m, val) = rest.split_once(':').ok_or("takeoff.carbon: module:<a4|a5>:on|off")?;
                    if m != "a4" && m != "a5" {
                        return Err("takeoff.carbon: only a4 and a5 can be switched".into());
                    }
                    let on = matches!(val, "on" | "true" | "1");
                    let mut c = p
                        .takeoff
                        .tk
                        .state
                        .get("carbon")
                        .cloned()
                        .unwrap_or(serde_json::json!({"v":1,"rows":[],"pick":{},"modules":["a1a3"]}));
                    let mut mods: Vec<serde_json::Value> =
                        c.get("modules").and_then(|v| v.as_array()).cloned().unwrap_or_else(|| vec![serde_json::json!("a1a3")]);
                    mods.retain(|x| x.as_str() != Some(m));
                    if on {
                        mods.push(serde_json::json!(m));
                    }
                    if !mods.iter().any(|x| x.as_str() == Some("a1a3")) {
                        mods.push(serde_json::json!("a1a3"));
                    }
                    if let Some(o) = c.as_object_mut() {
                        o.insert("modules".into(), serde_json::Value::Array(mods));
                    }
                    p.takeoff.tk.set_carbon(&c, &cc_takeoff::i18n::t("eg14.undo.modules"))?;
                }
                "pick" => {
                    let (item, val) = rest.split_once(':').ok_or("takeoff.carbon: pick:<itemId>:<rowId|none>")?;
                    let mut c = p
                        .takeoff
                        .tk
                        .state
                        .get("carbon")
                        .cloned()
                        .unwrap_or(serde_json::json!({"v":1,"rows":[],"pick":{},"modules":["a1a3"]}));
                    if let Some(o) = c.as_object_mut() {
                        if let Some(pk) = o.get_mut("pick").and_then(|v| v.as_object_mut()) {
                            if val == "-" || val == "auto" {
                                pk.remove(item);
                            } else {
                                pk.insert(item.to_string(), serde_json::json!(val));
                            }
                        }
                    }
                    p.takeoff.tk.set_carbon(&c, &cc_takeoff::i18n::t("eg14.undo.pick"))?;
                }
                "set" | "clear" => {
                    let raw = if k == "set" {
                        serde_json::from_str::<serde_json::Value>(rest).map_err(|_| "takeoff.carbon: set:<JSON>")?
                    } else {
                        serde_json::Value::Null
                    };
                    p.takeoff.tk.set_carbon(&raw, &cc_takeoff::i18n::t("undo.carbon"))?;
                    p.takeoff.message = if k == "set" { "Carbon choices saved.".into() } else { "Carbon choices cleared.".into() };
                }
                "csv" => {
                    let state = p.takeoff.tk.state.clone();
                    let est = cc_takeoff::model::base_estimate(&state).to_json();
                    let items = cc_takeoff::jv::arr(state.get("items")).cloned().unwrap_or_default();
                    let res = cc_takeoff::carbon::calc_carbon(&est, &items, state.get("carbon"));
                    let csv = cc_takeoff::carbon::carbon_csv(&res, None);
                    p.outbox.push(("carbon.csv".into(), csv.into_bytes()));
                    p.takeoff.message = format!("Carbon: {:.1} kgCO2e.", res.get("total").and_then(|v| v.as_f64()).unwrap_or(0.0));
                }
                "table" => {
                    let state = p.takeoff.tk.state.clone();
                    let rows = cc_takeoff::carbon::table_of(state.get("carbon"));
                    let csv = cc_takeoff::carbon_factors::table_csv(&rows);
                    p.outbox.push(("carbon-factors.csv".into(), csv.into_bytes()));
                }
                "price-csv" => {
                    let state = p.takeoff.tk.state.clone();
                    let est = cc_takeoff::model::base_estimate(&state).to_json();
                    let items = cc_takeoff::jv::arr(state.get("items")).cloned().unwrap_or_default();
                    let pr = cc_takeoff::carbon::price_rows(&est, &items);
                    let rows = pr.get("rows").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let csv = cc_takeoff::carbon::price_table_csv(&rows);
                    p.outbox.push(("price-table.csv".into(), csv.into_bytes()));
                }
                other => return Err(format!("takeoff.carbon: unknown action {other} (set:<JSON>, clear, csv, price-csv)")),
            }
            Ok(())
        }
        "takeoff.learn" => {
            let (k, rest) = name.as_str().split_once(':').unwrap_or((name.as_str(), ""));
            match k {
                "list" => {
                    let learn = p.takeoff.tk.state.get("learn").cloned().unwrap_or_else(cc_takeoff::learn::empty_learn);
                    p.takeoff.message = format!("Learned: {} items.", cc_takeoff::learn::learned_count(&learn));
                }
                "set" => {
                    let set = cc_takeoff::jv::arr(p.takeoff.tk.state.get("learn").and_then(|l| l.get("sets")))
                        .and_then(|a| a.iter().find(|s| s.get("id").and_then(|v| v.as_str()) == Some(rest)).cloned())
                        .ok_or_else(|| "takeoff.learn: no such set".to_string())?;
                    let r = cc_takeoff::learn_apply::apply_set(&mut p.takeoff.tk, &set, None)?;
                    let n = r.get("ids").and_then(|v| v.as_array()).map_or(0, Vec::len);
                    p.takeoff.message = format!("Set: {n} items added.");
                }
                "asm" => {
                    let a = cc_takeoff::jv::arr(p.takeoff.tk.state.get("learn").and_then(|l| l.get("asm")))
                        .and_then(|l| l.iter().find(|a| cc_takeoff::learn::asm_id(a) == rest).cloned())
                        .ok_or_else(|| "takeoff.learn: no such assembly".to_string())?;
                    let id = cc_takeoff::learn_apply::apply_assembly(&mut p.takeoff.tk, &a)?;
                    p.takeoff.message = if id.is_some() { "Assembly added.".into() } else { "Assembly already present.".into() };
                }
                "forget" => {
                    let (kind, id) = rest.split_once(':').ok_or_else(|| "takeoff.learn: forget:<kind>:<id>".to_string())?;
                    let changed = cc_takeoff::learn_apply::change_learn(&mut p.takeoff.tk, "Learn: forget", |l| {
                        cc_takeoff::learn::forget(l, kind, id)
                    })?;
                    p.takeoff.message = format!("Learned item forgotten: {changed}.");
                }
                "repeat" => {
                    let (id, keys) = rest.split_once(':').ok_or_else(|| "takeoff.learn: repeat:<id>:<key,key,...>".to_string())?;
                    let rep = cc_takeoff::jv::arr(p.takeoff.tk.state.get("learn").and_then(|l| l.get("repeats")))
                        .and_then(|l| l.iter().find(|r| r.get("id").and_then(|v| v.as_str()) == Some(id)).cloned())
                        .ok_or_else(|| "takeoff.learn: no such repeat".to_string())?;
                    let clip = cc_takeoff::learn_apply::pattern_clip(&rep);
                    let keys: Vec<String> = keys.split(',').filter(|k| !k.is_empty()).map(str::to_string).collect();
                    if keys.is_empty() {
                        return Err("takeoff.learn: repeat needs sheet keys".into());
                    }
                    let at = cc_takeoff::bids_ui::to_iso(cc_clock::now_ms());
                    let mut seed = 0.317_f64;
                    let mut rnd = move || {
                        seed = (seed * 9301.0 + 49297.0) % 233280.0;
                        seed / 233280.0
                    };
                    let o = cc_takeoff::learn_apply::RepeatOpts { learn: Some(serde_json::json!({"id": id})), ..Default::default() };
                    let r = cc_takeoff::learn_apply::repeat_on_sheets(&mut p.takeoff.tk, &clip, &keys, &o, &at, &mut rnd)?;
                    let n = r.as_ref().and_then(|r| r.get("marks")).and_then(|v| v.as_u64()).unwrap_or(0);
                    p.takeoff.message = format!("Repeated on {n} marks.");
                }
                "clear" => {
                    let gone = cc_takeoff::learn_apply::change_learn(&mut p.takeoff.tk, "Learn: clear", |l| {
                        cc_takeoff::learn::forget_all(l);
                        true
                    })?;
                    p.takeoff.message = format!("Learned cleared: {gone}.");
                }
                _ => return Err("takeoff.learn: list | set:<id> | asm:<id> | forget:<kind>:<id> | clear".into()),
            }
            Ok(())
        }
        "takeoff.temp" => {
            let t = match name.as_str() {
                "degc" | "degf" | "follow" => name.as_str(),
                _ => return Err("takeoff.temp: name = degc | degf | follow".into()),
            };
            p.takeoff.temp_mode = t.to_string();
            Ok(())
        }
        "takeoff.review" => {
            let (k, rest) = name.as_str().split_once(':').unwrap_or((name.as_str(), ""));
            match k {
                "seen" => {
                    p.takeoff.tk.mark_seen(rest);
                }
                "counts" => {
                    let rc = cc_takeoff::estimate_signoff::review_counts(&p.takeoff.tk.state);
                    p.takeoff.message = format!(
                        "Reviewed {} of {} marks; {} no-rate lines; {}/{} pages empty.",
                        rc.get("seen").and_then(|v| v.as_f64()).unwrap_or(0.0),
                        rc.get("marks").and_then(|v| v.as_f64()).unwrap_or(0.0),
                        rc.get("noRate").and_then(|v| v.as_f64()).unwrap_or(0.0),
                        rc.get("emptyPages").and_then(|v| v.as_f64()).unwrap_or(0.0),
                        rc.get("pages").and_then(|v| v.as_f64()).unwrap_or(0.0)
                    );
                }
                other => return Err(format!("takeoff.review: unknown action {other} (seen:<mark id>, counts)")),
            }
            Ok(())
        }
        "takeoff.signoff" => p.signoff_act(&name),
        "takeoff.units" => p.takeoff.takeoff_units_act(&name),
        "takeoff.arc" => {
            if let Some(id) = name.strip_prefix("method:") {
                if !tk.arc_set_method(id) {
                    return Err(format!("takeoff.arc: unknown method {id} (one of {})", crate::markuparc::tkarc::METHOD_ORDER.join(", ")));
                }
                return Ok(());
            }
            let on = match name.as_str() {
                "on" => true,
                "off" => false,
                _ => !tk.arc,
            };
            tk.toggle_arc(on);
            Ok(())
        }
        "takeoff.drag" => {
            let (a, b) = name.split_once(':').ok_or("takeoff.drag: name = x1,y1:x2,y2 (PDF user space)")?;
            let (a, b) = (pt(a, id)?, pt(b, id)?);
            let key = tk.cur_sheet.clone();
            tk.press_drag(&key, a, b);
            Ok(())
        }
        "takeoff.note" => tk.note_edit(&name),
        "takeoff.pointer" | "takeoff.hover" | "takeoff.pdrag" => {
            // the pointer through pointFor (Snap, 45°): a click, where it rests, or a press, a move and the release
            let shift = name.ends_with(",shift");
            let spec = name.trim_end_matches(",shift");
            let key = p.takeoff.cur_sheet.clone();
            match id {
                "takeoff.pointer" => {
                    let q = p.tk_point_for(pt(spec, id)?, shift);
                    p.takeoff.click_mod(&key, q, shift);
                }
                "takeoff.hover" => {
                    let q = p.tk_point_for(pt(spec, id)?, shift);
                    p.takeoff.cursor = Some(q);
                }
                _ => {
                    let (a, b) = spec.split_once(':').ok_or("takeoff.pdrag: name = x1,y1:x2,y2[,shift]")?;
                    let (a, b) = (pt(a, id)?, pt(b, id)?);
                    let tk = &mut p.takeoff;
                    tk.drag = if tk.tool == "select" && tk.paste.is_none() { tk.handle_at(&key, a) } else { None };
                    if p.takeoff.drag.is_some() {
                        let q = p.tk_point_for(b, shift);
                        p.takeoff.cursor = Some(q);
                        p.takeoff.drag_to(q);
                        p.takeoff.commit_drag();
                    }
                }
            }
            Ok(())
        }
        "takeoff.snap" => {
            p.tk_toggle_snap(name != "off");
            Ok(())
        }
        "takeoff.snap45" => {
            p.takeoff.snap.s45 = name != "off";
            Ok(())
        }
        "takeoff.type" => p.tk_type(&name),
        "takeoff.group" => tk.group_edit(&name),
        "takeoff.compare" => p.takeoff_compare(&name),
        "takeoff.view3d" => p.takeoff_3d(&name),
        "takeoff.flag" => p.takeoff_flag(&name),
        "takeoff.edit" => {
            let key = tk.cur_sheet.clone();
            tk.edit(&key, &name)
        }
        "takeoff.deduct" => {
            let on = match name.as_str() {
                "on" => true,
                "off" => false,
                _ => !tk.deduct,
            };
            tk.toggle_deduct(on);
            Ok(())
        }
        "takeoff.click" => {
            // name = "x,y" with ",shift" for Shift held
            let shift = name.ends_with(",shift");
            let q = pt(name.trim_end_matches(",shift"), id)?;
            let key = tk.cur_sheet.clone();
            tk.click_mod(&key, q, shift);
            Ok(())
        }
        "takeoff.mark" => {
            if let Some(m) = name.strip_prefix("select:") {
                tk.select((!m.is_empty()).then(|| m.to_string()));
                return Ok(());
            }
            let (f, v) = name.split_once('=').unwrap_or((name.as_str(), ""));
            tk.mark_field(f, v)
        }
        "takeoff.area" => tk.area_edit(&name),
        "takeoff.undo" | "takeoff.redo" => {
            tk.history(id == "takeoff.redo");
            Ok(())
        }
        "markup.compare" => match name.as_str() {
            // name = the old sheet's key ("f1:0"), cloud (Cloud the changes) or stop, and the line-up
            "cloud" => p.compare_cloud(),
            "stop" => {
                p.compare_stop();
                Ok(())
            }
            "align" => {
                p.compare_align();
                Ok(())
            }
            "reset" => p.compare_reset(),
            "set-cloud" => p.cloud_set(),
            n if n.starts_with("mode:") => p.compare_mode(n.trim_start_matches("mode:")),
            n if n.starts_with("step:") => {
                p.cmp.step = n
                    .trim_start_matches("step:")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite() && *x > 0.0)
                    .ok_or("markup.compare: step:N (pt)")?;
                Ok(())
            }
            n if n.starts_with("balance:") => {
                let b = n
                    .trim_start_matches("balance:")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .ok_or("markup.compare: balance:0–100")?;
                p.cmp.balance = (b / 100.0).clamp(0.0, 1.0);
                Ok(())
            }
            n if n.starts_with("nudge:") => {
                let q = pt(n.trim_start_matches("nudge:"), id)?;
                p.compare_nudge(q[0], q[1])
            }
            n if n.starts_with("set:") => {
                let (o, nw) = n.trim_start_matches("set:").split_once('>').ok_or("markup.compare: set:OLD>NEW (file ids)")?;
                p.compare_sets(o, nw)
            }
            old => p.compare_start(old),
        },
        "pdf.file" => {
            // open the project's file `name` ("f2", …), its first sheet
            if p.cur.id != name && !p.others.iter().any(|f| f.id == name) {
                return Err(format!("pdf.file: no file {name}"));
            }
            p.go_file(&name, 0);
            Ok(())
        }
        "pdf.zoom" => {
            let z = params.factor.filter(|z| z.is_finite() && *z > 0.0).ok_or("pdf.zoom: factor = screen pixels per PDF point")?;
            p.set_zoom(z);
            Ok(())
        }
        "markup.clock" => {
            let ms = params.factor.filter(|z| z.is_finite() && *z >= 0.0).ok_or("markup.clock: factor = ms since 1970")?;
            p.clock = Some(ms);
            Ok(())
        }
        "markup.down" | "markup.up" | "markup.move" | "markup.dbl"
            if p.dlg.is_some() && matches!(p.dlg, Some(crate::markupedit::Dialog::SpaceName { .. })) =>
        {
            Err(format!("{id}: name the space first (markup.space=name:NAME)"))
        }
        "markup.down" | "markup.up" | "markup.move" | "markup.dbl" => {
            // name = "x,y" (PDF user space) with ",shift" for Shift held
            let parts: Vec<&str> = name.split(',').collect();
            let q = pt(&parts.iter().take(2).copied().collect::<Vec<_>>().join(","), id)?;
            let shift = parts.contains(&"shift");
            let s = p.screen_of(q);
            if p.tools.tool == "areacopy" && p.mode != "takeoff" {
                match id {
                    "markup.down" | "markup.dbl" => p.area_down(s),
                    "markup.up" => p.area_up(s),
                    _ => {
                        p.area_move(s);
                    }
                }
                return Ok(());
            }
            match id {
                "markup.down" => p.gesture_down(q, s, shift, false),
                "markup.dbl" => p.gesture_down(q, s, shift, true),
                "markup.up" => p.gesture_up(q, s, shift),
                _ => p.tools.mv(&p.store, q, s, shift),
            }
            Ok(())
        }
        "markup.enter" => {
            if p.tools.tool == "areacopy" && p.mode != "takeoff" {
                if p.areacopy.area.is_some() {
                    p.area_copy(false);
                }
                return Ok(());
            }
            p.tick();
            let key = p.sheet_key();
            p.tools.enter(&mut p.store, &key);
            p.take_space();
            Ok(())
        }
        "markup.esc" => {
            if p.tools.tool == "areacopy" && p.mode != "takeoff" {
                let _ = p.area_key_escape();
            }
            p.tools.cancel();
            p.tools.cancel_edit();
            p.field_cancel_place();
            Ok(())
        }
        "markup.type" => {
            if p.tools.editing.is_none() {
                return Err("markup.type: no text is being edited".into());
            }
            p.tools.edit_input(&name);
            Ok(())
        }
        "markup.commit" => {
            p.tick();
            let key = p.sheet_key();
            p.tools.commit_edit(&mut p.store, &key);
            Ok(())
        }
        "markup.style" => {
            let (k, v) = name.split_once('=').ok_or("markup.style: name = key=value")?;
            p.tick();
            p.tools.style_edit(&mut p.store, k, v)
        }
        "markup.prop" => {
            let (k, v) = name.split_once('=').ok_or("markup.prop: name = field=value")?;
            match k.strip_prefix("field:") {
                Some(col) => p.field_edit(col, v),
                None => p.prop(k, v),
            }
        }
        "markup.find" | "markup.autolink" | "markup.bookmarks" | "markup.columns" => crate::markupfind::run(p, id, &name),
        "markup.batchlinks" => crate::markupbatch::run(p, &name),
        "markup.arc" => crate::markuparc::run(p, &name),
        "markup.area" => crate::markuparea::run(p, &name),
        "markup.issues" => crate::markupissues::run(p, &name),
        "markup.units" => p.units_act(&name),
        "markup.notes" => p.notes_act(&name),
        "markup.layers" => p.layers_act(&name),
        "markup.settings" => p.settings_act(&name),
        "markup.pagesizes" => p.pages_size_act(&name),
        "markup.forms" => p.forms_act(&name),
        "markup.split" => p.split_act(&name),
        "markup.penclean" => p.pen_clean_act(),
        "markup.record" => crate::markupfield::run(p, id, &name),
        "markup.sidecar" => match name.as_str() {
            "save" => {
                p.sidecar_save();
                Ok(())
            }
            other => Err(format!("markup.sidecar: unknown action {other} (save, open:PATH)")),
        },
        "markup.redline" => match name.strip_prefix("export") {
            Some("") => {
                p.redline_export(false);
                Ok(())
            }
            Some(rev) => {
                p.notestools.redline_rev = rev.strip_prefix(':').unwrap_or("").to_string();
                p.redline_export(false);
                Ok(())
            }
            None => Err("markup.redline: unknown action (export[:REV], answers:PATH)".to_string()),
        },
        "markup.changes" => {
            p.changes_run();
            Ok(())
        }
        "markup.decision" => p.decision_save(),
        "tasks_set" => p.tasks_set_command(&name),
        "tasks_check" => p.tasks_check_command(&name),
        "tasks_list" => p.tasks_list_command(&name),
        "markup.slip" | "markup.flatten" | "markup.clean" | "markup.print" | "markup.close" => p.slip_run(id, &name),
        "markup.cal" => {
            // the calibrate line's real distance (in the sheet's unit, else feet-and-inches), then Set scale
            let key = p.sheet_key();
            if let Some(u) = p.store.calibrations.get(&key).map(|c| c.unit.clone()) {
                p.tools.cal_unit = u;
            }
            p.tools.cal_text = name;
            if p.tools.apply_calibration(&mut p.store, &key) { Ok(()) } else { Err(p.tools.message.clone()) }
        }
        "markup.delete" => {
            p.tools.delete_selected(&mut p.store);
            Ok(())
        }
        "markup.redo" => {
            p.history(true);
            Ok(())
        }
        "markup.edit" => {
            match name.as_str() {
                "copy" => {
                    p.copy("copy");
                }
                "cut" => p.cut(),
                "paste" => p.paste("offset", None),
                "paste-in-place" => p.paste("place", None),
                "duplicate" => p.duplicate(),
                "select-all" => p.select_all(),
                "select-none" => p.tools.sel.clear(),
                other => {
                    let at = other.strip_prefix("paste-at:").ok_or_else(|| format!("markup.edit: unknown action {other}"))?;
                    let q = pt(at, id)?;
                    p.paste("pointer", Some(q));
                }
            }
            Ok(())
        }
        "markup.reply" => p.reply(&name),
        "markup.tab" => {
            // the right panel's tab
            p.tab = match name.as_str() {
                "props" => "props",
                "list" => "list",
                "chest" => "chest",
                "punch" => "punch",
                "compare" => "compare",
                "field" => "field",
                "tasks" => "tasks",
                "notes" => "notes",
                _ => return Err(format!("markup.tab: unknown tab {name} (props, list, punch, chest, compare, field, tasks, notes)")),
            };
            Ok(())
        }
        "markup.cutout" => match name.as_str() {
            "start" => p.start_cutout(),
            "remove" => p.remove_cutouts(),
            _ => Err(format!("markup.cutout: unknown action {name} (start, remove)")),
        },
        "markup.space" => {
            p.take_space();
            match name.as_str() {
                "start" => {
                    p.start_space();
                    Ok(())
                }
                "cancel" => {
                    p.dlg = None;
                    Ok(())
                }
                n => {
                    let v =
                        n.strip_prefix("name:").ok_or_else(|| format!("markup.space: unknown action {n} (start, name:NAME, cancel)"))?;
                    let Some(crate::markupedit::Dialog::SpaceName { pts, .. }) = p.dlg.clone() else {
                        return Err("markup.space: no space outline is waiting for its name".into());
                    };
                    p.add_space(pts, v)?;
                    p.dlg = None;
                    Ok(())
                }
            }
        }
        "markup.legend" => {
            let at = if name.is_empty() { None } else { Some(pt(&name, id)?) };
            p.add_legend(at);
            Ok(())
        }
        "markup.link" => match name.as_str() {
            "follow" => {
                let sel = p.tools.selected().map(str::to_string).ok_or("markup.link: select one markup")?;
                p.follow_link(&sel)
            }
            "back" => {
                p.go_back();
                Ok(())
            }
            _ => Err(format!("markup.link: unknown action {name} (follow, back)")),
        },
        "markup.punch" => match name.as_str() {
            "add" => {
                let sel = p.tools.sel.clone();
                p.add_to_punch(&sel);
                Ok(())
            }
            "export" => {
                p.export_punch();
                Ok(())
            }
            other => {
                let sel = p.tools.selected().map(str::to_string).ok_or("markup.punch: select one markup")?;
                let (f, v) = other.split_once('=').unwrap_or((other, ""));
                p.punch_edit(&sel, f, v)
            }
        },
        "markup.chest" => {
            let (k, arg) = name.split_once(':').unwrap_or((name.as_str(), ""));
            let idx = || arg.parse::<usize>().map_err(|_| format!("markup.chest: {k}:I takes a tool number"));
            match k {
                "save" => p.save_to_chest(arg),
                "use" => p.use_tool(idx()?),
                "remove" => p.remove_tool(idx()?),
                "export" => {
                    p.export_chest();
                    Ok(())
                }
                _ => Err(format!("markup.chest: unknown action {k} (save, use, remove, import, export)")),
            }
        }
        "markup.rename" => {
            let (n, t) = name.split_once('|').unwrap_or((name.as_str(), ""));
            p.rename_sheet(n, t);
            Ok(())
        }
        "markup.pages" => {
            let (k, arg) = name.split_once(':').unwrap_or((name.as_str(), ""));
            p.pages_op(k, arg, None)
        }
        "markup.filter" => {
            let (k, v) = name.split_once('=').ok_or("markup.filter: name = key=value")?;
            p.set_filter(k, v)
        }
        "markup.jump" => {
            let target = match name.parse::<usize>() {
                Ok(i) => p.list_rows().get(i).map(|m| m.id.clone()).ok_or_else(|| format!("markup.jump: the list has no row {i}"))?,
                Err(_) => name.clone(),
            };
            p.jump_to(&target)
        }
        "markup.export" => {
            if name == "bcf" {
                p.export_bcf();
                return Ok(());
            }
            if let Some(f) = p.export_list(&name)? {
                p.outbox.push(f);
            }
            Ok(())
        }
        _ => Err(format!("unknown command {id}")),
    }
}

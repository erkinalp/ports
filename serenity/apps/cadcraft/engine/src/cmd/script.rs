//! SCRIPT (script-cmd.js, CadCraft 0.15.0): a command script (.scr) is what is typed at the command line, saved. Each
//! line, and each space in a line, ends an answer (agents.js `runInput` / `nextTyped`), an empty line is Enter, the
//! whole script is one undo step named "SCRIPT <file>", and a command still waiting at the end is ended with Esc.
//!
//! SCRIPT only asks for the file. The script runs when SCRIPT itself has ended ([`Engine::run_pending_script`]), so its
//! commands meet an idle command line. A window runs a dropped .scr through [`Engine::run_script_text`].
//!
//! As in the reference, a line that starts with `;` is not skipped: only the count the person is told leaves it out.

use std::collections::{HashMap, HashSet};

use cc_cad::Doc;
use cc_cad::entity::Entity;

use crate::engine::{Ctx, Engine, Opts, Pick, PickedFile, R, Reply};
use crate::prompt::Kind;

/// `SCRIPT_MAX`: characters (UTF-16 units, as the reference counts them).
pub const SCRIPT_MAX: usize = 1_000_000;
/// The file types SCRIPT asks the window's picker for.
pub const SCRIPT_ACCEPT: &str = ".scr,.txt";
/// Times a LISP routine that pauses is let run on before the script gives up on it (the reference waits 120 seconds).
const MAX_PUMPS: u32 = 1_000_000;

/// The engine's script state.
#[derive(Debug, Default)]
pub struct ScriptState {
    /// the file SCRIPT picked, to run when it has ended
    pending: Option<(String, String)>,
    running: bool,
    /// the first "Error: …" line printed while a script ran
    error: Option<String>,
}

impl ScriptState {
    /// A line printed while a script runs: an error line is remembered for the closing message.
    pub(crate) fn note(&mut self, line: &str) {
        if self.running
            && self.error.is_none()
            && let Some(e) = line.strip_prefix("Error: ")
        {
            self.error = Some(e.to_string());
        }
    }
}

/// `scriptLines(text)`: one per line; the newline that ends the file is not a line.
pub fn script_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    if lines.len() > 1 && lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

/// `scriptStats(text)` → (lines, commands).
pub fn script_stats(text: &str) -> (usize, usize) {
    let lines = script_lines(text);
    let commands = lines.iter().filter(|l| !cc_cad::js::trim(l).is_empty() && !cc_cad::js::trim(l).starts_with(';')).count();
    (lines.len(), commands)
}

/// `nextTyped(rest, expecting)`: the next answer and what is left of the line.
fn next_typed(rest: &str, text_asked: bool) -> (&str, Option<&str>) {
    if text_asked || rest.starts_with(['(', '!']) {
        return (rest, None);
    }
    match rest.split_once(' ') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    }
}

fn snapshot(doc: &Doc) -> Vec<(u64, Entity)> {
    doc.model().chain(doc.layouts.iter().flat_map(|l| doc.space_entities(l.space))).filter_map(|e| e.id.map(|id| (id, e.clone()))).collect()
}

impl Engine {
    pub(crate) fn run_pending_script(&mut self) {
        let pending = self.sh.st.borrow_mut().script.pending.take();
        if let Some((name, text)) = pending {
            self.run_script_text(&name, &text);
        }
    }

    /// A script file as the window read it (a dropped or picked .scr): an empty or over-long one is said, not run.
    pub fn run_script_file(&mut self, name: &str, bytes: &[u8]) -> bool {
        match decode_script(bytes) {
            Ok(text) => self.run_script_text(name, &text),
            Err(key) => {
                self.print(&self.tv(key, &[("name", name.to_string())]));
                false
            }
        }
    }

    /// cadcraft.js `host.runScriptText`: run a script's text as typed, as ONE undo step "SCRIPT <name>". → false when
    /// it did not run (another is running, or it is over [`SCRIPT_MAX`]) or it stopped on an error.
    pub fn run_script_text(&mut self, name: &str, text: &str) -> bool {
        if self.sh.st.borrow().script.running {
            self.print(&self.t("script.busy"));
            return false;
        }
        if text.encode_utf16().nth(SCRIPT_MAX).is_some() {
            self.print(&self.tv("script.big", &[("name", name.to_string())]));
            return false;
        }
        if self.busy() {
            self.escape();
        }
        {
            let mut st = self.sh.st.borrow_mut();
            st.script.running = true;
            st.script.error = None;
        }
        self.print(&self.tv("script.running", &[("name", name.to_string()), ("n", script_stats(text).0.to_string())]));
        let before = snapshot(&self.sh.doc.borrow());
        let mark = self.sh.doc.borrow_mut().hold();
        // U and UNDO in the script take back its own steps only
        self.sh.doc.borrow_mut().keep_from(Some(mark));
        let stuck = !self.type_script(text);
        // an expression the script left open is dropped
        if self.lisp_typing("") {
            self.lisp_cancel();
        }
        if self.busy() {
            self.escape();
            if self.busy() {
                self.escape();
            }
        }
        {
            let mut d = self.sh.doc.borrow_mut();
            d.keep_from(None);
            d.squash(mark, &format!("SCRIPT {name}"));
            d.release();
        }
        let after = snapshot(&self.sh.doc.borrow());
        let was: HashMap<u64, &Entity> = before.iter().map(|(k, v)| (*k, v)).collect();
        let now: HashSet<u64> = after.iter().map(|(k, _)| *k).collect();
        let added = after.iter().filter(|(id, _)| !was.contains_key(id)).count();
        let changed = after.iter().filter(|(id, e)| was.get(id).is_some_and(|b| *b != e)).count();
        let removed = before.iter().filter(|(id, _)| !now.contains(id)).count();
        let error = {
            let mut st = self.sh.st.borrow_mut();
            st.script.running = false;
            let printed = st.script.error.take();
            if stuck { Some("The command did not finish within 120 s.".to_string()) } else { printed }
        };
        let ok = error.is_none();
        match error {
            Some(error) => self.print(&self.tv("script.failed", &[("name", name.to_string()), ("error", error)])),
            None => self.print(&self.tv(
                "script.done",
                &[
                    ("name", name.to_string()),
                    ("added", added.to_string()),
                    ("changed", changed.to_string()),
                    ("removed", removed.to_string()),
                ],
            )),
        }
        ok
    }

    /// Every answer of the script, in order. → false when a command never came back to a question.
    fn type_script(&mut self, text: &str) -> bool {
        let mut pumps: u32 = 0;
        for line in script_lines(text) {
            let mut rest = Some(line);
            // where the next character that is no space stands, looked for again only once it is passed
            let mut solid = 0;
            while let Some(r) = rest {
                let at = line.len().saturating_sub(r.len());
                if at == 0 || at > solid {
                    solid = at.saturating_add(r.len().saturating_sub(cc_cad::js::trim_start(r).len()));
                }
                // a LISP expression typed over several lines takes each one whole
                let lisp_next = self.lisp_typing(line.get(solid..).unwrap_or(""));
                let (piece, more) = next_typed(r, self.expects() == Some(Kind::Text) || lisp_next);
                // "(…" and "!symbol" are LISP, as at the window's command line
                let lisp = (self.lisp_typing(piece) || cc_cad::js::trim_start(piece).starts_with('!')) && self.lisp_line(piece);
                if !lisp {
                    self.text(piece);
                }
                // a LISP routine that pauses is let run on until it asks or ends
                while self.busy() && self.expects().is_none() {
                    pumps = pumps.saturating_add(1);
                    if pumps > MAX_PUMPS || !self.sh.st.borrow().wants_poll {
                        self.stop_lisp();
                        return false;
                    }
                    self.pump();
                }
                rest = more;
            }
        }
        true
    }
}

/// A script file's text, or the key of why it does not run.
fn decode_script(bytes: &[u8]) -> Result<String, &'static str> {
    // no text of a million UTF-16 units is over three million bytes: a bigger file is not decoded at all
    if bytes.len() > SCRIPT_MAX.saturating_mul(3).saturating_add(3) {
        return Err("script.big");
    }
    let text = cc_lisp::reader::decode_source(bytes);
    if cc_cad::js::trim(&text).is_empty() {
        Err("script.empty")
    } else if text.encode_utf16().nth(SCRIPT_MAX).is_some() {
        Err("script.big")
    } else {
        Ok(text)
    }
}

/// `SCRIPT`.
pub async fn script(c: Ctx) -> R {
    if c.st().script.running {
        c.print(&c.t("script.busy"));
        return Ok(());
    }
    let picked = c.sh().host.borrow_mut().pick_text_file("SCRIPT", SCRIPT_ACCEPT);
    let file: Option<PickedFile> = match picked {
        Pick::Unsupported => {
            c.print(&c.t("script.none"));
            return Ok(());
        }
        Pick::Now(f) => f,
        Pick::Later => match c.ask(Kind::File, "SCRIPT".into(), Opts::default()).await? {
            Reply::Files(f) => f.into_iter().next(),
            _ => None,
        },
    };
    let Some(f) = file else { return Ok(()) };
    let name = f.name;
    match decode_script(&f.bytes) {
        Ok(text) => c.st().script.pending = Some((name, text)),
        Err(key) => c.print(&c.tv(key, &[("name", name)])),
    }
    Ok(())
}

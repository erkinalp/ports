//! MOCORO (0.15.0 `mocoro-cmd.js`): move, copy, rotate and scale the same objects in one command, picked once.
//!
//! Select objects (or take the selection), give a base point, then: Move, Copy, Rotate, Scale, Base, Undo, eXit.
//! Move, Rotate and Scale act on the picked objects, which stay picked; Copy leaves copies and keeps the originals
//! picked. Every change is the one MOVE, COPY, ROTATE and SCALE make ([`crate::cmd::modify`]). Enter, Escape or eXit
//! ends; the whole run is one undo step, and Undo inside takes back the last step.

use std::rc::Rc;

use cc_cad_geom::geom::M;
use cc_cad_geom::geom::{angle_of, dist, m_about, m_rotate, m_scale, m_translate};
use cc_geom::P2;

use crate::cmd::modify::{apply, sources, tx_all, undo_last};
use crate::engine::{Ctx, Opts, R, Reply};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Choose,
    Move,
    Copy,
    Rotate,
    Scale,
    Base,
}

/// One step Undo can take back: whether it changed the drawing, and the base point before it.
struct Step {
    changed: bool,
    base: P2,
}

/// The run's state.
struct Run {
    base: P2,
    steps: Vec<Step>,
}

impl Run {
    /// Move or copy through `m`; a refused change (a constraint) leaves nothing to take back and the base stays.
    fn change(&mut self, c: &Ctx, src: &[u64], m: &M, copy: bool, new_base: Option<P2>) -> R {
        let version = c.doc().version;
        let before = self.base;
        apply(c, src, m, copy)?;
        if c.doc().version == version {
            return Ok(());
        }
        if let Some(b) = new_base {
            self.base = b;
        }
        self.steps.push(Step { changed: true, base: before });
        Ok(())
    }

    fn undo(&mut self, c: &Ctx) {
        let Some(s) = self.steps.pop() else {
            c.print(&c.t("cmd.extend.nothing_undo_command"));
            return;
        };
        if s.changed {
            undo_last(c);
        }
        self.base = s.base;
    }
}

/// `MOCORO`.
pub async fn mocoro(c: Ctx) -> R {
    let ids = c.select(None, false).await?;
    if ids.is_empty() {
        return Ok(());
    }
    let Some(base) = c.point(c.t("cmd.stretch.base"), Opts::default()).await?.point() else { return Ok(()) };
    let mut run = Run { base, steps: Vec::new() };
    let out = body(&c, &ids.0, &mut run).await;
    // one undo step for the run, also when the undo list is full (the engine's own folding counts from a depth)
    {
        let mut d = c.sh().doc.borrow_mut();
        let n = run.steps.iter().filter(|s| s.changed).count();
        let mark = d.undo_stack.len().saturating_sub(n);
        d.squash(mark, "MOCORO");
    }
    out
}

async fn body(c: &Ctx, ids: &[u64], run: &mut Run) -> R {
    let mut mode = Mode::Choose;
    loop {
        let src = Rc::new(sources(c, ids));
        if src.is_empty() {
            return Ok(());
        }
        c.preview(None);
        c.set_selection(&src);
        let options: Vec<_> = [("M", "Move"), ("C", "Copy"), ("R", "Rotate"), ("S", "Scale"), ("B", "Base"), ("U", "Undo"), ("X", "eXit")]
            .iter()
            .map(|(k, l)| c.opt(k, l))
            .collect();
        let from = run.base;
        let opts = Opts { base: Some(from), none: true, options: options.clone(), ..Opts::default() };
        let s = Rc::clone(&src);
        let r = match mode {
            Mode::Move | Mode::Copy => {
                c.preview(Some(Rc::new(move |sh, cur| tx_all(sh, &s, &m_translate(cur.x - from.x, cur.y - from.y)))));
                c.point(c.t(if mode == Mode::Move { "mocoro.move" } else { "mocoro.copy" }), opts).await?
            }
            Mode::Rotate => {
                c.preview(Some(Rc::new(move |sh, cur| tx_all(sh, &s, &m_about(from, &m_rotate(angle_of(from, cur)))))));
                c.angle(c.t("cmd.mtext.rot"), opts).await?
            }
            Mode::Scale => {
                c.preview(Some(Rc::new(move |sh, cur| {
                    let k = dist(from, cur).max(1e-9);
                    tx_all(sh, &s, &m_about(from, &m_scale(k, k)))
                })));
                c.distance(c.t("cmd.scale.specify_scale_factor"), opts).await?
            }
            Mode::Base => c.point(c.t("mocoro.base"), opts).await?,
            Mode::Choose => c.keyword(c.t("mocoro.choose"), Opts { options, ..Opts::default() }).await?,
        };
        c.preview(None);
        match r {
            Reply::Opt(k) => match k.as_str() {
                "M" => mode = Mode::Move,
                "C" => mode = Mode::Copy,
                "R" => mode = Mode::Rotate,
                "S" => mode = Mode::Scale,
                "B" => mode = Mode::Base,
                // the mode stays: Copy goes on copying
                "U" => run.undo(c),
                _ => return Ok(()),
            },
            Reply::Point(p, _) => match mode {
                Mode::Move => {
                    run.change(c, &src, &m_translate(p.x - from.x, p.y - from.y), false, Some(p))?;
                    mode = Mode::Choose;
                }
                Mode::Copy => run.change(c, &src, &m_translate(p.x - from.x, p.y - from.y), true, None)?,
                Mode::Base => {
                    run.steps.push(Step { changed: false, base: from });
                    run.base = p;
                    mode = Mode::Choose;
                }
                _ => return Ok(()),
            },
            Reply::Num(n) => match mode {
                Mode::Rotate => {
                    c.st().last_rotation = Some(n);
                    run.change(c, &src, &m_about(from, &m_rotate(n)), false, None)?;
                    mode = Mode::Choose;
                }
                Mode::Scale => {
                    if !(n > 0.0) {
                        c.print(&c.t("cmd.invalid.distance"));
                        continue;
                    }
                    run.change(c, &src, &m_about(from, &m_scale(n, n)), false, None)?;
                    mode = Mode::Choose;
                }
                _ => return Ok(()),
            },
            // Enter
            _ => return Ok(()),
        }
    }
}

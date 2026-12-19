//! `pick-ui.js`'s Path tool state (0.8 SU.880, `pickpath.js`): the picked paths on the sheet, the candidates under
//! the pointer, the highlighted candidate and the gap tolerance. The overlay drawing and the status words are the UI's;
//! the paths, their alternatives and the joins at a new tolerance are [`crate::pickpath`]'s.

use crate::geom::P;
use crate::pickpath::{self, Path};
use crate::snap::SnapIndex;

/// How many candidates a pick or hover offers (JS `candidatesAt(..., 6)` / `loopsAround(..., 6)`).
pub const PICK_HITS: usize = 6;

/// One staged pick of the Path tool: a line path or a closed loop, with the other loops around the point as
/// alternatives (Tab cycles them).
#[derive(Debug, Clone)]
pub struct Staged {
    pub kind: &'static str,
    pub path: Path,
    pub alts: Vec<Path>,
    pub ai: usize,
}

/// `pickClick`'s outcome for the status line: a pick added (Shift), a pick that replaced the staged ones, nothing found
/// (with picks staged: `sx.su880.none`), or nothing found on blank paper with no picks (`sx.su880.noloop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickOutcome {
    Added,
    Replaced,
    None,
    NoLoop,
}

/// The Path tool's state on the sheet: the staged picks, the hover candidates, the highlighted one (`hi`), the sheet
/// they were picked on (another sheet clears the staged picks) and the gap tolerance.
#[derive(Debug, Clone, Default)]
pub struct PathTool {
    pub sheet: String,
    pub staged: Vec<Staged>,
    pub hover: Vec<Path>,
    pub hi: usize,
    pub gap: f64,
}

impl PathTool {
    pub fn new() -> Self {
        PathTool { sheet: String::new(), staged: Vec::new(), hover: Vec::new(), hi: 0, gap: pickpath::GAP_DEFAULT }
    }

    /// `pickClick(p, shift)`: the path at the point — a line path, or a closed loop around it (the smallest first, the
    /// others as alternatives); Shift adds the pick unless a staged pick already uses that seed, else it replaces the
    /// staged picks. A different sheet clears the staged picks first.
    pub fn click(&mut self, idx: &SnapIndex, sheet: &str, p: P, tol: f64, shift: bool) -> PickOutcome {
        if self.sheet != sheet {
            self.sheet = sheet.to_string();
            self.staged.clear();
        }
        let cands = pickpath::candidates_at(idx, p, tol, self.gap, PICK_HITS);
        let entry = if cands.is_empty() {
            let loops = pickpath::loops_around(idx, p, self.gap, PICK_HITS);
            if loops.is_empty() {
                return if self.staged.is_empty() { PickOutcome::NoLoop } else { PickOutcome::None };
            }
            Staged { kind: "loop", path: loops[0].clone(), alts: loops, ai: 0 }
        } else {
            let i = self.hi.min(cands.len().saturating_sub(1));
            let path = cands.get(i).cloned().unwrap_or_else(|| cands[0].clone());
            Staged { kind: "line", path, alts: Vec::new(), ai: 0 }
        };
        if shift {
            if !self.staged.iter().any(|e| e.path.segs.iter().any(|x| x.s == entry.path.seed)) {
                self.staged.push(entry);
            }
            PickOutcome::Added
        } else {
            self.staged = vec![entry];
            PickOutcome::Replaced
        }
    }

    /// `pickHover(p)`: the candidates under the pointer; a new first candidate puts the highlight back to the first.
    pub fn hover_at(&mut self, idx: &SnapIndex, p: P, tol: f64) {
        let cands = pickpath::candidates_at(idx, p, tol, self.gap, PICK_HITS);
        let same = cands.first().zip(self.hover.first()).is_some_and(|(a, b)| a.seed == b.seed);
        if !same {
            self.hi = 0;
        }
        self.hover = cands;
    }

    /// `pickTrim()` (Backspace / Ctrl+Z): the last segment comes off the last pick; a pick whose last segment goes
    /// leaves the staged list. False when nothing is staged.
    pub fn trim(&mut self, idx: &SnapIndex) -> bool {
        let Some(last) = self.staged.last_mut() else { return false };
        match pickpath::trim_last(&last.path, idx) {
            Some(np) => {
                last.path = np;
                last.kind = "line";
                last.alts.clear();
                last.ai = 0;
            }
            None => {
                self.staged.pop();
            }
        }
        true
    }

    /// `pickCycle()` (Tab): cycles the candidates under the pointer when there are several, else the alternatives of
    /// the last pick; returns the new (index, count) for the status line.
    pub fn cycle(&mut self) -> Option<(usize, usize)> {
        if self.hover.len() > 1 {
            self.hi = (self.hi + 1) % self.hover.len();
            return Some((self.hi, self.hover.len()));
        }
        let e = self.staged.last_mut()?;
        if e.alts.len() > 1 {
            e.ai = (e.ai + 1) % e.alts.len();
            e.path = e.alts[e.ai].clone();
            return Some((e.ai, e.alts.len()));
        }
        None
    }

    /// `pickGapStep(dir)` (`[` / `]`): the tolerance steps and every staged pick is joined again at the new tolerance
    /// from its seed — a loop stays a loop while it is still closed.
    pub fn step_gap(&mut self, idx: &SnapIndex, dir: f64) {
        self.gap = pickpath::step_gap(self.gap, dir);
        let gap = self.gap;
        self.staged = self
            .staged
            .iter()
            .map(|e| {
                let path = pickpath::chain_from(idx, e.path.seed, gap);
                if e.kind == "loop" && path.closed {
                    let alts = vec![path.clone()];
                    Staged { kind: "loop", path, alts, ai: 0 }
                } else {
                    Staged { kind: "line", path, alts: Vec::new(), ai: 0 }
                }
            })
            .collect();
    }

    /// `pickClearStaged()` (Esc, Cancel): the staged picks go; the selection is left alone.
    pub fn clear_staged(&mut self) {
        self.staged.clear();
    }
}

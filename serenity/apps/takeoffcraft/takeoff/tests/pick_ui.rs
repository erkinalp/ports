//! `pick-ui.js`'s Path tool state against the paths `pickpath.rs` builds: the staged picks, the hover candidates, the
//! alternative loops, Backspace per segment and the gap step re-joining the staged picks.

use cc_takeoff::geom::P;
use cc_takeoff::pick_ui::{PathTool, PickOutcome};
use cc_takeoff::pickpath::{GAP_DEFAULT, step_gap};
use cc_takeoff::snap::{Linework, SnapIndex};

fn mk(segs: &[[f64; 4]]) -> SnapIndex {
    let mut flat: Vec<f64> = Vec::new();
    for s in segs {
        flat.extend_from_slice(s);
    }
    let lw = Linework { segs: flat, curve: vec![], n: segs.len(), truncated: false };
    SnapIndex::new(&lw)
}

#[test]
fn the_path_tool_stages_picks_hovers_cycles_and_trims() {
    let rect =
        [[100.0, 0.0, 100.0, 50.0], [0.0, 0.0, 0.0, 50.0], [100.0, 0.0, 0.0, 0.0], [0.0, 50.0, 100.0, 50.0], [300.0, 300.0, 400.0, 300.0]];
    let ix = mk(&rect);
    let mut tool = PathTool::new();
    assert_eq!(tool.gap, GAP_DEFAULT);
    // a click near the rectangle's bottom edge picks the line path there
    let r = tool.click(&ix, "h:0", P::new(50.0, 0.5), 8.0, false);
    assert_eq!(r, PickOutcome::Replaced);
    assert_eq!(tool.staged.len(), 1);
    assert_eq!(tool.staged[0].kind, "line");
    assert!(tool.staged[0].path.segs.len() >= 1);
    // a click inside the rectangle with no line near: a closed loop (the rectangle)
    let r = tool.click(&ix, "h:0", P::new(50.0, 25.0), 2.0, false);
    assert_eq!(r, PickOutcome::Replaced);
    assert_eq!(tool.staged.len(), 1);
    assert_eq!(tool.staged[0].kind, "loop");
    assert!(tool.staged[0].path.closed);
    assert!(!tool.staged[0].alts.is_empty());
    // Shift adds another pick, but not twice with the same seed
    let r = tool.click(&ix, "h:0", P::new(350.0, 300.5), 8.0, true);
    assert_eq!(r, PickOutcome::Added);
    assert_eq!(tool.staged.len(), 2, "the stray line joins the loop");
    let r = tool.click(&ix, "h:0", P::new(350.0, 300.5), 8.0, true);
    assert_eq!(r, PickOutcome::Added);
    assert_eq!(tool.staged.len(), 2, "the same seed is not staged twice");
    // blank paper: no loop (or none left, with picks staged)
    assert_eq!(tool.click(&ix, "h:0", P::new(500.0, 500.0), 1.0, false), PickOutcome::None);
    // another sheet clears the staged picks
    let r = tool.click(&ix, "h:1", P::new(500.0, 500.0), 1.0, false);
    assert_eq!(r, PickOutcome::NoLoop);
    assert!(tool.staged.is_empty());
    // hover: near lines gives candidates; a new first candidate resets the highlight
    tool.hover_at(&ix, P::new(50.0, 0.5), 8.0);
    assert!(!tool.hover.is_empty());
    assert_eq!(tool.hi, 0);
    tool.hover_at(&ix, P::new(500.0, 500.0), 2.0);
    assert!(tool.hover.is_empty());
    // Tab cycles the alternatives of the last pick (a loop's loops), returning the new index and count
    let mut tool2 = PathTool::new();
    tool2.click(&ix, "h:0", P::new(50.0, 25.0), 2.0, false);
    let n_alts = tool2.staged[0].alts.len();
    if n_alts > 1 {
        let (i, n) = tool2.cycle().unwrap_or((0, 0));
        assert_eq!((i, n), (1 % n_alts, n_alts));
    }
    // trim: the other loop around a double rectangle has one segment taken off at a time
    let two = mk(&[[0.0, 0.0, 100.0, 0.0], [100.0, 0.0, 100.0, 50.0], [0.0, 50.0, 100.0, 50.0], [0.0, 0.0, 0.0, 50.0]]);
    let mut tool3 = PathTool::new();
    tool3.click(&two, "h:0", P::new(50.0, 0.5), 8.0, false);
    assert_eq!(tool3.staged[0].path.segs.len(), 4);
    assert!(tool3.trim(&two));
    assert_eq!(tool3.staged[0].path.segs.len(), 3, "one segment comes off");
    assert_eq!(tool3.staged[0].kind, "line");
    // the gap step changes the tolerance and joins the staged paths again from their seed at it
    let g0 = tool3.gap;
    tool3.step_gap(&two, 1.0);
    assert_eq!(tool3.gap, step_gap(g0, 1.0));
    assert_eq!(tool3.staged.len(), 1);
    assert!((tool3.staged[0].path.gap - tool3.gap).abs() < 1e-12, "re-joined at the new tolerance");
    // clearing the staged picks leaves the tool's sheet and gap
    tool3.clear_staged();
    assert!(tool3.staged.is_empty());
    assert_eq!(tool3.gap, step_gap(g0, 1.0));
}

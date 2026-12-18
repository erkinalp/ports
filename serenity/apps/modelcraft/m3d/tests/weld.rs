//! Ported from `modelcraft-v0.14.0/tests/tools/modelcraft-test/soften-weld.mjs` (Weld edges and Explode curve,
//! 0.14 MW.237).

use cc_m3d::Model;
use cc_m3d::edges::{EdgeOpts, add_edge};
use cc_m3d::ops::{Sel, add_polygon, curve_edges, curve_info, follow_me, push_pull};
use cc_m3d::vec::*;
use cc_m3d::weld::{explode_curves, weld_edges};

fn lines(m: &mut Model, pts: &[[P3; 2]]) {
    m.change("l", |x| {
        for [a, b] in pts {
            add_edge(x.root_mut().unwrap(), *a, *b, EdgeOpts::default());
        }
        Ok(())
    })
    .unwrap();
}
fn seg(p: &[P3]) -> Vec<[P3; 2]> {
    p.windows(2).map(|w| [w[0], w[1]]).collect()
}

#[test]
fn weld_and_explode_curves() {
    let s_pts: Vec<P3> =
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.5, 0.5, 0.0], [1.0, 1.0, 0.0], [0.5, 1.5, 0.0], [1.0, 2.0, 0.0], [2.0, 2.0, 0.0]];
    let mut s = Model::new();
    lines(&mut s, &seg(&s_pts));
    let w = s
        .change("w", |x| {
            let ids: Vec<f64> = x.root_mut().unwrap().edges.keys().collect();
            Ok(weld_edges(x.root_mut().unwrap(), &ids))
        })
        .unwrap();
    let cids: std::collections::HashSet<String> = s.root().unwrap().edges.values().filter_map(|e| e.curve.clone()).collect();
    assert_eq!((w.curves, w.branches, w.edges.len(), cids.len()), (1, 0, 6, 1), "six lines end to end: one curve");
    let cid = cids.iter().next().unwrap().clone();
    assert!(cc_m3d::ops::is_curve_id(&cid));
    let info = curve_info(s.root().unwrap(), &cid).unwrap();
    assert_eq!((info.segs, info.closed, info.verts.len()), (6.0, false, 7));
    let ids: Vec<f64> = s.root().unwrap().edges.keys().collect();
    assert_eq!(weld_edges(s.root_mut().unwrap(), &ids).already, 1, "welding it again changes nothing");
    // saved and reopened keeps the curve
    let j: serde_json::Value = serde_json::from_str(&s.to_json_string(false)).unwrap();
    let mut copy = Model::new();
    copy.load(&j, false).unwrap();
    let cc: std::collections::HashSet<String> = copy.root().unwrap().edges.values().filter_map(|e| e.curve.clone()).collect();
    assert_eq!(cc.len(), 1);
    assert!(copy.root().unwrap().edges.values().all(|e| e.curve.is_some()));

    // Follow me along the welded curve
    let prof = cc_m3d::ops::ngon_pts([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.05, 12.0);
    s.change("c", |x| {
        add_polygon(x.root_mut().unwrap(), &prof, Some([1.0, 0.0, 0.0]))?;
        Ok(())
    })
    .unwrap();
    let fid = s.root().unwrap().faces.keys().next().unwrap();
    let path6 = curve_edges(s.root().unwrap(), &cid);
    let fm = s
        .change("fm", |x| {
            let r = follow_me(x.root_mut().unwrap(), fid, &path6)?;
            Ok(r)
        })
        .unwrap();
    assert!(fm.faces.len() > 6 * 12 - 1 && !fm.closed, "Follow me runs along the welded curve ({} faces)", fm.faces.len());
    s.undo().unwrap();
    let ex = s
        .change("x", |x| {
            let e = curve_edges(x.root().unwrap(), &cid);
            Ok(explode_curves(x.root_mut().unwrap(), &e[..1.min(e.len())]))
        })
        .unwrap();
    assert_eq!((ex.curves, ex.edges.len()), (1, 6));
    assert!(s.root().unwrap().edges.values().all(|e| e.curve.is_none()), "Explode curve: six separate lines again");

    // a closed loop: one closed curve, its face stays; Push/pull makes a box
    let mut sq = Model::new();
    let sq_pts: Vec<P3> = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]];
    lines(&mut sq, &seg(&sq_pts));
    let face_n = sq.root().unwrap().faces.len();
    let ids: Vec<f64> = sq.root().unwrap().edges.keys().collect();
    let wq = weld_edges(sq.root_mut().unwrap(), &ids);
    let qid = sq.root().unwrap().edges.values().next().and_then(|e| e.curve.clone()).unwrap();
    assert!(wq.curves == 1 && curve_info(sq.root().unwrap(), &qid).unwrap().closed && sq.root().unwrap().faces.len() == face_n);
    let fid = sq.root().unwrap().faces.keys().next().unwrap();
    assert!(push_pull(sq.root_mut().unwrap(), fid, 1.0).ok);
    assert_eq!(sq.root().unwrap().faces.len(), 6, "Push/pull on the welded outline makes a box");

    // a Y of three lines: one branching point, nothing welded
    let mut yl = Model::new();
    lines(&mut yl, &[[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], [[0.0, 0.0, 0.0], [-1.0, 1.0, 0.0]], [[0.0, 0.0, 0.0], [-1.0, -1.0, 0.0]]]);
    let ids: Vec<f64> = yl.root().unwrap().edges.keys().collect();
    let wy = weld_edges(yl.root_mut().unwrap(), &ids);
    assert!(
        wy.curves == 0 && wy.branches == 1 && yl.root().unwrap().edges.values().all(|e| e.curve.is_none()),
        "a Y: one branching point, nothing welded"
    );

    // two chains and a lone line: two curves made; a line continuing an existing curve joins it
    let mut two = Model::new();
    let mut segs = seg(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 1.0, 0.0]]);
    segs.extend(seg(&[[5.0, 0.0, 0.0], [6.0, 0.0, 0.0], [7.0, 1.0, 0.0]]));
    segs.push([[10.0, 0.0, 0.0], [11.0, 0.0, 0.0]]);
    lines(&mut two, &segs);
    let ids: Vec<f64> = two.root().unwrap().edges.keys().collect();
    let wt = weld_edges(two.root_mut().unwrap(), &ids);
    assert!(wt.curves == 2 && wt.single == 1, "two chains and a lone line: two curves made ({:?})", wt);
    two.change("add", |x| {
        add_edge(x.root_mut().unwrap(), [2.0, 1.0, 0.0], [3.0, 1.0, 0.0], EdgeOpts::default());
        Ok(())
    })
    .unwrap();
    let ids: Vec<f64> = two.root().unwrap().edges.keys().collect();
    let last = *ids.last().unwrap();
    let joined = weld_edges(two.root_mut().unwrap(), &[last, ids[0]]);
    assert!(joined.curves == 1 && joined.edges.len() == 3, "a curve and the line that continues it: one curve of three");
    let _ = Sel::new("i", 0.0);
}

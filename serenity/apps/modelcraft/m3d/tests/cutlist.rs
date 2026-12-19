//! Ported from `modelcraft-v0.14.0/tests/tools/modelcraft-test/cut-list-test.mjs` (0.14 MW.247 cut-list.js,
//! lumber-sizes.js).

use cc_m3d::Model;
use cc_m3d::cutlist::*;
use cc_m3d::ops::{Sel, add_polygon, push_pull};
use cc_m3d::vec::*;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}
fn boxed(model: &mut Model, a: f64, b: f64, c: f64, x: f64) -> f64 {
    model
        .change("box", |m| {
            let d = m.root_mut().unwrap();
            let before_f: Vec<f64> = d.faces.keys().collect();
            let before_e: Vec<f64> = d.edges.keys().collect();
            add_polygon(d, &[[x, 0.0, 0.0], [x + a, 0.0, 0.0], [x + a, b, 0.0], [x, b, 0.0]], Some([0.0, 0.0, 1.0]))?;
            let f = d.faces.keys().find(|k| !before_f.contains(k)).unwrap();
            push_pull(d, f, c);
            let sel: Vec<Sel> = d
                .faces
                .keys()
                .filter(|k| !before_f.contains(k))
                .map(|id| Sel::new("f", id))
                .chain(d.edges.keys().filter(|k| !before_e.contains(k)).map(|id| Sel::new("e", id)))
                .collect();
            m.make_group("root", &sel, "group", None).map(|o| o.unwrap_or(0.0))
        })
        .unwrap()
}
fn copy(model: &mut Model, iid: f64, dx: f64, extra: Option<M4>) -> f64 {
    model
        .change("copy", |m| {
            let i = m.root().unwrap().insts.get(iid).unwrap().clone();
            let mat = mmul(&translation([dx, 0.0, 0.0]), &extra.map_or(i.m, |e| mmul(&i.m, &e)));
            let root = m.root_mut().unwrap();
            let id = cc_m3d::model::place(root, &i.def, &mat);
            Ok(id)
        })
        .unwrap()
}
fn imp() -> CutOpts {
    CutOpts {
        imperial: true,
        names: true,
        sheet_max: 0.02,
        stock: [8.0, 10.0, 12.0, 14.0, 16.0].iter().map(|f| f * 0.3048).collect(),
        sheet: [4.0 * 0.3048, 8.0 * 0.3048],
        ..CutOpts::default()
    }
}
fn report(model: &Model, o: &CutOpts, read: &ReadOpts) -> CutReport {
    let p = read_parts(model, read);
    cut_report(&group_parts(&p.parts), o)
}

#[test]
fn cut_list_lumber_parts_report_and_csv() {
    let table = lumber_table();
    assert!(lumber_for(1.5 * IN, 3.5 * IN, LUMBER_TOL).map(|l| l.name) == Some("2x4".into()));
    assert!(lumber_for(0.75 * IN, 5.5 * IN, LUMBER_TOL).map(|l| l.name) == Some("1x6".into()));
    assert!(lumber_for((1.5 + 1.0 / 32.0) * IN, 3.5 * IN, LUMBER_TOL).is_some());
    assert!(lumber_for(1.5 * IN, (3.5 + 1.0 / 16.0) * IN, LUMBER_TOL).is_none());
    assert!(lumber_for(2.0 * IN, 4.0 * IN, LUMBER_TOL).is_none());
    assert_eq!(table.len(), 17);
    let mut names: Vec<&str> = table.iter().map(|l| l.name.as_str()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 17);

    let mut model = Model::new();
    model.units = "in".into();
    let a = boxed(&mut model, 1.5 * IN, 3.5 * IN, 96.0 * IN, 0.0);
    let copies: Vec<f64> = [1.0, 2.0, 3.0].iter().map(|k| copy(&mut model, a, k * 10.0 * IN, None)).collect();
    boxed(&mut model, 0.75 * IN, 5.5 * IN, 48.0 * IN, 2.0);
    let mut r = report(&model, &imp(), &ReadOpts::default());
    assert_eq!((r.boards.len(), r.sheets.len()), (2, 0));
    let two = r.boards.iter().find(|b| b.lumber.as_ref().is_some_and(|l| l.name == "2x4")).unwrap();
    let one = r.boards.iter().find(|b| b.lumber.as_ref().is_some_and(|l| l.name == "1x6")).unwrap();
    assert!(two.count == 4.0 && close(two.size[2], 96.0 * IN, 1e-9));
    assert!(one.count == 1.0 && close(one.size[2], 48.0 * IN, 1e-9));
    assert!(format!("{:.2}", two.qty) == "21.33" && format!("{:.2}", one.qty) == "2.00" && format!("{:.2}", r.totals.volume) == "23.33");
    assert_eq!(two.basis, "nominal");
    let mut o = imp();
    o.names = false;
    r = report(&model, &o, &ReadOpts::default());
    assert!(close(r.totals.volume, (4.0 * 1.5 * 3.5 * 96.0 + 0.75 * 5.5 * 48.0) / 144.0, 1e-9));

    // turned and nested
    let _ = model.change("turn", |m| {
        let i = m.root_mut().unwrap().insts.get_mut(copies[1]).unwrap();
        i.m = mmul(&rotation([1.0, 2.0, 3.0], 37.0_f64.to_radians(), [0.0; 3]), &i.m);
        Ok(())
    });
    r = report(&model, &imp(), &ReadOpts::default());
    assert_eq!(r.boards.len(), 2);
    assert_eq!(r.boards.iter().find(|b| b.lumber.as_ref().is_some_and(|l| l.name == "2x4")).map(|b| b.count), Some(4.0));
    let turned = read_parts(&model, &ReadOpts::default()).parts.iter().find(|p| p.ref_.id == copies[1]).unwrap().clone();
    assert!(close(turned.size[0], 1.5 * IN, 1e-9) && close(turned.size[2], 96.0 * IN, 1e-9));
    let ro = ReadOpts { ids: Some(vec![a, copies[0]]), path: vec![], ..ReadOpts::default() };
    let sel = report(&model, &imp(), &ro);
    assert_eq!(sel.totals.pieces, 2.0);

    // folders and names
    let mut m2 = Model::new();
    m2.units = "in".into();
    let x = boxed(&mut m2, 1.5 * IN, 3.5 * IN, 96.0 * IN, 0.0);
    let y = boxed(&mut m2, 1.5 * IN, 3.5 * IN, 96.0 * IN, 1.0);
    m2.change("folder", |m| {
        let sel = [Sel::new("i", x), Sel::new("i", y)];
        m.make_group("root", &sel, "group", None).map(|_| ())
    })
    .unwrap();
    let p = read_parts(&m2, &ReadOpts::default());
    assert_eq!(p.parts.len(), 2);
    assert_eq!(p.parts[0].ref_.path.len(), 1, "a group holding only groups is a folder");
    let lines = group_parts(&p.parts);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].count, 2.0);
    let outer_def = m2.root().unwrap().insts.values().next().unwrap().def.clone();
    let inner_iid = m2.def(&outer_def).unwrap().insts.keys().next().unwrap();
    m2.change("name", |m| {
        m.defs.get_mut(&outer_def).unwrap().insts.get_mut(inner_iid).unwrap().name = Some("Leg".into());
        Ok(())
    })
    .unwrap();
    assert_eq!(group_parts(&read_parts(&m2, &ReadOpts::default()).parts).len(), 2);
    m2.change("hide", |m| {
        m.defs.get_mut(&outer_def).unwrap().insts.get_mut(inner_iid).unwrap().hidden = true;
        Ok(())
    })
    .unwrap();
    assert_eq!(read_parts(&m2, &ReadOpts::default()).parts.len(), 1, "a hidden board is not listed");

    // mixed group with faces AND groups, Look inside groups
    let mut m3 = Model::new();
    m3.units = "in".into();
    let inner = boxed(&mut m3, 0.75 * IN, 1.5 * IN, 12.0 * IN, 0.0);
    let _ = m3
        .change("mixed", |m| {
            let d = m.root_mut().unwrap();
            let before_f: Vec<f64> = d.faces.keys().collect();
            let before_e: Vec<f64> = d.edges.keys().collect();
            add_polygon(
                d,
                &[[1.0, 0.0, 0.0], [1.0 + 1.5 * IN, 0.0, 0.0], [1.0 + 1.5 * IN, 3.5 * IN, 0.0], [1.0, 3.5 * IN, 0.0]],
                Some([0.0, 0.0, 1.0]),
            )?;
            let f = d.faces.keys().find(|k| !before_f.contains(k)).unwrap();
            push_pull(d, f, 24.0 * IN);
            let sel: Vec<Sel> = [Sel::new("i", inner)]
                .into_iter()
                .chain(d.faces.keys().filter(|k| !before_f.contains(k)).map(|id| Sel::new("f", id)))
                .chain(d.edges.keys().filter(|k| !before_e.contains(k)).map(|id| Sel::new("e", id)))
                .collect();
            m.make_group("root", &sel, "group", None).map(|_| ())
        })
        .unwrap();
    assert_eq!(read_parts(&m3, &ReadOpts::default()).parts.len(), 1);
    let deep = read_parts(&m3, &ReadOpts { inside: 1, ..ReadOpts::default() }).parts;
    assert_eq!(deep.len(), 2);
    assert!(deep.iter().any(|p| close(p.size[2], 24.0 * IN, 1e-9)) && deep.iter().any(|p| close(p.size[2], 12.0 * IN, 1e-9)));

    // paint material
    let mut m4 = Model::new();
    m4.units = "in".into();
    boxed(&mut m4, 1.5 * IN, 3.5 * IN, 96.0 * IN, 0.0);
    let paint = boxed(&mut m4, 1.5 * IN, 3.5 * IN, 96.0 * IN, 1.0);
    let _ = m4.change("paint", |m| {
        cc_m3d::paint::paint_instance(m.root_mut().unwrap(), paint, Some("#b98552"))?;
        Ok(())
    });
    assert_eq!(group_parts(&read_parts(&m4, &ReadOpts::default()).parts).len(), 2);
    let mut po = imp();
    po.price_lumber = Some(2.0);
    let r4 = report(&m4, &po, &ReadOpts::default());
    assert_eq!(r4.materials.len(), 2);
    assert!(close(r4.materials[0].totals.volume, 16.0 / 3.0, 1e-9));
    assert!(close(r4.totals.cost.unwrap_or(f64::NAN), 2.0 * 32.0 / 3.0, 1e-9));

    // sheet goods
    let mut ms = Model::new();
    ms.units = "in".into();
    boxed(&mut ms, 0.75 * IN, 24.0 * IN, 48.0 * IN, 0.0);
    let mut so = imp();
    so.price_sheet = Some(40.0);
    let rs = report(&ms, &so, &ReadOpts::default());
    assert!(rs.sheets.len() == 1 && rs.boards.is_empty());
    assert_eq!(area_text(rs.sheets[0].area, true), "8");
    assert!(rs.buy[0].count == 1.0 && rs.totals.cost == Some(40.0));
    so.sheet_max = 0.018;
    assert_eq!(report(&ms, &so, &ReadOpts::default()).boards.len(), 1);

    // stock, waste, price
    let mut wo = imp();
    wo.waste = 10.0;
    wo.price_lumber = Some(1.5);
    let rw = report(&model, &wo, &ReadOpts::default());
    let s24: Vec<&Stick> = rw.sticks.iter().filter(|s| s.lumber.as_ref().is_some_and(|l| l.name == "2x4")).collect();
    let s16: Vec<&Stick> = rw.sticks.iter().filter(|s| s.lumber.as_ref().is_some_and(|l| l.name == "1x6")).collect();
    assert!(s24.len() == 1 && close(s24[0].stock, 8.0 * 0.3048, 1e-9) && s24[0].count == 4.0);
    assert!(s16.len() == 1 && s16[0].count == 1.0 && close(s16[0].stock, 8.0 * 0.3048, 1e-9));
    assert!(close(rw.totals.volume_waste, (70.0 / 3.0) * 1.1, 1e-9));
    assert!(close(rw.totals.cost.unwrap_or(f64::NAN), (70.0 / 3.0) * 1.1 * 1.5, 1e-9));
    assert!(report(&model, &imp(), &ReadOpts::default()).totals.cost.is_none());
    let lines = vec![
        Line {
            size: [1.5 * IN, 3.5 * IN, 60.0 * IN],
            name: String::new(),
            material: None,
            count: 2.0,
            parts: vec![],
            defs: Default::default(),
            mixed: false,
        },
        Line {
            size: [1.5 * IN, 3.5 * IN, 36.0 * IN],
            name: String::new(),
            material: None,
            count: 2.0,
            parts: vec![],
            defs: Default::default(),
            mixed: false,
        },
        Line {
            size: [1.5 * IN, 3.5 * IN, 200.0 * IN],
            name: String::new(),
            material: None,
            count: 1.0,
            parts: vec![],
            defs: Default::default(),
            mixed: false,
        },
    ];
    let q = cut_report(&lines, &imp());
    assert!(q.sticks.len() == 1 && q.sticks[0].count == 2.0 && close(q.sticks[0].stock, 8.0 * 0.3048, 1e-9));
    assert!(q.over.len() == 1 && close(q.over[0].length, 200.0 * IN, 1e-9));

    // metric
    let mut mo = imp();
    mo.imperial = false;
    mo.names = false;
    mo.stock = vec![2.4, 3.0];
    let rm = report(&model, &mo, &ReadOpts::default());
    assert!(rm.boards.iter().all(|b| b.lumber.is_none() && b.basis == "measured"));
    assert!(close(rm.totals.volume, (4.0 * 1.5 * 3.5 * 96.0 + 0.75 * 5.5 * 48.0) * IN.powi(3), 1e-12));
    assert!(rm.sticks.iter().any(|s| s.stock == 3.0 && s.count == 4.0));
    mo.names = true;
    let rmn = report(&model, &mo, &ReadOpts::default());
    assert!(rmn.boards.iter().any(|b| b.lumber.as_ref().is_some_and(|l| l.name == "2x4") && b.basis == "measured"));
    assert!(names_by_default("in") && names_by_default("ft-in") && !names_by_default("mm") && is_imperial("in") && !is_imperial("m"));

    // CSV
    let mut co = imp();
    co.waste = 0.0;
    co.price_lumber = Some(1.0);
    let rc = report(&model, &co, &ReadOpts::default());
    let len = |v: f64| format!("{:.2}", v / IN);
    let tr = |k: &str, _v: &[(&str, &str)]| k.to_string();
    let mat = |_c: Option<&str>| "=cmd, \"x\"".to_string();
    let csv = cut_csv(&rc, &len, &tr, &mat, ',');
    assert!(csv.starts_with('\u{feff}') && csv.ends_with("\r\n"));
    let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').split("\r\n").collect();
    assert!(lines.contains(&"2x4,,\"'=cmd, \"\"x\"\"\",4,1.50,3.50,96.00,21.33,cutl.basis.nominal"), "{:?}", lines);
    assert!(lines.iter().any(|l| l.starts_with("cutl.total,5,23.33,23.33,0,0,23.33")), "{:?}", lines.last());
}

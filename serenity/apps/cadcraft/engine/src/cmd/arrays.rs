//! The commands for arrays that stay editable (`arrays-cmd.js`, CadCraft 0.16.0, 1.0 ORS.2) over
//! [`cc_cad_geom::arrays`]:
//!   ARRAYPATH            objects along a curve: Method (Divide / Measure), Items, Spacing, Align, ASsociative
//!   ARRAYEDIT            an array's numbers again, its source objects (Source), one item swapped (REPlace), RESet
//!   ARRAYCLOSE           ends Source: Save or Discard
//!   ARRAYASSOCIATIVITY   1 = the ARRAY commands make arrays that stay editable, 0 = plain copies (the start value)
//!
//! ARRAY, ARRAYRECT and ARRAYPOLAR (arrange.rs) take ASsociative through the same switch, and EXPLODE turns an array
//! back into plain copies through the array hook's `explodeArray` (corner.rs). The edit hook is installed once by the
//! engine (`cc_cad_geom::arrays::install`); the grip hook and the Properties rows are reached from `tx` and `props`.

use std::rc::Rc;

use cc_cad::entity::{Color, Entity};
use cc_cad::js;
use cc_cad_geom::arrays::{self as A, ArrayData, Kind, MAX_ITEMS, Method};
use cc_cad_geom::geom::{deg, m_inverse, rad};
use cc_cad_geom::tx::tx_entity;
use cc_geom::P2;
use serde_json::{Map, Value};

use crate::cmd::block::{BlockEdit, close_block_edit};
use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::{Def, Opt};
use crate::lang::Lang;

/// `kw(k)`: an option key or typed word in capitals.
fn kw(r: &Reply) -> String {
    match r {
        Reply::Opt(s) | Reply::Str(s) => s.to_uppercase(),
        _ => String::new(),
    }
}

/// `fmt(n)`: at most four decimals, and a near zero as `0`.
fn fmt4(n: f64) -> String {
    if n.abs() < 1e-10 {
        return "0".to_string();
    }
    js::num_to_string(js::round(n * 10000.0) / 10000.0)
}

/// One line saying what the array is now (`arrayLine`).
pub fn array_line(lang: &Lang, a: &ArrayData) -> String {
    let n = A::item_count(a);
    let rows = if A::rows_of(a) > 1.0 {
        format!("  {}", lang.t("arrays.now.rows", &[("rows", js::num_to_string(A::rows_of(a))), ("dr", fmt4(a.dr))]))
    } else {
        String::new()
    };
    match &a.kind {
        Kind::Rect { cols, rows: r, dx, dy, ang } => lang.t(
            "arrays.now.rect",
            &[
                ("cols", js::num_to_string(*cols)),
                ("rows", js::num_to_string(*r)),
                ("dx", fmt4(*dx)),
                ("dy", fmt4(*dy)),
                ("ang", fmt4(deg(*ang))),
            ],
        ),
        Kind::Polar { items, fill, rot, .. } => {
            let line = lang.t(
                "arrays.now.polar",
                &[
                    ("items", js::num_to_string(*items)),
                    ("fill", fmt4(deg(*fill))),
                    ("rotate", lang.s(if *rot { "opt.yes" } else { "opt.no" })),
                ],
            );
            format!("{line}{rows}")
        }
        Kind::Path { method, align, sp, .. } => format!(
            "{}{rows}",
            lang.t(
                if *method == Method::Measure { "arrays.now.path.measure" } else { "arrays.now.path.divide" },
                &[
                    ("items", js::num_to_string(n / A::rows_of(a))),
                    ("sp", fmt4(if *sp != 0.0 { *sp } else { 0.0 })),
                    ("align", lang.s(if *align { "opt.yes" } else { "opt.no" })),
                ],
            )
        ),
    }
}

async fn yes_no(c: &Ctx, key: &str, now: bool) -> R<bool> {
    let options = vec![c.opt("Y", &c.t("opt.yes")), c.opt("N", &c.t("opt.no"))];
    let r = c.keyword(c.t(key), Opts { options, default: Some(Def::Str(if now { "Y" } else { "N" }.into())), ..Opts::default() }).await?;
    Ok(kw(&r) != "N")
}

async fn whole_ask(c: &Ctx, key: &str, now: f64, lo: f64) -> R<f64> {
    let r = c.number(c.t(key), Opts { default: Some(Def::Num(now)), ..Opts::default() }).await?;
    if let Reply::Num(v) = r
        && v.is_finite()
        && v.fract() == 0.0
        && v >= lo
        && v <= MAX_ITEMS as f64
    {
        return Ok(v);
    }
    c.print(&c.tv("arrays.whole", &[("lo", js::num_to_string(lo)), ("hi", js::num_to_string(MAX_ITEMS as f64))]));
    Ok(now)
}

async fn len_ask(c: &Ctx, key: &str, now: f64, nonzero: bool) -> R<f64> {
    let r = c.number(c.t(key), Opts { default: Some(Def::Num(now)), length: true, ..Opts::default() }).await?;
    if let Reply::Num(v) = r
        && v.is_finite()
        && (!nonzero || v.abs() > 1e-12)
    {
        return Ok(v);
    }
    c.print(&c.t("arrays.number"));
    Ok(now)
}

fn num_of(m: &Map<String, Value>, k: &str) -> f64 {
    m.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

fn set_num(m: &mut Map<String, Value>, k: &str, v: f64) {
    m.insert(k.to_string(), cc_cad::num(v));
}

/// Rows of a polar or path array: how many, then the distance (asked only when there is more than one row). Writes
/// into `n` (`askRows`).
async fn ask_rows(c: &Ctx, a: &ArrayData, n: &mut Map<String, Value>) -> R<()> {
    let rows = whole_ask(c, "arrays.ask.rows", A::rows_of(a), 1.0).await?;
    set_num(n, "rows", rows);
    if rows > 1.0 {
        let size = match &a.kind {
            Kind::Polar { cx, cy, .. } => js::max(js::hypot(a.bx - cx, a.by - cy) * 0.25, 1.0),
            Kind::Path { path, rev, .. } => js::max(A::path_sampler(path, *rev).map_or(1.0, |s| s.length) * 0.05, 1e-6),
            Kind::Rect { .. } => 1.0,
        };
        let key = if matches!(a.kind, Kind::Polar { .. }) { "arrays.ask.dr.polar" } else { "arrays.ask.dr.path" };
        let dr = len_ask(c, key, if a.dr != 0.0 { a.dr } else { size }, true).await?;
        set_num(n, "dr", dr);
    }
    let mut probe = a.to_obj();
    for (k, v) in n.iter() {
        probe.insert(k.clone(), v.clone());
    }
    if A::clean_array(&Value::Object(probe)).is_none() {
        c.print(&c.t("arrays.rows.bad"));
    }
    Ok(())
}

/// The questions that change an array's numbers: one option's answers → the changed numbers (or `a` itself when
/// they do not describe an array) and whether to write them (`askNumbers`).
async fn ask_numbers(c: &Ctx, a: &ArrayData, o: &str) -> R<(ArrayData, bool)> {
    let mut n = a.to_obj();
    match &a.kind {
        Kind::Rect { cols, rows, dx, dy, ang } => {
            if o == "COL" {
                let v = whole_ask(c, "arrays.ask.cols", *cols, 1.0).await?;
                set_num(&mut n, "cols", v);
                let v = len_ask(c, "arrays.ask.dx", *dx, true).await?;
                set_num(&mut n, "dx", v);
            } else if o == "R" {
                let v = whole_ask(c, "arrays.ask.rows", *rows, 1.0).await?;
                set_num(&mut n, "rows", v);
                let v = len_ask(c, "arrays.ask.dy", *dy, true).await?;
                set_num(&mut n, "dy", v);
            } else if o == "A" {
                let r = c.angle(c.t("arrays.ask.axis"), Opts { default: Some(Def::Num(*ang)), ..Opts::default() }).await?;
                if let Reply::Num(v) = r
                    && v.is_finite()
                {
                    set_num(&mut n, "ang", v);
                }
            }
        }
        Kind::Polar { items, fill, rot, .. } => {
            if o == "I" {
                let v = whole_ask(c, "arrays.ask.items", *items, 1.0).await?;
                set_num(&mut n, "items", v);
            } else if o == "F" {
                let r = c.number(c.t("arrays.ask.fill"), Opts { default: Some(Def::Num(deg(*fill))), ..Opts::default() }).await?;
                if let Reply::Num(v) = r
                    && v.is_finite()
                    && v != 0.0
                    && v.abs() <= 360.0
                {
                    set_num(&mut n, "fill", rad(v));
                } else {
                    c.print(&c.t("arrays.fill.bad"));
                }
            } else if o == "ROT" {
                let v = yes_no(c, "arrays.ask.rotate", *rot).await?;
                n.insert("rot".into(), Value::Bool(v));
            } else if o == "R" {
                ask_rows(c, a, &mut n).await?;
            }
        }
        Kind::Path { method, rev, align, items, sp, path, .. } => {
            if o == "M" {
                let options = vec![c.opt("D", &c.t("arrays.opt.divide")), c.opt("M", &c.t("arrays.opt.measure"))];
                let k = kw(&c
                    .keyword(
                        c.t("arrays.ask.method"),
                        Opts {
                            options,
                            default: Some(Def::Str(if *method == Method::Measure { "M" } else { "D" }.into())),
                            ..Opts::default()
                        },
                    )
                    .await?);
                if k == "M" {
                    n.insert("method".into(), Value::String("measure".into()));
                    if !(num_of(&n, "sp") > 0.0) {
                        let spv = A::path_sampler(path, *rev)
                            .map_or(1.0, |s| s.length / js::max(1.0, A::item_count(a) - if s.closed { 0.0 } else { 1.0 }));
                        set_num(&mut n, "sp", spv);
                    }
                    set_num(&mut n, "items", 0.0);
                } else if k == "D" {
                    n.insert("method".into(), Value::String("divide".into()));
                    set_num(&mut n, "items", js::max(2.0, A::item_count(a)));
                }
            } else if o == "I" {
                let (now, lo, key) = if *method == Method::Measure {
                    (*items, 0.0, "arrays.ask.items.measure")
                } else {
                    (A::item_count(a), 1.0, "arrays.ask.items")
                };
                let v = whole_ask(c, key, now, lo).await?;
                set_num(&mut n, "items", v);
            } else if o == "SP" {
                let v = len_ask(c, "arrays.ask.spacing", if *sp != 0.0 { *sp } else { 1.0 }, true).await?;
                if v > 0.0 {
                    set_num(&mut n, "sp", v);
                    n.insert("method".into(), Value::String("measure".into()));
                } else {
                    c.print(&c.t("arrays.number"));
                }
            } else if o == "AL" {
                let v = yes_no(c, "arrays.ask.align", *align).await?;
                n.insert("align".into(), Value::Bool(v));
            } else if o == "R" {
                ask_rows(c, a, &mut n).await?;
            }
        }
    }
    let Some(clean) = A::clean_array(&Value::Object(n)) else {
        c.print(&c.t("arrays.bad"));
        return Ok((a.clone(), false));
    };
    if let (Kind::Path { method: Method::Measure, .. }, Kind::Path { items: c_items, .. }) = (&a.kind, &clean.kind) {
        let count = A::item_count(&clean);
        if *c_items > 0.0 && count < *c_items {
            c.print(&c.tv("arrays.path.fits", &[("n", js::num_to_string(count))]));
        }
    }
    Ok((clean, true))
}

/// The options that change the numbers (`numberOptions`).
fn number_options(c: &Ctx, a: &ArrayData) -> Vec<Opt> {
    match &a.kind {
        Kind::Rect { .. } => vec![c.opt("COL", &c.t("opt.columns")), c.opt("R", &c.t("opt.rows")), c.opt("A", &c.t("arrays.opt.axis"))],
        Kind::Polar { .. } => {
            vec![
                c.opt("I", &c.t("opt.items")),
                c.opt("F", &c.t("opt.fill")),
                c.opt("R", &c.t("opt.rows")),
                c.opt("ROT", &c.t("opt.rotateitems")),
            ]
        }
        Kind::Path { .. } => vec![
            c.opt("M", &c.t("arrays.opt.method")),
            c.opt("I", &c.t("opt.items")),
            c.opt("SP", &c.t("arrays.opt.spacing")),
            c.opt("R", &c.t("opt.rows")),
            c.opt("AL", &c.t("arrays.opt.align")),
        ],
    }
}

fn assoc_option(c: &Ctx) -> Opt {
    c.opt("AS", &c.t("arrays.opt.assoc"))
}

// ---- ARRAYPATH ----

pub async fn arraypath(c: Ctx) -> R {
    let ids = c.select(None, false).await?;
    if ids.0.is_empty() {
        return Ok(());
    }
    let src: Rc<Vec<Entity>> = Rc::new(ids.0.iter().filter_map(|id| c.doc().get(*id).cloned()).filter(|e| e.typ() != "viewport").collect());
    if src.is_empty() {
        return Ok(());
    }
    c.set_selection(&[]);
    let path_ent: Entity = loop {
        let r = c.entity(c.t("arrays.path.pick"), Opts { none: true, ..Opts::default() }).await?;
        let Reply::Pick { id, .. } = r else { return Ok(()) };
        let e = c.doc().get(id).cloned();
        match e {
            Some(e) if A::PATH_TYPES.contains(&e.typ()) && !ids.has(id) && A::path_sampler(&A::path_shape(&e), false).is_some() => {
                break e;
            }
            Some(_) if ids.has(id) => c.print(&c.t("arrays.path.own")),
            _ => c.print(&c.t("arrays.path.notcurve")),
        }
    };
    // the path is kept inside the array: only its shape (no id, layer or colour)
    let path = A::path_shape(&path_ent);
    let b = A::bounds_of(&src, Some(&c.doc().blocks));
    let mid = b.map_or(P2::new(0.0, 0.0), |b| P2::new((b.min_x + b.max_x) / 2.0, (b.min_y + b.max_y) / 2.0));
    let size = b.map_or(1.0, |b| js::max(js::max(b.max_x - b.min_x, b.max_y - b.min_y), 1e-6));
    let Some(fwd) = A::path_sampler(&path, false) else {
        c.print(&c.t("arrays.path.notcurve"));
        return Ok(());
    };
    let p0 = fwd.at(0.0);
    let p1 = fwd.at(fwd.length);
    // it starts at the end nearer the objects
    let rev = !fwd.closed && js::hypot(p1.x - mid.x, p1.y - mid.y) < js::hypot(p0.x - mid.x, p0.y - mid.y);
    let measure = serde_json::json!({
        "kind": "path", "path": Value::Object(path.clone()), "rev": rev, "method": "measure", "items": 0,
        "sp": size * 1.5, "align": true,
    });
    let mut a = A::clean_array(&measure);
    if a.as_ref().is_none_or(|a| A::item_count(a) < 2.0) {
        let divide = serde_json::json!({
            "kind": "path", "path": Value::Object(path.clone()), "rev": rev, "method": "divide", "items": 4,
            "sp": 0, "align": true,
        });
        a = A::clean_array(&divide);
    }
    let Some(mut a) = a else {
        c.print(&c.t("arrays.path.notcurve"));
        return Ok(());
    };
    let mut follow = true; // the array follows its curve when the curve is edited
    loop {
        let (s, aa) = (Rc::clone(&src), a.clone());
        c.preview(Some(Rc::new(move |_, _| A::array_copies(&s, &aa, 3000).unwrap_or_default())));
        let assoc = if A::array_assoc_on(c.st().array_assoc) { "arrays.assoc.on" } else { "arrays.assoc.off" };
        c.print(&format!(
            "{}  {}  {}: {}",
            array_line(&c.sh().lang, &a),
            c.t(assoc),
            c.t("arrays.prop.follow"),
            c.t(if follow { "opt.yes" } else { "opt.no" })
        ));
        let mut options = number_options(&c, &a);
        options.push(c.opt("FO", &c.t("arrays.opt.follow")));
        options.push(assoc_option(&c));
        options.push(c.opt("X", &c.t("opt.exit")));
        let k = c.keyword(c.t("cmd.array.option"), Opts { options, default: Some(Def::Str("X".into())), ..Opts::default() }).await?;
        let o = kw(&k);
        if o == "X" || o.is_empty() {
            break;
        }
        if o == "FO" {
            follow = yes_no(&c, "arrays.ask.follow.new", follow).await?;
            continue;
        }
        if o == "AS" {
            let cur = A::array_assoc_on(c.st().array_assoc);
            let on = A::set_array_assoc(&mut c.st().array_assoc, !cur);
            c.print(&c.t(if on { "arrays.assoc.on" } else { "arrays.assoc.off" }));
            continue;
        }
        let (next, _) = ask_numbers(&c, &a, &o).await?;
        a = next;
    }
    c.preview(None);
    let n = A::item_count(&a);
    if n < 2.0 {
        c.print(&c.t("cmd.array.one"));
        return Ok(());
    }
    if A::array_assoc_on(c.st().array_assoc) {
        let src2 = Rc::clone(&src);
        let pid = path_ent.id.unwrap_or(0);
        let made = c.change("ARRAYPATH", |d| {
            let mut data = a.to_value();
            if follow {
                // the curve gets a token, the array names it (arrays.js: LINK_APP)
                let cur = d.get(pid).cloned();
                let tok = cur.as_ref().and_then(A::link_token).unwrap_or_else(A::new_link_token);
                if let Some(cur) = cur {
                    d.update(pid, A::with_link_token(&cur, &tok))?;
                    if let Kind::Path { path, rev, .. } = &a.kind
                        && let Some(s) = A::path_sampler(path, *rev)
                    {
                        let mut m = a.to_obj();
                        m.insert("link".into(), Value::String(tok));
                        m.insert("a0".into(), cc_cad::num(s.at(0.0).ang));
                        data = Value::Object(m);
                    }
                }
            }
            let map = d.space;
            A::make_array(d, &src2, &data, map)
        })?;
        if let Some(made) = made {
            if let Some(id) = made.id {
                c.set_selection(&[id]);
            }
            c.print(&c.tv("arrays.made", &[("n", js::num_to_string(n))]));
            return Ok(());
        }
    }
    let Some(copies) = A::array_copies(&src, &a, 200000) else {
        c.print(&c.t("cmd.array.toomany"));
        return Ok(());
    };
    let count = copies.len();
    c.change("ARRAYPATH", |d| {
        for mut e in copies {
            e.id = None;
            d.add(e)?;
        }
        Ok(())
    })?;
    c.print(&c.tv("cmd.array.done", &[("n", count.to_string())]));
    Ok(())
}

// ---- ARRAYEDIT, ARRAYCLOSE ----

async fn pick_array(c: &Ctx) -> R<Option<Entity>> {
    let pre: Option<Entity> = {
        let sel = c.sh().host.borrow().selection();
        let d = c.doc();
        sel.iter().filter_map(|id| d.get(*id)).find(|e| A::array_of(e).is_some()).cloned()
    };
    if let Some(e) = pre {
        return Ok(Some(e));
    }
    loop {
        let r = c.entity(c.t("arrays.edit.pick"), Opts { none: true, ..Opts::default() }).await?;
        let Reply::Pick { id, .. } = r else { return Ok(None) };
        let Some(e) = c.doc().get(id).cloned() else {
            c.print(&c.t("arrays.edit.notarray"));
            continue;
        };
        if A::array_of(&e).is_some() {
            if c.doc().editable(&e) {
                return Ok(Some(e));
            }
            c.print(&c.t("arrays.edit.locked"));
            continue;
        }
        c.print(&c.t("arrays.edit.notarray"));
    }
}

pub async fn arrayedit(c: Ctx) -> R {
    if let Some(be) = c.st().memo.block_edit.clone() {
        c.print(&c.tv(if be.arrays { "arrays.source.open" } else { "cmd.bedit.already" }, &[("name", be.name)]));
        return Ok(());
    }
    let Some(mut e) = pick_array(&c).await? else { return Ok(()) };
    let id = e.id.unwrap_or(0);
    // block names another program's save changed (no undo step when they are right)
    e = c.change("ARRAYEDIT", |d| {
        let map = d.space;
        A::heal_array(d, &e, map)
    })?;
    c.set_selection(&[id]);
    loop {
        if let Some(cur) = c.doc().get(id).cloned() {
            e = cur;
        }
        let Some(a) = A::array_of(&e) else { return Ok(()) };
        let mut line = array_line(&c.sh().lang, &a);
        if !a.rep.is_empty() {
            line.push_str(&format!("  {}", c.tv("arrays.now.replaced", &[("n", a.rep.len().to_string())])));
        }
        c.print(&line);
        let mut options = vec![c.opt("S", &c.t("arrays.opt.source")), c.opt("REP", &c.t("arrays.opt.replace"))];
        options.extend(number_options(&c, &a));
        if matches!(a.kind, Kind::Path { .. }) {
            options.push(c.opt("FO", &c.t("arrays.opt.follow")));
        }
        options.push(c.opt("RES", &c.t("arrays.opt.reset")));
        options.push(c.opt("X", &c.t("opt.exit")));
        let k = c.keyword(c.t("arrays.edit.option"), Opts { options, default: Some(Def::Str("X".into())), ..Opts::default() }).await?;
        let o = kw(&k);
        if o == "X" || o.is_empty() {
            return Ok(());
        }
        if o == "S" {
            let Some(blk) = c.doc().blocks.get(&a.src).cloned() else {
                c.print(&c.t("arrays.source.missing"));
                continue;
            };
            let from = c.doc().layout().map(|l| l.name.clone());
            let mark = c.doc().mark();
            let mut ents: Vec<Entity> = Vec::new();
            {
                let mut d = c.sh().doc.borrow_mut();
                for x in &blk.entities {
                    let mut y = x.clone();
                    y.id = Some(d.next_id);
                    d.next_id = d.next_id.saturating_add(1);
                    y.extra.remove("id");
                    if y.color.is_none() {
                        y.color = Some(Color::Null);
                    }
                    ents.push(y);
                }
            }
            c.set_selection(&[]);
            let space = {
                let mut d = c.sh().doc.borrow_mut();
                let s = d.loose_space(ents);
                d.set_space_id(s);
                s
            };
            c.st().memo.block_edit =
                Some(BlockEdit { name: a.src.clone(), space, base: blk.base, mark, from, vis: None, note: None, bp: None, arrays: true });
            c.sh().host.borrow_mut().zoom_extents();
            c.print(&c.tv("arrays.source.opened", &[("n", js::num_to_string(A::item_count(&a)))]));
            return Ok(());
        }
        if o == "FO" {
            if !matches!(a.kind, Kind::Path { .. }) {
                c.print(&c.t("arrays.follow.none"));
                continue;
            }
            let options = vec![c.opt("Y", &c.t("opt.yes")), c.opt("N", &c.t("opt.no")), c.opt("P", &c.t("arrays.opt.pick"))];
            let k = kw(&c
                .keyword(
                    c.t("arrays.ask.follow"),
                    Opts { options, default: Some(Def::Str(if a.link.is_some() { "Y" } else { "N" }.into())), ..Opts::default() },
                )
                .await?);
            if k == "N" {
                if a.link.is_some() {
                    let mut m = a.to_obj();
                    m.remove("link");
                    if let Some(cn) = A::clean_array(&Value::Object(m)) {
                        c.change("ARRAYEDIT", |d| {
                            if let Some(cur) = d.get(id).cloned() {
                                d.update(id, A::with_array(&cur, Some(&cn)))?;
                            }
                            Ok(())
                        })?;
                    }
                }
                c.print(&c.t("arrays.follow.off"));
            } else if k == "Y" && a.link.is_some() {
                c.print(&c.t("arrays.follow.on"));
            } else if k == "Y" || k == "P" {
                let mut curve: Option<Entity> = None;
                loop {
                    let r = c.entity(c.t("arrays.path.pick"), Opts { none: true, ..Opts::default() }).await?;
                    let Reply::Pick { id: cid, .. } = r else { break };
                    let x = c.doc().get(cid).cloned();
                    if let Some(x) = x
                        && A::PATH_TYPES.contains(&x.typ())
                        && cid != id
                        && A::path_sampler(&A::path_shape(&x), false).is_some()
                    {
                        curve = Some(x);
                        break;
                    }
                    c.print(&c.t("arrays.path.notcurve"));
                }
                if let Some(curve) = curve {
                    let inv = m_inverse(&A::ref_matrix(&e, &a));
                    let shape = inv.map(|inv| A::path_shape(&tx_entity(&curve, &inv)));
                    let s = shape.as_ref().and_then(|sh| A::path_sampler(sh, false));
                    if let (Some(shape), Some(s)) = (shape, s) {
                        let tok = A::link_token(&curve).unwrap_or_else(A::new_link_token);
                        let mut m = a.to_obj();
                        m.insert("path".into(), Value::Object(shape));
                        m.insert("rev".into(), Value::Bool(false));
                        m.insert("link".into(), Value::String(tok.clone()));
                        m.insert("a0".into(), cc_cad::num(s.at(0.0).ang));
                        if let Some(next) = A::clean_array(&Value::Object(m)) {
                            let cid = curve.id.unwrap_or(0);
                            c.change("ARRAYEDIT", |d| {
                                if let Some(cur) = d.get(cid).cloned() {
                                    d.update(cid, A::with_link_token(&cur, &tok))?;
                                }
                                if let Some(cur) = d.get(id).cloned() {
                                    d.update(id, A::with_array(&cur, Some(&next)))?;
                                }
                                Ok(())
                            })?;
                            c.print(&c.t("arrays.follow.new"));
                        } else {
                            c.print(&c.t("arrays.bad"));
                        }
                    }
                }
            }
            if let Some(cur) = c.doc().get(id).cloned() {
                e = cur;
            }
            continue;
        }
        if o == "RES" {
            if a.rep.is_empty() {
                c.print(&c.t("arrays.reset.none"));
                continue;
            }
            let mut m = a.to_obj();
            m.remove("rep");
            let Some(next) = A::clean_array(&Value::Object(m)) else { continue };
            let updated = c.change("ARRAYEDIT", |d| {
                if let Some(cur) = d.get(id).cloned() { d.update(id, A::with_array(&cur, Some(&next))) } else { Ok(false) }
            })?;
            if updated && let Some(cur) = c.doc().get(id).cloned() {
                e = cur;
            }
            c.print(&c.t("arrays.reset.done"));
            continue;
        }
        if o == "REP" {
            let sel = c.select(Some(c.t("arrays.replace.select")), true).await?;
            let objs: Vec<Entity> =
                sel.0.iter().filter_map(|i| c.doc().get(*i).cloned()).filter(|x| x.id != Some(id) && x.typ() != "viewport").collect();
            if objs.is_empty() {
                c.set_selection(&[id]);
                continue;
            }
            let base = c.point(c.t("arrays.replace.base"), Opts::default()).await?;
            let Reply::Point(base, _) = base else { continue };
            let mut picked: Vec<isize> = Vec::new();
            loop {
                let r = c.point(c.t("arrays.replace.item"), Opts { none: true, ..Opts::default() }).await?;
                let Reply::Point(p, _) = r else { break };
                let cur = c.doc().get(id).cloned().unwrap_or(e.clone());
                let i = A::item_at(&c.doc(), &cur, p);
                if i < 0 {
                    c.print(&c.t("arrays.replace.noitem"));
                    continue;
                }
                if !picked.contains(&i) {
                    picked.push(i);
                }
                c.print(&c.tv("arrays.replace.picked", &[("n", picked.len().to_string())]));
            }
            if !picked.is_empty() {
                let n = picked.len();
                c.change("ARRAYEDIT", |d| {
                    let cur = d.get(id).cloned().unwrap_or_else(|| e.clone());
                    let map = d.space;
                    A::replace_items(d, &cur, &picked, &objs, base, map).map(|_| ())
                })?;
                c.print(&c.tv("arrays.replace.done", &[("n", n.to_string())]));
            }
            if let Some(cur) = c.doc().get(id).cloned() {
                e = cur;
            }
            c.set_selection(&[id]);
            continue;
        }
        let (next, changed) = ask_numbers(&c, &a, &o).await?;
        if changed {
            c.change("ARRAYEDIT", |d| {
                if let Some(cur) = d.get(id).cloned() {
                    d.update(id, A::with_array(&cur, Some(&next)))?;
                }
                Ok(())
            })?;
        }
        if let Some(cur) = c.doc().get(id).cloned() {
            e = cur;
        }
    }
}

pub async fn arrayclose(c: Ctx) -> R {
    let be = c.st().memo.block_edit.clone();
    let Some(be) = be else {
        c.print(&c.t("arrays.close.none"));
        return Ok(());
    };
    if !be.arrays {
        c.print(&c.tv("arrays.close.block", &[("name", be.name.clone())]));
        return Ok(());
    }
    let options = vec![c.opt("S", &c.t("opt.save")), c.opt("D", &c.t("opt.discard"))];
    let k = c.keyword(c.t("arrays.close.ask"), Opts { options, default: Some(Def::Str("S".into())), ..Opts::default() }).await?;
    let save = kw(&k) != "D";
    let _ = close_block_edit(&c, save);
    c.print(&c.t(if save { "arrays.close.saved" } else { "arrays.close.discarded" }));
    Ok(())
}

pub async fn arrayassociativity(c: Ctx) -> R {
    let cur = A::array_assoc_on(c.st().array_assoc);
    let r = c.number(c.t("arrays.assoc.ask"), Opts { default: Some(Def::Num(if cur { 1.0 } else { 0.0 })), ..Opts::default() }).await?;
    let n = match r {
        Reply::Num(v) => v,
        _ => f64::NAN,
    };
    if n != 0.0 && n != 1.0 {
        c.print(&c.t("arrays.assoc.range"));
        return Ok(());
    }
    A::set_array_assoc(&mut c.st().array_assoc, n == 1.0);
    c.print(&c.t(if n == 1.0 { "arrays.assoc.on" } else { "arrays.assoc.off" }));
    Ok(())
}

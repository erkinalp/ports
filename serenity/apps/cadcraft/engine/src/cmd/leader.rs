//! LEADER (LEAD) of CadCraft 0.16.0 (`leader-cmd.js`, MW.1204): click the arrowhead's tip, the bends and the last point,
//! Enter; then the note (Enter again = no note). Options before the note: Format (arrow or none, straight or spline)
//! and Undo (the last point).
//!
//! The object is a multileader with no landing and no style, marked `legacy` (the drawing code reads `curve` and the
//! arrowhead from it, [`cc_cad_geom::leader`]). The note sits beside the last point, on the side the last segment runs
//! toward. Sizes come from the current dimension style, as a dimension takes them.
//!
//! Not here: the reference hands the note to the multileader text editor (`mleaderHooks.words`); this port asks for the
//! words on the command line, as MLEADER does.

use std::rc::Rc;

use cc_cad::entity::{Entity, Geo, Mleader, Obj, num};
use cc_cad::js;
use cc_geom::P2;
use serde_json::Value;

use crate::cmd::draw::ent_of_kind;
use crate::cmd::draw2::text_words;
use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::Def;

/// `doc.current.dim[k] || d` (a missing, zero or NaN value takes the default)
fn dim_or(c: &Ctx, k: &str, d: f64) -> f64 {
    js::or(c.doc().current.dim.get(k).and_then(Value::as_f64), d)
}

/// The leader the points make so far (`make`): `s` is the note.
pub fn make_leader(c: &Ctx, list: &[P2], s: &str, arrow: bool, spline: bool) -> Option<Entity> {
    let last = *list.last()?;
    let prev = list.get(list.len().wrapping_sub(2)).copied().unwrap_or(last);
    let k = dim_or(c, "scale", 1.0);
    let gap = c.doc().current.dim.get("gap").and_then(Value::as_f64).unwrap_or(0.625);
    let mut st = Obj::new();
    st.insert("asz".into(), num(dim_or(c, "asz", 2.5) * k));
    st.insert("dogleg".into(), num(0.0));
    st.insert("gap".into(), num(gap * k));
    if !arrow {
        st.insert("arrow".into(), Value::String("NONE".into()));
    }
    let geo = Geo::Mleader(Mleader {
        pts: list.to_vec(),
        dir: Some(if last.x >= prev.x { 1.0 } else { -1.0 }),
        s: Some(s.to_string()),
        h: Some(dim_or(c, "txt", 2.5) * k),
        ww: None,
        ls: None,
        st: Some(st),
    });
    let mut e = ent_of_kind(c, geo, Some("leader"));
    e.extra.insert("legacy".into(), Value::Bool(true));
    if spline {
        e.extra.insert("curve".into(), Value::Bool(true));
    }
    Some(e)
}

pub async fn leader(c: Ctx) -> R {
    let [mut arrow, mut spline] = c.st().memo.leader_fmt.unwrap_or([true, false]);
    let mut pts: Vec<P2> = Vec::new();
    loop {
        let first = pts.is_empty();
        {
            let (list, cc) = (pts.clone(), c.clone());
            let (a, sp) = (arrow, spline);
            c.preview(Some(Rc::new(move |_, cur| {
                if list.is_empty() {
                    return Vec::new();
                }
                let mut l = list.clone();
                l.push(cur);
                make_leader(&cc, &l, "", a, sp).into_iter().collect()
            })));
        }
        let mut options = vec![c.opt("F", &c.t("cmd.leader.format"))];
        if !first {
            options.push(c.opt("U", &c.t("cmd.leader.undo")));
        }
        let r = c
            .point(
                c.t(if first { "cmd.leader.tip" } else { "cmd.leader.next" }),
                Opts { base: pts.last().copied(), none: pts.len() >= 2, options, ..Opts::default() },
            )
            .await;
        c.preview(None);
        match r? {
            Reply::Null => break,
            Reply::Opt(o) if o == "U" => {
                pts.pop();
            }
            Reply::Opt(o) if o == "F" => {
                let d = Def::Str(if arrow { "A" } else { "N" }.into());
                let a = c.string(c.t("cmd.leader.arrow"), Opts { default: Some(d), ..Opts::default() }).await?;
                if let Reply::Str(s) = a {
                    match js::trim(&s).to_uppercase().chars().next() {
                        Some('A') => arrow = true,
                        Some('N') => arrow = false,
                        _ => {}
                    }
                }
                let d = Def::Str(if spline { "S" } else { "T" }.into());
                let l = c.string(c.t("cmd.leader.line"), Opts { default: Some(d), ..Opts::default() }).await?;
                if let Reply::Str(s) = l {
                    match js::trim(&s).to_uppercase().chars().next() {
                        Some('S') => spline = true,
                        Some('T') => spline = false,
                        _ => {}
                    }
                }
                c.st().memo.leader_fmt = Some([arrow, spline]);
            }
            Reply::Point(p, _) => {
                if let Some(q) = pts.last()
                    && js::hypot(p.x - q.x, p.y - q.y) < 1e-12
                {
                    c.print(&c.t("cmd.leader.same"));
                    continue;
                }
                pts.push(p);
            }
            _ => break,
        }
    }
    c.st().memo.leader_fmt = Some([arrow, spline]);
    if pts.len() < 2 {
        c.print(&c.t("cmd.leader.few"));
        return Ok(());
    }
    let Some(mut e) = make_leader(&c, &pts, "", arrow, spline) else { return Ok(()) };
    let s = text_words(&c).await?.unwrap_or_default();
    if let Geo::Mleader(l) = &mut e.geo {
        l.s = Some(s.clone());
    }
    c.add(e)?;
    c.print(&c.t(if js::trim(&s).is_empty() { "cmd.leader.nonote" } else { "cmd.leader.done" }));
    Ok(())
}

/// MLEADERSTYLE (MLS): this port has no style manager window, so the command lists the styles on the command line, as
/// the reference does when the host has none (`mleaderstyle-cmd.js`): the name, "(Current)" on the current one, and how
/// many multileaders use it.
pub async fn mleaderstyle(c: Ctx) -> R {
    let rows = cc_cad_geom::mleaderstyle::list_styles(&c.doc());
    for r in rows {
        let cur = if r.current { format!(" ({})", c.t("mls.current")) } else { String::new() };
        c.print(&format!("{}{} \u{2013} {}", r.name, cur, c.tv("mls.uses", &[("n", r.uses.to_string())])));
    }
    Ok(())
}

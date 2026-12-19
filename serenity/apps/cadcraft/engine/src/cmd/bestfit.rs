//! BESTFIT (commands.js, MW.853, CadCraft 0.15.0): move objects onto surveyed points by a best fit over any number of
//! point pairs ([`cc_cad_geom::bestfit`]), each pair's residual shown before anything moves.
//!
//! The reference's table beside the drawing (`host.bestFit`, align-ui.js) is the window's and is not here.

use std::rc::Rc;

use cc_cad::entity::Entity;
use cc_cad_geom::bestfit::{Fit, FitError, Method, Pair, affine_exact, best_fit, same_point};
use cc_cad_geom::geom::deg;
use cc_cad_geom::tx::tx_entity;
use cc_cad_geom::units::decimals;
use cc_geom::P2;

use crate::cmd::inquiry::type_name;
use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::Def;

/// Objects the preview moves at most.
const PREVIEW_MAX: usize = 2000;

/// Any run of digits: a pair's number (checked against the number of pairs afterwards).
fn pair_number(s: &str) -> Option<f64> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| cc_cad::js::str_to_number(s))
}

/// The objects an affine fit cannot keep exact, as "1 × Circle, 2 × Text"; None when all can.
fn inexact(c: &Ctx, list: &[Entity]) -> Option<String> {
    let mut kinds: Vec<(String, usize)> = Vec::new();
    let mut n = 0usize;
    for e in list.iter().filter(|e| !affine_exact(e)) {
        let curved = e.typ() == "poly" && !e.get("ext").is_some_and(|v| cc_cad::js::truthy(Some(v)));
        let name = if curved { c.t("cmd.bestfit.curvedpoly") } else { type_name(c, e) };
        match kinds.iter_mut().find(|k| k.0 == name) {
            Some(k) => k.1 = k.1.saturating_add(1),
            None => kinds.push((name, 1)),
        }
        n = n.saturating_add(1);
    }
    if n == 0 {
        return None;
    }
    let list = kinds.iter().map(|(k, v)| format!("{v} × {k}")).collect::<Vec<_>>().join(", ");
    Some(c.tv("cmd.bestfit.refuse", &[("n", n.to_string()), ("kinds", list)]))
}

/// `fitState`: the fit as printed lines, and the matrix to apply when it can be.
fn fit_lines(c: &Ctx, src: &[Entity], method: Method, total: usize, fit: &Result<Fit, FitError>) -> (Vec<String>, Option<[f64; 6]>) {
    let fit = match fit {
        Ok(f) => f,
        Err(e) => return (vec![c.t(&format!("cmd.bestfit.err.{}", e.key()))], None),
    };
    let affine = method == Method::Affine;
    let scale = if affine {
        c.tv("cmd.bestfit.scalexy", &[("x", decimals(fit.scale_x, 8)), ("y", decimals(fit.scale_y, 8))])
    } else {
        decimals(fit.scale_x, 8)
    };
    let name = match method {
        Method::Affine => "cmd.bestfit.method.affine",
        Method::Unit => "cmd.bestfit.method.unit",
        Method::Helmert => "cmd.bestfit.method.helmert",
    };
    let mut lines = vec![
        c.tv("cmd.bestfit.head", &[("method", c.t(name)), ("used", fit.count.to_string()), ("total", total.to_string())]),
        c.tv("cmd.bestfit.scale", &[("scale", scale)]),
        c.tv("cmd.bestfit.rotation", &[("angle", format!("{}°", decimals(deg(fit.rotation), 6)))]),
    ];
    if affine {
        lines.push(c.tv("cmd.bestfit.shear", &[("angle", format!("{}°", decimals(deg(fit.shear), 6)))]));
    }
    for (i, r) in fit.residuals.iter().enumerate() {
        let key = if r.used { "cmd.bestfit.pair" } else { "cmd.bestfit.pair.out" };
        lines.push(c.tv(
            key,
            &[("n", i.saturating_add(1).to_string()), ("d", decimals(r.d, 4)), ("dx", decimals(r.dx, 4)), ("dy", decimals(r.dy, 4))],
        ));
    }
    lines.push(c.tv("cmd.bestfit.rms", &[("rms", decimals(fit.rms, 4))]));
    let refusal = if affine { inexact(c, src) } else { None };
    let matrix = refusal.is_none().then_some(fit.matrix);
    lines.extend(refusal);
    (lines, matrix)
}

/// The picked objects follow the fit known so far (None: they stay).
fn follow(c: &Ctx, src: &Rc<Vec<Entity>>, m: Option<[f64; 6]>) {
    match m {
        Some(m) => {
            let src = Rc::clone(src);
            c.preview(Some(Rc::new(move |_, _| src.iter().take(PREVIEW_MAX).map(|e| tx_entity(e, &m)).collect())));
        }
        None => c.preview(None),
    }
}

pub async fn bestfit(c: Ctx) -> R {
    let ids = c.select(None, false).await?;
    if ids.is_empty() {
        return Ok(());
    }
    let src: Rc<Vec<Entity>> = Rc::new({
        let d = c.doc();
        ids.0.iter().filter_map(|id| d.get(*id).cloned()).collect()
    });
    let mut pairs: Vec<Pair> = Vec::new();
    loop {
        let i = pairs.len();
        let prompt = c.tv("cmd.bestfit.source", &[("n", i.saturating_add(1).to_string())]);
        let Reply::Point(s, _) = c.point(prompt, Opts { none: true, ..Opts::default() }).await? else {
            if i >= 2 {
                break;
            }
            if i == 0 {
                return Ok(());
            }
            c.print(&c.t("cmd.bestfit.two"));
            continue;
        };
        if let Some(twin) = pairs.iter().position(|p| same_point(p.s, s)) {
            c.print(&c.tv("cmd.bestfit.same", &[("n", twin.saturating_add(1).to_string())]));
            continue;
        }
        c.preview(None);
        let prompt = c.tv("cmd.bestfit.dest", &[("n", i.saturating_add(1).to_string())]);
        let d: P2 = c.must_point(prompt, Opts { base: Some(s), ..Opts::default() }).await?;
        pairs.push(Pair { s, d });
        follow(&c, &src, best_fit(&pairs, Method::Helmert, &[]).ok().map(|f| f.matrix));
    }
    let mut used = vec![true; pairs.len()];
    loop {
        let (affine, unit) = {
            let st = c.st();
            (st.memo.fit_affine, st.memo.fit_unit)
        };
        let method = match (affine, unit) {
            (true, _) => Method::Affine,
            (false, true) => Method::Unit,
            (false, false) => Method::Helmert,
        };
        let fit = best_fit(&pairs, method, &used);
        let (lines, matrix) = fit_lines(&c, &src, method, pairs.len(), &fit);
        for line in &lines {
            c.print(line);
        }
        follow(&c, &src, matrix);
        // the question, until it has an answer: a number that is no pair's is asked again, the fit not repeated
        let answer = loop {
            let options = vec![c.opt("A", "Apply"), c.opt("E", "mEthod"), c.opt("H", "Holdscale"), c.opt("C", "Cancel")];
            let opts = Opts { options, default: Some(Def::Str("A".into())), accept: Some(pair_number), ..Opts::default() };
            match c.keyword(c.t("cmd.bestfit.ask"), opts).await? {
                Reply::Typed(v) => {
                    let number = cc_cad::js::num_to_string(v);
                    if let Some((_, u)) = (1..=pairs.len()).zip(used.iter_mut()).find(|(k, _)| k.to_string() == number) {
                        *u = !*u;
                        break String::new();
                    }
                    c.print(&c.t("cmd.invalid.keyword"));
                }
                Reply::Opt(k) | Reply::Str(k) if !k.is_empty() => break k,
                _ => break "A".into(),
            }
        };
        match answer.as_str() {
            "E" => {
                let mut st = c.st();
                st.memo.fit_affine = !st.memo.fit_affine;
            }
            "H" if method == Method::Affine => c.print(&c.t("cmd.bestfit.hold.affine")),
            "H" => {
                let mut st = c.st();
                st.memo.fit_unit = !st.memo.fit_unit;
            }
            "C" => {
                c.print(&c.t("cmd.bestfit.cancelled"));
                return Ok(());
            }
            // a left-out pair; or Apply with nothing to apply: the reason is printed again above the next question
            _ => {
                if let (Some(m), "A") = (matrix, answer.as_str()) {
                    c.preview(None);
                    let ids: Vec<u64> = src.iter().filter_map(|e| e.id).collect();
                    crate::cmd::modify::apply(&c, &ids, &m, false)?;
                    let objects = c.tv("cmd.n.objects", &[("n", src.len().to_string())]);
                    c.print(&c.tv("cmd.bestfit.done", &[("objects", objects)]));
                    return Ok(());
                }
            }
        }
    }
}

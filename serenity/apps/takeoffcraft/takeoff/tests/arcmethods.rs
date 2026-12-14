//! The "Ten arc methods" section of TakeoffCraft 0.14.0's `tests/bin/test-takeoffcraft.mjs` (0.9 FX.137:
//! arcmethods.js over lib/arcs), ported: every method draws the quarter circle, the refusals, a mirrored sheet,
//! preview/click, typed values on a calibrated sheet and the arc words.

use cc_takeoff::arcmethods::{METHOD_ORDER, TypedCtx, asks, click_value, finish, handedness, next_role, preview, typed_value};
use cc_takeoff::arcs::In;
use cc_takeoff::geom::{P, dist, seg_length};
use std::f64::consts::PI;

fn pt(x: f64, y: f64) -> P {
    P::new(x, y)
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}
fn sp(v: &[(f64, f64)]) -> Vec<In> {
    v.iter().map(|(x, y)| In::P(pt(*x, *y))).collect()
}
fn sn(v: &[f64]) -> Vec<In> {
    v.iter().map(|x| In::N(*x)).collect()
}
struct Res {
    end: P,
    b: f64,
    len: f64,
}
fn run(id: &str, got: &[In], last: P, sg: f64) -> Result<Res, &'static str> {
    let s = finish(id, last, got, sg)?;
    Ok(Res { end: s.end, b: s.b, len: seg_length(&last, &s.end, s.b) })
}

#[test]
fn quarter_circle_by_every_method() {
    assert_eq!(METHOD_ORDER.len(), 10, "ten methods offered");
    let o = pt(0.0, 0.0);
    let last = pt(10.0, 0.0);
    let top = pt(0.0, 10.0);
    let q = |len: f64| near(len, 10.0 * PI / 2.0);
    let cases: Vec<(&str, Vec<In>)> = vec![
        ("3P", sp(&[(10.0 / 2f64.sqrt(), 10.0 / 2f64.sqrt()), (0.0, 10.0)])),
        ("SCE", vec![In::P(o), In::P(pt(0.0, 50.0))]),
        ("SCA", vec![In::P(o), In::N(PI / 2.0)]),
        ("SCL", vec![In::P(o), In::N(10.0 * 2f64.sqrt())]),
        ("SEA", sp(&[(0.0, 10.0)]).into_iter().chain(sn(&[PI / 2.0])).collect()),
        ("SED", sp(&[(0.0, 10.0)]).into_iter().chain(sn(&[PI / 2.0])).collect()),
        ("SER", sp(&[(0.0, 10.0)]).into_iter().chain(sn(&[10.0])).collect()),
        ("CSE", vec![In::P(o), In::P(pt(0.0, 50.0))]),
        ("CSA", vec![In::P(o), In::N(PI / 2.0)]),
        ("CSL", vec![In::P(o), In::N(10.0 * 2f64.sqrt())]),
    ];
    for (id, got) in &cases {
        let r = run(id, got, last, 1.0).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(near(r.end.x, 0.0) && near(r.end.y, 10.0), "{id}: ends at (0,10)");
        assert!(q(r.len), "{id}: length r·θ");
        assert!(near(r.b, (PI / 8.0).tan()), "{id}: stored as bulge tan(θ/4)");
    }
    let _ = top;
    assert_eq!(asks("CSA"), vec!["center", "angle"]);
    assert_eq!(next_role("SEA", 1), Some("angle"));
    assert_eq!(next_role("SEA", 2), None);
}

#[test]
fn negative_and_refusals() {
    let o = pt(0.0, 0.0);
    let last = pt(10.0, 0.0);
    let top = pt(0.0, 10.0);
    let q = |len: f64| near(len, 10.0 * PI / 2.0);
    let r = run("SCA", &[In::P(o), In::N(-PI / 2.0)], last, 1.0).unwrap();
    assert!(near(r.end.x, 0.0) && near(r.end.y, -10.0) && r.b < 0.0 && q(r.len));
    let r = run("SER", &[In::P(top), In::N(-10.0)], last, 1.0).unwrap();
    assert!(near(r.len, 15.0 * PI) && r.b > 1.0);
    let r = run("SCL", &[In::P(o), In::N(-10.0 * 2f64.sqrt())], last, 1.0).unwrap();
    assert!(near(r.end.y, -10.0) && r.b < 0.0);
    let r = run("SED", &[In::P(pt(0.0, -10.0)), In::N(-PI / 2.0)], last, 1.0).unwrap();
    assert!(near(r.end.x, 0.0) && near(r.end.y, -10.0) && r.b < 0.0);
    assert_eq!(run("SCE", &[In::P(last), In::P(top)], last, 1.0).err(), Some("same"));
    assert_eq!(run("SCA", &[In::P(o), In::N(0.0)], last, 1.0).err(), Some("angle"));
    assert_eq!(run("SCA", &[In::P(o), In::N(2.0 * PI)], last, 1.0).err(), Some("same"));
    assert_eq!(run("SCL", &[In::P(o), In::N(25.0)], last, 1.0).err(), Some("chord"));
    assert_eq!(run("SER", &[In::P(top), In::N(5.0)], last, 1.0).err(), Some("radius"));
    assert_eq!(run("SED", &[In::P(pt(20.0, 0.0)), In::N(0.0)], last, 1.0).err(), Some("direction"));
    assert_eq!(run("3P", &[In::P(pt(20.0, 0.0)), In::P(pt(30.0, 0.0))], last, 1.0).err(), Some("line"));
    assert_eq!(finish("SCA", last, &[In::P(o)], 1.0).err(), Some("incomplete"));
}

#[test]
fn mirrored_sheet_and_preview() {
    let o = pt(0.0, 0.0);
    let last = pt(10.0, 0.0);
    let y_up = [1.0, 0.0, 0.0, 1.0];
    let y_down = [1.0, 0.0, 0.0, -1.0];
    assert_eq!(handedness(&y_down), 1.0);
    assert_eq!(handedness(&y_up), -1.0);
    let r = run("SCA", &[In::P(o), In::N(PI / 2.0)], last, -1.0).unwrap();
    assert!(near(r.end.x, 0.0) && near(r.end.y, -10.0) && r.b < 0.0 && near(r.len, 10.0 * PI / 2.0));
    let cur = pt(-3.0, 40.0);
    let pv = preview("SCA", last, &[In::P(o)], cur, 1.0).unwrap();
    let val = click_value("SCA", last, &[In::P(o)], cur, 1.0);
    let fin = finish("SCA", last, &[In::P(o), val], 1.0).unwrap();
    assert!(near(pv.b, fin.b) && near(pv.end.x, fin.end.x) && near(pv.end.y, fin.end.y));
    assert!(preview("SCA", last, &[], cur, 1.0).is_none());
    assert!(near(click_value("SER", last, &[In::P(pt(0.0, 10.0))], pt(10.0, 5.0), 1.0).number(), 5.0));
    match click_value("SCE", last, &[], cur, 1.0) {
        In::P(p) => assert_eq!(p, cur),
        _ => panic!("a point step takes the click as the point"),
    }
}

#[test]
fn typed_values_and_end_to_end() {
    let ctx = TypedCtx { ft_per_unit: 0.1, linear: [1.0, 0.0, 0.0, -1.0] };
    assert!(near(typed_value("angle", "90", &ctx).unwrap(), PI / 2.0));
    assert!(near(typed_value("angle", "-45°", &ctx).unwrap(), -PI / 4.0));
    assert!(near(typed_value("angle", "30 deg", &ctx).unwrap(), PI / 6.0));
    assert!(near(typed_value("angle", "−90", &ctx).unwrap(), -PI / 2.0));
    assert_eq!(typed_value("angle", "abc", &ctx).err(), Some("arc.err.num"));
    assert!(near(typed_value("radius", "5'", &ctx).unwrap(), 50.0));
    assert!(near(typed_value("length", "12'6\"", &ctx).unwrap(), 125.0));
    assert!(near(typed_value("radius", "3 m", &ctx).unwrap(), 3.0 / 0.3048 / 0.1));
    assert!(near(typed_value("length", "-30\"", &ctx).unwrap(), -25.0));
    let ctx25 = TypedCtx { ft_per_unit: 0.25, linear: [1.0, 0.0, 0.0, -1.0] };
    assert!(near(typed_value("radius", "5", &ctx25).unwrap(), 20.0));
    let noscale = TypedCtx { ft_per_unit: 0.0, linear: [1.0, 0.0, 0.0, -1.0] };
    assert_eq!(typed_value("radius", "5'", &noscale).err(), Some("typein.err.noscale"));
    assert_eq!(typed_value("radius", "0", &ctx).err(), Some("typein.err.read"));
    assert!(near(typed_value("direction", "90", &ctx).unwrap(), PI / 2.0));
    assert!(near(typed_value("direction", "0", &ctx).unwrap(), 0.0));
    let y_up = TypedCtx { ft_per_unit: 1.0, linear: [1.0, 0.0, 0.0, 1.0] };
    assert!(near(typed_value("direction", "90", &y_up).unwrap(), PI / 2.0));

    let k = ctx.ft_per_unit;
    let last = pt(0.0, 0.0);
    let r = run("SER", &[In::P(pt(100.0, 0.0)), In::N(typed_value("radius", "5'", &ctx).unwrap())], last, 1.0).unwrap();
    assert!(near(r.len * k, 5.0 * PI));
    let r = run("SCL", &[In::P(pt(0.0, 0.0)), In::N(typed_value("length", "14'1 1/8\"", &ctx).unwrap())], pt(100.0, 0.0), 1.0).unwrap();
    assert!(near(dist(&pt(100.0, 0.0), &r.end) * k, 14.0 + 1.125 / 12.0));
    let r = run("SCL", &[In::P(pt(0.0, 0.0)), In::N(2f64.sqrt() * 100.0)], pt(100.0, 0.0), 1.0).unwrap();
    assert!(near(r.len * k, 5.0 * PI) && near(dist(&pt(100.0, 0.0), &r.end) * k, 10.0 * 2f64.sqrt()));

    // the words
    for k in ["arc.method", "arc.method.title", "arc.on.method"] {
        assert!(cc_takeoff::i18n::has(k), "missing {k}");
    }
    for id in METHOD_ORDER {
        let low = id.to_ascii_lowercase();
        assert!(cc_takeoff::i18n::has(&format!("arc.m.{low}")), "missing arc.m.{low}");
        if id != "3P" {
            for role in asks(id) {
                assert!(cc_takeoff::i18n::has(&format!("arc.ask.{role}")), "missing arc.ask.{role}");
            }
        }
    }
    for x in ["center", "end", "angle", "length", "direction", "radius"] {
        assert!(cc_takeoff::i18n::has(&format!("arc.ask.{x}")));
    }
    for x in ["angle", "length", "direction", "radius"] {
        assert!(cc_takeoff::i18n::has(&format!("arc.type.{x}")));
    }
    for x in ["same", "line", "chord", "angle", "direction", "radius", "num", "incomplete"] {
        assert!(cc_takeoff::i18n::has(&format!("arc.err.{x}")));
    }
}

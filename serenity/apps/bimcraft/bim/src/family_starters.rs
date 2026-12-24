//! family-starters.js — the families BimCraft starts with (0.6 DC.114; the JavaScript 0.16.0
//! `app/family-starters.js` and its `app/opening-types.js` table). No DOM.
//!
//!   starterRecipe(key) → a family recipe (family-model.js format) for a starter door / window kind of
//!                        opening-types.js, or for a starter furniture / fixture family
//!   STARTER_KEYS       every starter family key, doors first, then windows, then furniture, then fixtures
//!   STARTER_FURNITURE  a table, a shelf unit, a base cabinet, a bed, a sofa, a wardrobe, a chair, a desk,
//!                      a sofa of modules (each with a visibility parameter)
//!   STARTER_FIXTURES   a water closet, a lavatory, a kitchen sink, a shower tray, a laundry tub and a bath tub,
//!                      each with its drain and water connectors
//!
//! The door and window recipes are model-openings.js `doorParts` / `windowParts` written as solids bound to
//! parameters: the same boxes, in the same order, with the same numbers (constants are written with JavaScript's
//! own digits). The 0.16.0 `opening-types.js` table has more kinds than the Rust `draw::openings` table (the
//! pivot, revolving and louvred doors, the tilt and turn, basement-egress and louvred windows, the roof window),
//! so the family module carries the whole table here and `readFamily` checks a hosted base against it.

use serde_json::{Map, Value as J};

use crate::draw::tr::t0;
use crate::family_model;
use crate::js;

const IN: f64 = 25.4;
const FRAME: f64 = 1.5 * IN;
const LEAF: f64 = 1.75 * IN;
const WFRAME: f64 = 2.0 * IN;
const WDEPTH: f64 = 4.5 * IN;
const GLASS: f64 = 6.0;
const POS: &str = "(Face > 0)";

/// One row of the 0.16.0 `opening-types.js` table (the fields `family-starters.js` and `readFamily` read).
#[derive(Clone, Debug, PartialEq)]
pub struct StarterOpening {
    pub key: &'static str,
    pub door: bool,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    pub leaves: u8,
    pub slide: bool,
    pub pocket: bool,
    pub garage: bool,
    pub bifold: bool,
    pub glazed: bool,
    pub barn: bool,
    pub sidelites: f64,
    pub res: bool,
    pub op: [&'static str; 2],
    pub part: &'static str,
    pub rail: bool,
    pub stile: bool,
    pub casement: bool,
    pub awning: bool,
    pub well: bool,
    pub tiltturn: bool,
    pub pivot: bool,
    pub revolving: bool,
    pub louvred: bool,
    pub roof: bool,
}

const fn door(key: &'static str, width: f64, height: f64, op: [&'static str; 2]) -> StarterOpening {
    StarterOpening {
        key,
        door: true,
        width,
        height,
        sill: 0.0,
        leaves: 0,
        slide: false,
        pocket: false,
        garage: false,
        bifold: false,
        glazed: false,
        barn: false,
        sidelites: 0.0,
        res: false,
        op,
        part: "",
        rail: false,
        stile: false,
        casement: false,
        awning: false,
        well: false,
        tiltturn: false,
        pivot: false,
        revolving: false,
        louvred: false,
        roof: false,
    }
}
const fn window(key: &'static str, width: f64, height: f64, sill: f64, part: &'static str) -> StarterOpening {
    StarterOpening {
        key,
        door: false,
        width,
        height,
        sill,
        leaves: 0,
        slide: false,
        pocket: false,
        garage: false,
        bifold: false,
        glazed: false,
        barn: false,
        sidelites: 0.0,
        res: false,
        op: ["", ""],
        part,
        rail: false,
        stile: false,
        casement: false,
        awning: false,
        well: false,
        tiltturn: false,
        pivot: false,
        revolving: false,
        louvred: false,
        roof: false,
    }
}

/// `DOOR_TYPES` (0.16.0 `opening-types.js`).
pub fn door_types() -> Vec<StarterOpening> {
    vec![
        StarterOpening { leaves: 1, ..door("door-single", 36.0 * IN, 80.0 * IN, ["SINGLE_SWING_LEFT", "SINGLE_SWING_RIGHT"]) },
        StarterOpening { leaves: 2, ..door("door-double", 60.0 * IN, 80.0 * IN, ["DOUBLE_DOOR_SINGLE_SWING", "DOUBLE_DOOR_SINGLE_SWING"]) },
        StarterOpening { slide: true, ..door("door-sliding", 72.0 * IN, 80.0 * IN, ["SLIDING_TO_LEFT", "SLIDING_TO_RIGHT"]) },
        StarterOpening { pocket: true, ..door("door-pocket", 32.0 * IN, 80.0 * IN, ["SLIDING_TO_LEFT", "SLIDING_TO_RIGHT"]) },
        StarterOpening { garage: true, ..door("door-garage", 16.0 * 12.0 * IN, 7.0 * 12.0 * IN, ["ROLLINGUP", "ROLLINGUP"]) },
        StarterOpening { bifold: true, res: true, ..door("door-bifold", 36.0 * IN, 80.0 * IN, ["FOLDING_TO_LEFT", "FOLDING_TO_RIGHT"]) },
        StarterOpening {
            leaves: 2,
            glazed: true,
            res: true,
            ..door("door-french", 60.0 * IN, 80.0 * IN, ["DOUBLE_DOOR_SINGLE_SWING", "DOUBLE_DOOR_SINGLE_SWING"])
        },
        StarterOpening { barn: true, res: true, ..door("door-barn", 36.0 * IN, 84.0 * IN, ["SLIDING_TO_LEFT", "SLIDING_TO_RIGHT"]) },
        StarterOpening {
            sidelites: 12.0 * IN,
            res: true,
            ..door("door-entry-sidelites", 60.0 * IN, 80.0 * IN, ["SINGLE_SWING_LEFT", "SINGLE_SWING_RIGHT"])
        },
        StarterOpening { leaves: 1, pivot: true, ..door("door-pivot", 48.0 * IN, 90.0 * IN, ["SINGLE_SWING_LEFT", "SINGLE_SWING_RIGHT"]) },
        StarterOpening { revolving: true, ..door("door-revolving", 84.0 * IN, 90.0 * IN, ["REVOLVING", "REVOLVING"]) },
        StarterOpening {
            leaves: 1,
            louvred: true,
            ..door("door-louvred", 36.0 * IN, 80.0 * IN, ["SINGLE_SWING_LEFT", "SINGLE_SWING_RIGHT"])
        },
    ]
}

/// `WINDOW_TYPES` (0.16.0 `opening-types.js`).
pub fn window_types() -> Vec<StarterOpening> {
    vec![
        window("win-fixed", 48.0 * IN, 48.0 * IN, 32.0 * IN, "SINGLE_PANEL"),
        StarterOpening { rail: true, ..window("win-single-hung", 36.0 * IN, 48.0 * IN, 32.0 * IN, "DOUBLE_PANEL_HORIZONTAL") },
        StarterOpening { rail: true, ..window("win-double-hung", 36.0 * IN, 60.0 * IN, 20.0 * IN, "DOUBLE_PANEL_HORIZONTAL") },
        StarterOpening { casement: true, ..window("win-casement", 30.0 * IN, 48.0 * IN, 32.0 * IN, "SINGLE_PANEL") },
        StarterOpening { stile: true, ..window("win-slider", 60.0 * IN, 48.0 * IN, 32.0 * IN, "DOUBLE_PANEL_VERTICAL") },
        StarterOpening { awning: true, res: true, ..window("win-awning", 36.0 * IN, 24.0 * IN, 56.0 * IN, "SINGLE_PANEL") },
        StarterOpening { res: true, ..window("win-picture", 72.0 * IN, 60.0 * IN, 20.0 * IN, "SINGLE_PANEL") },
        StarterOpening {
            casement: true,
            well: true,
            res: true,
            ..window("win-basement-egress", 36.0 * IN, 48.0 * IN, 36.0 * IN, "SINGLE_PANEL")
        },
        StarterOpening { res: true, ..window("win-transom", 36.0 * IN, 12.0 * IN, 82.0 * IN, "SINGLE_PANEL") },
        StarterOpening { casement: true, tiltturn: true, ..window("win-tiltturn", 36.0 * IN, 48.0 * IN, 32.0 * IN, "SINGLE_PANEL") },
        StarterOpening { louvred: true, ..window("win-louvred", 36.0 * IN, 36.0 * IN, 44.0 * IN, "SINGLE_PANEL") },
    ]
}

/// `ROOF_WINDOW` (0.14 MW.221): a window in a roof face; not in `WINDOW_TYPES`.
pub fn roof_window() -> StarterOpening {
    StarterOpening { roof: true, ..window("win-roof", 32.0 * IN, 48.0 * IN, 0.0, "SINGLE_PANEL") }
}

/// `openingType(key)` over the 0.16.0 table.
pub fn starter_opening(key: &str) -> Option<StarterOpening> {
    door_types().into_iter().chain(window_types()).find(|x| x.key == key).or_else(|| (key == "win-roof").then(roof_window))
}

/// `openingType(key)?.kind` ('door' | 'window').
pub fn opening_kind(key: &str) -> Option<&'static str> {
    starter_opening(key).map(|t| if t.door { "door" } else { "window" })
}

/// `openingTypeName(type)`.
pub fn opening_type_name(t: &StarterOpening) -> String {
    t0(&format!("{}{}", if t.res { "res.ot." } else { "model.ot." }, t.key))
}

// ---- the tiny expression builder: numbers fold as JavaScript would, names stay names ----
#[derive(Clone, Debug)]
enum Ex {
    N(f64),
    S(String),
}
impl From<f64> for Ex {
    fn from(x: f64) -> Ex {
        Ex::N(x)
    }
}
impl From<&str> for Ex {
    fn from(s: &str) -> Ex {
        Ex::S(s.to_string())
    }
}
fn num_j(x: f64) -> J {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 9.0e15 { J::from(x as i64) } else { js::jn(x) }
}
impl Ex {
    fn as_j(&self) -> J {
        match self {
            Ex::N(x) => num_j(*x),
            Ex::S(s) => J::String(s.clone()),
        }
    }
}
fn ex(x: &Ex) -> String {
    match x {
        Ex::N(n) => js::num_str(*n),
        Ex::S(s) => s.clone(),
    }
}
fn add(a: &Ex, b: &Ex) -> Ex {
    match (a, b) {
        (Ex::N(x), Ex::N(y)) => Ex::N(x + y),
        _ => Ex::S(format!("({} + {})", ex(a), ex(b))),
    }
}
fn sub(a: &Ex, b: &Ex) -> Ex {
    match (a, b) {
        (Ex::N(x), Ex::N(y)) => Ex::N(x - y),
        _ => Ex::S(format!("({} - {})", ex(a), ex(b))),
    }
}
fn mul(a: &Ex, b: &Ex) -> Ex {
    match (a, b) {
        (Ex::N(x), Ex::N(y)) => Ex::N(x * y),
        _ => Ex::S(format!("({} * {})", ex(a), ex(b))),
    }
}
fn div(a: &Ex, b: &Ex) -> Ex {
    match (a, b) {
        (Ex::N(x), Ex::N(y)) => Ex::N(x / y),
        _ => Ex::S(format!("({} / {})", ex(a), ex(b))),
    }
}
fn neg(a: &Ex) -> Ex {
    match a {
        Ex::N(x) => Ex::N(-x),
        Ex::S(s) => Ex::S(format!("(-{})", s)),
    }
}
fn min(args: &[Ex]) -> Ex {
    Ex::S(format!("min({})", args.iter().map(ex).collect::<Vec<_>>().join(", ")))
}
fn max(args: &[Ex]) -> Ex {
    Ex::S(format!("max({})", args.iter().map(ex).collect::<Vec<_>>().join(", ")))
}
fn iff(c: &str, a: &Ex, b: &Ex) -> Ex {
    Ex::S(format!("if({}, {}, {})", c, ex(a), ex(b)))
}

fn obj(pairs: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
fn param(key: &str, kind: &str, value: J) -> J {
    obj(vec![("key", J::String(key.into())), ("kind", J::String(kind.into())), ("value", value)])
}
fn p_num(key: &str, kind: &str, value: f64) -> J {
    param(key, kind, num_j(value))
}
fn p_expr(key: &str, kind: &str, formula: Ex) -> J {
    obj(vec![("key", J::String(key.into())), ("kind", J::String(kind.into())), ("value", num_j(0.0)), ("formula", formula.as_j())])
}
fn p_yesno(key: &str, value: i64, instance: bool) -> J {
    let mut m = obj(vec![("key", J::String(key.into())), ("kind", J::String("yesno".into())), ("value", num_j(value as f64))]);
    if instance && let J::Object(o) = &mut m {
        o.insert("instance".into(), J::Bool(true));
    }
    m
}
fn p_number(key: &str, value: f64, instance: bool) -> J {
    let mut m = obj(vec![("key", J::String(key.into())), ("kind", J::String("number".into())), ("value", num_j(value))]);
    if instance && let J::Object(o) = &mut m {
        o.insert("instance".into(), J::Bool(true));
    }
    m
}

/// A door recipe's `{ params, solids }`.
fn door_recipe(t: &StarterOpening) -> (Vec<J>, Vec<J>) {
    let (w, h, th) = ("Width", "Height", "WallThickness");
    let mut params = vec![
        p_num("Width", "length", t.width),
        p_num("Height", "length", t.height),
        p_expr("Frame", "length", min(&[Ex::N(FRAME), div(&w.into(), &6.0.into())])),
        p_expr("Inner", "length", sub(&w.into(), &mul(&2.0.into(), &"Frame".into()))),
        p_expr("Top", "length", sub(&h.into(), &"Frame".into())),
    ];
    let f: Ex = "Frame".into();
    let inner: Ex = "Inner".into();
    let top: Ex = "Top".into();
    let mut solids: Vec<J> = Vec::new();
    let mut box_ = |solids: &mut Vec<J>, x0: Ex, y0: Ex, z0: Ex, x1: Ex, y1: Ex, z1: Ex, style: &str| {
        solids.push(obj(vec![
            ("id", J::String(format!("s{}", solids.len() + 1))),
            ("op", J::String("box".into())),
            ("x0", J::String(ex(&x0))),
            ("y0", J::String(ex(&y0))),
            ("z0", J::String(ex(&z0))),
            ("x1", J::String(ex(&x1))),
            ("y1", J::String(ex(&y1))),
            ("z1", J::String(ex(&z1))),
            ("style", J::String(style.into())),
        ]));
    };
    let y0 = div(&neg(&th.into()), &2.0.into());
    let y1 = div(&th.into(), &2.0.into());
    box_(&mut solids, 0.0.into(), y0.clone(), 0.0.into(), f.clone(), y1.clone(), h.into(), "frame");
    box_(&mut solids, sub(&w.into(), &f), y0.clone(), 0.0.into(), w.into(), y1.clone(), h.into(), "frame");
    box_(&mut solids, f.clone(), y0.clone(), sub(&h.into(), &f), sub(&w.into(), &f), y1.clone(), h.into(), "frame");
    let ly0 = iff(POS, &sub(&y1, &LEAF.into()), &y0);
    let ly1 = iff(POS, &y1, &add(&y0, &LEAF.into()));
    if t.garage {
        box_(&mut solids, f.clone(), (-LEAF / 2.0).into(), 0.0.into(), sub(&w.into(), &f), (LEAF / 2.0).into(), top.clone(), "garage");
    } else if t.pivot {
        box_(
            &mut solids,
            f.clone(),
            (-LEAF / 2.0).into(),
            0.0.into(),
            sub(&w.into(), &f),
            (LEAF / 2.0).into(),
            sub(&top, &3.0.into()),
            "leaf",
        );
    } else if t.revolving {
        box_(&mut solids, f.clone(), (-LEAF / 2.0).into(), 0.0.into(), sub(&w.into(), &f), (LEAF / 2.0).into(), top.clone(), "glass");
        box_(
            &mut solids,
            sub(&div(&w.into(), &2.0.into()), &(LEAF / 2.0).into()),
            div(&neg(&w.into()), &2.0.into()),
            0.0.into(),
            add(&div(&w.into(), &2.0.into()), &(LEAF / 2.0).into()),
            div(&w.into(), &2.0.into()),
            top.clone(),
            "glass",
        );
    } else if t.slide {
        params.push(p_expr("Half", "length", add(&div(&inner, &2.0.into()), &25.0.into())));
        let half: Ex = "Half".into();
        box_(&mut solids, f.clone(), (-LEAF).into(), 0.0.into(), add(&f, &half), (0.0).into(), top.clone(), "glass");
        box_(&mut solids, sub(&sub(&w.into(), &f), &half), (0.0).into(), 0.0.into(), sub(&w.into(), &f), LEAF.into(), top.clone(), "glass");
        box_(&mut solids, f.clone(), (-LEAF).into(), 0.0.into(), add(&f, &40.0.into()), (0.0).into(), top.clone(), "leaf");
        box_(
            &mut solids,
            sub(&sub(&w.into(), &f), &40.0.into()),
            (0.0).into(),
            0.0.into(),
            sub(&w.into(), &f),
            LEAF.into(),
            top.clone(),
            "leaf",
        );
    } else if t.pocket || t.bifold {
        box_(&mut solids, f.clone(), (-LEAF / 2.0).into(), 0.0.into(), sub(&w.into(), &f), (LEAF / 2.0).into(), top.clone(), "leaf");
    } else if t.barn {
        let yb = iff(POS, &y1, &sub(&y0, &LEAF.into()));
        let yt = iff(POS, &add(&y1, &LEAF.into()), &y0);
        box_(
            &mut solids,
            (-50.0).into(),
            yb.clone(),
            0.0.into(),
            add(&w.into(), &50.0.into()),
            yt.clone(),
            add(&h.into(), &25.0.into()),
            "leaf",
        );
        box_(
            &mut solids,
            (-50.0).into(),
            iff(POS, &yt, &sub(&yb, &25.0.into())),
            add(&h.into(), &40.0.into()),
            mul(&2.0.into(), &w.into()),
            iff(POS, &add(&yt, &25.0.into()), &yb),
            add(&h.into(), &80.0.into()),
            "frame",
        );
    } else if t.sidelites > 0.0 {
        params.push(p_expr("Sidelite", "length", min(&[Ex::N(t.sidelites), div(&w.into(), &4.0.into())])));
        let sl: Ex = "Sidelite".into();
        box_(&mut solids, f.clone(), (-GLASS / 2.0).into(), 0.0.into(), add(&f, &sl), (GLASS / 2.0).into(), top.clone(), "glass");
        box_(
            &mut solids,
            sub(&sub(&w.into(), &f), &sl),
            (-GLASS / 2.0).into(),
            0.0.into(),
            sub(&w.into(), &f),
            (GLASS / 2.0).into(),
            top.clone(),
            "glass",
        );
        box_(&mut solids, add(&f, &sl), y0.clone(), 0.0.into(), add(&add(&f, &sl), &f), y1.clone(), top.clone(), "frame");
        box_(
            &mut solids,
            sub(&sub(&sub(&w.into(), &f), &sl), &f),
            y0.clone(),
            0.0.into(),
            sub(&sub(&w.into(), &f), &sl),
            y1.clone(),
            top.clone(),
            "frame",
        );
        box_(
            &mut solids,
            add(&add(&f, &sl), &f),
            ly0.clone(),
            0.0.into(),
            sub(&sub(&sub(&w.into(), &f), &sl), &f),
            ly1.clone(),
            sub(&top, &3.0.into()),
            "leaf",
        );
    } else if t.leaves == 2 {
        if t.glazed {
            let left: Ex = f.clone();
            let right_end = sub(&add(&f, &div(&inner, &2.0.into())), &2.0.into());
            let left2_start = add(&add(&f, &div(&inner, &2.0.into())), &2.0.into());
            let right: Ex = sub(&w.into(), &f);
            for (a, b) in [(&left, &right_end), (&left2_start, &right)] {
                let st: Ex = 100.0.into();
                box_(&mut solids, a.clone(), ly0.clone(), 0.0.into(), add(a, &st), ly1.clone(), sub(&top, &3.0.into()), "leaf");
                box_(&mut solids, sub(b, &st), ly0.clone(), 0.0.into(), b.clone(), ly1.clone(), sub(&top, &3.0.into()), "leaf");
                box_(&mut solids, add(a, &st), ly0.clone(), 0.0.into(), sub(b, &st), ly1.clone(), 200.0.into(), "leaf");
                box_(
                    &mut solids,
                    add(a, &st),
                    ly0.clone(),
                    sub(&sub(&top, &3.0.into()), &st),
                    sub(b, &st),
                    ly1.clone(),
                    sub(&top, &3.0.into()),
                    "leaf",
                );
                let mid = div(&add(&ly0, &ly1), &2.0.into());
                box_(
                    &mut solids,
                    add(a, &st),
                    sub(&mid, &(GLASS / 2.0).into()),
                    200.0.into(),
                    sub(b, &st),
                    add(&mid, &(GLASS / 2.0).into()),
                    sub(&sub(&top, &3.0.into()), &st),
                    "glass",
                );
            }
        } else {
            box_(
                &mut solids,
                f.clone(),
                ly0.clone(),
                0.0.into(),
                sub(&add(&f, &div(&inner, &2.0.into())), &2.0.into()),
                ly1.clone(),
                sub(&top, &3.0.into()),
                "leaf",
            );
            box_(
                &mut solids,
                add(&add(&f, &div(&inner, &2.0.into())), &2.0.into()),
                ly0.clone(),
                0.0.into(),
                sub(&w.into(), &f),
                ly1.clone(),
                sub(&top, &3.0.into()),
                "leaf",
            );
        }
    } else {
        box_(&mut solids, f.clone(), ly0.clone(), 0.0.into(), sub(&w.into(), &f), ly1.clone(), sub(&top, &3.0.into()), "leaf");
    }
    (params, solids)
}

/// A window recipe's `{ params, solids }`.
fn window_recipe(t: &StarterOpening) -> (Vec<J>, Vec<J>) {
    let (w, h, th) = ("Width", "Height", "WallThickness");
    let mut params = vec![
        p_num("Width", "length", t.width),
        p_num("Height", "length", t.height),
        p_expr("Frame", "length", min(&[Ex::N(WFRAME), div(&w.into(), &6.0.into()), div(&h.into(), &6.0.into())])),
        p_expr("Depth", "length", min(&[Ex::N(WDEPTH), th.into()])),
    ];
    let f: Ex = "Frame".into();
    let d: Ex = "Depth".into();
    params.push(p_expr("Y0", "length", iff(POS, &sub(&div(&th.into(), &2.0.into()), &d), &div(&neg(&th.into()), &2.0.into()))));
    params.push(p_expr("Y1", "length", add(&"Y0".into(), &d)));
    params.push(p_expr("GlassY", "length", div(&add(&"Y0".into(), &"Y1".into()), &2.0.into())));
    if t.tiltturn {
        params.push(p_yesno("RightHand", 0, false));
    }
    let y0: Ex = "Y0".into();
    let y1: Ex = "Y1".into();
    let gy: Ex = "GlassY".into();
    let mut solids: Vec<J> = Vec::new();
    let mut box_ = |solids: &mut Vec<J>, x0: Ex, by0: Ex, z0: Ex, x1: Ex, by1: Ex, z1: Ex, style: &str| {
        solids.push(obj(vec![
            ("id", J::String(format!("s{}", solids.len() + 1))),
            ("op", J::String("box".into())),
            ("x0", J::String(ex(&x0))),
            ("y0", J::String(ex(&by0))),
            ("z0", J::String(ex(&z0))),
            ("x1", J::String(ex(&x1))),
            ("y1", J::String(ex(&by1))),
            ("z1", J::String(ex(&z1))),
            ("style", J::String(style.into())),
        ]));
    };
    box_(&mut solids, 0.0.into(), y0.clone(), 0.0.into(), f.clone(), y1.clone(), h.into(), "frame");
    box_(&mut solids, sub(&w.into(), &f), y0.clone(), 0.0.into(), w.into(), y1.clone(), h.into(), "frame");
    box_(&mut solids, f.clone(), y0.clone(), 0.0.into(), sub(&w.into(), &f), y1.clone(), f.clone(), "frame");
    box_(&mut solids, f.clone(), y0.clone(), sub(&h.into(), &f), sub(&w.into(), &f), y1.clone(), h.into(), "frame");
    if t.rail {
        let m = div(&h.into(), &2.0.into());
        box_(
            &mut solids,
            f.clone(),
            add(&y0, &mul(&d, &0.15.into())),
            sub(&m, &div(&f, &2.0.into())),
            sub(&w.into(), &f),
            sub(&y1, &mul(&d, &0.15.into())),
            add(&m, &div(&f, &2.0.into())),
            "frame",
        );
    }
    if t.stile {
        let m = div(&w.into(), &2.0.into());
        box_(
            &mut solids,
            sub(&m, &div(&f, &2.0.into())),
            add(&y0, &mul(&d, &0.15.into())),
            f.clone(),
            add(&m, &div(&f, &2.0.into())),
            sub(&y1, &mul(&d, &0.15.into())),
            sub(&h.into(), &f),
            "frame",
        );
    }
    box_(
        &mut solids,
        f.clone(),
        sub(&gy, &(GLASS / 2.0).into()),
        f.clone(),
        sub(&w.into(), &f),
        add(&gy, &(GLASS / 2.0).into()),
        sub(&h.into(), &f),
        "glass",
    );
    if t.well {
        params.push(p_expr("WellWidth", "length", max(&[Ex::N(48.0 * IN), add(&w.into(), &(12.0 * IN).into())])));
        let ww: Ex = "WellWidth".into();
        let x0 = div(&sub(&w.into(), &ww), &2.0.into());
        let x1 = div(&add(&w.into(), &ww), &2.0.into());
        let near = div(&th.into(), &2.0.into());
        let far = add(&div(&th.into(), &2.0.into()), &(36.0 * IN).into());
        let bottom: Ex = (-6.0 * IN).into();
        let gauge: Ex = IN.into();
        let y_of = |v: &Ex| mul(&"Face".into(), v);
        let mut wall = |solids: &mut Vec<J>, a: Ex, b: Ex, c: Ex, e: Ex| {
            let lo = min(&[y_of(&b), y_of(&e)]);
            let hi = max(&[y_of(&b), y_of(&e)]);
            box_(solids, a, lo, bottom.clone(), c, hi, h.into(), "frame");
        };
        wall(&mut solids, sub(&x0, &gauge), near.clone(), x0.clone(), add(&far, &gauge));
        wall(&mut solids, x1.clone(), near.clone(), add(&x1, &gauge), add(&far, &gauge));
        wall(&mut solids, x0, far.clone(), x1, add(&far, &gauge));
    }
    (params, solids)
}

/// `STARTER_FURNITURE`
pub const STARTER_FURNITURE: [&str; 9] =
    ["fam-table", "fam-shelf", "fam-cabinet", "fam-bed", "fam-sofa", "fam-wardrobe", "fam-chair", "fam-desk", "fam-sofa-modular"];
/// `STARTER_FIXTURES`
pub const STARTER_FIXTURES: [&str; 6] = ["fam-wc", "fam-lavatory", "fam-kitchensink", "fam-shower", "fam-laundrytub", "fam-bathtub"];

/// `STARTER_KEYS`: doors, windows, furniture, fixtures.
pub fn starter_keys() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for t in door_types() {
        out.push(t.key);
    }
    for t in window_types() {
        out.push(t.key);
    }
    out.extend(STARTER_FURNITURE);
    out.extend(STARTER_FIXTURES);
    out
}

fn s(x: &str) -> J {
    J::String(x.to_string())
}
fn arr(v: Vec<J>) -> J {
    J::Array(v)
}

fn furniture_recipe(key: &str) -> J {
    let w = |k: &str| t0(k);
    match key {
        "fam-table" => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "TABLE"},
            "params": [p_num("Width", "length", 1500.0), p_num("Depth", "length", 900.0), p_num("Height", "length", 750.0), p_num("Top", "length", 30.0), p_num("Leg", "length", 50.0), p_yesno("Apron", 1, false)],
            "solids": [
                {"id": "s1", "name": w("fam.part.top"), "op": "box", "x0": "(-Width / 2)", "y0": "(-Depth / 2)", "z0": "(Height - Top)", "x1": "(Width / 2)", "y1": "(Depth / 2)", "z1": "Height", "style": "wood"},
                {"id": "s2", "name": w("fam.part.leg"), "op": "box", "x0": "(-Width / 2 + 25)", "y0": "(-Depth / 2 + 25)", "z0": "0", "x1": "(-Width / 2 + 25 + Leg)", "y1": "(-Depth / 2 + 25 + Leg)", "z1": "(Height - Top)", "style": "wood"},
                {"id": "s3", "name": w("fam.part.leg"), "op": "box", "x0": "(Width / 2 - 25 - Leg)", "y0": "(-Depth / 2 + 25)", "z0": "0", "x1": "(Width / 2 - 25)", "y1": "(-Depth / 2 + 25 + Leg)", "z1": "(Height - Top)", "style": "wood"},
                {"id": "s4", "name": w("fam.part.leg"), "op": "box", "x0": "(-Width / 2 + 25)", "y0": "(Depth / 2 - 25 - Leg)", "z0": "0", "x1": "(-Width / 2 + 25 + Leg)", "y1": "(Depth / 2 - 25)", "z1": "(Height - Top)", "style": "wood"},
                {"id": "s5", "name": w("fam.part.leg"), "op": "box", "x0": "(Width / 2 - 25 - Leg)", "y0": "(Depth / 2 - 25 - Leg)", "z0": "0", "x1": "(Width / 2 - 25)", "y1": "(Depth / 2 - 25)", "z1": "(Height - Top)", "style": "wood"},
                {"id": "s6", "name": w("fam.part.apron"), "op": "box", "x0": "(-Width / 2 + 25 + Leg)", "y0": "(-Depth / 2 + 35)", "z0": "(Height - Top - 90)", "x1": "(Width / 2 - 25 - Leg)", "y1": "(-Depth / 2 + 55)", "z1": "(Height - Top)", "style": "wood", "visible": "Apron"},
                {"id": "s7", "name": w("fam.part.apron"), "op": "box", "x0": "(-Width / 2 + 25 + Leg)", "y0": "(Depth / 2 - 55)", "z0": "(Height - Top - 90)", "x1": "(Width / 2 - 25 - Leg)", "y1": "(Depth / 2 - 35)", "z1": "(Height - Top)", "style": "wood", "visible": "Apron"}
            ],
            "booleans": []
        }),
        "fam-shelf" => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "SHELF"},
            "params": [p_num("Width", "length", 900.0), p_num("Depth", "length", 350.0), p_num("Height", "length", 1800.0), p_num("Board", "length", 18.0), p_number("Shelves", 4.0, false), p_yesno("Back", 1, false), p_expr("Gap", "length", Ex::S("((Height - 2 * Board) / Shelves)".into()))],
            "solids": [
                {"id": "s1", "name": w("fam.part.side"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "0", "x1": "(-Width / 2 + Board)", "y1": "Depth", "z1": "Height", "style": "wood"},
                {"id": "s2", "name": w("fam.part.side"), "op": "box", "x0": "(Width / 2 - Board)", "y0": "0", "z0": "0", "x1": "(Width / 2)", "y1": "Depth", "z1": "Height", "style": "wood"},
                {"id": "s3", "name": w("fam.part.bottom"), "op": "box", "x0": "(-Width / 2 + Board)", "y0": "0", "z0": "0", "x1": "(Width / 2 - Board)", "y1": "Depth", "z1": "Board", "style": "wood"},
                {"id": "s4", "name": w("fam.part.top"), "op": "box", "x0": "(-Width / 2 + Board)", "y0": "0", "z0": "(Height - Board)", "x1": "(Width / 2 - Board)", "y1": "Depth", "z1": "Height", "style": "wood"},
                {"id": "s5", "name": w("fam.part.shelf"), "op": "box", "x0": "(-Width / 2 + Board)", "y0": "0", "z0": "(Board + Gap)", "x1": "(Width / 2 - Board)", "y1": "Depth", "z1": "(2 * Board + Gap)", "style": "wood", "visible": "(Shelves >= 2)"},
                {"id": "s6", "name": w("fam.part.shelf"), "op": "box", "x0": "(-Width / 2 + Board)", "y0": "0", "z0": "(Board + 2 * Gap)", "x1": "(Width / 2 - Board)", "y1": "Depth", "z1": "(2 * Board + 2 * Gap)", "style": "wood", "visible": "(Shelves >= 3)"},
                {"id": "s7", "name": w("fam.part.shelf"), "op": "box", "x0": "(-Width / 2 + Board)", "y0": "0", "z0": "(Board + 3 * Gap)", "x1": "(Width / 2 - Board)", "y1": "Depth", "z1": "(2 * Board + 3 * Gap)", "style": "wood", "visible": "(Shelves >= 4)"},
                {"id": "s8", "name": w("fam.part.back"), "op": "box", "x0": "(-Width / 2)", "y0": "(Depth - 6)", "z0": "0", "x1": "(Width / 2)", "y1": "Depth", "z1": "Height", "style": "wood", "visible": "Back"}
            ],
            "booleans": []
        }),
        "fam-bed" => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "NOTDEFINED"},
            "params": [p_num("Width", "length", 1600.0), p_num("Depth", "length", 2000.0), p_num("Height", "length", 520.0), p_num("Frame", "length", 300.0), p_num("Headboard", "length", 1000.0)],
            "solids": [
                {"id": "s1", "name": w("fam.part.frame"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "100", "x1": "(Width / 2)", "y1": "Depth", "z1": "Frame", "style": "wood"},
                {"id": "s2", "name": w("fam.part.mattress"), "op": "box", "x0": "(-Width / 2 + 40)", "y0": "40", "z0": "Frame", "x1": "(Width / 2 - 40)", "y1": "(Depth - 80)", "z1": "Height", "style": "frame"},
                {"id": "s3", "name": w("fam.part.headboard"), "op": "box", "x0": "(-Width / 2)", "y0": "(Depth - 60)", "z0": "100", "x1": "(Width / 2)", "y1": "Depth", "z1": "Headboard", "style": "wood"},
                {"id": "s4", "name": w("fam.part.leg"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "0", "x1": "(-Width / 2 + 60)", "y1": "60", "z1": "100", "style": "wood"},
                {"id": "s5", "name": w("fam.part.leg"), "op": "box", "x0": "(Width / 2 - 60)", "y0": "0", "z0": "0", "x1": "(Width / 2)", "y1": "60", "z1": "100", "style": "wood"}
            ],
            "booleans": []
        }),
        "fam-sofa" => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "NOTDEFINED"},
            "params": [p_num("Width", "length", 2000.0), p_num("Depth", "length", 900.0), p_num("Height", "length", 850.0), p_num("Seat", "length", 430.0), p_num("Arm", "length", 180.0)],
            "solids": [
                {"id": "s1", "name": w("fam.part.seat"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "80", "x1": "(Width / 2)", "y1": "Depth", "z1": "Seat", "style": "leaf"},
                {"id": "s2", "name": w("fam.part.back"), "op": "box", "x0": "(-Width / 2)", "y0": "(Depth - 220)", "z0": "Seat", "x1": "(Width / 2)", "y1": "Depth", "z1": "Height", "style": "leaf"},
                {"id": "s3", "name": w("fam.part.arm"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "Seat", "x1": "(-Width / 2 + Arm)", "y1": "(Depth - 220)", "z1": "(Seat + 250)", "style": "leaf"},
                {"id": "s4", "name": w("fam.part.arm"), "op": "box", "x0": "(Width / 2 - Arm)", "y0": "0", "z0": "Seat", "x1": "(Width / 2)", "y1": "(Depth - 220)", "z1": "(Seat + 250)", "style": "leaf"},
                {"id": "s5", "name": w("fam.part.leg"), "op": "box", "x0": "(-Width / 2 + 40)", "y0": "40", "z0": "0", "x1": "(Width / 2 - 40)", "y1": "(Depth - 40)", "z1": "80", "style": "wood"}
            ],
            "booleans": []
        }),
        "fam-sofa-modular" => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "NOTDEFINED"},
            "params": [p_num("Module", "length", 800.0), p_num("Depth", "length", 900.0), p_num("Height", "length", 850.0), p_num("Seat", "length", 430.0), p_num("Arm", "length", 180.0), p_num("Reach", "length", 1000.0), p_num("BackT", "length", 220.0),
                p_number("Seats", 3.0, true), p_yesno("Corner", 0, true), p_yesno("Chaise", 0, true), p_yesno("Ottoman", 0, true), p_yesno("ArmL", 1, true), p_yesno("ArmR", 1, true),
                p_expr("Modules", "number", Ex::S("(Seats + Corner + Chaise + Ottoman + ArmL + ArmR)".into())), p_expr("Off", "length", Ex::S("max(Chaise * Reach, Ottoman * 550)".into())),
                p_expr("Total", "length", Ex::S("(ArmL * Arm + (Seats + Corner) * Module + ArmR * Arm)".into())), p_expr("X0", "length", Ex::S("(-Total / 2 + ArmL * Arm)".into())), p_expr("XC", "length", Ex::S("(X0 + Seats * Module)".into()))],
            "solids": [
                {"id": "s1", "name": w("fam.part.seat"), "op": "box", "x0": "X0", "y0": "Off", "z0": "80", "x1": "(X0 + Module - 10)", "y1": "(Off + Depth)", "z1": "Seat", "style": "leaf", "array": {"count": "Seats", "dx": "Module", "dy": "0", "dz": "0"}},
                {"id": "s2", "name": w("fam.part.back"), "op": "box", "x0": "X0", "y0": "(Off + Depth - BackT)", "z0": "Seat", "x1": "(X0 + Module - 10)", "y1": "(Off + Depth)", "z1": "Height", "style": "leaf", "array": {"count": "Seats", "dx": "Module", "dy": "0", "dz": "0"}},
                {"id": "s3", "name": w("fam.part.corner"), "op": "box", "x0": "XC", "y0": "Off", "z0": "80", "x1": "(XC + Module)", "y1": "(Off + Depth)", "z1": "Seat", "style": "leaf", "visible": "Corner"},
                {"id": "s4", "name": w("fam.part.back"), "op": "box", "x0": "XC", "y0": "(Off + Depth - BackT)", "z0": "Seat", "x1": "(XC + Module)", "y1": "(Off + Depth)", "z1": "Height", "style": "leaf", "visible": "Corner"},
                {"id": "s5", "name": w("fam.part.chaise"), "op": "box", "x0": "XC", "y0": "0", "z0": "80", "x1": "(XC + Module)", "y1": "Off", "z1": "Seat", "style": "leaf", "visible": "Chaise"},
                {"id": "s6", "name": w("fam.part.arm"), "op": "box", "x0": "(-Total / 2)", "y0": "Off", "z0": "80", "x1": "(-Total / 2 + Arm)", "y1": "(Off + Depth)", "z1": "(Seat + 250)", "style": "leaf", "visible": "ArmL"},
                {"id": "s7", "name": w("fam.part.arm"), "op": "box", "x0": "(Total / 2 - Arm)", "y0": "(Off - Chaise * Off)", "z0": "80", "x1": "(Total / 2)", "y1": "(Off + Depth)", "z1": "(Seat + 250)", "style": "leaf", "visible": "ArmR"},
                {"id": "s8", "name": w("fam.part.ottoman"), "op": "box", "x0": "X0", "y0": "0", "z0": "0", "x1": "(X0 + Module - 10)", "y1": "(Off - 100)", "z1": "Seat", "style": "leaf", "visible": "Ottoman"},
                {"id": "s9", "name": w("fam.part.plinth"), "op": "box", "x0": "(-Total / 2 + 40)", "y0": "(Off + 40)", "z0": "0", "x1": "(Total / 2 - 40)", "y1": "(Off + Depth - 40)", "z1": "80", "style": "wood"}
            ],
            "booleans": []
        }),
        "fam-wardrobe" => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "NOTDEFINED"},
            "params": [p_num("Width", "length", 1200.0), p_num("Depth", "length", 600.0), p_num("Height", "length", 2100.0), p_yesno("Doors", 1, false)],
            "solids": [
                {"id": "s1", "name": w("fam.part.carcass"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "0", "x1": "(Width / 2)", "y1": "Depth", "z1": "Height", "style": "wood"},
                {"id": "s2", "name": w("fam.part.door"), "op": "box", "x0": "(-Width / 2 + 2)", "y0": "-18", "z0": "0", "x1": "-1", "y1": "0", "z1": "Height", "style": "leaf", "visible": "Doors"},
                {"id": "s3", "name": w("fam.part.door"), "op": "box", "x0": "1", "y0": "-18", "z0": "0", "x1": "(Width / 2 - 2)", "y1": "0", "z1": "Height", "style": "leaf", "visible": "Doors"}
            ],
            "booleans": []
        }),
        "fam-chair" => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "CHAIR"},
            "params": [p_num("Width", "length", 450.0), p_num("Depth", "length", 500.0), p_num("Height", "length", 880.0), p_num("SeatHeight", "length", 450.0), p_num("Leg", "length", 40.0)],
            "solids": [
                {"id": "s1", "name": w("fam.part.seat"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "(SeatHeight - 40)", "x1": "(Width / 2)", "y1": "Depth", "z1": "SeatHeight", "style": "wood"},
                {"id": "s2", "name": w("fam.part.back"), "op": "box", "x0": "(-Width / 2)", "y0": "(Depth - 30)", "z0": "SeatHeight", "x1": "(Width / 2)", "y1": "Depth", "z1": "Height", "style": "wood"},
                {"id": "s3", "name": w("fam.part.leg"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "0", "x1": "(-Width / 2 + Leg)", "y1": "Leg", "z1": "(SeatHeight - 40)", "style": "wood"},
                {"id": "s4", "name": w("fam.part.leg"), "op": "box", "x0": "(Width / 2 - Leg)", "y0": "0", "z0": "0", "x1": "(Width / 2)", "y1": "Leg", "z1": "(SeatHeight - 40)", "style": "wood"},
                {"id": "s5", "name": w("fam.part.leg"), "op": "box", "x0": "(-Width / 2)", "y0": "(Depth - Leg)", "z0": "0", "x1": "(-Width / 2 + Leg)", "y1": "Depth", "z1": "(SeatHeight - 40)", "style": "wood"},
                {"id": "s6", "name": w("fam.part.leg"), "op": "box", "x0": "(Width / 2 - Leg)", "y0": "(Depth - Leg)", "z0": "0", "x1": "(Width / 2)", "y1": "Depth", "z1": "(SeatHeight - 40)", "style": "wood"}
            ],
            "booleans": []
        }),
        "fam-desk" => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "DESK"},
            "params": [p_num("Width", "length", 1400.0), p_num("Depth", "length", 700.0), p_num("Height", "length", 740.0), p_num("Top", "length", 30.0), p_num("Panel", "length", 25.0), p_yesno("Drawers", 1, false)],
            "solids": [
                {"id": "s1", "name": w("fam.part.top"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "(Height - Top)", "x1": "(Width / 2)", "y1": "Depth", "z1": "Height", "style": "wood"},
                {"id": "s2", "name": w("fam.part.side"), "op": "box", "x0": "(-Width / 2 + 20)", "y0": "40", "z0": "0", "x1": "(-Width / 2 + 20 + Panel)", "y1": "(Depth - 20)", "z1": "(Height - Top)", "style": "wood"},
                {"id": "s3", "name": w("fam.part.side"), "op": "box", "x0": "(Width / 2 - 20 - Panel)", "y0": "40", "z0": "0", "x1": "(Width / 2 - 20)", "y1": "(Depth - 20)", "z1": "(Height - Top)", "style": "wood"},
                {"id": "s4", "name": w("fam.part.back"), "op": "box", "x0": "(-Width / 2 + 20)", "y0": "(Depth - 45)", "z0": "(Height - Top - 300)", "x1": "(Width / 2 - 20)", "y1": "(Depth - 20)", "z1": "(Height - Top)", "style": "wood"},
                {"id": "s5", "name": w("fam.part.drawers"), "op": "box", "x0": "(Width / 2 - 20 - Panel - 400)", "y0": "40", "z0": "(Height - Top - 600)", "x1": "(Width / 2 - 20 - Panel)", "y1": "(Depth - 45)", "z1": "(Height - Top)", "style": "leaf", "visible": "Drawers"}
            ],
            "booleans": []
        }),
        _ => serde_json::json!({
            "ifc": {"class": "IfcFurniture", "predefined": "NOTDEFINED"},
            "params": [p_num("Width", "length", 600.0), p_num("Depth", "length", 600.0), p_num("Height", "length", 870.0), p_num("ToeKick", "length", 100.0), p_yesno("Door", 1, false)],
            "solids": [
                {"id": "s1", "name": w("fam.part.carcass"), "op": "box", "x0": "(-Width / 2)", "y0": "0", "z0": "0", "x1": "(Width / 2)", "y1": "Depth", "z1": "Height", "style": "wood"},
                {"id": "s2", "name": w("fam.part.recess"), "op": "box", "x0": "(-Width / 2 + 18)", "y0": "-1", "z0": "(ToeKick + 18)", "x1": "(Width / 2 - 18)", "y1": "(Depth - 18)", "z1": "(Height - 18)", "style": "wood"},
                {"id": "s3", "name": w("fam.part.toekick"), "op": "box", "x0": "(-Width / 2 - 1)", "y0": "-1", "z0": "-1", "x1": "(Width / 2 + 1)", "y1": "75", "z1": "ToeKick", "style": "wood"},
                {"id": "s4", "name": w("fam.part.door"), "op": "box", "x0": "(-Width / 2 + 2)", "y0": "-18", "z0": "ToeKick", "x1": "(Width / 2 - 2)", "y1": "0", "z1": "Height", "style": "leaf", "visible": "Door"}
            ],
            "booleans": [{"id": "b1", "op": "difference", "a": "s1", "b": "s2"}, {"id": "b2", "op": "difference", "a": "b1", "b": "s3"}]
        }),
    }
}

fn fxbox(id: &str, part: &str, x0: &str, y0: &str, z0: &str, x1: &str, y1: &str, z1: &str, style: &str) -> J {
    obj(vec![
        ("id", s(id)),
        ("name", s(&t0(&format!("fam.part.{part}")))),
        ("op", s("box")),
        ("x0", s(x0)),
        ("y0", s(y0)),
        ("z0", s(z0)),
        ("x1", s(x1)),
        ("y1", s(y1)),
        ("z1", s(z1)),
        ("style", s(style)),
    ])
}

fn conn(id: &str, system: &str, x: &str, y: &str, z: &str, dir: &str, size: &str, flow: &str) -> J {
    let name = if system == "cw" || system == "hw" { "fam.part.water" } else { "fam.part.drain" };
    obj(vec![
        ("id", s(id)),
        ("name", s(&t0(name))),
        ("domain", s("pipe")),
        ("system", s(system)),
        ("x", s(x)),
        ("y", s(y)),
        ("z", s(z)),
        ("dir", s(dir)),
        ("size", s(size)),
        ("flow", s(flow)),
    ])
}

fn basin(w: &str, d: &str, z0: &str, z1: &str) -> Vec<J> {
    vec![
        fxbox("s1", "basin", &format!("(-{w} / 2)"), "0", z0, &format!("({w} / 2)"), d, z1, "ceramic"),
        fxbox(
            "s2",
            "bowl",
            &format!("(-{w} / 2 + Rim)"),
            "Rim",
            &format!("({z1} - Bowl)"),
            &format!("({w} / 2 - Rim)"),
            &format!("({d} - Rim)"),
            &format!("({z1} + 1)"),
            "ceramic",
        ),
    ]
}

fn fixture_recipe(key: &str) -> J {
    let ifc = |class: &str, pre: &str| serde_json::json!({"class": class, "predefined": pre});
    match key {
        "fam-wc" => {
            let solids = vec![
                serde_json::json!({"id": "s1", "name": t0("fam.part.bowl"), "op": "extrude", "plane": "xy", "at": "0",
                    "profile": [["(-Width / 2)", "(Depth - 200)"], ["(-Width / 2)", "150", 0.4142], ["(Width / 2)", "150"], ["(Width / 2)", "(Depth - 200)"]],
                    "depth": "Height", "style": "ceramic"}),
                fxbox("s2", "tank", "(-Width / 2 - 20)", "(Depth - 200)", "0", "(Width / 2 + 20)", "Depth", "TankHeight", "ceramic"),
            ];
            obj(vec![
                ("fixture", s("wc")),
                ("ifc", ifc("IfcSanitaryTerminal", "TOILETPAN")),
                (
                    "params",
                    arr(vec![
                        p_num("Width", "length", 380.0),
                        p_num("Depth", "length", 680.0),
                        p_num("Height", "length", 400.0),
                        p_num("TankHeight", "length", 780.0),
                        p_num("Outlet", "length", 300.0),
                    ]),
                ),
                ("solids", arr(solids)),
                ("booleans", arr(vec![])),
                (
                    "connectors",
                    arr(vec![
                        conn("c1", "san", "0", "(Depth - Outlet)", "0", "-z", "100", "out"),
                        conn("c2", "cw", "(-Width / 2 + 60)", "Depth", "200", "+y", "20", "in"),
                    ]),
                ),
            ])
        }
        "fam-lavatory" => {
            let mut solids = basin("Width", "Depth", "(Height - 180)", "Height");
            solids.push(fxbox("s3", "pedestal", "-90", "(Depth - 250)", "0", "90", "(Depth - 60)", "(Height - 180)", "ceramic"));
            obj(vec![
                ("fixture", s("lav")),
                ("ifc", ifc("IfcSanitaryTerminal", "WASHHANDBASIN")),
                (
                    "params",
                    arr(vec![
                        p_num("Width", "length", 500.0),
                        p_num("Depth", "length", 450.0),
                        p_num("Height", "length", 850.0),
                        p_num("Rim", "length", 20.0),
                        p_num("Bowl", "length", 150.0),
                    ]),
                ),
                ("solids", arr(solids)),
                ("booleans", arr(vec![serde_json::json!({"id": "b1", "op": "difference", "a": "s1", "b": "s2"})])),
                (
                    "connectors",
                    arr(vec![
                        conn("c1", "san", "0", "Depth", "500", "+y", "40", "out"),
                        conn("c2", "cw", "0", "Depth", "(Height - 250)", "+y", "20", "in"),
                        conn("c3", "hw", "-100", "Depth", "(Height - 250)", "+y", "20", "in"),
                    ]),
                ),
            ])
        }
        "fam-kitchensink" => {
            let solids = vec![
                fxbox("s1", "cabinet", "(-Width / 2)", "0", "0", "(Width / 2)", "Depth", "(Height - 30)", "wood"),
                fxbox("s2", "top", "(-Width / 2)", "0", "(Height - 30)", "(Width / 2)", "Depth", "Height", "metal"),
                fxbox("s3", "bowl", "-250", "Rim", "(Height - Bowl)", "250", "(Depth - Rim)", "(Height + 1)", "metal"),
            ];
            obj(vec![
                ("fixture", s("sink")),
                ("ifc", ifc("IfcSanitaryTerminal", "SINK")),
                (
                    "params",
                    arr(vec![
                        p_num("Width", "length", 1200.0),
                        p_num("Depth", "length", 600.0),
                        p_num("Height", "length", 900.0),
                        p_num("Rim", "length", 60.0),
                        p_num("Bowl", "length", 180.0),
                    ]),
                ),
                ("solids", arr(solids)),
                ("booleans", arr(vec![serde_json::json!({"id": "b1", "op": "difference", "a": "s2", "b": "s3"})])),
                (
                    "connectors",
                    arr(vec![
                        conn("c1", "san", "0", "Depth", "500", "+y", "50", "out"),
                        conn("c2", "cw", "100", "Depth", "600", "+y", "20", "in"),
                        conn("c3", "hw", "-100", "Depth", "600", "+y", "20", "in"),
                    ]),
                ),
            ])
        }
        "fam-shower" => {
            let solids = vec![
                fxbox("s1", "tray", "(-Width / 2)", "0", "0", "(Width / 2)", "Depth", "Tray", "ceramic"),
                serde_json::json!({"id": "s2", "name": t0("fam.part.head"), "op": "sweep",
                    "path": [["0", "Depth", "HeadHeight"], ["0", "(Depth - 250)", "HeadHeight"]], "radius": "12", "style": "metal"}),
            ];
            obj(vec![
                ("fixture", s("shower")),
                ("ifc", ifc("IfcSanitaryTerminal", "SHOWER")),
                (
                    "params",
                    arr(vec![
                        p_num("Width", "length", 900.0),
                        p_num("Depth", "length", 900.0),
                        p_num("Tray", "length", 40.0),
                        p_num("HeadHeight", "length", 2100.0),
                    ]),
                ),
                ("solids", arr(solids)),
                ("booleans", arr(vec![])),
                (
                    "connectors",
                    arr(vec![
                        conn("c1", "san", "0", "(Depth / 2)", "0", "-z", "40", "out"),
                        conn("c2", "cw", "0", "Depth", "HeadHeight", "+y", "20", "in"),
                        conn("c3", "hw", "-100", "Depth", "HeadHeight", "+y", "20", "in"),
                    ]),
                ),
            ])
        }
        "fam-bathtub" => {
            let solids = vec![
                fxbox("s1", "tub", "(-Width / 2)", "0", "0", "(Width / 2)", "Depth", "Height", "ceramic"),
                fxbox(
                    "s2",
                    "recess",
                    "(-Width / 2 + Wall)",
                    "Wall",
                    "Floor",
                    "(Width / 2 - Wall)",
                    "(Depth - Wall)",
                    "(Height + 1)",
                    "ceramic",
                ),
            ];
            obj(vec![
                ("fixture", s("bath")),
                ("ifc", ifc("IfcSanitaryTerminal", "BATH")),
                (
                    "params",
                    arr(vec![
                        p_num("Width", "length", 1700.0),
                        p_num("Depth", "length", 750.0),
                        p_num("Height", "length", 550.0),
                        p_num("Wall", "length", 40.0),
                        p_num("Floor", "length", 100.0),
                    ]),
                ),
                ("solids", arr(solids)),
                ("booleans", arr(vec![serde_json::json!({"id": "b1", "op": "difference", "a": "s1", "b": "s2"})])),
                (
                    "connectors",
                    arr(vec![
                        conn("c1", "san", "(-Width / 2 + 150)", "(Depth / 2)", "0", "-z", "40", "out"),
                        conn("c2", "cw", "(Width / 2 - 150)", "Depth", "(Height + 100)", "+y", "20", "in"),
                        conn("c3", "hw", "(Width / 2 - 250)", "Depth", "(Height + 100)", "+y", "20", "in"),
                    ]),
                ),
            ])
        }
        _ => {
            let solids = basin("Width", "Depth", "0", "Height");
            obj(vec![
                ("fixture", s("laundry")),
                ("ifc", ifc("IfcSanitaryTerminal", "SINK")),
                (
                    "params",
                    arr(vec![
                        p_num("Width", "length", 600.0),
                        p_num("Depth", "length", 550.0),
                        p_num("Height", "length", 850.0),
                        p_num("Rim", "length", 40.0),
                        p_num("Bowl", "length", 300.0),
                    ]),
                ),
                ("solids", arr(solids)),
                ("booleans", arr(vec![serde_json::json!({"id": "b1", "op": "difference", "a": "s1", "b": "s2"})])),
                (
                    "connectors",
                    arr(vec![
                        conn("c1", "san", "0", "Depth", "450", "+y", "40", "out"),
                        conn("c2", "cw", "0", "Depth", "(Height + 200)", "+y", "20", "in"),
                        conn("c3", "hw", "-100", "Depth", "(Height + 200)", "+y", "20", "in"),
                    ]),
                ),
            ])
        }
    }
}

/// `starterRecipe(key)`: a starter family's recipe JSON; none for an unknown key.
pub fn starter_recipe(key: &str) -> Option<J> {
    if let Some(t) = starter_opening(key) {
        let (params, solids) = if t.door { door_recipe(&t) } else { window_recipe(&t) };
        return Some(obj(vec![
            ("format", s(family_model::FAMILY_FORMAT)),
            ("version", num_j(1.0)),
            ("key", s(key)),
            ("name", s(&opening_type_name(&t))),
            ("kind", s(if t.door { "door" } else { "window" })),
            ("host", s("wall")),
            ("base", s(key)),
            ("ifc", obj(vec![("class", s(if t.door { "IfcDoor" } else { "IfcWindow" }))])),
            ("params", arr(params)),
            ("solids", arr(solids)),
            ("booleans", arr(vec![])),
            ("starter", J::Bool(true)),
        ]));
    }
    if STARTER_FIXTURES.contains(&key) {
        let r = fixture_recipe(key);
        let mut out = Map::new();
        out.insert("format".into(), s(family_model::FAMILY_FORMAT));
        out.insert("version".into(), num_j(1.0));
        out.insert("key".into(), s(key));
        out.insert("name".into(), s(&t0(&format!("fam.starter.{key}"))));
        out.insert("kind".into(), s("fixture"));
        out.insert("host".into(), s("none"));
        out.insert("base".into(), s(""));
        if let J::Object(rm) = r {
            for (k, v) in rm {
                out.insert(k, v);
            }
        }
        out.insert("starter".into(), J::Bool(true));
        return Some(J::Object(out));
    }
    if !STARTER_FURNITURE.contains(&key) {
        return None;
    }
    let r = furniture_recipe(key);
    let get = |k: &str| r.get(k).cloned().unwrap_or(J::Null);
    Some(obj(vec![
        ("format", s(family_model::FAMILY_FORMAT)),
        ("version", num_j(1.0)),
        ("key", s(key)),
        ("name", s(&t0(&format!("fam.starter.{key}")))),
        ("kind", s("furniture")),
        ("host", s("none")),
        ("base", s("")),
        ("ifc", get("ifc")),
        ("params", get("params")),
        ("solids", get("solids")),
        ("booleans", get("booleans")),
        ("starter", J::Bool(true)),
    ]))
}

/// The starter recipe as `readFamily` reads it (what `familyFor` returns when the file has no such family).
pub fn starter_family(key: &str) -> Option<family_model::Family> {
    let j = starter_recipe(key)?;
    let r = family_model::read_family(&j);
    if r.ok { r.family } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as J;

    fn same_tr(got: &J, want: &J) -> bool {
        match (got, want) {
            (J::Null, J::Null) => true,
            (J::Bool(x), J::Bool(y)) => x == y,
            (J::Number(x), J::Number(y)) => {
                let x = x.as_f64().unwrap_or(f64::NAN);
                let y = y.as_f64().unwrap_or(f64::NAN);
                x == y || (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
            }
            (J::String(x), J::String(y)) => {
                if y.contains('.') && crate::draw::tr::has(y) {
                    *x == t0(y)
                } else {
                    x == y
                }
            }
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_tr(p, q)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same_tr(v, w))),
            _ => false,
        }
    }

    #[test]
    fn starter_recipes_match_the_js_oracle() {
        let o: J = serde_json::from_str(include_str!("family_write_oracle.json")).expect("oracle");
        let keys: Vec<String> = starter_keys().into_iter().map(str::to_string).collect();
        let want_keys: Vec<String> = o["starterKeys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()).collect();
        assert_eq!(keys, want_keys);
        for k in &keys {
            let got = starter_recipe(k).unwrap_or_else(|| panic!("no starter recipe for {k}"));
            assert!(same_tr(&got, &o["starters"][k]), "starter {k}\n got: {got}\nwant: {}", o["starters"][k]);
            let read = family_model::read_family(&got);
            assert!(read.ok, "starter {k} reads back: {:?}", read.errors);
            assert_eq!(read.family.unwrap().key, k.as_str());
        }
        // the roof window is a starter door/window kind though it is not in STARTER_KEYS
        assert!(starter_recipe("win-roof").is_some());
        assert!(same_tr(&starter_recipe("win-roof").unwrap(), &o["starters"]["win-roof"]));
        assert_eq!(opening_kind("win-roof"), Some("window"));
        assert_eq!(opening_kind("door-pivot"), Some("door"));
        assert_eq!(opening_kind("fam-table"), None);
        assert_eq!(starter_recipe("nope"), None);
        assert_eq!(starter_family("door-single").map(|f| f.host), Some("wall".to_string()));
    }
}

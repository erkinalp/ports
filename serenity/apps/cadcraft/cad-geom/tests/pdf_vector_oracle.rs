//! pdf-vector.js against its JavaScript. `tests/data/pdf_vector_oracle.json` was made by running the 0.16.0 module under node
//! (`pdfv_oracle.mjs`; it loads a copy of the unchanged file with one line appended that exports the module's private helpers):
//! view matrices for every rotation, colours and fonts, subpaths, clipping and convexity, line families, shadings, and
//! `extractPage` / `segmentsOf` on 39 synthetic pages (hand-made and random operator lists, text items, pictures of every
//! pixel kind, tiling patterns of every kind, clips, layers) with a fake pdf.js (`OPS` numbers in the file). Numbers to 1e-9.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cc_cad_geom::jsmath::JsMath;
use cc_cad_geom::pdf_vector::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() <= 1e-9 * (1.0 + x.abs().max(y.abs())), "{path}: {x} vs {y}");
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: length");
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                same(p, q, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            let mut kx: Vec<_> = x.keys().collect();
            let mut ky: Vec<_> = y.keys().collect();
            kx.sort();
            ky.sort();
            assert_eq!(kx, ky, "{path}: keys");
            for k in x.keys() {
                same(&x[k], &y[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn oracle() -> Value {
    serde_json::from_str(include_str!("data/pdf_vector_oracle.json")).unwrap()
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}
fn mat(v: &Value) -> Mat {
    let a = v.as_array().unwrap();
    [f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]), f(&a[4]), f(&a[5])]
}
fn pts(v: &Value) -> Vec<Pt> {
    v.as_array().unwrap().iter().map(|p| [f(&p[0]), f(&p[1])]).collect()
}
fn pts_v(p: &[Pt]) -> Value {
    json!(p)
}
fn sub_v(s: &Sub) -> Value {
    let ops: Vec<Value> = s
        .ops
        .iter()
        .map(|o| match o {
            PathOp::M(x, y) => json!(["M", x, y]),
            PathOp::L(x, y) => json!(["L", x, y]),
            PathOp::C(a, b, c, d, e, g) => json!(["C", a, b, c, d, e, g]),
        })
        .collect();
    json!({"closed": s.closed, "ops": ops})
}
fn sub_of(v: &Value) -> Sub {
    let ops = v["ops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            let n: Vec<f64> = o.as_array().unwrap()[1..].iter().map(f).collect();
            match o[0].as_str().unwrap() {
                "M" => PathOp::M(n[0], n[1]),
                "L" => PathOp::L(n[0], n[1]),
                _ => PathOp::C(n[0], n[1], n[2], n[3], n[4], n[5]),
            }
        })
        .collect();
    Sub { closed: v["closed"].as_bool().unwrap(), ops }
}
fn outline_v(o: &Outline) -> Value {
    json!({"pts": o.pts, "convex": o.convex, "approx": o.approx})
}
fn shading_v(s: &Shading) -> Value {
    json!({"kind": s.kind, "p0": s.p0, "p1": s.p1, "r0": s.r0, "r1": s.r1, "stops": s.stops.iter().map(|x| json!([x.0, x.1])).collect::<Vec<_>>()})
}
fn marks_v(c: &CellOut) -> Value {
    let mut o = json!({"marks": c.marks.marks, "box": c.marks.bx, "m": c.m, "xs": c.xs, "ys": c.ys});
    if let Some(a) = &c.marks.at {
        o["at"] = json!(a);
    }
    if let Some(s) = &c.marks.segs {
        o["segs"] = json!(s);
    }
    o
}
fn pat_v(p: &Pattern) -> Value {
    if let Some(fs) = &p.families {
        return json!({"families": fs.iter().map(|x| json!({"dx": x.dx, "dy": x.dy, "gap": x.gap, "ox": x.ox, "oy": x.oy})).collect::<Vec<_>>()});
    }
    let mut o = json!({"families": null, "step": p.step});
    if let Some(c) = &p.cell {
        o["cell"] = marks_v(c);
    }
    if let Some(s) = &p.shading {
        o["shading"] = shading_v(s);
    }
    o
}
fn page_v(r: &PageVec) -> Value {
    let shapes: Vec<Value> = r
        .shapes
        .iter()
        .map(|s| {
            let mut o =
                json!({"stroke": s.stroke, "fill": s.fill, "eo": s.eo, "lw": s.lw, "subs": s.subs.iter().map(sub_v).collect::<Vec<_>>()});
            if let Some(p) = &s.pattern {
                o["pattern"] = pat_v(p);
            }
            if let Some(d) = &s.dash {
                o["dash"] = json!(d);
            }
            if let Some(sh) = s.shade {
                o["shade"] = json!(sh);
            }
            o
        })
        .collect();
    let texts: Vec<Value> = r
        .texts
        .iter()
        .map(|t| {
            let mut o = json!({"s": t.s, "x": t.x, "y": t.y, "h": t.h, "rot": t.rot, "w": t.w});
            if let Some(fo) = &t.font {
                o["font"] = json!(fo);
            }
            o
        })
        .collect();
    let pictures: Vec<Value> = r
        .pictures
        .iter()
        .map(|p| {
            let mut o = json!({"m": p.m, "w": p.w, "h": p.h});
            if p.bitmap {
                o["bitmap"] = json!(true);
            } else {
                o["rgb"] = json!(p.rgb);
            }
            if let Some(a) = &p.alpha {
                o["alpha"] = json!(a);
            }
            if let Some(c) = &p.clip {
                o["clip"] = pts_v(c);
                if p.clip_approx {
                    o["clipApprox"] = json!(true);
                }
            }
            o
        })
        .collect();
    json!({"w": r.w, "h": r.h, "shapes": shapes, "texts": texts, "images": r.images, "pictures": pictures, "picSkipped": r.pic_skipped, "truncated": r.truncated})
}

#[test]
fn view_colours_fonts() {
    let o = oracle();
    for c in o["view"].as_array().unwrap() {
        let v = c["v"].as_array().unwrap();
        let view = [f(&v[0]), f(&v[1]), f(&v[2]), f(&v[3])];
        let r = f(&c["r"]);
        same(&json!(view_matrix(view, r)), &c["m"], &format!("viewMatrix {view:?} {r}"));
        same(&json!(display_size(view, r)), &c["s"], &format!("displaySize {view:?} {r}"));
    }
    for c in o["colors"].as_array().unwrap() {
        assert_eq!(color_of(&c[0]).map_or(Value::Null, Value::String), c[1], "colorOf {}", c[0]);
    }
    for c in o["fonts"].as_array().unwrap() {
        assert_eq!(font_of(&o["styles"], &c[0]), c[1].as_str().unwrap(), "fontOf {}", c[0]);
    }
}

// the JavaScript's circle uses the literal 6.2832, not TAU
#[allow(clippy::approx_constant)]
#[test]
fn paths_and_clips() {
    let o = oracle();
    for c in o["subpaths"].as_array().unwrap() {
        let d: Vec<f64> = c["d"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect();
        let got: Vec<Value> = subpaths(&d, &mat(&c["m"])).iter().map(sub_v).collect();
        same(&Value::Array(got), &c["out"], "subpaths");
    }
    for (k, c) in o["polys"].as_object().unwrap() {
        let p = pts(&c["p"]);
        same(&json!(area2(&p)), &c["area"], k);
        assert_eq!(is_convex(&p), c["convex"].as_bool().unwrap(), "isConvex {k}");
    }
    let polys = o["polys"].as_object().unwrap();
    for c in o["cut"].as_array().unwrap() {
        let a = pts(&polys[c["a"].as_str().unwrap()]["p"]);
        let mut b = pts(&polys[c["b"].as_str().unwrap()]["p"]);
        if c["shifted"].as_bool().unwrap() {
            b = b.iter().map(|p| [p[0] + 3.0, p[1] + 2.0]).collect();
        }
        same(&pts_v(&cut_to(&b, &a)), &c["out"], &format!("cutTo {} {}", c["a"], c["b"]));
    }
    // the outlines (case 5 is a 700-corner circle made here)
    let mut outs = Vec::new();
    for (i, c) in o["clipOutline"].as_array().unwrap().iter().enumerate() {
        let subs: Vec<Sub> = if i == 5 {
            let d: Vec<f64> = (0..700)
                .flat_map(|i| {
                    [
                        f64::from(u8::from(i != 0)),
                        50.0 + 40.0 * (f64::from(i) / 700.0 * 6.2832).jcos(),
                        50.0 + 40.0 * (f64::from(i) / 700.0 * 6.2832).jsin(),
                    ]
                })
                .collect();
            subpaths(&d, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
        } else {
            c["subs"].as_array().unwrap().iter().map(sub_of).collect()
        };
        let got = clip_outline(&subs);
        same(&outline_v(&got), &c["out"], &format!("clipOutline {i}"));
        outs.push(got);
    }
    for c in o["clipPicture"].as_array().unwrap() {
        let clips: Vec<Outline> = c["clips"].as_array().unwrap().iter().map(|i| outs[i.as_u64().unwrap() as usize].clone()).collect();
        let got = match clip_picture(&mat(&c["m"]), &clips) {
            Clipped::All => Value::Null,
            Clipped::Hidden => json!("hidden"),
            Clipped::Part { pts, approx } => json!({"pts": pts, "approx": approx}),
        };
        same(&got, &c["out"], &format!("clipPicture {} {}", c["m"], c["clips"]));
    }
}

#[test]
fn patterns_and_shadings() {
    let o = oracle();
    for c in o["families"].as_array().unwrap() {
        let segs: Vec<Seg> = c["segs"].as_array().unwrap().iter().map(|s| [f(&s[0]), f(&s[1]), f(&s[2]), f(&s[3])]).collect();
        let got = line_families(&segs, f(&c["xs"]), f(&c["ys"]))
            .map_or(Value::Null, |v| Value::Array(v.iter().map(|x| json!({"ux": x.ux, "uy": x.uy, "gap": x.gap, "c": x.c})).collect()));
        same(&got, &c["out"], &format!("lineFamilies {}", c["segs"]));
    }
    for c in o["commonStep"].as_array().unwrap() {
        same(&json!(common_step(f(&c[0]), f(&c[1]), f(&c[2]))), &c[3], "commonStep");
    }
    for c in o["shading"].as_array().unwrap() {
        let got = shading_of(&c["ir"], &mat(&c["m"])).map_or(Value::Null, |s| shading_v(&s));
        same(&got, &c["out"], &format!("shadingOf {} {}", c["ir"].to_string().chars().take(80).collect::<String>(), c["m"]));
    }
}

#[test]
fn pages_match_the_javascript() {
    let o = oracle();
    let ops = Ops::from_value(&o["ops"]);
    let objs = o["objs"].as_object().unwrap().clone();
    let object = move |id: &str| objs.get(id).cloned();
    let visible = |p: &Value| Some(p["name"].as_str() != Some("hidden"));
    for (n, pg) in o["pages"].as_array().unwrap().iter().enumerate() {
        let list = pg["list"].as_array().unwrap();
        let opl =
            OpList { fn_array: list.iter().map(|x| x[0].as_i64().unwrap()).collect(), args: list.iter().map(|x| x[1].clone()).collect() };
        let v = pg["view"].as_array().unwrap();
        let texts: Vec<Value> = pg["texts"].as_array().cloned().unwrap_or_default();
        let input = PageInput {
            view: [f(&v[0]), f(&v[1]), f(&v[2]), f(&v[3])],
            rotate: f(&pg["rotate"]),
            ops: &opl,
            text_items: &texts,
            text_styles: &o["styles"],
            object: &object,
            is_visible: if pg["opts"]["vis"].as_bool().unwrap() { Some(&visible) } else { None },
        };
        let max_shapes = pg["opts"]["maxShapes"].as_u64().map_or(MAX_SHAPES, |x| x as usize);
        let max_texts = pg["opts"]["maxTexts"].as_u64().map_or(MAX_TEXTS, |x| x as usize);
        let got = extract_page(&ops, &input, max_shapes, max_texts);
        let mut want = pg["res"].clone();
        if let Some(ps) = want["pictures"].as_array_mut() {
            for p in ps {
                if p.get("bitmap").is_some() {
                    p["bitmap"] = json!(true);
                }
            }
        }
        same(&page_v(&got), &want, &format!("page {n}"));
        let seg = segments_of(&got, if pg["opts"]["maxShapes"].is_null() { 400_000 } else { 5 });
        same(&json!(seg.segs), &pg["seg"]["segs"], &format!("segs {n}"));
        same(&json!(seg.curve), &pg["seg"]["curve"], &format!("curve {n}"));
        assert_eq!(seg.n as u64, pg["seg"]["n"].as_u64().unwrap(), "n {n}");
    }
}

#[test]
fn hostile_pages() {
    let ops = Ops::from_value(&oracle()["ops"]);
    let none = |_: &str| None;
    // an operator list whose argument arrays are missing, wrong or huge
    let opl = OpList {
        fn_array: vec![
            ops.construct_path,
            ops.transform,
            ops.paint_form_x_object_begin,
            ops.set_fill_color_n,
            ops.paint_image_x_object,
            ops.set_dash,
            ops.shading_fill,
            ops.restore,
            ops.restore,
            ops.end_marked_content,
            9999,
        ],
        args: vec![
            json!(null),
            json!([1, 2]),
            json!("x"),
            json!(["TilingPattern"]),
            json!([]),
            json!([[1e308, -1e308], 0]),
            json!(["Shading"]),
            json!(null),
            json!(null),
            json!(null),
            json!(7),
        ],
    };
    let input = PageInput {
        view: [0.0, 0.0, 0.0, 0.0],
        rotate: f64::NAN,
        ops: &opl,
        text_items: &[json!(null), json!({"str": "a", "transform": "no"}), json!(7)],
        text_styles: &Value::Null,
        object: &none,
        is_visible: None,
    };
    let r = extract_page(&ops, &input, 10, 10);
    assert!(r.shapes.is_empty() && r.texts.is_empty());
    // a stack of 100000 saves, a path of a million points, an empty page
    let big = OpList { fn_array: vec![ops.save; 100_000], args: vec![Value::Null; 100_000] };
    let input = PageInput { ops: &big, ..input };
    let _ = extract_page(&ops, &input, 10, 10);
    let d: Vec<f64> = (0..300_000).flat_map(|i| [f64::from(u8::from(i != 0)), f64::from(i), 0.0]).collect();
    assert_eq!(subpaths(&d, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).len(), 1);
    assert_eq!(subpaths(&[], &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).len(), 0);
    assert!(clip_region(&[Outline { pts: vec![], convex: true, approx: false }], 10.0, 10.0).is_empty());
    assert!(shading_of(&Value::Null, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).is_none());
    assert!(read_pattern(&ops, None, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0], &mut Budget::default()).color.is_none());
}

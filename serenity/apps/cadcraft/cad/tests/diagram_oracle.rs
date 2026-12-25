//! diagram.js against its JavaScript. `tests/data/diagram_oracle.json` was made by running the 0.16.0 module under node
//! (`dg_oracle.mjs`, kept with the worker's scratch files): `parseDiagram` on about 60 inputs of every language (hostile ones
//! included), then `layoutGraph`, `nodeSize` and `diagramEntities` on every result that parsed, and `inflateDrawio` on
//! compressed and broken draw.io files. Numbers are compared to 1e-9.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cc_cad::diagram::*;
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
fn bx(b: &Option<BoxR>) -> Value {
    b.as_ref().map_or(Value::Null, |b| json!({"x": b.x, "y": b.y, "w": b.w, "h": b.h}))
}
fn graph_v(g: &Graph) -> Value {
    let nodes: Vec<Value> = g
        .nodes
        .iter()
        .map(|n| {
            let mut o = json!({"id": n.id, "label": n.label, "shape": n.shape});
            if let Some(gr) = &n.group {
                o["group"] = json!(gr);
            }
            if n.bx.is_some() {
                o["box"] = bx(&n.bx);
            }
            o
        })
        .collect();
    let edges: Vec<Value> = g
        .edges
        .iter()
        .map(|e| {
            let mut o = json!({"from": e.from, "to": e.to, "label": e.label, "arrow": e.arrow, "dashed": e.dashed});
            if g.drawio {
                o["via"] = Value::Array(e.via.iter().map(|p| json!({"x": p.0, "y": p.1})).collect());
                o["ortho"] = json!(e.ortho);
            }
            o
        })
        .collect();
    let mut o = json!({"dir": g.dir, "nodes": nodes, "edges": edges});
    if g.drawio {
        o["drawio"] = json!(true);
    }
    if !g.groups.is_empty() {
        o["groups"] = Value::Array(
            g.groups
                .iter()
                .map(|x| {
                    let mut v = json!({"id": x.id, "label": x.label, "parent": x.parent});
                    if x.bx.is_some() {
                        v["box"] = bx(&x.bx);
                    }
                    v
                })
                .collect(),
        );
    }
    if g.sequence {
        o["sequence"] = json!(true);
    }
    o
}
fn layout_v(l: &Layout, seq: bool) -> Value {
    let mut o = json!({
        "nodes": l.nodes.iter().map(|n| json!({"id": n.id, "x": n.x, "y": n.y, "w": n.w, "h": n.h})).collect::<Vec<_>>(),
        "edges": l.edges.iter().map(|e| json!({"i": e.i, "pts": e.pts.iter().map(|p| json!({"x": p.0, "y": p.1})).collect::<Vec<_>>(),
            "label": e.label.as_ref().map_or(Value::Null, |x| json!({"x": x.x, "y": x.y, "vertical": x.vertical}))})).collect::<Vec<_>>(),
        "bounds": {"minX": l.min_x, "maxX": l.max_x, "minY": l.min_y, "maxY": l.max_y},
    });
    if !l.groups.is_empty() {
        o["groups"] = Value::Array(
            l.groups
                .iter()
                .map(|g| json!({"id": g.id, "label": g.label, "x0": g.x0, "x1": g.x1, "y0": g.y0, "y1": g.y1, "depth": g.depth}))
                .collect(),
        );
    }
    if seq {
        o["lifelines"] = Value::Array(l.lifelines.iter().map(|p| json!({"x": p.0, "y0": p.1, "y1": p.2})).collect());
    }
    o
}
fn ent_v(e: &Ent) -> Value {
    match e {
        Ent::Poly { layer, closed, linetype, pts, diagram } => {
            let mut o = json!({"type": "poly", "layer": layer, "color": null, "closed": closed, "pts": pts.iter().map(|p| json!({"x": p.0, "y": p.1, "b": p.2})).collect::<Vec<_>>()});
            if let Some(l) = linetype {
                o["linetype"] = json!(l);
            }
            if let Some(d) = diagram {
                o["diagram"] = json!(d);
            }
            o
        }
        Ent::Text { layer, x, y, h, rot, s, ha, va, wf } => {
            json!({"type": "text", "layer": layer, "color": null, "x": x, "y": y, "h": h, "rot": rot, "s": s, "ha": ha, "va": va, "wf": wf})
        }
        Ent::Hatch { layer, solid, loops } => json!({"type": "hatch", "layer": layer, "color": null, "solid": solid, "loops": loops}),
    }
}
/// The long inputs the oracle file does not carry as text.
fn generated(name: &str) -> String {
    match name {
        "m12" => format!("graph LR\n{}", (0..40).map(|i| format!(" N{i} --> N{}", (i * 7 + 3) % 40)).collect::<Vec<_>>().join("\n")),
        "h3" => format!("graph TD\n{}", (0..450).map(|i| format!(" N{i} --> M{i}")).collect::<Vec<_>>().join("\n")),
        "h4" => (0..1300).map(|_| "a -> b").collect::<Vec<_>>().join("\n"),
        "h5" => "x".repeat(401_000),
        "h6" => format!("{}{}\na -> b", "{".repeat(50), "\n}".repeat(50)),
        other => panic!("no generator for {other}"),
    }
}
fn oracle() -> Value {
    serde_json::from_str(include_str!("data/diagram_oracle.json")).unwrap()
}

#[test]
fn parse_layout_and_draw_match_the_javascript() {
    let o = oracle();
    let th = 5.0;
    for c in o["cases"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let text = c["text"].as_str().map_or_else(|| generated(name), String::from);
        let r = &c["res"];
        let got = parse_diagram(&text, c["format"].as_str().unwrap());
        if r.get("threw").is_some() {
            // the JavaScript throws a TypeError for a PlantUML name that cleans to nothing; the Rust says so
            assert_eq!(got, Parsed::Fail { error: "internal".into(), format: None }, "{name}");
            continue;
        }
        match got {
            Parsed::Fail { error, format } => {
                assert!(!r["ok"].as_bool().unwrap(), "{name}: the JavaScript parsed it");
                assert_eq!(error, r["error"].as_str().unwrap(), "{name}");
                assert_eq!(format.as_deref(), r["format"].as_str(), "{name}");
            }
            Parsed::Ok { format, graph, skipped, needs, maybe } => {
                assert!(r["ok"].as_bool().unwrap(), "{name}: the JavaScript refused it: {r}");
                assert_eq!(format, r["format"].as_str().unwrap(), "{name}");
                same(&graph_v(&graph), &r["graph"], &format!("{name} graph"));
                assert_eq!(skipped as u64, r["skipped"].as_u64().unwrap(), "{name} skipped");
                let want_needs: Vec<String> =
                    r["needs"].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default();
                assert_eq!(needs, want_needs, "{name} needs");
                assert_eq!(maybe, r["maybe"].as_bool().unwrap_or(false), "{name} maybe");
                let lay = layout_graph(&graph, th);
                same(&layout_v(&lay, graph.sequence), &c["layout"], &format!("{name} layout"));
                let ents: Vec<Value> = diagram_entities(&graph, &lay, 10.0, 20.0, th, "L").iter().map(ent_v).collect();
                same(&Value::Array(ents), &c["ents"], &format!("{name} entities"));
                let sizes: Vec<Value> = graph.nodes.iter().map(|n| json!([node_size(n, th).0, node_size(n, th).1])).collect();
                let want: Vec<Value> = c["sizes"].as_array().unwrap().iter().map(|s| json!([s["w"], s["h"]])).collect();
                same(&Value::Array(sizes), &Value::Array(want), &format!("{name} sizes"));
            }
        }
    }
}

#[test]
fn compressed_drawio_is_opened() {
    for c in oracle()["inflate"].as_array().unwrap() {
        let text = c["text"].as_str().unwrap();
        let out = inflate_drawio(text);
        assert_eq!(out, c["out"].as_str().unwrap(), "inflate of {text:.60}");
        match parse_diagram(&out, "auto") {
            Parsed::Ok { graph, .. } => {
                assert!(c["ok"].as_bool().unwrap());
                let labels: Vec<Value> = graph.nodes.iter().map(|n| json!(n.label)).collect();
                assert_eq!(Value::Array(labels), c["blocks"]);
            }
            Parsed::Fail { error, .. } => assert_eq!(Some(error.as_str()), c["err"].as_str()),
        }
    }
}

#[test]
fn hostile_text_does_not_panic() {
    let long = "a -> b\n".repeat(10);
    for t in [
        "\u{0}",
        "<",
        "<<<<<<",
        "<mxfile",
        "<mxGraphModel><root><mxCell",
        "[[[[",
        "(((",
        "graph TD\n A((",
        "@startuml\n[ --> ]\n@enduml",
        "@startuml\n<<x>> <<\n@enduml",
        "a -> \"unterminated",
        "\"",
        "'",
        "`",
        "-->",
        "<-->",
        "A &",
        "subgraph",
        "graph TD\nsubgraph [\n",
        "sequenceDiagram\n->>: ",
        "participant",
        "&#xFFFFFFFFFFFF;",
        "a: { shape: }",
        ".shape:",
        &long,
    ] {
        for f in ["auto", "mermaid", "d2", "plantuml", "csv", "drawio", "nonsense"] {
            if let Parsed::Ok { graph, .. } = parse_diagram(t, f) {
                let l = layout_graph(&graph, 5.0);
                let _ = diagram_entities(&graph, &l, 0.0, 0.0, 5.0, "L");
            }
        }
    }
    // nesting deeper than 64 elements is refused, not recursed into
    let deep = format!("{}{}", "<a>".repeat(100), "</a>".repeat(100));
    assert!(matches!(parse_diagram(&deep, "drawio"), Parsed::Fail { .. }));
    assert_eq!(inflate_raw(&[0xff, 0xff, 0xff], 100), None);
    assert_eq!(inflate_raw(&[], 100), None);
}

/// 400 random statements (`dg_fuzz.mjs`, a fixed seed) in the token soup of each line language: the Rust must read the same graph
/// (or refuse for the same reason) as the JavaScript.
#[test]
fn random_statements_read_the_same() {
    let o: Value = serde_json::from_str(include_str!("data/diagram_fuzz.json")).unwrap();
    for (i, c) in o.as_array().unwrap().iter().enumerate() {
        let text = c["text"].as_str().unwrap();
        let r = &c["res"];
        let got = parse_diagram(text, c["fmt"].as_str().unwrap());
        if r.get("threw").is_some() {
            assert_eq!(got, Parsed::Fail { error: "internal".into(), format: None }, "fuzz {i}: {text:?}");
            continue;
        }
        match got {
            Parsed::Fail { error, .. } => {
                assert!(!r["ok"].as_bool().unwrap(), "fuzz {i}: the JavaScript parsed {text:?}");
                assert_eq!(error, r["error"].as_str().unwrap(), "fuzz {i}: {text:?}");
            }
            Parsed::Ok { graph, skipped, needs, maybe, .. } => {
                assert!(r["ok"].as_bool().unwrap(), "fuzz {i}: the JavaScript refused {text:?}");
                same(&graph_v(&graph), &r["graph"], &format!("fuzz {i} {text:?}"));
                assert_eq!(skipped as u64, r["skipped"].as_u64().unwrap(), "fuzz {i} skipped: {text:?}");
                let want: Vec<String> =
                    r["needs"].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default();
                assert_eq!(needs, want, "fuzz {i}: {text:?}");
                assert_eq!(maybe, r["maybe"].as_bool().unwrap_or(false), "fuzz {i}: {text:?}");
            }
        }
    }
}

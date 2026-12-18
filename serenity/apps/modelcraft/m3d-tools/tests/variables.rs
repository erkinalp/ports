//! Ported from `modelcraft-v0.14.0/tests/tools/modelcraft-test/test-variables.mjs` (variables.js, lencalc.js's name
//! lookup, units.js parseLength/parseValue with names, the model's variables key).

use cc_m3d::lencalc::{CalcResult, NameValue, calc, has_arithmetic, names_in};
use cc_m3d::model::Model;
use cc_m3d::variables::*;
use cc_m3d_tools::units::*;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}
fn c12(a: f64, b: f64) -> bool {
    close(a, b, 1e-12)
}
fn atom_mm() -> impl FnMut(&str) -> Option<cc_m3d::lencalc::AtomValue> {
    |x: &str| length_atom_value(x, "mm")
}

#[test]
fn variables_names_eval_and_calculator() {
    let is_unit = |n: &str| taken_name(n);
    for n in ["width", "shelf", "half", "ancho", "Höhe", "ширина", "幅", "_a1", "side_2"] {
        assert_eq!(name_problem(n, &is_unit), None, "{n} is a name");
    }
    for n in ["m", "mm", "MM", "ft", "in", "cm", "km", "yd", "mil", "e3", "x3", "x", "abs", "floor"] {
        assert_eq!(name_problem(n, &is_unit), Some("unit"), "{n} is refused");
    }
    for n in ["2a", "a b", "a-b", "a.b", "=a"] {
        assert_eq!(name_problem(n, &is_unit), Some("chars"), "{n} is refused");
    }
    assert_eq!(name_key("Caf\u{00C9}"), name_key("CAFE\u{0301}"), "names compare without case and Unicode-normalized");

    let mut atom = atom_mm();
    let vars = vec![
        Variable { name: "inner".into(), text: "half - shelf".into() },
        Variable { name: "half".into(), text: "width/2".into() },
        Variable { name: "width".into(), text: "2.4m".into() },
        Variable { name: "shelf".into(), text: "18mm".into() },
        Variable { name: "n".into(), text: "3".into() },
    ];
    let r = eval_all(&vars, &mut atom, 0.001);
    assert!(r.errors.is_empty());
    let inner = r.values.get("inner").cloned().unwrap();
    assert!(c12(inner.value, 1.182) && inner.unit, "inner 1.182m: {:?}", inner);
    let n = r.values.get("n").cloned().unwrap();
    assert!(!n.unit && n.value == 3.0, "a plain number stays a number");
    let vars = vec![
        Variable { name: "a".into(), text: "b*2".into() },
        Variable { name: "b".into(), text: "a/2".into() },
        Variable { name: "c".into(), text: "a+1".into() },
        Variable { name: "d".into(), text: "nothing+1".into() },
        Variable { name: "e".into(), text: "e+1".into() },
    ];
    let r = eval_all(&vars, &mut atom, 0.001);
    assert_eq!(r.errors.get("a").map(|e| e.code.as_str()), Some("loop"));
    assert_eq!(r.errors.get("b").map(|e| e.code.as_str()), Some("loop"));
    assert_eq!(r.errors.get("e").map(|e| e.code.as_str()), Some("loop"));
    assert_eq!(r.errors.get("c").map(|e| e.code.as_str()), Some("broken"));
    assert_eq!(r.errors.get("d").map(|e| (e.code.as_str(), e.text.as_str())), Some(("name", "nothing")));
    let mut chain: Vec<Variable> =
        (0..1500).map(|i| Variable { name: format!("v{i}"), text: if i == 0 { "0".into() } else { format!("v{}+1", i - 1) } }).collect();
    chain.reverse();
    let r = eval_all(&chain, &mut atom, 0.001);
    assert!(r.errors.is_empty());
    assert_eq!(r.values.get("v1499").map(|v| v.value), Some(1499.0));

    let vars = vec![
        Variable { name: "width".into(), text: "2.4m".into() },
        Variable { name: "shelf".into(), text: "18mm".into() },
        Variable { name: "count".into(), text: "3".into() },
    ];
    let names = variable_names(&vars, "mm");
    let n = names.as_ref();
    assert!(close(parse_length_named("=width/2", "mm", n).unwrap(), 1.2, 1e-12));
    assert!(close(parse_length_named("width-2*shelf", "mm", n).unwrap(), 2.364, 1e-12));
    assert!(close(parse_length_named("WIDTH", "mm", n).unwrap(), 2.4, 1e-12));
    let v = parse_value_named("=width/2,shelf*10", "mm", n).unwrap();
    assert!(matches!(&v, Value::List(vs) if c12(vs[0], 1.2) && c12(vs[1], 0.18)), "{v:?}");
    let v = parse_value_named("<width,0,=shelf>", "mm", n).unwrap();
    assert!(matches!(&v, Value::Rel(p) if c12(p[0], 2.4) && c12(p[2], 0.018)), "{v:?}");
    assert!(close(parse_length_named("count*shelf", "mm", n).unwrap(), 0.054, 1e-12));
    assert!(close(parse_length_named("count+1m", "mm", n).unwrap(), 1.003, 1e-12));
    let v = parse_value_named("=count", "mm", n).unwrap();
    assert_eq!(v.kind(), "len");
    assert!(matches!(&v, Value::Len { v: x, num: Some(y) } if c12(*x, 0.003) && c12(*y, 3.0)), "{v:?}");
    let v = parse_value_named("width*shelf", "mm", n).unwrap();
    assert!(matches!(v, Value::Error(m) if m.contains("area")));
    let v = parse_value_named("=widht/2", "mm", n).unwrap();
    match v {
        Value::Error(m) => assert!(m.contains("no variable called widht") && m.contains("width"), "{m}"),
        other => panic!("expected error, got {other:?}"),
    }
    let v = parse_value_named("widht,shelf", "mm", n).unwrap();
    assert!(matches!(v, Value::Error(m) if m.contains("widht")));
    assert_eq!(parse_value("3x", "mm").unwrap().kind(), "array");
    assert_eq!(parse_value("*3", "mm").unwrap().kind(), "array");
    assert_eq!(parse_value("/3", "mm").unwrap().kind(), "divide");
    assert_eq!(parse_value("24s", "mm").unwrap().kind(), "sides");
    assert!(close(parse_length_named("2*450mm", "mm", n).unwrap(), 0.9, 1e-12));
    assert!(close(parse_length_named("=2*450mm", "mm", n).unwrap(), 0.9, 1e-12));
    assert!(close(parse_length_named("=3m", "mm", n).unwrap(), 3.0, 1e-12));
    assert!(close(parse_length_named("round(width/7)", "mm", n).unwrap(), (2.4_f64 / 7.0).round(), 1e-12));

    let fv = vec![
        Variable { name: "wall".into(), text: "12' 6 1/2\"".into() },
        Variable { name: "stud".into(), text: "1 1/2\"".into() },
        Variable { name: "gap".into(), text: "16".into() },
    ];
    let fnames = variable_names(&fv, "ft-in");
    let fnm = fnames.as_ref();
    assert!(close(parse_length_named("wall-2*stud", "ft-in", fnm).unwrap(), (150.5 - 3.0) * IN, 1e-12));
    assert!(close(parse_length_named("=gap+stud", "ft-in", fnm).unwrap(), 17.5 * IN, 1e-12));
    assert!(close(parse_length_named("12'-wall/2", "ft-in", fnm).unwrap(), (144.0 - 75.25) * IN, 1e-12));

    assert_eq!(parse_length_named("width", "mm", None), None);
    assert_eq!(parse_value_named("width", "mm", None), None);
    let v = parse_value_named("=width", "mm", None).unwrap();
    assert!(matches!(v, Value::Error(m) if m.contains("no variable called width")));
    let mut no_atom = |_x: &str| -> Option<cc_m3d::lencalc::AtomValue> { None };
    let pc = calc("width", &mut no_atom, 500, 50, 1.0, None);
    assert!(matches!(pc, CalcResult::Err { code: "length", .. }));
    assert!(has_arithmetic("2+3") && !has_arithmetic("2"));
    assert_eq!(names_in("=width/2 + shelf"), vec!["width", "shelf"]);

    // changes to the list
    let is_unit = |n: &str| taken_name(n);
    let mut list: Vec<Variable> = Vec::new();
    for (n, tx) in [("width", "2.4m"), ("shelf", "=18mm"), ("half", "width/2")] {
        let mut a = atom_mm();
        let r = add_variable(&list, n, tx, &mut a, 0.001, &is_unit);
        assert!(r.ok, "{r:?}");
        list = r.vars;
    }
    assert_eq!(list.get(1).map(|v| v.text.as_str()), Some("18mm"));
    let mut a = atom_mm();
    let x = set_text(&list, "width", "half*2", &mut a, 0.001);
    assert!(!x.ok && x.code == "loop", "{x:?}");
    let mut a = atom_mm();
    assert_eq!(add_variable(&list, "WIDTH", "1", &mut a, 0.001, &is_unit).code, "exists");
    let mut a = atom_mm();
    assert_eq!(add_variable(&list, "mm", "1", &mut a, 0.001, &is_unit).code, "badname_unit");
    let mut a = atom_mm();
    assert_eq!(add_variable(&list, "q", "nope", &mut a, 0.001, &is_unit).code, "name");
    let x = rename_variable(&list, "width", "breite", &is_unit);
    assert!(x.ok && x.vars.get(2).map(|v| v.text.as_str()) == Some("breite/2"), "{x:?}");
    assert_eq!(used_in("=width/2,shelf*10", &list), vec!["width", "shelf"]);
    assert_eq!(to_csv(&list[..2]), "width,2.4m\nshelf,18mm");
    let rows = parse_csv("name,value\n\"half\",\"width/2\"\nwidth\t3m\nmm,1\nloop,loop\nin2,\"6 1/2\"\"\"\nlater,deep*2\ndeep;width");
    let mut a = atom_mm();
    let m = import_rows(&[Variable { name: "width".into(), text: "2.4m".into() }], &rows, &mut a, 0.001, &is_unit);
    assert_eq!((m.changed, m.added), (1, 4), "{m:?}");
    assert_eq!(m.skipped.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["mm", "loop"], "{m:?}");
    assert_eq!(m.vars.iter().find(|q| q.name == "in2").map(|q| q.text.as_str()), Some("6 1/2\""));

    // the file
    let mut model = Model::new();
    assert!(!model.to_json_string(false).contains("\"variables\""));
    let list2 = list.clone();
    model
        .change("v", |mm| {
            mm.variables = list2;
            Ok(())
        })
        .unwrap();
    let j: serde_json::Value = serde_json::from_str(&model.to_json_string(false)).unwrap();
    let mut b = Model::new();
    b.load(&j, false).unwrap();
    assert_eq!(b.variables, list);
    model.undo().unwrap();
    assert!(model.variables.is_empty());
    model.redo().unwrap();
    assert_eq!(model.variables.len(), 3);
    let mut c = Model::new();
    let mut j2 = j.clone();
    j2["variables"] =
        serde_json::json!([{"name":"1bad","text":"1"},{"name":"a","text":5},null,{"name":"ok","text":"1"},{"name":"OK","text":"2"}]);
    c.load(&j2, false).unwrap();
    assert_eq!(c.variables.len(), 1);
    assert_eq!(c.variables[0].name, "ok");
    c.reset();
    assert!(c.variables.is_empty());
    let _ = NameValue::Broken;
}

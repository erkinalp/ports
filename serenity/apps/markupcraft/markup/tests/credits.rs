//! `report/credits.js` against the JS module run under node: stepString, fromIfcText (psets and values, a quote
//! escape), dxfString, fromDxfText (two INSERTs), fromFile (dwg/txt/ifc/dxf/binary DXF with and without dxfText),
//! merge (sources combined/sorted), line, split, wrapText, creditRows, creditsTable and gather.

use cc_markup::credits::*;
use cc_markup::json::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_credits() {
    assert_eq!(LIBRARY_PSET, "CadCraft_LibraryItem");
    assert_eq!(
        stringify(&dxf_tags()),
        stringify(&want(
            r##"{"uuid":"CC-ITEM-UUID","ver":"CC-ITEM-VER","name":"CC-ITEM-NAME","license":"CC-LICENSE","attribution":"CC-ATTRIB","url":"CC-LICENSE-URL"}"##
        ))
    );
    assert_eq!(MAX_SCAN_BYTES, 256 * 1024 * 1024);
    assert_eq!(step_string(&Value::from("a''b")), "a'b");
    assert_eq!(step_string(&Value::from("X\\X2\\00E9\\X0\\Y")), "XéY");
    assert_eq!(step_string(&Value::from("a\\X\\E9b")), "aéb");
    assert_eq!(step_string(&Value::from("S\\S\\Ab")), "SÁb");
    assert_eq!(step_string(&Value::from("plain")), "plain");
    let ifc = "#1=IFCPROPERTYSINGLEVALUE('ItemUuid','',IFCIDENTIFIER('u1'),$);\n#2=IFCPROPERTYSINGLEVALUE('ItemVersion','',IFCINTEGER(3),$);\n#3=IFCPROPERTYSINGLEVALUE('License','',IFCTEXT('CC-BY-4.0'),$);\n#4=IFCPROPERTYSINGLEVALUE('Attribution','',IFCTEXT('A. Person'),$);\n#5=IFCPROPERTYENUMERATEDVALUE('',(IFCLABEL('x')),IFCPROPERTYENUMERATION((IFCLABEL('a'))));\n#10=IFCPROPERTYSET('g1',$,'CadCraft_LibraryItem',(#1,#2,#3,#4));\n#20=IFCPROPERTYSINGLEVALUE('ItemUuid','',IFCIDENTIFIER('u2'),$);\n#21=IFCPROPERTYSINGLEVALUE('Attribution','',IFCTEXT('It''s a thing'),$);\n#30=IFCPROPERTYSET('g2',$,'CadCraft_LibraryItem',(#20,#21));\n#40=IFCPROPERTYSET('g3',$,'Other',(#1));\nEND-ISO-10303-21;";
    assert_eq!(
        stringify(&Value::Array(from_ifc_text(ifc, "model.ifc"))),
        stringify(&want(
            r##"[{"uuid":"u1","version":3,"name":"","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["model.ifc"]},{"uuid":"u2","version":0,"name":"","license":"","attribution":"It's a thing","url":"","sources":["model.ifc"]}]"##
        ))
    );
    assert!(from_ifc_text("#1=I;", "x").is_empty());
    assert_eq!(dxf_string(&Value::from("a\\U+00E9b")), "aéb");
    assert_eq!(dxf_string(&Value::from("plain")), "plain");
    let dxf = "0\r\nSECTION\r\n2\r\nENTITIES\r\n0\r\nINSERT\r\n2\r\nBLOCK\r\n1\r\nx\r\n0\r\nATTRIB\r\n2\r\nCC-ITEM-UUID\r\n1\r\nuuid-1\r\n2\r\nCC-ITEM-VER\r\n1\r\n2\r\n2\r\nCC-LICENSE\r\n1\r\nCC-BY-4.0\r\n2\r\nCC-ATTRIB\r\n1\r\nAn Artist\r\n0\r\nSEQEND\r\n0\r\nINSERT\r\n2\r\nBLOCK\r\n0\r\nATTRIB\r\n2\r\nCC-ATTRIB\r\n1\r\nThird\r\n0\r\nSEQEND\r\n0\r\nENDSEC\r\n0\r\nEOF";
    assert_eq!(
        stringify(&Value::Array(from_dxf_text(dxf, "dwg1.dxf"))),
        stringify(&want(
            r##"[{"uuid":"","version":0,"name":"","license":"","attribution":"An Artist","url":"","sources":["dwg1.dxf"]},{"uuid":"","version":0,"name":"","license":"","attribution":"Third","url":"","sources":["dwg1.dxf"]}]"##
        ))
    );
    assert!(from_dxf_text("0\nENDSEC", "x").is_empty());
    assert_eq!(from_file("a.dwg", &[1], None)["checked"], Value::Bool(false));
    assert_eq!(from_file("a.txt", &[1], None)["checked"], Value::Bool(true));
    assert_eq!(from_file("a.txt", &[1], None)["entries"].as_array().map(|a| a.len()).unwrap_or(0), 0);
    assert_eq!(from_file("a.ifc", &[], None)["checked"], Value::Bool(false));
    let mut bin = b"AutoCAD Binary DXF\r\n".to_vec();
    bin.push(1);
    assert_eq!(from_file("a.dxf", &bin, None)["checked"], Value::Bool(false));
    let conv = |_: &[u8]| dxf.to_string();
    assert_eq!(from_file("a.dxf", &bin, Some(&conv))["entries"].as_array().map(|a| a.len()).unwrap_or(0), 2);
    assert_eq!(
        stringify(&from_file("m.ifc", ifc.as_bytes(), None)),
        stringify(&want(
            r##"{"entries":[{"uuid":"u1","version":3,"name":"","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["m.ifc"]},{"uuid":"u2","version":0,"name":"","license":"","attribution":"It's a thing","url":"","sources":["m.ifc"]}],"checked":true}"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(merge(&want(
            r##"[[{"uuid":"u1","version":2,"name":"Sink","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["a.ifc"]}],[{"uuid":"u1","version":2,"name":"","license":"","attribution":"","url":"https://x","sources":["b.ifc"]},{"attribution":"Text Only","sources":["c.dxf"]}]]"##
        )))),
        stringify(&want(
            r##"[{"uuid":"u1","version":2,"name":"Sink","license":"CC-BY-4.0","attribution":"A. Person","url":"https://x","sources":["a.ifc","b.ifc"]},{"attribution":"Text Only","sources":["c.dxf"]}]"##
        ))
    );
    assert!(merge(&want(r##"[[]]"##)).is_empty());
    assert_eq!(
        stringify(&Value::Array(merge(&want(
            r##"[[{"source":"s.ifc","uuid":"u9","license":"CC0-1.0"}],[{"uuid":"u9","name":"N","version":1}]]"##
        )))),
        stringify(&want(
            r##"[{"uuid":"u9","version":1,"name":"N","license":"","attribution":"","url":"","sources":[]},{"uuid":"u9","version":0,"name":"","license":"CC0-1.0","attribution":"","url":"","sources":["s.ifc"]}]"##
        ))
    );
    let e1 =
        want(r##"{"uuid":"u1","version":2,"name":"Sink","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["a.ifc"]}"##);
    assert_eq!(
        stringify(&line(&want(
            r##"{"uuid":"u1","version":2,"name":"Sink","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["a.ifc"]}"##
        ))),
        stringify(&want(r##""A. Person""##))
    );
    assert_eq!(stringify(&line(&want(r##"{"name":"N","license":"CC-BY"}"##))), stringify(&want(r##""“N”, CC-BY""##)));
    assert_eq!(stringify(&line(&want(r##"{"uuid":"u","license":""}"##))), stringify(&want(r##""“u”""##)));
    assert_eq!(stringify(&line(&want(r##"{"license":"MIT"}"##))), stringify(&want(r##""MIT""##)));
    assert_eq!(
        stringify(&line(&want(
            r##"{"uuid":"u1","version":2,"name":"","license":"","attribution":"","url":"https://x","sources":["b.ifc"]}"##
        ))),
        stringify(&want(r##""“u1”""##))
    );
    assert_eq!(
        stringify(&split(&want(
            r##"[{"uuid":"u1","version":2,"name":"Sink","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["a.ifc"]},{"uuid":"u2","version":2,"name":"Sink","license":"CC0-1.0","attribution":"A. Person","url":"","sources":["a.ifc"]},{"uuid":"u3","version":2,"name":"Sink","license":"","attribution":"A. Person","url":"","sources":["a.ifc"]}]"##
        ))),
        stringify(&want(
            r##"{"required":[{"uuid":"u1","version":2,"name":"Sink","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["a.ifc"]}],"welcome":[{"uuid":"u2","version":2,"name":"Sink","license":"CC0-1.0","attribution":"A. Person","url":"","sources":["a.ifc"]},{"uuid":"u3","version":2,"name":"Sink","license":"","attribution":"A. Person","url":"","sources":["a.ifc"]}]}"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(wrap_text("one two three four five", 10).into_iter().map(Value::String).collect())),
        stringify(&want(r##"["one two","three four","five"]"##))
    );
    assert_eq!(
        stringify(&Value::Array(wrap_text("abcdefghijklmnop q", 10).into_iter().map(Value::String).collect())),
        stringify(&want(r##"["abcdefghij","klmnop q"]"##))
    );
    assert_eq!(stringify(&Value::Array(wrap_text("", 5).into_iter().map(Value::String).collect())), stringify(&want(r##"[]"##)));
    assert_eq!(
        stringify(&Value::Array(wrap_text("a  b   c", 10).into_iter().map(Value::String).collect())),
        stringify(&want(r##"["a b c"]"##))
    );
    assert_eq!(
        stringify(&Value::Array(credit_rows(
            &want(
                r##"[{"uuid":"u1","version":2,"name":"Sink","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["a.ifc"]},{"uuid":"u2","version":2,"name":"Sink","license":"CC0-1.0","attribution":"A very long welcome credit that wraps over several lines indeed yes it does","url":"","sources":["a.ifc"]}]"##
            ),
            20
        ))),
        stringify(&want(
            r##"[["CC-BY-4.0","A. Person"],["CC0-1.0","A very long welcome"],["","credit that wraps"],["","over several lines"],["","indeed yes it does"]]"##
        ))
    );
    assert_eq!(
        stringify(&credits_table(
            &want(r##"["License","Credit"]"##),
            &want(r##"[["-","Some short credit"],["","wrapped"],["","line"],["CC-BY","Another credit"]]"##),
            2.5
        )),
        stringify(&want(
            r##"{"lines":[{"x1":0,"y1":0,"x2":43.2,"y2":0},{"x1":0,"y1":-4.75,"x2":43.2,"y2":-4.75},{"x1":0,"y1":-19,"x2":43.2,"y2":-19},{"x1":0,"y1":-23.75,"x2":43.2,"y2":-23.75},{"x1":0,"y1":0,"x2":0,"y2":-23.75},{"x1":13.85,"y1":0,"x2":13.85,"y2":-23.75},{"x1":43.2,"y1":0,"x2":43.2,"y2":-23.75}],"texts":[{"x":1.5,"y":-3.625,"h":2.5,"s":"License"},{"x":15.35,"y":-3.625,"h":2.5,"s":"Credit"},{"x":1.5,"y":-8.375,"h":2.5,"s":"-"},{"x":15.35,"y":-8.375,"h":2.5,"s":"Some short credit"},{"x":15.35,"y":-13.125,"h":2.5,"s":"wrapped"},{"x":15.35,"y":-17.875,"h":2.5,"s":"line"},{"x":1.5,"y":-22.625,"h":2.5,"s":"CC-BY"},{"x":15.35,"y":-22.625,"h":2.5,"s":"Another credit"}],"width":43.2,"height":23.75}"##
        ))
    );
    assert_eq!(
        stringify(&gather(
            &want(
                r##"{"members":[{"app":"markupcraft","name":"m.ifc","bytes":[35,49,61,73,70,67,80,82,79,80,69,82,84,89,83,73,78,71,76,69,86,65,76,85,69,40,39,73,116,101,109,85,117,105,100,39,44,39,39,44,73,70,67,73,68,69,78,84,73,70,73,69,82,40,39,117,49,39,41,44,36,41,59,10,35,50,61,73,70,67,80,82,79,80,69,82,84,89,83,73,78,71,76,69,86,65,76,85,69,40,39,73,116,101,109,86,101,114,115,105,111,110,39,44,39,39,44,73,70,67,73,78,84,69,71,69,82,40,51,41,44,36,41,59,10,35,51,61,73,70,67,80,82,79,80,69,82,84,89,83,73,78,71,76,69,86,65,76,85,69,40,39,76,105,99,101,110,115,101,39,44,39,39,44,73,70,67,84,69,88,84,40,39,67,67,45,66,89,45,52,46,48,39,41,44,36,41,59,10,35,52,61,73,70,67,80,82,79,80,69,82,84,89,83,73,78,71,76,69,86,65,76,85,69,40,39,65,116,116,114,105,98,117,116,105,111,110,39,44,39,39,44,73,70,67,84,69,88,84,40,39,65,46,32,80,101,114,115,111,110,39,41,44,36,41,59,10,35,53,61,73,70,67,80,82,79,80,69,82,84,89,69,78,85,77,69,82,65,84,69,68,86,65,76,85,69,40,39,39,44,40,73,70,67,76,65,66,69,76,40,39,120,39,41,41,44,73,70,67,80,82,79,80,69,82,84,89,69,78,85,77,69,82,65,84,73,79,78,40,40,73,70,67,76,65,66,69,76,40,39,97,39,41,41,41,41,59,10,35,49,48,61,73,70,67,80,82,79,80,69,82,84,89,83,69,84,40,39,103,49,39,44,36,44,39,67,97,100,67,114,97,102,116,95,76,105,98,114,97,114,121,73,116,101,109,39,44,40,35,49,44,35,50,44,35,51,44,35,52,41,41,59,10,35,50,48,61,73,70,67,80,82,79,80,69,82,84,89,83,73,78,71,76,69,86,65,76,85,69,40,39,73,116,101,109,85,117,105,100,39,44,39,39,44,73,70,67,73,68,69,78,84,73,70,73,69,82,40,39,117,50,39,41,44,36,41,59,10,35,50,49,61,73,70,67,80,82,79,80,69,82,84,89,83,73,78,71,76,69,86,65,76,85,69,40,39,65,116,116,114,105,98,117,116,105,111,110,39,44,39,39,44,73,70,67,84,69,88,84,40,39,73,116,39,39,115,32,97,32,116,104,105,110,103,39,41,44,36,41,59,10,35,51,48,61,73,70,67,80,82,79,80,69,82,84,89,83,69,84,40,39,103,50,39,44,36,44,39,67,97,100,67,114,97,102,116,95,76,105,98,114,97,114,121,73,116,101,109,39,44,40,35,50,48,44,35,50,49,41,41,59,10,35,52,48,61,73,70,67,80,82,79,80,69,82,84,89,83,69,84,40,39,103,51,39,44,36,44,39,79,116,104,101,114,39,44,40,35,49,41,41,59,10,69,78,68,45,73,83,79,45,49,48,51,48,51,45,50,49,59]},{"app":"other","name":"d.dwg","bytes":[1]},{"app":"x","name":"z.dxf","bytes":[48,13,10,83,69,67,84,73,79,78,13,10,50,13,10,69,78,84,73,84,73,69,83,13,10,48,13,10,73,78,83,69,82,84,13,10,50,13,10,66,76,79,67,75,13,10,49,13,10,120,13,10,48,13,10,65,84,84,82,73,66,13,10,50,13,10,67,67,45,73,84,69,77,45,85,85,73,68,13,10,49,13,10,117,117,105,100,45,49,13,10,50,13,10,67,67,45,73,84,69,77,45,86,69,82,13,10,49,13,10,50,13,10,50,13,10,67,67,45,76,73,67,69,78,83,69,13,10,49,13,10,67,67,45,66,89,45,52,46,48,13,10,50,13,10,67,67,45,65,84,84,82,73,66,13,10,49,13,10,65,110,32,65,114,116,105,115,116,13,10,48,13,10,83,69,81,69,78,68,13,10,48,13,10,73,78,83,69,82,84,13,10,50,13,10,66,76,79,67,75,13,10,48,13,10,65,84,84,82,73,66,13,10,50,13,10,67,67,45,65,84,84,82,73,66,13,10,49,13,10,84,104,105,114,100,13,10,48,13,10,83,69,81,69,78,68,13,10,48,13,10,69,78,68,83,69,67,13,10,48,13,10,69,79,70]}],"live":[{"app":"modelcraft","source":"open.mc","items":[{"uuid":"u7","version":1,"name":"Obj","license":"MIT","attribution":"M"}]}]}"##
            ),
            None
        )),
        stringify(&want(
            r##"{"items":[{"uuid":"u1","version":3,"name":"","license":"CC-BY-4.0","attribution":"A. Person","url":"","sources":["m.ifc"]},{"uuid":"","version":0,"name":"","license":"","attribution":"An Artist","url":"","sources":["z.dxf"]},{"uuid":"u2","version":0,"name":"","license":"","attribution":"It's a thing","url":"","sources":["m.ifc"]},{"uuid":"u7","version":1,"name":"Obj","license":"MIT","attribution":"M","url":"","sources":["open.mc"]},{"uuid":"","version":0,"name":"","license":"","attribution":"Third","url":"","sources":["z.dxf"]}],"unchecked":["d.dwg"]}"##
        ))
    );
}

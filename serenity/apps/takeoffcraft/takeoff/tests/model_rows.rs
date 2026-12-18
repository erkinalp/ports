//! `modeltakeoff/rows.js` against the JS module run under node (a t-stub returning the key + its vars): the group table,
//! groupRows in every mode (type/class/level/material/layer/size), sizeText, groupLabel/rowLabel, quantityItems,
//! quantitiesFile, rowsCsv, openingsSchedule, openingsCsv and compare.

use cc_takeoff::jv::stringify;
use cc_takeoff::model_rows::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn t(key: &str, vars: &Value) -> String {
    if vars.is_null() { key.to_string() } else { format!("{key}:{}", stringify(vars)) }
}

#[test]
fn the_model_rows() {
    assert_eq!(MAX_ITEMS, 500.0);
    assert_eq!(BY.to_vec(), ["class", "type", "level", "material", "layer", "size"]);
    assert_eq!(GROUPS.len(), 12);
    let ku = kind_units("metric");
    assert_eq!(ku[0].0, "metric");
    assert_eq!(ku[0].1[2], ("m²", 1.0));
    let ki = kind_units("imperial");
    assert_eq!(ki[0].1[0], ("EA", 1.0));
    assert_eq!(ki[0].1[1].0, "LF");
    let gof = [
        "wall", "wall", "roof", "floor", "footing", "column", "beam", "door", "window", "stair", "railing", "pipe", "room", "other",
        "other",
    ];
    let classes = [
        "IfcWallStandardCase",
        "IfcCurtainWall",
        "IfcRoof",
        "IfcCovering",
        "IfcPile",
        "IfcColumn",
        "IfcMember",
        "IfcDoor",
        "IfcWindow",
        "IfcStairFlight",
        "IfcRailing",
        "IfcDuctSegment",
        "IfcSpace",
        "IfcFurniture",
        "",
    ];
    for (c, g) in classes.iter().zip(gof.iter()) {
        assert_eq!(group_of(c), *g, "{c}");
    }
    let model = want(
        r##"{"elements":[{"id":"e1","cls":"IfcWallStandardCase","type":"Basic Wall","storey":"L1","size":null,"layers":[{"material":"Gypsum board","name":"Gypsum board","thickness":0.0125},{"name":"Studs","thickness":0.09},{"material":"Insulation","thickness":0.05}],"materials":["Gypsum board","Studs"],"box":false,"open":0,"q":{"length":{"v":10,"from":"shape","exact":true},"side":{"v":30,"from":"shape","exact":true},"volume":{"v":0.6,"from":"file","exact":true}}},{"id":"e2","cls":"IfcWall","type":"Basic Wall","storey":"L1","q":{"length":{"v":5,"from":"shape","exact":true},"side":{"v":12,"from":"shape","exact":false},"volume":null},"open":1},{"id":"e3","cls":"IfcDoor","type":"Door","storey":"L1","size":{"w":0.9,"h":2.1},"q":{}},{"id":"e4","cls":"IfcWindow","type":"Window","storey":"L2","size":{"w":1.2,"h":1.5},"q":{}},{"id":"e5","cls":"IfcSlab","type":"Floor","storey":"L1","q":{"plan":{"v":20,"from":"shape","exact":true},"volume":{"v":4,"from":"shape","exact":true}},"layers":[{"material":"Concrete","thickness":0.2}]},{"cls":"IfcFurniture","type":"Chair","storey":"L1","q":{}},{"id":"e7","cls":"IfcPipeSegment","type":"Pipe","storey":"L1","q":{"length":{"v":3,"from":"shape","exact":true}}}]}"##,
    );
    let rows = group_rows(&model, "type");
    assert_eq!(
        stringify(&Value::Array(rows.clone())),
        stringify(&want(
            r##"[{"id":"mt:wall:basic-wall:8dcd791dd875","ids":["e1","e2"],"group":"wall","other":"","cls":["IfcWallStandardCase","IfcWall"],"type":"Basic Wall","storey":"","size":null,"layer":0,"count":2,"boxes":0,"open":1,"kinds":["length","side","volume"],"q":{"length":{"sum":15,"counted":2,"file":0,"shape":2,"rough":0,"layered":0},"side":{"sum":42,"counted":2,"file":0,"shape":2,"rough":1,"layered":0},"volume":{"sum":0.6,"counted":1,"file":1,"shape":0,"rough":0,"layered":0}}},{"id":"mt:floor:floor:fc323229ccb8","ids":["e5"],"group":"floor","other":"","cls":["IfcSlab"],"type":"Floor","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["plan","volume"],"q":{"plan":{"sum":20,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":4,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:door:door:7b1456abc4ba","ids":["e3"],"group":"door","other":"","cls":["IfcDoor"],"type":"Door","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:window:window:80ba8f4bcd2d","ids":["e4"],"group":"window","other":"","cls":["IfcWindow"],"type":"Window","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:pipe:pipe:a55cf86fa60d","ids":["e7"],"group":"pipe","other":"","cls":["IfcPipeSegment"],"type":"Pipe","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["length"],"q":{"length":{"sum":3,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:furniture:chair:c0ab49b2ecb8","ids":[null],"group":"other","other":"IfcFurniture","cls":["IfcFurniture"],"type":"Chair","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(group_rows(&model, "class"))),
        stringify(&want(
            r##"[{"id":"mt:wall:all:134c06c71d4f","ids":["e1","e2"],"group":"wall","other":"","cls":["IfcWallStandardCase","IfcWall"],"type":"","storey":"","size":null,"layer":0,"count":2,"boxes":0,"open":1,"kinds":["length","side","volume"],"q":{"length":{"sum":15,"counted":2,"file":0,"shape":2,"rough":0,"layered":0},"side":{"sum":42,"counted":2,"file":0,"shape":2,"rough":1,"layered":0},"volume":{"sum":0.6,"counted":1,"file":1,"shape":0,"rough":0,"layered":0}}},{"id":"mt:floor:all:33c1510fcc9c","ids":["e5"],"group":"floor","other":"","cls":["IfcSlab"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["plan","volume"],"q":{"plan":{"sum":20,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":4,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:door:all:666130fb82cb","ids":["e3"],"group":"door","other":"","cls":["IfcDoor"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:window:all:fc6442cff5e0","ids":["e4"],"group":"window","other":"","cls":["IfcWindow"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:pipe:all:a73fd84b42de","ids":["e7"],"group":"pipe","other":"","cls":["IfcPipeSegment"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["length"],"q":{"length":{"sum":3,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:furniture:all:99fdbaa52997","ids":[null],"group":"other","other":"IfcFurniture","cls":["IfcFurniture"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(group_rows(&model, "level"))),
        stringify(&want(
            r##"[{"id":"mt:wall:basic-wall-l1:3cb9a636b048","ids":["e1","e2"],"group":"wall","other":"","cls":["IfcWallStandardCase","IfcWall"],"type":"Basic Wall","storey":"L1","size":null,"layer":0,"count":2,"boxes":0,"open":1,"kinds":["length","side","volume"],"q":{"length":{"sum":15,"counted":2,"file":0,"shape":2,"rough":0,"layered":0},"side":{"sum":42,"counted":2,"file":0,"shape":2,"rough":1,"layered":0},"volume":{"sum":0.6,"counted":1,"file":1,"shape":0,"rough":0,"layered":0}}},{"id":"mt:floor:floor-l1:8e64804aee88","ids":["e5"],"group":"floor","other":"","cls":["IfcSlab"],"type":"Floor","storey":"L1","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["plan","volume"],"q":{"plan":{"sum":20,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":4,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:door:door-l1:138f9ffc2018","ids":["e3"],"group":"door","other":"","cls":["IfcDoor"],"type":"Door","storey":"L1","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:window:window-l2:0ebc4e95660e","ids":["e4"],"group":"window","other":"","cls":["IfcWindow"],"type":"Window","storey":"L2","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:pipe:pipe-l1:52a88bf8f69f","ids":["e7"],"group":"pipe","other":"","cls":["IfcPipeSegment"],"type":"Pipe","storey":"L1","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["length"],"q":{"length":{"sum":3,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:furniture:chair-l1:00807ff18822","ids":[null],"group":"other","other":"IfcFurniture","cls":["IfcFurniture"],"type":"Chair","storey":"L1","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(group_rows(&model, "material"))),
        stringify(&want(
            r##"[{"id":"mt:wall:all:c3f56a0d4a72","ids":["e2"],"group":"wall","other":"","cls":["IfcWall"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":1,"kinds":["length","side","volume"],"q":{"length":{"sum":5,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"side":{"sum":12,"counted":1,"file":0,"shape":1,"rough":1,"layered":0},"volume":{"sum":0,"counted":0,"file":0,"shape":0,"rough":0,"layered":0}}},{"id":"mt:wall:gypsum-board:e9bc702cc9aa","ids":["e1"],"group":"wall","other":"","cls":["IfcWallStandardCase"],"type":"Gypsum board","storey":"","size":null,"layer":0.0125,"count":1,"boxes":0,"open":0,"kinds":["length","side","volume"],"q":{"length":{"sum":10,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"side":{"sum":30,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":0.375,"counted":1,"file":0,"shape":1,"rough":0,"layered":1}}},{"id":"mt:wall:insulation:9cc582bf41ca","ids":["e1"],"group":"wall","other":"","cls":["IfcWallStandardCase"],"type":"Insulation","storey":"","size":null,"layer":0.05,"count":1,"boxes":0,"open":0,"kinds":["length","side","volume"],"q":{"length":{"sum":10,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"side":{"sum":30,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":1.5,"counted":1,"file":0,"shape":1,"rough":0,"layered":1}}},{"id":"mt:wall:studs:8d6aa3a0ec64","ids":["e1"],"group":"wall","other":"","cls":["IfcWallStandardCase"],"type":"Studs","storey":"","size":null,"layer":0.09,"count":1,"boxes":0,"open":0,"kinds":["length","side","volume"],"q":{"length":{"sum":10,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"side":{"sum":30,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":2.6999999999999997,"counted":1,"file":0,"shape":1,"rough":0,"layered":1}}},{"id":"mt:floor:concrete:19fc366c9893","ids":["e5"],"group":"floor","other":"","cls":["IfcSlab"],"type":"Concrete","storey":"","size":null,"layer":0.2,"count":1,"boxes":0,"open":0,"kinds":["plan","volume"],"q":{"plan":{"sum":20,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":4,"counted":1,"file":0,"shape":1,"rough":0,"layered":1}}},{"id":"mt:door:all:2228c059ecff","ids":["e3"],"group":"door","other":"","cls":["IfcDoor"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:window:all:43915b653f96","ids":["e4"],"group":"window","other":"","cls":["IfcWindow"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:pipe:all:47d651e916de","ids":["e7"],"group":"pipe","other":"","cls":["IfcPipeSegment"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["length"],"q":{"length":{"sum":3,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:furniture:all:f64bd653f9bc","ids":[null],"group":"other","other":"IfcFurniture","cls":["IfcFurniture"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(group_rows(&model, "layer"))),
        stringify(&want(
            r##"[{"id":"mt:wall:all:c3f56a0d4a72","ids":["e2"],"group":"wall","other":"","cls":["IfcWall"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":1,"kinds":["length","side","volume"],"q":{"length":{"sum":5,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"side":{"sum":12,"counted":1,"file":0,"shape":1,"rough":1,"layered":0},"volume":{"sum":0,"counted":0,"file":0,"shape":0,"rough":0,"layered":0}}},{"id":"mt:wall:gypsum-board-12-5-mm:8bb8c03628e6","ids":["e1"],"group":"wall","other":"","cls":["IfcWallStandardCase"],"type":"Gypsum board, 12.5 mm","storey":"","size":null,"layer":0.0125,"count":1,"boxes":0,"open":0,"kinds":["length","side","volume"],"q":{"length":{"sum":10,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"side":{"sum":30,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":0.375,"counted":1,"file":0,"shape":1,"rough":0,"layered":1}}},{"id":"mt:wall:insulation-50-mm:91dc4508be29","ids":["e1"],"group":"wall","other":"","cls":["IfcWallStandardCase"],"type":"Insulation, 50 mm","storey":"","size":null,"layer":0.05,"count":1,"boxes":0,"open":0,"kinds":["length","side","volume"],"q":{"length":{"sum":10,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"side":{"sum":30,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":1.5,"counted":1,"file":0,"shape":1,"rough":0,"layered":1}}},{"id":"mt:wall:studs-90-mm:8d9ce341e226","ids":["e1"],"group":"wall","other":"","cls":["IfcWallStandardCase"],"type":"Studs, 90 mm","storey":"","size":null,"layer":0.09,"count":1,"boxes":0,"open":0,"kinds":["length","side","volume"],"q":{"length":{"sum":10,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"side":{"sum":30,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":2.6999999999999997,"counted":1,"file":0,"shape":1,"rough":0,"layered":1}}},{"id":"mt:floor:concrete-200-mm:fed83da0d706","ids":["e5"],"group":"floor","other":"","cls":["IfcSlab"],"type":"Concrete, 200 mm","storey":"","size":null,"layer":0.2,"count":1,"boxes":0,"open":0,"kinds":["plan","volume"],"q":{"plan":{"sum":20,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":4,"counted":1,"file":0,"shape":1,"rough":0,"layered":1}}},{"id":"mt:door:all:2228c059ecff","ids":["e3"],"group":"door","other":"","cls":["IfcDoor"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:window:all:43915b653f96","ids":["e4"],"group":"window","other":"","cls":["IfcWindow"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:pipe:all:47d651e916de","ids":["e7"],"group":"pipe","other":"","cls":["IfcPipeSegment"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["length"],"q":{"length":{"sum":3,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:furniture:all:f64bd653f9bc","ids":[null],"group":"other","other":"IfcFurniture","cls":["IfcFurniture"],"type":"","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(group_rows(&model, "size"))),
        stringify(&want(
            r##"[{"id":"mt:wall:basic-wall:8dcd791dd875","ids":["e1","e2"],"group":"wall","other":"","cls":["IfcWallStandardCase","IfcWall"],"type":"Basic Wall","storey":"","size":null,"layer":0,"count":2,"boxes":0,"open":1,"kinds":["length","side","volume"],"q":{"length":{"sum":15,"counted":2,"file":0,"shape":2,"rough":0,"layered":0},"side":{"sum":42,"counted":2,"file":0,"shape":2,"rough":1,"layered":0},"volume":{"sum":0.6,"counted":1,"file":1,"shape":0,"rough":0,"layered":0}}},{"id":"mt:floor:floor:fc323229ccb8","ids":["e5"],"group":"floor","other":"","cls":["IfcSlab"],"type":"Floor","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["plan","volume"],"q":{"plan":{"sum":20,"counted":1,"file":0,"shape":1,"rough":0,"layered":0},"volume":{"sum":4,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:door:door-900x2100:4d970772229a","ids":["e3"],"group":"door","other":"","cls":["IfcDoor"],"type":"Door","storey":"","size":{"w":0.9,"h":2.1},"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:window:window-1200x1500:6762c01d0df6","ids":["e4"],"group":"window","other":"","cls":["IfcWindow"],"type":"Window","storey":"","size":{"w":1.2,"h":1.5},"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}},{"id":"mt:pipe:pipe:a55cf86fa60d","ids":["e7"],"group":"pipe","other":"","cls":["IfcPipeSegment"],"type":"Pipe","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":["length"],"q":{"length":{"sum":3,"counted":1,"file":0,"shape":1,"rough":0,"layered":0}}},{"id":"mt:furniture:chair:c0ab49b2ecb8","ids":[null],"group":"other","other":"IfcFurniture","cls":["IfcFurniture"],"type":"Chair","storey":"","size":null,"layer":0,"count":1,"boxes":0,"open":0,"kinds":[],"q":{}}]"##
        ))
    );
    assert_eq!(size_text(&want(r##"{"w":0.9,"h":2.1}"##), "metric"), "900 × 2,100 mm");
    assert_eq!(size_text(&want(r##"{"w":0.9144,"h":2.032}"##), "imperial"), "3'-0\" × 6'-8\"");
    assert_eq!(size_text(&Value::Null, "metric"), "");
    assert_eq!(size_text(&want(r##"{"w":0.9,"h":2.1}"##), "imperial"), "2'-11.5\" × 6'-10.75\"");
    let other = rows.iter().find(|r| r.get("group").and_then(Value::as_str) == Some("other")).cloned().unwrap_or(Value::Null);
    let door = rows.iter().find(|r| r.get("group").and_then(Value::as_str) == Some("door")).cloned().unwrap_or(Value::Null);
    let window = rows.iter().find(|r| r.get("group").and_then(Value::as_str) == Some("window")).cloned().unwrap_or(Value::Null);
    assert_eq!(group_label(&rows[0], &t), "mt.group.wall");
    assert_eq!(group_label(&other, &t), "Furniture");
    assert_eq!(row_label(&rows[0], &t, "imperial"), "mt.group.wall: Basic Wall");
    assert_eq!(row_label(&door, &t, "imperial"), "mt.group.door: Door");
    assert_eq!(row_label(&window, &t, "metric"), "mt.group.window: Window");
    assert_eq!(
        stringify(&Value::Array(quantity_items(&rows, &t, "imperial", None))),
        stringify(&want(
            r##"[{"key":"mt:wall:basic-wall:8dcd791dd875:count","name":"mt.group.wall: Basic Wall: mt.kind.count","unit":"EA","qty":2,"note":"mt.note.count:{\"n\":2}"},{"key":"mt:wall:basic-wall:8dcd791dd875:length","name":"mt.group.wall: Basic Wall: mt.kind.length","unit":"LF","qty":49.213,"note":"mt.note.all:{\"n\":2} mt.note.shape"},{"key":"mt:wall:basic-wall:8dcd791dd875:side","name":"mt.group.wall: Basic Wall: mt.kind.side","unit":"SF","qty":452.08,"note":"mt.note.all:{\"n\":2} mt.note.shape mt.note.rough:{\"n\":1}"},{"key":"mt:wall:basic-wall:8dcd791dd875:volume","name":"mt.group.wall: Basic Wall: mt.kind.volume","unit":"CY","qty":0.785,"note":"mt.note.some:{\"n\":1,\"of\":2} mt.note.file mt.note.open:{\"n\":1}"},{"key":"mt:floor:floor:fc323229ccb8:count","name":"mt.group.floor: Floor: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"},{"key":"mt:floor:floor:fc323229ccb8:plan","name":"mt.group.floor: Floor: mt.kind.plan","unit":"SF","qty":215.28,"note":"mt.note.all:{\"n\":1} mt.note.shape"},{"key":"mt:floor:floor:fc323229ccb8:volume","name":"mt.group.floor: Floor: mt.kind.volume","unit":"CY","qty":5.232,"note":"mt.note.all:{\"n\":1} mt.note.shape"},{"key":"mt:door:door:7b1456abc4ba:count","name":"mt.group.door: Door: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"},{"key":"mt:window:window:80ba8f4bcd2d:count","name":"mt.group.window: Window: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"},{"key":"mt:pipe:pipe:a55cf86fa60d:count","name":"mt.group.pipe: Pipe: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"},{"key":"mt:pipe:pipe:a55cf86fa60d:length","name":"mt.group.pipe: Pipe: mt.kind.length","unit":"LF","qty":9.843,"note":"mt.note.all:{\"n\":1} mt.note.shape"},{"key":"mt:furniture:chair:c0ab49b2ecb8:count","name":"Furniture: Chair: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"}]"##
        ))
    );
    let r0 = rows[0].get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let did = door.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let pick = |id: &str| id == r0 || id == did;
    assert_eq!(
        stringify(&Value::Array(quantity_items(&rows, &t, "metric", Some(&pick)))),
        stringify(&want(
            r##"[{"key":"mt:wall:basic-wall:8dcd791dd875:count","name":"mt.group.wall: Basic Wall: mt.kind.count","unit":"EA","qty":2,"note":"mt.note.count:{\"n\":2}"},{"key":"mt:wall:basic-wall:8dcd791dd875:length","name":"mt.group.wall: Basic Wall: mt.kind.length","unit":"m","qty":15,"note":"mt.note.all:{\"n\":2} mt.note.shape"},{"key":"mt:wall:basic-wall:8dcd791dd875:side","name":"mt.group.wall: Basic Wall: mt.kind.side","unit":"m²","qty":42,"note":"mt.note.all:{\"n\":2} mt.note.shape mt.note.rough:{\"n\":1}"},{"key":"mt:wall:basic-wall:8dcd791dd875:volume","name":"mt.group.wall: Basic Wall: mt.kind.volume","unit":"m³","qty":0.6,"note":"mt.note.some:{\"n\":1,\"of\":2} mt.note.file mt.note.open:{\"n\":1}"},{"key":"mt:door:door:7b1456abc4ba:count","name":"mt.group.door: Door: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"}]"##
        ))
    );
    let file = quantities_file(&rows, &t, "imperial", None, "P", "Model", "2026-01-01T00:00:00Z");
    assert_eq!(
        stringify(&file),
        stringify(&want(
            r##"{"format":"cadcraft-quantities","version":1,"app":"Model","project":"P","made":"2026-01-01T00:00:00Z","items":[{"key":"mt:wall:basic-wall:8dcd791dd875:count","name":"mt.group.wall: Basic Wall: mt.kind.count","unit":"EA","qty":2,"note":"mt.note.count:{\"n\":2}"},{"key":"mt:wall:basic-wall:8dcd791dd875:length","name":"mt.group.wall: Basic Wall: mt.kind.length","unit":"LF","qty":49.213,"note":"mt.note.all:{\"n\":2} mt.note.shape"},{"key":"mt:wall:basic-wall:8dcd791dd875:side","name":"mt.group.wall: Basic Wall: mt.kind.side","unit":"SF","qty":452.08,"note":"mt.note.all:{\"n\":2} mt.note.shape mt.note.rough:{\"n\":1}"},{"key":"mt:wall:basic-wall:8dcd791dd875:volume","name":"mt.group.wall: Basic Wall: mt.kind.volume","unit":"CY","qty":0.785,"note":"mt.note.some:{\"n\":1,\"of\":2} mt.note.file mt.note.open:{\"n\":1}"},{"key":"mt:floor:floor:fc323229ccb8:count","name":"mt.group.floor: Floor: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"},{"key":"mt:floor:floor:fc323229ccb8:plan","name":"mt.group.floor: Floor: mt.kind.plan","unit":"SF","qty":215.28,"note":"mt.note.all:{\"n\":1} mt.note.shape"},{"key":"mt:floor:floor:fc323229ccb8:volume","name":"mt.group.floor: Floor: mt.kind.volume","unit":"CY","qty":5.232,"note":"mt.note.all:{\"n\":1} mt.note.shape"},{"key":"mt:door:door:7b1456abc4ba:count","name":"mt.group.door: Door: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"},{"key":"mt:window:window:80ba8f4bcd2d:count","name":"mt.group.window: Window: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"},{"key":"mt:pipe:pipe:a55cf86fa60d:count","name":"mt.group.pipe: Pipe: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"},{"key":"mt:pipe:pipe:a55cf86fa60d:length","name":"mt.group.pipe: Pipe: mt.kind.length","unit":"LF","qty":9.843,"note":"mt.note.all:{\"n\":1} mt.note.shape"},{"key":"mt:furniture:chair:c0ab49b2ecb8:count","name":"Furniture: Chair: mt.kind.count","unit":"EA","qty":1,"note":"mt.note.count:{\"n\":1}"}]}"##
        ))
    );
    assert_eq!(
        rows_csv(&rows, &t, "metric"),
        "mt.col.category,mt.col.type,mt.col.size,mt.col.level,mt.col.count,mt.col.length (m),mt.col.side (m²),mt.col.plan (m²),mt.col.slope (m²),mt.col.volume (m³)\r\nmt.group.wall,Basic Wall,,,2,15,42,,,0.6\r\nmt.group.floor,Floor,,,1,,,20,,4\r\nmt.group.door,Door,,,1,,,,,\r\nmt.group.window,Window,,,1,,,,,\r\nmt.group.pipe,Pipe,,,1,3,,,,\r\nFurniture,Chair,,,1,,,,,\r\n"
    );
    let openings = openings_schedule(&model);
    assert_eq!(
        stringify(&Value::Array(openings.clone())),
        stringify(&want(
            r##"[{"kind":"door","cls":"IfcDoor","type":"Door","storey":"L1","size":{"w":0.9,"h":2.1},"count":1},{"kind":"window","cls":"IfcWindow","type":"Window","storey":"L2","size":{"w":1.2,"h":1.5},"count":1}]"##
        ))
    );
    assert_eq!(
        openings_csv(&openings, &t, "imperial"),
        "mt.col.category,mt.col.type,mt.col.level,mt.col.width (in),mt.col.height (in),mt.col.count\r\nmt.group.door,Door,L1,35.43,82.68,1\r\nmt.group.window,Window,L2,47.24,59.06,1\r\n"
    );
    let existing = json!([{"name":"Walls","unit":"EA","qty":2,"origin":{"app":"Model","project":"P","key":format!("{r0}:count")}},{"name":"Wall side","unit":"SF","qty":999,"origin":{"app":"Model","project":"P","key":format!("{r0}:side")}},{"name":"Gone","unit":"EA","qty":1,"origin":{"app":"Model","project":"P","key":"zz:count"}},{"name":"Other app","unit":"EA","qty":1,"origin":{"app":"CAD","project":"P","key":format!("{r0}:count")}}]);
    let cmp = compare(existing.as_array().map(|a| a.as_slice()).unwrap_or(&[]), &file);
    assert_eq!(
        stringify(&cmp),
        stringify(&want(
            r##"{"added":10,"updated":1,"same":1,"gone":["Gone"],"changes":[{"name":"Wall side","from":999,"to":452.08,"unit":"SF","unitFrom":"SF"}]}"##
        ))
    );
}

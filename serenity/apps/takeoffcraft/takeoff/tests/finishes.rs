//! `quantities/finishes.js` against the JS module run under node: the constants, cleanFinishes (a full document and its
//! errors, refusals), cleanCoat, fewestCans, offcutPool, tileCount (clip areas, holes), tilesToOrder, surfaceOf (tile/
//! coat/none, estimate, pattern, set_out), roomFinishes (floor/ceiling/walls/zones/skirting/casings, rules, set_out),
//! sumMaterials and sumPaint.

use cc_takeoff::finishes::*;
use cc_takeoff::jv::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_finishes() {
    assert_eq!(FINISH_FORMAT, "cadcraft-finishes");
    assert_eq!(FINISH_VERSION, 1.0);
    assert_eq!(FINISH_KINDS.to_vec(), ["tile", "sheet", "coat", "board"]);
    assert_eq!(SURFACES.to_vec(), ["floor", "wall", "ceiling"]);
    assert_eq!((LIMITS_FINISHES, LIMITS_ZONES, LIMITS_ROOMS, LIMITS_NAME, LIMITS_ID, LIMITS_WALLS), (500, 2000, 20000, 80, 64, 200));
    assert_eq!(CELL_LIMIT, 250000.0);
    assert_eq!(FLOOR_PATTERNS.to_vec(), ["brick", "diagonal"]);
    assert_eq!(TILE_DEFAULT_DENSITY, 1.6);
    assert_eq!(TILE_DEFAULT_ADHESIVE, 4.0);
    assert_eq!(TILE_DEFAULT_PACK, 100.0);
    assert_eq!(COAT_DEFAULT_COATS, 2.0);
    assert_eq!(COAT_DEFAULT_COVER, 10.0);
    assert_eq!(COAT_DEFAULT_PRIMER_COVER, 8.0);
    assert_eq!(COAT_DEFAULT_CANS.to_vec(), [2.5, 10.0]);
    assert_eq!(CAN_SIZES, 6);
    assert_eq!(FINISH_RULES.to_vec(), ["wall", "floor", "ceiling", "skirting", "tiles", "substrate"]);
    assert_eq!(
        stringify(&empty_finishes()),
        stringify(&want(r##"{"format":"cadcraft-finishes","version":1,"finishes":[],"rooms":{},"zones":[]}"##))
    );
    let rawdoc = want(
        r##"{"format":"cadcraft-finishes","version":1,"finishes":[{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[10,2.5],"waste":5}},{"id":"s1","name":"Wallpaper","kind":"sheet","thickness":1,"rolls":{"width":530,"length":10000,"repeat":640,"match":"straight","trim":20}},{"id":"b1","name":"Board","kind":"board","thickness":12},{"id":"bad id","name":"x","kind":"tile","thickness":1},{"id":"t2","name":"","kind":"tile","thickness":1},{"id":"t2","name":"x","kind":"bogus","thickness":1},{"id":"t2","name":"x","kind":"tile","thickness":-1},{"id":"t3","name":"BadTile","kind":"tile","thickness":1,"tile":{"length":0,"width":300,"joint":0,"waste":0}},{"id":"t4","name":"Bad coat","kind":"coat","thickness":1,"coat":{"coats":0}},{"id":"t5","name":"Rolls on tile","kind":"tile","thickness":1,"tile":{"length":600,"width":300,"joint":3,"waste":10},"rolls":{"width":530,"length":10000}},{"id":"t6","name":"Bad substrate","kind":"board","thickness":1,"substrate":{"name":"","thickness":5}},{"id":"t7","name":"Tile extras bad","kind":"tile","thickness":1,"tile":{"length":600,"width":300,"joint":3,"waste":10,"density":0}}],"rooms":{"r1":{"floor":"t1","walls":"c1","ceiling":"b1","skirting":{"name":"Skirt","height":100},"start":2,"pattern":"brick"},"r2":{"floor":"t1","walls":"t2"},"r3":{"floor":"s1","walls":"c1","pattern":"grid"},"r4":{},"r5":{"walls":"c1","skirting":{"name":"","height":5}},"r6":{"walls":"c1","start":-1},"r7":{"floor":"t1","pattern":"diagonal"}},"zones":[{"id":"z1","name":"Paint band","room":"r1","surface":"wall","finish":"c1","from":0,"to":1200,"walls":["w1","w1",""]},{"id":"z2","name":"Door zone","room":"r1","surface":"floor","finish":"t1","area":2},{"id":"zbad","name":"x","room":"r1","surface":"wall","finish":"c1","from":1000,"to":500},{"id":"z3","name":"Ceiling patch","room":"r1","surface":"ceiling","finish":"b1","area":500},{"id":"z1","name":"dup","room":"r1","surface":"floor","finish":"t1","area":1},{"id":"z4","name":"","room":"r1","surface":"floor","finish":"t1","area":1},{"id":"z5","name":"bad surface","room":"r1","surface":"roof","finish":"t1","area":1},{"id":"z6","name":"bad finish","room":"r1","surface":"floor","finish":"zz","area":1},{"id":"z7","name":"bad room","room":"nope","surface":"floor","finish":"t1","area":1}],"casings":{"width":60,"stock":2400,"frame":115,"windows":false}}"##,
    );
    let cleaned = clean_finishes(&rawdoc);
    assert_eq!(
        stringify(&cleaned),
        stringify(&want(
            r##"{"doc":{"format":"cadcraft-finishes","version":1,"finishes":[{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},{"id":"s1","name":"Wallpaper","kind":"sheet","thickness":1,"rolls":{"width":530,"length":10000,"repeat":640,"match":"straight","trim":20}},{"id":"b1","name":"Board","kind":"board","thickness":12}],"rooms":{"r1":{"floor":"t1","walls":"c1","ceiling":"b1","skirting":{"name":"Skirt","height":100},"start":2,"pattern":"brick"},"r2":{"floor":"t1"},"r3":{"floor":"s1","walls":"c1"},"r5":{"walls":"c1"},"r6":{"walls":"c1"},"r7":{"floor":"t1","pattern":"diagonal"}},"zones":[{"id":"z1","name":"Paint band","room":"r1","surface":"wall","finish":"c1","from":0,"to":1200,"walls":["w1"]},{"id":"z2","name":"Door zone","room":"r1","surface":"floor","finish":"t1","area":2},{"id":"z3","name":"Ceiling patch","room":"r1","surface":"ceiling","finish":"b1","area":500},{"id":"z7","name":"bad room","room":"nope","surface":"floor","finish":"t1","area":1}],"casings":{"width":60,"stock":2400,"frame":115,"windows":false}},"errors":[{"code":"finish_id","at":"finish x"},{"code":"finish_name","at":"finish t2"},{"code":"finish_kind","at":"finish x"},{"code":"finish_thickness","at":"finish x"},{"code":"finish_tile","at":"finish BadTile"},{"code":"finish_coat","at":"finish Bad coat"},{"code":"finish_rolls","at":"finish Rolls on tile"},{"code":"finish_substrate","at":"finish Bad substrate"},{"code":"finish_materials","at":"finish Tile extras bad"},{"code":"room_finish","at":"room r2 walls"},{"code":"room_skirting","at":"room r5"},{"code":"room_start","at":"room r6"},{"code":"zone_band","at":"zone x"},{"code":"zone_id","at":"zone dup"},{"code":"zone","at":"zone z4"},{"code":"zone","at":"zone bad surface"},{"code":"zone","at":"zone bad finish"}]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_finishes(&Value::Null)),
        stringify(&want(r##"{"doc":{"format":"cadcraft-finishes","version":1,"finishes":[],"rooms":{},"zones":[]},"errors":[]}"##))
    );
    assert_eq!(
        stringify(&clean_finishes(&want(r##"{"format":"x"}"##))),
        stringify(&want(
            r##"{"doc":{"format":"cadcraft-finishes","version":1,"finishes":[],"rooms":{},"zones":[]},"errors":[{"code":"format","at":"format"}]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_finishes(&want(
            r##"{"format":"cadcraft-finishes","version":1,"finishes":[],"rooms":{},"zones":[],"casings":{"width":0}}"##
        ))),
        stringify(&want(
            r##"{"doc":{"format":"cadcraft-finishes","version":1,"finishes":[],"rooms":{},"zones":[]},"errors":[{"code":"casings","at":"casings"}]}"##
        ))
    );
    let doc = cleaned["doc"].clone();
    assert_eq!(stringify(&finish_by_id(&doc, "t1")["name"]), stringify(&want(r#""Floor tile""#)));
    assert!(finish_by_id(&doc, "zz").is_null());
    assert_eq!(
        stringify(&clean_coat(&want(r##"{"coats":3,"primer":true,"cans":[10,2.5,10]}"##))),
        stringify(&want(r##"{"coats":3,"primer":true,"cover":10,"primerCover":8,"cans":[2.5,10],"waste":0}"##))
    );
    assert_eq!(stringify(&clean_coat(&want(r##"null"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_coat(&want(r##"{"coats":0}"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_coat(&want(r##"{"coats":2,"cans":[]}"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_coat(&want(r##"{"coats":5,"cans":[0.01]}"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_coat(&want(r##"{"cans":[1,1,1,1,1,1,1]}"##))), stringify(&want(r##"null"##)));
    assert_eq!(
        stringify(&Value::Array(fewest_cans(22.0, &want(r##"[2.5,10]"##)))),
        stringify(&want(r##"[{"size":10,"n":2},{"size":2.5,"n":1}]"##))
    );
    assert_eq!(stringify(&Value::Array(fewest_cans(0.0, &want(r##"[2.5,10]"##)))), stringify(&want(r##"[]"##)));
    assert_eq!(stringify(&Value::Array(fewest_cans(25.0, &want(r##"[2.5,10]"##)))), stringify(&want(r##"[{"size":10,"n":3}]"##)));
    assert_eq!(stringify(&Value::Array(fewest_cans(5.0, &want(r##"[1,3]"##)))), stringify(&want(r##"[{"size":3,"n":2}]"##)));
    assert_eq!(
        stringify(&Value::Array(fewest_cans(7.0, &want(r##"[1,3]"##)))),
        stringify(&want(r##"[{"size":3,"n":2},{"size":1,"n":1}]"##))
    );
    assert_eq!(stringify(&Value::Array(fewest_cans(100.0, &want(r##"[10]"##)))), stringify(&want(r##"[{"size":10,"n":10}]"##)));
    assert_eq!(stringify(&Value::Array(fewest_cans(1.5, &want(r##"[10]"##)))), stringify(&want(r##"[{"size":10,"n":1}]"##)));
    let mut pool = offcut_pool(&want(r##"{"length":600,"width":300,"joint":3,"directed":false}"##));
    let mut pool2 = offcut_pool(&want(r##"{"length":600,"width":300,"joint":3,"directed":true}"##));
    assert_eq!(pool.take(&want(r##"[{"w":290,"h":290},{"w":290,"h":290}]"##)), 1.0);
    assert_eq!(pool.take(&want(r##"[{"w":100,"h":100}]"##)), 0.0);
    assert_eq!(pool.take(&want(r##"[{"w":100,"h":100}]"##)), 1.0);
    assert_eq!(pool2.take(&want(r##"[{"w":500,"h":200},{"w":200,"h":500}]"##)), 0.0);
    assert_eq!(pool2.take(&want(r##"[{"w":500,"h":600}]"##)), 0.0);
    assert_eq!(
        stringify(&tile_count(&want(
            r##"{"outer":[[0,0],[3600,0],[3600,2400],[0,2400]],"tile":{"length":600,"width":300,"joint":3,"waste":10}}"##
        ))),
        stringify(&want(r##"{"whole":35,"cut":13,"cells":48,"estimated":false}"##))
    );
    assert_eq!(
        stringify(&tile_count(&want(
            r##"{"outer":[[0,0],[1800,0],[1800,1200],[0,1200]],"holes":[[[600,300],[1200,300],[1200,900],[600,900]]],"tile":{"length":600,"width":300,"joint":3,"waste":0}}"##
        ))),
        stringify(&want(r##"{"whole":4,"cut":8,"cells":12,"estimated":false}"##))
    );
    assert_eq!(
        stringify(&tile_count(&want(
            r##"{"outer":[[0,0],[100,0],[100,100],[0,100]],"tile":{"length":600,"width":300,"joint":3,"waste":0}}"##
        ))),
        stringify(&want(r##"{"whole":0,"cut":1,"cells":1,"estimated":false}"##))
    );
    assert_eq!(
        stringify(&tile_count(&want(
            r##"{"outer":[[0,0],[610,0],[610,310],[0,310]],"tile":{"length":600,"width":300,"joint":10,"waste":0}}"##
        ))),
        stringify(&want(r##"{"whole":1,"cut":0,"cells":1,"estimated":false}"##))
    );
    assert_eq!(
        stringify(&tile_count(&want(r##"{"outer":null,"tile":{"length":600,"width":300}}"##))),
        stringify(&want(r##"{"whole":0,"cut":0,"cells":0,"estimated":false}"##))
    );
    assert_eq!(
        stringify(&tile_count(&want(r##"{"outer":[[0,0],[10,0],[10,10],[0,10]],"tile":{"length":600,"width":300,"joint":0,"waste":0}}"##))),
        stringify(&want(r##"{"whole":0,"cut":1,"cells":1,"estimated":false}"##))
    );
    assert_eq!(tiles_to_order(&want(r##"{"whole":10,"cut":2}"##), 10.0), 14.0);
    assert_eq!(tiles_to_order(&want(r##"{"whole":10,"cut":2}"##), 0.0), 12.0);
    assert_eq!(tiles_to_order(&want(r##"{"whole":0,"cut":0}"##), 5.0), 0.0);
    assert_eq!(tiles_to_order(&want(r##"{"whole":3,"cut":1}"##), -5.0), 4.0);
    let fin_tile = finish_by_id(&doc, "t1");
    let fin_coat = finish_by_id(&doc, "c1");
    let m8 = want(r##"{"gross":10,"deductions":2,"net":8}"##);
    let outer4 = want(r##"[[0,0],[4000,0],[4000,2000],[0,2000]]"##);
    assert_eq!(
        stringify(&surface_of(&fin_tile, &m8, &want(r##"{"outer":[[0,0],[4000,0],[4000,2000],[0,2000]],"holes":[]}"##), None)),
        stringify(&want(
            r##"{"gross":10,"deductions":2,"net":8,"tiles":{"whole":36,"cut":13,"order":54,"wastePct":10,"estimated":false},"substrate":{"name":"Screed","thickness":50,"volume":400},"volume":80,"materials":{"jointLength":0.03966963860565161,"grout":1.1900891581695483,"groutKg":2.142160484705187e-06,"adhesive":3.9999999999999996e-05,"spacers":1,"pack":200,"estimated":true,"pieces":[]}}"##
        ))
    );
    assert_eq!(
        stringify(&surface_of(
            &fin_tile,
            &m8,
            &want(r##"{"outer":[[0,0],[4000,0],[4000,2000],[0,2000]],"holes":[],"estimate":true}"##),
            None
        )),
        stringify(&want(
            r##"{"gross":10,"deductions":2,"net":8,"tiles":{"whole":0,"cut":1,"order":2,"wastePct":10,"estimated":true},"substrate":{"name":"Screed","thickness":50,"volume":400},"volume":80,"materials":{"jointLength":0.03966963860565161,"grout":1.1900891581695483,"groutKg":2.142160484705187e-06,"adhesive":3.9999999999999996e-05,"spacers":1,"pack":200,"estimated":true,"pieces":[]}}"##
        ))
    );
    assert_eq!(
        stringify(&surface_of(
            &fin_tile,
            &m8,
            &want(r##"{"outer":[[0,0],[4000,0],[4000,2000],[0,2000]],"holes":[],"pattern":"brick"}"##),
            None
        )),
        stringify(&want(
            r##"{"gross":10,"deductions":2,"net":8,"tiles":{"whole":36,"cut":13,"order":54,"wastePct":10,"estimated":true},"substrate":{"name":"Screed","thickness":50,"volume":400},"volume":80,"materials":{"jointLength":0.03966963860565161,"grout":1.1900891581695483,"groutKg":2.142160484705187e-06,"adhesive":3.9999999999999996e-05,"spacers":1,"pack":200,"estimated":true,"pieces":[]}}"##
        ))
    );
    assert_eq!(
        stringify(&surface_of(&fin_tile, &m8, &want("{}"), None)),
        stringify(&want(
            r##"{"gross":10,"deductions":2,"net":8,"tiles":{"whole":0,"cut":1,"order":2,"wastePct":10,"estimated":true},"substrate":{"name":"Screed","thickness":50,"volume":400},"volume":80,"materials":{"jointLength":0.03966963860565161,"grout":1.1900891581695483,"groutKg":2.142160484705187e-06,"adhesive":3.9999999999999996e-05,"spacers":1,"pack":200,"estimated":true,"pieces":[]}}"##
        ))
    );
    assert_eq!(
        stringify(&surface_of(&fin_coat, &m8, &want("{}"), None)),
        stringify(&want(
            r##"{"gross":10,"deductions":2,"net":8,"tiles":null,"substrate":null,"volume":0,"paint":{"area":8,"litres":2.1e-06,"primer":9.333333333333333e-07}}"##
        ))
    );
    assert_eq!(
        stringify(&surface_of(&Value::Null, &want(r##"{"gross":10,"deductions":0,"net":10}"##), &want("{}"), None)),
        stringify(&want(r##"{"gross":10,"deductions":0,"net":10,"tiles":null,"substrate":null,"volume":0}"##))
    );
    let set_out = |_o: &Value| -> Value {
        want(
            r##"{"whole":2,"cut":3,"cells":5,"estimated":false,"jointLength":12.5,"crossings":7,"pieces":[{"w":100,"h":200},{"w":300,"h":100}]}"##,
        )
    };
    assert_eq!(
        stringify(&surface_of(&fin_tile, &m8, &want(r##"{"outer":[[0,0],[4000,0],[4000,2000],[0,2000]],"holes":[]}"##), Some(&set_out))),
        stringify(&want(
            r##"{"gross":10,"deductions":2,"net":8,"tiles":{"whole":36,"cut":13,"order":54,"wastePct":10,"estimated":false},"substrate":{"name":"Screed","thickness":50,"volume":400},"volume":80,"materials":{"jointLength":12.5,"grout":375,"groutKg":0.000675,"adhesive":3.9999999999999996e-05,"spacers":7,"pack":200,"estimated":false,"pieces":[{"w":100,"h":200},{"w":300,"h":100}]}}"##
        ))
    );
    assert_eq!(
        stringify(&surface_of(
            &fin_tile,
            &m8,
            &want(r##"{"outer":[[0,0],[4000,0],[4000,2000],[0,2000]],"holes":[],"pattern":"brick"}"##),
            Some(&set_out)
        )),
        stringify(&want(
            r##"{"gross":10,"deductions":2,"net":8,"tiles":{"whole":2,"cut":3,"order":6,"wastePct":10,"estimated":false},"substrate":{"name":"Screed","thickness":50,"volume":400},"volume":80,"materials":{"jointLength":12.5,"grout":375,"groutKg":0.000675,"adhesive":3.9999999999999996e-05,"spacers":7,"pack":200,"estimated":false,"pieces":[{"w":100,"h":200},{"w":300,"h":100}]}}"##
        ))
    );
    let rooms = want(
        r##"[{"key":"r1","floor":{"outer":[[0,0],[4000,0],[4000,3000],[0,3000]],"holes":[[[1000,1000],[2000,1000],[2000,2000],[1000,2000]]]},"ceiling":{"outer":[[0,0],[4000,0],[4000,3000],[0,3000]],"holes":[]},"height":2700,"edges":[{"wall":"w1","length":4000,"openings":[{"id":"d1","offset":800,"width":900,"sill":0,"height":2100,"door":true},{"id":"w1","offset":2500,"width":1200,"sill":900,"height":1200}]},{"wall":"w2","length":3000,"height":2400,"openings":[{"id":"w2","offset":500,"width":600,"sill":1200,"height":600}]}]}]"##,
    );
    let empty_opts = want("{}");
    let room = room_finishes(&doc, &rooms, &empty_opts, None);
    assert_eq!(
        stringify(&room["rows"]),
        stringify(&want(
            r##"[{"room":"r1","surface":"floor","wall":null,"zone":"z2","finish":{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},"name":"Floor tile","from":null,"to":null,"length":null,"openings":[],"zoneName":"Door zone","gross":2,"deductions":0,"net":2,"tiles":{"whole":0,"cut":1,"order":2,"wastePct":10,"estimated":true,"saved":0},"substrate":{"name":"Screed","thickness":50,"volume":100},"volume":20,"materials":{"jointLength":0.009917409651412903,"grout":0.2975222895423871,"groutKg":5.355401211762967e-07,"adhesive":9.999999999999999e-06,"spacers":1,"pack":200,"estimated":true,"pieces":[]}},{"room":"r1","surface":"floor","wall":null,"zone":null,"finish":{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},"name":"Floor tile","from":null,"to":null,"length":null,"openings":[],"gross":12000000,"deductions":1000002,"net":10999998,"tiles":{"whole":0,"cut":61,"order":68,"wastePct":10,"estimated":true,"saved":0},"substrate":{"name":"Screed","thickness":50,"volume":549999900},"volume":109999980,"materials":{"jointLength":54545.74316536132,"grout":1636372.2949608394,"groutKg":2.945470130929511,"adhesive":54.99999,"spacers":61,"pack":200,"estimated":true,"pieces":[]}},{"room":"r1","surface":"ceiling","wall":null,"zone":"z3","finish":{"id":"b1","name":"Board","kind":"board","thickness":12},"name":"Board","from":null,"to":null,"length":null,"openings":[],"zoneName":"Ceiling patch","gross":500,"deductions":0,"net":500,"tiles":null,"substrate":null,"volume":6000},{"room":"r1","surface":"ceiling","wall":null,"zone":null,"finish":{"id":"b1","name":"Board","kind":"board","thickness":12},"name":"Board","from":null,"to":null,"length":null,"openings":[],"gross":12000000,"deductions":500,"net":11999500,"tiles":null,"substrate":null,"volume":143994000},{"room":"r1","surface":"wall","wall":"w1","zone":"z1","finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":0,"to":1200,"length":4000,"openings":["d1","w1"],"zoneName":"Paint band","gross":4800000,"deductions":1440000,"net":3360000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":3360000,"litres":0.882,"primer":0.39199999999999996}},{"room":"r1","surface":"wall","wall":"w1","zone":null,"finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":1200,"to":2700,"length":4000,"openings":["d1","w1"],"gross":6000000,"deductions":1890000,"net":4110000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":4110000,"litres":1.078875,"primer":0.4795000000000001}},{"room":"r1","surface":"wall","wall":"w2","zone":null,"finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":0,"to":2400,"length":3000,"openings":["w2"],"gross":7200000,"deductions":360000,"net":6840000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":6840000,"litres":1.7955,"primer":0.798}},{"room":"r1","surface":"skirting","wall":null,"zone":null,"finish":null,"name":"Skirt","from":null,"to":100,"length":5980,"openings":["d1"],"gross":7000,"deductions":1020,"net":5980,"tiles":null,"substrate":null,"volume":0}]"##
        ))
    );
    assert_eq!(
        stringify(&room["totals"]),
        stringify(&want(
            r##"[{"finish":"b1","name":"Board","kind":"board","tiles":null,"substrate":null,"volume":144000000,"rows":2,"gross":12000500,"deductions":500,"net":12000000},{"finish":"t1","name":"Floor tile","kind":"tile","tiles":{"whole":0,"cut":62,"order":69,"estimated":true,"saved":0},"substrate":{"name":"Screed","volume":550000000},"volume":110000000,"rows":2,"materials":{"jointLength":54545.75308277097,"grout":1636372.592483129,"groutKg":2.945470666469632,"adhesive":55,"spacers":62,"pack":200,"packs":1,"estimated":true},"gross":12000002,"deductions":1000002,"net":11000000},{"finish":"c1","name":"Paint","kind":"coat","tiles":null,"substrate":null,"volume":0,"rows":3,"paint":{"area":14310000,"litres":3.7563750000000002,"primer":1.6695000000000002,"cans":[{"size":10,"n":1}],"primerCans":[{"size":2.5,"n":1}]},"gross":18000000,"deductions":3690000,"net":14310000}]"##
        ))
    );
    let mut doc_nc = doc.clone();
    doc_nc["casings"] = Value::Null;
    let room_nc = room_finishes(&doc_nc, &rooms, &empty_opts, None);
    assert_eq!(
        stringify(&room_nc),
        stringify(&want(
            r##"{"rows":[{"room":"r1","surface":"floor","wall":null,"zone":"z2","finish":{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},"name":"Floor tile","from":null,"to":null,"length":null,"openings":[],"zoneName":"Door zone","gross":2,"deductions":0,"net":2,"tiles":{"whole":0,"cut":1,"order":2,"wastePct":10,"estimated":true,"saved":0},"substrate":{"name":"Screed","thickness":50,"volume":100},"volume":20,"materials":{"jointLength":0.009917409651412903,"grout":0.2975222895423871,"groutKg":5.355401211762967e-07,"adhesive":9.999999999999999e-06,"spacers":1,"pack":200,"estimated":true,"pieces":[]}},{"room":"r1","surface":"floor","wall":null,"zone":null,"finish":{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},"name":"Floor tile","from":null,"to":null,"length":null,"openings":[],"gross":12000000,"deductions":1000002,"net":10999998,"tiles":{"whole":0,"cut":61,"order":68,"wastePct":10,"estimated":true,"saved":0},"substrate":{"name":"Screed","thickness":50,"volume":549999900},"volume":109999980,"materials":{"jointLength":54545.74316536132,"grout":1636372.2949608394,"groutKg":2.945470130929511,"adhesive":54.99999,"spacers":61,"pack":200,"estimated":true,"pieces":[]}},{"room":"r1","surface":"ceiling","wall":null,"zone":"z3","finish":{"id":"b1","name":"Board","kind":"board","thickness":12},"name":"Board","from":null,"to":null,"length":null,"openings":[],"zoneName":"Ceiling patch","gross":500,"deductions":0,"net":500,"tiles":null,"substrate":null,"volume":6000},{"room":"r1","surface":"ceiling","wall":null,"zone":null,"finish":{"id":"b1","name":"Board","kind":"board","thickness":12},"name":"Board","from":null,"to":null,"length":null,"openings":[],"gross":12000000,"deductions":500,"net":11999500,"tiles":null,"substrate":null,"volume":143994000},{"room":"r1","surface":"wall","wall":"w1","zone":"z1","finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":0,"to":1200,"length":4000,"openings":["d1","w1"],"zoneName":"Paint band","gross":4800000,"deductions":1440000,"net":3360000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":3360000,"litres":0.882,"primer":0.39199999999999996}},{"room":"r1","surface":"wall","wall":"w1","zone":null,"finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":1200,"to":2700,"length":4000,"openings":["d1","w1"],"gross":6000000,"deductions":1890000,"net":4110000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":4110000,"litres":1.078875,"primer":0.4795000000000001}},{"room":"r1","surface":"wall","wall":"w2","zone":null,"finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":0,"to":2400,"length":3000,"openings":["w2"],"gross":7200000,"deductions":360000,"net":6840000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":6840000,"litres":1.7955,"primer":0.798}},{"room":"r1","surface":"skirting","wall":null,"zone":null,"finish":null,"name":"Skirt","from":null,"to":100,"length":6100,"openings":["d1"],"gross":7000,"deductions":900,"net":6100,"tiles":null,"substrate":null,"volume":0}],"totals":[{"finish":"b1","name":"Board","kind":"board","tiles":null,"substrate":null,"volume":144000000,"rows":2,"gross":12000500,"deductions":500,"net":12000000},{"finish":"t1","name":"Floor tile","kind":"tile","tiles":{"whole":0,"cut":62,"order":69,"estimated":true,"saved":0},"substrate":{"name":"Screed","volume":550000000},"volume":110000000,"rows":2,"materials":{"jointLength":54545.75308277097,"grout":1636372.592483129,"groutKg":2.945470666469632,"adhesive":55,"spacers":62,"pack":200,"packs":1,"estimated":true},"gross":12000002,"deductions":1000002,"net":11000000},{"finish":"c1","name":"Paint","kind":"coat","tiles":null,"substrate":null,"volume":0,"rows":3,"paint":{"area":14310000,"litres":3.7563750000000002,"primer":1.6695000000000002,"cans":[{"size":10,"n":1}],"primerCans":[{"size":2.5,"n":1}]},"gross":18000000,"deductions":3690000,"net":14310000}]}"##
        ))
    );
    let rules_opts =
        want(r##"{"rules":{"finish.wall":{"minArea":1.5,"inclusive":true},"finish.ceiling":{"minArea":0.5,"inclusive":false}}}"##);
    let room_rules = room_finishes(&doc, &rooms, &rules_opts, None);
    assert_eq!(
        stringify(&room_rules),
        stringify(&want(
            r##"{"rows":[{"room":"r1","surface":"floor","wall":null,"zone":"z2","finish":{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},"name":"Floor tile","from":null,"to":null,"length":null,"openings":[],"zoneName":"Door zone","gross":2,"deductions":0,"net":2,"tiles":{"whole":0,"cut":1,"order":2,"wastePct":10,"estimated":true,"saved":0},"substrate":{"name":"Screed","thickness":50,"volume":100},"volume":20,"materials":{"jointLength":0.009917409651412903,"grout":0.2975222895423871,"groutKg":5.355401211762967e-07,"adhesive":9.999999999999999e-06,"spacers":1,"pack":200,"estimated":true,"pieces":[]}},{"room":"r1","surface":"floor","wall":null,"zone":null,"finish":{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},"name":"Floor tile","from":null,"to":null,"length":null,"openings":[],"gross":12000000,"deductions":1000002,"net":10999998,"tiles":{"whole":0,"cut":61,"order":68,"wastePct":10,"estimated":true,"saved":0},"substrate":{"name":"Screed","thickness":50,"volume":549999900},"volume":109999980,"materials":{"jointLength":54545.74316536132,"grout":1636372.2949608394,"groutKg":2.945470130929511,"adhesive":54.99999,"spacers":61,"pack":200,"estimated":true,"pieces":[]}},{"room":"r1","surface":"ceiling","wall":null,"zone":"z3","finish":{"id":"b1","name":"Board","kind":"board","thickness":12},"name":"Board","from":null,"to":null,"length":null,"openings":[],"zoneName":"Ceiling patch","gross":500,"deductions":0,"net":500,"tiles":null,"substrate":null,"volume":6000},{"room":"r1","surface":"ceiling","wall":null,"zone":null,"finish":{"id":"b1","name":"Board","kind":"board","thickness":12},"name":"Board","from":null,"to":null,"length":null,"openings":[],"gross":12000000,"deductions":500,"net":11999500,"tiles":null,"substrate":null,"volume":143994000},{"room":"r1","surface":"wall","wall":"w1","zone":"z1","finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":0,"to":1200,"length":4000,"openings":["d1","w1"],"zoneName":"Paint band","gross":4800000,"deductions":1440000,"net":3360000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":3360000,"litres":0.882,"primer":0.39199999999999996}},{"room":"r1","surface":"wall","wall":"w1","zone":null,"finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":1200,"to":2700,"length":4000,"openings":["d1","w1"],"gross":6000000,"deductions":1890000,"net":4110000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":4110000,"litres":1.078875,"primer":0.4795000000000001}},{"room":"r1","surface":"wall","wall":"w2","zone":null,"finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":0,"to":2400,"length":3000,"openings":["w2"],"gross":7200000,"deductions":360000,"net":6840000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":6840000,"litres":1.7955,"primer":0.798}},{"room":"r1","surface":"skirting","wall":null,"zone":null,"finish":null,"name":"Skirt","from":null,"to":100,"length":5980,"openings":["d1"],"gross":7000,"deductions":1020,"net":5980,"tiles":null,"substrate":null,"volume":0}],"totals":[{"finish":"b1","name":"Board","kind":"board","tiles":null,"substrate":null,"volume":144000000,"rows":2,"gross":12000500,"deductions":500,"net":12000000},{"finish":"t1","name":"Floor tile","kind":"tile","tiles":{"whole":0,"cut":62,"order":69,"estimated":true,"saved":0},"substrate":{"name":"Screed","volume":550000000},"volume":110000000,"rows":2,"materials":{"jointLength":54545.75308277097,"grout":1636372.592483129,"groutKg":2.945470666469632,"adhesive":55,"spacers":62,"pack":200,"packs":1,"estimated":true},"gross":12000002,"deductions":1000002,"net":11000000},{"finish":"c1","name":"Paint","kind":"coat","tiles":null,"substrate":null,"volume":0,"rows":3,"paint":{"area":14310000,"litres":3.7563750000000002,"primer":1.6695000000000002,"cans":[{"size":10,"n":1}],"primerCans":[{"size":2.5,"n":1}]},"gross":18000000,"deductions":3690000,"net":14310000}]}"##
        ))
    );
    let room_set = room_finishes(&doc, &rooms, &empty_opts, Some(&set_out));
    assert_eq!(
        stringify(&room_set),
        stringify(&want(
            r##"{"rows":[{"room":"r1","surface":"floor","wall":null,"zone":"z2","finish":{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},"name":"Floor tile","from":null,"to":null,"length":null,"openings":[],"zoneName":"Door zone","gross":2,"deductions":0,"net":2,"tiles":{"whole":0,"cut":1,"order":2,"wastePct":10,"estimated":true,"saved":0},"substrate":{"name":"Screed","thickness":50,"volume":100},"volume":20,"materials":{"jointLength":0.009917409651412903,"grout":0.2975222895423871,"groutKg":5.355401211762967e-07,"adhesive":9.999999999999999e-06,"spacers":1,"pack":200,"estimated":true,"pieces":[]}},{"room":"r1","surface":"floor","wall":null,"zone":null,"finish":{"id":"t1","name":"Floor tile","kind":"tile","thickness":10,"code":"FT-1","tile":{"length":600,"width":300,"joint":3,"waste":10,"offcuts":true,"directed":true,"density":1.8,"adhesive":5,"pack":200},"substrate":{"name":"Screed","thickness":50}},"name":"Floor tile","from":null,"to":null,"length":null,"openings":[],"gross":12000000,"deductions":1000002,"net":10999998,"tiles":{"whole":0,"cut":61,"order":68,"wastePct":10,"estimated":true,"saved":0},"substrate":{"name":"Screed","thickness":50,"volume":549999900},"volume":109999980,"materials":{"jointLength":54545.74316536132,"grout":1636372.2949608394,"groutKg":2.945470130929511,"adhesive":54.99999,"spacers":61,"pack":200,"estimated":true,"pieces":[]}},{"room":"r1","surface":"ceiling","wall":null,"zone":"z3","finish":{"id":"b1","name":"Board","kind":"board","thickness":12},"name":"Board","from":null,"to":null,"length":null,"openings":[],"zoneName":"Ceiling patch","gross":500,"deductions":0,"net":500,"tiles":null,"substrate":null,"volume":6000},{"room":"r1","surface":"ceiling","wall":null,"zone":null,"finish":{"id":"b1","name":"Board","kind":"board","thickness":12},"name":"Board","from":null,"to":null,"length":null,"openings":[],"gross":12000000,"deductions":500,"net":11999500,"tiles":null,"substrate":null,"volume":143994000},{"room":"r1","surface":"wall","wall":"w1","zone":"z1","finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":0,"to":1200,"length":4000,"openings":["d1","w1"],"zoneName":"Paint band","gross":4800000,"deductions":1440000,"net":3360000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":3360000,"litres":0.882,"primer":0.39199999999999996}},{"room":"r1","surface":"wall","wall":"w1","zone":null,"finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":1200,"to":2700,"length":4000,"openings":["d1","w1"],"gross":6000000,"deductions":1890000,"net":4110000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":4110000,"litres":1.078875,"primer":0.4795000000000001}},{"room":"r1","surface":"wall","wall":"w2","zone":null,"finish":{"id":"c1","name":"Paint","kind":"coat","thickness":0,"coat":{"coats":3,"primer":true,"cover":12,"primerCover":9,"cans":[2.5,10],"waste":5}},"name":"Paint","from":0,"to":2400,"length":3000,"openings":["w2"],"gross":7200000,"deductions":360000,"net":6840000,"tiles":null,"substrate":null,"volume":0,"paint":{"area":6840000,"litres":1.7955,"primer":0.798}},{"room":"r1","surface":"skirting","wall":null,"zone":null,"finish":null,"name":"Skirt","from":null,"to":100,"length":5980,"openings":["d1"],"gross":7000,"deductions":1020,"net":5980,"tiles":null,"substrate":null,"volume":0}],"totals":[{"finish":"b1","name":"Board","kind":"board","tiles":null,"substrate":null,"volume":144000000,"rows":2,"gross":12000500,"deductions":500,"net":12000000},{"finish":"t1","name":"Floor tile","kind":"tile","tiles":{"whole":0,"cut":62,"order":69,"estimated":true,"saved":0},"substrate":{"name":"Screed","volume":550000000},"volume":110000000,"rows":2,"materials":{"jointLength":54545.75308277097,"grout":1636372.592483129,"groutKg":2.945470666469632,"adhesive":55,"spacers":62,"pack":200,"packs":1,"estimated":true},"gross":12000002,"deductions":1000002,"net":11000000},{"finish":"c1","name":"Paint","kind":"coat","tiles":null,"substrate":null,"volume":0,"rows":3,"paint":{"area":14310000,"litres":3.7563750000000002,"primer":1.6695000000000002,"cans":[{"size":10,"n":1}],"primerCans":[{"size":2.5,"n":1}]},"gross":18000000,"deductions":3690000,"net":14310000}]}"##
        ))
    );
    let rows = room["rows"].as_array().cloned().unwrap_or_default();
    let with_mat: Vec<Value> = rows.iter().filter(|r| r.get("materials").is_some_and(|m| m.is_object())).cloned().collect();
    assert_eq!(
        stringify(&sum_materials(&with_mat)),
        stringify(&want(
            r##"{"jointLength":54545.75308277097,"grout":1636372.592483129,"groutKg":2.945470666469632,"adhesive":55,"spacers":62,"pack":200,"packs":1,"estimated":true}"##
        ))
    );
    assert_eq!(
        stringify(&sum_materials(&rows)),
        stringify(&want(
            r##"{"jointLength":54545.75308277097,"grout":1636372.592483129,"groutKg":2.945470666469632,"adhesive":55,"spacers":62,"pack":200,"packs":1,"estimated":true}"##
        ))
    );
    assert_eq!(
        stringify(&sum_paint(&rows, &fin_coat)),
        stringify(&want(
            r##"{"area":14310000,"litres":3.7563750000000002,"primer":1.6695000000000002,"cans":[{"size":10,"n":1}],"primerCans":[{"size":2.5,"n":1}]}"##
        ))
    );
    let with_paint: Vec<Value> = rows.iter().filter(|r| r.get("paint").is_some_and(|p| p.is_object())).cloned().collect();
    assert_eq!(
        stringify(&sum_paint(&with_paint, &fin_coat)),
        stringify(&want(
            r##"{"area":14310000,"litres":3.7563750000000002,"primer":1.6695000000000002,"cans":[{"size":10,"n":1}],"primerCans":[{"size":2.5,"n":1}]}"##
        ))
    );
    assert_eq!(stringify(&sum_paint(&[], &fin_coat)), stringify(&want(r##"null"##)));
}

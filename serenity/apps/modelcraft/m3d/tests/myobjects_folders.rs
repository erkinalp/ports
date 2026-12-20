//! Oracle from node with ModelCraft's app/myobjects/folders.js at modelcraft-v0.14.0: DEPTH/PART, cleanPath, cleanName,
//! baseName/parentOf/join/depthOf/within, folderPaths, buildTree, objectsIn, the four plan* functions (changes, empties,
//! map, errors), search and stillEmpty. Canonical JSON dump.
use cc_m3d::myobjects_folders as F;
use serde_json::{Value, json};

const ORACLE: &str = r#"{DEPTH=n:4.00000000000000000e0,PART=n:4.00000000000000000e1,cleanName=[[s:Sink,s:Sink],[s:  a   b ,s:a b],[s:a/b,null],[s:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx,s:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx],[s:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx,null],[s:,null],[s:  ,null],[null,null],[s:Kitchen Sinks,s:Kitchen Sinks]],cleanPath=[[s:Kitchen / Sinks/,s:Kitchen/Sinks],[s:,s:],[s:Top,s:Top],[s:Kitchen/Sinks,s:Kitchen/Sinks],[s: A/B/C/D ,s:A/B/C/D],[s:A/B/C/D/E,null],[s:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx,null],[s:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx/y,s:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx/y],[s: / ,s:],[null,s:],[s:a//b,s:a/b],[s:  a   b  /c ,s:a b/c]],folderPaths=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Office,s:Office/Desks,s:Office/Empty,s:Old,s:Old/Sub],folderPathsNoEmpty=[s:Kitchen,s:Kitchen/Sinks,s:Office,s:Office/Desks],objectsIn=[[s:Kitchen,[s:u1,s:u2,s:u4]],[s:Office,[s:u5,s:u6]],[s:,[]]],planDropFolder=[{changes=[{folder=s:Office/Kitchen/Sinks,uuid=s:u1},{folder=s:Office/Kitchen,uuid=s:u2},{folder=s:Office/Kitchen/Sinks,uuid=s:u4}],empties=[s:Office/Kitchen/Sinks/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:Office/Kitchen,s:Office/Kitchen/Sinks,s:Office/Kitchen/Sinks/Spare,s:Office/Desks,s:Old/Sub,s:]},{changes=[{folder=s:Desks,uuid=s:u6}],empties=[s:Kitchen/Sinks/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Desks,s:Old/Sub,s:]},{changes=[],empties=[s:Kitchen/Sinks/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Office/Desks,s:Old/Sub,s:]},{changes=[{folder=s:Kitchen/Sub/Office,uuid=s:u5},{folder=s:Kitchen/Sub/Office/Desks,uuid=s:u6}],empties=[s:Kitchen/Sinks/Spare,s:Kitchen/Sub/Office/Empty,s:Old/Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Kitchen/Sub/Office/Desks,s:Old/Sub,s:]}],planMoveFolder=[{changes=[{folder=s:Cuisine/Sinks,uuid=s:u1},{folder=s:Cuisine,uuid=s:u2},{folder=s:Cuisine/Sinks,uuid=s:u4}],empties=[s:Cuisine/Sinks/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:Cuisine,s:Cuisine/Sinks,s:Cuisine/Sinks/Spare,s:Office/Desks,s:Old/Sub,s:]},{changes=[{folder=s:Kitchen/Work,uuid=s:u5},{folder=s:Kitchen/Work/Desks,uuid=s:u6}],empties=[s:Kitchen/Sinks/Spare,s:Kitchen/Work/Empty,s:Old/Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Kitchen/Work/Desks,s:Old/Sub,s:]},{changes=[],empties=[s:Kitchen/Sinks/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Office/Desks,s:Old/Sub,s:]},{error=s:inside},{error=s:exists},{error=s:folder},{error=s:exists},{error=s:deep},{changes=[],empties=[s:Kitchen/Sinks/Spare,s:Office/Empty,s:New/Place/Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Office/Desks,s:New/Place/Sub,s:]}],planMoveObject=[{changes=[{folder=s:Office,uuid=s:u3}]},{changes=[{folder=s:Office,uuid=s:u3}]},{changes=[]},{error=s:folder},{error=s:folder},{changes=[{folder=s:Office/Desks,uuid=s:u1}]},{changes=[]}],planRemoveFolder=[{changes=[{folder=s:Sinks,uuid=s:u1},{folder=s:,uuid=s:u2},{folder=s:Sinks,uuid=s:u4}],empties=[s:Sinks/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:,s:Sinks,s:Sinks/Spare,s:Office/Desks,s:Old/Sub,s:]},{changes=[{folder=s:Kitchen,uuid=s:u1},{folder=s:Kitchen,uuid=s:u4}],empties=[s:Kitchen/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:Kitchen,s:Kitchen,s:Kitchen/Spare,s:Office/Desks,s:Old/Sub,s:]},{changes=[{folder=s:Office,uuid=s:u6}],empties=[s:Kitchen/Sinks/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Office,s:Old/Sub,s:]},{changes=[],empties=[s:Kitchen/Sinks/Spare,s:Office/Empty,s:Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Office/Desks,s:Sub,s:]},{error=s:folder},{changes=[],empties=[s:Kitchen/Sinks/Spare,s:Office/Empty,s:Old/Sub],mapped=[s:Kitchen,s:Kitchen/Sinks,s:Kitchen/Sinks/Spare,s:Office/Desks,s:Old/Sub,s:]}],search=[[s:basin,[s:u1]],[s:ACME,[s:u1,s:u2]],[s:loft,[s:u3,s:u6]],[s:office desks,[s:u6]],[s:sinks,[s:u1,s:u4]],[s:zzz,[]],[s:,[]],[s:kitchen,[s:u1,s:u2,s:u4]],[s:FURNITURE,[s:u3,s:u6]],[s:b-200,[s:u1]]],simple={baseName=[[s:Kitchen/Sinks,s:Sinks],[s:Top,s:Top],[s:,s:]],depthOf=[[s:,n:0.00000000000000000e0],[s:Top,n:1.00000000000000000e0],[s:Kitchen/Sinks,n:2.00000000000000000e0],[s:A/B/C/D,n:4.00000000000000000e0]],join=[[s:Kitchen,s:Sinks,s:Kitchen/Sinks],[s:,s:Top,s:Top],[s:A/B,s:C,s:A/B/C]],parentOf=[[s:Kitchen/Sinks,s:Kitchen],[s:Top,s:],[s:,s:]],within=[[s:Kitchen/Sinks,s:Kitchen,true],[s:Kitchen,s:Kitchen,true],[s:Kitchenette,s:Kitchen,false],[s:Kitchen/Sinks,s:,false],[s:a,s:b,false]]},stillEmpty=[[s:Kitchen/Sinks/Spare,s:Office/Empty,s:Old/Sub],[s:Kitchen/Sinks/Spare/More,s:Office/Empty]],tree={children=[{children=[{children=[{children=[],name=s:Spare,objects=[],path=s:Kitchen/Sinks/Spare}],name=s:Sinks,objects=[{category=s:Sinks,folder=s:Kitchen/Sinks,maker=s:ACME,model=s:B-200,name=s:Basin,uuid=s:u1},{category=s:Storage,folder=s:Kitchen/Sinks,maker=s:WoodCo,model=s:C-9,name=s:Cabinet,uuid=s:u4}],path=s:Kitchen/Sinks}],name=s:Kitchen,objects=[{category=s:Taps,folder=s:Kitchen,maker=s:ACME,model=s:F-1,name=s:Faucet,uuid=s:u2}],path=s:Kitchen},{children=[{children=[],name=s:Desks,objects=[{category=s:Furniture,folder=s:Office/Desks,maker=s:Loft,model=s:D1,name=s:desk,uuid=s:u6}],path=s:Office/Desks},{children=[],name=s:Empty,objects=[],path=s:Office/Empty}],name=s:Office,objects=[{category=s:Misc,folder=s:Office,maker=s:x,model=s:m,name=s:Apple,uuid=s:u5}],path=s:Office},{children=[{children=[],name=s:Sub,objects=[],path=s:Old/Sub}],name=s:Old,objects=[],path=s:Old}],name=s:,objects=[{category=s:Furniture,folder=s:,maker=s:Loft,model=s:,name=s:chair,uuid=s:u3}],path=s:}}"#;

fn norm_num(x: f64) -> String {
    let s = format!("{x:.17e}");
    let (m, e) = s.split_once('e').unwrap();
    let n: i32 = e.parse().unwrap();
    format!("{m}e{n}")
}
fn canon(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Number(n) => format!("n:{}", norm_num(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => format!("s:{s}"),
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{k}={}", canon(&o[*k]))).collect::<Vec<_>>().join(","))
        }
    }
}
fn mp(r: &F::MovePlan, samples: &[&str], out_samples: &mut Vec<Value>) -> Value {
    if let Some(e) = r.error {
        return json!({"error": e});
    }
    let mapped: Vec<Value> = samples
        .iter()
        .map(|s| {
            let m = (r.map.as_ref().unwrap())(s);
            out_samples.push(json!(m.clone()));
            json!(m)
        })
        .collect();
    json!({"changes": r.changes, "empties": r.empties, "mapped": mapped})
}
fn ids(cards: &[Value]) -> Vec<Value> {
    cards.iter().map(|c| c.get("uuid").cloned().unwrap_or(Value::Null)).collect()
}

fn summary() -> Value {
    let cards: Vec<Value> = json!([
        {"uuid": "u1", "name": "Basin", "folder": "Kitchen/Sinks", "maker": "ACME", "model": "B-200", "category": "Sinks"},
        {"uuid": "u2", "name": "Faucet", "folder": "Kitchen", "maker": "ACME", "model": "F-1", "category": "Taps"},
        {"uuid": "u3", "name": "chair", "folder": "", "maker": "Loft", "model": "", "category": "Furniture"},
        {"uuid": "u4", "name": "Cabinet", "folder": "Kitchen/Sinks", "maker": "WoodCo", "model": "C-9", "category": "Storage"},
        {"uuid": "u5", "name": "Apple", "folder": "Office", "maker": "x", "model": "m", "category": "Misc"},
        {"uuid": "u6", "name": "desk", "folder": "Office/Desks", "maker": "Loft", "model": "D1", "category": "Furniture"}
    ])
    .as_array()
    .unwrap()
    .clone();
    let empties: Vec<String> = ["Kitchen/Sinks/Spare", "Office/Empty", "Old/Sub"].iter().map(|s| s.to_string()).collect();
    let cp_in: [Value; 12] = [
        json!("Kitchen / Sinks/"),
        json!(""),
        json!("Top"),
        json!("Kitchen/Sinks"),
        json!(" A/B/C/D "),
        json!("A/B/C/D/E"),
        json!("x".repeat(41)),
        json!(format!("{}/y", "x".repeat(40))),
        json!(" / "),
        Value::Null,
        json!("a//b"),
        json!("  a   b  /c "),
    ];
    let clean_path: Vec<Value> = cp_in
        .iter()
        .map(|s| {
            let text = s.as_str().unwrap_or("");
            json!([s, F::clean_path(text)])
        })
        .collect();
    let cn_in: [Value; 9] = [
        json!("Sink"),
        json!("  a   b "),
        json!("a/b"),
        json!("x".repeat(40)),
        json!("x".repeat(41)),
        json!(""),
        json!("  "),
        Value::Null,
        json!("Kitchen Sinks"),
    ];
    let clean_name: Vec<Value> = cn_in.iter().map(|s| json!([s, F::clean_name(s.as_str().unwrap_or(""))])).collect();
    let bn: Vec<Value> = ["Kitchen/Sinks", "Top", ""].iter().map(|p| json!([p, F::base_name(p)])).collect();
    let po: Vec<Value> = ["Kitchen/Sinks", "Top", ""].iter().map(|p| json!([p, F::parent_of(p)])).collect();
    let jn: Vec<Value> = [["Kitchen", "Sinks"], ["", "Top"], ["A/B", "C"]].iter().map(|&[a, b]| json!([a, b, F::join(a, b)])).collect();
    let dp: Vec<Value> = ["", "Top", "Kitchen/Sinks", "A/B/C/D"].iter().map(|p| json!([p, F::depth_of(p)])).collect();
    let wi: Vec<Value> =
        [["Kitchen/Sinks", "Kitchen"], ["Kitchen", "Kitchen"], ["Kitchenette", "Kitchen"], ["Kitchen/Sinks", ""], ["a", "b"]]
            .iter()
            .map(|&[p, r]| json!([p, r, F::within(p, r)]))
            .collect();
    let simple = json!({
        "baseName": bn,
        "parentOf": po,
        "join": jn,
        "depthOf": dp,
        "within": wi,
    });
    let folder_paths: Vec<Value> = F::folder_paths(&cards, &empties).into_iter().map(|s| json!(s)).collect();
    let folder_paths_no_empty: Vec<Value> = F::folder_paths(&cards, &[]).into_iter().map(|s| json!(s)).collect();
    let tree = F::build_tree(&cards, &empties);
    let objects_in: Vec<Value> = [["Kitchen"], ["Office"], [""]].iter().map(|&[p]| json!([p, ids(&F::objects_in(&cards, p))])).collect();
    let samples = ["Kitchen", "Kitchen/Sinks", "Kitchen/Sinks/Spare", "Office/Desks", "Old/Sub", ""];
    let mut sink: Vec<Value> = Vec::new();
    let mut plan_move_object: Vec<Value> = Vec::new();
    for (uuid, folder) in [
        ("u3", "Office"),
        ("u3", "Office"),
        ("u3", ""),
        ("u9", "Office"),
        ("u3", "A/B/C/D/E"),
        ("u1", "  Office / Desks "),
        ("u1", "Kitchen / Sinks/"),
    ] {
        plan_move_object.push(F::plan_move_object(&cards, uuid, folder));
    }
    let plan_move_folder: Vec<Value> = [
        ("Kitchen", "Cuisine"),
        ("Office", "Kitchen/Work"),
        ("Office", "Office"),
        ("Office", "Office/Desks/Deep"),
        ("Old", "Office"),
        ("", "X"),
        ("Kitchen", "Office"),
        ("Kitchen", "A/B/C/D"),
        ("Old", "New/Place"),
    ]
    .iter()
    .map(|&(f, t)| mp(&F::plan_move_folder(&cards, f, t, &empties), &samples, &mut sink))
    .collect();
    let plan_drop_folder: Vec<Value> = [("Kitchen", "Office"), ("Office/Desks", ""), ("Old", ""), ("Office", "Kitchen/Sub")]
        .iter()
        .map(|&(f, into)| mp(&F::plan_drop_folder(&cards, f, into, &empties), &samples, &mut sink))
        .collect();
    let plan_remove_folder: Vec<Value> = [("Kitchen"), ("Kitchen/Sinks"), ("Office/Desks"), ("Old"), (""), ("nope")]
        .iter()
        .map(|&p| mp(&F::plan_remove_folder(&cards, p, &empties), &samples, &mut sink))
        .collect();
    let search: Vec<Value> = ["basin", "ACME", "loft", "office desks", "sinks", "zzz", "", "kitchen", "FURNITURE", "b-200"]
        .iter()
        .map(|q| json!([q, ids(&F::search(&cards, q))]))
        .collect();
    let still_empty = json!([
        F::still_empty(&cards, &empties),
        F::still_empty(&cards, &["Kitchen/Sinks/Spare/More".to_string(), "Kitchen/Sinks".to_string(), "Office/Empty".to_string()])
    ]);
    json!({
        "DEPTH": F::DEPTH, "PART": F::PART, "cleanPath": clean_path, "cleanName": clean_name, "simple": simple,
        "folderPaths": folder_paths, "folderPathsNoEmpty": folder_paths_no_empty, "tree": tree, "objectsIn": objects_in,
        "planMoveObject": plan_move_object, "planMoveFolder": plan_move_folder, "planDropFolder": plan_drop_folder,
        "planRemoveFolder": plan_remove_folder, "search": search, "stillEmpty": still_empty,
    })
}

#[test]
fn myobjects_folders_oracle() {
    let got = canon(&summary());
    if got != ORACLE {
        let i = got.bytes().zip(ORACLE.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(ORACLE.len()));
        let lo = i.saturating_sub(200);
        panic!(
            "folders oracle mismatch at byte {i}:\n got: {}\nwant: {}",
            &got[lo..(i + 300).min(got.len())],
            &ORACLE[lo..(i + 300).min(ORACLE.len())]
        );
    }
}

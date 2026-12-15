//! `myobjects/folders.js` against the JS module run under node: cleanPath, baseName/parentOf/join/depthOf/within,
//! cleanName, folderPaths, buildTree, objectsIn, the plan* move/drop/remove plans (with their errors), search and
//! stillEmpty.

use cc_markup::json::stringify;
use cc_markup::myobj_folders::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_my_object_folders() {
    assert_eq!(DEPTH, 4);
    assert_eq!(PART, 40);
    assert_eq!(stringify(&clean_path(&want(r##"null"##))), stringify(&want(r##""""##)));
    assert_eq!(stringify(&clean_path(&want(r##""""##))), stringify(&want(r##""""##)));
    assert_eq!(stringify(&clean_path(&want(r##"" Kitchen /  Sinks ""##))), stringify(&want(r##""Kitchen/Sinks""##)));
    assert_eq!(stringify(&clean_path(&want(r##""/a//b/""##))), stringify(&want(r##""a/b""##)));
    assert_eq!(stringify(&clean_path(&want(r##""a/b/c/d/e""##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_path(&want(r##""a/b/c/d""##))), stringify(&want(r##""a/b/c/d""##)));
    assert_eq!(stringify(&clean_path(&want(r##""xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx""##))), stringify(&want(r##"null"##)));
    assert_eq!(
        stringify(&clean_path(&want(r##""xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx""##))),
        stringify(&want(r##""xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx""##))
    );
    assert_eq!(stringify(&clean_path(&want(r##""a / / b""##))), stringify(&want(r##""a/b""##)));
    assert_eq!(stringify(&clean_path(&want(r##"5"##))), stringify(&want(r##""5""##)));
    assert_eq!(base_name(&want(r##""Kitchen/Sinks""##)), "Sinks");
    assert_eq!(base_name(&want(r##""Kitchen""##)), "Kitchen");
    assert_eq!(base_name(&want(r##""""##)), "");
    assert_eq!(parent_of(&want(r##""Kitchen/Sinks""##)), "Kitchen");
    assert_eq!(parent_of(&want(r##""Kitchen""##)), "");
    assert_eq!(parent_of(&want(r##""""##)), "");
    assert_eq!(join(&want(r##""a""##), &want(r##""b""##)), "a/b");
    assert_eq!(join(&want(r##""""##), &want(r##""b""##)), "b");
    assert_eq!(depth_of(&want(r##""a/b""##)), 2);
    assert_eq!(depth_of(&want(r##""""##)), 0);
    assert_eq!(depth_of(&Value::Null), 0);
    assert!(within(&want(r##""a/b""##), &want(r##""a""##)));
    assert!(within(&want(r##""a""##), &want(r##""a""##)));
    assert!(!within(&want(r##""ab""##), &want(r##""a""##)));
    assert!(!within(&want(r##""a""##), &want(r##""""##)));
    assert!(!within(&want(r##""a""##), &Value::Null));
    assert_eq!(stringify(&clean_name(&want(r##"" My  Object ""##))), stringify(&want(r##""My Object""##)));
    assert_eq!(stringify(&clean_name(&want(r##""a/b""##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_name(&want(r##""""##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_name(&want(r##"null"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_name(&want(r##""xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx""##))), stringify(&want(r##"null"##)));
    assert_eq!(
        stringify(&clean_name(&want(r##""xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx""##))),
        stringify(&want(r##""xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx""##))
    );
    assert_eq!(stringify(&clean_name(&want(r##""Ümlaut-thing""##))), stringify(&want(r##""Ümlaut-thing""##)));
    let cards = want(
        r##"[{"uuid":"u1","name":"Sink","maker":"Acme","model":"S1","category":"Plumbing","folder":"Kitchen/Sinks"},{"uuid":"u2","name":"Tap","maker":"bob","model":"T2","category":"Plumbing","folder":"Kitchen"},{"uuid":"u3","name":"Chair","maker":"Acme","model":"C3","category":"Furniture","folder":""},{"uuid":"u4","name":"Door","maker":"acme","model":"D4","category":"Joinery","folder":"Kitchen/Sinks/Steel"},{"uuid":"u5","name":"Sink unit","maker":"Acme","model":"S2","category":"Plumbing","folder":"Bath/"},{"uuid":"u6","name":"","maker":"","model":"","category":"","folder":"Kitchen"}]"##,
    );
    let empties = want(r##"["Kitchen/Sinks","Bath","Kitchen/Empty","Attic"]"##);
    assert_eq!(
        stringify(&Value::Array(folder_paths(&cards, &empties))),
        stringify(&want(r##"["Attic","Bath","Kitchen","Kitchen/Empty","Kitchen/Sinks","Kitchen/Sinks/Steel"]"##))
    );
    assert_eq!(
        stringify(&build_tree(&cards, &empties)),
        stringify(&want(
            r##"{"path":"","name":"","children":[{"path":"Attic","name":"Attic","children":[],"objects":[]},{"path":"Bath","name":"Bath","children":[],"objects":[]},{"path":"Kitchen","name":"Kitchen","children":[{"path":"Kitchen/Empty","name":"Empty","children":[],"objects":[]},{"path":"Kitchen/Sinks","name":"Sinks","children":[{"path":"Kitchen/Sinks/Steel","name":"Steel","children":[],"objects":[{"uuid":"u4","name":"Door","maker":"acme","model":"D4","category":"Joinery","folder":"Kitchen/Sinks/Steel"}]}],"objects":[{"uuid":"u1","name":"Sink","maker":"Acme","model":"S1","category":"Plumbing","folder":"Kitchen/Sinks"}]}],"objects":[{"uuid":"u6","name":"","maker":"","model":"","category":"","folder":"Kitchen"},{"uuid":"u2","name":"Tap","maker":"bob","model":"T2","category":"Plumbing","folder":"Kitchen"}]}],"objects":[{"uuid":"u3","name":"Chair","maker":"Acme","model":"C3","category":"Furniture","folder":""},{"uuid":"u5","name":"Sink unit","maker":"Acme","model":"S2","category":"Plumbing","folder":"Bath/"}]}"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(objects_in(&cards, &want(r##""Kitchen""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"["u1","u2","u4","u6"]"##))
    );
    assert_eq!(
        stringify(&Value::Array(objects_in(&cards, &want(r##""""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"[]"##))
    );
    assert_eq!(
        stringify(&Value::Array(objects_in(&cards, &want(r##""Bath""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"["u5"]"##))
    );
    assert_eq!(
        stringify(&plan_move_object(&cards, &want(r##""u1""##), &want(r##""Kitchen/Sinks""##))),
        stringify(&want(r##"{"changes":[]}"##))
    );
    assert_eq!(
        stringify(&plan_move_object(&cards, &want(r##""u1""##), &want(r##""Living""##))),
        stringify(&want(r##"{"changes":[{"uuid":"u1","folder":"Living"}]}"##))
    );
    assert_eq!(
        stringify(&plan_move_object(&cards, &want(r##""zz""##), &want(r##""Living""##))),
        stringify(&want(r##"{"error":"folder"}"##))
    );
    assert_eq!(stringify(&plan_move_object(&cards, &want(r##""u3""##), &want(r##""""##))), stringify(&want(r##"{"changes":[]}"##)));
    assert_eq!(stringify(&plan_move_object(&cards, &want(r##""u2""##), &want(r##""Kitchen""##))), stringify(&want(r##"{"changes":[]}"##)));
    assert_eq!(
        stringify(&plan_move_object(&cards, &want(r##""u1""##), &want(r##"null"##))),
        stringify(&want(r##"{"changes":[{"uuid":"u1","folder":""}]}"##))
    );
    assert_eq!(
        stringify(&plan_move_object(&cards, &want(r##""u1""##), &want(r##""a/b/c/d/e""##))),
        stringify(&want(r##"{"error":"folder"}"##))
    );
    assert_eq!(
        stringify(&plan_move_folder(&cards, &want(r##""Kitchen""##), &want(r##""Kitchen New""##), &empties)),
        stringify(&want(
            r##"{"changes":[{"uuid":"u1","folder":"Kitchen New/Sinks"},{"uuid":"u2","folder":"Kitchen New"},{"uuid":"u4","folder":"Kitchen New/Sinks/Steel"},{"uuid":"u6","folder":"Kitchen New"}],"empties":["Kitchen New/Sinks","Bath","Kitchen New/Empty","Attic"]}"##
        ))
    );
    assert_eq!(
        stringify(&plan_move_folder(&cards, &want(r##""Kitchen""##), &want(r##""Kitchen""##), &empties)),
        stringify(&want(r##"{"changes":[],"empties":["Kitchen/Sinks","Bath","Kitchen/Empty","Attic"]}"##))
    );
    assert_eq!(
        stringify(&plan_move_folder(&cards, &want(r##""Kitchen""##), &want(r##""Kitchen/Sub""##), &empties)),
        stringify(&want(r##"{"error":"inside"}"##))
    );
    assert_eq!(
        stringify(&plan_move_folder(&cards, &want(r##""Kitchen""##), &want(r##""Bath""##), &empties)),
        stringify(&want(r##"{"error":"exists"}"##))
    );
    assert_eq!(
        stringify(&plan_move_folder(&cards, &want(r##""Kitchen/Sinks""##), &want(r##""Attic/Sinks""##), &empties)),
        stringify(&want(
            r##"{"changes":[{"uuid":"u1","folder":"Attic/Sinks"},{"uuid":"u4","folder":"Attic/Sinks/Steel"}],"empties":["Attic/Sinks","Bath","Kitchen/Empty","Attic"]}"##
        ))
    );
    assert_eq!(
        stringify(&plan_move_folder(&cards, &want(r##""Kitchen/Sinks/Steel""##), &want(r##""Bath/Deep/Deeper/Deepest""##), &empties)),
        stringify(&want(
            r##"{"changes":[{"uuid":"u4","folder":"Bath/Deep/Deeper/Deepest"}],"empties":["Kitchen/Sinks","Bath","Kitchen/Empty","Attic"]}"##
        ))
    );
    assert_eq!(
        stringify(&plan_move_folder(&cards, &want(r##""""##), &want(r##""X""##), &empties)),
        stringify(&want(r##"{"error":"folder"}"##))
    );
    assert_eq!(
        stringify(&plan_move_folder(&cards, &want(r##""Kitchen""##), &want(r##""""##), &empties)),
        stringify(&want(r##"{"error":"folder"}"##))
    );
    assert_eq!(
        stringify(&plan_drop_folder(&cards, &want(r##""Kitchen/Sinks""##), &want(r##""Bath""##), &empties)),
        stringify(&want(
            r##"{"changes":[{"uuid":"u1","folder":"Bath/Sinks"},{"uuid":"u4","folder":"Bath/Sinks/Steel"}],"empties":["Bath/Sinks","Bath","Kitchen/Empty","Attic"]}"##
        ))
    );
    assert_eq!(
        stringify(&plan_drop_folder(&cards, &want(r##""Kitchen/Sinks""##), &want(r##""""##), &empties)),
        stringify(&want(
            r##"{"changes":[{"uuid":"u1","folder":"Sinks"},{"uuid":"u4","folder":"Sinks/Steel"}],"empties":["Sinks","Bath","Kitchen/Empty","Attic"]}"##
        ))
    );
    assert_eq!(
        stringify(&plan_drop_folder(&cards, &want(r##""Kitchen/Sinks""##), &want(r##""a/b/c/d/e""##), &empties)),
        stringify(&want(
            r##"{"changes":[{"uuid":"u1","folder":"Sinks"},{"uuid":"u4","folder":"Sinks/Steel"}],"empties":["Sinks","Bath","Kitchen/Empty","Attic"]}"##
        ))
    );
    assert_eq!(
        stringify(&plan_remove_folder(&cards, &want(r##""Kitchen/Sinks""##), &empties)),
        stringify(&want(
            r##"{"changes":[{"uuid":"u1","folder":"Kitchen"},{"uuid":"u4","folder":"Kitchen/Steel"}],"empties":["Bath","Kitchen/Empty","Attic"]}"##
        ))
    );
    assert_eq!(
        stringify(&plan_remove_folder(&cards, &want(r##""Kitchen""##), &empties)),
        stringify(&want(
            r##"{"changes":[{"uuid":"u1","folder":"Sinks"},{"uuid":"u2","folder":""},{"uuid":"u4","folder":"Sinks/Steel"},{"uuid":"u6","folder":""}],"empties":["Sinks","Bath","Empty","Attic"]}"##
        ))
    );
    assert_eq!(stringify(&plan_remove_folder(&cards, &want(r##""""##), &empties)), stringify(&want(r##"{"error":"folder"}"##)));
    assert_eq!(
        stringify(&plan_remove_folder(&cards, &want(r##""Nope""##), &empties)),
        stringify(&want(r##"{"changes":[],"empties":["Kitchen/Sinks","Bath","Kitchen/Empty","Attic"]}"##))
    );
    assert_eq!(
        stringify(&Value::Array(search(&cards, &want(r##""sink""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"["u1","u4","u5"]"##))
    );
    assert_eq!(
        stringify(&Value::Array(search(&cards, &want(r##""acme sink""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"["u1","u4","u5"]"##))
    );
    assert_eq!(
        stringify(&Value::Array(search(&cards, &want(r##""acme""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"["u1","u3","u4","u5"]"##))
    );
    assert_eq!(
        stringify(&Value::Array(search(&cards, &want(r##""zzz""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"[]"##))
    );
    assert_eq!(
        stringify(&Value::Array(search(&cards, &want(r##""""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"[]"##))
    );
    assert_eq!(
        stringify(&Value::Array(search(&cards, &want(r##""Bath""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"["u5"]"##))
    );
    assert_eq!(
        stringify(&Value::Array(search(&cards, &want(r##""furniture chair""##)).into_iter().map(|c| c["uuid"].clone()).collect())),
        stringify(&want(r##"["u3"]"##))
    );
    assert_eq!(stringify(&Value::Array(still_empty(&cards, &empties))), stringify(&want(r##"["Kitchen/Empty","Attic"]"##)));
    assert_eq!(stringify(&Value::Array(still_empty(&cards, &want(r##"["Kitchen","Bath","Nope"]"##)))), stringify(&want(r##"["Nope"]"##)));
}

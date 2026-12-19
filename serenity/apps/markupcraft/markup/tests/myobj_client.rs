//! The DOM-free model of `myobjects/keep-store.js` and `myobjects/my-objects.js` against the JS run under node:
//! the UUID and token rules, readToken, sizeText and the keep-store record bytes and error codes, the list answer and
//! card cleaning, the URLSearchParams query, the request paths and bodies, listAll's loop limits, the EN table and fmt.

use cc_markup::js::{len16, parse_date};
use cc_markup::json::stringify;
use cc_markup::myobj_client::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

const U: &str = "123e4567-e89b-12d3-a456-426614174000";

#[test]
fn the_constants_and_the_ids() {
    assert_eq!(API, "/api/v1/library");
    assert_eq!(MAX_ITEM_BYTES, 8 * 1024 * 1024);
    assert_eq!(VIEW_MIME, "application/x-cadcraft-myobject");
    assert_eq!(MOVE_MIME, "application/x-cadcraft-myobject-move");
    assert_eq!(KEEP_DB, "cadcraft-myobjects");
    assert_eq!(EMPTY_FOLDERS_KEY, "cadcraft.myobjects.emptyfolders");
    assert_eq!(LIST_PER, 48.0);
    assert_eq!(LIST_ALL_PER, 100.0);
    assert_eq!(LIST_MAX_PAGES, 30.0);
    assert_eq!(MY_ITEMS_PATH, "/my-items");
    let uuids = [
        "123e4567-e89b-12d3-a456-426614174000",
        "123E4567-E89B-12D3-A456-426614174000",
        "123e4567e89b12d3a456426614174000",
        "123e4567-e89b-12d3-a456-42661417400",
        "123e4567-e89b-12d3-a456-4266141740000",
        "g23e4567-e89b-12d3-a456-426614174000",
        "",
    ];
    let uuids_want = [true, true, false, false, false, false, false];
    for (i, s) in uuids.iter().enumerate() {
        assert_eq!(is_uuid(s), uuids_want[i], "uuid {i}");
    }
    let tok = format!("ccu_{}", "a".repeat(20));
    let tokens = [
        tok.clone(),
        format!("ccu_{}", "A".repeat(80)),
        format!("ccu_{}", "a".repeat(19)),
        format!("ccu_{}", "a".repeat(81)),
        format!("ccu_{}-", "a".repeat(19)),
        format!("CCU_{}", "a".repeat(20)),
        format!("ccu_{}=", "a".repeat(20)),
        format!("ccu_{}", "a1B2".repeat(5)),
    ];
    let tokens_want = [true, true, false, false, false, false, false, true];
    for (i, s) in tokens.iter().enumerate() {
        assert_eq!(valid_token(s), tokens_want[i], "token {i}");
    }
}

#[test]
fn the_stored_sign_in() {
    let tok = format!("ccu_{}", "a".repeat(20));
    let now = parse_date("2026-01-02T03:04:05.000Z");
    let stored = [
        format!(r##"{{"token":"{tok}"}}"##),
        format!(r##"{{"token":"{tok}","expires_at":"2026-01-02T04:00:00Z"}}"##),
        format!(r##"{{"token":"{tok}","expires_at":"2026-01-02T02:00:00Z"}}"##),
        format!(r##"{{"token":"{tok}","expires_at":null}}"##),
        format!(r##"{{"token":"{tok}","expires_at":""}}"##),
        r##"{"token":"bad"}"##.to_string(),
        format!(r##"{{"token":"{tok}","expires_at":"nope"}}"##),
    ];
    let mut cases: Vec<Option<&str>> = stored.iter().map(|s| Some(s.as_str())).collect();
    cases.extend([None, Some(""), Some("{oops"), Some("null"), Some("[]"), Some("5")]);
    let eq_now = format!(r##"{{"token":"{tok}","expires_at":"2026-01-02T03:04:05.000Z"}}"##);
    cases.push(Some(&eq_now));
    let expected = [true, true, false, true, true, false, false, false, false, false, false, false, false, false];
    for (i, s) in cases.iter().enumerate() {
        assert_eq!(read_token(*s, now).as_deref() == Some(tok.as_str()), expected[i], "stored {i}");
    }
}

#[test]
fn the_keep_store_sizes_and_records() {
    let bs = [0.0, 1.0, 1023.0, 1023.5, 1024.0, 10239.0, 10240.0, 1048575.0, 1048576.0, 1572864.0, 10485760.0, 5e6];
    let want_sizes = ["0 B", "1 B", "1023 B", "1023.5 B", "1.0 KB", "10.0 KB", "10 KB", "1024 KB", "1.0 MB", "1.5 MB", "10.0 MB", "4.8 MB"];
    for (i, b) in bs.iter().enumerate() {
        assert_eq!(size_text(*b), want_sizes[i], "size {i}");
    }
    let rec = |r: &str, want_bytes: f64| {
        let got = kept_record(&want(r));
        assert_eq!(got.get("bytes").and_then(Value::as_f64), Some(want_bytes), "{r}");
    };
    rec(r##"{"uuid":"u1","version":1,"card":{},"folder":"","text":"abc"}"##, 3.0);
    rec(r##"{"uuid":"u2","version":1,"card":{},"folder":"a","text":"éé"}"##, 2.0);
    rec(r##"{"uuid":"u3","version":1,"card":{},"folder":"","text":"","bytes":12}"##, 12.0);
    rec(r##"{"uuid":"u4","version":1,"card":{},"folder":"","text":"xyz","bytes":0}"##, 3.0);
    rec(r##"{"uuid":"u5","text":"😀"}"##, 2.0);
    let got = kept_record(&want(r##"{"uuid":"u1","text":"abc"}"##));
    assert_eq!(stringify(&got), stringify(&want(r##"{"uuid":"u1","text":"abc","bytes":3}"##)));
    assert_eq!(keep_error_code(Some("QuotaExceededError")), "full");
    assert_eq!(keep_error_code(Some("unavailable")), "unavailable");
    assert_eq!(keep_error_code(Some("Error")), "failed");
    assert_eq!(keep_error_code(Some("")), "failed");
    assert_eq!(keep_error_code(None), "failed");
}

#[test]
fn the_query_paths_and_bodies() {
    assert_eq!(my_items_query("", 1.0, 48.0), "/my-items?page=1&per=48");
    assert_eq!(my_items_query("sink", 2.0, 100.0), "/my-items?q=sink&page=2&per=100");
    assert_eq!(my_items_query("a b&c=d/é~*", 3.0, 7.0), "/my-items?q=a+b%26c%3Dd%2F%C3%A9%7E*&page=3&per=7");
    assert_eq!(my_items_query("Kitchen/Sinks", 1.0, 100.0), "/my-items?q=Kitchen%2FSinks&page=1&per=100");
    assert_eq!(my_items_query("0", 1.0, 48.0), "/my-items?q=0&page=1&per=48");
    assert_eq!(my_items_query("?", 1.0, 48.0), "/my-items?q=%3F&page=1&per=48");
    assert_eq!(my_items_query("+'%!", 12.0, 3.0), "/my-items?q=%2B%27%25%21&page=12&per=3");
    let fb = file_body(U, "Kitchen/Sinks", &[Value::from("a")]);
    assert_eq!(
        stringify(&fb.unwrap_or(Value::Null)),
        stringify(&want(&format!(r##"{{"action":"file","uuid":"{U}","folder":"Kitchen/Sinks","tags":["a"]}}"##)))
    );
    let fb0 = file_body(U, "", &[]);
    assert_eq!(
        stringify(&fb0.unwrap_or(Value::Null)),
        stringify(&want(&format!(r##"{{"action":"file","uuid":"{U}","folder":"","tags":[]}}"##)))
    );
    assert_eq!(file_body("bad", "", &[]), Err("not an object id"));
    assert_eq!(remove_path(U).as_deref(), Ok(format!("/my-items?uuid={U}").as_str()));
    assert_eq!(remove_path("bad"), Err("not an object id"));
    let item = want(r##"{"format":"cadcraft-library-item","name":"Sink"}"##);
    let kb = keep_body(&item, "sink.json");
    assert_eq!(
        stringify(&kb),
        stringify(&want(r##"{"item":{"format":"cadcraft-library-item","name":"Sink"},"source_name":"sink.json"}"##))
    );
    let kb160 = keep_body(&item, &"x".repeat(200));
    assert_eq!(kb160.get("source_name").and_then(Value::as_str).map(len16), Some(160));
    let kb_uni = keep_body(&item, &"😀".repeat(100));
    assert_eq!(kb_uni.get("source_name").and_then(Value::as_str).map(len16), Some(160));
    let url = item_json_path(U, &want("\"2\""));
    assert_eq!(url.as_deref(), Ok(format!("{API}/items/{U}/2/item.json?dynamic=1").as_str()));
    assert_eq!(item_json_path(U, &want("2")), url);
    assert_eq!(item_json_path(U, &want("0")), Err("not an object version"));
    assert_eq!(item_json_path(U, &want("2.5")), Err("not an object version"));
    assert_eq!(item_json_path(U, &want("\"x\"")), Err("not an object version"));
    assert_eq!(item_json_path("x", &want("1")), Err("not an object version"));
}

#[test]
fn the_list_loop_and_answers() {
    let rows: [(f64, usize, usize, f64, bool); 7] = [
        (1.0, 0, 0, 10.0, false),
        (1.0, 1, 1, 10.0, true),
        (1.0, 10, 9, 10.0, false),
        (1.0, 9, 9, 10.0, true),
        (30.0, 5, 5, 100.0, false),
        (29.0, 5, 5, 100.0, true),
        (31.0, 5, 5, 100.0, false),
    ];
    for (page, items, page_items, total, want_more) in rows {
        assert_eq!(list_all_more(page, items, page_items, total), want_more, "page {page}");
    }
    let lists = [
        (
            r##"{"items":[{"uuid":"123e4567-e89b-12d3-a456-426614174000","n":1},null,{"uuid":"bad"},{"uuid":"123E4567-E89B-12D3-A456-42661417400f","n":2}],"page":"2","per":"10","total":"5","limit":"100"}"##,
            48.0,
            r##"{"items":[{"uuid":"123e4567-e89b-12d3-a456-426614174000","n":1},{"uuid":"123E4567-E89B-12D3-A456-42661417400f","n":2}],"page":2,"per":10,"total":5,"limit":100}"##,
        ),
        (r##"{"items":"x","page":0,"per":0,"total":null}"##, 48.0, r##"{"items":[],"page":1,"per":48,"total":0,"limit":0}"##),
        (r##"{}"##, 48.0, r##"{"items":[],"page":1,"per":48,"total":0,"limit":0}"##),
        (r##"{"items":[],"page":"x","per":"x","total":"x","limit":"x"}"##, 7.0, r##"{"items":[],"page":1,"per":7,"total":0,"limit":0}"##),
    ];
    for (d, per, expect) in lists {
        let got = clean_list(&want(d), per);
        assert_eq!(stringify(&got), stringify(&want(expect)), "{d}");
    }
}

#[test]
fn the_cards() {
    let cards = [
        (
            format!(r##"{{"uuid":"{U}","version":"2","name":"Sink","maker":"Acme","model":"S1","category":"Plumbing","kind":"mesh","preview_url":"/p.svg","folder":"Kitchen / Sinks","tags":["a",2,null]}}"##),
            format!(r##"{{"uuid":"{U}","version":2,"name":"Sink","maker":"Acme","model":"S1","category":"Plumbing","kind":"mesh","preview_url":"/p.svg","folder":"Kitchen/Sinks","tags":["a","2","null"]}}"##),
        ),
        (
            r##"{"uuid":"u","version":0,"name":5,"maker":false,"model":null,"category":"","kind":{},"preview_url":"","folder":"a/b/c/d/e","tags":"x"}"##.to_string(),
            r##"{"uuid":"u","version":1,"name":"5","maker":"","model":"","category":"","kind":"[object Object]","preview_url":"","folder":"","tags":[]}"##.to_string(),
        ),
        (
            r##"{"uuid":"u","version":2.5,"name":"Sink","preview_url":"/p.svg","folder":"/a//b/","tags":[]}"##.to_string(),
            r##"{"uuid":"u","version":2.5,"name":"Sink","maker":"","model":"","category":"","kind":"","preview_url":"/p.svg","folder":"a/b","tags":[]}"##.to_string(),
        ),
        (
            "{}".to_string(),
            r##"{"version":1,"name":"","maker":"","model":"","category":"","kind":"","preview_url":"","folder":"","tags":[]}"##.to_string(),
        ),
    ];
    for (x, expect) in cards {
        let got = clean_card(&want(&x));
        assert_eq!(stringify(&got), stringify(&want(&expect)), "{x}");
    }
}

#[test]
fn the_english_words_and_their_placeholders() {
    assert_eq!(EN.len(), 76);
    assert_eq!(en("myobj.title"), Some("My objects"));
    assert_eq!(
        en("myobj.keep.unavailable"),
        Some("This browser does not allow storing files here (private window or storage turned off). Nothing was stored.")
    );
    assert_eq!(en("myobj.folder.bad"), Some("A folder name is 1 to {part} characters, with no \"/\"."));
    assert_eq!(en("no.such.key"), None);
    assert_eq!(fmt(en("myobj.count").unwrap_or(""), &want(r##"{"n":3,"limit":100}"##)), "3 of 100 objects");
    assert_eq!(
        fmt(en("myobj.keep.done").unwrap_or(""), &want(r##"{"name":"Sink","n":2,"size":"3.4 KB"}"##)),
        "Kept \"Sink\" on this computer: 2 objects, 3.4 KB."
    );
    assert_eq!(fmt(en("myobj.folder.bad").unwrap_or(""), &want(r##"{"part":40}"##)), "A folder name is 1 to 40 characters, with no \"/\".");
    assert_eq!(fmt("no {vars} here", &Value::Null), "no {vars} here");
    assert_eq!(fmt("a {x} b {y} c", &want(r##"{"x":0,"y":null}"##)), "a 0 b {y} c");
    assert_eq!(fmt("{a}{b}{a}", &want(r##"{"a":"1","b":"two"}"##)), "1two1");
    assert_eq!(fmt("{x", &want(r##"{"x":1}"##)), "{x");
    assert_eq!(fmt("{x-y}", &want(r##"{"x-y":1}"##)), "{x-y}");
    assert_eq!(fmt("é {name} ü", &want(r##"{"name":"Zé"}"##)), "é Zé ü");
    assert_eq!(en_fmt("myobj.count", &want(r##"{"n":3,"limit":100}"##)), "3 of 100 objects");
    assert_eq!(en_fmt("missing.key", &want(r##"{"n":3}"##)), "missing.key");
}

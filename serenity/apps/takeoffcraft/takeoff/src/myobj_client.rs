//! The DOM-free model of `myobjects/keep-store.js` and `myobjects/my-objects.js` (0.12 PO.3 / 0.14 MW.503).
//!
//! What is here (the small pure pieces; the IndexedDB store, the dialog DOM, `fetch`, `sessionStorage`/`localStorage` and
//! the window messaging are the panel's, not the model's):
//!   API, MAX_ITEM_BYTES, VIEW_MIME, MOVE_MIME, KEEP_DB, EMPTY_FOLDERS_KEY, LIST_PER, LIST_ALL_PER, LIST_MAX_PAGES
//!   is_uuid(s), valid_token(s), read_token(stored, nowMs)      — the UUID and `ccu_…` token rules, the stored sign-in
//!   clean_card(x), clean_list(d, per)                          — a card and one list answer made safe to show
//!   my_items_query(q, page, per)                               — `/my-items?q=…&page=…&per=…` (URLSearchParams encoding)
//!   file_body(uuid, folder, tags), remove_path(uuid), keep_body(item, sourceName), item_json_path(uuid, version)
//!   list_all_more(page, items, pageItems, total)               — listAll's loop condition (pages of 100, at most 30)
//!   size_text(b), kept_record(r), keep_error_code(name)        — keep-store's text, record bytes and error codes
//!   EN, en(key), fmt(s, vars), en_fmt(key, vars)               — the panel's English fallback and `{name}` formatting
//!
//! keep-store.js has no record validation of its own: `replaceAll` spreads each record and fills `bytes` when it is
//! missing or 0 ([`kept_record`] is that expression); `fail` maps an error name to 'full' | 'unavailable' | 'failed'
//! ([`keep_error_code`]). The IndexedDB transaction itself is browser work and is not modelled here.

use crate::jv::{len16, num_str as num_to_string, truthy};
use crate::myobj_folders::clean_path;
use cc_m3d::js::{slice16, to_fixed};
use serde_json::{Map, Value, json};

/// The Library API root.
pub const API: &str = "/api/v1/library";
/// An item.json's largest size taken by "Keep a file".
pub const MAX_ITEM_BYTES: usize = 8 * 1024 * 1024;
/// A row dragged out of the panel onto a host's view (a host that sets viewDrag).
pub const VIEW_MIME: &str = "application/x-cadcraft-myobject";
/// A row dragged onto a folder.
pub const MOVE_MIME: &str = "application/x-cadcraft-myobject-move";
/// keep-store.js's IndexedDB database.
pub const KEEP_DB: &str = "cadcraft-myobjects";
/// localStorage key of the empty folders the panel keeps.
pub const EMPTY_FOLDERS_KEY: &str = "cadcraft.myobjects.emptyfolders";
/// `list`'s default page size.
pub const LIST_PER: f64 = 48.0;
/// `listAll`'s page size.
pub const LIST_ALL_PER: f64 = 100.0;
/// `listAll`'s page limit (`page <= 30` after the increment).
pub const LIST_MAX_PAGES: f64 = 30.0;
/// The path of the list / keep / file / remove calls (before `API`).
pub const MY_ITEMS_PATH: &str = "/my-items";

/// `/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i`.
pub fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (i, &c) in b.iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if c != b'-' {
                return false;
            }
        } else if !c.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

/// `/^ccu_[A-Za-z0-9]{20,80}$/`.
pub fn valid_token(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("ccu_") else { return false };
    (20..=80).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_alphanumeric())
}

const MS_PER_DAY: f64 = 86_400_000.0;

/// Days from 1970-01-01 to the first of a month (proleptic Gregorian; `m` 0-based, may be out of 0..11), MakeDay.
fn days_from_civil(y: f64, m: f64) -> f64 {
    let ym = y + (m / 12.0).floor();
    let mn = m - (m / 12.0).floor() * 12.0;
    let y2 = if mn < 2.0 { ym - 1.0 } else { ym };
    let era = (y2 / 400.0).floor();
    let yoe = y2 - era * 400.0;
    let mp = (mn + 10.0) % 12.0;
    let doy = ((153.0 * mp + 2.0) / 5.0).floor();
    let doe = yoe * 365.0 + (yoe / 4.0).floor() - (yoe / 100.0).floor() + doy;
    era * 146_097.0 + doe - 719_468.0
}

/// `new Date(s)` for the ISO forms V8 reads (`YYYY`, `YYYY-MM`, `YYYY-MM-DD`, `±YYYYYY-…`, `T` / `t` / space,
/// `HH:mm[:ss[.f…]]`, `Z` / `z` / `±HH[:]mm`): a date alone or with an offset is UTC; a date-time without an offset is
/// read as UTC here too (the host's zone is not in this crate). Spec gap: V8's legacy forms ("Oct 10 2026") are NaN.
fn parse_date(s: &str) -> f64 {
    let b = s.trim().as_bytes();
    let mut i = 0usize;
    let num = |i: &mut usize, min: usize, max: usize| -> Option<f64> {
        let start = *i;
        let mut v = 0.0f64;
        while *i < b.len() && i.saturating_sub(start) < max {
            match b.get(*i) {
                Some(c) if c.is_ascii_digit() => {
                    v = v * 10.0 + f64::from(c.saturating_sub(b'0'));
                    *i = i.saturating_add(1);
                }
                _ => break,
            }
        }
        if i.saturating_sub(start) < min { None } else { Some(v) }
    };
    let year = match b.first() {
        Some(b'+') | Some(b'-') => {
            let neg = b.first() == Some(&b'-');
            i = 1;
            let y = match num(&mut i, 6, 6) {
                Some(y) => y,
                None => return f64::NAN,
            };
            if neg && y == 0.0 {
                return f64::NAN;
            }
            if neg { -y } else { y }
        }
        _ => match num(&mut i, 4, 4) {
            Some(y) => y,
            None => return f64::NAN,
        },
    };
    let mut month = 1.0;
    let mut day = 1.0;
    let mut date_only = true;
    if b.get(i) == Some(&b'-') {
        i = i.saturating_add(1);
        month = match num(&mut i, 1, 2) {
            Some(m) => m,
            None => return f64::NAN,
        };
        if b.get(i) == Some(&b'-') {
            i = i.saturating_add(1);
            day = match num(&mut i, 1, 2) {
                Some(d) => d,
                None => return f64::NAN,
            };
        }
    }
    let (mut h, mut mi, mut sec, mut ms) = (0.0, 0.0, 0.0, 0.0);
    let mut offset_min = 0.0;
    let mut has_offset = false;
    if matches!(b.get(i), Some(b'T' | b't' | b' ')) {
        date_only = false;
        i = i.saturating_add(1);
        h = match num(&mut i, 2, 2) {
            Some(v) => v,
            None => return f64::NAN,
        };
        if b.get(i) != Some(&b':') {
            return f64::NAN;
        }
        i = i.saturating_add(1);
        mi = match num(&mut i, 2, 2) {
            Some(v) => v,
            None => return f64::NAN,
        };
        if b.get(i) == Some(&b':') {
            i = i.saturating_add(1);
            sec = match num(&mut i, 2, 2) {
                Some(v) => v,
                None => return f64::NAN,
            };
            if b.get(i) == Some(&b'.') {
                i = i.saturating_add(1);
                let start = i;
                let mut k = 0usize;
                while let Some(c) = b.get(i).filter(|c| c.is_ascii_digit()) {
                    if k < 3 {
                        ms = ms * 10.0 + f64::from(c.saturating_sub(b'0'));
                        k = k.saturating_add(1);
                    }
                    i = i.saturating_add(1);
                }
                if i == start {
                    return f64::NAN;
                }
                while k < 3 {
                    ms *= 10.0;
                    k = k.saturating_add(1);
                }
            }
        }
        match b.get(i) {
            Some(b'Z' | b'z') => {
                has_offset = true;
                i = i.saturating_add(1);
            }
            Some(&c @ (b'+' | b'-')) => {
                has_offset = true;
                i = i.saturating_add(1);
                let oh = match num(&mut i, 2, 2) {
                    Some(v) => v,
                    None => return f64::NAN,
                };
                if b.get(i) == Some(&b':') {
                    i = i.saturating_add(1);
                }
                let om = match num(&mut i, 2, 2) {
                    Some(v) => v,
                    None => return f64::NAN,
                };
                offset_min = (oh * 60.0 + om) * if c == b'+' { 1.0 } else { -1.0 };
            }
            _ => {}
        }
    }
    if i != b.len() {
        return f64::NAN;
    }
    if !(1.0..=12.0).contains(&month) || !(1.0..=31.0).contains(&day) || h > 24.0 || mi > 59.0 || sec > 59.0 {
        return f64::NAN;
    }
    if h == 24.0 && (mi != 0.0 || sec != 0.0 || ms != 0.0) {
        return f64::NAN;
    }
    let dayn = days_from_civil(year, month - 1.0) + day - 1.0;
    let t = dayn * MS_PER_DAY + h * 3_600_000.0 + mi * 60_000.0 + sec * 1000.0 + ms - offset_min * 60_000.0;
    if !(date_only || has_offset) {
        // no zone database here: a local date-time is read as UTC
    }
    if !t.is_finite() || t.abs() > 8.64e15 { f64::NAN } else { t + 0.0 }
}

/// `readToken()`: the stored `{ token, expires_at }` (sessionStorage text) → the token when it is valid and not ended.
/// `now_ms` is `Date.now()`. An empty/absent stored value is read as `'null'`.
pub fn read_token(stored: Option<&str>, now_ms: f64) -> Option<String> {
    let text = match stored {
        None => "null".to_string(),
        Some(s) if s.is_empty() => "null".to_string(),
        Some(s) => s.to_string(),
    };
    let o: Value = serde_json::from_str(&text).ok()?;
    if !truthy(Some(&o)) {
        return None;
    }
    let token = match o.get("token") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    if !valid_token(&token) {
        return None;
    }
    if let Some(exp) = o.get("expires_at").filter(|v| truthy(Some(v))) {
        let t = parse_date(&to_js_string(exp));
        if !(t > now_ms) {
            return None;
        }
    }
    Some(token)
}

/// `String(v)` for a present value.
fn to_js_string(v: &Value) -> String {
    crate::jv::to_string(Some(v))
}

/// `v || d` for a string-ish value: the value's text when truthy, else `d`.
fn or_str(v: Option<&Value>, d: &str) -> String {
    if truthy(v) { v.map(to_js_string).unwrap_or_default() } else { d.to_string() }
}

/// `+v || d`: ToNumber, or `d` when that is 0 or NaN.
fn num_or(v: Option<&Value>, d: f64) -> f64 {
    let n = crate::jv::to_number(v);
    if n != 0.0 && !n.is_nan() { n } else { d }
}

/// One card of a `listAll` answer (refresh's mapping): the fields the panel shows, cleaned.
pub fn clean_card(x: &Value) -> Value {
    let mut m = Map::new();
    if let Some(u) = x.get("uuid") {
        m.insert("uuid".to_string(), u.clone());
    }
    m.insert("version".to_string(), Value::from(num_or(x.get("version"), 1.0)));
    for k in ["name", "maker", "model", "category", "kind"] {
        m.insert(k.to_string(), Value::from(or_str(x.get(k), "")));
    }
    let preview = match x.get("preview_url") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => Value::from(""),
    };
    m.insert("preview_url".to_string(), preview);
    let folder = match clean_path(x.get("folder").unwrap_or(&Value::Null)) {
        Value::String(s) if !s.is_empty() => s,
        _ => String::new(),
    };
    m.insert("folder".to_string(), Value::from(folder));
    let tags: Vec<Value> = match x.get("tags") {
        Some(Value::Array(a)) => a.iter().map(|v| Value::from(to_js_string(v))).collect(),
        _ => Vec::new(),
    };
    m.insert("tags".to_string(), Value::Array(tags));
    Value::Object(m)
}

/// One `list` answer: the items with a valid uuid, and the page numbers coerced with `+x || default`.
pub fn clean_list(d: &Value, per: f64) -> Value {
    let items: Vec<Value> = match d.get("items") {
        Some(Value::Array(a)) => a
            .iter()
            .filter(|x| {
                if !truthy(Some(x)) {
                    return false;
                }
                let u = match x.get("uuid") {
                    Some(v) if truthy(Some(v)) => to_js_string(v),
                    _ => String::new(),
                };
                is_uuid(&u)
            })
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    json!({
        "items": items,
        "page": num_or(d.get("page"), 1.0),
        "per": num_or(d.get("per"), per),
        "total": num_or(d.get("total"), 0.0),
        "limit": num_or(d.get("limit"), 0.0),
    })
}

/// URLSearchParams serialisation of one key=value piece: alphanumerics and `*-._` stay, space is `+`, the rest `%XX`.
fn enc_component(s: &str) -> String {
    let mut out = String::new();
    for &b in s.as_bytes() {
        match b {
            b' ' => out.push('+'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(char::from(b)),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `/my-items?q=…&page=…&per=…`: `q` only when non-empty, then `page` and `per` always (String(number)).
pub fn my_items_query(q: &str, page: f64, per: f64) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !q.is_empty() {
        parts.push(format!("q={}", enc_component(q)));
    }
    parts.push(format!("page={}", enc_component(&num_to_string(page))));
    parts.push(format!("per={}", enc_component(&num_to_string(per))));
    format!("{MY_ITEMS_PATH}?{}", parts.join("&"))
}

/// `file(uuid, folder, tags)`: the POST /my-items body; an id that is not a uuid is refused.
pub fn file_body(uuid: &str, folder: &str, tags: &[Value]) -> Result<Value, &'static str> {
    if !is_uuid(uuid) {
        return Err("not an object id");
    }
    Ok(json!({ "action": "file", "uuid": uuid, "folder": folder, "tags": tags }))
}

/// `remove(uuid)`: the path passed to `call` (DELETE); an id that is not a uuid is refused.
pub fn remove_path(uuid: &str) -> Result<String, &'static str> {
    if !is_uuid(uuid) {
        return Err("not an object id");
    }
    Ok(format!("{MY_ITEMS_PATH}?uuid={uuid}"))
}

/// `keep(item, sourceName)`: the POST /my-items body; source_name is cut to 160 UTF-16 code units.
pub fn keep_body(item: &Value, source_name: &str) -> Value {
    json!({ "item": item, "source_name": slice16(source_name, 160) })
}

/// `itemJson(uuid, version)`: the full URL fetched (`API + /items/uuid/version/item.json?dynamic=1`); a bad id or a
/// version that is not a positive integer is refused.
pub fn item_json_path(uuid: &str, version: &Value) -> Result<String, &'static str> {
    let v = crate::jv::to_number(Some(version));
    if !is_uuid(uuid) || !(v.is_finite() && v.fract() == 0.0 && v > 0.0) {
        return Err("not an object version");
    }
    Ok(format!("{API}/items/{uuid}/{}/item.json?dynamic=1", num_to_string(v)))
}

/// `listAll`'s loop condition after `page` was fetched: the next page is fetched while fewer items were gathered than
/// `total`, the page was not empty, and `page + 1 <= 30`.
pub fn list_all_more(page: f64, items_len: usize, page_items: usize, total: f64) -> bool {
    (items_len as f64) < total && page_items > 0 && page + 1.0 <= LIST_MAX_PAGES
}

/// `sizeText(b)`: B under 1 KB, KB (1 decimal under 10 KB, else 0), else MB with 1 decimal.
pub fn size_text(b: f64) -> String {
    if b < 1024.0 {
        format!("{} B", num_to_string(b))
    } else if b < 1_048_576.0 {
        format!("{} KB", to_fixed(b / 1024.0, if b < 10_240.0 { 1 } else { 0 }))
    } else {
        format!("{} MB", to_fixed(b / 1_048_576.0, 1))
    }
}

/// `replaceAll`'s record: `{ ...r, bytes: r.bytes || (r.text ? r.text.length : 0) }` (text.length in UTF-16 units).
pub fn kept_record(r: &Value) -> Value {
    let mut out: Map<String, Value> = match r {
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    };
    let bytes = match r.get("bytes") {
        Some(b) if truthy(Some(b)) => b.clone(),
        _ => {
            let n: f64 = match r.get("text") {
                Some(Value::String(s)) if !s.is_empty() => len16(s) as f64,
                Some(Value::Array(a)) if !a.is_empty() => a.len() as f64,
                _ => 0.0,
            };
            Value::from(n)
        }
    };
    out.insert("bytes".to_string(), bytes);
    Value::Object(out)
}

/// `fail(e)`'s error name → the code every KeepStore call rejects with ('full' | 'unavailable' | 'failed').
pub fn keep_error_code(name: Option<&str>) -> &'static str {
    match name {
        Some("QuotaExceededError") => "full",
        Some("unavailable") => "unavailable",
        _ => "failed",
    }
}

/// The panel's English fallback words (my-objects.js `EN`).
#[rustfmt::skip]
pub const EN: &[(&str, &str)] = &[
    ("myobj.title", "My objects"),
    ("myobj.intro", "Your own objects, kept private on your account: only you (and staff, for takedowns) can see them."),
    ("myobj.signin.intro", "Sign in to the library to see and keep your own objects."),
    ("myobj.signin", "Sign in to the library"),
    ("myobj.signout", "Sign out of the library"),
    ("myobj.signed", "Signed in to the library."),
    ("myobj.signin.ended", "The library sign-in ended. Sign in again."),
    ("myobj.search", "Search"),
    ("myobj.search.label", "Search your objects by name, maker or model"),
    ("myobj.count", "{n} of {limit} objects"),
    ("myobj.count.plain", "{n} objects"),
    ("myobj.empty", "You have not kept any objects yet. Choose \"Keep a file\" to add one."),
    ("myobj.nomatch", "No object matches."),
    ("myobj.loading", "Loading your objects..."),
    ("myobj.private", "Private"),
    ("myobj.version", "version {v}"),
    ("myobj.remove", "Remove"),
    ("myobj.remove.ask", "Remove \"{name}\" from My objects?"),
    ("myobj.remove.yes", "Remove it"),
    ("myobj.remove.no", "Keep it"),
    ("myobj.removed", "Removed \"{name}\" from My objects."),
    ("myobj.keep", "Keep a file"),
    ("myobj.keep.help", "An object file (item.json from the Library) joins My objects."),
    ("myobj.kept", "Kept \"{name}\" in My objects."),
    ("myobj.kept.n", "Kept {n} objects in My objects."),
    ("myobj.keep.bad", "{file} is not an object file this panel keeps."),
    ("myobj.keep.fail", "{file}: {why}"),
    ("myobj.use.busy", "Working..."),
    ("myobj.close", "Close"),
    ("myobj.closed", "My objects is not open to your account yet."),
    ("myobj.unreachable", "The library could not be reached."),
    ("myobj.answered", "The library answered {status}."),
    ("myobj.nopreview", "No picture"),
    ("myobj.cat", "Category"),
    ("myobj.folder.new", "New folder"),
    ("myobj.folder.new.in", "New folder inside"),
    ("myobj.folder.name", "Folder name"),
    ("myobj.folder.ok", "OK"),
    ("myobj.folder.cancel", "Cancel"),
    ("myobj.folder.rename", "Rename"),
    ("myobj.folder.remove", "Remove folder"),
    ("myobj.folder.top", "All objects (top level)"),
    ("myobj.folder.n", "{n} objects"),
    ("myobj.folder.made", "Made the folder \"{name}\"."),
    ("myobj.folder.renamed", "Renamed to \"{name}\"."),
    ("myobj.folder.removed", "Removed the folder \"{name}\": its objects are one level up, none deleted."),
    ("myobj.folder.moved", "Moved to \"{name}\"."),
    ("myobj.folder.top.moved", "Moved to the top level."),
    ("myobj.folder.bad", "A folder name is 1 to {part} characters, with no \"/\"."),
    ("myobj.folder.exists", "A folder with that name is already there."),
    ("myobj.folder.inside", "A folder cannot go inside itself."),
    ("myobj.folder.deep", "Folders go {depth} levels deep at most."),
    ("myobj.folder.fail", "Could not file it: {why}"),
    ("myobj.folder.empty.note", "An empty folder is kept on this computer only until it holds an object."),
    ("myobj.move", "Move to"),
    ("myobj.move.label", "Move \"{name}\" to a folder"),
    ("myobj.drag.hint", "Drag a row onto a folder, or out of this window onto the view."),
    ("myobj.in", "in {folder}"),
    ("myobj.keep.local", "Keep on this computer"),
    ("myobj.keep.local.title", "Store this folder's object files in this browser to list and use them with no connection. This computer only."),
    ("myobj.keep.refresh", "Refresh"),
    ("myobj.keep.refresh.title", "Fetch the folder again from your account (needs a connection)."),
    ("myobj.keep.stop", "Stop keeping"),
    ("myobj.keep.stop.title", "Delete this folder's stored copy from this computer. Your account is not changed."),
    ("myobj.keep.mark", "On this computer {size}"),
    ("myobj.keep.done", "Kept \"{name}\" on this computer: {n} objects, {size}."),
    ("myobj.keep.refreshed", "Refreshed \"{name}\": {n} objects, {size}."),
    ("myobj.keep.stopped", "Stopped keeping \"{name}\". The room is free again."),
    ("myobj.keep.busy", "Keeping {n} of {total}..."),
    ("myobj.keep.full", "This browser has no room to keep it (or refuses to store files). Nothing was stored."),
    ("myobj.keep.unavailable", "This browser does not allow storing files here (private window or storage turned off). Nothing was stored."),
    ("myobj.keep.failed", "Could not store the files. Nothing was stored."),
    ("myobj.keep.offline", "No connection: showing the objects kept on this computer."),
    ("myobj.keep.offline.only", "Only kept folders are listed while there is no connection."),
    ("myobj.keep.size", "Kept on this computer: {size}"),
    ("myobj.keep.local.off", "Not on this computer"),
];

/// `EN[key]`, or None.
pub fn en(key: &str) -> Option<&'static str> {
    EN.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

fn prop<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(k),
        Value::Array(a) => k.parse::<usize>().ok().and_then(|i| a.get(i)),
        _ => None,
    }
}

/// `fmt(s, vars)`: `{name}` → `String(vars[name])` when vars is truthy and the value is not null; unknown names stay.
pub fn fmt(s: &str, vars: &Value) -> String {
    if !truthy(Some(vars)) {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while let Some(&c) = chars.get(i) {
        if c == '{' {
            let mut j = i.saturating_add(1);
            while chars.get(j).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_') {
                j = j.saturating_add(1);
            }
            if j > i.saturating_add(1) && chars.get(j) == Some(&'}') {
                let key: String = chars.get(i.saturating_add(1)..j).unwrap_or(&[]).iter().collect();
                match prop(vars, &key) {
                    Some(v) if !v.is_null() => out.push_str(&to_js_string(v)),
                    _ => {
                        for c in chars.get(i..=j).unwrap_or(&[]) {
                            out.push(*c);
                        }
                    }
                }
                i = j.saturating_add(1);
                continue;
            }
        }
        out.push(c);
        i = i.saturating_add(1);
    }
    out
}

/// The default `say(key, vars)`: the English fallback for `key` (or the key itself) with `{name}` filled in.
pub fn en_fmt(key: &str, vars: &Value) -> String {
    fmt(en(key).unwrap_or(key), vars)
}

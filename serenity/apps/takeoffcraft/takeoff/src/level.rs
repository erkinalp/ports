//! `level.js` (in part) — bid packages and bid leveling (TakeoffCraft 0.6 LC.13). DOM-free.
//!
//! A bid package is the estimate's scope for one trade: the items of one CSI division (items without a CSI number make
//! their own package, key ''). Its scope lines are the items (quantity, unit, our own cost = the item's estimate rows —
//! item, second conditions, assembly parts — before markups) and the sheets their marks are on.
//!
//! `state.bids = [{ id 'v<n>', pkg ('' | '03' …), bidder, amount (cents), excl: [item ids the bid leaves out], note,
//! src? { p, r, v, late } }]`. Leveling puts a package's bids side by side on the same scope: each left-out item is
//! filled with a plug at our own cost of it, so leveled = amount + Σ plugs. The low bid is the lowest leveled one (the
//! first entered on a tie).
//!
//! `bid_packages`, `leveling`, `package_csv` (what to send a subcontractor, no prices), `clean_bid`, `clean_bids`,
//! `add_bid`, `update_bid`, `remove_bid`, `clean_awards`, `set_award`.
//!
//! Open: `applyAwards`, `mergeReview`, the requests (`bidreqs`).

use crate::i18n::{F, t, tf};
use crate::jv::{self, n, s};
use crate::model::{self, Ch, Res, Takeoff, clean_str};
use serde_json::{Map, Value};

pub const BID_LIMITS_BIDS: usize = 500;
pub const BID_LIMITS_BIDDER: usize = 120;
pub const BID_LIMITS_NOTE: usize = 400;
pub const BID_LIMITS_REQUESTS: usize = 200;

/// `pkgOf(it)`: the two-digit CSI division of an item, or ''.
pub fn pkg_of(it: Option<&Value>) -> String {
    match it.and_then(|x| x.get("csi")).and_then(Value::as_str) {
        Some(c) if !c.is_empty() => c.chars().take(2).collect(),
        _ => String::new(),
    }
}

fn pkg_ok(v: &str) -> bool {
    v.is_empty() || (v.len() == 2 && v.bytes().all(|b| b.is_ascii_digit()))
}

fn uuid_ok(v: &str) -> bool {
    let b = v.as_bytes();
    b.len() == 36
        && b.iter()
            .enumerate()
            .all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { *c == b'-' } else { c.is_ascii_digit() || (b'a'..=b'f').contains(c) })
}

fn find_item<'a>(items: &'a [Value], id: &str) -> Option<&'a Value> {
    items.iter().find(|x| jv::str(x.get("id")) == Some(id))
}

/// A bid, clean, or None. `items`: the takeoff's items (left-out items must be in the bid's package).
pub fn clean_bid(raw: &Value, items: &[Value]) -> Option<Value> {
    let o = raw.as_object()?;
    let pkg = match o.get("pkg") {
        Some(Value::String(p)) if pkg_ok(p) => p.clone(),
        _ => return None,
    };
    let bidder = clean_str(o.get("bidder"), BID_LIMITS_BIDDER);
    if bidder.is_empty() {
        return None;
    }
    let amount = jv::int(o.get("amount")).filter(|a| *a >= 0.0 && *a <= 1e13).unwrap_or(0.0);
    let mut excl: Vec<Value> = Vec::new();
    if let Some(Value::Array(list)) = o.get("excl") {
        for x in list {
            let Some(id) = x.as_str() else { continue };
            let Some(it) = find_item(items, id) else { continue };
            if pkg_of(Some(it)) != pkg {
                continue;
            }
            if !excl.iter().any(|e| e.as_str() == Some(id)) {
                excl.push(s(id));
            }
        }
    }
    let mut m = Map::new();
    m.insert("id".into(), s(jv::to_string(o.get("id"))));
    m.insert("pkg".into(), s(pkg));
    m.insert("bidder".into(), s(bidder));
    m.insert("amount".into(), n(amount));
    m.insert("excl".into(), Value::Array(excl));
    m.insert("note".into(), s(clean_str(o.get("note"), BID_LIMITS_NOTE)));
    if let Some(sr) = o.get("src").and_then(Value::as_object)
        && let (Some(p), Some(r)) = (sr.get("p").and_then(Value::as_str), sr.get("r").and_then(Value::as_str))
        && uuid_ok(p)
        && uuid_ok(r)
    {
        let v = jv::int(sr.get("v")).filter(|x| *x >= 1.0 && *x < 1e6).unwrap_or(1.0);
        let mut sm = Map::new();
        sm.insert("p".into(), s(p));
        sm.insert("r".into(), s(r));
        sm.insert("v".into(), n(v));
        sm.insert("late".into(), Value::Bool(sr.get("late") == Some(&Value::Bool(true))));
        m.insert("src".into(), Value::Object(sm));
    }
    Some(Value::Object(m))
}

/// `cleanBids(list, items)`.
pub fn clean_bids(list: &Value, items: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    if let Some(Value::Array(l)) = Some(list) {
        for raw in l.iter().take(BID_LIMITS_BIDS) {
            let Some(o) = raw.as_object() else { continue };
            let id = match o.get("id") {
                Some(Value::String(x)) if id40_ok(x) => x.clone(),
                _ => continue,
            };
            if ids.contains(&id) {
                continue;
            }
            if let Some(b) = clean_bid(raw, items) {
                ids.push(id);
                out.push(b);
            }
        }
    }
    out
}
fn id40_ok(x: &str) -> bool {
    !x.is_empty() && x.len() <= 40 && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn item_cost(est: &Value, id: &str) -> f64 {
    let Some(Value::Array(rows)) = est.get("rows") else { return 0.0 };
    let mut sum = 0.0;
    for r in rows {
        if r.get("error").is_some_and(|e| jv::truthy(Some(e))) {
            continue;
        }
        if jv::str(r.get("itemId")) == Some(id) {
            sum += jv::num(r.get("total")).unwrap_or(0.0);
        }
    }
    sum
}

/// `bidPackages(state, est, { title })` → the packages by CSI division, sorted (no number last: '99').
pub fn bid_packages(state: &Value, est: &Value, title: Option<&dyn Fn(&str) -> String>) -> Vec<Value> {
    let ttl = |k: &str| title.map_or_else(|| k.to_string(), |f| f(k));
    let items = jv::arr(state.get("items")).map(|l| l.to_vec()).unwrap_or_default();
    let rows = jv::arr(est.get("rows")).map(|l| l.to_vec()).unwrap_or_default();
    let qrow =
        |id: &str| rows.iter().rev().find(|r| jv::str(r.get("kind")) == Some("item") && jv::str(r.get("itemId")) == Some(id)).cloned();
    let sheets_of = |item: &str| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(Value::Array(marks)) = state.get("marks") {
            for m in marks {
                if jv::str(m.get("item")) == Some(item) {
                    let sh = jv::to_string(m.get("sheet"));
                    if !out.contains(&sh) {
                        out.push(sh);
                    }
                }
            }
        }
        out
    };
    let mut pkgs: Vec<(String, Value)> = Vec::new();
    for it in &items {
        let id = jv::to_string(it.get("id"));
        let k = pkg_of(Some(it));
        let idx = pkgs.iter().position(|(key, _)| *key == k);
        let idx = match idx {
            Some(i) => i,
            None => {
                let mut p = Map::new();
                p.insert("key".into(), s(k.clone()));
                p.insert("title".into(), s(ttl(&k)));
                p.insert("items".into(), Value::Array(Vec::new()));
                p.insert("sheets".into(), Value::Array(Vec::new()));
                p.insert("cost".into(), n(0.0));
                pkgs.push((k.clone(), Value::Object(p)));
                pkgs.len().saturating_sub(1)
            }
        };
        let cost = item_cost(est, &id);
        let r = qrow(&id);
        let qty = match &r {
            Some(row) if !row.get("error").is_some_and(|e| jv::truthy(Some(e))) => row.get("qty").cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
        let unit = r.as_ref().and_then(|x| jv::str(x.get("unit"))).unwrap_or("").to_string();
        let sheets = sheets_of(&id);
        let mut im = Map::new();
        im.insert("itemId".into(), s(id.clone()));
        im.insert("name".into(), it.get("name").cloned().unwrap_or(Value::Null));
        im.insert("csi".into(), s(jv::str(it.get("csi")).unwrap_or("")));
        im.insert("qty".into(), qty);
        im.insert("unit".into(), s(unit));
        im.insert("cost".into(), n(cost));
        im.insert("sheets".into(), Value::Array(sheets.iter().cloned().map(Value::String).collect()));
        if let Some((_, p)) = pkgs.get_mut(idx)
            && let Some(po) = p.as_object_mut()
        {
            if let Some(Value::Array(its)) = po.get_mut("items") {
                its.push(Value::Object(im));
            }
            let cur = jv::num(po.get("cost")).unwrap_or(0.0);
            po.insert("cost".into(), n(cur + cost));
            if let Some(Value::Array(ps)) = po.get_mut("sheets") {
                for sh in &sheets {
                    if !ps.iter().any(|x| x.as_str() == Some(sh.as_str())) {
                        ps.push(Value::String(sh.clone()));
                    }
                }
            }
        }
    }
    pkgs.sort_by(|a, b| {
        let ka = if a.0.is_empty() { "99".to_string() } else { a.0.clone() };
        let kb = if b.0.is_empty() { "99".to_string() } else { b.0.clone() };
        ka.cmp(&kb)
    });
    pkgs.into_iter().map(|(_, p)| p).collect()
}

/// `leveling(state, est, opts)`: each package with bids, its scope lined up and the low leveled bid.
pub fn leveling(state: &Value, est: &Value, title: Option<&dyn Fn(&str) -> String>) -> Vec<Value> {
    let pkgs = bid_packages(state, est, title);
    let bids = jv::arr(state.get("bids")).map(|l| l.to_vec()).unwrap_or_default();
    let mut out: Vec<Value> = Vec::new();
    for pkg in &pkgs {
        let key = jv::str(pkg.get("key")).unwrap_or("").to_string();
        let the_bids: Vec<&Value> = bids.iter().filter(|b| jv::str(b.get("pkg")) == Some(key.as_str())).collect();
        if the_bids.is_empty() {
            continue;
        }
        let pkg_items = jv::arr(pkg.get("items")).map(|l| l.to_vec()).unwrap_or_default();
        let in_pkg = |id: &str| pkg_items.iter().find(|x| jv::str(x.get("itemId")) == Some(id));
        let mut rows: Vec<Value> = Vec::new();
        let mut low: Option<(f64, String)> = None;
        for bid in &the_bids {
            let mut plugs: Vec<Value> = Vec::new();
            let mut plug = 0.0f64;
            if let Some(Value::Array(ex)) = bid.get("excl") {
                for id in ex {
                    let Some(id) = id.as_str() else { continue };
                    if let Some(pi) = in_pkg(id) {
                        let cost = jv::num(pi.get("cost")).unwrap_or(0.0);
                        plug += cost;
                        plugs.push(
                            serde_json::json!({ "itemId": id, "name": pi.get("name").cloned().unwrap_or(Value::Null), "cost": n(cost) }),
                        );
                    }
                }
            }
            let amount = jv::num(bid.get("amount")).unwrap_or(0.0);
            let leveled = amount + plug;
            let diff = leveled - jv::num(pkg.get("cost")).unwrap_or(0.0);
            let mut r = Map::new();
            r.insert("bid".into(), (*bid).clone());
            r.insert("plugs".into(), Value::Array(plugs));
            r.insert("plug".into(), n(plug));
            r.insert("leveled".into(), n(leveled));
            r.insert("diff".into(), n(diff));
            if low.as_ref().is_none_or(|(l, _)| leveled < *l) {
                low = Some((leveled, jv::to_string(bid.get("id"))));
            }
            rows.push(Value::Object(r));
        }
        let mut o = Map::new();
        o.insert("pkg".into(), pkg.clone());
        o.insert("ours".into(), pkg.get("cost").cloned().unwrap_or(Value::Null));
        o.insert("bids".into(), Value::Array(rows));
        o.insert("low".into(), s(low.map_or_else(String::new, |(_, id)| id)));
        out.push(Value::Object(o));
    }
    out
}

/// `csvCell`: a formula-looking cell gets a leading apostrophe; quotes for commas and line ends.
fn csv_cell(v: &str) -> String {
    let mut x = v.to_string();
    if x.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) {
        x = format!("'{x}");
    }
    if x.contains(',') || x.contains('"') || x.contains('\r') || x.contains('\n') { format!("\"{}\"", x.replace('"', "\"\"")) } else { x }
}

/// `packageCsv(pkg, sheetLabel)`: a package's scope for a subcontractor (no prices), CRLF.
pub fn package_csv(pkg: &Value, sheet_label: Option<&dyn Fn(&str) -> String>) -> String {
    let title = jv::str(pkg.get("title")).unwrap_or("").to_string();
    let label = |k: &str| sheet_label.map_or_else(|| k.to_string(), |f| f(k));
    let mut lines: Vec<Vec<String>> = Vec::new();
    lines.push(vec![tf("pkg.csv.title", &[("pkg", F::S(title))])]);
    lines.push(vec![t("pkg.csv.item"), t("pkg.csv.csi"), t("pkg.csv.qty"), t("pkg.csv.unit"), t("pkg.csv.sheets")]);
    if let Some(Value::Array(items)) = pkg.get("items") {
        for x in items {
            let qty = match x.get("qty") {
                Some(Value::Number(q)) => jv::num_str(cc_m3d::js::round(q.as_f64().unwrap_or(0.0) * 10000.0) / 10000.0),
                _ => String::new(),
            };
            let sheets: Vec<String> =
                jv::arr(x.get("sheets")).map(|l| l.iter().map(|sh| label(&jv::to_string(Some(sh)))).collect()).unwrap_or_default();
            lines.push(vec![
                jv::to_string(x.get("name")),
                jv::to_string(x.get("csi")),
                qty,
                jv::to_string(x.get("unit")),
                sheets.join("; "),
            ]);
        }
    }
    lines.push(Vec::new());
    let sheets: Vec<String> =
        jv::arr(pkg.get("sheets")).map(|l| l.iter().map(|sh| label(&jv::to_string(Some(sh)))).collect()).unwrap_or_default();
    lines.push(vec![t("pkg.csv.sheets"), sheets.join("; ")]);
    let text: Vec<String> = lines.iter().map(|l| l.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(",")).collect();
    format!("{}\r\n", text.join("\r\n"))
}

/// `cleanAwards(list, bids)`: one per package, the bid must exist and belong to the package.
pub fn clean_awards(list: &Value, bids: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    if let Some(Value::Array(l)) = Some(list) {
        for a in l {
            let Some(o) = a.as_object() else { continue };
            let (Some(pkg), Some(bid)) = (o.get("pkg").and_then(Value::as_str), o.get("bid").and_then(Value::as_str)) else { continue };
            if seen.iter().any(|x| x == pkg) {
                continue;
            }
            let b = bids.iter().find(|x| jv::str(x.get("id")) == Some(bid));
            if !b.is_some_and(|b| jv::str(b.get("pkg")) == Some(pkg)) {
                continue;
            }
            seen.push(pkg.to_string());
            out.push(serde_json::json!({ "pkg": pkg, "bid": bid }));
        }
    }
    out
}

fn items_of(s: &Value) -> Vec<Value> {
    jv::arr(s.get("items")).map(|l| l.to_vec()).unwrap_or_default()
}
fn bids_mut(s: &mut Value) -> Option<&mut Vec<Value>> {
    match s {
        Value::Object(o) => {
            let e = o.entry("bids").or_insert_with(|| Value::Array(Vec::new()));
            if !e.is_array() {
                *e = Value::Array(Vec::new());
            }
            match e {
                Value::Array(a) => Some(a),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `addBid(model, fields)`: one undo step → the new bid's id.
pub fn add_bid(model: &mut Takeoff, fields: &Value) -> Res<Option<String>> {
    let id = model.change(&t("undo.bid.add"), |st| -> Res<Ch<String>> {
        if jv::arr(st.get("bids")).map_or(0, Vec::len) >= BID_LIMITS_BIDS {
            return Err(t("err.bids.many"));
        }
        let items = items_of(st);
        let mut f = fields.as_object().cloned().unwrap_or_default();
        f.insert("id".into(), s("x"));
        let Some(b) = clean_bid(&Value::Object(f), &items) else {
            return Ok(Ch::Cancel);
        };
        let id = model::next_id(st, "v");
        let mut bm = b.as_object().cloned().unwrap_or_default();
        bm.insert("id".into(), s(id.clone()));
        if let Some(list) = bids_mut(st) {
            list.push(Value::Object(bm));
        }
        Ok(Ch::Commit(id))
    })?;
    Ok(id)
}

/// `updateBid(model, id, patch)`: one undo step; the package cannot change.
pub fn update_bid(model: &mut Takeoff, id: &str, patch: &Value, label: Option<&str>) -> Res<bool> {
    let label = label.map_or_else(|| t("undo.bid.edit"), str::to_string);
    let r = model.change(&label, |st| -> Res<Ch<()>> {
        let items = items_of(st);
        let bids = jv::arr(st.get("bids")).map(|l| l.to_vec()).unwrap_or_default();
        let Some(i) = bids.iter().position(|b| jv::str(b.get("id")) == Some(id)) else {
            return Ok(Ch::Cancel);
        };
        let old = bids.get(i).cloned().unwrap_or(Value::Null);
        let old_obj = old.as_object().cloned().unwrap_or_default();
        let patch_obj = patch.as_object().cloned().unwrap_or_default();
        let mut merged = jv::spread(&old_obj, &patch_obj);
        merged.insert("id".into(), s(id));
        if let Some(pkg) = old_obj.get("pkg") {
            merged.insert("pkg".into(), pkg.clone());
        }
        let Some(b) = clean_bid(&Value::Object(merged), &items) else {
            return Ok(Ch::Cancel);
        };
        if jv::stringify(&b) == jv::stringify(&old) {
            return Ok(Ch::Cancel);
        }
        if let Some(Value::Object(mo)) = bids_mut(st).and_then(|l| l.get_mut(i)) {
            jv::assign(mo, &b.as_object().cloned().unwrap_or_default());
        }
        Ok(Ch::Commit(()))
    })?;
    Ok(r.is_some())
}

/// `removeBid(model, id)`: one undo step; any award on it goes too.
pub fn remove_bid(model: &mut Takeoff, id: &str) -> Res<bool> {
    let r = model.change(&t("undo.bid.remove"), |st| -> Res<Ch<()>> {
        let n0 = jv::arr(st.get("bids")).map_or(0, Vec::len);
        if let Some(list) = bids_mut(st) {
            list.retain(|b| jv::str(b.get("id")) != Some(id));
        }
        let n1 = jv::arr(st.get("bids")).map_or(0, Vec::len);
        if n1 == n0 {
            return Ok(Ch::Cancel);
        }
        if let Some(o) = st.as_object_mut() {
            let empty = if let Some(Value::Array(a)) = o.get("awards") {
                let kept: Vec<Value> = a.iter().filter(|x| jv::str(x.get("bid")) != Some(id)).cloned().collect();
                let empty = kept.is_empty();
                o.insert("awards".into(), Value::Array(kept));
                empty
            } else {
                false
            };
            if empty {
                o.remove("awards");
            }
        }
        Ok(Ch::Commit(()))
    })?;
    Ok(r.is_some())
}

/// `setAward(model, pkg, bidId | null)`: choose the bid for a package (or none), one undo step.
pub fn set_award(model: &mut Takeoff, pkg: &str, bid_id: Option<&str>, label: Option<&str>) -> Res<bool> {
    let label = label.map_or_else(|| t(if bid_id.is_some() { "undo.award.set" } else { "undo.award.clear" }), str::to_string);
    let r = model.change(&label, |st| -> Res<Ch<()>> {
        let cur: Vec<Value> = jv::arr(st.get("awards")).map(|l| l.to_vec()).unwrap_or_default();
        let want = bid_id.filter(|x| !x.is_empty());
        let next: Vec<Value> = match want {
            None => cur.iter().filter(|a| jv::str(a.get("pkg")) != Some(pkg)).cloned().collect(),
            Some(bid) => {
                if cur.iter().any(|a| jv::str(a.get("pkg")) == Some(pkg)) {
                    cur.iter()
                        .map(|a| if jv::str(a.get("pkg")) == Some(pkg) { serde_json::json!({ "pkg": pkg, "bid": bid }) } else { a.clone() })
                        .collect()
                } else {
                    let mut v = cur.clone();
                    v.push(serde_json::json!({ "pkg": pkg, "bid": bid }));
                    v
                }
            }
        };
        let bids = jv::arr(st.get("bids")).map(|l| l.to_vec()).unwrap_or_default();
        if want.is_some() && clean_awards(&Value::Array(next.clone()), &bids).len() != next.len() {
            return Ok(Ch::Cancel);
        }
        if jv::stringify(&Value::Array(next.clone())) == jv::stringify(&Value::Array(cur)) {
            return Ok(Ch::Cancel);
        }
        if let Some(o) = st.as_object_mut() {
            if next.is_empty() {
                o.remove("awards");
            } else {
                o.insert("awards".into(), Value::Array(next));
            }
        }
        Ok(Ch::Commit(()))
    })?;
    Ok(r.is_some())
}

/// `applyAwards(state, est)`: the base bid with the chosen bids in it (the awarded packages' own pricing drops out —
/// except the items the bid leaves out, which stay at our own cost — and one subcontract row per award carries the
/// bid's amount). Without awards, est itself.
pub fn apply_awards(state: &Value, est: &Value) -> Value {
    let bids = jv::arr(state.get("bids")).map(|l| l.to_vec()).unwrap_or_default();
    let awards = clean_awards(state.get("awards").unwrap_or(&Value::Null), &bids);
    if awards.is_empty() {
        return est.clone();
    }
    let mut by_pkg: Vec<(String, Value)> = Vec::new();
    for a in &awards {
        let pkg = jv::str(a.get("pkg")).unwrap_or("").to_string();
        let bid = jv::str(a.get("bid")).unwrap_or("");
        if let Some(b) = bids.iter().find(|b| jv::str(b.get("id")) == Some(bid)) {
            by_pkg.push((pkg, b.clone()));
        }
    }
    let items = jv::arr(state.get("items")).map(|l| l.to_vec()).unwrap_or_default();
    let mut gone: Vec<String> = Vec::new();
    for it in &items {
        let id = jv::to_string(it.get("id"));
        let pkg = pkg_of(Some(it));
        if let Some((_, b)) = by_pkg.iter().find(|(k, _)| *k == pkg) {
            let excl: Vec<String> =
                jv::arr(b.get("excl")).map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            if !excl.contains(&id) {
                gone.push(id);
            }
        }
    }
    let rows_in = jv::arr(est.get("rows")).map(|l| l.to_vec()).unwrap_or_default();
    let mut rows: Vec<Value> = Vec::new();
    for r in &rows_in {
        let is_err = r.get("error").is_some_and(|e| jv::truthy(Some(e)));
        let iid = jv::str(r.get("itemId")).unwrap_or("").to_string();
        if is_err || !gone.contains(&iid) {
            rows.push(r.clone());
            continue;
        }
        let pkg = pkg_of(items.iter().find(|x| jv::str(x.get("id")) == Some(iid.as_str())));
        let bidder =
            by_pkg.iter().find(|(k, _)| *k == pkg).map(|(_, b)| jv::str(b.get("bidder")).unwrap_or("").to_string()).unwrap_or_default();
        let mut m = r.as_object().cloned().unwrap_or_default();
        m.remove("work");
        m.insert("matExt".into(), n(0.0));
        m.insert("labExt".into(), n(0.0));
        m.insert("total".into(), n(0.0));
        m.insert("awarded".into(), s(bidder));
        m.insert("ownTotal".into(), r.get("total").cloned().unwrap_or(Value::Null));
        rows.push(Value::Object(m));
    }
    by_pkg.sort_by(|a, b| {
        let ka = if a.0.is_empty() { "99".to_string() } else { a.0.clone() };
        let kb = if b.0.is_empty() { "99".to_string() } else { b.0.clone() };
        ka.cmp(&kb)
    });
    let mut sub = 0.0f64;
    for (pkg, b) in &by_pkg {
        let amount = jv::num(b.get("amount")).unwrap_or(0.0);
        sub += amount;
        let mut m = Map::new();
        m.insert("kind".into(), s("subcontract"));
        m.insert("itemId".into(), Value::Null);
        m.insert("pkg".into(), s(pkg.as_str()));
        m.insert("bidId".into(), b.get("id").cloned().unwrap_or(Value::Null));
        m.insert("bidder".into(), b.get("bidder").cloned().unwrap_or(Value::Null));
        m.insert("name".into(), b.get("bidder").cloned().unwrap_or(Value::Null));
        m.insert("unit".into(), s("LS"));
        m.insert("qty".into(), n(1.0));
        m.insert("qtyW".into(), n(1.0));
        m.insert("waste".into(), n(0.0));
        m.insert("mat".into(), n(0.0));
        m.insert("lab".into(), n(0.0));
        m.insert("matExt".into(), n(0.0));
        m.insert("labExt".into(), n(0.0));
        m.insert("subExt".into(), n(amount));
        m.insert("total".into(), n(amount));
        m.insert("type".into(), s("sub"));
        m.insert("marks".into(), n(0.0));
        rows.push(Value::Object(m));
    }
    let (mut mat, mut lab, mut errors, mut hours, mut worker_hours) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for r in &rows {
        if r.get("error").is_some_and(|e| jv::truthy(Some(e))) {
            errors += 1.0;
            continue;
        }
        mat += jv::num(r.get("matExt")).unwrap_or(0.0);
        lab += jv::num(r.get("labExt")).unwrap_or(0.0);
        if let Some(w) = r.get("work").and_then(Value::as_object) {
            hours += jv::num(w.get("hours")).unwrap_or(0.0);
            worker_hours += jv::num(w.get("workerHours")).unwrap_or(0.0);
        }
    }
    let unscaled = jv::num(est.get("unscaled")).unwrap_or(0.0);
    let mut out = est.as_object().cloned().unwrap_or_default();
    out.insert("rows".into(), Value::Array(rows));
    out.insert("matTotal".into(), n(mat));
    out.insert("labTotal".into(), n(lab));
    out.insert("total".into(), n(mat + lab + sub));
    out.insert("errors".into(), n(errors));
    out.insert("incomplete".into(), Value::Bool(errors > 0.0 || unscaled > 0.0));
    out.insert("hours".into(), n(hours));
    out.insert("workerHours".into(), n(worker_hours));
    out.insert("days".into(), n(hours / 8.0));
    out.insert("subTotal".into(), n(sub));
    Value::Object(out)
}

// ---- the packages sent to the site, and the prices that came back (0.7 LC.13 B4 + B6) ----

/// Roughly `!Number.isNaN(Date.parse(v))` for the ISO dates the site writes.
fn iso_date_ok(v: &str) -> bool {
    let b = v.as_bytes();
    if b.len() < 10 || b.len() > 40 {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b.get(r).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    if !(digits(0..4) && b.get(4) == Some(&b'-') && digits(5..7) && b.get(7) == Some(&b'-') && digits(8..10)) {
        return false;
    }
    if b.len() == 10 {
        return true;
    }
    if !matches!(b.get(10), Some(b'T') | Some(b' ')) {
        return false;
    }
    if !(digits(11..13) && b.get(13) == Some(&b':') && digits(14..16)) {
        return false;
    }
    let mut i = 16usize;
    if b.get(i) == Some(&b':') {
        if !digits(i + 1..i + 3) {
            return false;
        }
        i += 3;
    }
    if b.get(i) == Some(&b'.') {
        let mut j = i + 1;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        if j == i + 1 {
            return false;
        }
        i = j;
    }
    match b.get(i) {
        None => true,
        Some(b'Z') => i + 1 == b.len(),
        Some(b'+') | Some(b'-') => {
            let zone_ok = (digits(i + 1..i + 3) && b.get(i + 3) == Some(&b':') && digits(i + 4..i + 6) && i + 6 == b.len())
                || (digits(i + 1..i + 3) && digits(i + 3..i + 5) && i + 5 == b.len());
            zone_ok
        }
        _ => false,
    }
}
fn iso_clean(v: Option<&Value>) -> String {
    match v.and_then(Value::as_str) {
        Some(x) if x.len() <= 40 && iso_date_ok(x) => x.to_string(),
        _ => String::new(),
    }
}

/// `cleanRequests(list)`: the packages sent to the site, clean (an untrusted file).
pub fn clean_requests(list: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    if let Some(Value::Array(l)) = Some(list) {
        for r in l.iter().take(BID_LIMITS_REQUESTS) {
            let Some(o) = r.as_object() else { continue };
            let (Some(uuid), Some(pkg)) = (o.get("uuid").and_then(Value::as_str), o.get("pkg").and_then(Value::as_str)) else { continue };
            if !uuid_ok(uuid) || seen.iter().any(|x| x == uuid) || !pkg_ok(pkg) {
                continue;
            }
            seen.push(uuid.to_string());
            let nn = jv::int(o.get("n")).filter(|x| *x >= 0.0 && *x < 1e4).unwrap_or(0.0);
            let mut m = Map::new();
            m.insert("uuid".into(), s(uuid));
            m.insert("pkg".into(), s(pkg));
            m.insert("title".into(), s(clean_str(o.get("title"), 160)));
            m.insert("at".into(), s(iso_clean(o.get("at"))));
            m.insert("due".into(), s(iso_clean(o.get("due"))));
            m.insert("opens".into(), s(iso_clean(o.get("opens"))));
            m.insert("n".into(), crate::jv::n(nn));
            out.push(Value::Object(m));
        }
    }
    out
}

fn bidreqs_mut(st: &mut Value) -> Option<&mut Vec<Value>> {
    match st {
        Value::Object(o) => {
            let e = o.entry("bidreqs").or_insert_with(|| Value::Array(Vec::new()));
            if !e.is_array() {
                *e = Value::Array(Vec::new());
            }
            match e {
                Value::Array(a) => Some(a),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `addRequest(model, req)`: record a package sent to the site (one undo step); invitations added later bump `n`.
pub fn add_request(model: &mut Takeoff, req: &Value) -> Res<bool> {
    let r = model.change(&t("undo.bidreq"), |st| -> Res<Ch<()>> {
        let c = clean_requests(&Value::Array(vec![req.clone()])).into_iter().next();
        let Some(c) = c else { return Ok(Ch::Cancel) };
        let uuid = jv::str(c.get("uuid")).unwrap_or("").to_string();
        let existing = jv::arr(st.get("bidreqs")).and_then(|l| l.iter().position(|x| jv::str(x.get("uuid")) == Some(uuid.as_str())));
        match existing {
            Some(i) => {
                let old = jv::arr(st.get("bidreqs")).and_then(|l| l.get(i)).cloned().unwrap_or(Value::Null);
                let mut merged = old.as_object().cloned().unwrap_or_default();
                for (k, v) in c.as_object().cloned().unwrap_or_default() {
                    merged.insert(k, v);
                }
                let n_old = jv::num(old.get("n")).unwrap_or(0.0);
                let n_new = jv::num(c.get("n")).unwrap_or(0.0);
                merged.insert("n".into(), n(n_old.max(n_new)));
                if let Some(Value::Object(mo)) = bidreqs_mut(st).and_then(|l| l.get_mut(i)) {
                    jv::assign(mo, &merged);
                }
            }
            None => {
                if jv::arr(st.get("bidreqs")).map_or(0, Vec::len) >= BID_LIMITS_REQUESTS {
                    return Err(t("err.bids.many"));
                }
                if let Some(l) = bidreqs_mut(st) {
                    l.push(c);
                }
            }
        }
        Ok(Ch::Commit(()))
    })?;
    Ok(r.is_some())
}

fn to_int32(v: Option<&Value>) -> f64 {
    let x = jv::to_number(v);
    if !x.is_finite() {
        return 0.0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let w = (x.trunc() as i64) as u32 as i32;
    f64::from(w)
}

/// `mergeReview(model, review)`: pull the prices that came back for one package into the takeoff's bids. A response is
/// matched by its uuid: new → added; known and its revision grew → amount, left-out lines and note replaced; known and
/// unchanged → left alone (the estimator's own edits stay until the bidder sends a new price). Declined answers are
/// counted, not added. One undo step, none when nothing changed. →
/// { added, updated, declined, late, sealed, waiting }.
pub fn merge_review(model: &mut Takeoff, review: &Value) -> Res<Value> {
    let mut added = 0usize;
    let mut updated = 0usize;
    let mut declined = 0usize;
    let mut late = 0usize;
    let sealed = review.get("sealed").is_some_and(|x| jv::truthy(Some(x)));
    let mut waiting = 0usize;
    let pkg_key = review.get("package").and_then(|p| p.get("pkg")).and_then(Value::as_str).map(str::to_string);
    let puuid = review.get("package").and_then(|p| p.get("uuid")).and_then(Value::as_str).map(str::to_string);
    let done = |added: usize, updated: usize, declined: usize, late: usize, sealed: bool, waiting: usize, pkg: &Option<String>| -> Value {
        let mut m = Map::new();
        m.insert("added".into(), n(added as f64));
        m.insert("updated".into(), n(updated as f64));
        m.insert("declined".into(), n(declined as f64));
        m.insert("late".into(), n(late as f64));
        m.insert("sealed".into(), Value::Bool(sealed));
        m.insert("waiting".into(), n(waiting as f64));
        let _ = pkg;
        Value::Object(m)
    };
    let (Some(pkg_key), Some(puuid)) = (pkg_key, puuid) else {
        return Ok(done(added, updated, declined, late, sealed, waiting, &None));
    };
    if !uuid_ok(&puuid) {
        return Ok(done(added, updated, declined, late, sealed, waiting, &None));
    }
    if let Some(Value::Array(inv)) = review.get("invitations") {
        for i in inv {
            if !i.get("answered").is_some_and(|x| jv::truthy(Some(x))) {
                waiting = waiting.saturating_add(1);
            }
        }
    }
    if sealed {
        return Ok(done(added, updated, declined, late, sealed, waiting, &None));
    }
    let list: Vec<Value> = jv::arr(review.get("bids")).map(|l| l.iter().take(BID_LIMITS_BIDS).cloned().collect()).unwrap_or_default();
    for b in &list {
        if b.get("declined").is_some_and(|x| jv::truthy(Some(x))) {
            declined = declined.saturating_add(1);
        }
    }
    let label = t("undo.bid.sync");
    let list2 = list.clone();
    let puuid2 = puuid.clone();
    let pkg2 = pkg_key.clone();
    model.change(&label, |st| -> Res<Ch<()>> {
        let items = items_of(st);
        if jv::arr(st.get("bids")).is_none() {
            if let Some(o) = st.as_object_mut() {
                o.insert("bids".into(), Value::Array(Vec::new()));
            }
        }
        for b in &list2 {
            if b.get("declined").is_some_and(|x| jv::truthy(Some(x))) {
                continue;
            }
            let Some(response) = b.get("response").and_then(Value::as_str) else { continue };
            if !uuid_ok(response) {
                continue;
            }
            let v = to_int32(b.get("revision")).max(1.0);
            let late_b = b.get("late") == Some(&Value::Bool(true));
            let mut src = Map::new();
            src.insert("p".into(), s(puuid2.as_str()));
            src.insert("r".into(), s(response));
            src.insert("v".into(), n(v));
            src.insert("late".into(), Value::Bool(late_b));
            let mut fields = Map::new();
            fields.insert("pkg".into(), s(pkg2.as_str()));
            fields.insert("bidder".into(), b.get("bidder").cloned().unwrap_or(Value::Null));
            fields.insert("amount".into(), b.get("amount_cents").cloned().unwrap_or(Value::Null));
            fields.insert("excl".into(), b.get("excl").cloned().unwrap_or(Value::Null));
            fields.insert("note".into(), b.get("note").cloned().unwrap_or(Value::Null));
            fields.insert("src".into(), Value::Object(src.clone()));
            let bids = jv::arr(st.get("bids")).map(|l| l.to_vec()).unwrap_or_default();
            let found = bids.iter().position(|x| x.get("src").and_then(|s| s.get("r")).and_then(Value::as_str) == Some(response));
            match found {
                Some(i) => {
                    let old = bids.get(i).cloned().unwrap_or(Value::Null);
                    let old_v = jv::num(old.get("src").and_then(|s| s.get("v"))).unwrap_or(1.0);
                    if v <= old_v {
                        continue;
                    }
                    let mut f = fields.clone();
                    f.insert("id".into(), old.get("id").cloned().unwrap_or(Value::Null));
                    let Some(c) = clean_bid(&Value::Object(f), &items) else { continue };
                    if let Some(Value::Object(mo)) = bids_mut(st).and_then(|l| l.get_mut(i)) {
                        jv::assign(mo, &c.as_object().cloned().unwrap_or_default());
                    }
                    updated = updated.saturating_add(1);
                    if late_b {
                        late = late.saturating_add(1);
                    }
                }
                None => {
                    if jv::arr(st.get("bids")).map_or(0, Vec::len) >= BID_LIMITS_BIDS {
                        break;
                    }
                    let mut f = fields.clone();
                    f.insert("id".into(), s("x"));
                    let Some(c) = clean_bid(&Value::Object(f), &items) else { continue };
                    let id = model::next_id(st, "v");
                    let mut cm = c.as_object().cloned().unwrap_or_default();
                    cm.insert("id".into(), s(id));
                    if let Some(l) = bids_mut(st) {
                        l.push(Value::Object(cm));
                    }
                    added = added.saturating_add(1);
                    if late_b {
                        late = late.saturating_add(1);
                    }
                }
            }
        }
        if added == 0 && updated == 0 {
            return Ok(Ch::Cancel);
        }
        Ok(Ch::Commit(()))
    })?;
    Ok(done(added, updated, declined, late, sealed, waiting, &None))
}

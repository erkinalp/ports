//! asm-config-read.js — a placed part's configuration, as the assembly file keeps it (0.14 MW.245; DOM-free, light).
//! `asm.parts[pid].cfg = { name, family, saved: { vars, feat?, active } }`: the entry's part is WITH the configuration
//! applied, `saved` is what the configuration changed from the part as saved. Ported: `readEntryCfg`, `labelOf`,
//! `restoreSaved`, `baseOf`, `hasName` and `missingConfigs`.

use crate::configs;
use crate::js;
use crate::jv;
use serde_json::Value;

const MAX_KEYS: usize = 2000;
const MAX_EXPR: usize = 2000;

fn var_key_ok(k: &str) -> bool {
    let b = k.as_bytes();
    if b.is_empty() || b.len() > 64 {
        return false;
    }
    if !(b[0].is_ascii_alphabetic() || b[0] == b'_') {
        return false;
    }
    b[1..].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

fn feat_key_ok(k: &str) -> bool {
    let b = k.as_bytes();
    b.len() >= 2 && b.len() <= 17 && b[0] == b'f' && b[1..].iter().all(u8::is_ascii_digit)
}

fn family_ok(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// `readEntryCfg(raw)` → a clean copy, or null.
pub fn read_entry_cfg(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.and_then(Value::as_object)?;
    let name = raw.get("name").filter(|v| v.is_string())?;
    let family = raw.get("family").filter(|v| v.is_string())?.as_str()?;
    if !family_ok(family) {
        return None;
    }
    let saved = raw.get("saved").and_then(Value::as_object)?;
    let vars_in = saved.get("vars").and_then(Value::as_object)?;
    let mut vars = jv::obj(vec![]);
    for (k, v) in vars_in.iter().take(MAX_KEYS) {
        if !var_key_ok(k) || k == "__proto__" {
            continue;
        }
        if let Value::String(s) = v
            && js::len16(s) <= MAX_EXPR
        {
            jv::set(&mut vars, k, Value::String(s.clone()));
        }
    }
    let active = match saved.get("active") {
        Some(v) if v.is_string() => Value::String(configs::clean_name(Some(v))),
        _ => Value::Null,
    };
    let mut saved_out = jv::obj(vec![("vars", vars), ("active", active)]);
    if let Some(feat_in) = saved.get("feat").and_then(Value::as_object) {
        let mut feat = jv::obj(vec![]);
        for (k, v) in feat_in.iter().take(MAX_KEYS) {
            if feat_key_ok(k) && v.is_boolean() {
                jv::set(&mut feat, k, v.clone());
            }
        }
        jv::set(&mut saved_out, "feat", feat);
    }
    Some(jv::obj(vec![
        ("name", Value::String(configs::clean_name(Some(name)))),
        ("family", Value::String(family.to_string())),
        ("saved", saved_out),
    ]))
}

/// `labelOf(entry)` → "Bracket (M8)", or the entry's name.
pub fn label_of(entry: &Value) -> Value {
    if let Some(name) = entry.get("cfg").and_then(|c| c.get("name")).filter(|n| jv::truthy(Some(n))) {
        return Value::String(format!("{} ({})", js::string_of(entry.get("name")), js::string_of(Some(name))));
    }
    entry.get("name").cloned().unwrap_or(Value::Null)
}

/// `restoreSaved(part, saved)` → the part as it was saved (a new object).
pub fn restore_saved(part: &Value, saved: &Value) -> Value {
    let mut p = part.clone();
    if let Some(vars_in) = saved.get("vars").and_then(Value::as_object)
        && let Some(arr) = p.get_mut("params").and_then(|x| x.get_mut("vars")).and_then(Value::as_array_mut)
    {
        for (n, expr) in vars_in {
            if let Some(v) = arr.iter_mut().find(|x| x.get("name").and_then(Value::as_str) == Some(n.as_str()))
                && let Some(o) = v.as_object_mut()
            {
                o.insert("expr".to_string(), expr.clone());
            }
        }
    }
    if let Some(feat) = saved.get("feat").and_then(Value::as_object)
        && let Some(feats) = p.get_mut("features").and_then(Value::as_array_mut)
    {
        for f in feats.iter_mut() {
            let Some(id) = f.get("id").and_then(Value::as_str).map(str::to_string) else { continue };
            if let Some(x) = feat.get(&id) {
                if jv::truthy(Some(x)) {
                    if let Some(o) = f.as_object_mut() {
                        o.insert("suppressed".to_string(), Value::Bool(true));
                    }
                } else if let Some(o) = f.as_object_mut() {
                    o.remove("suppressed");
                }
            }
        }
    }
    if p.get("configs").is_some_and(|c| jv::truthy(Some(c))) {
        let rows: Vec<Value> = jv::arr(p.get("configs").and_then(|c| c.get("rows"))).to_vec();
        let saved_active = saved.get("active").cloned();
        let found = rows.iter().any(|r| jv::strict_eq(r.get("name"), saved_active.as_ref()));
        let active = if found { saved_active.unwrap_or(Value::Null) } else { Value::Null };
        let next = jv::obj(vec![("rows", Value::Array(rows)), ("active", active)]);
        if let Some(o) = p.as_object_mut() {
            o.insert("configs".to_string(), next);
        }
    }
    if p.get("params").is_some_and(|x| jv::truthy(Some(x))) {
        crate::params_part::apply_part_params(&mut p, None);
    }
    p
}

/// `baseOf(entry)` → the saved part of an entry (a new object).
pub fn base_of(entry: &Value) -> Value {
    if let Some(cfg) = entry.get("cfg").filter(|c| jv::truthy(Some(c))) {
        return restore_saved(entry.get("part").unwrap_or(&Value::Null), cfg.get("saved").unwrap_or(&Value::Null));
    }
    entry.get("part").cloned().unwrap_or(Value::Null)
}

/// `hasName(entry)` → the entry's part still has its configuration.
pub fn has_name(entry: &Value) -> bool {
    let name = entry.get("cfg").and_then(|c| c.get("name"));
    if !jv::truthy(name) {
        return true;
    }
    entry
        .get("part")
        .and_then(|p| p.get("configs"))
        .map(|c| jv::arr(c.get("rows")).iter().any(|r| jv::strict_eq(r.get("name"), name)))
        .unwrap_or(false)
}

/// `missingConfigs(asm)` → `[{ pid, name }]` entries whose configuration the part no longer has.
pub fn missing_configs(asm: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    if let Some(parts) = asm.get("parts").and_then(Value::as_object) {
        for (pid, e) in parts {
            if !has_name(e) {
                let name = e.get("cfg").and_then(|c| c.get("name")).cloned().unwrap_or(Value::Null);
                out.push(jv::obj(vec![("pid", pid.as_str().into()), ("name", name)]));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    fn base_part() -> Value {
        json!({
            "format": "partcraft-part",
            "name": "Bracket",
            "features": [
                {"id": "f1", "name": "Extrude1", "type": "extrude", "depth": 10, "suppressed": true},
                {"id": "f2", "name": "Fillet1", "type": "fillet", "radius": 1},
                {"id": "f3", "name": "Chamfer1", "type": "chamfer", "size": 1}
            ],
            "params": {"vars": [{"name": "w", "expr": "5"}, {"name": "h", "expr": "3"}], "links": [{"target": "f1.depth", "expr": "w"}]},
            "configs": {"rows": [{"name": "Small", "values": {"w": 5}}, {"name": "Big", "values": {"w": 20}}], "active": "Small"}
        })
    }

    #[test]
    fn config_matches_the_js_under_node() {
        // the hashes of `node tests/asm_config_oracle.mjs <js-apps>/partcraft/app/asm-config-read.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let fam = "0123456789abcdef";
        let mixed = json!({"__proto__": "1", "ok": "2"});
        let long_a = "1".repeat(2000);
        let long_b = "2".repeat(2001);
        let recfg = |v: Option<Value>| read_entry_cfg(v.as_ref()).unwrap_or(Value::Null);
        let read_entry_cases = Value::Array(vec![
            recfg(None),
            recfg(Some(json!([]))),
            recfg(Some(json!({}))),
            recfg(Some(json!({"name": "M8", "family": fam, "saved": {"vars": {"w": "10"}}}))),
            recfg(Some(json!({
                "name": "\u{0001} M8 \t",
                "family": fam,
                "saved": {
                    "vars": {"w": "10", "bad": 5, "1bad": "x", "__proto__": "1", "a-b": "2", "_ok": "1"},
                    "active": "  Big  ",
                    "feat": {"f1": true, "f2": false, "f3": "yes", "x1": true, "f1234567890123456": false, "f12345678901234567": true}
                }
            }))),
            recfg(Some(json!({"name": "", "family": fam, "saved": {"vars": {}, "active": null}}))),
            recfg(Some(json!({"name": "X", "family": "0123456789abcdeg", "saved": {"vars": {}}}))),
            recfg(Some(json!({"name": "X", "family": fam, "saved": {"vars": {}}}))),
            recfg(Some(json!({"name": "X", "family": fam, "saved": {"vars": {}, "active": "A", "feat": []}}))),
            recfg(Some(json!({"name": "X", "family": fam, "saved": {"vars": {"a": long_a, "b": long_b}}}))),
            recfg(Some(json!({"name": "X", "family": fam, "saved": {"vars": mixed}}))),
            recfg(Some(json!({"name": "X", "family": fam, "saved": {"vars": {"s": "5"}, "feat": {"f1": true}}, "extra": 1}))),
        ]);
        check("readEntryCfg", &read_entry_cases, "96fa2e9a0faaee89");
        let mut big = jv::obj(vec![]);
        for i in 0..2002 {
            jv::set(&mut big, &format!("v{i}"), Value::String(i.to_string()));
        }
        let big_cfg = recfg(Some(json!({"name": "Big", "family": fam, "saved": {"vars": big}})));
        check("readEntryCfgBig", &big_cfg, "32510997d9456998");
        let mut sliced = jv::obj(vec![("1bad", "x".into())]);
        for i in 0..2000 {
            jv::set(&mut sliced, &format!("a{i}"), Value::String(i.to_string()));
        }
        let sliced_cfg = recfg(Some(json!({"name": "Sliced", "family": fam, "saved": {"vars": sliced}})));
        check("readEntryCfgSliced", &sliced_cfg, "547fa2326421723f");

        let label_cases = Value::Array(vec![
            label_of(&json!({"name": "Bracket", "cfg": {"name": "M8"}})),
            label_of(&json!({"name": "Bracket", "cfg": {"name": ""}})),
            label_of(&json!({"name": "Bracket"})),
            label_of(&json!({"name": "Bracket", "cfg": {}})),
            label_of(&json!({"name": "Bracket", "cfg": {"name": "Big"}, "part": {}})),
        ]);
        check("labelOf", &label_cases, "6dff235d41db7e98");

        let restore_cases = Value::Array(vec![
            restore_saved(&base_part(), &json!({"vars": {"w": "20"}, "active": "Big"})),
            restore_saved(&base_part(), &json!({"vars": {"w": "20"}, "active": "Nope"})),
            restore_saved(&base_part(), &json!({"vars": {}, "active": null, "feat": {"f1": false, "f3": true}})),
            restore_saved(&base_part(), &json!({"vars": {}, "active": null, "feat": {"f1": true, "f2": true}})),
            restore_saved(&base_part(), &json!({"vars": {"w": "7", "h": "9", "nope": "1"}, "active": "Small"})),
            restore_saved(
                &json!({"format": "partcraft-part", "name": "Plain", "features": [{"id": "f1", "type": "extrude", "depth": 2}]}),
                &json!({"vars": {}, "active": null, "feat": {"f1": false}}),
            ),
            restore_saved(
                &json!({"format": "partcraft-part", "name": "NoCfg", "features": [], "configs": {"rows": [], "active": "x"}}),
                &json!({"vars": {}, "active": null}),
            ),
        ]);
        check("restoreSaved", &restore_cases, "c0696ae3036eee9a");

        let base_cases = Value::Array(vec![
            base_of(
                &json!({"name": "Bracket", "part": base_part(), "cfg": {"name": "Big", "family": fam, "saved": {"vars": {"w": "20"}, "active": "Big"}}}),
            ),
            base_of(&json!({"name": "Bracket", "part": base_part()})),
            base_of(&json!({"name": "Bracket", "part": base_part(), "cfg": null})),
        ]);
        check("baseOf", &base_cases, "f80ea5a55ddf71b8");

        let cfg_entry = |name: &str| {
            json!({
                "name": "Bracket",
                "part": {"configs": {"rows": [{"name": "M8", "values": {}}, {"name": "M10", "values": {}}], "active": "M8"}},
                "cfg": {"name": name, "family": fam, "saved": {"vars": {}, "active": null}}
            })
        };
        let has_name_cases = Value::Array(vec![
            has_name(&cfg_entry("M8")).into(),
            has_name(&cfg_entry("M10")).into(),
            has_name(&cfg_entry("M12")).into(),
            has_name(&cfg_entry("")).into(),
            has_name(&json!({"name": "x", "part": {}})).into(),
            has_name(&json!({"name": "x", "part": {"configs": {"rows": []}}, "cfg": {"name": ""}})).into(),
            has_name(&json!({"name": "x", "part": {"configs": {"rows": [{"name": "A"}]}}, "cfg": {"name": "a"}})).into(),
        ]);
        check("hasName", &has_name_cases, "52cfd5ac3ac1c75b");

        let missing = missing_configs(&json!({
            "parts": {
                "p1": cfg_entry("M8"),
                "p2": cfg_entry("M12"),
                "p3": {"name": "Plain", "part": {}},
                "p4": cfg_entry("M8"),
                "p5": {"name": "Empty", "part": {"configs": {"rows": []}}, "cfg": {"name": "Gone"}}
            }
        }));
        check("missingConfigs", &Value::Array(missing), "fa4c6a82a9b56fc9");
        assert!(bad.is_empty(), "{bad:?}");
    }
}

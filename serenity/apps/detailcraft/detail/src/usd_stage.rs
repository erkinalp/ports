//! stage.js — composes layers into one scene ("stage"), following the composition rules the published USD
//! documentation describes: sublayers (stronger first), and per prim, in strength order, local opinions › inherits ›
//! variants › references › payloads › specializes (LIVRPS). Values: the strongest opinion; time samples before a
//! default in the same spec; dictionaries merged key by key; list ops (apiSchemas, targets, connections) applied
//! weakest → strongest. Relationship targets and connections authored inside a reference are mapped onto the stage's
//! names. Every prim is composed on its own (instances are flattened). A reference that leads back to itself, or a
//! missing file, is left out with a note. DOM-free.
//!
//! `parse_layer(bytes, opts)` → `{layer, package}`; `resolve_name(asset, anchor)`; `open_stage(root_name, read, opts)`
//! → Stage `{meta, root, notes, layers}`; `stage_from_layer(layer, opts, name)`.
//! Ported from `modelcraft-v0.16.0/app/usd/stage.js`.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::usd_codec::{Limits, UsdError, limits_of, msg};
use crate::usd_sdf::{apply_list_op, layer_get, layer_meta, path as P};
use crate::usda_read::read_usda;
use crate::usdc_read::{is_usdc, read_usdc};
use crate::usdz::{Usdz, is_zip, read_usdz};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

/// Read one file's bytes as a layer (text, binary, or the root layer of a package). → `{ layer, package }`.
pub fn parse_layer(bytes: &[u8], opts: Option<&Value>) -> Result<(Value, Option<Usdz>), UsdError> {
    if is_zip(bytes) {
        let pkg = read_usdz(bytes, opts)?;
        let inner =
            pkg.file(&pkg.root).ok_or_else(|| UsdError { code: "missing".into(), message: msg("ccusd.missing.layer", &json!({})) })?;
        let layer = if is_usdc(inner) { read_usdc(inner, opts)? } else { read_usda(inner, opts)? };
        return Ok((layer, Some(pkg)));
    }
    let layer = if is_usdc(bytes) { read_usdc(bytes, opts)? } else { read_usda(bytes, opts)? };
    Ok((layer, None))
}

/// POSIX-style join of an asset path to the name of the layer that wrote it.
pub fn resolve_name(asset: &str, anchor: &str) -> String {
    if asset.is_empty() {
        return anchor.to_string();
    }
    if is_scheme(asset) || asset.starts_with('/') {
        return asset.to_string();
    }
    let dir = match anchor.rfind('/') {
        Some(i) => &anchor[..i + 1],
        None => "",
    };
    let joined = format!("{dir}{asset}");
    let mut out: Vec<&str> = Vec::new();
    for s in joined.split('/') {
        if s == "." || s.is_empty() {
            continue;
        }
        if s == ".." {
            out.pop();
        } else {
            out.push(s);
        }
    }
    format!("{}{}", if joined.starts_with('/') { "/" } else { "" }, out.join("/"))
}

fn is_scheme(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    let mut seen_colon = false;
    for c in chars {
        if c == ':' {
            seen_colon = true;
            break;
        }
        if !(c.is_ascii_alphanumeric() || c == '+' || c == '.' || c == '-') {
            return false;
        }
    }
    seen_colon && s.len() > 1
}

const META_SKIP: [&str; 13] = [
    "specifier",
    "typeName",
    "primChildren",
    "properties",
    "variantSetNames",
    "variantSelection",
    "variantSetChildren",
    "references",
    "payload",
    "inheritPaths",
    "specializes",
    "primOrder",
    "propertyOrder",
];
const MERGE_DICT: [&str; 2] = ["customData", "assetInfo"];
const STRUCT_KEYS: [&str; 7] = ["typeName", "custom", "variability", "default", "timeSamples", "targetPaths", "connectionPaths"];

#[derive(Clone, Debug, PartialEq)]
struct Src {
    stack: usize,
    path: String,
    from: String,
    to: String,
}

#[derive(Clone, Debug)]
struct Stack {
    id: usize,
    name: String,
    layers: Vec<(String, Value)>,
}

struct Composer<'a> {
    limits: Limits,
    read: Box<dyn Fn(&str) -> Option<Vec<u8>> + 'a>,
    opts: Value,
    cache: HashMap<String, Option<Value>>,
    packages: HashMap<String, Usdz>,
    stacks: HashMap<String, usize>,
    stack_list: Vec<Stack>,
    notes: Vec<String>,
    noted: HashSet<String>,
    skipped_payloads: usize,
    count: usize,
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}

fn field_of<'a>(spec: &'a Value, name: &str) -> Option<&'a Value> {
    spec.get("fields")?.get(name)
}

fn field_v<'a>(spec: &'a Value, name: &str) -> Option<&'a Value> {
    field_of(spec, name)?.get("v")
}

fn as_str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

fn merge_dict(weak: &Map<String, Value>, strong: &Map<String, Value>) -> Map<String, Value> {
    let mut out = weak.clone();
    for (k, v) in strong {
        let merge = v.get("t").and_then(Value::as_str) == Some("dictionary")
            && out.get(k).and_then(|x| x.get("t")).and_then(Value::as_str) == Some("dictionary");
        if merge {
            let wd = out.get(k).and_then(|x| x.get("v")).and_then(Value::as_object).cloned().unwrap_or_default();
            let sd = v.get("v").and_then(Value::as_object).cloned().unwrap_or_default();
            let m = merge_dict(&wd, &sd);
            out.insert(k.clone(), json!({ "t": "dictionary", "v": m }));
        } else {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

impl<'a> Composer<'a> {
    fn new(read: Box<dyn Fn(&str) -> Option<Vec<u8>> + 'a>, opts: &Value) -> Self {
        Composer {
            limits: limits_of(Some(opts)),
            read,
            opts: opts.clone(),
            cache: HashMap::new(),
            packages: HashMap::new(),
            stacks: HashMap::new(),
            stack_list: Vec::new(),
            notes: Vec::new(),
            noted: HashSet::new(),
            skipped_payloads: 0,
            count: 0,
        }
    }

    fn note(&mut self, key: &str, fills: &Value) {
        let s = msg(key, fills);
        if self.noted.insert(s.clone()) {
            self.notes.push(s);
        }
    }

    fn layer(&mut self, name: &str) -> Result<Option<Value>, UsdError> {
        if let Some(x) = self.cache.get(name) {
            return Ok(x.clone());
        }
        if self.cache.len() as u64 >= self.limits.layers {
            return Err(UsdError {
                code: "too_big".into(),
                message: msg("ccusd.too_big", &json!({ "what": format!("{} layers", self.cache.len()) })),
            });
        }
        let bytes: Option<Vec<u8>> =
            if let Some((pkg, inner)) = split_pkg(name) { self.package_file(pkg, inner)? } else { (self.read)(name) };
        let Some(bytes) = bytes else {
            self.cache.insert(name.to_string(), None);
            let disp = match name.rsplit_once('[') {
                Some((_, r)) => r.trim_end_matches(']'),
                None => name,
            };
            self.note("ccusd.note.missing_layer", &json!({ "name": disp }));
            return Ok(None);
        };
        if is_zip(&bytes) {
            let pkg = read_usdz(&bytes, Some(&self.opts))?;
            let root = pkg.root.clone();
            self.packages.insert(name.to_string(), pkg);
            let inner_name = format!("{name}[{root}]");
            let layer = self.layer(&inner_name)?;
            self.cache.insert(name.to_string(), layer.clone());
            return Ok(layer);
        }
        let lim = Some(self.opts.clone());
        let res = if is_usdc(&bytes) { read_usdc(&bytes, lim.as_ref()) } else { read_usda(&bytes, lim.as_ref()) };
        match res {
            Ok(mut layer) => {
                if let Some(o) = layer.as_object_mut() {
                    o.insert("name".into(), json!(name));
                }
                self.cache.insert(name.to_string(), Some(layer.clone()));
                Ok(Some(layer))
            }
            Err(e) => {
                if self.cache.is_empty() || e.code == "too_big" {
                    return Err(e);
                }
                self.cache.insert(name.to_string(), None);
                let base = name.rsplit('/').next().unwrap_or(name).to_string();
                self.note("ccusd.note.unread_layer", &json!({ "name": base, "why": e.message }));
                Ok(None)
            }
        }
    }

    fn package_file(&mut self, pkg_name: &str, inner: &str) -> Result<Option<Vec<u8>>, UsdError> {
        if !self.packages.contains_key(pkg_name) {
            if self.layer(pkg_name)?.is_none() {
                return Ok(None);
            }
        }
        Ok(self.packages.get(pkg_name).and_then(|p| p.file(inner)).map(|b| b.to_vec()))
    }

    fn resolve(&mut self, asset: &str, anchor: &str) -> String {
        if let Some((pkg, inner)) = split_pkg(anchor) {
            let i = resolve_name(asset, inner);
            if self.packages.get(pkg).is_some_and(|p| p.file(&i).is_some()) {
                return format!("{pkg}[{i}]");
            }
            return resolve_name(asset, pkg);
        }
        resolve_name(asset, anchor)
    }

    fn stack(&mut self, name: &str) -> Result<usize, UsdError> {
        if let Some(id) = self.stacks.get(name) {
            return Ok(*id);
        }
        let mut layers: Vec<(String, Value)> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let depth = self.limits.depth;
        self.add_layers(name, &mut seen, &mut layers, 0, depth)?;
        let id = self.stack_list.len();
        self.stack_list.push(Stack { id, name: name.to_string(), layers });
        self.stacks.insert(name.to_string(), id);
        Ok(id)
    }

    fn add_layers(
        &mut self,
        name: &str,
        seen: &mut HashSet<String>,
        layers: &mut Vec<(String, Value)>,
        depth: u64,
        max_depth: u64,
    ) -> Result<(), UsdError> {
        if seen.contains(name) || depth > max_depth {
            return Ok(());
        }
        seen.insert(name.to_string());
        let Some(l) = self.layer(name)? else { return Ok(()) };
        let subs_val = layer_meta(&l, "subLayers", json!([]));
        let subs = as_str_list(Some(&subs_val));
        layers.push((name.to_string(), l));
        for sub in subs {
            let r = self.resolve(&sub, name);
            self.add_layers(&r, seen, layers, depth + 1, max_depth)?;
        }
        Ok(())
    }

    fn open(&mut self, root_name: &str) -> Result<Value, UsdError> {
        let stack_id = self.stack(root_name)?;
        let layers = self.stack_list.get(stack_id).map(|s| s.layers.clone()).unwrap_or_default();
        let Some(root_layer) = layers.first().cloned() else {
            return Err(UsdError { code: "missing".into(), message: msg("ccusd.missing", &json!({ "name": root_name })) });
        };
        let meta_of = |k: &str, d: Value| -> Value {
            for (_, l) in &layers {
                let x = layer_meta(l, k, Value::Null);
                if !x.is_null() {
                    return x;
                }
            }
            d
        };
        let meta = json!({
            "metersPerUnit": meta_of("metersPerUnit", json!(0.01)),
            "upAxis": meta_of("upAxis", json!("Y")),
            "defaultPrim": layer_meta(&root_layer.1, "defaultPrim", json!("")),
            "startTimeCode": meta_of("startTimeCode", Value::Null),
            "endTimeCode": meta_of("endTimeCode", Value::Null),
            "timeCodesPerSecond": meta_of("timeCodesPerSecond", json!(24)),
            "doc": layer_meta(&root_layer.1, "documentation", json!("")),
            "customLayerData": layer_meta(&root_layer.1, "customLayerData", Value::Null),
        });
        let mut names: Vec<String> = Vec::new();
        for (_, l) in &layers {
            for n in as_str_list(Some(&layer_get(l, "/", "primChildren", json!([])))) {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        let mut root = Map::new();
        root.insert("path".into(), json!("/"));
        root.insert("name".into(), json!(""));
        root.insert("children".into(), json!([]));
        root.insert("props".into(), json!({}));
        root.insert("meta".into(), json!({}));
        root.insert("defined".into(), json!(true));
        root.insert("active".into(), json!(true));
        let mut children: Vec<Value> = Vec::new();
        for n in names {
            let src = Src { stack: stack_id, path: format!("/{n}"), from: "/".into(), to: "/".into() };
            if let Some(c) = self.compose(&format!("/{n}"), &n, &[src], true)? {
                children.push(c);
            }
        }
        root.insert("children".into(), Value::Array(children));
        if self.skipped_payloads > 0 {
            self.note("ccusd.note.skipped_payloads", &json!({ "n": self.skipped_payloads }));
        }
        let layer_values: Vec<Value> = self.cache.values().filter_map(|x| x.clone()).collect();
        Ok(json!({ "meta": meta, "root": Value::Object(root), "notes": self.notes, "layers": layer_values }))
    }

    fn specs_of(&self, stack_id: usize, path: &str) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        if let Some(st) = self.stack_list.get(stack_id) {
            for (name, l) in &st.layers {
                if let Some(sp) = l.get("specs").and_then(|s| s.get(path)) {
                    out.push((name.clone(), sp.clone()));
                }
            }
        }
        out
    }

    fn list_of(&self, specs: &[(String, Value)], field: &str) -> Vec<Value> {
        let mut items: Vec<Value> = Vec::new();
        for (_, sp) in specs.iter().rev() {
            if let Some(f) = field_of(sp, field) {
                items = apply_list_op(f.get("v"), &items);
            }
        }
        items
    }

    fn expand(&mut self, sources: &[Src], stage_path: &str, sel: &mut HashMap<String, String>) -> Result<Vec<Src>, UsdError> {
        let mut out: Vec<Src> = Vec::new();
        for s in sources {
            let mut chain: HashSet<String> = HashSet::new();
            self.visit(s.clone(), &mut chain, 0, stage_path, sel, &mut out)?;
        }
        Ok(out)
    }

    fn visit(
        &mut self,
        src: Src,
        chain: &mut HashSet<String>,
        depth: u64,
        stage_path: &str,
        sel: &mut HashMap<String, String>,
        out: &mut Vec<Src>,
    ) -> Result<(), UsdError> {
        if depth > self.limits.depth {
            return Ok(());
        }
        let key = format!("{}|{}", src.stack, src.path);
        if chain.contains(&key) {
            self.note("ccusd.note.loop", &json!({ "name": self.stack_list.get(src.stack).map_or("", |s| s.name.as_str()) }));
            return Ok(());
        }
        let specs = self.specs_of(src.stack, &src.path);
        if specs.is_empty() {
            return Ok(());
        }
        out.push(src.clone());
        let mut next = chain.clone();
        next.insert(key);
        for (_, sp) in &specs {
            if let Some(vs) = field_v(sp, "variantSelection").and_then(Value::as_object) {
                for (k, v) in vs {
                    if !sel.contains_key(k) {
                        if let Some(s) = v.as_str() {
                            sel.insert(k.clone(), s.to_string());
                        }
                    }
                }
            }
        }
        let class_arc = |c: String, src: &Src| Src { stack: src.stack, path: c.clone(), from: c, to: stage_path.to_string() };
        for c in as_str_list(Some(&Value::Array(self.list_of(&specs, "inheritPaths")))) {
            let arc = class_arc(c, &src);
            self.visit(arc, &mut next, depth + 1, stage_path, sel, out)?;
        }
        let sets = self.list_of(&specs, "variantSetNames");
        let forced = self.opts.get("variants").and_then(|v| v.get(stage_path)).cloned();
        for set in as_str_list(Some(&Value::Array(sets))) {
            let choice =
                forced.as_ref().and_then(|f| f.get(&set)).and_then(Value::as_str).map(str::to_string).or_else(|| sel.get(&set).cloned());
            if let Some(choice) = choice {
                let p = format!("{}{{{}={}}}", src.path, set, choice);
                let arc = Src { stack: src.stack, path: p, from: src.from.clone(), to: src.to.clone() };
                self.visit(arc, &mut next, depth + 1, stage_path, sel, out)?;
            }
        }
        for r in self.list_of(&specs, "references") {
            self.arc(&r, &src, &specs, &mut next, depth, stage_path, sel, out)?;
        }
        for r in self.list_of(&specs, "payload") {
            if self.opts.get("loadPayloads").and_then(Value::as_bool) == Some(false) {
                self.skipped_payloads += 1;
                continue;
            }
            self.arc(&r, &src, &specs, &mut next, depth, stage_path, sel, out)?;
        }
        for c in as_str_list(Some(&Value::Array(self.list_of(&specs, "specializes")))) {
            let arc = class_arc(c, &src);
            self.visit(arc, &mut next, depth + 1, stage_path, sel, out)?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn arc(
        &mut self,
        r: &Value,
        src: &Src,
        specs: &[(String, Value)],
        next: &mut HashSet<String>,
        depth: u64,
        stage_path: &str,
        sel: &mut HashMap<String, String>,
        out: &mut Vec<Src>,
    ) -> Result<(), UsdError> {
        let authored = specs.iter().find(|(_, sp)| field_of(sp, "references").is_some() || field_of(sp, "payload").is_some());
        let anchor =
            authored.map(|(n, _)| n.clone()).unwrap_or_else(|| self.stack_list.get(src.stack).map_or(String::new(), |s| s.name.clone()));
        let mut stack = src.stack;
        let asset = r.get("asset").and_then(Value::as_str).unwrap_or("");
        if !asset.is_empty() {
            let name = self.resolve(asset, &anchor);
            stack = self.stack(&name)?;
            let has = self.stack_list.get(stack).is_some_and(|s| !s.layers.is_empty());
            if !has {
                return Ok(());
            }
        }
        let mut target = r.get("prim").and_then(Value::as_str).unwrap_or("").to_string();
        if target.is_empty() {
            let dp = self
                .stack_list
                .get(stack)
                .and_then(|s| s.layers.first())
                .map_or(Value::Null, |(_, l)| layer_meta(l, "defaultPrim", json!("")));
            let dp = dp.as_str().unwrap_or("").to_string();
            if dp.is_empty() {
                return Ok(());
            }
            target = if dp.starts_with('/') { dp } else { format!("/{dp}") };
        }
        let arc = Src { stack, path: target.clone(), from: target, to: stage_path.to_string() };
        self.visit(arc, next, depth + 1, stage_path, sel, out)
    }

    fn compose(&mut self, stage_path: &str, name: &str, sources: &[Src], parent_defined: bool) -> Result<Option<Value>, UsdError> {
        self.count += 1;
        if self.count as u64 > self.limits.specs {
            return Err(UsdError {
                code: "too_big".into(),
                message: msg("ccusd.too_big", &json!({ "what": format!("{} prims", self.count) })),
            });
        }
        let mut sel: HashMap<String, String> = HashMap::new();
        let srcs = self.expand(sources, stage_path, &mut sel)?;
        if srcs.is_empty() {
            return Ok(None);
        }
        // every spec of the prim, strongest first, with the source it came from
        let mut specs: Vec<(String, Value, Src)> = Vec::new();
        for s in &srcs {
            let layers = self.stack_list.get(s.stack).map(|x| x.layers.clone()).unwrap_or_default();
            for (lname, l) in layers {
                if let Some(sp) = l.get("specs").and_then(|x| x.get(&s.path)) {
                    specs.push((lname, sp.clone(), s.clone()));
                }
            }
        }
        let field = |k: &str| -> Option<Value> { specs.iter().find_map(|(_, sp, _)| field_v(sp, k).cloned()) };
        let mut specifier = "over".to_string();
        for (_, sp, _) in &specs {
            if let Some(v) = field_v(sp, "specifier").and_then(Value::as_str) {
                if v != "over" {
                    specifier = v.to_string();
                    break;
                }
            }
        }
        let mut meta: Map<String, Value> = Map::new();
        for (_, sp, _) in specs.iter().rev() {
            if let Some(fields) = sp.get("fields").and_then(Value::as_object) {
                for (k, v) in fields {
                    if META_SKIP.contains(&k.as_str()) {
                        continue;
                    }
                    if MERGE_DICT.contains(&k.as_str()) && meta.contains_key(k) {
                        let weak = meta.get(k).and_then(|x| x.get("v")).and_then(Value::as_object).cloned().unwrap_or_default();
                        let strong = v.get("v").and_then(Value::as_object).cloned().unwrap_or_default();
                        meta.insert(k.clone(), json!({ "t": "dictionary", "v": merge_dict(&weak, &strong) }));
                    } else if k == "apiSchemas" {
                        let weak = meta.get(k).and_then(|x| x.get("v")).and_then(Value::as_array).cloned().unwrap_or_default();
                        let applied = apply_list_op(v.get("v"), &weak);
                        meta.insert(k.clone(), json!({ "t": "tokens", "v": applied }));
                    } else {
                        meta.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        let active = meta.get("active").and_then(|x| x.get("v")).and_then(Value::as_bool) != Some(false);
        let mut instance_key: Option<String> = None;
        if meta.get("instanceable").and_then(|x| x.get("v")).and_then(Value::as_bool) == Some(true) {
            if let Some(first) = sources.first() {
                if let Some(arc) = srcs.iter().find(|s| s.path != first.path || s.stack != first.stack) {
                    let sname = self.stack_list.get(arc.stack).map_or(String::new(), |s| s.name.clone());
                    instance_key = Some(format!("{sname}|{}", arc.path));
                }
            }
        }
        let defined = specifier == "def" && parent_defined;
        let type_name = field("typeName").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let mut prop_names: Vec<String> = Vec::new();
        for (_, sp, _) in &specs {
            for n in as_str_list(field_v(sp, "properties")) {
                if !prop_names.contains(&n) {
                    prop_names.push(n);
                }
            }
        }
        let mut props: Map<String, Value> = Map::new();
        for n in &prop_names {
            let mut ps: Vec<(String, Value, Src)> = Vec::new();
            let mut seen_l: Vec<String> = Vec::new();
            for (ln, _, s) in &specs {
                if seen_l.contains(ln) {
                    continue;
                }
                seen_l.push(ln.clone());
                let pp = format!("{}.{}", s.path, n);
                let pspec = self
                    .stack_list
                    .get(s.stack)
                    .and_then(|st| st.layers.iter().find(|(nm, _)| nm == ln))
                    .and_then(|(_, l)| l.get("specs").and_then(|x| x.get(&pp)))
                    .cloned();
                if let Some(pspec) = pspec {
                    ps.push((ln.clone(), pspec, s.clone()));
                }
            }
            if !ps.is_empty() {
                props.insert(n.clone(), self.compose_prop(n, &ps, stage_path));
            }
        }
        let mut prim = Map::new();
        prim.insert("path".into(), json!(stage_path));
        prim.insert("name".into(), json!(name));
        prim.insert("typeName".into(), json!(type_name));
        prim.insert("specifier".into(), json!(specifier));
        prim.insert("defined".into(), json!(defined));
        prim.insert("active".into(), json!(active));
        prim.insert("meta".into(), Value::Object(meta));
        prim.insert("props".into(), Value::Object(props));
        prim.insert("children".into(), json!([]));
        prim.insert("variantSelection".into(), Value::Object(sel.into_iter().map(|(k, v)| (k, json!(v))).collect::<Map<_, _>>()));
        if let Some(ik) = &instance_key {
            prim.insert("instanceKey".into(), json!(ik));
        } else {
            prim.insert("instanceKey".into(), Value::Null);
        }
        if !active {
            return Ok(Some(Value::Object(prim)));
        }
        let mut names: Vec<String> = Vec::new();
        for (_, sp, _) in &specs {
            for n in as_str_list(field_v(sp, "primChildren")) {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        if let Some(order) = field("primOrder").and_then(|v| v.as_array().cloned()) {
            let pos = |n: &str| -> f64 { order.iter().position(|x| x.as_str() == Some(n)).map_or(1e9, |i| i as f64) };
            let mut keyed: Vec<(String, f64)> = names.iter().map(|n| (n.clone(), pos(n))).collect();
            keyed.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            names = keyed.into_iter().map(|(n, _)| n).collect();
        }
        let mut children: Vec<Value> = Vec::new();
        for n in names {
            let child_sources: Vec<Src> =
                srcs.iter().map(|s| Src { stack: s.stack, path: P::child(&s.path, &n), from: s.from.clone(), to: s.to.clone() }).collect();
            let child_path = if stage_path == "/" { format!("/{n}") } else { format!("{stage_path}/{n}") };
            if let Some(c) = self.compose(&child_path, &n, &child_sources, defined)? {
                children.push(c);
            }
        }
        prim.insert("children".into(), Value::Array(children));
        Ok(Some(Value::Object(prim)))
    }

    fn compose_prop(&self, name: &str, ps: &[(String, Value, Src)], stage_path: &str) -> Value {
        let first = ps.first().map(|(_, sp, _)| sp);
        let kind =
            if first.and_then(|sp| sp.get("type")).and_then(Value::as_str) == Some("relationship") { "relationship" } else { "attribute" };
        let f = |k: &str| -> Option<&Value> { ps.iter().find_map(|(_, sp, _)| field_v(sp, k)) };
        let mut value = Value::Null;
        let mut time_samples = Value::Null;
        for (_, sp, _) in ps {
            let ts = field_of(sp, "timeSamples");
            let d = field_of(sp, "default");
            if let Some(ts) = ts {
                time_samples = ts.get("v").cloned().unwrap_or(Value::Null);
                value = d.filter(|x| !x.is_null()).cloned().unwrap_or(Value::Null);
                break;
            }
            if let Some(d) = d {
                value = if d.get("t").and_then(Value::as_str) == Some("block") { Value::Null } else { d.clone() };
                break;
            }
        }
        let mut targets: Vec<Value> = Vec::new();
        let mut connections: Vec<Value> = Vec::new();
        for i in (0..ps.len()).rev() {
            let (_, sp, src) = &ps[i];
            if let Some(t) = field_of(sp, "targetPaths") {
                let mapped = map_op(t.get("v"), &|x| map_target(x, src, stage_path));
                let mut op = t.get("v").and_then(Value::as_object).cloned().unwrap_or_default();
                for (k, v) in mapped {
                    op.insert(k, v);
                }
                targets = apply_list_op(Some(&Value::Object(op)), &targets);
            }
            if let Some(c) = field_of(sp, "connectionPaths") {
                let mapped = map_op(c.get("v"), &|x| map_target(x, src, stage_path));
                let mut op = c.get("v").and_then(Value::as_object).cloned().unwrap_or_default();
                for (k, v) in mapped {
                    op.insert(k, v);
                }
                connections = apply_list_op(Some(&Value::Object(op)), &connections);
            }
        }
        let mut meta: Map<String, Value> = Map::new();
        for (_, sp, _) in ps.iter().rev() {
            if let Some(fields) = sp.get("fields").and_then(Value::as_object) {
                for (k, v) in fields {
                    if STRUCT_KEYS.contains(&k.as_str()) {
                        continue;
                    }
                    if MERGE_DICT.contains(&k.as_str()) && meta.contains_key(k) {
                        let weak = meta.get(k).and_then(|x| x.get("v")).and_then(Value::as_object).cloned().unwrap_or_default();
                        let strong = v.get("v").and_then(Value::as_object).cloned().unwrap_or_default();
                        meta.insert(k.clone(), json!({ "t": "dictionary", "v": merge_dict(&weak, &strong) }));
                    } else {
                        meta.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        let type_name = f("typeName").and_then(Value::as_str).unwrap_or("").to_string();
        let custom = truthy(f("custom"));
        let variability = f("variability").and_then(Value::as_str).unwrap_or(if kind == "relationship" { "uniform" } else { "varying" });
        json!({
            "name": name,
            "kind": kind,
            "typeName": type_name,
            "custom": custom,
            "variability": variability,
            "value": value,
            "timeSamples": time_samples,
            "targets": targets,
            "connections": connections,
            "meta": Value::Object(meta),
        })
    }
}

fn split_pkg(name: &str) -> Option<(&str, &str)> {
    let b = name.rfind('[')?;
    let e = name.rfind(']')?;
    if e <= b + 1 || e != name.len() - 1 {
        return None;
    }
    Some((&name[..b], &name[b + 1..e]))
}

fn map_op(op: Option<&Value>, f: &dyn Fn(&Value) -> Value) -> Map<String, Value> {
    let mut out = Map::new();
    for k in ["explicitItems", "addedItems", "prependedItems", "appendedItems", "deletedItems", "orderedItems"] {
        if let Some(v) = op.and_then(|o| o.get(k)).and_then(Value::as_array) {
            out.insert(k.to_string(), Value::Array(v.iter().map(f).collect()));
        }
    }
    out
}

fn map_target(t: &Value, src: &Src, stage_path: &str) -> Value {
    let _ = stage_path;
    let Some(s) = t.as_str() else { return t.clone() };
    if !s.starts_with('/') {
        return t.clone();
    }
    let strip = |p: &str| -> String {
        let mut out = String::new();
        let chars: Vec<char> = p.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] == '{' {
                if let Some(rel) = chars[i + 1..].iter().position(|c| *c == '}') {
                    out.push('/');
                    i = i + 1 + rel + 1;
                    continue;
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        let mut b = String::new();
        let mut last = false;
        for c in out.chars() {
            if c == '/' {
                if last {
                    continue;
                }
                last = true;
            } else {
                last = false;
            }
            b.push(c);
        }
        if b.ends_with('/') {
            b.pop();
        }
        b
    };
    let f = strip(&src.from);
    let from = if f.is_empty() { "/".to_string() } else { f };
    let to = src.to.clone();
    if from == to {
        return t.clone();
    }
    if s == from {
        return json!(to);
    }
    if s.starts_with(&format!("{from}/")) || s.starts_with(&format!("{from}.")) {
        return json!(format!("{to}{}", &s[from.len()..]));
    }
    t.clone()
}

/// `openStage(rootName, { read, loadPayloads, variants, limits })` → Stage.
pub fn open_stage<'a>(root_name: &str, read: &'a dyn Fn(&str) -> Option<Vec<u8>>, opts: &Value) -> Result<Value, UsdError> {
    let mut c = Composer::new(Box::new(read), opts);
    c.open(root_name)
}

/// `stageFromLayer(layer, opts)` → Stage (one layer already read, no outside files unless a read is given).
pub fn stage_from_layer<'a>(
    layer: Value,
    name: &str,
    read: Option<&'a dyn Fn(&str) -> Option<Vec<u8>>>,
    opts: &Value,
) -> Result<Value, UsdError> {
    let r: Box<dyn Fn(&str) -> Option<Vec<u8>> + 'a> = match read {
        Some(f) => Box::new(move |n: &str| f(n)),
        None => Box::new(|_| None),
    };
    let mut c = Composer::new(r, opts);
    c.cache.insert(name.to_string(), Some(layer));
    c.open(name)
}

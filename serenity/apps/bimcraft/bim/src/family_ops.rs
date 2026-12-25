//! family-ops.js — what the family tools do to the model (0.6 DC.114, session bim-families_PART_2; the
//! JavaScript 0.16.0 `app/family-ops.js`): reading every family in a file, and the changes, each an op the
//! caller journals (one undo step; redo runs it again; families by key, sizes by their type's GlobalId,
//! elements by GlobalId). No DOM.
//!
//!   readFamilies(w) → [{ key, name, kind, category, host, source: 'project' | 'starter' | 'guess',
//                        fam (recipe | null), editable, broken?, sizes: [{ typeId, guid, name, values,
//                        count, elements, legacy }], count, how? }]
//        project = a family stored in the file (its IfcGroup); starter = a starter door / window kind used by
//        elements of a file made before families (one type per kind, the sizes on the elements: `legacy` sizes,
//        no type of their own yet); guess = other programs' types grouped by a guess (the occurrences' names
//        before the first colon, else type names that differ only in their numbers), never edited
//   guessFamily(w, cls, typeName, elements) → { key, name, how: 'occurrence' | 'type' | 'numbers' }
//   openingFamilies(w, kind) → [{ key, name, starter }]   what the Door / Window tools offer
//   unhostedFamilies(w) → [{ key, name, starter }]       what Place family offers
//   readFamilyElements(w) → [{ id, guid, family, typeId, size, values, instance, storey, x, y, z, rot, category, host }]
//   familyFile(w, key) → the recipe with its sizes (a .ccfamily.json)
//   sizes: newSize(key, { name, values }) · renameSize(typeGuid, name) · removeSizes(typeGuids)
//   whole families: duplicateFamily(key, { name, key }) · newFamily({ name, kind, host, base, key, category }) ·
//        blankRecipe({ key, name, kind, host, base }) · familyLibrary(w, name) · readFamilyLibrary(obj) ·
//        importFamily(recipe, { key }) · importFamilies(recipes, { keys }) · adoptInto(w, recipe, key) ·
//        importRecipeInto(w, recipe) · nestedKeys(fam) · dependentsOf(w, key) · removeFamily(key)
//   A family's connectors become ports of each element (writePorts, in slice 2/2 with the element ops).
//!
//! Ported in slice 1/2 (BIM-007): the reading half (`readFamilies`, `guessFamily`, `openingFamilies`,
//! `unhostedFamilies`, `readFamilyElements`, `familyFile`), the size ops (`newSize`, `renameSize`, `removeSizes`
//! with `dropType`), and the whole-family ops (`duplicateFamily`, `newFamily`, `blankRecipe`, `paperRecipe`,
//! `applyCategoryKeepingHost`, `familyLibrary`, `readFamilyLibrary`, `adoptInto`, `importRecipeInto`,
//! `importFamily`, `importOne`, `ensureUses`, `nestedKeys`, `dependentsOf`, `importFamilies`, `removeFamily`,
//! `freeKey`), with the JavaScript `patchWriter` GlobalId lookup as the private `by_guid_any`.
//!
//! Deviations: the JavaScript `op(...)` wrapper is the caller's journal in Rust (the functions take the writer
//! `W` and are run inside its journal, as the other engine writers are; there is no redo replay of the
//! GlobalIds a run made, so the `key` fixed on a redo is the caller's to pass again). A `fam.err.*` refusal
//! carries its key only; the JavaScript `fill` (the size's name, the count) is not in `JsErr` (the same as the
//! other engine writers). `family-host.js`'s `readHost` is inlined privately for `readFamilyElements`'s `host`
//! record until the family-host module lands; `patchWriter`'s `familyWriter` export is not needed (the Rust
//! writer has no patched methods) and `typePset` / `FAMILY_PSET` / `DOOR_PSET` / `WINDOW_PSET` stay where
//! they are (`family_model`, `draw::openings`). `freeKey` draws from the writer's own PRNG (`api.rand`), so a
//! key it makes is random as in the JavaScript (`Math.random`). `importSizes` / `sizesCsv` (family-csv.js) and
//! the elements / saveFamily / ports half (`saveFamily`, `sizeChanges`, `regenFamily`, `reshape`,
//! `setFamilyDetail`, `placeFamily`, `placeFamilies`, `placeOne`, `retypeElements`, `resizeFamilyElements`,
//! `setFamilySize`, `setFamilyInstance`, `moveFamilyElement`, `removeFamilyElements`, `elementPorts`,
//! `writePorts`, `joinJournals`) are left for slice 2/2.

use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::{Id, id_key};
use serde_json::{Map, Value as J};

use crate::api::{JsErr, R, type_err};
use crate::draw::openings::{Opening, read_openings};
use crate::draw::tr::t0;
use crate::draw::walls::read_walls;
use crate::draw::writer::{W, key_err};
use crate::family_categories as cats;
use crate::family_model as fm;
use crate::family_model::{
    FamErr, Family, FamilyIndex, FamilySize, ParamValue, default_size_name, eval_ctx, evaluate_family, family_for, family_index,
    forget_family_index, new_family_key, read_family, read_instance, set_type_pset, size_key, size_rows, size_type_for, size_values,
    store_family,
};
use crate::family_starters;
use crate::js;
use crate::wapi::P;

/// `TYPE_CLASSES`: the type classes another program's file holds that a guess reads.
const TYPE_CLASSES: [&str; 18] = [
    "IFCDOORTYPE",
    "IFCDOORSTYLE",
    "IFCWINDOWTYPE",
    "IFCWINDOWSTYLE",
    "IFCFURNITURETYPE",
    "IFCFURNISHINGELEMENTTYPE",
    "IFCBUILDINGELEMENTPROXYTYPE",
    "IFCSANITARYTERMINALTYPE",
    "IFCLIGHTFIXTURETYPE",
    "IFCELECTRICAPPLIANCETYPE",
    "IFCCOLUMNTYPE",
    "IFCBEAMTYPE",
    "IFCMEMBERTYPE",
    "IFCPLATETYPE",
    "IFCWALLTYPE",
    "IFCCURTAINWALLTYPE",
    "IFCRAILINGTYPE",
    "IFCCOVERINGTYPE",
];
/// `GENERIC_KEY`
const GENERIC_KEY: &str = "generic";
/// `KIND_OF`: the kind a type class's guess family has.
fn kind_of(cls: &str) -> &'static str {
    match cls {
        "IFCDOORTYPE" | "IFCDOORSTYLE" => "door",
        "IFCWINDOWTYPE" | "IFCWINDOWSTYLE" => "window",
        "IFCFURNITURETYPE" | "IFCFURNISHINGELEMENTTYPE" => "furniture",
        _ => GENERIC_KEY,
    }
}
/// `FAMILY_LIBRARY_FORMAT`
pub const FAMILY_LIBRARY_FORMAT: &str = "cadcraft-family-library";
/// `FAMILY_LIBRARY_MAX`
pub const FAMILY_LIBRARY_MAX: usize = 200;
/// `HOST_PSET` of family-host.js (`readHost`).
const HOST_PSET: &str = "CadCraft_FamilyHost";

fn obj(kv: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in kv {
        m.insert(k.into(), v);
    }
    J::Object(m)
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn jnum(x: f64) -> J {
    js::jn(x)
}
fn jid(id: Id) -> J {
    J::from(id)
}
fn num_of(v: Option<&J>) -> f64 {
    match v {
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => js::str_num(s),
        Some(J::Bool(b)) => f64::from(u8::from(*b)),
        _ => f64::NAN,
    }
}
/// `String(v || '')`.
fn js_or_empty(v: Option<&J>) -> String {
    match v {
        Some(x) if cc_cad::js::truthy(Some(x)) => cc_cad::js::to_js_string(x),
        _ => String::new(),
    }
}
fn truthy(v: Option<&J>) -> bool {
    v.is_some_and(|x| cc_cad::js::truthy(Some(x)))
}
/// `s.replace(/\s+/g, ' ').trim()`
fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// `sizeValues(fam, values)` as the JS object.
fn values_object(fam: &Family, values: Option<&Map<String, J>>) -> Map<String, J> {
    let mut m = Map::new();
    for (k, v) in size_values(fam, values) {
        m.insert(k, v.to_json());
    }
    m
}
fn param_map(vals: Vec<(String, ParamValue)>) -> Map<String, J> {
    let mut m = Map::new();
    for (k, v) in vals {
        m.insert(k, v.to_json());
    }
    m
}
fn guid_of(w: &mut W, id: Id) -> R<String> {
    Ok(w.guid_of(id)?.unwrap_or_default())
}

/// `patchWriter`'s `byGuidAny(guid)`: a type, an element or a group by GlobalId (the building tools' classes
/// first, then every type class, the category classes and the element classes a family writes).
fn by_guid_any(w: &mut W, guid: &str) -> R<Option<Id>> {
    if guid.is_empty() {
        return Ok(None);
    }
    if let Some(id) = w.by_guid(guid)? {
        return Ok(Some(id));
    }
    let mut classes: Vec<String> = TYPE_CLASSES.iter().map(|s| (*s).to_string()).collect();
    for c in cats::category_classes() {
        let up = c.to_uppercase();
        classes.push(up.clone());
        classes.push(format!("{up}TYPE"));
    }
    for c in [
        "IFCFURNITURE",
        "IFCFURNISHINGELEMENT",
        "IFCBUILDINGELEMENTPROXY",
        "IFCSANITARYTERMINAL",
        "IFCLIGHTFIXTURE",
        "IFCFLOWTERMINAL",
        "IFCGROUP",
    ] {
        classes.push(c.to_string());
    }
    for cls in classes {
        for id in w.ids(&cls) {
            if let Some(g) = w.guid_of(id)?
                && g == guid
                && w.line(id)?.is_some()
            {
                return Ok(Some(id));
            }
        }
    }
    Ok(None)
}

// ======================================================================================================== reading

#[derive(Clone, Debug, Default)]
struct SizeRec {
    type_id: Option<Id>,
    guid: String,
    name: String,
    values: Map<String, J>,
    count: u64,
    elements: Vec<Id>,
    legacy: bool,
}
impl SizeRec {
    fn to_json(&self) -> J {
        obj(vec![
            ("typeId", self.type_id.map_or(J::Null, jid)),
            ("guid", jstr(&self.guid)),
            ("name", jstr(&self.name)),
            ("values", J::Object(self.values.clone())),
            ("count", J::from(self.count)),
            ("elements", J::Array(self.elements.iter().map(|&id| jid(id)).collect())),
            ("legacy", J::Bool(self.legacy)),
        ])
    }
}

#[derive(Clone, Debug, Default)]
struct FamRec {
    key: String,
    name: String,
    kind: String,
    category: &'static str,
    host: String,
    source: &'static str,
    fam: Option<Family>,
    editable: bool,
    broken: Option<bool>,
    how: Option<&'static str>,
    sizes: Vec<SizeRec>,
    count: u64,
}
impl FamRec {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("key".into(), jstr(&self.key));
        m.insert("name".into(), jstr(&self.name));
        m.insert("kind".into(), jstr(&self.kind));
        m.insert("category".into(), jstr(self.category));
        m.insert("host".into(), jstr(&self.host));
        m.insert("source".into(), jstr(self.source));
        m.insert("fam".into(), self.fam.as_ref().map_or(J::Null, Family::to_json));
        m.insert("editable".into(), J::Bool(self.editable));
        if let Some(b) = self.broken {
            m.insert("broken".into(), J::Bool(b));
        }
        if let Some(h) = self.how {
            m.insert("how".into(), jstr(h));
        }
        m.insert("sizes".into(), J::Array(self.sizes.iter().map(SizeRec::to_json).collect()));
        m.insert("count".into(), J::from(self.count));
        J::Object(m)
    }
}

fn find_rec<'a>(recs: &'a [FamRec], key: &str) -> Option<usize> {
    recs.iter().position(|r| r.key == key)
}
fn occ_of(idx: &FamilyIndex, tid: Id) -> &[Id] {
    idx.occ.iter().find(|(k, _)| *k == tid).map_or(&[], |(_, v)| v.as_slice())
}

/// `readFamilies(w)`: every family the file holds: project families (IfcGroup + CadCraft_Family), starter
/// door / window kinds used by elements from before families, and other programs' types grouped by guess.
pub fn read_families(w: &mut W) -> R<J> {
    let idx = family_index(w)?;
    let mut out: Vec<FamRec> = Vec::new();
    for (key, g) in &idx.groups {
        let (name, kind, category, host) = match &g.fam {
            Some(f) => (
                if f.name.is_empty() { g.name.clone() } else { f.name.clone() },
                if f.kind.is_empty() { "generic".to_string() } else { f.kind.clone() },
                cats::category_key_of(f.category.as_deref(), Some(f.kind.as_str())),
                if f.host.is_empty() { "none".to_string() } else { f.host.clone() },
            ),
            None => (g.name.clone(), "generic".to_string(), cats::category_key_of(None, None), "none".to_string()),
        };
        out.push(FamRec {
            key: key.clone(),
            name,
            kind,
            category,
            host,
            source: "project",
            fam: g.fam.clone(),
            editable: g.fam.is_some(),
            broken: Some(g.fam.is_none()),
            how: None,
            sizes: Vec::new(),
            count: 0,
        });
    }
    for (tid, s) in &idx.sizes {
        let Some(fi) = find_rec(&out, &s.family) else { continue };
        if w.line(*tid)?.is_none() {
            continue;
        }
        let mut elements: Vec<Id> = Vec::new();
        for &id in occ_of(&idx, *tid) {
            if w.line(id)?.is_some() {
                elements.push(id);
            }
        }
        out[fi].sizes.push(SizeRec {
            type_id: Some(*tid),
            guid: guid_of(w, *tid)?,
            name: s.name.clone(),
            values: s.values.clone(),
            count: elements.len() as u64,
            elements,
            legacy: false,
        });
    }
    // doors and windows from before families: their starter kind's family, a size per width × height in use
    let openings: Vec<Opening> = match read_walls(w, None).and_then(|walls| read_openings(w, None, &walls)) {
        Ok(o) => o,
        Err(_) => Vec::new(),
    };
    // `typeOf`: the element → its type, from IfcRelDefinesByType (model-openings.js)
    let mut type_of: HashMap<u64, Id> = HashMap::new();
    for rid in w.ids("IFCRELDEFINESBYTYPE") {
        let Some(r) = w.line(rid)? else { continue };
        let Some(tid) = r.a("RelatingType").href() else { continue };
        for h in r.a("RelatedObjects").hrefs() {
            type_of.insert(id_key(h), tid);
        }
    }
    for o in &openings {
        if let Some(tid) = type_of.get(&id_key(o.id))
            && idx.sizes.iter().any(|(t, _)| t == tid)
        {
            continue;
        }
        let key = if family_starters::opening_kind(&o.type_key).is_some() {
            o.type_key.clone()
        } else if o.door {
            family_starters::door_types().first().map(|t| t.key).unwrap_or("door-single").to_string()
        } else {
            family_starters::window_types().first().map(|t| t.key).unwrap_or("win-single").to_string()
        };
        let fi = match find_rec(&out, &key) {
            Some(i) => i,
            None => {
                let Some(fam) = family_starters::starter_family(&key) else { continue };
                let rec = FamRec {
                    key: key.clone(),
                    name: fam.name.clone(),
                    kind: fam.kind.clone(),
                    category: cats::category_key_of(fam.category.as_deref(), Some(fam.kind.as_str())),
                    host: "wall".to_string(),
                    source: "starter",
                    fam: Some(fam),
                    editable: true,
                    broken: None,
                    how: None,
                    sizes: Vec::new(),
                    count: 0,
                };
                out.push(rec);
                out.len() - 1
            }
        };
        let Some(fam) = out[fi].fam.clone() else { continue };
        let mut vals = Map::new();
        vals.insert("Width".into(), jnum(o.width));
        vals.insert("Height".into(), jnum(o.height));
        let values = values_object(&fam, Some(&vals));
        let sk = size_key(&fam, Some(&values));
        let existing = out[fi].sizes.iter().position(|x| x.legacy && size_key(&fam, Some(&x.values)) == sk);
        let zi = match existing {
            Some(i) => i,
            None => {
                out[fi].sizes.push(SizeRec {
                    type_id: None,
                    guid: String::new(),
                    name: default_size_name(&fam, &values),
                    values,
                    count: 0,
                    elements: Vec::new(),
                    legacy: true,
                });
                out[fi].sizes.len() - 1
            }
        };
        out[fi].sizes[zi].count += 1;
        out[fi].sizes[zi].elements.push(o.id);
    }
    // other programs' types
    let mut guesses: Vec<FamRec> = Vec::new();
    for cls in TYPE_CLASSES {
        for tid in w.ids(cls) {
            if idx.sizes.iter().any(|(t, _)| *t == tid) {
                continue;
            }
            let Some(tl) = w.line(tid)? else { continue };
            let mut ours = false;
            for h in tl.a("HasPropertySets").hrefs() {
                if let Some(pl) = w.line(h)?
                    && pl.a("Name").val().string().starts_with("CadCraft_")
                {
                    ours = true;
                    break;
                }
            }
            if ours {
                continue;
            }
            let mut elements: Vec<Id> = Vec::new();
            for &id in occ_of(&idx, tid) {
                if w.line(id)?.is_some() {
                    elements.push(id);
                }
            }
            if elements.is_empty() {
                continue;
            }
            let raw = tl.a("Name").val().string();
            let name = if raw.trim().is_empty() { cls.to_string() } else { raw };
            let g = guess_family(w, cls, &name, &elements)?;
            let gi = match guesses.iter().position(|r| r.key == g.key) {
                Some(i) => i,
                None => {
                    guesses.push(FamRec {
                        key: g.key.clone(),
                        name: g.name.clone(),
                        kind: kind_of(cls).to_string(),
                        category: GENERIC_KEY,
                        host: "none".to_string(),
                        source: "guess",
                        fam: None,
                        editable: false,
                        broken: None,
                        how: Some(g.how),
                        sizes: Vec::new(),
                        count: 0,
                    });
                    guesses.len() - 1
                }
            };
            guesses[gi].sizes.push(SizeRec {
                type_id: Some(tid),
                guid: guid_of(w, tid)?,
                name,
                values: Map::new(),
                count: elements.len() as u64,
                elements,
                legacy: false,
            });
        }
    }
    guesses.sort_by(|a, b| js::locale_cmp_plain(&a.name, &b.name));
    out.extend(guesses);
    for f in &mut out {
        f.sizes.sort_by(|a, b| js::locale_cmp(&a.name, &b.name));
        f.count = f.sizes.iter().map(|z| z.count).sum();
    }
    Ok(J::Array(out.iter().map(FamRec::to_json).collect()))
}

#[derive(Clone, Debug)]
struct Guess {
    key: String,
    name: String,
    how: &'static str,
}

/// `\d+(?:[.,]\d+)*` → '#'
fn numbers_sharp(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            out.push('#');
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            while i + 1 < b.len() && (b[i] == b'.' || b[i] == b',') && b[i + 1].is_ascii_digit() {
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
        } else if let Some(ch) = s[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

/// `guessFamily(w, cls, typeName, elements)`: the guess for another program's type: its occurrences' common
/// name before the first colon ("M_Single-Flush:0915 x 2134mm:…"), else the type's own name before a colon,
/// else its name with every number taken out.
pub fn guess_family(w: &mut W, cls: &str, type_name: &str, elements: &[Id]) -> R<Guess> {
    let mut pre: Vec<String> = Vec::new();
    for &id in elements.iter().take(200) {
        let n = w.line(id)?.map(|l| l.a("Name").val().string()).unwrap_or_default();
        let v = match n.find(':') {
            Some(i) if i > 0 => n[..i].trim().to_string(),
            _ => String::new(),
        };
        if !pre.contains(&v) {
            pre.push(v);
        }
    }
    if pre.len() == 1 && !pre[0].is_empty() {
        let name = pre[0].clone();
        return Ok(Guess { key: format!("g:{cls}:{name}"), name, how: "occurrence" });
    }
    if let Some(i) = type_name.find(':')
        && i > 0
    {
        let name = type_name[..i].trim().to_string();
        return Ok(Guess { key: format!("g:{cls}:{name}"), name, how: "type" });
    }
    let bare = collapse_ws(&numbers_sharp(type_name));
    Ok(Guess { key: format!("g:{cls}:{bare}"), name: bare.replace('#', "…"), how: "numbers" })
}

/// `openingFamilies(w, kind)`: what the Door / Window tools offer: the starter kinds, then the file's own
/// families of that kind.
pub fn opening_families(w: &mut W, kind: &str) -> R<J> {
    let starters = if kind == "door" { family_starters::door_types() } else { family_starters::window_types() };
    let mut out: Vec<J> = Vec::new();
    for x in &starters {
        let name = family_for(w, Some(x.key))?.map(|f| f.name).unwrap_or_default();
        out.push(obj(vec![("key", jstr(x.key)), ("name", jstr(&name)), ("starter", J::Bool(true))]));
    }
    let idx = family_index(w)?;
    for (key, g) in &idx.groups {
        if let Some(f) = &g.fam
            && f.host == "wall"
            && f.kind == kind
            && family_starters::opening_kind(key).is_none()
        {
            out.push(obj(vec![("key", jstr(key)), ("name", jstr(&f.name)), ("starter", J::Bool(false))]));
        }
    }
    Ok(J::Array(out))
}

/// `unhostedFamilies(w)`: what Place family offers: the starter furniture and plumbing fixtures, then the
/// file's own families placed on a floor.
pub fn unhosted_families(w: &mut W) -> R<J> {
    let starters: Vec<&str> = family_starters::STARTER_FURNITURE.iter().chain(family_starters::STARTER_FIXTURES.iter()).copied().collect();
    let mut out: Vec<J> = Vec::new();
    for &key in &starters {
        let name = family_for(w, Some(key))?.map(|f| f.name).unwrap_or_default();
        out.push(obj(vec![("key", jstr(key)), ("name", jstr(&name)), ("starter", J::Bool(true))]));
    }
    let idx = family_index(w)?;
    for (key, g) in &idx.groups {
        if let Some(f) = &g.fam
            && f.host != "wall"
            && !cats::is_paper_category(f.category.as_deref())
            && !starters.contains(&key.as_str())
        {
            out.push(obj(vec![("key", jstr(key)), ("name", jstr(&f.name)), ("starter", J::Bool(false))]));
        }
    }
    Ok(J::Array(out))
}

/// family-host.js `readHost(w, id)`: the CadCraft_FamilyHost record, or null. Inlined until family-host lands.
fn read_host(w: &mut W, id: Id) -> R<Option<J>> {
    let Some(ps) = w.read_pset(id, HOST_PSET)? else { return Ok(None) };
    let mm = |v: Option<&P>| {
        let n = v.map(P::number).unwrap_or(f64::NAN);
        let n = if n.is_finite() { n } else { 0.0 };
        n * w.unit_mm
    };
    let text = |v: Option<&P>, fallback: &str| {
        let s = v.map(P::string).unwrap_or_default();
        if s.is_empty() { fallback.to_string() } else { s }
    };
    Ok(Some(obj(vec![
        ("mode", jstr(&text(ps.get("Mode"), "face"))),
        ("kind", jstr(&text(ps.get("Kind"), ""))),
        ("hostGuid", jstr(&text(ps.get("Host"), ""))),
        (
            "local",
            obj(vec![
                ("u", jnum(mm(ps.get("U")))),
                ("v", jnum(mm(ps.get("V")))),
                ("dz", jnum(mm(ps.get("Dz")))),
                (
                    "drot",
                    jnum({
                        let n = ps.get("DRot").map(P::number).unwrap_or(f64::NAN);
                        if n.is_finite() { n } else { 0.0 }
                    }),
                ),
            ]),
        ),
    ])))
}

/// `readFamilyElements(w)`: placed unhosted family elements, in their storey's plan (mm, degrees).
pub fn read_family_elements(w: &mut W) -> R<J> {
    let idx = family_index(w)?;
    let so = w.storey_of()?;
    let mut stl: HashMap<u64, Option<Id>> = HashMap::new();
    let mut out: Vec<J> = Vec::new();
    for (tid, s) in &idx.sizes {
        let Some(g) = idx.groups.iter().find(|(k, _)| *k == s.family).map(|(_, g)| g) else { continue };
        let Some(fam) = &g.fam else { continue };
        if fam.host == "wall" {
            continue;
        }
        for &id in occ_of(&idx, *tid) {
            let Some(l) = w.line(id)? else { continue };
            let Some(lp) = l.a("ObjectPlacement").href() else { continue };
            let storey = so.get(&id_key(id)).copied();
            let st_pl = match storey {
                Some(st) => {
                    if !stl.contains_key(&id_key(st)) {
                        let pl = w.line(st)?.and_then(|sl| sl.a("ObjectPlacement").href());
                        stl.insert(id_key(st), pl);
                    }
                    stl.get(&id_key(st)).copied().flatten()
                }
                None => None,
            };
            let m = match st_pl {
                Some(parent) => Some(w.rel_matrix(parent, lp)?),
                None => None,
            };
            let (x, y, z, rot) = match m {
                Some(m) => (m[12], m[13], m[14], m[1].atan2(m[0]) * 180.0 / std::f64::consts::PI),
                None => (0.0, 0.0, 0.0, 0.0),
            };
            let instance = param_map(read_instance(w, id, fam));
            let host = read_host(w, id)?;
            out.push(obj(vec![
                ("id", jid(id)),
                ("guid", jstr(l.a("GlobalId").val_str().unwrap_or_default().as_str())),
                ("family", jstr(&s.family)),
                ("typeId", jid(*tid)),
                ("size", jstr(&s.name)),
                ("values", J::Object(s.values.clone())),
                ("instance", J::Object(instance)),
                ("storey", storey.map_or(J::Null, jid)),
                ("x", jnum(x)),
                ("y", jnum(y)),
                ("z", jnum(z)),
                ("rot", jnum(rot)),
                ("category", jstr(cats::category_key_of(fam.category.as_deref(), Some(fam.kind.as_str())))),
                ("host", host.unwrap_or(J::Null)),
            ]));
        }
    }
    Ok(J::Array(out))
}

/// `nestedKeys(fam)`: the families a recipe holds in itself, once each, in order.
pub fn nested_keys(fam: &Family) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in &fam.parts {
        if !out.contains(&p.family) {
            out.push(p.family.clone());
        }
    }
    out
}

/// `familyFile(w, key)`: a family as a file — its recipe and its sizes (names and values), and the families it
/// holds (`uses`, deepest first).
pub fn family_file(w: &mut W, key: &str) -> R<Option<J>> {
    let Some(fam) = family_for(w, Some(key))? else { return Ok(None) };
    let idx = family_index(w)?;
    let mut sizes: Vec<J> = Vec::new();
    for (_, s) in &idx.sizes {
        if s.family == key {
            sizes.push(obj(vec![("name", jstr(&s.name)), ("values", J::Object(values_object(&fam, Some(&s.values))))]));
        }
    }
    let mut rest = fam.to_json();
    if let J::Object(m) = &mut rest {
        m.remove("starter");
        m.remove("revision");
        m.remove("sizes");
    }
    let mut uses: Vec<J> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(key.to_string());
    walk_uses(w, &fam, &mut seen, &mut uses)?;
    if let J::Object(m) = &mut rest {
        m.insert("sizes".into(), J::Array(sizes));
        if !uses.is_empty() {
            m.insert("uses".into(), J::Array(uses));
        }
    }
    Ok(Some(rest))
}

fn walk_uses(w: &mut W, fam: &Family, seen: &mut HashSet<String>, uses: &mut Vec<J>) -> R<()> {
    let starters = family_starters::starter_keys();
    for k in nested_keys(fam) {
        if seen.contains(&k) || starters.contains(&k.as_str()) {
            continue;
        }
        seen.insert(k.clone());
        if let Some(c) = family_for(w, Some(&k))? {
            walk_uses(w, &c, seen, uses)?;
            if let Some(mut cf) = family_file(w, &k)? {
                if let J::Object(m) = &mut cf {
                    m.remove("uses");
                }
                uses.push(cf);
            }
        }
    }
    Ok(())
}

// ======================================================================================================== sizes

fn size_by_id(w: &mut W, guid: &str) -> R<(Id, FamilySize, Option<Family>)> {
    let tid = by_guid_any(w, guid)?;
    let s = match tid {
        Some(t) => family_index(w)?.sizes.into_iter().find(|(k, _)| *k == t).map(|(_, s)| s),
        None => None,
    };
    let (Some(tid), Some(s)) = (tid, s) else { return Err(key_err("fam.err.nosize")) };
    let fam = family_for(w, Some(&s.family))?;
    Ok((tid, s, fam))
}

/// `newSize(key, { name, values })`: one more size of a family (a type of its class, nobody on it yet).
pub fn new_size(w: &mut W, key: &str, opts: &J) -> R<J> {
    let fam = family_for(w, Some(key))?.ok_or_else(|| key_err("fam.err.nofamily"))?;
    let vals_in = opts.get("values").and_then(J::as_object).cloned().unwrap_or_default();
    let sv = values_object(&fam, Some(&vals_in));
    let sk = size_key(&fam, Some(&sv));
    let idx = family_index(w)?;
    for (tid, s) in &idx.sizes {
        if s.family == key && size_key(&fam, Some(&s.values)) == sk && w.line(*tid)?.is_some() {
            return Err(key_err("fam.err.samesize"));
        }
    }
    let ec = eval_ctx(w)?;
    evaluate_family(&fam, Some(&sv), &ec.ctx()).map_err(|e: FamErr| JsErr(e.key))?;
    let name_raw = js::trim(&js_or_empty(opts.get("name"))).to_string();
    let name = js::slice16(&name_raw, 80);
    let name = if name.is_empty() { None } else { Some(name) };
    let mut fam2 = fam;
    let tid = size_type_for(w, &mut fam2, Some(&sv), name.as_deref(), None)?;
    let g = guid_of(w, tid)?;
    Ok(obj(vec![("id", J::Null), ("ids", J::Array(vec![])), ("typeId", jid(tid)), ("typeGuid", jstr(&g))]))
}

/// `renameSize(typeGuid, name)`: a size's name (its type's Name and its CadCraft_FamilySize Size row).
pub fn rename_size(w: &mut W, type_guid: &str, name: &str) -> R<J> {
    let (tid, s, fam) = size_by_id(w, type_guid)?;
    let fam = fam.ok_or_else(|| type_err("family"))?;
    let nm = js::slice16(&js::trim(&collapse_ws(name)), 80);
    if nm.is_empty() {
        return Err(key_err("fam.err.name"));
    }
    let nmv = w.l(&format!("{} {}", fam.name, nm));
    let mut l = w.touch(tid)?;
    l.set("Name", nmv);
    w.write(&mut l)?;
    let rows = size_rows(w, &fam, &nm, Some(&s.values))?;
    set_type_pset(w, tid, fm::SIZE_PSET, &rows)?;
    forget_family_index(w);
    Ok(obj(vec![("id", J::Null), ("ids", J::Array(vec![]))]))
}

fn drop_type(w: &mut W, tid: Id) -> R<()> {
    let tl = w.must(tid)?;
    for h in tl.a("HasPropertySets").hrefs() {
        w.drop_tree(h)?;
    }
    for h in tl.a("RepresentationMaps").hrefs() {
        let m = w.line(h)?;
        w.touch(h)?;
        w.api.delete(h);
        if let Some(rep) = m.and_then(|ml| ml.a("MappedRepresentation").href()) {
            w.drop_tree(rep)?;
        }
    }
    w.drop_product(&[tid])?;
    Ok(())
}

/// `removeSizes(typeGuids)`: remove sizes nobody uses (a used size is refused: change its elements to another
/// size first).
pub fn remove_sizes(w: &mut W, type_guids: &[String]) -> R<J> {
    for g in type_guids {
        let (tid, _, _) = size_by_id(w, g)?;
        let idx = family_index(w)?;
        for &id in occ_of(&idx, tid) {
            if w.line(id)?.is_some() {
                return Err(key_err("fam.err.inuse"));
            }
        }
        drop_type(w, tid)?;
    }
    forget_family_index(w);
    Ok(obj(vec![("id", J::Null), ("ids", J::Array(vec![]))]))
}

// ======================================================================================================== whole families

fn free_key(w: &mut W) -> R<String> {
    let idx = family_index(w)?;
    let mut have: HashSet<String> = idx.groups.iter().map(|(k, _)| k.clone()).collect();
    for k in family_starters::starter_keys() {
        have.insert(k.to_string());
    }
    loop {
        let mut r = || f64::from(w.api.rand.next_u32()) / 4_294_967_296.0;
        let k = new_family_key(&mut r);
        if !have.contains(&k) {
            return Ok(k);
        }
    }
}

/// `duplicateFamily(key, { name, key })`: a copy of a family under a new key (with the sizes it has).
pub fn duplicate_family(w: &mut W, key: &str, opts: &J) -> R<J> {
    let fam = family_for(w, Some(key))?.ok_or_else(|| key_err("fam.err.nofamily"))?;
    let new_key = match opts.get("key").and_then(J::as_str).filter(|k| !k.is_empty()) {
        Some(k) => k.to_string(),
        None => free_key(w)?,
    };
    let raw = js::trim(&js_or_empty(opts.get("name"))).to_string();
    let name = js::slice16(&raw, 80);
    let name = if name.is_empty() { format!("{} (2)", fam.name) } else { name };
    let mut copy = fam.clone();
    copy.starter = false;
    copy.key = new_key.clone();
    copy.name = name;
    store_family(w, &mut copy, false)?;
    let idx = family_index(w)?;
    let mut sizes: Vec<FamilySize> = idx.sizes.iter().filter(|(_, s)| s.family == key).map(|(_, s)| s.clone()).collect();
    if sizes.is_empty() {
        let values = values_object(&fam, None);
        sizes.push(FamilySize { family: key.to_string(), name: default_size_name(&fam, &values), values });
    }
    if !cats::is_paper_category(copy.category.as_deref()) {
        for s in &sizes {
            size_type_for(w, &mut copy, Some(&s.values), Some(&s.name), None)?;
        }
    }
    Ok(obj(vec![("id", J::Null), ("ids", J::Array(vec![])), ("key", jstr(&new_key))]))
}

/// `applyCategoryKeepingHost(recipe, category)`: a blank recipe put in its category (a door or window keeps
/// its starter base and wall host).
fn apply_category_keeping_host(recipe: &J, category: &str) -> J {
    let out = cats::apply_category(recipe, category);
    if recipe.get("host").and_then(J::as_str) == Some("wall")
        && let J::Object(mut o) = out
    {
        o.insert("host".into(), jstr("wall"));
        o.insert("base".into(), recipe.get("base").cloned().unwrap_or(J::Null));
        o.insert("ifc".into(), recipe.get("ifc").cloned().unwrap_or(J::Null));
        return J::Object(o);
    }
    out
}

/// `paperRecipe(r, category)`: a new head — a circle with the label in it, in paper mm round the origin (no
/// solids, no sizes); a new tag head is a box with the element's mark; a new symbol is a circle with an arrow
/// head pointing up.
fn paper_recipe(r: &J, category: &str) -> J {
    let parts: Vec<J> = if category == "annotation_tag" {
        vec![
            obj(vec![
                ("id", jstr("p1")),
                ("kind", jstr("rect")),
                ("x0", jstr("-5")),
                ("y0", jstr("-3")),
                ("x1", jstr("5")),
                ("y1", jstr("3")),
                ("fill", jstr("none")),
            ]),
            obj(vec![
                ("id", jstr("p2")),
                ("kind", jstr("text")),
                ("x", jstr("0")),
                ("y", jstr("0")),
                ("h", jstr("3")),
                ("text", jstr("{Mark}")),
            ]),
        ]
    } else if category == "annotation_symbol" {
        vec![
            obj(vec![
                ("id", jstr("p1")),
                ("kind", jstr("circle")),
                ("cx", jstr("0")),
                ("cy", jstr("0")),
                ("r", jstr("5")),
                ("fill", jstr("none")),
            ]),
            obj(vec![
                ("id", jstr("p2")),
                ("kind", jstr("poly")),
                (
                    "pts",
                    J::Array(vec![
                        J::Array(vec![jstr("0"), jstr("5")]),
                        J::Array(vec![jstr("-2"), jstr("-3")]),
                        J::Array(vec![jstr("2"), jstr("-3")]),
                    ]),
                ),
                ("closed", J::Bool(true)),
                ("fill", jstr("solid")),
            ]),
        ]
    } else {
        vec![
            obj(vec![
                ("id", jstr("p1")),
                ("kind", jstr("circle")),
                ("cx", jstr("0")),
                ("cy", jstr("0")),
                ("r", jstr("4")),
                ("fill", jstr("none")),
            ]),
            obj(vec![
                ("id", jstr("p2")),
                ("kind", jstr("text")),
                ("x", jstr("0")),
                ("y", jstr("0")),
                ("h", jstr("3")),
                ("text", jstr("{Label}")),
            ]),
        ]
    };
    let mut out = match r {
        J::Object(m) => m.clone(),
        _ => Map::new(),
    };
    out.insert("params".into(), J::Array(vec![]));
    out.insert("solids".into(), J::Array(vec![]));
    out.insert("symbol".into(), obj(vec![("mode", jstr("symbol")), ("parts", J::Array(parts))]));
    J::Object(out)
}

/// `blankRecipe({ key, name, kind, host, base })`: a family from nothing: its parameters and one solid to
/// start from. Hosted (doors / windows) need a starter kind as its base (the plan symbol and the hand).
pub fn blank_recipe(args: &J) -> R<J> {
    let key = args.get("key").and_then(J::as_str).unwrap_or("").to_string();
    let name = js_or_empty(args.get("name"));
    let mut kind = args.get("kind").and_then(J::as_str).unwrap_or("generic").to_string();
    let host = args.get("host").and_then(J::as_str).unwrap_or("none").to_string();
    let base = args.get("base").and_then(J::as_str).unwrap_or("").to_string();
    if host == "wall" {
        let ot = family_starters::starter_opening(&base).or_else(|| {
            if kind == "window" {
                family_starters::window_types().into_iter().next()
            } else {
                family_starters::door_types().into_iter().next()
            }
        });
        let Some(ot) = ot else { return Err(key_err("fam.err.base")) };
        let kind = if ot.door { "door" } else { "window" };
        let (y0_leaf, y1_leaf, z0_leaf) = if ot.door { ("-20", "20", "0") } else { ("-3", "3", "Frame") };
        let solids = vec![
            obj(vec![
                ("id", jstr("s1")),
                ("name", jstr(&t0("fam.part.frame"))),
                ("op", jstr("box")),
                ("x0", jstr("0")),
                ("y0", jstr("(-WallThickness / 2)")),
                ("z0", jstr("0")),
                ("x1", jstr("Frame")),
                ("y1", jstr("(WallThickness / 2)")),
                ("z1", jstr("Height")),
                ("style", jstr("frame")),
            ]),
            obj(vec![
                ("id", jstr("s2")),
                ("name", jstr(&t0("fam.part.frame"))),
                ("op", jstr("box")),
                ("x0", jstr("(Width - Frame)")),
                ("y0", jstr("(-WallThickness / 2)")),
                ("z0", jstr("0")),
                ("x1", jstr("Width")),
                ("y1", jstr("(WallThickness / 2)")),
                ("z1", jstr("Height")),
                ("style", jstr("frame")),
            ]),
            obj(vec![
                ("id", jstr("s3")),
                ("name", jstr(&t0("fam.part.head"))),
                ("op", jstr("box")),
                ("x0", jstr("Frame")),
                ("y0", jstr("(-WallThickness / 2)")),
                ("z0", jstr("(Height - Frame)")),
                ("x1", jstr("(Width - Frame)")),
                ("y1", jstr("(WallThickness / 2)")),
                ("z1", jstr("Height")),
                ("style", jstr("frame")),
            ]),
            obj(vec![
                ("id", jstr("s4")),
                ("name", jstr(&t0(if kind == "door" { "fam.part.leaf" } else { "fam.part.glass" }))),
                ("op", jstr("box")),
                ("x0", jstr("Frame")),
                ("y0", jstr(y0_leaf)),
                ("z0", jstr(z0_leaf)),
                ("x1", jstr("(Width - Frame)")),
                ("y1", jstr(y1_leaf)),
                ("z1", jstr("(Height - Frame)")),
                ("style", jstr(if kind == "door" { "leaf" } else { "glass" })),
            ]),
        ];
        let params = vec![
            obj(vec![("key", jstr("Width")), ("kind", jstr("length")), ("value", jnum(ot.width))]),
            obj(vec![("key", jstr("Height")), ("kind", jstr("length")), ("value", jnum(ot.height))]),
            obj(vec![("key", jstr("Frame")), ("kind", jstr("length")), ("value", jnum(50.0))]),
        ];
        let nm = if name.is_empty() { ot.key.to_string() } else { name };
        return Ok(obj(vec![
            ("format", jstr(fm::FAMILY_FORMAT)),
            ("version", J::from(1)),
            ("key", jstr(&key)),
            ("name", jstr(&nm)),
            ("kind", jstr(kind)),
            ("host", jstr("wall")),
            ("base", jstr(ot.key)),
            ("ifc", obj(vec![("class", jstr(if kind == "door" { "IfcDoor" } else { "IfcWindow" }))])),
            ("params", J::Array(params)),
            ("solids", J::Array(solids)),
            ("booleans", J::Array(vec![])),
        ]));
    }
    if !["furniture", "fixture", "generic"].contains(&kind.as_str()) {
        kind = "generic".into();
    }
    let nm = if name.is_empty() { key.clone() } else { name };
    Ok(obj(vec![
        ("format", jstr(fm::FAMILY_FORMAT)),
        ("version", J::from(1)),
        ("key", jstr(&key)),
        ("name", jstr(&nm)),
        ("kind", jstr(&kind)),
        ("host", jstr("none")),
        ("base", jstr("")),
        (
            "ifc",
            obj(vec![(
                "class",
                jstr(match kind.as_str() {
                    "furniture" => "IfcFurniture",
                    "fixture" => "IfcSanitaryTerminal",
                    _ => "IfcBuildingElementProxy",
                }),
            )]),
        ),
        (
            "params",
            J::Array(vec![
                obj(vec![("key", jstr("Width")), ("kind", jstr("length")), ("value", jnum(600.0))]),
                obj(vec![("key", jstr("Depth")), ("kind", jstr("length")), ("value", jnum(600.0))]),
                obj(vec![("key", jstr("Height")), ("kind", jstr("length")), ("value", jnum(900.0))]),
            ]),
        ),
        (
            "solids",
            J::Array(vec![obj(vec![
                ("id", jstr("s1")),
                ("name", jstr(&t0("fam.part.block"))),
                ("op", jstr("box")),
                ("x0", jstr("(-Width / 2)")),
                ("y0", jstr("0")),
                ("z0", jstr("0")),
                ("x1", jstr("(Width / 2)")),
                ("y1", jstr("Depth")),
                ("z1", jstr("Height")),
                ("style", jstr("solid")),
            ])]),
        ),
        ("booleans", J::Array(vec![])),
    ]))
}

/// `newFamily({ name, kind, host, base, key, category })`: a family from nothing (its parameters and one solid
/// to start from); hosted (doors / windows) need a starter kind as its base.
pub fn new_family(w: &mut W, opts: &J) -> R<J> {
    let name = js_or_empty(opts.get("name"));
    let mut kind = opts.get("kind").and_then(J::as_str).unwrap_or("generic").to_string();
    let mut host = opts.get("host").and_then(J::as_str).unwrap_or("none").to_string();
    let mut base = opts.get("base").and_then(J::as_str).unwrap_or("").to_string();
    let category = opts.get("category").and_then(J::as_str).filter(|c| !c.is_empty()).map(|c| c.to_string());
    if let Some(c) = &category
        && cats::is_category(c)
    {
        let c = cats::category_of(c);
        kind = c.kind.to_string();
        host = if c.hosting == "wall" { "wall".to_string() } else { "none".to_string() };
        if host == "wall" && base.is_empty() {
            base = if c.key == "window" {
                family_starters::window_types().first().map(|t| t.key).unwrap_or("win-single").to_string()
            } else {
                family_starters::door_types().first().map(|t| t.key).unwrap_or("door-single").to_string()
            };
        }
    }
    let key = match opts.get("key").and_then(J::as_str).filter(|k| !k.is_empty()) {
        Some(k) => k.to_string(),
        None => free_key(w)?,
    };
    let args = obj(vec![("key", jstr(&key)), ("name", jstr(&name)), ("kind", jstr(&kind)), ("host", jstr(&host)), ("base", jstr(&base))]);
    let mut recipe = blank_recipe(&args)?;
    if let Some(c) = &category
        && cats::is_category(c)
    {
        recipe = apply_category_keeping_host(&recipe, c);
    }
    if cats::is_paper_category(category.as_deref()) {
        recipe = paper_recipe(&recipe, category.as_deref().unwrap_or(""));
    }
    let r = read_family(&recipe);
    if !r.ok {
        return Err(JsErr(r.errors.first().map(|e| e.key.clone()).unwrap_or_else(|| "fam.err.notfamily".into())));
    }
    let Some(fam) = r.family else { return Err(key_err("fam.err.notfamily")) };
    let mut fam2 = fam;
    store_family(w, &mut fam2, false)?;
    if !cats::is_paper_category(fam2.category.as_deref()) {
        let mut fam3 = fam2.clone();
        size_type_for(w, &mut fam3, None, None, None)?;
    }
    Ok(obj(vec![("id", J::Null), ("ids", J::Array(vec![])), ("key", jstr(&key))]))
}

/// `familyLibrary(w, name)`: every family of the project (not the unedited starters, not guessed types) as one
/// library file: `{ format, version, name, families: [family files] }`.
pub fn family_library(w: &mut W, name: &str) -> R<J> {
    let idx = family_index(w)?;
    let mut families: Vec<J> = Vec::new();
    for (k, g) in &idx.groups {
        if g.fam.is_none() || g.fam.as_ref().is_some_and(|f| f.starter) {
            continue;
        }
        if let Some(f) = family_file(w, k)? {
            families.push(f);
        }
    }
    Ok(obj(vec![
        ("format", jstr(FAMILY_LIBRARY_FORMAT)),
        ("version", J::from(1)),
        ("name", jstr(&js::slice16(name, 120))),
        ("families", J::Array(families)),
    ]))
}

/// `readFamilyLibrary(obj)`: the family files in a library file (untrusted), ready for importFamilies; an
/// entry another entry already brings in its `uses` is left out.
pub fn read_family_library(input: &J) -> J {
    let fail = |key: &str| obj_key_err(key);
    let Some(o) = input.as_object() else { return fail("fam.err.notlibrary") };
    if o.get("format").and_then(J::as_str) != Some(FAMILY_LIBRARY_FORMAT) {
        return fail("fam.err.notlibrary");
    }
    let Some(fams) = o.get("families").and_then(J::as_array) else { return fail("fam.err.emptylibrary") };
    if fams.is_empty() {
        return fail("fam.err.emptylibrary");
    }
    if fams.len() > FAMILY_LIBRARY_MAX {
        return fail("fam.err.biglibrary");
    }
    if fams.iter().any(|f| !f.is_object()) {
        return fail("fam.err.notfamily");
    }
    let mut brought: HashSet<String> = HashSet::new();
    for f in fams {
        if let Some(u) = f.get("uses").and_then(J::as_array) {
            for e in u {
                if let Some(k) = e.get("key").and_then(J::as_str) {
                    brought.insert(k.to_string());
                }
            }
        }
    }
    let list: Vec<J> = fams.iter().filter(|f| !f.get("key").and_then(J::as_str).is_some_and(|k| brought.contains(k))).cloned().collect();
    let name = o.get("name").and_then(J::as_str).map_or(String::new(), |s| js::slice16(s, 120));
    obj(vec![("ok", J::Bool(true)), ("list", J::Array(list)), ("name", jstr(&name))])
}

fn obj_key_err(key: &str) -> J {
    obj(vec![("ok", J::Bool(false)), ("key", jstr(key))])
}

/// `adoptInto(w, recipe, key)`: one family from a kept recipe under a key already chosen, inside the caller's
/// writer run (the families it holds are there already).
pub fn adopt_into(w: &mut W, recipe: &J, key: &str) -> R<Family> {
    import_one(w, recipe, Some(key.to_string()))
}

/// `importRecipeInto(w, recipe)`: a family from a clip (untrusted), with the families it holds, inside the
/// caller's writer run → the key it took.
pub fn import_recipe_into(w: &mut W, recipe: &J) -> R<String> {
    ensure_uses(w, recipe)?;
    Ok(import_one(w, recipe, None)?.key)
}

/// `importFamily(recipe, { key })`: a family from a file (untrusted): a clash with a family of this file under
/// the same key takes a new key.
pub fn import_family(w: &mut W, recipe: &J, key: Option<&str>) -> R<J> {
    ensure_uses(w, recipe)?;
    let fam = import_one(w, recipe, key.map(|k| k.to_string()))?;
    Ok(obj(vec![("id", J::Null), ("ids", J::Array(vec![])), ("key", jstr(&fam.key))]))
}

/// One family record made from a recipe (untrusted): key kept unless the file has one by it, sizes drawn
/// (each checked first).
fn import_one(w: &mut W, recipe: &J, want_key: Option<String>) -> R<Family> {
    let r = read_family(recipe);
    if !r.ok {
        return Err(JsErr(r.errors.first().map(|e| e.key.clone()).unwrap_or_else(|| "fam.err.notfamily".into())));
    }
    let Some(mut fam) = r.family else { return Err(key_err("fam.err.notfamily")) };
    fam.starter = false;
    let clash = {
        let idx = family_index(w)?;
        idx.groups.iter().any(|(k, _)| k == &fam.key)
    };
    let key = match want_key.filter(|k| !k.is_empty()) {
        Some(k) => k,
        None => {
            if clash || family_starters::starter_keys().contains(&fam.key.as_str()) {
                free_key(w)?
            } else {
                fam.key.clone()
            }
        }
    };
    fam.key = key;
    let sizes: Vec<FamilySize> = match fam.sizes.take() {
        Some(list) if !list.is_empty() => list
            .into_iter()
            .map(|s| {
                let mut m = Map::new();
                for (k, v) in &s.values {
                    m.insert(k.clone(), jnum(*v));
                }
                FamilySize { family: fam.key.clone(), name: s.name, values: m }
            })
            .collect(),
        _ => vec![FamilySize { family: fam.key.clone(), name: String::new(), values: values_object(&fam, None) }],
    };
    for s in &sizes {
        let ec = eval_ctx(w)?;
        evaluate_family(&fam, Some(&s.values), &ec.ctx()).map_err(|e: FamErr| JsErr(e.key))?;
    }
    store_family(w, &mut fam, false)?;
    if !cats::is_paper_category(fam.category.as_deref()) {
        for s in &sizes {
            let mut f2 = fam.clone();
            let nm = if s.name.is_empty() { None } else { Some(s.name.as_str()) };
            size_type_for(w, &mut f2, Some(&s.values), nm, None)?;
        }
    }
    Ok(fam)
}

/// `ensureUses(w, recipe)`: the families a file brings with it (`uses`, deepest first, a family file of each):
/// added when the file has none under that key.
fn ensure_uses(w: &mut W, recipe: &J) -> R<()> {
    let list: Vec<J> = recipe.get("uses").and_then(J::as_array).map(|a| a.iter().take(20).cloned().collect()).unwrap_or_default();
    let starters = family_starters::starter_keys();
    for u in list {
        let key = u.get("key").and_then(J::as_str).unwrap_or("").to_string();
        if key.is_empty() || starters.contains(&key.as_str()) {
            continue;
        }
        let have = family_index(w)?.groups.iter().any(|(k, _)| *k == key);
        if have {
            continue;
        }
        let mut u2 = u.clone();
        if let J::Object(m) = &mut u2 {
            m.remove("uses");
        }
        import_one(w, &u2, Some(key))?;
    }
    Ok(())
}

/// `dependentsOf(w, key)`: every family that holds `key` (directly or through another), nearest first.
pub fn dependents_of(w: &mut W, key: &str) -> R<J> {
    let idx = family_index(w)?;
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(key.to_string());
    let mut frontier: Vec<String> = vec![key.to_string()];
    while !frontier.is_empty() {
        let mut next: Vec<String> = Vec::new();
        for (k, g) in &idx.groups {
            if let Some(f) = &g.fam
                && !seen.contains(k)
                && nested_keys(f).iter().any(|n| frontier.contains(n))
            {
                seen.insert(k.clone());
                out.push(k.clone());
                next.push(k.clone());
            }
        }
        frontier = next;
    }
    Ok(J::Array(out.iter().map(|s| jstr(s)).collect()))
}

/// `importFamilies(recipes, { keys })`: several families from one file in one undo step; keys fixed on the
/// first run.
pub fn import_families(w: &mut W, recipes: &[J], keys: &[String]) -> R<J> {
    let mut out: Vec<String> = Vec::new();
    for (i, recipe) in recipes.iter().enumerate() {
        ensure_uses(w, recipe)?;
        let want = keys.get(i).cloned().filter(|k| !k.is_empty());
        let fam = import_one(w, recipe, want)?;
        out.push(fam.key.clone());
    }
    Ok(obj(vec![("id", J::Null), ("ids", J::Array(vec![])), ("keys", J::Array(out.iter().map(|k| jstr(k)).collect()))]))
}

/// `removeFamily(key)`: remove a family nobody uses: its sizes and its group.
pub fn remove_family(w: &mut W, key: &str) -> R<J> {
    let idx = family_index(w)?;
    let Some(g) = idx.groups.iter().find(|(k, _)| k == key).map(|(_, g)| g) else {
        return Err(key_err("fam.err.nofamily"));
    };
    let sizes: Vec<Id> = idx.sizes.iter().filter(|(_, s)| s.family == key).map(|(tid, _)| *tid).collect();
    for tid in &sizes {
        for &id in occ_of(&idx, *tid) {
            if w.line(id)?.is_some() {
                return Err(key_err("fam.err.inuse"));
            }
        }
    }
    for (k, x) in &idx.groups {
        if k != key
            && let Some(f) = &x.fam
            && nested_keys(f).iter().any(|n| n == key)
        {
            return Err(key_err("fam.err.nested"));
        }
    }
    let gid = g.id;
    for tid in sizes {
        drop_type(w, tid)?;
    }
    w.drop_product(&[gid])?;
    forget_family_index(w);
    Ok(obj(vec![("id", J::Null), ("ids", J::Array(vec![]))]))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::draw::editor::Editor;

    fn oracle() -> J {
        serde_json::from_str(include_str!("family_ops_oracle.json")).expect("oracle json")
    }
    fn house() -> Editor {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc"))
            .expect("sample house");
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).expect("open house")
    }
    fn open_text(text: &str) -> Editor {
        Editor::open(Arc::from(text.as_bytes().to_vec().into_boxed_slice()), 7).expect("open model")
    }
    fn same(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Null, J::Null) => true,
            (J::Bool(x), J::Bool(y)) => x == y,
            (J::Number(x), J::Number(y)) => {
                let x = x.as_f64().unwrap_or(f64::NAN);
                let y = y.as_f64().unwrap_or(f64::NAN);
                x == y || (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
            }
            (J::String(x), J::String(y)) => x == y || (y.contains('.') && crate::draw::tr::has(y) && *x == t0(y)),
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
            _ => false,
        }
    }
    fn assert_same(name: &str, got: &J, want: &J) {
        assert!(same(got, want), "{name}:\n got {got}\nwant {want}");
    }
    fn proj_families(v: &J) -> J {
        let arr = v.as_array().cloned().unwrap_or_default();
        J::Array(
            arr.iter()
                .map(|f| {
                    let get = |k: &str| f.get(k).cloned().unwrap_or(J::Null);
                    json!({
                        "key": get("key"),
                        "name": get("name"),
                        "kind": get("kind"),
                        "category": get("category"),
                        "host": get("host"),
                        "source": get("source"),
                        "editable": get("editable"),
                        "broken": get("broken"),
                        "how": get("how"),
                        "count": get("count"),
                        "sizes": f.get("sizes").and_then(J::as_array).map(|a| a.iter().map(|s| json!({
                            "name": s.get("name").cloned().unwrap_or(J::Null),
                            "count": s.get("count").cloned().unwrap_or(J::Null),
                            "legacy": s.get("legacy").cloned().unwrap_or(J::Null),
                            "values": s.get("values").cloned().unwrap_or(J::Null),
                        })).collect::<Vec<J>>()).unwrap_or_default(),
                    })
                })
                .collect(),
        )
    }
    fn find_size_guid(w: &mut W<'_>, family: &str, size: Option<&str>) -> R<String> {
        let fams = read_families(w)?;
        let arr = fams.as_array().cloned().unwrap_or_default();
        let f = arr.iter().find(|x| x.get("key").and_then(J::as_str) == Some(family)).cloned();
        let s = f
            .and_then(|f| {
                let ss = f.get("sizes")?.as_array()?.clone();
                match size {
                    Some(name) => ss.into_iter().find(|s| s.get("name").and_then(J::as_str) == Some(name)),
                    None => ss.into_iter().next(),
                }
            })
            .ok_or_else(|| key_err("test.err.nosize"))?;
        Ok(s.get("guid").and_then(J::as_str).unwrap_or("").to_string())
    }
    fn normalize(r: J) -> J {
        if let J::Object(o) = &r {
            if o.contains_key("format") {
                return r;
            }
            let mut m = Map::new();
            for k in ["id", "ids", "key", "keys", "typeId", "typeGuid"] {
                if let Some(v) = o.get(k) {
                    m.insert(k.to_string(), v.clone());
                }
            }
            if m.contains_key("typeId") {
                m.insert("typeId".into(), J::from(0));
                m.insert("typeGuid".into(), jstr(""));
            }
            return J::Object(m);
        }
        r
    }
    fn run_step(w: &mut W<'_>, s: &J) -> R<J> {
        let op = s.get("op").and_then(J::as_str).unwrap_or("");
        match op {
            "newSize" => {
                let r = new_size(w, s.get("key").and_then(J::as_str).unwrap_or(""), s.get("opts").unwrap_or(&J::Null))?;
                Ok(normalize(r))
            }
            "renameSizeOf" => {
                let guid = find_size_guid(w, s.get("family").and_then(J::as_str).unwrap_or(""), s.get("size").and_then(J::as_str))?;
                let r = rename_size(w, &guid, s.get("to").and_then(J::as_str).unwrap_or(""))?;
                Ok(normalize(r))
            }
            "renameFirstSizeOf" => {
                let guid = find_size_guid(w, s.get("family").and_then(J::as_str).unwrap_or(""), None)?;
                let r = rename_size(w, &guid, s.get("to").and_then(J::as_str).unwrap_or(""))?;
                Ok(normalize(r))
            }
            "renameSizeGuid" => {
                let r = rename_size(w, s.get("guid").and_then(J::as_str).unwrap_or(""), s.get("name").and_then(J::as_str).unwrap_or(""))?;
                Ok(normalize(r))
            }
            "removeSizeOf" => {
                let guid = find_size_guid(w, s.get("family").and_then(J::as_str).unwrap_or(""), s.get("size").and_then(J::as_str))?;
                let r = remove_sizes(w, &[guid])?;
                Ok(normalize(r))
            }
            "duplicateFamily" => {
                let r = duplicate_family(w, s.get("key").and_then(J::as_str).unwrap_or(""), s.get("opts").unwrap_or(&J::Null))?;
                Ok(normalize(r))
            }
            "newFamily" => {
                let r = new_family(w, s.get("opts").unwrap_or(&J::Null))?;
                Ok(normalize(r))
            }
            "importFamily" => {
                let r = import_family(w, s.get("recipe").unwrap_or(&J::Null), s.get("key").and_then(J::as_str))?;
                Ok(normalize(r))
            }
            "importFamilies" => {
                let recipes: Vec<J> = s.get("recipes").and_then(J::as_array).cloned().unwrap_or_default();
                let keys: Vec<String> = s
                    .get("keys")
                    .and_then(J::as_array)
                    .map(|a| a.iter().map(|k| k.as_str().unwrap_or("").to_string()).collect())
                    .unwrap_or_default();
                let r = import_families(w, &recipes, &keys)?;
                Ok(normalize(r))
            }
            "adoptInto" => {
                let fam = adopt_into(w, s.get("recipe").unwrap_or(&J::Null), s.get("key").and_then(J::as_str).unwrap_or(""))?;
                Ok(fam.to_json())
            }
            "importRecipeInto" => {
                let k = import_recipe_into(w, s.get("recipe").unwrap_or(&J::Null))?;
                Ok(jstr(&k))
            }
            "removeFamily" => {
                let r = remove_family(w, s.get("key").and_then(J::as_str).unwrap_or(""))?;
                Ok(normalize(r))
            }
            "dependentsOf" => dependents_of(w, s.get("key").and_then(J::as_str).unwrap_or("")),
            other => panic!("unknown op {other}"),
        }
    }
    fn run_session(ed: &mut Editor, steps: &[J]) -> (Vec<J>, HashMap<usize, String>) {
        let mut w = W::new(&mut ed.api).expect("writer");
        w.begin();
        let mut results: Vec<J> = Vec::new();
        let mut errors: HashMap<usize, String> = HashMap::new();
        for (i, s) in steps.iter().enumerate() {
            match run_step(&mut w, s) {
                Ok(r) => results.push(r),
                Err(e) => {
                    errors.insert(i, e.0.clone());
                    results.push(J::Null);
                }
            }
        }
        (results, errors)
    }
    fn error_map(v: &J) -> HashMap<usize, String> {
        let mut m = HashMap::new();
        if let Some(a) = v.as_array() {
            for e in a {
                m.insert(e["step"].as_u64().unwrap_or(0) as usize, e["error"].as_str().unwrap_or("").to_string());
            }
        }
        m
    }

    #[test]
    fn family_ops_pure_match_the_js_oracle() {
        let o = oracle();
        for c in o["blankRecipe"].as_array().unwrap() {
            let got = blank_recipe(&c["args"]).expect("blank recipe");
            assert_same(&format!("blankRecipe {}", c["args"]), &got, &c["out"]);
        }
        for c in o["readFamilyLibrary"].as_array().unwrap() {
            let got = read_family_library(&c["input"]);
            assert_same("readFamilyLibrary", &got, &c["out"]);
        }
    }

    #[test]
    fn family_ops_read_matches_the_js_oracle_on_the_house() {
        let o = oracle();
        let mut ed = house();
        let mut w = W::new(&mut ed.api).expect("writer");
        w.begin();
        let h = &o["house"];
        assert_same("readFamilies", &read_families(&mut w).unwrap(), &h["readFamilies"]);
        assert_same("openingFamilies door", &opening_families(&mut w, "door").unwrap(), &h["openingDoors"]);
        assert_same("openingFamilies window", &opening_families(&mut w, "window").unwrap(), &h["openingWindows"]);
        assert_same("unhostedFamilies", &unhosted_families(&mut w).unwrap(), &h["unhosted"]);
        assert_same("familyLibrary", &family_library(&mut w, "").unwrap(), &h["familyLibrary"]);
        let ff = family_file(&mut w, "door-single").unwrap().unwrap_or(J::Null);
        assert_same("familyFile door-single", &ff, &h["familyFileDoor"]);
    }

    #[test]
    fn family_ops_read_matches_the_js_oracle_on_the_node_model() {
        let o = oracle();
        let model = &o["model"];
        let mut ed = open_text(model["ifc"].as_str().unwrap_or(""));
        let mut w = W::new(&mut ed.api).expect("writer");
        w.begin();
        let st = &model["state"];
        assert_same("readFamilies", &read_families(&mut w).unwrap(), &model["readFamilies"]);
        assert_same("openingFamilies door", &opening_families(&mut w, "door").unwrap(), &st["openingDoors"]);
        assert_same("openingFamilies window", &opening_families(&mut w, "window").unwrap(), &st["openingWindows"]);
        assert_same("unhostedFamilies", &unhosted_families(&mut w).unwrap(), &st["unhosted"]);
        assert_same("familyLibrary", &family_library(&mut w, "Project library").unwrap(), &st["familyLibrary"]);
        for (field, key) in [
            ("familyFileProj", "fam-proj1"),
            ("familyFileWin", "fam-winproj1"),
            ("familyFileTag", "fam-tagproj1"),
            ("familyFileTable", "fam-table"),
            ("familyFileUsed", "fam-usec1"),
        ] {
            let got = family_file(&mut w, key).unwrap().unwrap_or(J::Null);
            assert_same(field, &got, &st[field]);
        }
        assert_same("readFamilyElements", &read_family_elements(&mut w).unwrap(), &st["elements"]);
    }

    #[test]
    fn family_ops_operations_match_the_js_oracle() {
        let o = oracle();
        // the house session: newSize / renameSize / removeSizes, duplicate/new/import/adopt/importRecipeInto,
        // dependentsOf, removeFamily refusals and the state they leave
        let steps = o["houseOps"]["steps"].as_array().cloned().unwrap_or_default();
        let mut ed = house();
        let (results, errors) = run_session(&mut ed, &steps);
        assert_same("house results", &J::Array(results), &o["houseOps"]["run"]["results"]);
        assert_eq!(errors, error_map(&o["houseOps"]["run"]["errors"]), "house step errors");
        let st = &o["houseOps"]["state"];
        let mut w = W::new(&mut ed.api).expect("writer");
        w.begin();
        assert_same("house families", &proj_families(&read_families(&mut w).unwrap()), &st["families"]);
        assert_same("house openingDoors", &opening_families(&mut w, "door").unwrap(), &st["openingDoors"]);
        assert_same("house openingWindows", &opening_families(&mut w, "window").unwrap(), &st["openingWindows"]);
        assert_same("house unhosted", &unhosted_families(&mut w).unwrap(), &st["unhosted"]);
        assert_same("house familyLibrary", &family_library(&mut w, "House library").unwrap(), &st["familyLibrary"]);
        for (field, key) in [
            ("familyFileTag", "fam-tag1"),
            ("familyFileWin", "fam-win1"),
            ("familyFileOffice", "fam-office1"),
            ("familyFileOuter", "fam-outer1"),
        ] {
            let got = family_file(&mut w, key).unwrap().unwrap_or(J::Null);
            assert_same(field, &got, &st[field]);
        }
        // the model session: used sizes and families refused, an unused size removed and a new one made
        let msteps = o["model"]["opsList"].as_array().cloned().unwrap_or_default();
        let mut med = open_text(o["model"]["ifc"].as_str().unwrap_or(""));
        let (mresults, merrors) = run_session(&mut med, &msteps);
        assert_same("model results", &J::Array(mresults), &o["model"]["ops"]["results"]);
        assert_eq!(merrors, error_map(&o["model"]["ops"]["errors"]), "model step errors");
        let mut mw = W::new(&mut med.api).expect("writer");
        mw.begin();
        assert_same("model post families", &proj_families(&read_families(&mut mw).unwrap()), &o["model"]["post"]["families"]);
        assert_same("model post library", &family_library(&mut mw, "Project library").unwrap(), &o["model"]["post"]["familyLibrary"]);
    }
}

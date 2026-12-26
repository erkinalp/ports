//! family-categories.js — DC.123: the built-in category list of BimCraft families (the JavaScript 0.16.0
//! `app/family-categories.js` and its data table `app/family-categories-data.js`). The list is data: 27 rows, each
//! with its IFC class and predefined type, the older family `kind`, the default `hosting`, plan/section flags, the
//! matching Library category and an optional mounting `height`.
//!
//! Ported here: the table and every helper — `isCategory`, `categoryOf`, `categoryKeyOf`, `categoryFor`,
//! `categoryClasses`, `hostingOf`, `isPaperCategory`, `GENERIC`, `HOSTINGS`, `CATEGORY_KEYS`, `applyCategory`,
//! `groupByCategory`, `filterByCategory` and `familyScheduleRows` (BIM-002).

use serde_json::{Map, Value as J};

/// One row of the built-in category list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Category {
    pub key: &'static str,
    pub name: &'static str,
    pub ifc_class: &'static str,
    pub ifc_predefined: Option<&'static str>,
    pub kind: &'static str,
    pub hosting: &'static str,
    pub prefer: Option<&'static str>,
    pub height: Option<f64>,
    pub plan: Option<&'static str>,
    pub section: Option<bool>,
    pub library: Option<&'static str>,
}

/// `GENERIC`
pub const GENERIC: &str = "generic";
/// `HOSTINGS`
pub const HOSTINGS: [&str; 5] = ["wall", "face", "level", "vertical", "free"];
/// `PAPER_CATEGORIES`
pub const PAPER_CATEGORIES: [&str; 3] = ["annotation_head", "annotation_tag", "annotation_symbol"];

/// `CATEGORIES` (in the list's order).
pub const CATEGORIES: &[Category] = &[
    Category {
        key: "generic",
        name: "famcat.generic",
        ifc_class: "IfcBuildingElementProxy",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("other/other"),
    },
    Category {
        key: "door",
        name: "famcat.door",
        ifc_class: "IfcDoor",
        ifc_predefined: Some("DOOR"),
        kind: "door",
        hosting: "wall",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("openings/doors"),
    },
    Category {
        key: "window",
        name: "famcat.window",
        ifc_class: "IfcWindow",
        ifc_predefined: Some("WINDOW"),
        kind: "window",
        hosting: "wall",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("openings/windows"),
    },
    Category {
        key: "furniture",
        name: "famcat.furniture",
        ifc_class: "IfcFurniture",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "furniture",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("furniture/other"),
    },
    Category {
        key: "casework",
        name: "famcat.casework",
        ifc_class: "IfcFurniture",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "furniture",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("casework/base"),
    },
    Category {
        key: "appliance",
        name: "famcat.appliance",
        ifc_class: "IfcElectricAppliance",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "furniture",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("appliances/residential"),
    },
    Category {
        key: "plumbing_fixture",
        name: "famcat.plumbing_fixture",
        ifc_class: "IfcSanitaryTerminal",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "fixture",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("plumbing/fixtures"),
    },
    Category {
        key: "plumbing_equipment",
        name: "famcat.plumbing_equipment",
        ifc_class: "IfcPump",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("plumbing/equipment"),
    },
    Category {
        key: "lighting",
        name: "famcat.lighting",
        ifc_class: "IfcLightFixture",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "face",
        prefer: Some("ceiling"),
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("fixtures/lighting"),
    },
    Category {
        key: "electrical_equipment",
        name: "famcat.electrical_equipment",
        ifc_class: "IfcElectricDistributionBoard",
        ifc_predefined: Some("DISTRIBUTIONBOARD"),
        kind: "generic",
        hosting: "vertical",
        prefer: None,
        height: Some(1500.0),
        plan: Some("cut"),
        section: Some(true),
        library: Some("electrical/equipment"),
    },
    Category {
        key: "electrical_fixture",
        name: "famcat.electrical_fixture",
        ifc_class: "IfcOutlet",
        ifc_predefined: Some("POWEROUTLET"),
        kind: "generic",
        hosting: "vertical",
        prefer: None,
        height: Some(400.0),
        plan: Some("cut"),
        section: Some(true),
        library: Some("electrical/fixtures"),
    },
    Category {
        key: "fire_alarm",
        name: "famcat.fire_alarm",
        ifc_class: "IfcAlarm",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "vertical",
        prefer: None,
        height: Some(1200.0),
        plan: Some("cut"),
        section: Some(true),
        library: Some("electrical/equipment"),
    },
    Category {
        key: "sprinkler",
        name: "famcat.sprinkler",
        ifc_class: "IfcFireSuppressionTerminal",
        ifc_predefined: Some("SPRINKLER"),
        kind: "generic",
        hosting: "face",
        prefer: Some("ceiling"),
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("plumbing/equipment"),
    },
    Category {
        key: "air_terminal",
        name: "famcat.air_terminal",
        ifc_class: "IfcAirTerminal",
        ifc_predefined: Some("DIFFUSER"),
        kind: "generic",
        hosting: "face",
        prefer: Some("ceiling"),
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("mechanical/parts"),
    },
    Category {
        key: "mechanical_equipment",
        name: "famcat.mechanical_equipment",
        ifc_class: "IfcUnitaryEquipment",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("mechanical/equipment"),
    },
    Category {
        key: "structural_column",
        name: "famcat.structural_column",
        ifc_class: "IfcColumn",
        ifc_predefined: Some("COLUMN"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("structural/steel"),
    },
    Category {
        key: "structural_framing",
        name: "famcat.structural_framing",
        ifc_class: "IfcBeam",
        ifc_predefined: Some("BEAM"),
        kind: "generic",
        hosting: "free",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("structural/steel"),
    },
    Category {
        key: "structural_brace",
        name: "famcat.structural_brace",
        ifc_class: "IfcMember",
        ifc_predefined: Some("BRACE"),
        kind: "generic",
        hosting: "free",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("structural/steel"),
    },
    Category {
        key: "structural_foundation",
        name: "famcat.structural_foundation",
        ifc_class: "IfcFooting",
        ifc_predefined: Some("PAD_FOOTING"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("structural/steel"),
    },
    Category {
        key: "specialty_equipment",
        name: "famcat.specialty_equipment",
        ifc_class: "IfcFurnishingElement",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "furniture",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("other/other"),
    },
    Category {
        key: "signage",
        name: "famcat.signage",
        ifc_class: "IfcSign",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "vertical",
        prefer: None,
        height: Some(1500.0),
        plan: Some("cut"),
        section: Some(true),
        library: Some("symbols/annotation"),
    },
    Category {
        key: "site",
        name: "famcat.site",
        ifc_class: "IfcGeographicElement",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("site/landscape"),
    },
    Category {
        key: "planting",
        name: "famcat.planting",
        ifc_class: "IfcGeographicElement",
        ifc_predefined: Some("VEGETATION"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("site/landscape"),
    },
    Category {
        key: "entourage",
        name: "famcat.entourage",
        ifc_class: "IfcBuildingElementProxy",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(true),
        library: Some("people/entourage"),
    },
    Category {
        key: "annotation_head",
        name: "famcat.annotation_head",
        ifc_class: "IfcBuildingElementProxy",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(false),
        library: Some("other/other"),
    },
    Category {
        key: "annotation_tag",
        name: "famcat.annotation_tag",
        ifc_class: "IfcBuildingElementProxy",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(false),
        library: Some("other/other"),
    },
    Category {
        key: "annotation_symbol",
        name: "famcat.annotation_symbol",
        ifc_class: "IfcBuildingElementProxy",
        ifc_predefined: Some("NOTDEFINED"),
        kind: "generic",
        hosting: "level",
        prefer: None,
        height: None,
        plan: Some("cut"),
        section: Some(false),
        library: Some("symbols/annotation"),
    },
];

/// `CATEGORY_KEYS`
pub fn category_keys() -> Vec<&'static str> {
    CATEGORIES.iter().map(|c| c.key).collect()
}

/// `BY_KEY.get(key)`
fn by_key(key: &str) -> Option<&'static Category> {
    CATEGORIES.iter().find(|c| c.key == key)
}

/// `isCategory(key)`
pub fn is_category(key: &str) -> bool {
    by_key(key).is_some()
}

/// `isPaperCategory(key)` (MW.748)
pub fn is_paper_category(key: Option<&str>) -> bool {
    key.is_some_and(|k| PAPER_CATEGORIES.contains(&k))
}

/// `categoryOf(key)` → the category, else Generic's.
pub fn category_of(key: &str) -> &'static Category {
    by_key(key).or_else(|| by_key(GENERIC)).unwrap_or(&CATEGORIES[0])
}

/// `categoryKeyOf(fam)` from its category and older kind.
pub fn category_key_of(category: Option<&str>, kind: Option<&str>) -> &'static str {
    if let Some(c) = category
        && by_key(c).is_some()
    {
        return by_key(c).map_or(GENERIC, |x| x.key);
    }
    match kind {
        Some("door") => "door",
        Some("window") => "window",
        Some("furniture") => "furniture",
        Some("fixture") => "plumbing_fixture",
        _ => GENERIC,
    }
}

/// `categoryClasses()` → every IFC class the list names, first occurrence order.
pub fn category_classes() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for c in CATEGORIES {
        if !out.contains(&c.ifc_class) {
            out.push(c.ifc_class);
        }
    }
    out
}

/// `categoryKeyOf(fam)` of a recipe object (`fam.category`, else its older `fam.kind`).
pub fn category_key_of_json(fam: Option<&J>) -> &'static str {
    let category = fam.and_then(|f| f.get("category")).and_then(J::as_str);
    let kind = fam.and_then(|f| f.get("kind")).and_then(J::as_str);
    category_key_of(category, kind)
}

/// `applyCategory(recipe, key)`: the recipe with `category`, `kind` and `ifc` set from the category; a hosted
/// (door / window) recipe keeps its wall host, anything else stands free.
pub fn apply_category(recipe: &J, key: &str) -> J {
    let c = category_of(key);
    let mut out = match recipe {
        J::Object(m) => m.clone(),
        _ => Map::new(),
    };
    out.insert("category".into(), J::String(c.key.to_string()));
    out.insert("kind".into(), J::String(c.kind.to_string()));
    let mut ifc = Map::new();
    ifc.insert("class".into(), J::String(c.ifc_class.to_string()));
    if let Some(p) = c.ifc_predefined
        && p != "NOTDEFINED"
    {
        ifc.insert("predefined".into(), J::String(p.to_string()));
    }
    out.insert("ifc".into(), J::Object(ifc));
    if c.hosting == "wall" {
        out.insert("host".into(), J::String("wall".into()));
    } else {
        out.insert("host".into(), J::String("none".into()));
        out.insert("base".into(), J::String(String::new()));
    }
    J::Object(out)
}

/// `groupByCategory(list, keyOf)`: `[{ category, items }]` in the list's order of categories, empty ones left out.
/// `keyOf` names the category key of an item.
pub fn group_by_category<T: Clone>(list: &[T], key_of: impl Fn(&T) -> Option<String>) -> Vec<(&'static Category, Vec<T>)> {
    let mut by: Vec<(&'static Category, Vec<T>)> = Vec::new();
    for x in list {
        let k = key_of(x).unwrap_or_default();
        let c = category_of(&k);
        if let Some(row) = by.iter_mut().find(|(cc, _)| cc.key == c.key) {
            row.1.push(x.clone());
        } else {
            by.push((c, vec![x.clone()]));
        }
    }
    // CATEGORIES.filter(c => map.has(c.key)): the list's own order
    CATEGORIES.iter().filter_map(|c| by.iter().find(|(cc, _)| cc.key == c.key).map(|(_, items)| (c, items.clone()))).collect()
}

/// `filterByCategory(list, keyOf, keys)`: the items whose category is in `keys` (no keys = all).
pub fn filter_by_category<T: Clone>(list: &[T], key_of: impl Fn(&T) -> Option<String>, keys: Option<&[&str]>) -> Vec<T> {
    let Some(keys) = keys.filter(|k| !k.is_empty()) else {
        return list.to_vec();
    };
    list.iter()
        .filter(|x| {
            let k = key_of(x).unwrap_or_default();
            let c = category_of(&k).key;
            keys.contains(&c)
        })
        .cloned()
        .collect()
}

/// What `figuresOf(element)` gives one placed element (`family-cost.js`): priced or not, its cents and quantities.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ScheduleFigures {
    pub priced: bool,
    pub cents: f64,
    pub qty: Vec<(String, f64)>,
}

fn js_text(v: Option<&J>) -> String {
    match v {
        None => "undefined".into(),
        Some(J::Null) => "null".into(),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Number(n)) => crate::js::num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::String(s)) => s.clone(),
        Some(J::Array(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { js_text(Some(x)) }).collect::<Vec<_>>().join(","),
        Some(J::Object(_)) => "[object Object]".into(),
    }
}

/// `familyScheduleRows(elements, familyOf, figuresOf)`: the placed elements counted per category, family and size.
/// `family_of(key)` → the recipe (or none); `figures_of(element)` → the per-element cost figures when counted.
pub fn family_schedule_rows(
    elements: &[J],
    family_of: impl Fn(&str) -> Option<J>,
    figures_of: Option<&dyn Fn(&J) -> Option<ScheduleFigures>>,
) -> Vec<J> {
    struct Row {
        category: &'static str,
        key: String,
        family: String,
        size: String,
        count: usize,
        qty: Option<Vec<(String, f64)>>,
        cents: f64,
        unpriced: usize,
    }
    let mut rows: Vec<(String, Row)> = Vec::new();
    for e in elements {
        let ekey = js_text(e.get("family"));
        let fam = family_of(&ekey);
        let cat = category_key_of_json(fam.as_ref());
        let sz = match e.get("size") {
            None | Some(J::Null) | Some(J::Bool(false)) => String::new(),
            Some(J::String(s)) if s.is_empty() => String::new(),
            Some(J::Number(n)) if n.as_f64().is_none_or(|x| x == 0.0 || x.is_nan()) => String::new(),
            Some(v) => js_text(Some(v)),
        };
        let id = format!("{}\u{1}{}\u{1}{}", cat, ekey, sz);
        let fname = fam
            .as_ref()
            .and_then(|f| f.get("name"))
            .filter(|n| match n {
                J::Null | J::Bool(false) => false,
                J::Number(x) => x.as_f64().unwrap_or(0.0) != 0.0,
                J::String(s) => !s.is_empty(),
                _ => true,
            })
            .map(|n| js_text(Some(n)))
            .unwrap_or_else(|| ekey.clone());
        if !rows.iter().any(|(k, _)| *k == id) {
            rows.push((
                id.clone(),
                Row {
                    category: cat,
                    key: ekey.clone(),
                    family: fname,
                    size: sz.clone(),
                    count: 0,
                    qty: figures_of.map(|_| Vec::new()),
                    cents: 0.0,
                    unpriced: 0,
                },
            ));
        }
        let Some((_, row)) = rows.iter_mut().find(|(k, _)| *k == id) else { continue };
        row.count += 1;
        let Some(figures_of) = figures_of else { continue };
        let f = figures_of(e);
        let priced = f.as_ref().is_some_and(|x| x.priced);
        if priced {
            row.cents += f.as_ref().map_or(0.0, |x| x.cents);
        } else {
            row.unpriced += 1;
        }
        if let (Some(qty), Some(f)) = (row.qty.as_mut(), f.as_ref()) {
            for (u, q) in &f.qty {
                if let Some(slot) = qty.iter_mut().find(|(k, _)| k == u) {
                    slot.1 += *q;
                } else {
                    qty.push((u.clone(), *q));
                }
            }
        }
    }
    let order = |k: &str| CATEGORIES.iter().position(|c| c.key == k).unwrap_or(usize::MAX);
    rows.sort_by(|a, b| {
        order(a.1.category)
            .cmp(&order(b.1.category))
            .then_with(|| crate::js::locale_cmp_plain(&a.1.family, &b.1.family))
            .then_with(|| crate::js::locale_cmp_plain(&a.1.size, &b.1.size))
    });
    rows.into_iter()
        .map(|(_, r)| {
            let mut m = Map::new();
            m.insert("category".into(), J::String(r.category.to_string()));
            m.insert("key".into(), J::String(r.key));
            m.insert("family".into(), J::String(r.family));
            m.insert("size".into(), J::String(r.size));
            m.insert("count".into(), J::from(r.count));
            if let Some(qty) = r.qty {
                let mut qm = Map::new();
                for (u, q) in qty {
                    qm.insert(u, crate::js::jn(q));
                }
                m.insert("qty".into(), J::Object(qm));
                m.insert("cents".into(), crate::js::jn(r.cents));
                m.insert("unpriced".into(), J::from(r.unpriced));
            }
            J::Object(m)
        })
        .collect()
}

/// `hostingOf(fam)` = a hosted wall family; the recipe's own hosting when it is not `wall`; else its category's
/// (`wall` on a family not hosted in one reads as `level`).
pub fn hosting_of(host: Option<&str>, hosting: Option<&str>, category: Option<&str>, kind: Option<&str>) -> &'static str {
    if host == Some("wall") {
        return "wall";
    }
    if let Some(h) = hosting
        && HOSTINGS.contains(&h)
        && h != "wall"
    {
        return HOSTINGS.iter().find(|x| **x == h).copied().unwrap_or("level");
    }
    let h = category_of(category_key_of(category, kind)).hosting;
    if h == "wall" { "level" } else { HOSTINGS.iter().find(|x| **x == h).copied().unwrap_or("level") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_table_from_the_js() {
        // Node oracle: app/family-categories.js at bimcraft-v0.16.0.
        assert_eq!(CATEGORIES.len(), 27);
        assert_eq!(category_keys().first().copied(), Some("generic"));
        assert_eq!(category_keys().last().copied(), Some("annotation_symbol"));
        let g = category_of("nope");
        assert_eq!(
            (g.key, g.ifc_class, g.ifc_predefined, g.kind, g.hosting),
            ("generic", "IfcBuildingElementProxy", Some("NOTDEFINED"), "generic", "level")
        );
        let door = category_of("door");
        assert_eq!(
            (door.key, door.ifc_class, door.ifc_predefined, door.kind, door.hosting),
            ("door", "IfcDoor", Some("DOOR"), "door", "wall")
        );
        let wc = category_of("plumbing_fixture");
        assert_eq!((wc.ifc_class, wc.kind), ("IfcSanitaryTerminal", "fixture"));
        assert!(is_category("casework") && !is_category("nope") && !is_category("Generic"));
        assert!(
            is_paper_category(Some("annotation_head"))
                && is_paper_category(Some("annotation_symbol"))
                && !is_paper_category(Some("door"))
                && !is_paper_category(None)
        );
        assert_eq!(
            category_classes(),
            [
                "IfcBuildingElementProxy",
                "IfcDoor",
                "IfcWindow",
                "IfcFurniture",
                "IfcElectricAppliance",
                "IfcSanitaryTerminal",
                "IfcPump",
                "IfcLightFixture",
                "IfcElectricDistributionBoard",
                "IfcOutlet",
                "IfcAlarm",
                "IfcFireSuppressionTerminal",
                "IfcAirTerminal",
                "IfcUnitaryEquipment",
                "IfcColumn",
                "IfcBeam",
                "IfcMember",
                "IfcFooting",
                "IfcFurnishingElement",
                "IfcSign",
                "IfcGeographicElement"
            ]
        );
        assert_eq!(category_key_of(Some("door"), Some("window")), "door");
        assert_eq!(category_key_of(Some("nope"), Some("fixture")), "plumbing_fixture");
        assert_eq!(category_key_of(None, Some("window")), "window");
        assert_eq!(category_key_of(Some("nope"), None), "generic");
        assert_eq!(hosting_of(Some("wall"), None, None, None), "wall");
        assert_eq!(hosting_of(Some("none"), Some("face"), None, None), "face");
        assert_eq!(hosting_of(Some("none"), Some("wall"), Some("door"), Some("generic")), "level");
        assert_eq!(hosting_of(None, None, Some("plumbing_fixture"), None), "level");
        assert_eq!(hosting_of(None, None, Some("door"), None), "level");
        let height = category_of("lighting");
        assert_eq!(
            (height.ifc_class, height.prefer, height.plan, height.section, height.library),
            ("IfcLightFixture", Some("ceiling"), Some("cut"), Some(true), Some("fixtures/lighting"))
        );
        let col = category_of("structural_column");
        assert_eq!((col.ifc_class, col.ifc_predefined), ("IfcColumn", Some("COLUMN")));
    }
}

#[cfg(test)]
mod write_tests {
    use super::*;
    use serde_json::{Value as J, json};

    fn same(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Null, J::Null) => true,
            (J::Bool(x), J::Bool(y)) => x == y,
            (J::Number(x), J::Number(y)) => {
                let x = x.as_f64().unwrap_or(f64::NAN);
                let y = y.as_f64().unwrap_or(f64::NAN);
                x == y || (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
            }
            (J::String(x), J::String(y)) => x == y,
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
            _ => false,
        }
    }
    fn check(name: &str, got: &J, want: &J) {
        if !same(got, want) {
            panic!("{name}\n got: {got}\nwant: {want}");
        }
    }
    fn oracle() -> J {
        serde_json::from_str(include_str!("family_write_oracle.json")).expect("oracle")
    }

    #[test]
    fn category_helpers_match_the_js_oracle() {
        let o = oracle();
        for c in o["apply"].as_array().unwrap() {
            let got = apply_category(&c["recipe"], c["key"].as_str().unwrap());
            check(&format!("apply {:?}", c["key"]), &got, &c["out"]);
        }
        let list: Vec<J> = vec![
            json!({"category": "door", "id": 1}),
            json!({"category": "nope", "id": 2}),
            json!({"category": "window", "id": 3}),
            json!({"category": "door", "id": 4}),
        ];
        let key_of = |x: &J| x.get("category").and_then(|v| v.as_str()).map(str::to_string);
        let grouped: Vec<J> =
            group_by_category(&list, key_of).into_iter().map(|(c, items)| json!({"key": c.key, "items": items})).collect();
        check("group", &J::Array(grouped), &o["group"]);
        for (i, c) in o["filter"].as_array().unwrap().iter().enumerate() {
            let keys: Vec<String> = c["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()).collect();
            let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
            let got = filter_by_category(&list, key_of, Some(&refs));
            check(&format!("filter {i}"), &J::Array(got), &c["out"]);
        }
        // familyScheduleRows
        let fams = o["schedule"][0]["families"].clone();
        for c in o["schedule"].as_array().unwrap() {
            let els = c["elements"].as_array().unwrap().clone();
            let f = fams.clone();
            let family_of = move |k: &str| f.get(k).cloned();
            let with_figures = c["name"].as_str() == Some("figures");
            let figures = |e: &J| -> Option<ScheduleFigures> {
                match e.get("size").and_then(J::as_str) {
                    Some("A") => Some(ScheduleFigures { priced: false, cents: 0.0, qty: vec![] }),
                    _ => Some(ScheduleFigures { priced: true, cents: 250.0, qty: vec![("ea".into(), 1.0), ("m2".into(), 0.5)] }),
                }
            };
            let rows = family_schedule_rows(&els, family_of, if with_figures { Some(&figures) } else { None });
            check(&format!("schedule {:?}", c["name"]), &J::Array(rows), &c["out"]);
        }
    }
}

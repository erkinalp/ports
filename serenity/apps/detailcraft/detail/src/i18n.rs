//! i18n.js `t()` over DetailCraft 0.5's own English catalog (`apps/detailcraft/detail/lang/en.json`, the frozen
//! `dev/lang/en.json`, unchanged): `{name}` fills (cc-civil's `fill`, the same rules), plural objects chosen by the
//! fill `n` ("=n" exactly, then the English CLDR category, then "other"); a key the catalog lacks comes back as the
//! key itself, as i18n.js does.

pub use cc_civil::i18n::{F, fill};
use serde_json::Value;

/// The es-MX draft catalog (shipped as draft; English is the fallback).
pub static ES_MX: &str = include_str!("../lang/es-MX.json");

/// DetailCraft 0.5's catalogs (en + the es-MX draft, unchanged): the language now ([`cc_lang::locale`]), then English.
pub static CATALOG: cc_lang::Catalog = cc_lang::Catalog::new(include_str!("../lang/en.json"), ES_MX);
/// The strings DetailCraft 0.12.1's catalogs add to 0.5's (keys and texts unchanged, see ASSETS.md), laid over the
/// frozen 0.5 catalogs at run time.
pub static DC_0121: cc_lang::Catalog = cc_lang::Catalog::new(
    include_str!("../../../../assets/lang/detailcraft/0.12.1/en.json"),
    include_str!("../../../../assets/lang/detailcraft/0.12.1/es-MX.json"),
);
/// The strings DetailCraft 0.14.0's catalogs add to 0.12.1's; laid over in the same way.
pub static DC_0140: cc_lang::Catalog = cc_lang::Catalog::new(
    include_str!("../../../../assets/lang/detailcraft/0.14.0/en.json"),
    include_str!("../../../../assets/lang/detailcraft/0.14.0/es-MX.json"),
);
/// The strings DetailCraft 0.16.0's catalogs add to or change from 0.14.0's; laid over in the same way.
pub static DC_0160: cc_lang::Catalog = cc_lang::Catalog::new(
    include_str!("../../../../assets/lang/detailcraft/0.16.0/en.json"),
    include_str!("../../../../assets/lang/detailcraft/0.16.0/es-MX.json"),
);

/// A key the 0.5 catalog lacks: 0.14.0's additions first, then 0.12.1's, each in the language now (es-MX, then English).
fn later(key: &str) -> Option<&'static serde_json::Value> {
    let es = cc_lang::locale() == cc_lang::Locale::EsMx;
    let pick = |c: &'static cc_lang::Catalog| -> Option<&'static serde_json::Value> {
        if es { c.es().get(key).or_else(|| c.en().get(key)) } else { c.en().get(key) }
    };
    pick(&DC_0160).or_else(|| pick(&DC_0140)).or_else(|| pick(&DC_0121))
}

fn text_of(v: &F) -> String {
    match v {
        F::N(x) => crate::js::num_to_string(*x),
        F::S(s) => s.clone(),
    }
}

/// English CLDR plural category (`Intl.PluralRules('en')`): "one" for exactly ±1.
fn plural_en(n: f64) -> &'static str {
    if n.abs() == 1.0 { "one" } else { "other" }
}

fn choose_plural<'a>(forms: &'a serde_json::Map<String, Value>, n: Option<&F>) -> Option<&'a str> {
    if let Some(n) = n
        && let Some(Value::String(s)) = forms.get(&format!("={}", text_of(n)))
    {
        return Some(s);
    }
    let cat = match n {
        None => "other",
        Some(F::N(x)) if x.is_finite() => plural_en(*x),
        Some(F::N(_)) => "other",
        Some(F::S(s)) => {
            let x = crate::js::str_to_number(s);
            if x.is_finite() { plural_en(x) } else { "other" }
        }
    };
    match forms.get(cat) {
        Some(Value::String(s)) => Some(s),
        _ => forms.get("other").and_then(Value::as_str),
    }
}

/// `t(key, vars)`.
pub fn t(key: &str, vars: &[(&str, F)]) -> String {
    match later(key).or_else(|| CATALOG.get(key)) {
        None => key.to_string(),
        Some(Value::String(s)) => fill(s, vars),
        Some(Value::Object(forms)) => {
            let n = vars.iter().find(|(k, _)| *k == "n").map(|(_, v)| v);
            match choose_plural(forms, n) {
                Some(s) => fill(s, vars),
                None => key.to_string(),
            }
        }
        // a value that is neither text nor plural forms: `fill(text ?? key)` of its String()
        Some(v) => fill(&crate::js::to_js_string(v), vars),
    }
}

/// `t(key)` without fills.
pub fn t0(key: &str) -> String {
    t(key, &[])
}

/// `has(key)`.
pub fn has(key: &str) -> bool {
    CATALOG.has(key) || later(key).is_some()
}

/// `tr!("key", n = 3, name = s)` → `t("key", &[("n", F::from(3)), ("name", F::from(s))])`.
#[macro_export]
macro_rules! tr {
    ($key:expr) => { $crate::i18n::t($key, &[]) };
    ($key:expr, $($k:ident = $v:expr),+ $(,)?) => {
        $crate::i18n::t($key, &[$((stringify!($k).trim_start_matches("r#"), $crate::i18n::F::from($v))),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strings() {
        assert_eq!(t0("no.such.key"), "no.such.key");
        assert!(has("model.err.not-json"));
        assert!(!ES_MX.is_empty());
        // the release catalogs' additions are laid over the frozen 0.5 words, in en and es-MX
        assert!(has("builtup.err.field"));
        assert!(has("app.export.cutdxf.done"));
        // the 0.14.0 overlay carries every key the 0.14 catalog adds to 0.5, and changed older keys win
        assert_eq!(t0("xf.move.cancel"), "Move canceled.");
        assert_eq!(t0("app.export.cutdxf.none"), "There are no plates to cut.");
        // the 0.16.0 overlay carries the weld list's words (weld-list.js 0.16.0)
        assert_eq!(t0("weld.treat.as-welded"), "As welded");
        assert_eq!(t0("weld.col.size"), "Size (mm)");
        assert_eq!(t0("weld.kind.spot"), "Spot");
        cc_lang::with(cc_lang::Locale::EsMx, || {
            assert_eq!(t0("app.export.cutdxf.none"), "No hay placas para cortar.");
            assert_eq!(t0("weld.treat.as-welded"), "Tal como soldada");
            assert_eq!(t0("weld.col.size"), "Tamaño (mm)");
        });
    }
}

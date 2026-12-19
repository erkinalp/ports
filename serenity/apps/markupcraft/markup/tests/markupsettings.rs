//! `SET_DEFAULTS` and `cleanSettings` of markupcraft.js.

use cc_markup::markupsettings::*;
use serde_json::json;

#[test]
fn settings_clean_and_defaults_match_the_js() {
    let units: Vec<String> = vec!["ft-in".into(), "m".into()];
    let methods = cc_markup::arc_tool::ARC_METHODS;
    let d = clean_settings(None, &units, Some("m"), &methods);
    assert_eq!(d["unit"], json!("ft-in"));
    let fallback = clean_settings(Some(&json!({"unit":"yd"})), &units, Some("m"), &methods);
    assert_eq!(fallback["unit"], json!("m"));
    assert_eq!(d["weight"], json!("normal"));
    assert_eq!(d["stamp"], json!(cc_markup::model::STAMPS[0]));
    let v = json!({"markColor":"#ABCDEF","weight":"heavy","pasteAt":"offset","selDrag":"lasso","unit":"m","posUnit":"mm","contrast":"strongest","pageMode":"scroll","arcMethod":"CSA"});
    let c = clean_settings(Some(&v), &units, Some("ft-in"), &methods);
    assert_eq!(c["markColor"], json!("#abcdef"));
    assert_eq!(c["weight"], json!("heavy"));
    assert_eq!(c["selDrag"], json!("lasso"));
    assert_eq!(c["unit"], json!("m"));
    assert_eq!(c["contrast"], json!("strongest"));
    assert_eq!(c["arcMethod"], json!("CSA"));
    let bad = json!({"markColor":"#GGGGGG","weight":"huge","selDrag":"star","unit":"yd","contrast":"max"});
    let b = clean_settings(Some(&bad), &units, Some("ft-in"), &methods);
    assert_eq!(b["markColor"], json!(""));
    assert_eq!(b["weight"], json!("normal"));
    assert_eq!(b["unit"], json!("ft-in"));
    assert_eq!(b["contrast"], json!("normal"));
    assert_eq!(weight_scale("heavy"), 1.5);
    assert!(contrast_css("strongest").contains("contrast(1.8)"));
}

#[test]
fn author_names_are_cleaned_to_eighty_characters() {
    use cc_markup::markupsettings::clean_author_name;
    assert_eq!(clean_author_name("  Ada\u{0}Lovelace  "), "Ada Lovelace");
    assert_eq!(clean_author_name(&"a".repeat(100)).len(), 80);
}

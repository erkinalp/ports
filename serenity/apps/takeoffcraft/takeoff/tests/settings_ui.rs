//! `settings-ui.js`'s pure display choices: lenMode, tempMode, fieldUnit, lenField, lenHint, ftIn and areaShow.

use cc_takeoff::settings_ui::*;
use cc_takeoff::units;

#[test]
fn the_settings_display_choices_follow_the_js() {
    // lenMode: TakeoffCraft's choice, Follow Global's starred metric, else feet-inches
    assert_eq!(len_mode("follow", Some("cm")), "cm");
    assert_eq!(len_mode("follow", Some("ftin")), "ftin");
    assert_eq!(len_mode("follow", None), "ftin");
    assert_eq!(len_mode("mm", Some("m")), "mm");
    assert_eq!(len_mode("bogus", Some("m")), "ftin");
    // tempMode: Follow Global's temperature, else °C when lengths show metric and °F otherwise
    assert_eq!(temp_mode("follow", Some("degf"), "ftin"), "degf");
    assert_eq!(temp_mode("follow", Some("degc"), "ftin"), "degc");
    assert_eq!(temp_mode("follow", None, "m"), "degc");
    assert_eq!(temp_mode("follow", None, "ftin"), "degf");
    assert_eq!(temp_mode("degf", None, "m"), "degf");
    assert_eq!(temp_mode("bogus", Some("degc"), "ftin"), "degf");
    // fieldUnit: the display unit when metric, else the item's own
    assert_eq!(field_unit("cm", "ft"), "cm");
    assert_eq!(field_unit("mm", "ft"), "mm");
    assert_eq!(field_unit("ftin", "m"), "m");
    assert_eq!(field_unit("ftin", "ft"), "ft");
    // lenField: feet-inches to the picked fraction, metric as plain numbers
    assert_eq!(len_field(1.0, "ft", 16.0), units::format_ft_in(1.0, 16.0));
    assert_eq!(len_field(1.0, "m", 16.0), "0.305 m");
    assert_eq!(len_field(1.0, "cm", 16.0), "30.5 cm");
    assert_eq!(len_field(1.0, "mm", 16.0), "305 mm");
    // lenHint
    assert_eq!(len_hint("ft", "height"), Some("9'-0\""));
    assert_eq!(len_hint("ft", "thick"), Some("0'-6\""));
    assert_eq!(len_hint("m", "base"), Some("0 m"));
    assert_eq!(len_hint("cm", "head"), Some("210 cm"));
    assert_eq!(len_hint("mm", "thick"), Some("200 mm"));
    assert_eq!(len_hint("km", "height"), None);
    assert_eq!(len_hint("ft", "width"), None);
    // ftIn: feet-inches or the metric choices; a non-finite length has no text
    assert_eq!(ft_in(1.0, "ftin", 16.0), units::format_ft_in(1.0, 16.0));
    assert_eq!(ft_in(1.0, "cm", 16.0), "30.5 cm");
    assert_eq!(ft_in(1.0, "mm", 16.0), "305 mm");
    assert_eq!(ft_in(f64::NAN, "cm", 16.0), "");
    // areaShow: m² for metric lengths or a metric item, else SF
    assert_eq!(area_show(100.0, "ftin", None), "100.00 SF");
    assert_eq!(area_show(100.0, "ftin", Some("m²")), format!("{} m²", units::fixed(100.0 * units::SQM_PER_SQFT, 2)));
    assert_eq!(area_show(100.0, "cm", Some("ft²")), format!("{} m²", units::fixed(100.0 * units::SQM_PER_SQFT, 2)));
}

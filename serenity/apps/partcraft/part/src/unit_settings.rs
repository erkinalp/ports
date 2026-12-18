//! unit-settings.js — the Settings › General › Units dialog as a pure model: one list per kind with a switch (shown in
//! the unit dropdowns) and a star (the default for new drawings, measures and items), the kind summary, and the reset.
//!
//! The DOM part of `unit-settings.js` (`mountUnitSettings`) draws this; the state it reads and writes is `unit_prefs`
//! (`cc-units`) and `unit_table`. A change is `set_on` / `set_star` / `reset_units` from `unit_prefs`, so this model
//! only lays the preferences out for the dialog: every kind in `KINDS` order, the rows with their names (through the
//! translator, else the mark), whether each is on / starred, the summary counts and the `shell.units.*` keys the host
//! words them with.

use crate::unit_prefs::{Prefs, star_of, units_on};
use crate::unit_table::{Kind, unit_name, units_of};

/// One unit row of the dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitRow {
    pub id: String,
    pub name: String,
    pub mark: String,
    /// the name says less than the mark: the row shows the mark beside it (`name === u.mark ? null : mark`)
    pub show_mark: bool,
    pub on: bool,
    pub star: bool,
    /// `aria-label` / title: `shell.units.show {unit}` / `shell.units.star` / `shell.units.starred {unit}`
    pub focus_on: String,
    pub focus_star: String,
    pub star_key: &'static str,
}

/// One kind (`<details>`) of the dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct KindView {
    /// "length" … (the keys `shell.units.kind.<kind>`)
    pub kind: &'static str,
    pub title_key: String,
    pub rows: Vec<UnitRow>,
    /// how many units are on, and how many the table has
    pub on_count: usize,
    pub total: usize,
    /// the starred unit id and its name, or none
    pub star: Option<String>,
    pub star_name: Option<String>,
    /// the summary key `shell.units.count` with `{on}` and `{n}`
    pub count_key: &'static str,
    /// when no star is set the dialog shows the `shell.units.nostar` hint
    pub show_nostar: bool,
}

/// The dialog's model: one view per kind, in `KINDS` order.
pub fn dialog(prefs: &Prefs, tr: Option<&dyn Fn(&str) -> Option<String>>) -> Vec<KindView> {
    let mut out: Vec<KindView> = Vec::new();
    for kind in Kind::ALL {
        let on = units_on(prefs, kind);
        let star = star_of(prefs, kind).map(str::to_string);
        let units = units_of(kind);
        let rows: Vec<UnitRow> = units
            .iter()
            .map(|u| {
                let name = unit_name(u.id, tr);
                let is_on = on.contains(&u.id);
                let is_star = star.as_deref() == Some(u.id);
                UnitRow {
                    id: u.id.to_string(),
                    name: name.clone(),
                    mark: u.mark.to_string(),
                    show_mark: name != u.mark,
                    on: is_on,
                    star: is_star,
                    focus_on: format!("on:{}", u.id),
                    focus_star: format!("star:{}", u.id),
                    star_key: if is_star { "shell.units.starred" } else { "shell.units.star" },
                }
            })
            .collect();
        let star_name = star.as_deref().map(|id| unit_name(id, tr));
        let show_nostar = star.is_none();
        out.push(KindView {
            kind: kind.as_str(),
            title_key: format!("shell.units.kind.{}", kind.as_str()),
            rows,
            on_count: on.len(),
            total: units.len(),
            star,
            star_name,
            count_key: "shell.units.count",
            show_nostar,
        });
    }
    out
}

/// The unit name the dialog shows (`unitName`): the translated `shell.units.<id>`, else the mark.
pub fn name_of(id: &str, tr: Option<&dyn Fn(&str) -> Option<String>>) -> String {
    unit_name(id, tr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_prefs;
    use crate::unit_table::Kind;

    #[test]
    fn the_dialog_lists_every_kind_with_its_rows_and_switches() {
        let p = Prefs::default();
        let tr = |k: &str| if k == "shell.units.mm" { Some("Millimetres".to_string()) } else { None };
        let d = dialog(&p, Some(&tr));
        assert_eq!(d.len(), Kind::ALL.len());
        let length = d.iter().find(|x| x.kind == "length").cloned().unwrap_or(KindView {
            kind: "",
            title_key: String::new(),
            rows: Vec::new(),
            on_count: 0,
            total: 0,
            star: None,
            star_name: None,
            count_key: "",
            show_nostar: false,
        });
        assert_eq!(length.title_key, "shell.units.kind.length");
        assert_eq!(length.total, 25);
        assert_eq!(length.on_count, 12);
        assert_eq!(length.star, None);
        assert!(length.show_nostar);
        let mm = length.rows.iter().find(|r| r.id == "mm").cloned();
        let Some(mm) = mm else { panic!("mm row") };
        assert_eq!(mm.name, "Millimetres");
        assert_eq!(mm.mark, "mm");
        assert!(mm.show_mark && mm.on && !mm.star);
        assert_eq!((mm.focus_on.as_str(), mm.focus_star.as_str(), mm.star_key), ("on:mm", "star:mm", "shell.units.star"));
        // a row whose name is its mark shows no second mark
        let ft = length.rows.iter().find(|r| r.id == "ft").cloned();
        assert!(ft.is_some_and(|r| r.name == r.mark && !r.show_mark));
        // the star: a starred unit is on, its name is filled, and the hint goes away
        let mut p = Prefs::default();
        unit_prefs::set_star(&mut p, Kind::Length, Some("in"));
        let d = dialog(&p, None);
        let length = d.iter().find(|x| x.kind == "length").cloned().unwrap_or(length.clone());
        assert_eq!(length.star.as_deref(), Some("in"));
        assert_eq!(length.star_name.as_deref(), Some("in"));
        assert!(!length.show_nostar);
        let inch = length.rows.iter().find(|r| r.id == "in").cloned();
        assert!(inch.is_some_and(|r| r.on && r.star && r.star_key == "shell.units.starred"));
        // switching a unit off drops it from the on count and (when it was the star) the star
        let mut p = Prefs::default();
        unit_prefs::set_star(&mut p, Kind::Length, Some("mm"));
        unit_prefs::set_on(&mut p, "mm", false);
        let d = dialog(&p, None);
        let length = d.iter().find(|x| x.kind == "length").cloned().unwrap_or(length);
        assert_eq!(length.on_count, 11);
        assert_eq!(length.star, None);
        assert!(length.rows.iter().any(|r| r.id == "mm" && !r.on));
        assert_eq!(name_of("mm", None), "mm");
    }
}

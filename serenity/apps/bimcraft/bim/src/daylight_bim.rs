//! daylight-bim.js — the average daylight factor of each room and its CSV (0.14.0 `app/daylight-bim.js`). The IFC
//! geometry walk (gatherRooms) waits on the IFC reader; this module is the pure half after the geometry is gathered:
//! rooms and their windows with glazed area and sky angle → reflectances, ADF, band; CSV with the caller's words.

use crate::daylight::{Areas, Reflectance, WindowDf, average_df, band, mean_reflectance};

/// `DEFAULTS` of the daylight inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct DaylightInputs {
    pub t: f64,
    pub glazed_share: f64,
    pub m: f64,
    pub refl: Reflectance,
}

impl Default for DaylightInputs {
    fn default() -> Self {
        DaylightInputs { t: 0.7, glazed_share: 0.75, m: 1.0, refl: Reflectance::default() }
    }
}

/// A window as gatherRooms gives it: glazed area? no — its overall area (m²) and sky angle θ (degrees).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatheredWindow {
    pub id: String,
    pub area: f64,
    pub theta: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatheredRoom {
    pub id: String,
    pub name: String,
    pub long_name: String,
    pub storey: String,
    /// every inside surface A = floor + wall + ceiling (m²)
    pub a: f64,
    pub areas: Areas,
    pub windows: Vec<GatheredWindow>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DaylightWindow {
    pub id: String,
    pub area: f64,
    pub theta: f64,
    pub glazed: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DaylightRoom {
    pub id: String,
    pub name: String,
    pub long_name: String,
    pub storey: String,
    pub a: f64,
    pub areas: Areas,
    pub windows: Vec<DaylightWindow>,
    pub r: f64,
    pub adf: f64,
    pub band: &'static str,
}

/// `daylight(gathered, inputs)` — reflectances, glazed areas, average daylight factor and its band per room.
pub fn daylight(rooms: &[GatheredRoom], inputs: &DaylightInputs) -> Vec<DaylightRoom> {
    rooms
        .iter()
        .map(|room| {
            let r = mean_reflectance(room.areas, inputs.refl);
            let windows: Vec<DaylightWindow> = room
                .windows
                .iter()
                .map(|w| DaylightWindow { id: w.id.clone(), area: w.area, theta: w.theta, glazed: w.area * inputs.glazed_share })
                .collect();
            let for_df: Vec<WindowDf> = windows.iter().map(|w| WindowDf { glazed: w.glazed, theta: w.theta }).collect();
            let adf = average_df(room.a, r, &for_df, inputs.t, inputs.m);
            DaylightRoom {
                id: room.id.clone(),
                name: room.name.clone(),
                long_name: room.long_name.clone(),
                storey: room.storey.clone(),
                a: room.a,
                areas: room.areas,
                windows,
                r,
                adf,
                band: band(adf),
            }
        })
        .collect()
}

/// The words of `daylightCsv`'s heading (the page passes them in the person's language).
#[derive(Debug, Clone, PartialEq)]
pub struct DaylightHead {
    pub room: String,
    pub storey: String,
    pub a: String,
    pub floor: String,
    pub r: String,
    pub windows: String,
    pub glazed: String,
    pub theta: String,
    pub adf: String,
    pub band: String,
    pub inputs: String,
}

impl Default for DaylightHead {
    fn default() -> Self {
        DaylightHead {
            room: "Room".into(),
            storey: "Level".into(),
            a: "Inside surfaces (m²)".into(),
            floor: "Floor (m²)".into(),
            r: "Mean reflectance".into(),
            windows: "Windows".into(),
            glazed: "Glazed area (m²)".into(),
            theta: "Sky angle θ (°)".into(),
            adf: "Average daylight factor (%)".into(),
            band: "Guidance band".into(),
            inputs: "Inputs".into(),
        }
    }
}

fn cell(v: &str) -> String {
    let mut s =
        if v.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) { format!("'{v}") } else { v.to_string() };
    if s.contains(['"', ',', '\r', '\n', ';']) {
        s = format!("\"{}\"", s.replace('"', "\"\""));
    }
    s
}

fn fixed(v: f64, digits: usize) -> String {
    crate::js::to_fixed(v, digits)
}

/// `daylightCsv(rooms, { head, storeyName, inputs, bandName })`: UTF-8 BOM, CRLF rows, guarded cells.
pub fn daylight_csv(
    rooms: &[DaylightRoom],
    head: Option<&DaylightHead>,
    storey_name: &dyn Fn(&str) -> String,
    inputs_json: &str,
    band_name: &dyn Fn(&str) -> String,
) -> String {
    let h = head.cloned().unwrap_or_default();
    let mut rows: Vec<Vec<String>> = vec![vec![
        h.room.clone(),
        h.storey.clone(),
        h.a.clone(),
        h.floor.clone(),
        h.r.clone(),
        h.windows.clone(),
        h.glazed.clone(),
        h.theta.clone(),
        h.adf.clone(),
        h.band.clone(),
    ]];
    for r in rooms {
        let name = [r.name.as_str(), r.long_name.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        let glazed: f64 = r.windows.iter().map(|w| w.glazed).sum();
        rows.push(vec![
            name,
            storey_name(&r.storey),
            fixed(r.a, 2),
            fixed(r.areas.floor, 2),
            fixed(r.r, 3),
            r.windows.len().to_string(),
            fixed(glazed, 2),
            r.windows.iter().map(|w| fixed(w.theta, 1)).collect::<Vec<_>>().join(" "),
            fixed(r.adf, 2),
            band_name(r.band),
        ]);
    }
    rows.push(vec![h.inputs.clone(), inputs_json.to_string()]);
    format!("\u{feff}{}\r\n", rows.iter().map(|r| r.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_and_csv_as_the_js() {
        let g = vec![GatheredRoom {
            id: "r1".into(),
            name: "Living".into(),
            long_name: "Living room".into(),
            storey: "L1".into(),
            a: 100.0,
            areas: Areas { floor: 30.0, wall: 60.0, ceiling: 30.0, glass: 10.0 },
            windows: vec![
                GatheredWindow { id: "w1".into(), area: 4.0, theta: 30.0 },
                GatheredWindow { id: "w2".into(), area: 2.0, theta: 50.0 },
            ],
        }];
        let d = daylight(&g, &DaylightInputs::default());
        assert_eq!(d.len(), 1);
        assert!((d[0].r - 0.4461538461538462).abs() < 1e-12);
        assert!((d[0].adf - 1.4420434397163115).abs() < 1e-12);
        assert_eq!(d[0].band, "low");
        assert_eq!(d[0].windows[0].glazed, 3.0);
        assert_eq!(d[0].windows[1].glazed, 1.5);
        let csv = daylight_csv(&d, None, &|_| String::new(), "{}", &|b| b.to_string());
        assert_eq!(
            csv,
            "\u{feff}Room,Level,Inside surfaces (m²),Floor (m²),Mean reflectance,Windows,Glazed area (m²),Sky angle θ (°),Average daylight factor (%),Guidance band\r\nLiving Living room,,100.00,30.00,0.446,2,4.50,30.0 50.0,1.44,low\r\nInputs,{}\r\n"
        );
        let named = daylight_csv(&d, None, &|s| format!("Level {s}"), "T=0.7", &|b| format!("Band {b}"));
        assert!(named.contains("Level L1") && named.contains("Band low") && named.contains("T=0.7"));
    }
}

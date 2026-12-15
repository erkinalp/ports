//! elec-loads.js — the electrical load of each room (0.12 FX.481; the JavaScript 0.14.0 `app/elec-loads.js`).
//! The model reading of devices/levels is the caller's half (`res-elec`/`model-levels`); this module is the pure
//! allocation: devices' watts into the room they face (wall 60 mm in front) or are over (ceiling), by circuit, plus
//! the outside total. Panels (kind starting `board`) carry no load.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

use crate::js::{locale_cmp, str_num};

/// `inPoly(x, y, p)` — even-odd ray cast, polygon in mm.
pub fn in_poly(x: f64, y: f64, p: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = p.len();
    if n < 2 {
        return false;
    }
    for i in 0..n {
        let Some(a) = p.get(i) else { continue };
        let Some(b) = p.get(if i == 0 { n - 1 } else { i - 1 }) else { continue };
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
    }
    c
}

/// `areaOf(p)` in mm²: absolute shoelace area.
pub fn area_of(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = p.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n)) else { continue };
        s += a[0] * b[1] - b[0] * a[1];
    }
    s.abs() / 2.0
}

/// `cmpTag(a, b)`: prefix letters, then the numeric part, then the rest (natural order).
pub fn cmp_tag(a: &str, b: &str) -> std::cmp::Ordering {
    let rx = regex::Regex::new(r"^([A-Za-z]*)(\d*)(.*)$").ok();
    let split = |s: &str| -> (String, f64, String) {
        if let Some(c) = rx.as_ref().and_then(|r| r.captures(s)) {
            (
                c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default(),
                c.get(2).map(|m| str_num(m.as_str())).unwrap_or(0.0),
                c.get(3).map(|m| m.as_str().to_string()).unwrap_or_default(),
            )
        } else {
            (String::new(), 0.0, s.to_string())
        }
    };
    let (pa, na, sa) = split(a);
    let (pb, nb, sb) = split(b);
    locale_cmp(&pa, &pb).then_with(|| na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal)).then_with(|| locale_cmp(&sa, &sb))
}

/// A room handed in (the open model's or a linked model's): poly in the model's own mm; storey None = any level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoomIn {
    pub name: String,
    pub storey: Option<String>,
    pub poly: Vec<[f64; 2]>,
    pub link_name: String,
}

/// A device/light/panel as `readDevices` gives it, with its mount from the device table ("wall" faces a room).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceIn {
    pub storey: Option<String>,
    pub at: [f64; 2],
    pub angle: f64,
    pub kind: String,
    pub mount: String,
    pub load: f64,
    pub circuit: String,
}

/// The two rows of the 4×4 column-major storey world matrix the allocation uses (identity when absent).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct World {
    pub m0: f64,
    pub m1: f64,
    pub m4: f64,
    pub m5: f64,
    pub m12: f64,
    pub m13: f64,
}

impl Default for World {
    fn default() -> Self {
        World { m0: 1.0, m1: 0.0, m4: 0.0, m5: 1.0, m12: 0.0, m13: 0.0 }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CircuitLoad {
    pub circuit: String,
    pub devices: usize,
    pub watts: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoomLoad {
    pub name: String,
    pub level: String,
    pub link: String,
    pub area_m2: f64,
    pub devices: usize,
    pub watts: f64,
    pub w_per_m2: f64,
    pub by_circuit: Vec<CircuitLoad>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SideLoad {
    pub devices: usize,
    pub watts: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TotalLoad {
    pub devices: usize,
    pub watts: f64,
    pub area_m2: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoadsByRoom {
    pub rooms: Vec<RoomLoad>,
    pub outside: SideLoad,
    pub total: TotalLoad,
}

struct AccRoom {
    name: String,
    level: String,
    link: String,
    storey: Option<String>,
    poly: Vec<[f64; 2]>,
    area_m2: f64,
    devices: usize,
    watts: f64,
    by: BTreeMap<String, CircuitLoad>,
}

/// `loadsByRoom(w, rooms)`: rooms and devices are handed in; levels are (id, name) pairs; worlds map storey id → world.
pub fn loads_by_room(rooms: &[RoomIn], levels: &[(String, String)], devices: &[DeviceIn], worlds: &BTreeMap<String, World>) -> LoadsByRoom {
    let mut out: Vec<AccRoom> = rooms
        .iter()
        .map(|r| AccRoom {
            name: r.name.clone(),
            level: levels.iter().find(|(id, _)| r.storey.as_ref() == Some(id)).map(|(_, n)| n.clone()).unwrap_or_default(),
            link: r.link_name.clone(),
            storey: r.storey.clone(),
            poly: r.poly.clone(),
            area_m2: area_of(&r.poly) / 1e6,
            devices: 0,
            watts: 0.0,
            by: BTreeMap::new(),
        })
        .collect();
    let mut outside = SideLoad::default();
    for d in devices {
        if d.kind.starts_with("board") {
            continue;
        }
        let m = d.storey.as_ref().and_then(|s| worlds.get(s)).copied().unwrap_or_default();
        let on = d.mount == "wall";
        let p = if on { [d.at[0] + d.angle.cos() * 60.0, d.at[1] + d.angle.sin() * 60.0] } else { d.at };
        let x = m.m0 * p[0] + m.m4 * p[1] + m.m12;
        let y = m.m1 * p[0] + m.m5 * p[1] + m.m13;
        let load = if d.load.is_finite() && d.load != 0.0 { d.load } else { 0.0 };
        let room_idx = out.iter().position(|r| (r.storey.is_none() || r.storey == d.storey) && in_poly(x, y, &r.poly));
        if let Some(i) = room_idx {
            if let Some(r) = out.get_mut(i) {
                r.devices += 1;
                r.watts += load;
                let k = d.circuit.clone();
                let c = r.by.entry(k.clone()).or_insert_with(|| CircuitLoad { circuit: k, devices: 0, watts: 0.0 });
                c.devices += 1;
                c.watts += load;
            }
        } else {
            outside.devices += 1;
            outside.watts += load;
        }
    }
    let list: Vec<RoomLoad> = out
        .iter()
        .map(|r| {
            let mut by: Vec<CircuitLoad> = r.by.values().cloned().collect();
            by.sort_by(|a, b| cmp_tag(&a.circuit, &b.circuit));
            RoomLoad {
                name: r.name.clone(),
                level: r.level.clone(),
                link: r.link.clone(),
                area_m2: r.area_m2,
                devices: r.devices,
                watts: r.watts,
                w_per_m2: if r.area_m2 > 0.0 { r.watts / r.area_m2 } else { 0.0 },
                by_circuit: by,
            }
        })
        .collect();
    let total = TotalLoad {
        devices: list.iter().map(|r| r.devices).sum::<usize>() + outside.devices,
        watts: list.iter().map(|r| r.watts).sum::<f64>() + outside.watts,
        area_m2: list.iter().map(|r| r.area_m2).sum(),
    };
    LoadsByRoom { rooms: list, outside, total }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polygons_and_room_loads() {
        let poly = [[0.0, 0.0], [10000.0, 0.0], [10000.0, 10000.0], [0.0, 10000.0]];
        assert!(in_poly(5000.0, 5000.0, &poly));
        assert!(!in_poly(20000.0, 5000.0, &poly));
        assert_eq!(area_of(&poly), 100_000_000.0);
        assert_eq!(cmp_tag("C2", "C10"), std::cmp::Ordering::Less);
        assert_eq!(cmp_tag("C10", "C2"), std::cmp::Ordering::Greater);
        let rooms = vec![RoomIn { name: "Living".into(), storey: Some("L1".into()), poly: poly.to_vec(), link_name: String::new() }];
        let levels = vec![("L1".to_string(), "Level 1".to_string())];
        let devices = vec![
            DeviceIn {
                storey: Some("L1".into()),
                at: [500.0, 0.0],
                angle: std::f64::consts::FRAC_PI_2,
                kind: "socket".into(),
                mount: "wall".into(),
                load: 100.0,
                circuit: "C10".into(),
            },
            DeviceIn {
                storey: Some("L1".into()),
                at: [5000.0, 5000.0],
                angle: 0.0,
                kind: "light".into(),
                mount: "ceiling".into(),
                load: 50.0,
                circuit: "C2".into(),
            },
            DeviceIn {
                storey: Some("L1".into()),
                at: [7000.0, 5000.0],
                angle: 0.0,
                kind: "light".into(),
                mount: "ceiling".into(),
                load: 0.0,
                circuit: "C2".into(),
            },
            DeviceIn {
                storey: Some("L1".into()),
                at: [1000.0, 1000.0],
                angle: 0.0,
                kind: "board".into(),
                mount: "wall".into(),
                load: 900.0,
                circuit: "C1".into(),
            },
            DeviceIn {
                storey: Some("L1".into()),
                at: [20000.0, 20000.0],
                angle: 0.0,
                kind: "light".into(),
                mount: "ceiling".into(),
                load: 10.0,
                circuit: "C1".into(),
            },
        ];
        let loads = loads_by_room(&rooms, &levels, &devices, &BTreeMap::new());
        assert_eq!(loads.rooms.len(), 1);
        let r = &loads.rooms[0];
        assert_eq!((r.name.as_str(), r.level.as_str(), r.area_m2, r.devices, r.watts), ("Living", "Level 1", 100.0, 3, 150.0));
        assert_eq!(r.w_per_m2, 1.5);
        assert_eq!(r.by_circuit.len(), 2);
        assert_eq!((r.by_circuit[0].circuit.as_str(), r.by_circuit[0].devices, r.by_circuit[0].watts), ("C2", 2, 50.0));
        assert_eq!((r.by_circuit[1].circuit.as_str(), r.by_circuit[1].devices, r.by_circuit[1].watts), ("C10", 1, 100.0));
        assert_eq!((loads.outside.devices, loads.outside.watts), (1, 10.0));
        assert_eq!((loads.total.devices, loads.total.watts, loads.total.area_m2), (4, 160.0, 100.0));
        // a linked room's transform moves the device into the polygon
        let mut worlds = BTreeMap::new();
        worlds.insert("L1".to_string(), World { m12: -1500.0, ..World::default() });
        let one = vec![DeviceIn {
            storey: Some("L1".into()),
            at: [100.0, 0.0],
            angle: 0.0,
            kind: "socket".into(),
            mount: "wall".into(),
            load: 5.0,
            circuit: String::new(),
        }];
        let l2 = loads_by_room(&rooms, &levels, &one, &worlds);
        assert_eq!(l2.rooms[0].devices, 0);
        assert_eq!(l2.outside.devices, 1);
    }
}

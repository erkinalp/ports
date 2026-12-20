//! res-elec.js — the electrical device catalogue and `readDevices` (0.12 FX.480 / FX.481; the JavaScript 0.14.0
//! `app/res-elec.js`). DOM-free: the pset `CadCraft_Electrical` on the device element (kind, level, circuit, load,
//! mounting height, wall/side/offset, plan x/y/angle, controls, host link), read from the open model and converted to
//! `elec_loads`' DeviceIn (the wall-facing room allocation).

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::W;
use crate::elec_loads::{DeviceIn, cmp_tag};
use crate::wapi::P;

pub const ELEC_PSET: &str = "CadCraft_Electrical";
const IN: f64 = 25.4;
const D2R: f64 = std::f64::consts::PI / 180.0;

/// One row of the device table: kind, mount, prefix, optional wall height (mm), IFC4 class and IFC2X3 class.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviceKind {
    pub kind: &'static str,
    pub mount: &'static str,
    pub prefix: &'static str,
    pub height_mm: Option<f64>,
    pub ifc4: &'static str,
    pub ifc2: &'static str,
}

const fn d(
    kind: &'static str,
    mount: &'static str,
    prefix: &'static str,
    height_mm: Option<f64>,
    ifc4: &'static str,
    ifc2: &'static str,
) -> DeviceKind {
    DeviceKind { kind, mount, prefix, height_mm, ifc4, ifc2 }
}

/// `DEVICES`: the device kinds; wall devices carry the default height, ceiling devices take the ceiling height.
pub const DEVICES: [DeviceKind; 33] = [
    d("socket", "wall", "R", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("socket.double", "wall", "R", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("socket.earth", "wall", "R", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("socket.3ph", "wall", "R", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("switch", "wall", "S", Some(48.0 * IN), "IFCSWITCHINGDEVICE", "IFCFLOWCONTROLLER"),
    d("switch.2way", "wall", "S", Some(48.0 * IN), "IFCSWITCHINGDEVICE", "IFCFLOWCONTROLLER"),
    d("switch.dimmer", "wall", "S", Some(48.0 * IN), "IFCSWITCHINGDEVICE", "IFCFLOWCONTROLLER"),
    d("pushbutton", "wall", "S", Some(48.0 * IN), "IFCSWITCHINGDEVICE", "IFCFLOWCONTROLLER"),
    d("sensor", "ceiling", "M", None, "IFCSENSOR", "IFCFLOWCONTROLLER"),
    d("luminaire", "ceiling", "L", None, "IFCLIGHTFIXTURE", "IFCFLOWTERMINAL"),
    d("downlight", "ceiling", "L", None, "IFCLIGHTFIXTURE", "IFCFLOWTERMINAL"),
    d("luminaire.linear", "ceiling", "L", None, "IFCLIGHTFIXTURE", "IFCFLOWTERMINAL"),
    d("luminaire.emergency", "ceiling", "L", None, "IFCLIGHTFIXTURE", "IFCFLOWTERMINAL"),
    d("junction", "ceiling", "J", None, "IFCJUNCTIONBOX", "IFCFLOWFITTING"),
    d("appliance", "wall", "R", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("board", "wall", "P", Some(60.0 * IN), "IFCELECTRICDISTRIBUTIONBOARD", "IFCFLOWCONTROLLER"),
    d("socket.data", "wall", "D", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("socket.tel", "wall", "D", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("socket.tv", "wall", "D", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("switch.key", "wall", "S", Some(48.0 * IN), "IFCSWITCHINGDEVICE", "IFCFLOWCONTROLLER"),
    d("switch.timer", "wall", "S", Some(48.0 * IN), "IFCELECTRICTIMECONTROL", "IFCFLOWCONTROLLER"),
    d("thermostat", "wall", "T", Some(54.0 * IN), "IFCUNITARYCONTROLELEMENT", "IFCFLOWCONTROLLER"),
    d("luminaire.exit", "ceiling", "L", None, "IFCLIGHTFIXTURE", "IFCFLOWTERMINAL"),
    d("detector.smoke", "ceiling", "A", None, "IFCSENSOR", "IFCFLOWCONTROLLER"),
    d("detector.heat", "ceiling", "A", None, "IFCSENSOR", "IFCFLOWCONTROLLER"),
    d("callpoint", "wall", "A", Some(48.0 * IN), "IFCALARM", "IFCFLOWTERMINAL"),
    d("sounder", "wall", "A", Some(84.0 * IN), "IFCALARM", "IFCFLOWTERMINAL"),
    d("fan", "ceiling", "V", None, "IFCFAN", "IFCFLOWMOVINGDEVICE"),
    d("heater", "wall", "R", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("cooker", "wall", "R", Some(16.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("evcharger", "wall", "R", Some(42.0 * IN), "IFCOUTLET", "IFCFLOWTERMINAL"),
    d("meter", "wall", "E", Some(60.0 * IN), "IFCFLOWMETER", "IFCFLOWCONTROLLER"),
    d("board.sub", "wall", "P", Some(60.0 * IN), "IFCELECTRICDISTRIBUTIONBOARD", "IFCFLOWCONTROLLER"),
];

pub fn kind_of(kind: &str) -> Option<&'static DeviceKind> {
    DEVICES.iter().find(|k| k.kind == kind)
}

pub fn kinds() -> Vec<&'static str> {
    DEVICES.iter().map(|k| k.kind).collect()
}

/// The IFC classes `readDevices` visits: every ifc4 first class and every ifc2 class, unique in table order.
pub fn classes() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for k in DEVICES {
        for c in [k.ifc4, k.ifc2] {
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

pub fn is_light(kind: &str) -> bool {
    kind.starts_with("luminaire") || kind.starts_with("downlight")
}
pub fn is_switch(kind: &str) -> bool {
    kind.starts_with("switch") || kind.starts_with("pushbutton") || kind.starts_with("sensor")
}
/// A panel (main board or sub-board): never on a circuit of its own in the schedules.
pub fn is_board(kind: &str) -> bool {
    kind.starts_with("board")
}
/// Volts for the circuit schedule's amps: 230 / 400 metric, 120 / 240 feet-and-inches.
pub fn volts_of(kind: &str, metric: bool) -> f64 {
    if kind == "socket.3ph" {
        if metric { 400.0 } else { 240.0 }
    } else if kind == "cooker" || kind == "heater" || kind == "evcharger" {
        if metric { 230.0 } else { 240.0 }
    } else if metric {
        230.0
    } else {
        120.0
    }
}
/// `defaultHeight(kind, units, ceiling)`.
pub fn default_height(kind: &str, metric: bool, ceiling: f64) -> f64 {
    let Some(k) = kind_of(kind) else { return 0.0 };
    if k.mount == "ceiling" {
        return ceiling;
    }
    match k.height_mm {
        Some(mm) => {
            if metric {
                mm
            } else {
                mm / IN * 12.0
            }
        }
        None => 0.0,
    }
}

/// One device as `readDevices(w)` gives it (storey is the level id, resolved to its name by the caller's levels).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRead {
    pub id: Id,
    pub guid: String,
    pub storey: Option<Id>,
    pub level: String,
    pub kind: String,
    pub tag: String,
    pub circuit: String,
    pub load: f64,
    pub height: f64,
    pub wall: String,
    pub side: f64,
    pub offset: f64,
    pub at: [f64; 2],
    pub angle: f64,
    pub controls: Vec<String>,
    pub link: String,
    pub room: String,
}

impl DeviceRead {
    /// The `elec_loads` device (storey id as text, mount from the table).
    pub fn to_device_in(&self) -> DeviceIn {
        let mount = kind_of(&self.kind).map(|k| k.mount).unwrap_or("").to_string();
        DeviceIn {
            storey: self.storey.map(crate::js::num_str),
            at: self.at,
            angle: self.angle,
            kind: self.kind.clone(),
            mount,
            load: self.load,
            circuit: self.circuit.clone(),
        }
    }
}

fn ps_num(ps: &HashMap<String, P>, key: &str, d: f64) -> f64 {
    ps.get(key).map(|p| p.number()).filter(|v| v.is_finite()).unwrap_or(d)
}
fn ps_str(ps: &HashMap<String, P>, key: &str) -> String {
    ps.get(key).filter(|p| p.truthy()).map(|p| p.string()).unwrap_or_default()
}

/// The pset half of `readDevices`: one element's `CadCraft_Electrical` map → DeviceRead (None when the kind is unknown).
pub fn device_from_pset(id: Id, guid: &str, tag: &str, storey: Option<Id>, unit_mm: f64, ps: &HashMap<String, P>) -> Option<DeviceRead> {
    let kind = ps_str(ps, "Kind");
    let k = kind_of(&kind)?;
    let mm = unit_mm;
    let controls: Vec<String> = ps_str(ps, "Controls").split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    let _ = k;
    Some(DeviceRead {
        id,
        guid: guid.to_string(),
        storey,
        level: ps_str(ps, "Level"),
        kind,
        tag: tag.to_string(),
        circuit: ps_str(ps, "Circuit"),
        load: ps_num(ps, "Load", 0.0),
        height: ps_num(ps, "MountingHeight", 0.0) * mm,
        wall: ps_str(ps, "Wall"),
        side: if ps_num(ps, "Side", 1.0) < 0.0 { -1.0 } else { 1.0 },
        offset: ps_num(ps, "Offset", 0.0) * mm,
        at: [ps_num(ps, "X", 0.0) * mm, ps_num(ps, "Y", 0.0) * mm],
        angle: ps_num(ps, "Angle", 0.0) * D2R,
        controls,
        link: ps_str(ps, "HostLink").trim().to_string(),
        // BK.22's room-location table is not read here (the caller's model walk supplies it)
        room: String::new(),
    })
}

/// `readDevices(w)`: every device with `CadCraft_Electrical.Kind` in the table, sorted by tag (natural order).
pub fn read_devices_ifc(w: &mut W) -> R<Vec<DeviceRead>> {
    let so = w.storey_of()?;
    let mut seen: HashSet<u64> = HashSet::new();
    let mut out: Vec<DeviceRead> = Vec::new();
    for cls in classes() {
        for id in w.api.ids(cls, false) {
            if !seen.insert(id as u64) {
                continue;
            }
            let ps = match w.read_pset(id, ELEC_PSET)? {
                Some(ps) => ps,
                None => continue,
            };
            let Some(l) = w.line(id)? else { continue };
            let guid = if l.a("GlobalId").truthy() { l.a("GlobalId").val().string() } else { String::new() };
            let tag = if l.a("Tag").truthy() { l.a("Tag").val().string() } else { String::new() };
            let storey = so.get(&cc_io_ifc::model::id_key(id)).copied();
            if let Some(d) = device_from_pset(id, &guid, &tag, storey, w.unit_mm, &ps) {
                out.push(d);
            }
        }
    }
    out.sort_by(|a, b| cmp_tag(&a.tag, &b.tag));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::wapi::Api;
    use std::sync::Arc;

    #[test]
    fn device_table_and_pset_reads() {
        assert_eq!(DEVICES.len(), 33);
        assert_eq!(kind_of("socket").map(|k| k.mount), Some("wall"));
        assert_eq!(kind_of("luminaire").map(|k| k.mount), Some("ceiling"));
        assert!(is_light("luminaire.linear") && is_light("downlight") && !is_light("socket"));
        assert!(is_switch("switch.dimmer") && is_switch("sensor") && !is_switch("socket"));
        assert!(is_board("board") && is_board("board.sub") && !is_board("socket"));
        assert_eq!(volts_of("socket", true), 230.0);
        assert_eq!(volts_of("socket", false), 120.0);
        assert_eq!(volts_of("socket.3ph", true), 400.0);
        assert_eq!(volts_of("socket.3ph", false), 240.0);
        assert_eq!(default_height("socket", true, 2500.0), 16.0 * IN);
        assert_eq!(default_height("socket", false, 2500.0), 16.0 * 12.0);
        assert_eq!(default_height("luminaire", true, 2500.0), 2500.0);
        assert_eq!(default_height("nope", true, 2500.0), 0.0);
        let classes = classes();
        assert!(classes.contains(&"IFCOUTLET") && classes.contains(&"IFCLIGHTFIXTURE") && classes.contains(&"IFCFLOWTERMINAL"));
        let mut ps: HashMap<String, P> = HashMap::new();
        ps.insert("Kind".into(), P::s("socket.double"));
        ps.insert("Level".into(), P::s("L1"));
        ps.insert("Circuit".into(), P::s("C10"));
        ps.insert("Load".into(), P::Num(120.0));
        ps.insert("MountingHeight".into(), P::Num(0.3));
        ps.insert("Wall".into(), P::s("wguid"));
        ps.insert("Side".into(), P::Num(-1.0));
        ps.insert("Offset".into(), P::Num(1.0));
        ps.insert("X".into(), P::Num(2.0));
        ps.insert("Y".into(), P::Num(0.5));
        ps.insert("Angle".into(), P::Num(90.0));
        ps.insert("Controls".into(), P::s("g1, g2,,"));
        ps.insert("HostLink".into(), P::s(" linkguid "));
        let d = device_from_pset(7.0, "g", "R1", Some(3.0), 1000.0, &ps).unwrap();
        assert_eq!((d.guid.as_str(), d.kind.as_str(), d.tag.as_str(), d.storey), ("g", "socket.double", "R1", Some(3.0)));
        assert_eq!((d.level.as_str(), d.circuit.as_str(), d.load, d.height, d.wall.as_str()), ("L1", "C10", 120.0, 300.0, "wguid"));
        assert_eq!((d.side, d.offset, d.at, d.angle), (-1.0, 1000.0, [2000.0, 500.0], D2R * 90.0));
        assert_eq!(d.controls, vec!["g1".to_string(), "g2".to_string()]);
        assert_eq!(d.link, "linkguid");
        assert_eq!(d.room, "");
        let din = d.to_device_in();
        assert_eq!((din.mount.as_str(), din.load, din.circuit.as_str()), ("wall", 120.0, "C10"));
        ps.insert("Kind".into(), P::s("unknown"));
        assert!(device_from_pset(7.0, "g", "", None, 1000.0, &ps).is_none());
        // the sample house holds no electrical device: the reader visits its classes and returns none
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            assert!(read_devices_ifc(&mut w).unwrap().is_empty());
        }
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}

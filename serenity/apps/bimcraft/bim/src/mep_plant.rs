//! Hydronic plant for BimCraft's MEP: air-cooled and water-cooled chillers and an air-to-water heat pump
//! (`app/mep/plant.js`). No DOM. The three kinds join the model's equipment table (`mep_equipment`); this module is the
//! pure half: the water flows a nominal capacity carries, the smallest offered pipe that carries a flow, the service
//! clearances, what a plant piece says about itself (`plant_info`) and the property sets it writes (`plant_sets`).
//!
//! **Typical example values, not any maker's data**: the unit maker's drawing and the engineer decide; the footprint, the
//! clearances and the electrical input are a plain generic starting point too.
//!
//! | kind | what | IFC class / PredefinedType |
//! |---|---|---|
//! | chiller-air | air-cooled chiller (chilled water) | IfcChiller AIRCOOLED |
//! | chiller-water | water-cooled chiller (chilled + condenser) | IfcChiller WATERCOOLED |
//! | heatpump-aw | air-to-water heat pump, monobloc | IfcChiller AIRCOOLED |
//!
//! Ports: chilled water out/in (`chw-out`, `chw-in`, system chw), condenser water (`cdw-in`, `cdw-out`, system cdw),
//! the heat pump's circuit (`hw-out`, `hw-in`, the chosen system) and its condensate drain (`drain`, system cond). A
//! `size` left on `auto` takes the pipe the flow needs (ΔT 5.5 K on the chilled side, 5 K on the heating side, 5.5 K on
//! the condenser with the heat rejected = capacity × 1.2, at most 2.4 m/s in Schedule 40 steel).

use std::collections::BTreeMap;

use serde_json::Value as J;

use crate::js::{round, str_num};

/// Nominal capacities offered for the chillers (kW, choice values; language keys `mep.eq.c.<kw>`).
pub const CHILLER_CAPACITIES: [&str; 8] = ["100", "150", "200", "300", "400", "500", "700", "1000"];
/// Nominal capacities offered for the heat pump (kW).
pub const HP_CAPACITIES: [&str; 8] = ["16", "25", "40", "60", "80", "120", "160", "250"];
/// Water connection sizes offered besides `auto` (choice values may not hold "/", so no 2-1/2).
pub const WATER_SIZES: [&str; 8] = ["2", "3", "4", "5", "6", "8", "10", "12"];
/// The `size` field's choice values: `auto` or a trade size.
pub const SIZE_CHOICE: &str = "choice:auto,2,3,4,5,6,8,10,12";
/// The `supply` field's choice values for the chillers and for the heat pump.
pub const SUPPLY_CHILLER: &str = "choice:v400,v460,v575";
pub const SUPPLY_HP: &str = "choice:v230,v400,v460";

const DT_CHW: f64 = 5.5;
const DT_CDW: f64 = 5.5;
const DT_HW: f64 = 5.0;
/// kJ/(kg·K), water
const CP: f64 = 4.186;
/// m/s
const VMAX: f64 = 2.4;
const IN: f64 = 25.4;

fn cop(kind: &str) -> f64 {
    match kind {
        "chiller-air" => 3.0,
        "chiller-water" => 5.0,
        "heatpump-aw" => 3.2,
        _ => 1.0,
    }
}

fn mode_of(kind: &str) -> &'static str {
    match kind {
        "chiller-air" | "chiller-water" => "Cooling only",
        "heatpump-aw" => "Heating and cooling",
        _ => "",
    }
}

fn num_of(v: &J) -> f64 {
    match v {
        J::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        J::String(s) => str_num(s),
        J::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        J::Null => 0.0,
        _ => f64::NAN,
    }
}

fn truthy(x: f64) -> bool {
    !x.is_nan() && x != 0.0
}

/// The water flows (L/s) of a unit of a nominal capacity (kW).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Flows {
    pub chw: f64,
    pub cdw: f64,
    pub hw: f64,
}

/// `flows(kind, kw)`: the water flows (L/s) of a unit of this nominal capacity (kW): chilled / heating at its own ΔT,
/// condenser = capacity × 1.2 at 5.5 K.
pub fn flows(kind: &str, kw: f64) -> Flows {
    let k = kw;
    if !(k > 0.0) {
        return Flows::default();
    }
    Flows {
        chw: if kind == "heatpump-aw" { 0.0 } else { k / (CP * DT_CHW) },
        cdw: if kind == "chiller-water" { k * 1.2 / (CP * DT_CDW) } else { 0.0 },
        hw: if kind == "heatpump-aw" { k / (CP * DT_HW) } else { 0.0 },
    }
}

/// `pipeFor(lps)`: the smallest offered pipe that carries the flow (L/s) at no more than 2.4 m/s (Schedule 40 inside
/// diameter).
pub fn pipe_for(lps: f64) -> &'static str {
    for n in WATER_SIZES {
        let Some(p) = crate::mep_pipes::pipe_size("steel", "40", n, None) else { continue };
        let id = (p.od - 2.0 * p.wall) * IN / 1000.0; // m
        if lps / 1000.0 / (std::f64::consts::PI * id * id / 4.0) <= VMAX {
            return n;
        }
    }
    WATER_SIZES[WATER_SIZES.len() - 1]
}

/// `waterSize(v, kind, kw, line)`: a size field's value → the pipe: `auto` (or empty) takes the flow's, else the one
/// picked. `line`: `chw` | `cdw` | `hw`.
pub fn water_size(v: &str, kind: &str, kw: f64, line: &str) -> String {
    if v == "auto" || v.is_empty() {
        let f = flows(kind, kw);
        let lps = match line {
            "chw" => f.chw,
            "cdw" => f.cdw,
            _ => f.hw,
        };
        return pipe_for(lps).to_string();
    }
    v.to_string()
}

/// Service clearances (mm) of a kind: beside it for air / the tube pull, at its ends, above it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Clearances {
    pub sides: f64,
    pub ends: f64,
    pub top: f64,
}

/// `clearancesOf(kind, v)`: a plain generic starting point — air or the tube pull beside it, at its ends, above it.
pub fn clearances_of(kind: &str, v: &BTreeMap<String, J>) -> Clearances {
    match kind {
        "chiller-air" => Clearances { sides: 1500.0, ends: 1500.0, top: 3000.0 },
        "chiller-water" => {
            // the tube pull = the shell's length at one end
            let raw = v.get("length").map(num_of).unwrap_or(f64::NAN);
            let ends = round(if raw == 0.0 || raw.is_nan() { 3000.0 } else { raw });
            Clearances { sides: 1000.0, ends, top: 1000.0 }
        }
        _ => Clearances { sides: 600.0, ends: 1000.0, top: 1500.0 },
    }
}

/// What a plant piece says about itself (the sets and Properties read it).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlantInfo {
    pub kind: String,
    pub mode: &'static str,
    pub kw: f64,
    pub basis: &'static str,
    pub supply: String,
    pub input_kw: f64,
    pub flows: Flows,
    pub clear: Clearances,
}

/// `plantInfo(kind, v)`: what the sets and Properties say; None for a kind that is not a plant piece.
pub fn plant_info(kind: &str, v: &BTreeMap<String, J>) -> Option<PlantInfo> {
    if !matches!(kind, "chiller-air" | "chiller-water" | "heatpump-aw") {
        return None;
    }
    let kw = v.get("capacity").map(num_of).unwrap_or(f64::NAN);
    let f = flows(kind, kw);
    let c = clearances_of(kind, v);
    Some(PlantInfo {
        kind: kind.to_string(),
        mode: mode_of(kind),
        kw,
        basis: if kind == "heatpump-aw" { "Heating" } else { "Cooling" },
        supply: v.get("supply").and_then(J::as_str).unwrap_or("").to_string(),
        input_kw: round(kw / cop(kind) * 10.0) / 10.0,
        flows: f,
        clear: c,
    })
}

/// The fields `plantSets` reads: a plant piece's `plantInfo`, or the VRF unit's own values.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlantSetsInfo {
    pub mode: String,
    pub kw: f64,
    pub basis: String,
    pub supply: Option<String>,
    pub input_kw: Option<f64>,
    pub flows: Option<Flows>,
    pub clear: Option<Clearances>,
}

impl PlantInfo {
    /// This plant piece's values in the shape `plantSets` reads.
    pub fn to_sets_info(&self) -> PlantSetsInfo {
        PlantSetsInfo {
            mode: self.mode.to_string(),
            kw: self.kw,
            basis: self.basis.to_string(),
            supply: Some(self.supply.clone()),
            input_kw: Some(self.input_kw),
            flows: Some(self.flows),
            clear: Some(self.clear),
        }
    }
}

/// A property value: text or a number.
#[derive(Debug, Clone, PartialEq)]
pub enum PlantVal {
    S(String),
    N(f64),
}

/// One row of a property set: the name, the IFC value type and the value.
#[derive(Debug, Clone, PartialEq)]
pub struct PsetRow {
    pub name: &'static str,
    pub ty: &'static str,
    pub value: PlantVal,
}

fn volts(v: &str) -> &str {
    match v {
        "v230" => "230 V, 1 phase",
        "v400" => "400 V, 3 phase",
        "v460" => "460 V, 3 phase",
        "v575" => "575 V, 3 phase",
        _ => v,
    }
}

/// `plantSets(info, w, { chiller })`: the property-set rows for the equipment psets hook: the `CadCraft_HvacPlant` set
/// (Mode, NominalCapacity, CapacityBasis; ElectricalSupply and ElectricalInputTypical when known; the three water flows
/// in m³/s; the three clearances in the file's units, `u_mm` = millimetres in one file unit; the Basis note) and, for a
/// chiller, `Pset_ChillerTypeCommon.NominalCapacity`.
pub fn plant_sets(info: &PlantSetsInfo, u_mm: f64, chiller: bool) -> Vec<(&'static str, Vec<PsetRow>)> {
    let m3s = |lps: f64| round(lps / 1000.0 * 1e7) / 1e7;
    let u = |mm: f64| -> f64 {
        let x = if u_mm != 0.0 { mm / u_mm } else { mm };
        round(x * 1e6) / 1e6
    };
    let mut rows: Vec<PsetRow> = vec![
        PsetRow { name: "Mode", ty: "IFCLABEL", value: PlantVal::S(info.mode.clone()) },
        PsetRow { name: "NominalCapacity", ty: "IFCPOWERMEASURE", value: PlantVal::N(round(info.kw * 1000.0)) },
        PsetRow { name: "CapacityBasis", ty: "IFCLABEL", value: PlantVal::S(info.basis.clone()) },
    ];
    if let Some(s) = &info.supply
        && !s.is_empty()
    {
        rows.push(PsetRow { name: "ElectricalSupply", ty: "IFCLABEL", value: PlantVal::S(volts(s).to_string()) });
    }
    if let Some(i) = info.input_kw
        && truthy(i)
    {
        rows.push(PsetRow { name: "ElectricalInputTypical", ty: "IFCPOWERMEASURE", value: PlantVal::N(round(i * 1000.0)) });
    }
    if let Some(f) = &info.flows {
        if truthy(f.chw) {
            rows.push(PsetRow { name: "ChilledWaterFlow", ty: "IFCVOLUMETRICFLOWRATEMEASURE", value: PlantVal::N(m3s(f.chw)) });
        }
        if truthy(f.cdw) {
            rows.push(PsetRow { name: "CondenserWaterFlow", ty: "IFCVOLUMETRICFLOWRATEMEASURE", value: PlantVal::N(m3s(f.cdw)) });
        }
        if truthy(f.hw) {
            rows.push(PsetRow { name: "HeatingWaterFlow", ty: "IFCVOLUMETRICFLOWRATEMEASURE", value: PlantVal::N(m3s(f.hw)) });
        }
    }
    if let Some(c) = &info.clear {
        for (n, k) in [("ClearanceSides", c.sides), ("ClearanceEnds", c.ends), ("ClearanceAbove", c.top)] {
            rows.push(PsetRow { name: n, ty: "IFCLENGTHMEASURE", value: PlantVal::N(u(k)) });
        }
    }
    rows.push(PsetRow {
        name: "Basis",
        ty: "IFCTEXT",
        value: PlantVal::S("Generic starting point: typical sizes and figures for coordination, not a maker's data. The engineer and the unit maker's drawing decide.".to_string()),
    });
    let mut sets: Vec<(&'static str, Vec<PsetRow>)> = vec![("CadCraft_HvacPlant", rows)];
    if chiller {
        sets.push((
            "Pset_ChillerTypeCommon",
            vec![PsetRow { name: "NominalCapacity", ty: "IFCPOWERMEASURE", value: PlantVal::N(round(info.kw * 1000.0)) }],
        ));
    }
    sets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    fn row<'a>(rows: &'a [PsetRow], name: &str) -> &'a PsetRow {
        rows.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no row {name}"))
    }

    #[test]
    fn plant_flows_sizes_clearances_info_and_sets_as_the_js() {
        // the capacities and water sizes offered
        assert_eq!(CHILLER_CAPACITIES.len(), 8);
        assert_eq!((CHILLER_CAPACITIES[0], CHILLER_CAPACITIES[7]), ("100", "1000"));
        assert_eq!((HP_CAPACITIES[0], HP_CAPACITIES[7]), ("16", "250"));
        assert_eq!(WATER_SIZES, ["2", "3", "4", "5", "6", "8", "10", "12"]);
        assert_eq!(SIZE_CHOICE, "choice:auto,2,3,4,5,6,8,10,12");

        // flows: chilled water at 5.5 K, condenser = capacity × 1.2 at 5.5 K, heating at 5 K
        let f = flows("chiller-air", 300.0);
        close(f.chw, 300.0 / 23.023);
        close(f.cdw, 0.0);
        close(f.hw, 0.0);
        let f = flows("chiller-water", 300.0);
        close(f.chw, 300.0 / (4.186 * 5.5));
        close(f.cdw, 360.0 / (4.186 * 5.5));
        close(f.hw, 0.0);
        let f = flows("heatpump-aw", 40.0);
        close(f.chw, 0.0);
        close(f.cdw, 0.0);
        close(f.hw, 40.0 / (4.186 * 5.0));
        assert_eq!(flows("chiller-air", 0.0), Flows::default());
        assert_eq!(flows("chiller-air", f64::NAN), Flows::default());
        // pipeFor: the smallest Schedule 40 steel size under 2.4 m/s
        assert_eq!(pipe_for(300.0 / 23.023), "4"); // 13.03 L/s needs 4 in
        assert_eq!(pipe_for(360.0 / 23.023), "4"); // 15.64 L/s
        assert_eq!(pipe_for(40.0 / 20.93), "2"); // 1.91 L/s
        assert_eq!(pipe_for(0.0), "2");
        assert_eq!(pipe_for(1000.0), "12");
        // waterSize: auto takes the flow's pipe, a picked one stands, an empty field is auto
        assert_eq!(water_size("auto", "chiller-air", 300.0, "chw"), "4");
        assert_eq!(water_size("auto", "chiller-water", 300.0, "cdw"), "4");
        assert_eq!(water_size("auto", "heatpump-aw", 40.0, "hw"), "2");
        assert_eq!(water_size("3", "chiller-air", 300.0, "chw"), "3");
        assert_eq!(water_size("", "chiller-air", 300.0, "chw"), "4");

        // clearances
        let v0 = BTreeMap::new();
        assert_eq!(clearances_of("chiller-air", &v0), Clearances { sides: 1500.0, ends: 1500.0, top: 3000.0 });
        assert_eq!(clearances_of("heatpump-aw", &v0), Clearances { sides: 600.0, ends: 1000.0, top: 1500.0 });
        let mut v = BTreeMap::new();
        v.insert("length".to_string(), serde_json::json!(3200));
        assert_eq!(clearances_of("chiller-water", &v), Clearances { sides: 1000.0, ends: 3200.0, top: 1000.0 });
        let mut v = BTreeMap::new();
        v.insert("length".to_string(), serde_json::json!(0));
        assert_eq!(clearances_of("chiller-water", &v).ends, 3000.0);
        assert_eq!(clearances_of("chiller-water", &BTreeMap::new()).ends, 3000.0);

        // plantInfo: the air-cooled chiller at 300 kW, the heat pump at 40 kW
        let mut v = BTreeMap::new();
        v.insert("capacity".to_string(), serde_json::json!("300"));
        v.insert("length".to_string(), serde_json::json!(4000));
        v.insert("supply".to_string(), serde_json::json!("v400"));
        let info = plant_info("chiller-air", &v).unwrap();
        assert_eq!((info.kind.as_str(), info.mode, info.basis, info.supply.as_str()), ("chiller-air", "Cooling only", "Cooling", "v400"));
        close(info.kw, 300.0);
        close(info.input_kw, 100.0);
        close(info.flows.chw, 300.0 / 23.023);
        assert_eq!(info.clear, Clearances { sides: 1500.0, ends: 1500.0, top: 3000.0 });
        let mut v = BTreeMap::new();
        v.insert("capacity".to_string(), serde_json::json!("40"));
        v.insert("length".to_string(), serde_json::json!(2000));
        v.insert("supply".to_string(), serde_json::json!("v400"));
        let hp = plant_info("heatpump-aw", &v).unwrap();
        assert_eq!((hp.mode, hp.basis), ("Heating and cooling", "Heating"));
        close(hp.input_kw, 12.5);
        close(hp.flows.hw, 40.0 / 20.93);
        assert_eq!(plant_info("pump", &v), None);
        assert_eq!(plant_info("split-wall", &v), None);

        // plantSets: the chiller's sets (CadCraft_HvacPlant + Pset_ChillerTypeCommon)
        let si = info.to_sets_info();
        let sets = plant_sets(&si, 1.0, true);
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0].0, "CadCraft_HvacPlant");
        let rows = &sets[0].1;
        let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            vec![
                "Mode",
                "NominalCapacity",
                "CapacityBasis",
                "ElectricalSupply",
                "ElectricalInputTypical",
                "ChilledWaterFlow",
                "ClearanceSides",
                "ClearanceEnds",
                "ClearanceAbove",
                "Basis"
            ]
        );
        assert_eq!(row(rows, "Mode").value, PlantVal::S("Cooling only".into()));
        assert_eq!(row(rows, "NominalCapacity").value, PlantVal::N(300000.0));
        assert_eq!(row(rows, "NominalCapacity").ty, "IFCPOWERMEASURE");
        assert_eq!(row(rows, "CapacityBasis").value, PlantVal::S("Cooling".into()));
        assert_eq!(row(rows, "ElectricalSupply").value, PlantVal::S("400 V, 3 phase".into()));
        assert_eq!(row(rows, "ElectricalInputTypical").value, PlantVal::N(100000.0));
        let chw = round(300.0 / 23.023 / 1000.0 * 1e7) / 1e7;
        assert_eq!(row(rows, "ChilledWaterFlow").value, PlantVal::N(chw));
        assert_eq!(row(rows, "ChilledWaterFlow").ty, "IFCVOLUMETRICFLOWRATEMEASURE");
        assert_eq!(row(rows, "ClearanceSides").value, PlantVal::N(1500.0));
        assert_eq!(row(rows, "ClearanceEnds").value, PlantVal::N(1500.0));
        assert_eq!(row(rows, "ClearanceAbove").value, PlantVal::N(3000.0));
        assert!(
            matches!(row(rows, "Basis").value, PlantVal::S(ref s) if s.starts_with("Generic starting point: typical sizes and figures"))
        );
        assert_eq!(sets[1].0, "Pset_ChillerTypeCommon");
        assert_eq!(sets[1].1.len(), 1);
        assert_eq!(sets[1].1[0].value, PlantVal::N(300000.0));
        // the clearances in the file's units (a metre file: unit_mm = 1000)
        let m = plant_sets(&si, 1000.0, false);
        assert_eq!(m.len(), 1);
        assert_eq!(row(&m[0].1, "ClearanceSides").value, PlantVal::N(1.5));
        // the heat pump: the heating flow, the heating basis, no chilled or condenser flow
        let hsi = hp.to_sets_info();
        let hsets = plant_sets(&hsi, 1.0, true);
        let hn: Vec<&str> = hsets[0].1.iter().map(|r| r.name).collect();
        assert!(hn.contains(&"HeatingWaterFlow") && !hn.contains(&"ChilledWaterFlow") && !hn.contains(&"CondenserWaterFlow"), "{hn:?}");
        assert_eq!(row(&hsets[0].1, "CapacityBasis").value, PlantVal::S("Heating".into()));
        assert_eq!(row(&hsets[0].1, "ElectricalInputTypical").value, PlantVal::N(12500.0));
        // the water-cooled chiller: both the chilled and the condenser flow
        let mut v = BTreeMap::new();
        v.insert("capacity".to_string(), serde_json::json!("300"));
        v.insert("length".to_string(), serde_json::json!(3200));
        v.insert("supply".to_string(), serde_json::json!("v460"));
        let ci = plant_info("chiller-water", &v).unwrap();
        let csets = plant_sets(&ci.to_sets_info(), 1.0, false);
        let cn: Vec<&str> = csets[0].1.iter().map(|r| r.name).collect();
        assert!(cn.contains(&"ChilledWaterFlow") && cn.contains(&"CondenserWaterFlow"), "{cn:?}");
        assert_eq!(row(&csets[0].1, "ElectricalSupply").value, PlantVal::S("460 V, 3 phase".into()));
        // the VRF unit's own info (no supply, input, flows or clearances): four rows only
        let vr = PlantSetsInfo { mode: "Heat pump".into(), kw: 28.0, basis: "Cooling".into(), ..PlantSetsInfo::default() };
        let vs = plant_sets(&vr, 1.0, false);
        assert_eq!(vs.len(), 1);
        let vn: Vec<&str> = vs[0].1.iter().map(|r| r.name).collect();
        assert_eq!(vn, vec!["Mode", "NominalCapacity", "CapacityBasis", "Basis"]);
        assert_eq!(row(&vs[0].1, "NominalCapacity").value, PlantVal::N(28000.0));
    }
}

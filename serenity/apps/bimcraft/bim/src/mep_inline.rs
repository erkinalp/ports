//! mep/inline.js — the in-line pipe and duct components (valves, strainers, dampers) and their schematic lengths (the
//! JavaScript 0.14.0 `app/mep/inline.js`). DOM-free.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inline {
    pub kind: &'static str,
    /// "pipe" or "duct"
    pub on: &'static str,
    pub cls: &'static str,
    pub pre: &'static str,
    pub tcls: &'static str,
    pub x3: &'static str,
    pub k: f64,
    pub min: f64,
    pub fixed: Option<f64>,
}

pub static INLINE: [Inline; 13] = [
    Inline {
        kind: "gate",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "ISOLATING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 2.5,
        min: 75.0,
        fixed: None,
    },
    Inline {
        kind: "ball",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "ISOLATING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 2.5,
        min: 75.0,
        fixed: None,
    },
    Inline {
        kind: "butterfly",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "ISOLATING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 0.6,
        min: 40.0,
        fixed: None,
    },
    Inline {
        kind: "globe",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "REGULATING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 2.5,
        min: 75.0,
        fixed: None,
    },
    Inline {
        kind: "check",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "CHECK",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 2.5,
        min: 75.0,
        fixed: None,
    },
    Inline {
        kind: "balancing",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "COMMISSIONING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 2.5,
        min: 75.0,
        fixed: None,
    },
    Inline {
        kind: "control",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "REGULATING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 3.0,
        min: 90.0,
        fixed: None,
    },
    Inline {
        kind: "trv",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "REGULATING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 2.5,
        min: 75.0,
        fixed: None,
    },
    Inline {
        kind: "lockshield",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "DOUBLEREGULATING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 2.5,
        min: 75.0,
        fixed: None,
    },
    Inline {
        kind: "regulator",
        on: "pipe",
        cls: "IFCVALVE",
        pre: "PRESSUREREDUCING",
        tcls: "IFCVALVETYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 3.0,
        min: 90.0,
        fixed: None,
    },
    Inline {
        kind: "strainer",
        on: "pipe",
        cls: "IFCFILTER",
        pre: "STRAINER",
        tcls: "IFCFILTERTYPE",
        x3: "IFCFLOWTREATMENTDEVICE",
        k: 3.0,
        min: 90.0,
        fixed: None,
    },
    Inline {
        kind: "damper-volume",
        on: "duct",
        cls: "IFCDAMPER",
        pre: "BALANCINGDAMPER",
        tcls: "IFCDAMPERTYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 0.0,
        min: 0.0,
        fixed: Some(200.0),
    },
    Inline {
        kind: "damper-fire",
        on: "duct",
        cls: "IFCDAMPER",
        pre: "FIREDAMPER",
        tcls: "IFCDAMPERTYPE",
        x3: "IFCFLOWCONTROLLER",
        k: 0.0,
        min: 0.0,
        fixed: Some(300.0),
    },
];

pub fn inline_of(kind: &str) -> Option<&'static Inline> {
    INLINE.iter().find(|i| i.kind == kind)
}

/// The kinds a run of this kind (pipe | duct) can carry.
pub fn inline_kinds_for(run_kind: &str) -> Vec<&'static str> {
    INLINE.iter().filter(|i| i.on == run_kind).map(|i| i.kind).collect()
}

/// A built-in component's schematic length on a section (mm): k × outside diameter (or duct width), at least min.
pub fn inline_length(kind: &str, sec_od_or_w: f64) -> f64 {
    let Some(d) = inline_of(kind) else { return 0.0 };
    if let Some(f) = d.fixed {
        f
    } else if sec_od_or_w.is_nan() {
        d.min
    } else {
        crate::js::max(d.min, d.k * sec_od_or_w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_table_and_lengths() {
        assert_eq!(
            inline_kinds_for("pipe"),
            ["gate", "ball", "butterfly", "globe", "check", "balancing", "control", "trv", "lockshield", "regulator", "strainer"]
        );
        assert_eq!(inline_kinds_for("duct"), ["damper-volume", "damper-fire"]);
        let g = inline_of("gate").unwrap();
        assert_eq!(
            (g.on, g.cls, g.pre, g.tcls, g.x3, g.k, g.min),
            ("pipe", "IFCVALVE", "ISOLATING", "IFCVALVETYPE", "IFCFLOWCONTROLLER", 2.5, 75.0)
        );
        assert_eq!(inline_length("gate", 60.3), 150.75);
        assert_eq!(inline_length("gate", 21.3), 75.0);
        assert_eq!(inline_length("butterfly", 114.3), 68.58);
        assert_eq!(inline_length("damper-fire", 400.0), 300.0);
        assert_eq!(inline_length("nope", 10.0), 0.0);
    }
}

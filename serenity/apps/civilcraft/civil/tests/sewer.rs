//! sewer.js (C12): the sanitary placeholders and cleaner, the peaking factor, the flow text, the flows down the
//! network and the sizing — against the reference JS in Node.

use cc_civil::i18n::{F, t};
use cc_civil::project::js_stringify;
use cc_civil::sewer::{
    GAL_FT3, clean_sew_load, clean_sewer, flow_text, peaking_factor, sewer_defaults, sewer_flows, sewer_sizes, size_sewers,
};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn msg(code: &str, fills: &[(&str, F)]) -> String {
    t(code, fills)
}

#[test]
fn the_sanitary_flows_and_sizing() {
    assert_eq!(GAL_FT3, 0.133680556);
    same(
        &sewer_defaults("ft"),
        &json!({ "perCap": 100, "infil": 200, "peak": "harmon", "pfMin": 1.5, "pfMax": 4, "n": 0.013, "vMin": 2, "vMax": 10, "maxFull": 0.8 }),
        "SEWER_DEFAULTS ft",
    );
    same(
        &sewer_defaults("m"),
        &json!({ "perCap": 350, "infil": 0.2, "peak": "harmon", "pfMin": 1.5, "pfMax": 4, "n": 0.013, "vMin": 0.6, "vMax": 3, "maxFull": 0.8 }),
        "SEWER_DEFAULTS m",
    );
    same(&json!(sewer_sizes("ft")), &json!([8, 10, 12, 15, 18, 21, 24, 27, 30, 36, 42, 48, 54, 60]), "SEWER_SIZES ft");
    same(
        &json!(sewer_sizes("m")),
        &json!([200, 250, 300, 375, 450, 525, 600, 675, 750, 825, 900, 1050, 1200, 1350, 1500]),
        "SEWER_SIZES m",
    );
    // ---- cleanSewer: the kept values, the pfMin / pfMax swap, the out-of-range defaults, null
    same(
        &clean_sewer(
            Some(
                &json!({ "perCap": 120, "infil": 300, "peak": "babbitt", "pfMin": 3, "pfMax": 2, "n": 0.015, "vMin": 1.5, "vMax": 8, "maxFull": 0.7 }),
            ),
            "ft",
        ),
        &json!({ "perCap": 120, "infil": 300, "peak": "babbitt", "pfMin": 2, "pfMax": 3, "n": 0.015, "vMin": 1.5, "vMax": 8, "maxFull": 0.7 }),
        "cleanSewer: pfMin and pfMax put in order",
    );
    same(
        &clean_sewer(
            Some(
                &json!({ "perCap": -1, "infil": 1e7, "peak": "x", "pfMin": 0, "pfMax": 500, "n": 2, "vMin": 100, "vMax": 0, "maxFull": 1.5 }),
            ),
            "m",
        ),
        &sewer_defaults("m"),
        "cleanSewer: every bad value falls back to the defaults",
    );
    same(&clean_sewer(None, "ft"), &sewer_defaults("ft"), "cleanSewer(null)");
    same(
        &clean_sewer(Some(&json!({ "maxFull": 1 })), "ft"),
        &json!({ "perCap": 100, "infil": 200, "peak": "harmon", "pfMin": 1.5, "pfMax": 4, "n": 0.013, "vMin": 2, "vMax": 10, "maxFull": 1 }),
        "cleanSewer: maxFull 1 kept",
    );
    // ---- cleanSewLoad
    same(&clean_sew_load(Some(&json!({ "pop": 100 }))), &json!({ "pop": 100, "area": 0 }), "a population alone");
    same(&clean_sew_load(Some(&json!({ "pop": 0, "area": 5000 }))), &json!({ "pop": 0, "area": 5000 }), "an area alone");
    assert_eq!(clean_sew_load(Some(&json!({ "pop": 0, "area": 0 }))), Value::Null, "nothing enters");
    assert_eq!(clean_sew_load(None), Value::Null, "no load");
    same(&clean_sew_load(Some(&json!({ "pop": -5, "area": 20 }))), &json!({ "pop": 0, "area": 20 }), "a negative population drops to 0");
    // ---- peakingFactor: Harmon at four populations, Babbitt, the zero-people pfMax and the clamps
    let sw = sewer_defaults("ft");
    let pf = |pop: f64, peak: &str, lo: f64, hi: f64| {
        let mut s = sw.clone();
        s["peak"] = json!(peak);
        s["pfMin"] = json!(lo);
        s["pfMax"] = json!(hi);
        peaking_factor(pop, &s)
    };
    assert_eq!(pf(0.0, "harmon", 1.5, 4.0), 4.0, "zero people: pfMax");
    assert_eq!(pf(1000.0, "harmon", 1.5, 4.0), 3.8, "Harmon 1 + 14 / (4 + 1)");
    assert_eq!(pf(10000.0, "harmon", 1.5, 4.0), 2.9546854596071146, "Harmon at 10 000");
    assert_eq!(pf(1000.0, "babbitt", 1.5, 4.0), 4.0, "Babbitt 5 held at pfMax");
    assert_eq!(pf(50000.0, "babbitt", 1.5, 4.0), 2.2865252596366314, "Babbitt at 50 000");
    assert_eq!(pf(1.0, "harmon", 3.0, 3.0), 3.0, "pfMin = pfMax");
    // ---- flowText
    assert_eq!(flow_text(0.5, "ft"), "224 gpm (0.500 cfs)");
    assert_eq!(flow_text(0.025, "m"), "25.0 L/s");
    assert_eq!(flow_text(0.0, "m"), "0.0 L/s");
    // ---- sewerFlows: three pipes and four structures down a 0.5 % grade
    let net = json!({
        "type": "sanitary", "sewer": { "perCap": 100, "infil": 200 },
        "structures": [
            { "id": "s1", "x": 0, "y": 0, "sew": { "pop": 100 } },
            { "id": "s2", "x": 100, "y": 0, "sew": { "pop": 50, "area": 4000 } },
            { "id": "s3", "x": 200, "y": 0, "sew": { "pop": 30 } },
            { "id": "s4", "x": 300, "y": 0 }
        ],
        "pipes": [
            { "id": "p1", "name": "Main 1", "from": "s1", "to": "s2", "dia": 8, "invUp": 10, "invDn": 9.5 },
            { "id": "p2", "from": "s2", "to": "s3", "dia": 10, "invUp": 9.5, "invDn": 9.0 },
            { "id": "p3", "name": "Main 3", "from": "s3", "to": "s4", "dia": 12, "invUp": 9.0, "invDn": 8.5 }
        ]
    });
    let fl = sewer_flows(Some(&net), "ft");
    same(
        &fl["structs"],
        &json!({ "s1": { "P": 100, "area": 0 }, "s2": { "P": 150, "area": 4000 }, "s3": { "P": 180, "area": 4000 }, "s4": { "P": 180, "area": 4000 } }),
        "the populations and areas accumulate downstream",
    );
    same(
        &fl["pipes"]["p1"],
        &json!({ "P": 100, "area": 0, "pf": 4, "qDom": 0.0618891462962963, "qInf": 0, "Q": 0.0618891462962963, "S": 0.005, "len": 100, "cap": 0.8544768917810974, "vFull": 2.4478959795256836, "ratio": 0.07242928029018163, "yn": 0.12144393469170653, "V": 1.4237915143314863 }),
        "p1: 100 people at 4x, normal depth 0.1214, velocity 1.42",
    );
    same(
        &fl["pipes"]["p2"],
        &json!({ "P": 150, "area": 4000, "pf": 4, "qDom": 0.09283371944444445, "qInf": 1.2377829259259259, "Q": 1.3306166453703703, "S": 0.005, "len": 100, "cap": 1.5492696872934761, "vFull": 2.840531661103008, "ratio": 0.8588670237877786, "yn": 0.594995880259843, "V": 3.1936470348707062 }),
        "p2: 150 people and 4000 ft² of infiltration, 86 % of the full capacity",
    );
    same(
        &fl["pipes"]["p3"],
        &json!({ "P": 180, "area": 4000, "pf": 4, "qDom": 0.11140046333333334, "qInf": 1.2377829259259259, "Q": 1.3491833892592593, "S": 0.005, "len": 100, "cap": 2.519283330771388, "vFull": 3.2076511611302467, "ratio": 0.53554253814165, "yn": 0.5208336848075372, "V": 3.2626267428009803 }),
        "p3: the 12-inch main",
    );
    same(
        &fl["problems"],
        &json!([
            { "id": "p1", "kind": "pipe", "msg": msg("san.p.slow", &[("name", F::from("Main 1")), ("v", F::from("1.42")), ("min", F::from(2.0))]) },
            { "id": "p2", "kind": "pipe", "msg": msg("san.p.over", &[("name", F::from("p2")), ("pct", F::from(86.0)), ("max", F::from(80.0))]) }
        ]),
        "p1 too slow, p2 over 80 % of its capacity",
    );
    same(
        &size_sewers(&net, &fl, "ft", None),
        &json!([{ "id": "p1", "dia": 8, "ok": true }, { "id": "p2", "dia": 12, "ok": true }, { "id": "p3", "dia": 12, "ok": true }]),
        "sizeSewers ft: p2 needs the 12-inch pipe",
    );
    let fl_m = sewer_flows(Some(&net), "m");
    same(
        &size_sewers(&net, &fl_m, "m", None),
        &json!([{ "id": "p1", "dia": 200, "ok": true }, { "id": "p2", "dia": 1500, "ok": false }, { "id": "p3", "dia": 1500, "ok": false }]),
        "sizeSewers m: the metric sizes (p2/p3 get no flow from the ft diameters; refused at the largest)",
    );
    // ---- a flat pipe (no slope): san.p.flat with the pipe's id as its name
    let flat = sewer_flows(
        Some(&json!({
            "structures": [{ "id": "s1", "x": 0, "y": 0, "sew": { "pop": 100 } }, { "id": "s2", "x": 100, "y": 0 }],
            "pipes": [{ "id": "p1", "from": "s1", "to": "s2", "dia": 8, "invUp": 10, "invDn": 10 }]
        })),
        "ft",
    );
    same(&flat["problems"], &json!([{ "id": "p1", "kind": "pipe", "msg": msg("san.p.flat", &[("name", F::from("p1"))]) }]), "a flat pipe");
    // ---- a looping network: hy.loop, no pipe flows
    let looped = sewer_flows(
        Some(&json!({
            "structures": [{ "id": "s1", "x": 0, "y": 0 }, { "id": "s2", "x": 100, "y": 0 }],
            "pipes": [{ "id": "a", "from": "s1", "to": "s2", "dia": 8, "invUp": 10, "invDn": 9.9 }, { "id": "b", "from": "s2", "to": "s1", "dia": 8, "invUp": 10, "invDn": 9.9 }]
        })),
        "ft",
    );
    same(&looped["structs"], &json!({ "s1": { "P": 0, "area": 0 }, "s2": { "P": 0, "area": 0 } }), "the looped network's structures");
    same(&looped["pipes"], &json!({}), "no pipe flows on a loop");
    same(&looped["problems"], &json!([{ "id": null, "kind": "network", "msg": msg("hy.loop", &[]) }]), "the loop problem");
    same(&looped["sewer"], &sewer_defaults("ft"), "the looped network's defaults");
    // ---- more flow than an 8-inch pipe carries: over, and no normal depth or velocity
    let over = sewer_flows(
        Some(&json!({
            "structures": [{ "id": "s1", "x": 0, "y": 0, "sew": { "pop": 50000 } }, { "id": "s2", "x": 50, "y": 0 }],
            "pipes": [{ "id": "big", "name": "Big", "from": "s1", "to": "s2", "dia": 8, "invUp": 10, "invDn": 9.99 }]
        })),
        "ft",
    );
    same(
        &over["pipes"]["big"],
        &json!({ "P": 50000, "area": 0, "pf": 2.2645573342975487, "qDom": 17.518940019836467, "qInf": 0, "Q": 17.518940019836467, "S": 0.00019999999999999573, "len": 50, "cap": 0.17089537835621768, "vFull": 0.48957919590513155, "ratio": 102.51266118689088, "yn": null, "V": null }),
        "an 8-inch pipe at 0.02 % with 17.5 cfs",
    );
    same(
        &over["problems"],
        &json!([{ "id": "big", "kind": "pipe", "msg": msg("san.p.over", &[("name", F::from("Big")), ("pct", F::from(10251.0)), ("max", F::from(80.0))]) }]),
        "over: 10251 % of the full capacity",
    );
    // a pipe with no flow: sizes refused as it stands
    let quiet = json!({ "pipes": [{ "id": "q", "from": "a", "to": "b", "dia": 8 }] });
    let qfl = sewer_flows(
        Some(
            &json!({ "structures": [{ "id": "a", "x": 0, "y": 0 }, { "id": "b", "x": 10, "y": 0 }], "pipes": [{ "id": "q", "from": "a", "to": "b", "dia": 8, "invUp": 10, "invDn": 9 }] }),
        ),
        "ft",
    );
    same(
        &size_sewers(&quiet, &qfl, "ft", None),
        &json!([{ "id": "q", "dia": 8, "ok": true }]),
        "a zero-flow pipe sizes to the smallest pipe",
    );
    assert_eq!(
        sewer_flows(None, "ft")["problems"],
        json!([{ "id": null, "kind": "network", "msg": msg("hy.loop", &[]) }]).as_array().map(|_| json!([])).unwrap_or(json!([])),
        "no network: no loop problem"
    );
}

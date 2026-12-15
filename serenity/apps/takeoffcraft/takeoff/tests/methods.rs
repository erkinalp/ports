//! `quantities/methods.js` against the JS module run under node: the constants and TEXT, cleanMethod (refusals and
//! their error codes, the office pack, the RICS pack), the builtin list and default, findMethod/isDefault, methodRule
//! in caller units (m2/mm factors), methodMasonry, revealsOf, readMethodFile (size/json/id.taken), and the text
//! functions (methodLine, methodRuleText for the default/RICS/AAQS/office packs, methodMasonryText).

use cc_takeoff::jv::stringify;
use cc_takeoff::methods::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_methods() {
    assert_eq!(METHOD_FORMAT, "cadcraft-measurement-method");
    assert_eq!(METHOD_VERSION, 1.0);
    assert_eq!(DEFAULT_METHOD, "cadcraft-default");
    assert_eq!(QUANTITIES.to_vec(), ["wall.side", "floor", "finish.wall", "finish.ceiling"]);
    assert_eq!(JUNCTION_MODES.to_vec(), ["centre", "overlap", "face"]);
    assert_eq!(FIELD_STATES.to_vec(), ["stated", "not-confirmed", "not-encoded", "not-stated"]);
    assert_eq!(MASONRY_UNITS.to_vec(), ["m2", "m3", "number"]);
    assert_eq!(area_units("m2"), Some(1.0));
    assert_eq!(area_units("ft2"), Some(0.09290304));
    assert_eq!(area_units("x"), None);
    assert_eq!(
        (
            VERIFY_LIMITS_ID,
            VERIFY_LIMITS_NAME,
            VERIFY_LIMITS_TEXT,
            VERIFY_LIMITS_URL,
            VERIFY_LIMITS_NOTE,
            VERIFY_LIMITS_BYTES,
            VERIFY_LIMITS_MIN_AREA,
            VERIFY_LIMITS_PCT,
            VERIFY_LIMITS_LINEAR
        ),
        (80, 120, 300, 500, 1000, 60000, 1000.0, 100.0, 5000.0)
    );
    assert_eq!(
        stringify(&text()),
        stringify(&want(
            r##"{"line":"Measurement method: {name}.","line.source":"Source: {source}; read {read}.","line.own":"Loaded from an office file.","review.unchecked":"Unchecked by a quantity surveyor.","review.checked":"The file says it was checked by {by} on {date}.","gross.wall.side":"the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base).","junction.overlap":"Where a wall ends against the run of another wall, its length is measured to the face of that wall; of two walls that cross, the thinner one loses the thickness of the other; corners are measured on the center lines.","junction.face":"Every wall end that meets another wall is measured to the near face of that wall, and each of two walls that cross loses the thickness of the other.","gross.floor":"the area inside the outline of the floor.","gross.finish.wall":"for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area.","gross.finish.ceiling":"the area inside the outline of the ceiling.","ded.wall.all":"every door, window and other opening in the wall, its width times its height, each opening once.","ded.wall.min":"each door, window and other opening larger than {area}, its width times its height, once. An opening of {area} or less is not deducted.","ded.wall.under":"each door, window and other opening of {area} or more, its width times its height, once. An opening smaller than {area} is not deducted.","ded.outline.all":"every opening and cut-out inside that outline, each once.","ded.outline.min":"each opening and cut-out larger than {area} inside that outline, once. One of {area} or less is not deducted.","ded.outline.under":"each opening and cut-out of {area} or more inside that outline, once. One smaller than {area} is not deducted.","ded.finish.all":"the same openings as the wall, each once per face.","ded.finish.min":"each opening in the wall larger than {area}, once per face. An opening of {area} or less is not deducted.","ded.finish.under":"each opening in the wall of {area} or more, once per face. An opening smaller than {area} is not deducted.","reveals.none":"Reveals (the returns of the finish into the openings) are not measured.","reveals.area":"Reveals (the returns of the finish into each deducted opening: both jambs and the head, and the sill of a window) are measured as an area, their girth times their depth. The depth is taken as half the thickness of the wall.","reveals.linear":"Reveals (the returns of the finish into each deducted opening: both jambs and the head, and the sill of a window) are measured by their girth: as a length when no deeper than {width} mm, as an area (girth times depth) when deeper. The depth is taken as half the thickness of the wall.","rule":"Gross: {gross} Deductions: {deductions} Net: gross less deductions, never below zero.","clauses":"Read from: {clauses}.","fallback":"Not confirmed from the source, so the CadCraft default is used for: {fields}.","unheld":"The source has a rule that this method file cannot hold yet, so the CadCraft default is used for: {fields}.","field.openings":"the smallest opening deducted","field.junctions":"how wall junctions are measured","field.reveals":"reveals","field.measure":"how masonry is measured","field.waste":"waste on bricks or blocks","field.mortar":"a mortar allowance","unit.m2":"{n} m²","unit.ft2":"{n} ft²","masonry.measure.m2":"The method measures masonry by area, stating the thickness ({clause}).","masonry.measure.m3":"The method measures masonry by volume ({clause}).","masonry.measure.number":"The method measures masonry by the number of units ({clause}).","masonry.waste":"Waste on units from the method: {pct}% ({clause}), used where the wall type has none of its own.","masonry.waste.none":"The method states no waste on units: 0% is used unless the wall type has its own.","masonry.mortar":"Mortar allowance from the method: {pct}% ({clause}).","masonry.mortar.none":"The method states no mortar allowance: none is added.","masonry.count":"The numbers of units and the mortar volume are worked out by CadCraft from the unit size and the joint; they are not part of the measurement method."}"##
        ))
    );
    let own = want(
        r##"{"format":"cadcraft-measurement-method","version":1,"id":"office-1","name":"Office","region":"","source":{"title":"Our rules","publisher":"Us","edition":"1","url":"","read":"2026-01-02","note":""},"review":{"state":"unchecked"},"quantities":{"wall.side":{"openings":{"state":"stated","clause":"Rule 1","minArea":2,"unit":"m2","inclusive":false},"junctions":{"state":"stated","clause":"R2","mode":"face"}},"floor":{"openings":{"state":"not-confirmed","clause":"x"}},"finish.wall":{"openings":{"state":"stated","clause":"R3","minArea":0.5,"unit":"m2","inclusive":true},"junctions":{"state":"not-stated","clause":""},"reveals":{"state":"stated","clause":"R4","measured":true,"linearUpTo":600}},"finish.ceiling":{"openings":{"state":"stated","clause":"R5","minArea":1,"unit":"m2","inclusive":true}}},"masonry":{"measure":{"state":"stated","clause":"M1","unit":"m3"},"waste":{"state":"stated","clause":"M2","pct":5},"mortar":{"state":"not-confirmed","clause":""}}}"##,
    );
    assert_eq!(
        stringify(&clean_method(&own)),
        stringify(&want(
            r##"{"method":{"format":"cadcraft-measurement-method","version":1,"id":"office-1","name":"Office","region":"","source":{"title":"Our rules","publisher":"Us","edition":"1","url":"","read":"2026-01-02","note":""},"review":{"state":"unchecked","by":"","date":""},"quantities":{"wall.side":{"openings":{"state":"stated","clause":"Rule 1","minArea":2,"unit":"m2","inclusive":false},"junctions":{"state":"stated","clause":"R2","mode":"face"}},"floor":{"openings":{"state":"not-confirmed","clause":"x"}},"finish.wall":{"openings":{"state":"stated","clause":"R3","minArea":0.5,"unit":"m2","inclusive":true},"junctions":{"state":"not-stated","clause":""},"reveals":{"state":"stated","clause":"R4","measured":true,"linearUpTo":600}},"finish.ceiling":{"openings":{"state":"stated","clause":"R5","minArea":1,"unit":"m2","inclusive":true}}},"masonry":{"measure":{"state":"stated","clause":"M1","unit":"m3"},"waste":{"state":"stated","clause":"M2","pct":5},"mortar":{"state":"not-confirmed","clause":""}}},"errors":[]}"##
        ))
    );
    assert_eq!(stringify(&clean_method(&want(r##"null"##))), stringify(&want(r##"{"method":null,"errors":["format"]}"##)));
    assert_eq!(stringify(&clean_method(&want(r##"{"format":"x"}"##))), stringify(&want(r##"{"method":null,"errors":["format"]}"##)));
    assert_eq!(
        stringify(&clean_method(&want(r##"{"format":"cadcraft-measurement-method","version":2}"##))),
        stringify(&want(r##"{"method":null,"errors":["version"]}"##))
    );
    assert_eq!(
        stringify(&clean_method(&want(
            r##"{"format":"cadcraft-measurement-method","version":1,"id":"Bad Id","name":"","region":"rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr","source":{"title":"","url":"http://x","read":"2026-1-2","note":"nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn"},"review":{"state":"checked","by":"","date":"x"}}"##
        ))),
        stringify(&want(
            r##"{"method":null,"errors":["id","name","region","source.title","source.url","source.read","source.note","review.by"]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_method(&want(
            r##"{"format":"cadcraft-measurement-method","version":1,"id":"ok-1","name":"Ok","region":"","source":{"title":"Our rules","publisher":"Us","edition":"1","url":"","read":"2026-01-02","note":""},"review":{"state":"checked","by":"A","date":"2026-01-01"},"quantities":{"wall.side":{"openings":{"state":"stated","clause":"Rule 1","minArea":2,"unit":"m2","inclusive":false},"junctions":{"state":"stated","clause":"R2","mode":"face"}},"floor":{"openings":{"state":"not-confirmed","clause":"x"}},"finish.wall":{"openings":{"state":"stated","clause":"R3","minArea":0.5,"unit":"m2","inclusive":true},"junctions":{"state":"not-stated","clause":""},"reveals":{"state":"stated","clause":"R4","measured":true,"linearUpTo":600}},"finish.ceiling":{"openings":{"state":"stated","clause":"R5","minArea":1,"unit":"m2","inclusive":true}}},"masonry":{"measure":{"state":"stated","clause":"M1","unit":"m3"},"waste":{"state":"stated","clause":"M2","pct":5},"mortar":{"state":"not-confirmed","clause":""}}}"##
        ))),
        stringify(&want(
            r##"{"method":{"format":"cadcraft-measurement-method","version":1,"id":"ok-1","name":"Ok","region":"","source":{"title":"Our rules","publisher":"Us","edition":"1","url":"","read":"2026-01-02","note":""},"review":{"state":"checked","by":"A","date":"2026-01-01"},"quantities":{"wall.side":{"openings":{"state":"stated","clause":"Rule 1","minArea":2,"unit":"m2","inclusive":false},"junctions":{"state":"stated","clause":"R2","mode":"face"}},"floor":{"openings":{"state":"not-confirmed","clause":"x"}},"finish.wall":{"openings":{"state":"stated","clause":"R3","minArea":0.5,"unit":"m2","inclusive":true},"junctions":{"state":"not-stated","clause":""},"reveals":{"state":"stated","clause":"R4","measured":true,"linearUpTo":600}},"finish.ceiling":{"openings":{"state":"stated","clause":"R5","minArea":1,"unit":"m2","inclusive":true}}},"masonry":{"measure":{"state":"stated","clause":"M1","unit":"m3"},"waste":{"state":"stated","clause":"M2","pct":5},"mortar":{"state":"not-confirmed","clause":""}}},"errors":[]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_method(&want(
            r##"{"format":"cadcraft-measurement-method","version":1,"id":"ok-2","name":"Office","region":"","source":{"title":"Our rules","publisher":"Us","edition":"1","url":"","read":"2026-01-02","note":""},"review":{"state":"unchecked"},"quantities":{"wall.side":{"openings":{"state":"stated","clause":"","minArea":-1,"unit":"ft2","inclusive":"yes"},"junctions":{"state":"stated","clause":"x","mode":"bad"},"bogus":1},"floor":{"junctions":{"state":"stated","clause":"x","mode":"face"}},"finish.wall":{"reveals":{"state":"stated","clause":"x","measured":"y","linearUpTo":99999}},"extra.q":{}},"masonry":{"measure":{"state":"stated","clause":"M1","unit":"m3"},"waste":{"state":"stated","clause":"M2","pct":5},"mortar":{"state":"not-confirmed","clause":""}}}"##
        ))),
        stringify(&want(
            r##"{"method":null,"errors":["quantities.extra.q","wall.side.bogus","wall.side.openings.clause","wall.side.openings.minArea","wall.side.openings.inclusive","wall.side.junctions.mode","floor.junctions","finish.wall.reveals.measured","finish.wall.reveals.linearUpTo"]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_method(&want(
            r##"{"format":"cadcraft-measurement-method","version":1,"id":"ok-3","name":"Office","region":"","source":{"title":"Our rules","publisher":"Us","edition":"1","url":"","read":"2026-01-02","note":""},"review":{"state":"unchecked"},"quantities":{"floor":{"openings":{"state":"not-stated"}},"finish.ceiling":{"openings":{"state":"not-encoded","clause":"c"}}},"masonry":{"measure":{"state":"stated","clause":"m","unit":"x"},"waste":{"state":"stated","clause":"m","pct":101},"mortar":{"state":"stated","clause":"m","allowancePct":-1},"other":1}}"##
        ))),
        stringify(&want(
            r##"{"method":null,"errors":["masonry.other","masonry.measure.unit","masonry.waste.pct","masonry.mortar.allowancePct"]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_method(&builtin_methods()[1])),
        stringify(&want(
            r##"{"method":{"format":"cadcraft-measurement-method","version":1,"id":"rics-nrm2-2021","name":"RICS NRM 2 (United Kingdom)","region":"United Kingdom","source":{"title":"NRM 2: Detailed measurement for building works","publisher":"Royal Institution of Chartered Surveyors (RICS)","edition":"2nd edition, October 2021","url":"https://www.rics.org/content/dam/ricsglobal/documents/standards/october_2021_nrm_2.pdf","read":"2026-11-11","note":"Work section 14 gives the masonry size twice: note 5 of its opening notes says voids \"less than\" 0.50 m2, note 6 of items 1 to 3 says \"equal to or less than\" 0.50 m2. The second is used here (an opening of exactly 0.50 m2 is not deducted). The standard speaks of voids by cross-sectional area; it has no separate wording for doors and windows. Paragraph 3.2.1 says openings at the boundary of a measured area are always deducted whatever their size: that is not encoded. No rule on adding or deducting at wall corners and intersections was found beyond the center line. Work section 28 item 7 splits wall finishes at 600 mm wide (meters up to 600 mm, square meters above); whether the reveals of openings are measured under it was not confirmed, so reveals are not measured. No waste percentage: 3.2.1 says the net quantity is taken to include waste."},"review":{"state":"unchecked","by":"","date":""},"quantities":{"wall.side":{"openings":{"state":"stated","clause":"NRM 2, Work section 14 Masonry, items 1 to 3, note 6","minArea":0.5,"unit":"m2","inclusive":true},"junctions":{"state":"stated","clause":"NRM 2, Work section 14 Masonry, note 1","mode":"centre"}},"floor":{"openings":{"state":"not-confirmed","clause":"Floor construction is measured under other work sections that were not read for this."}},"finish.wall":{"openings":{"state":"stated","clause":"NRM 2, Work section 28 Floor, wall, ceiling and roof finishings, note 3","minArea":1,"unit":"m2","inclusive":true},"junctions":{"state":"not-confirmed","clause":""},"reveals":{"state":"not-confirmed","clause":"Work section 28 item 7 and note 2 (widths up to 600 mm in meters) may apply; not confirmed for reveals."}},"finish.ceiling":{"openings":{"state":"stated","clause":"NRM 2, Work section 28 Floor, wall, ceiling and roof finishings, note 3","minArea":1,"unit":"m2","inclusive":true}}},"masonry":{"measure":{"state":"stated","clause":"NRM 2, Work section 14, item 1: walls in m2, overall thickness stated","unit":"m2"},"waste":{"state":"not-stated","clause":""},"mortar":{"state":"not-stated","clause":""}}},"errors":[]}"##
        ))
    );
    let builtin = builtin_methods();
    assert_eq!(
        stringify(&Value::Array(builtin.iter().map(|m| m["id"].clone()).collect())),
        stringify(&want(r##"["cadcraft-default","rics-nrm2-2021","aaqs-africa-2015","is-1200-1976","us-bia-tn10-2009"]"##))
    );
    assert_eq!(default_method()["id"].as_str().unwrap_or(""), "cadcraft-default");
    let cm = clean_method(&own)["method"].clone();
    let rics = builtin[1].clone();
    let usbia = builtin[4].clone();
    let aaqs = builtin[2].clone();
    assert_eq!(
        stringify(&method_rule(&default_method(), "wall.side", 1.0, 1.0)),
        stringify(&want(
            r##"{"minArea":0,"inclusive":true,"junction":"centre","reveals":{"measured":false,"linearUpTo":0},"fallback":[],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_rule(&rics, "wall.side", 1.0, 1.0)),
        stringify(&want(
            r##"{"minArea":0.5,"inclusive":true,"junction":"centre","reveals":{"measured":false,"linearUpTo":0},"fallback":[],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_rule(&rics, "finish.wall", 10.763910416709722, 0.03937007874015748)),
        stringify(&want(
            r##"{"minArea":10.763910416709722,"inclusive":true,"junction":"centre","reveals":{"measured":false,"linearUpTo":0},"fallback":["junctions","reveals"],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_rule(&usbia, "floor", 1.0, 1.0)),
        stringify(&want(
            r##"{"minArea":0,"inclusive":true,"junction":"centre","reveals":{"measured":false,"linearUpTo":0},"fallback":["openings"],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_rule(&Value::Null, "floor", 1.0, 1.0)),
        stringify(&want(
            r##"{"minArea":0,"inclusive":true,"junction":"centre","reveals":{"measured":false,"linearUpTo":0},"fallback":[],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_rule(&cm, "wall.side", 1.0, 1.0)),
        stringify(&want(
            r##"{"minArea":2,"inclusive":false,"junction":"face","reveals":{"measured":false,"linearUpTo":0},"fallback":[],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_rule(&cm, "finish.wall", 2.0, 0.5)),
        stringify(&want(
            r##"{"minArea":1,"inclusive":true,"junction":"centre","reveals":{"measured":true,"linearUpTo":300},"fallback":[],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_rule(&cm, "floor", 1.0, 1.0)),
        stringify(&want(
            r##"{"minArea":0,"inclusive":true,"junction":"centre","reveals":{"measured":false,"linearUpTo":0},"fallback":["openings"],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_rule(&aaqs, "finish.wall", 1.0, 1.0)),
        stringify(&want(
            r##"{"minArea":0.5,"inclusive":true,"junction":"centre","reveals":{"measured":false,"linearUpTo":0},"fallback":["junctions","reveals"],"unheld":[]}"##
        ))
    );
    assert_eq!(
        stringify(&method_masonry(&cm)),
        stringify(&want(r##"{"unit":"m3","wastePct":5,"allowancePct":0,"fallback":["mortar"],"unheld":[]}"##))
    );
    assert_eq!(
        stringify(&method_masonry(&builtin[0])),
        stringify(&want(r##"{"unit":"m2","wastePct":null,"allowancePct":0,"fallback":[],"unheld":[]}"##))
    );
    assert_eq!(
        stringify(&method_masonry(&rics)),
        stringify(&want(r##"{"unit":"m2","wastePct":null,"allowancePct":0,"fallback":[],"unheld":[]}"##))
    );
    assert_eq!(
        stringify(&method_masonry(&Value::Null)),
        stringify(&want(r##"{"unit":"m2","wastePct":null,"allowancePct":0,"fallback":[],"unheld":[]}"##))
    );
    let mut o = want(
        r##"{"openings":[{"width":1,"height":2,"kind":"door"},{"width":1.5,"height":1.2,"kind":"window"},{"width":0.4,"height":0.4}],"depth":0.1}"##,
    );
    o["rule"] = method_rule(&cm, "finish.wall", 1.0, 1.0);
    assert_eq!(stringify(&reveals_of(&o)), stringify(&want(r##"{"area":0,"length":10.4,"n":2}"##)));
    assert_eq!(
        stringify(&reveals_of(&want(
            r##"{"openings":[{"width":1,"height":2,"kind":"door"},{"width":1.5,"height":1.2,"kind":"window"}],"depth":0.2,"rule":{"reveals":{"measured":true,"linearUpTo":0}}}"##
        ))),
        stringify(&want(r##"{"area":2.08,"length":0,"n":2}"##))
    );
    assert_eq!(
        stringify(&reveals_of(&want(
            r##"{"openings":[{"width":1,"height":2,"kind":"door"}],"depth":0.1,"rule":{"reveals":{"measured":false,"linearUpTo":600}}}"##
        ))),
        stringify(&want(r##"{"area":0,"length":0,"n":0}"##))
    );
    assert_eq!(
        stringify(&reveals_of(&want(
            r##"{"openings":[{"width":1,"height":2,"kind":"door"}],"depth":0.0,"rule":{"reveals":{"measured":true,"linearUpTo":600}}}"##
        ))),
        stringify(&want(r##"{"area":0,"length":0,"n":0}"##))
    );
    let mut o = want(r##"{}"##);
    o["rule"] = method_rule(&cm, "finish.wall", 1.0, 1.0);
    assert_eq!(stringify(&reveals_of(&o)), stringify(&want(r##"{"area":0,"length":0,"n":0}"##)));
    let mut o = want(r##"{"openings":[{"width":1,"height":2,"kind":"door"}],"depth":0.5}"##);
    o["rule"] = method_rule(&cm, "finish.wall", 1.0, 1.0);
    assert_eq!(stringify(&reveals_of(&o)), stringify(&want(r##"{"area":0,"length":5,"n":1}"##)));
    assert_eq!(
        stringify(&read_method_file(&Value::from(
            "{\"format\":\"cadcraft-measurement-method\",\"version\":1,\"id\":\"office-1\",\"name\":\"Office\",\"region\":\"\",\"source\":{\"title\":\"Our rules\",\"publisher\":\"Us\",\"edition\":\"1\",\"url\":\"\",\"read\":\"2026-01-02\",\"note\":\"\"},\"review\":{\"state\":\"unchecked\"},\"quantities\":{\"wall.side\":{\"openings\":{\"state\":\"stated\",\"clause\":\"Rule 1\",\"minArea\":2,\"unit\":\"m2\",\"inclusive\":false},\"junctions\":{\"state\":\"stated\",\"clause\":\"R2\",\"mode\":\"face\"}},\"floor\":{\"openings\":{\"state\":\"not-confirmed\",\"clause\":\"x\"}},\"finish.wall\":{\"openings\":{\"state\":\"stated\",\"clause\":\"R3\",\"minArea\":0.5,\"unit\":\"m2\",\"inclusive\":true},\"junctions\":{\"state\":\"not-stated\",\"clause\":\"\"},\"reveals\":{\"state\":\"stated\",\"clause\":\"R4\",\"measured\":true,\"linearUpTo\":600}},\"finish.ceiling\":{\"openings\":{\"state\":\"stated\",\"clause\":\"R5\",\"minArea\":1,\"unit\":\"m2\",\"inclusive\":true}}},\"masonry\":{\"measure\":{\"state\":\"stated\",\"clause\":\"M1\",\"unit\":\"m3\"},\"waste\":{\"state\":\"stated\",\"clause\":\"M2\",\"pct\":5},\"mortar\":{\"state\":\"not-confirmed\",\"clause\":\"\"}}}"
        ))),
        stringify(&want(
            r##"{"method":{"format":"cadcraft-measurement-method","version":1,"id":"office-1","name":"Office","region":"","source":{"title":"Our rules","publisher":"Us","edition":"1","url":"","read":"2026-01-02","note":""},"review":{"state":"unchecked","by":"","date":""},"quantities":{"wall.side":{"openings":{"state":"stated","clause":"Rule 1","minArea":2,"unit":"m2","inclusive":false},"junctions":{"state":"stated","clause":"R2","mode":"face"}},"floor":{"openings":{"state":"not-confirmed","clause":"x"}},"finish.wall":{"openings":{"state":"stated","clause":"R3","minArea":0.5,"unit":"m2","inclusive":true},"junctions":{"state":"not-stated","clause":""},"reveals":{"state":"stated","clause":"R4","measured":true,"linearUpTo":600}},"finish.ceiling":{"openings":{"state":"stated","clause":"R5","minArea":1,"unit":"m2","inclusive":true}}},"masonry":{"measure":{"state":"stated","clause":"M1","unit":"m3"},"waste":{"state":"stated","clause":"M2","pct":5},"mortar":{"state":"not-confirmed","clause":""}}},"errors":[]}"##
        ))
    );
    assert_eq!(stringify(&read_method_file(&Value::from("x".repeat(60001)))), stringify(&want(r##"{"method":null,"errors":["size"]}"##)));
    assert_eq!(stringify(&read_method_file(&Value::from("not json"))), stringify(&want(r##"{"method":null,"errors":["json"]}"##)));
    assert_eq!(
        stringify(&read_method_file(&Value::from(stringify(&builtin[0])))),
        stringify(&want(r##"{"method":null,"errors":["id.taken"]}"##))
    );
    assert_eq!(stringify(&read_method_file(&Value::Null)), stringify(&want(r##"{"method":null,"errors":["json"]}"##)));
    assert_eq!(stringify(&read_method_file(&Value::from("5"))), stringify(&want(r##"{"method":null,"errors":["format"]}"##)));
    assert_eq!(find_method("cadcraft-default", None)["id"].as_str().unwrap_or(""), "cadcraft-default");
    assert_eq!(find_method("office-1", Some(&want("[]")))["id"], Value::Null);
    let ownarr = Value::Array(vec![cm.clone()]);
    assert_eq!(find_method("office-1", Some(&ownarr))["id"].as_str().unwrap_or(""), "office-1");
    assert!(find_method("zzz", Some(&ownarr)).is_null());
    assert_eq!(find_method("cadcraft-default", None), builtin[0].clone());
    assert!(is_default(&Value::Null));
    assert!(is_default(&builtin[0]));
    assert!(!is_default(&builtin[1]));
    assert!(is_default(&Value::Null));
    assert_eq!(method_line(&Value::Null), "Measurement method: CadCraft default (every opening deducted).");
    assert_eq!(
        method_line(&rics),
        "Measurement method: RICS NRM 2 (United Kingdom). Source: NRM 2: Detailed measurement for building works, 2nd edition, October 2021, Royal Institution of Chartered Surveyors (RICS); read 2026-11-11. Unchecked by a quantity surveyor."
    );
    assert_eq!(
        method_line(&cm),
        "Measurement method: Office. Source: Our rules, 1, Us; read 2026-01-02. Loaded from an office file. Unchecked by a quantity surveyor."
    );
    let mut checked = cm.clone();
    checked["review"] = want(r##"{"state":"checked","by":"Q S","date":"2026-02-02"}"##);
    assert_eq!(
        method_line(&checked),
        "Measurement method: Office. Source: Our rules, 1, Us; read 2026-01-02. Loaded from an office file. The file says it was checked by Q S on 2026-02-02."
    );
    assert_eq!(
        method_rule_text(&Value::Null, "wall.side"),
        "Gross: the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base). Deductions: every door, window and other opening in the wall, its width times its height, each opening once. Net: gross less deductions, never below zero."
    );
    assert_eq!(
        method_rule_text(&Value::Null, "floor"),
        "Gross: the area inside the outline of the floor. Deductions: every opening and cut-out inside that outline, each once. Net: gross less deductions, never below zero."
    );
    assert_eq!(
        method_rule_text(&Value::Null, "finish.wall"),
        "Gross: for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area. Deductions: the same openings as the wall, each once per face. Net: gross less deductions, never below zero."
    );
    assert_eq!(
        method_rule_text(&Value::Null, "finish.ceiling"),
        "Gross: the area inside the outline of the ceiling. Deductions: every cut-out inside that outline, each once. Net: gross less deductions, never below zero."
    );
    assert_eq!(method_rule_text(&Value::Null, "bogus"), "");
    assert_eq!(
        method_rule_text(&rics, "wall.side"),
        "Gross: the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base). Deductions: each door, window and other opening larger than 0.5 m², its width times its height, once. An opening of 0.5 m² or less is not deducted. Net: gross less deductions, never below zero. Read from: NRM 2, Work section 14 Masonry, items 1 to 3, note 6; NRM 2, Work section 14 Masonry, note 1."
    );
    assert_eq!(
        method_rule_text(&rics, "finish.wall"),
        "Gross: for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area. Deductions: each opening in the wall larger than 1 m², once per face. An opening of 1 m² or less is not deducted. Net: gross less deductions, never below zero. Reveals (the returns of the finish into the openings) are not measured. Read from: NRM 2, Work section 28 Floor, wall, ceiling and roof finishings, note 3. Not confirmed from the source, so the CadCraft default is used for: how wall junctions are measured, reveals."
    );
    assert_eq!(
        method_rule_text(&rics, "floor"),
        "Gross: the area inside the outline of the floor. Deductions: every opening and cut-out inside that outline, each once. Net: gross less deductions, never below zero. Not confirmed from the source, so the CadCraft default is used for: the smallest opening deducted."
    );
    assert_eq!(
        method_rule_text(&rics, "finish.ceiling"),
        "Gross: the area inside the outline of the ceiling. Deductions: each opening and cut-out larger than 1 m² inside that outline, once. One of 1 m² or less is not deducted. Net: gross less deductions, never below zero. Read from: NRM 2, Work section 28 Floor, wall, ceiling and roof finishings, note 3."
    );
    assert_eq!(
        method_rule_text(&aaqs, "wall.side"),
        "Gross: the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base). Deductions: each door, window and other opening larger than 0.5 m², its width times its height, once. An opening of 0.5 m² or less is not deducted. Net: gross less deductions, never below zero. Read from: AAQS 2015, Masonry, Walls and linings rule 14 and Hollow walls rule 17. Not confirmed from the source, so the CadCraft default is used for: how wall junctions are measured."
    );
    assert_eq!(
        method_rule_text(&aaqs, "finish.wall"),
        "Gross: for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area. Deductions: each opening in the wall larger than 0.5 m², once per face. An opening of 0.5 m² or less is not deducted. Net: gross less deductions, never below zero. Reveals (the returns of the finish into the openings) are not measured. Read from: AAQS 2015, Plastering item 2, rules 4 and 5; Paintwork item 3, rule 7. Not confirmed from the source, so the CadCraft default is used for: how wall junctions are measured, reveals."
    );
    assert_eq!(
        method_rule_text(&aaqs, "floor"),
        "Gross: the area inside the outline of the floor. Deductions: every opening and cut-out inside that outline, each once. Net: gross less deductions, never below zero. Not confirmed from the source, so the CadCraft default is used for: the smallest opening deducted."
    );
    assert_eq!(
        method_rule_text(&cm, "wall.side"),
        "Gross: the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base). Every wall end that meets another wall is measured to the near face of that wall, and each of two walls that cross loses the thickness of the other. Deductions: each door, window and other opening of 2 m² or more, its width times its height, once. An opening smaller than 2 m² is not deducted. Net: gross less deductions, never below zero. Read from: Rule 1; R2."
    );
    assert_eq!(
        method_rule_text(&cm, "finish.wall"),
        "Gross: for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area. Deductions: each opening in the wall larger than 0.5 m², once per face. An opening of 0.5 m² or less is not deducted. Net: gross less deductions, never below zero. Reveals (the returns of the finish into each deducted opening: both jambs and the head, and the sill of a window) are measured by their girth: as a length when no deeper than 600 mm, as an area (girth times depth) when deeper. The depth is taken as half the thickness of the wall. Read from: R3; R4."
    );
    assert_eq!(
        method_rule_text(&cm, "floor"),
        "Gross: the area inside the outline of the floor. Deductions: every opening and cut-out inside that outline, each once. Net: gross less deductions, never below zero. Not confirmed from the source, so the CadCraft default is used for: the smallest opening deducted."
    );
    assert_eq!(
        method_masonry_text(&Value::Null),
        "The numbers of units and the mortar volume are worked out by CadCraft from the unit size and the joint; they are not part of the measurement method."
    );
    assert_eq!(
        method_masonry_text(&rics),
        "The method measures masonry by area, stating the thickness (NRM 2, Work section 14, item 1: walls in m2, overall thickness stated). The method states no waste on units: 0% is used unless the wall type has its own. The method states no mortar allowance: none is added. The numbers of units and the mortar volume are worked out by CadCraft from the unit size and the joint; they are not part of the measurement method."
    );
    assert_eq!(
        method_masonry_text(&aaqs),
        "The method measures masonry by area, stating the thickness (AAQS 2015, Masonry items 4 and 5: walls and hollow walls in m2). Waste on units from the method: 0% (AAQS 2015, General instructions 6: measured net, no allowance for waste), used where the wall type has none of its own. The method states no mortar allowance: none is added. The numbers of units and the mortar volume are worked out by CadCraft from the unit size and the joint; they are not part of the measurement method."
    );
    assert_eq!(
        method_masonry_text(&cm),
        "The method measures masonry by volume (M1). Waste on units from the method: 5% (M2), used where the wall type has none of its own. The method states no mortar allowance: none is added. Not confirmed from the source, so the CadCraft default is used for: a mortar allowance. The numbers of units and the mortar volume are worked out by CadCraft from the unit size and the joint; they are not part of the measurement method."
    );
}

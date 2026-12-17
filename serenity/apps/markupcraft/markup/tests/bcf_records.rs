//! BCF 2.1 export of field records (bcf.js `recordTopicFiles`, field-ui.js `exportBcf`): extension schema, GUIDs,
//! topic XML with the record's facts and comments, viewpoint, snapshot and index.

use cc_clock::Zone;
use cc_markup::bcf::{RecordTopic, build_record_bcf, extensions_xsd, guid_for, unzip};
use cc_markup::model::Env;
use cc_markup::records::{RecordReply, make_record};
use serde_json::json;

fn env() -> Env {
    Env { now_ms: 1_791_806_400_000.0, count: 0, ..Env::default() }
}

#[test]
fn record_topics_are_written_with_their_facts_and_comments() {
    let mut e = env();
    let mut r = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0", "at": [100, 200], "title": "Hood clearance", "text": "Is 18 in OK?",
                 "author": "Ana", "assignee": "Ben", "due": "2026-10-01" }),
        &[],
        &mut e,
    )
    .unwrap();
    r.replies.push(RecordReply {
        id: "r1".into(),
        author: "Ben".into(),
        date: "2026-10-13T09:00:00Z".into(),
        text: "Yes, 18 in is fine.".into(),
        kind: "comment".into(),
        status: String::new(),
    });
    let log = make_record(
        &json!({ "type": "log", "sheet": "f1:0", "title": "Site visit", "text": "Rain after noon", "author": "Ana",
                 "date": "2026-10-12", "weather": "Rain", "crew": 4 }),
        &[r.to_value()],
        &mut e,
    )
    .unwrap();
    let topics = vec![
        RecordTopic {
            record: &r,
            sheet_title: "A-101 — Plan".into(),
            file_name: "set.pdf".into(),
            bbox: Some([100.0, 200.0, 340.0, 440.0]),
            png: Some(vec![0x89, b'P', b'N', b'G']),
        },
        RecordTopic { record: &log, sheet_title: String::new(), file_name: String::new(), bbox: None, png: None },
    ];
    let exported = 1_791_806_400_000.0;
    let (bytes, count) = build_record_bcf(&topics, "Example kitchen", exported, exported, Zone::Utc);
    assert_eq!(count, 2);
    let files = unzip(&bytes).unwrap();
    assert!(files.iter().all(|f| f.crc_ok));
    let get = |name: &str| files.iter().find(|f| f.name == name).map(|f| String::from_utf8_lossy(&f.data).into_owned());
    assert!(get("bcf.version").unwrap_or_default().contains("VersionId=\"2.1\""));
    assert!(get("project.bcfp").unwrap_or_default().contains("<Name>Example kitchen</Name>"));
    let xsd = extensions_xsd();
    for t in ["RFI", "Submittal", "Daily log", "Answered", "In review", "Revise and resubmit", "Draft", "Final"] {
        assert!(xsd.contains(&format!("<xs:enumeration value=\"{t}\"/>")), "xsd lacks {t}");
    }
    let g = guid_for(&format!("topic:{}", r.id));
    let vg = guid_for(&format!("viewpoint:{}", r.id));
    let bcf = get(&format!("{g}/markup.bcf")).unwrap_or_default();
    assert!(bcf.contains(&format!("<Topic Guid=\"{g}\" TopicType=\"RFI\" TopicStatus=\"{}\">", r.status)));
    assert!(bcf.contains("Hood clearance on A-101 — Plan</Title>"));
    assert!(bcf.contains("<DueDate>2026-10-01T00:00:00Z</DueDate>"));
    assert!(bcf.contains("<AssignedTo>Ben</AssignedTo>"));
    assert!(bcf.contains("Is 18 in OK?"));
    let cg = guid_for(&format!("comment:{}:r1", r.id));
    assert!(bcf.contains(&format!("<Comment Guid=\"{cg}\">")));
    assert!(bcf.contains("<Comment>Yes, 18 in is fine.</Comment>"));
    assert!(bcf.contains(&format!("<Viewpoint Guid=\"{vg}\"/>")));
    assert!(files.iter().any(|f| f.name == format!("{g}/snapshot.png")));
    let vp = get(&format!("{g}/viewpoint.bcfv")).unwrap_or_default();
    assert!(vp.contains(&format!("<VisualizationInfo Guid=\"{vg}\">")));
    assert!(vp.contains("<CameraViewPoint>"));
    let lg = guid_for(&format!("topic:{}", log.id));
    let lbcf = get(&format!("{lg}/markup.bcf")).unwrap_or_default();
    assert!(lbcf.contains("TopicType=\"Daily log\""));
    assert!(lbcf.contains("Site visit</Title>"));
    assert!(lbcf.contains("Rain after noon"));
    assert!(lbcf.contains("Log date: 2026-10-12"));
    assert!(lbcf.contains("Weather: Rain"));
    assert!(lbcf.contains("People on site: 4"));
    assert!(!files.iter().any(|f| f.name == format!("{lg}/snapshot.png")));
}

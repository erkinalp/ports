//! `openBundle` (`bundle/read.js`) against zips the JS module opened under node: the opened manifest, the missing
//! list and the error codes (nomanifest, format, nomodel with its entry, notzip).

use cc_takeoff::bundle_read::open_bundle;

const B1: &str = "UEsDBBQAAAAAACRRj12gB820TQEAAE0BAAANAAAAbWFuaWZlc3QuanNvbnsiZm9ybWF0IjogImNhZGNyYWZ0LXByb2plY3QtYnVuZGxlIiwgInZlcnNpb24iOiAxLCAibW9kZWwiOiB7ImZpbGUiOiAibW9kZWwuaWZjIn0sICJ2aWV3cyI6IFt7Im5hbWUiOiAiRWxldiIsICJmaWxlIjogInYucGRmIn0sIHsibmFtZSI6ICJQbGFuIiwgImZpbGUiOiAibWlzc2luZy5kd2cifV0sICJsYXlvdXRzIjogW3sibmFtZSI6ICJBLTEwMSIsICJwZGYiOiAiYS5wZGYiLCAiZHdnIjogImEuZHdnIn0sIHsibmFtZSI6ICJBLTEwMiIsICJwZGYiOiAiYS5wZGYifV0sICJzdGFuZGFyZHMiOiB7ImxheWVycyI6IFt7Im5hbWUiOiAiQS1XQUxMIn1dfSwgIm5vdGVzIjogWyJuMSJdfVBLAwQUAAAAAAAkUY9d9Jf8yQMAAAADAAAACQAAAG1vZGVsLmlmY0lGQ1BLAwQUAAAAAAAkUY9dBplXmAMAAAADAAAABQAAAHYucGRmUERGUEsDBBQAAAAAACRRj10GmVeYAwAAAAMAAAAFAAAAYS5wZGZQREZQSwMEFAAAAAAAJFGPXQAAAAAAAAAAAAAAAAQAAABkaXIvUEsBAhQDFAAAAAAAJFGPXaAHzbRNAQAATQEAAA0AAAAAAAAAAAAAAIABAAAAAG1hbmlmZXN0Lmpzb25QSwECFAMUAAAAAAAkUY9d9Jf8yQMAAAADAAAACQAAAAAAAAAAAAAAgAF4AQAAbW9kZWwuaWZjUEsBAhQDFAAAAAAAJFGPXQaZV5gDAAAAAwAAAAUAAAAAAAAAAAAAAIABogEAAHYucGRmUEsBAhQDFAAAAAAAJFGPXQaZV5gDAAAAAwAAAAUAAAAAAAAAAAAAAIAByAEAAGEucGRmUEsBAhQDFAAAAAAAJFGPXQAAAAAAAAAAAAAAAAQAAAAAAAAAAAAQAP1B7gEAAGRpci9QSwUGAAAAAAUABQAKAQAAEAIAAAAA";
const B2: &str = "UEsDBBQAAAAAACRRj130l/zJAwAAAAMAAAAJAAAAbW9kZWwuaWZjSUZDUEsBAhQDFAAAAAAAJFGPXfSX/MkDAAAAAwAAAAkAAAAAAAAAAAAAAIABAAAAAG1vZGVsLmlmY1BLBQYAAAAAAQABADcAAAAqAAAAAAA=";
const B3: &str = "UEsDBBQAAAAAACRRj10nD2UpGgAAABoAAAANAAAAbWFuaWZlc3QuanNvbnsiZm9ybWF0IjoieCIsInZlcnNpb24iOjF9UEsBAhQDFAAAAAAAJFGPXScPZSkaAAAAGgAAAA0AAAAAAAAAAAAAAIABAAAAAG1hbmlmZXN0Lmpzb25QSwUGAAAAAAEAAQA7AAAARQAAAAAA";
const B4: &str = "UEsDBBQAAAAAACRRj11Fy3GtUgAAAFIAAAANAAAAbWFuaWZlc3QuanNvbnsiZm9ybWF0IjogImNhZGNyYWZ0LXByb2plY3QtYnVuZGxlIiwgInZlcnNpb24iOiAxLCAibW9kZWwiOiB7ImZpbGUiOiAibm9wZS5pZmMifX1QSwECFAMUAAAAAAAkUY9dRctxrVIAAABSAAAADQAAAAAAAAAAAAAAgAEAAAAAbWFuaWZlc3QuanNvblBLBQYAAAAAAQABADsAAAB9AAAAAAA=";
const B5: &str = "bm90IGEgemlwIGF0IGFsbA==";
const MANIFEST1: &str = r##"{"format":"cadcraft-project-bundle","version":1,"generator":{"host":{}},"project":{},"model":{"file":"model.ifc"},"stories":[],"views":[{"id":"view-1","name":"Elev","path":[],"kind":"other","file":"v.pdf"},{"id":"view-2","name":"Plan","path":[],"kind":"other","file":"missing.dwg"}],"layouts":[{"id":"layout-1","name":"A-101","path":[],"pdf":"a.pdf","dwg":"a.dwg","drawings":[]},{"id":"layout-2","name":"A-102","path":[],"pdf":"a.pdf","drawings":[]}],"masters":[],"properties":{"groups":[],"definitions":[]},"classifications":[],"standards":{"layers":[{"name":"A-WALL"}],"layer_combinations":[],"pen_sets":[],"line_types":[],"fills":[],"surfaces":[],"composites":[],"materials":[]},"notes":["n1"]}"##;

#[test]
fn opening_a_bundle() {
    let o = open_bundle(&cc_takeoff::learn::from_base64(B1).unwrap_or_default()).unwrap_or_else(|e| panic!("open: {e}"));
    let want: serde_json::Value = serde_json::from_str(MANIFEST1).unwrap_or(serde_json::Value::Null);
    assert_eq!(cc_takeoff::jv::stringify(&o.manifest), cc_takeoff::jv::stringify(&want));
    assert!(o.notes.is_empty());
    assert_eq!(o.missing, ["missing.dwg", "a.dwg"]);
    assert!(o.skipped.is_empty());
    assert!(o.index.has("model.ifc"));
    match open_bundle(&cc_takeoff::learn::from_base64(B2).unwrap_or_default()) {
        Err(e) => assert_eq!(e["code"], "nomanifest"),
        Ok(_) => panic!("b2 opened"),
    }
    match open_bundle(&cc_takeoff::learn::from_base64(B3).unwrap_or_default()) {
        Err(e) => assert_eq!(e["code"], "format"),
        Ok(_) => panic!("b3 opened"),
    }
    match open_bundle(&cc_takeoff::learn::from_base64(B4).unwrap_or_default()) {
        Err(e) => assert_eq!(cc_takeoff::jv::stringify(&e), "{\"code\":\"nomodel\",\"entry\":\"nope.ifc\"}"),
        Ok(_) => panic!("b4 opened"),
    }
    match open_bundle(&cc_takeoff::learn::from_base64(B5).unwrap_or_default()) {
        Err(e) => assert_eq!(e["code"], "notzip"),
        Ok(_) => panic!("b5 opened"),
    }
}

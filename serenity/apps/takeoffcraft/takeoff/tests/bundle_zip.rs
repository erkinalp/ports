//! The bundle zip index (`bundle/read.js` `ZipIndex`) against zips the JS module read under node: the entries, the
//! skipped entry names, the sizes and the read errors (missing, encrypted, toolarge, method, notzip).

use cc_takeoff::bundle_zip::ZipIndex;

const ZIP1: &str = "UEsDBBQAAAAAAAdRj10B69yhMAAAADAAAAANAAAAbWFuaWZlc3QuanNvbnsiZm9ybWF0IjoiY2FkY3JhZnQtcHJvamVjdC1idW5kbGUiLCJ2ZXJzaW9uIjoxfVBLAwQUAAAACAAHUY9dQuxQiRIAAAAEAQAABwAAAGEvYi50eHTLSM3JyVdIKs1LyUlVyBiZHABQSwMEFAAAAAAAB1GPXQAAAAAAAAAAAAAAAAkAAABlbXB0eS50eHRQSwECFAMUAAAAAAAHUY9dAevcoTAAAAAwAAAADQAAAAAAAAAAAAAAgAEAAAAAbWFuaWZlc3QuanNvblBLAQIUAxQAAAAIAAdRj11C7FCJEgAAAAQBAAAHAAAAAAAAAAAAAACAAVsAAABhL2IudHh0UEsBAhQDFAAAAAAAB1GPXQAAAAAAAAAAAAAAAAkAAAAAAAAAAAAAAIABkgAAAGVtcHR5LnR4dFBLBQYAAAAAAwADAKcAAAC5AAAAAAA=";
const ZIP2: &str = "UEsDBBQAAAAAAAdRj137OSuCAwAAAAMAAAALAAAALi4vZXZpbC50eHRiYWRQSwMEFAAAAAAAB1GPXZJUqb4EAAAABAAAAAYAAABvay50eHRmaW5lUEsDBBQAAAAAAAdRj10AAAAAAAAAAAAAAAAEAAAAZGlyL1BLAQIUAxQAAAAAAAdRj137OSuCAwAAAAMAAAALAAAAAAAAAAAAAACAAQAAAAAuLi9ldmlsLnR4dFBLAQIUAxQAAAAAAAdRj12SVKm+BAAAAAQAAAAGAAAAAAAAAAAAAACAASwAAABvay50eHRQSwECFAMUAAAAAAAHUY9dAAAAAAAAAAAAAAAABAAAAAAAAAAAABAA/UFUAAAAZGlyL1BLBQYAAAAAAwADAJ8AAAB2AAAAAAA=";
const NOTZIP: &str = "aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSB6aXA=";
const ZIP4: &str = "UEsDBBQAAQAAAAdRj10B69yhMAAAADAAAAANAAAAbWFuaWZlc3QuanNvbnsiZm9ybWF0IjoiY2FkY3JhZnQtcHJvamVjdC1idW5kbGUiLCJ2ZXJzaW9uIjoxfVBLAwQUAAAACAAHUY9dQuxQiRIAAAAEAQAABwAAAGEvYi50eHTLSM3JyVdIKs1LyUlVyBiZHABQSwMEFAAAAAAAB1GPXQAAAAAAAAAAAAAAAAkAAABlbXB0eS50eHRQSwECFAMUAAEAAAAHUY9dAevcoTAAAAAwAAAADQAAAAAAAAAAAAAAgAEAAAAAbWFuaWZlc3QuanNvblBLAQIUAxQAAAAIAAdRj11C7FCJEgAAAAQBAAAHAAAAAAAAAAAAAACAAVsAAABhL2IudHh0UEsBAhQDFAAAAAAAB1GPXQAAAAAAAAAAAAAAAAkAAAAAAAAAAAAAAIABkgAAAGVtcHR5LnR4dFBLBQYAAAAAAwADAKcAAAC5AAAAAAA=";
const ZIP5: &str = "UEsDBBQAAAAAAAdRj10B69yhMAAAADAAAAANAAAAbWFuaWZlc3QuanNvbnsiZm9ybWF0IjoiY2FkY3JhZnQtcHJvamVjdC1idW5kbGUiLCJ2ZXJzaW9uIjoxfVBLAwQUAAAAYwAHUY9dQuxQiRIAAAAEAQAABwAAAGEvYi50eHTLSM3JyVdIKs1LyUlVyBiZHABQSwMEFAAAAAAAB1GPXQAAAAAAAAAAAAAAAAkAAABlbXB0eS50eHRQSwECFAMUAAAAAAAHUY9dAevcoTAAAAAwAAAADQAAAAAAAAAAAAAAgAEAAAAAbWFuaWZlc3QuanNvblBLAQIUAxQAAABjAAdRj11C7FCJEgAAAAQBAAAHAAAAAAAAAAAAAACAAVsAAABhL2IudHh0UEsBAhQDFAAAAAAAB1GPXQAAAAAAAAAAAAAAAAkAAAAAAAAAAAAAAIABkgAAAGVtcHR5LnR4dFBLBQYAAAAAAwADAKcAAAC5AAAAAAA=";

fn zip(b64: &str) -> Vec<u8> {
    cc_takeoff::learn::from_base64(b64).unwrap_or_default()
}

#[test]
fn the_zip_index() {
    let z1 = ZipIndex::open(&zip(ZIP1)).unwrap_or_else(|e| panic!("open: {e}"));
    assert_eq!(z1.names(), ["manifest.json", "a/b.txt", "empty.txt"]);
    assert!(z1.skipped.is_empty());
    assert_eq!(z1.size("manifest.json"), 48.0);
    assert_eq!(z1.size("a/b.txt"), 260.0);
    assert_eq!(z1.size("empty.txt"), 0.0);
    assert_eq!(z1.size("nope"), 0.0);
    assert!(z1.has("manifest.json") && !z1.has("nope"));
    let man = z1.read("manifest.json", f64::INFINITY).unwrap_or_default();
    assert_eq!(String::from_utf8_lossy(&man), "{\"format\":\"cadcraft-project-bundle\",\"version\":1}");
    let txt = z1.read("a/b.txt", f64::INFINITY).unwrap_or_default();
    assert_eq!(txt, "hello bundle ".repeat(20).into_bytes());
    assert!(z1.read("empty.txt", f64::INFINITY).unwrap_or_default().is_empty());
    assert_eq!(z1.read("nope", f64::INFINITY).err(), Some("missing"));
    assert_eq!(z1.read("a/b.txt", 5.0).err(), Some("toolarge"));
    // a skipped unsafe entry and a safe one
    let z2 = ZipIndex::open(&zip(ZIP2)).unwrap_or_else(|e| panic!("open: {e}"));
    assert_eq!(z2.names(), ["ok.txt"]);
    assert_eq!(z2.skipped, ["../evil.txt"]);
    assert_eq!(z2.size("ok.txt"), 4.0);
    assert_eq!(z2.read("ok.txt", f64::INFINITY).unwrap_or_default(), b"fine".to_vec());
    // not a zip
    assert_eq!(ZipIndex::open(&zip(NOTZIP)).err(), Some("notzip"));
    // an encrypted entry
    let z4 = ZipIndex::open(&zip(ZIP4)).unwrap_or_else(|e| panic!("open: {e}"));
    assert_eq!(z4.read("manifest.json", f64::INFINITY).err(), Some("encrypted"));
    assert!(z4.read("a/b.txt", f64::INFINITY).is_ok());
    // an unknown method
    let z5 = ZipIndex::open(&zip(ZIP5)).unwrap_or_else(|e| panic!("open: {e}"));
    assert_eq!(z5.read("a/b.txt", f64::INFINITY).err(), Some("method"));
    assert!(z5.read("manifest.json", f64::INFINITY).is_ok());
}

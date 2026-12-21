//! cloud-types.js (0.6 PF.2 / PF.3): the readable extensions, the scanner formats, the signatures and the accept list.

use cc_civil::cloud_types::{cloud_accept, cloud_native, cloud_signature, is_cloud_file, native_cloud, CLOUD_READ};

#[test]
fn the_point_cloud_file_types() {
    assert_eq!(CLOUD_READ, ["las", "laz", "xyz", "pts", "ply", "pcd", "ptx", "e57"]);
    let n = cloud_native();
    assert_eq!(n["rcp"]["name"], serde_json::json!("ReCap project"));
    assert_eq!(n["rcs"]["name"], serde_json::json!("ReCap scan"));
    assert_eq!(n["fls"]["name"], serde_json::json!("FARO scan"));
    assert_eq!(n["lgs"]["name"], serde_json::json!("Leica LGS"));
    assert_eq!(n["tzf"]["name"], serde_json::json!("Trimble scan"));
    assert_eq!(n["zfs"]["name"], serde_json::json!("Z+F scan"));
    assert_eq!(cloud_accept(), ".las,.laz,.xyz,.pts,.ply,.pcd,.ptx,.e57");
    // signatures
    assert_eq!(cloud_signature(Some(b"LASF\x01\x02")), Some("las"));
    assert_eq!(cloud_signature(Some(b"ASTM-E57")), Some("e57"));
    assert_eq!(cloud_signature(Some(b"ADOCTxxxx")), Some("rcs"));
    assert_eq!(cloud_signature(Some(b"LAS")), None, "a partial signature");
    assert_eq!(cloud_signature(Some(b"XXXX")), None);
    assert_eq!(cloud_signature(Some(b"")), None);
    assert_eq!(cloud_signature(None), None);
    // scanner formats: by extension (case-blind) or the ADOCT signature
    assert_eq!(native_cloud("scan.rcs", None), Some("rcs".to_string()));
    assert_eq!(native_cloud("scan.RCP", None), Some("rcp".to_string()));
    assert_eq!(native_cloud("scan.fls", None), Some("fls".to_string()));
    assert_eq!(native_cloud("scan.lgs", None), Some("lgs".to_string()));
    assert_eq!(native_cloud("scan.tzf", None), Some("tzf".to_string()));
    assert_eq!(native_cloud("scan.zfs", None), Some("zfs".to_string()));
    assert_eq!(native_cloud("scan.las", None), None, "a readable format is not a scanner format");
    assert_eq!(native_cloud("a.dat", Some(b"ADOCT")), Some("rcs".to_string()), "ADOCT whatever the name");
    assert_eq!(native_cloud("a.dat", Some(b"LASF")), None);
    assert_eq!(native_cloud("a.dat", None), None);
    assert_eq!(native_cloud("noext", None), None);
    assert_eq!(native_cloud("trail.", None), None);
    // isCloudFile
    for name in ["a.las", "a.LAZ", "a.xyz", "a.pts", "a.ply", "a.pcd", "a.ptx", "a.e57", "a.rcp", "a.FLS"] {
        assert!(is_cloud_file(name, None), "{name}");
    }
    for name in ["a.glb", "a.csv", "a.txt", "noext", "trail."] {
        assert!(!is_cloud_file(name, None), "{name}");
    }
    assert!(is_cloud_file("a.dat", Some(b"LASF...")), "the LAS signature");
    assert!(is_cloud_file("a.dat", Some(b"ASTM-E57")), "the E57 signature");
    assert!(is_cloud_file("a.dat", Some(b"ADOCT")), "the RCS signature");
    assert!(!is_cloud_file("a.dat", Some(b"XXXX")), "an unknown signature");
}

//! The pure helpers of `modeltakeoff/read.js` against the JS module run under node: MESH_BUDGET, box_mesh (v/i of a
//! 3×3×3 box), linear_class (the class patterns).

use cc_takeoff::jv::stringify;
use cc_takeoff::model_read::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_read_helpers() {
    assert_eq!(MESH_BUDGET, 1500000.0);
    let bm = box_mesh(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    let exp = want(
        r##"{"v":[1,2,6,0,0,1,4,2,6,0,0,1,4,5,6,0,0,1,1,5,6,0,0,1,4,2,3,0,0,-1,1,2,3,0,0,-1,1,5,3,0,0,-1,4,5,3,0,0,-1,4,2,3,1,0,0,4,5,3,1,0,0,4,5,6,1,0,0,4,2,6,1,0,0,1,5,3,-1,0,0,1,2,3,-1,0,0,1,2,6,-1,0,0,1,5,6,-1,0,0,1,5,3,0,1,0,1,5,6,0,1,0,4,5,6,0,1,0,4,5,3,0,1,0,1,2,6,0,-1,0,1,2,3,0,-1,0,4,2,3,0,-1,0,4,2,6,0,-1,0],"i":[0,1,2,0,2,3,4,5,6,4,6,7,8,9,10,8,10,11,12,13,14,12,14,15,16,17,18,16,18,19,20,21,22,20,22,23]}"##,
    );
    assert_eq!(stringify(&bm), stringify(&exp));
    assert_eq!(linear_class("IfcBeam"), true);
    assert_eq!(linear_class("IfcColumn"), true);
    assert_eq!(linear_class("IfcMember"), true);
    assert_eq!(linear_class("IfcPile"), true);
    assert_eq!(linear_class("IfcRailing"), true);
    assert_eq!(linear_class("IfcPipeSegment"), true);
    assert_eq!(linear_class("IfcDuctSegment"), true);
    assert_eq!(linear_class("IfcCableSegment"), true);
    assert_eq!(linear_class("IfcCableCarrierSegment"), true);
    assert_eq!(linear_class("IfcFlowSegment"), true);
    assert_eq!(linear_class("IfcReinforcingBar"), true);
    assert_eq!(linear_class("IfcTendon"), true);
    assert_eq!(linear_class("IfcBeamStandardCase"), true);
    assert_eq!(linear_class("IfcWall"), false);
    assert_eq!(linear_class("IfcSlab"), false);
    assert_eq!(linear_class("IfcDoor"), false);
    assert_eq!(linear_class("ifcBeam"), false);
}

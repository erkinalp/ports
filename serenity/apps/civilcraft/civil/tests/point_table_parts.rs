//! point-table.js's Worker blocks: `BlockWriter`, `pointBlocks`, `transferList`'s buffers and `PointTable.fromParts`
//! (the rows a page Worker sends to the open table).

use cc_civil::point_table::{point_blocks, BlockWriter, Parts, PointTable};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

#[test]
fn the_block_writer_point_blocks_and_from_parts() {
    // ---- pointBlocks over the point columns (5 rows, one dict of descriptions, names joined, two block references)
    let cols = json!({
        "count": 5,
        "x": [1, 2.5, -3, 4, 5], "y": [10, 20, 30, 40, 50], "z": [100, null, 102, null, 104],
        "names": ["1", "2", "A5", "2", "long name"],
        "descs": ["EP", "CURB", "DSG", "EP", ""],
        "blk": [2, { "src": "design" }, 4, { "name": "B" }]
    });
    let parts = point_blocks(&cols);
    assert_eq!(parts.dict, vec!["EP", "CURB", "DSG", ""]);
    assert_eq!((parts.count, parts.blocks.len()), (5, 1));
    let b = &parts.blocks[0];
    assert_eq!(b.n, 5);
    assert_eq!(b.x, vec![1.0, 2.5, -3.0, 4.0, 5.0]);
    assert_eq!(b.y, vec![10.0, 20.0, 30.0, 40.0, 50.0]);
    assert!(b.z[0] == 100.0 && b.z[1].is_nan() && b.z[2] == 102.0 && b.z[3].is_nan() && b.z[4] == 104.0, "z NaN = no elevation");
    assert_eq!(b.d, vec![0, 1, 2, 0, 3]);
    assert_eq!(b.nj, "12A52long name");
    assert_eq!(b.no, vec![0, 1, 2, 4, 5, 14], "the UTF-16 offsets of the names");
    assert_eq!(b.bk, vec![(2usize, json!({ "src": "design" })), (4usize, json!({ "name": "B" }))]);
    same(
        &parts.to_json(),
        &json!({
            "dict": ["EP", "CURB", "DSG", ""],
            "blocks": [{
                "n": 5, "x": [1, 2.5, -3, 4, 5], "y": [10, 20, 30, 40, 50], "z": [100, null, 102, null, 104],
                "d": [0, 1, 2, 0, 3], "nj": "12A52long name", "no": [0, 1, 2, 4, 5, 14],
                "bk": [2, { "src": "design" }, 4, { "name": "B" }]
            }],
            "count": 5
        }),
        "the parts as JSON",
    );
    assert_eq!(parts.transfer_lengths(), vec![40, 40, 40, 20, 24], "transferList's buffers (x, y, z, d, no)");
    // ---- PointTable.fromParts: the rows the Worker sent
    let t = PointTable::from_parts(&parts);
    same(
        &Value::Array(t.rows()),
        &json!([
            ["1", 1, 10, 100, "EP"],
            ["2", 2.5, 20, null, "CURB"],
            ["A5", -3, 30, 102, "DSG", { "src": "design" }],
            ["2", 4, 40, null, "EP"],
            ["long name", 5, 50, 104, "", { "name": "B" }]
        ]),
        "fromParts rows (z NaN is null, the blk kept)",
    );
    assert_eq!(t.names(), vec!["1", "2", "A5", "2", "long name"]);
    assert_eq!(t.index_of_name("2"), 1);
    assert_eq!([0, 1, 2, 3, 4].iter().map(|i| t.desc(*i).unwrap()).collect::<Vec<_>>(), vec!["EP", "CURB", "DSG", "EP", ""]);
    assert_eq!([0, 1, 2, 3, 4].iter().map(|i| t.z(*i)).collect::<Vec<_>>(), vec![Some(100.0), None, Some(102.0), None, Some(104.0)]);
    let g = t.get(2).expect("row 2");
    assert_eq!((g.n.as_str(), g.x, g.y, g.z, g.d.as_str()), ("A5", -3.0, 30.0, Some(102.0), "DSG"));
    assert_eq!(g.blk, Some(json!({ "src": "design" })));
    // ---- names and descs joined by NUL (the Worker's packed columns)
    let cols2 = json!({ "count": 3, "x": [1, 2, 3], "y": [4, 5, 6], "z": [null, null, null], "names": "a\u{0}b\u{0}c", "descs": "d1\u{0}d2\u{0}d2", "blk": [] });
    let p2 = point_blocks(&cols2);
    assert_eq!(p2.dict, vec!["d1", "d2"]);
    assert_eq!(p2.count, 3);
    assert_eq!(p2.blocks.len(), 1);
    assert_eq!(p2.blocks[0].nj, "abc");
    assert_eq!(p2.blocks[0].no, vec![0, 1, 2, 3]);
    assert_eq!(p2.blocks[0].d, vec![0, 1, 1]);
    assert!(p2.blocks[0].z.iter().all(|v| v.is_nan()), "all z NaN");
    let t2 = PointTable::from_parts(&p2);
    same(
        &Value::Array(t2.rows()),
        &json!([["a", 1, 4, null, "d1"], ["b", 2, 5, null, "d2"], ["c", 3, 6, null, "d2"]]),
        "fromParts rows of the packed columns",
    );
    // ---- BlockWriter: three rows added, a description repeated, one block reference
    let mut w = BlockWriter::new();
    w.add(1.0, 2.0, 3.0, "n1", "d1", None);
    w.add(4.0, 5.0, f64::NAN, "n2", "d2", Some(&json!({ "src": "design" })));
    w.add(7.0, 8.0, 9.0, "n3", "d1", None);
    let p = w.done();
    assert_eq!(p.dict, vec!["d1", "d2"]);
    assert_eq!((p.count, p.blocks.len()), (3, 1));
    let b = &p.blocks[0];
    assert_eq!(b.n, 3);
    assert_eq!(&b.x[..], &[1.0, 4.0, 7.0]);
    assert_eq!(&b.y[..], &[2.0, 5.0, 8.0]);
    assert!(b.z[0] == 3.0 && b.z[1].is_nan() && b.z[2] == 9.0, "the NaN z is kept as no elevation");
    assert_eq!(b.d, vec![0, 1, 0]);
    assert_eq!(b.nj, "n1n2n3");
    assert_eq!(b.no, vec![0, 2, 4, 6]);
    assert_eq!(b.bk, vec![(1usize, json!({ "src": "design" }))]);
    assert_eq!(p.transfer_lengths(), vec![24, 24, 24, 12, 16]);
    // ---- 4100 rows: a full block of BLOCK rows and the remainder in a second block
    let big: Value = {
        let xs: Vec<f64> = (0..4100).map(|i| i as f64).collect();
        let ys: Vec<f64> = xs.iter().map(|v| -v).collect();
        let names: Vec<Value> = xs.iter().map(|v| Value::String(cc_civil::js::num_to_string(*v))).collect();
        let descs: Vec<Value> = xs.iter().map(|_| Value::String("d".into())).collect();
        json!({ "count": 4100, "x": xs, "y": ys, "z": vec![f64::NAN; 4100], "names": names, "descs": descs, "blk": [] })
    };
    let bp = point_blocks(&big);
    assert_eq!(bp.count, 4100);
    assert_eq!(bp.blocks.iter().map(|b| b.n).collect::<Vec<_>>(), vec![4096, 4]);
    assert_eq!(bp.dict, vec!["d"]);
    assert_eq!(&bp.blocks[0].no[..4], &[0, 1, 2, 3]);
    assert_eq!(&bp.blocks[1].no[..3], &[0, 4, 8]);
    assert_eq!(bp.blocks[1].no.last().copied(), Some(16));
    assert_eq!(bp.blocks[0].nj.chars().count() > 0, true);
    assert_eq!(bp.blocks[1].nj, "4096409740984099");
    assert_eq!(bp.transfer_lengths().len(), 10, "transferList's buffers: five a block");
    let bt = PointTable::from_parts(&bp);
    assert_eq!(bt.count(), 4100);
    assert_eq!(bt.name(0).as_deref(), Some("0"));
    assert_eq!(bt.name(4096).as_deref(), Some("4096"));
    assert_eq!(bt.name(4099).as_deref(), Some("4099"));
    assert_eq!(bt.x(4099), 4099.0);
    assert_eq!(bt.y(4099), -4099.0);
    let _ = (Parts::default(), bp.to_json());
}

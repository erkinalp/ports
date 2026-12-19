//! The Info `/MarkupCraftShell` read/write (issues/calc/reason shell data).

use cc_io_markup::pages::blank_pdf;
use cc_io_markup::read::{OpenOpts, open_pdf};
use cc_io_markup::write::{WriteOpts, write_marked_up};
use cc_markup::model::Env;
use serde_json::json;

const NOW: f64 = 1_791_882_000_000.0;

#[test]
fn the_shell_travels_in_the_info_dictionary() {
    let base = blank_pdf(None, "x", NOW);
    let shell = json!({"issues": {"issues": [], "records": []}, "calcs": {"sheets": []}});
    let opts = WriteOpts { shell: Some(shell.clone()), now_ms: NOW, ..Default::default() };
    let (out, _) = write_marked_up(&base, &opts).unwrap();
    let mut env = Env { now_ms: NOW, count: 100_000, ..Env::default() };
    let r = open_pdf(&mut env, &out, &OpenOpts { file_id: "f1".into(), name: "x.pdf".into(), read_text: false }).unwrap();
    assert_eq!(r.shell, Some(shell));
    let opts2 = WriteOpts { shell: None, now_ms: NOW, ..Default::default() };
    let (out2, _) = write_marked_up(&out, &opts2).unwrap();
    let r2 = open_pdf(&mut env, &out2, &OpenOpts { file_id: "f1".into(), name: "x.pdf".into(), read_text: false }).unwrap();
    assert_eq!(r2.shell, None);
}

# DetailCraft

Steel and rebar detailing. This directory is DetailCraft's own code: its engine and its files, with no window in it.

| Directory | What it is |
|---|---|
| [`detail/`](detail/) | the engine: steel profiles, the model, connections |
| [`io-detail/`](io-detail/) | DetailCraft's files: IFC out, DSTV NC1 |

DetailCraft's interface (panels, tools, ribbon) is in [`studio/ui-egui`](../../studio/ui-egui/), with the interface of the
other apps; the code it shares with them is in [`lib/`](../../lib/). State on SerenityOS: [`../README.md`](../README.md).

DetailCraft here is at the level it was ported at, from the 0.5 app: see [`docs/roadmap.md`](../../docs/roadmap.md).

DetailCraft's assistant tools (`agents.js` `detailTools`, 0.16.0) are in [`detail/src/agents.rs`](detail/src/agents.rs):
all 32 tools, with their 0.16.0 definitions. `frame_break`, `connection_autopilot` and `usd_export` are registered but
return a "not ported" error; the engines they need are listed in [`docs/gaps.md`](../../docs/gaps.md) under "Against
0.16.0".

DetailCraft's weld list and spot-weld logic (`weld-list.js`, 0.16.0) is in [`detail/src/weld_list.rs`](detail/src/weld_list.rs):
weld QC cleaning and the connection/assembly/project lookup, weld list rows, CSV and JSON export, the spot-weld CSV
reader and the plate snap points (`plateShapes`, `snapPoint`, `planSpots`). Expected values are a Node run of the
reference (`detail/tests/data/weld_list_oracle.json`; the `weld_list` test). The Welds tab (`weld-ui.js`, slice DET-011)
and the model's edit methods and read cleaning (`model.js`, slice DET-022) are not ported yet; see
[`docs/gaps.md`](../../docs/gaps.md) under "Against 0.16.0".

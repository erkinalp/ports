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
reference (`detail/tests/data/weld_list_oracle.json`; the `weld_list` test). The Welds tab (`weld-ui.js`, slice DET-011) is not ported yet; the model's weld edits and read cleaning are in
`detail/src/model.rs` (DET-022); see [`docs/gaps.md`](../../docs/gaps.md) under "Against 0.16.0".

DetailCraft's foundation checks (`foundation.js`, 0.16.0) are in [`detail/src/foundation.rs`](detail/src/foundation.rs):
the strip footing under one wall per metre (`checkWallFooting`, with `checkFooting` handing it a single wall load and
noting a mixed wall/column footing), the flexible mat on elastic springs (`flexibleMat`: MITC4 plate mesh from the
frame library, Winkler node springs, service and strength sets, flexure, hogging, one-way shear and punching), the
lightweight factor (`lam0`) and the wall-load branch of `cleanLoad`/`cleanFoundation`. Expected values are a Node run of
the reference (`detail/tests/data/foundation_oracle.json`; the `foundation_016_oracle` test). The Foundation tab
(`foundation-ui.js`) is a UI slice and is not ported yet; see [`docs/gaps.md`](../../docs/gaps.md) under "Against
0.16.0".

DetailCraft's field connection and generator stair drawings (`drawings.js`, `field-details.js`, `solidview.js`, 0.16.0)
are in [`detail/src/drawings.rs`](detail/src/drawings.rs), [`detail/src/field_details.rs`](detail/src/field_details.rs)
and [`detail/src/solidview.rs`](detail/src/solidview.rs): one field sheet detail per like kind of site connection
(`fieldTypes` from `field-details.js`: parts, bolts, plates and site welds seen from the joint, its places by assembly
mark; `detailView`, `fieldWeld`, `leaderSpot` and the solid view with hidden edges, cuts and break lines), and the
generator stair's shop sheet (`stairSheet`: each flight's left stringer with its fixing holes and stations, the tread
detail with a folded pan's return, the nosing and the bolted end flange). `drawing_set` emits the field sheets after
the anchor plan and the stair sheets after the assemblies (`GA-`, `A-`, `ST-` numbers), and `build.rs` builds a
generator stair (`gen: 1`) through `steelstair::build`. Expected values are a Node run of the reference
(`detail/tests/data/drawings_oracle.json`; the `drawings_016_oracle` test). Generator stair records are read, saved and edited as such by the model
(DET-022); the Drawings UI's own changes are not ported yet; see [`docs/gaps.md`](../../docs/gaps.md) under "Against
0.16.0".

DetailCraft's concrete corbel checks (`corbel.js`, 0.16.0; MW.1055) are in [`detail/src/corbel.rs`](detail/src/corbel.rs):
`cleanCorbel`/`cleanCorbels` (every number clamped, bars kept only from `BARS`, at most 50, duplicate ids gaining an
`x`), `bendingSteel` and `checkCorbel` (ACI 318-19 16.5: `scope`, the horizontal force clamp, `shear-max`,
`shear-friction`, `bending`, `pull`, `main-steel`, `ties`, `outer-depth`, `bearing`, `bearing-edge` and the not-checked
notes) and `corbelDrawing` (the section to scale: outline, plate, load arrows, main bars, ties, dimensions, circles).
Expected values are a Node run of the reference (`detail/tests/data/corbel_oracle.json`; the `corbel_016_oracle` test).
The Corbels tab (`corbel-ui.js`) is not ported yet; the model reads and saves `state.corbels` (DET-022); see
[`docs/gaps.md`](../../docs/gaps.md) under "Against 0.16.0".

DetailCraft's connection autopilot (`autopilot.js`, 0.8 round 2 EG.73; EN bolt count 0.13 FX.745) is in
[`detail/src/autopilot.rs`](detail/src/autopilot.rs): `propose` (a connection at every joint with none yet — shear tabs
at beam ends on columns, end plates for moment beams on a flange, an end-plate upgrade when the web is too shallow,
base plates under columns that stand on the ground, free splices, brace gussets and mitres when asked — with the
rule and figures for each, and the joints left for the person: `moment-face`, `no-profile`, `no-fit`), `apply` (all of
them in one undo step), `autopilotProblems` (the left joints in the shared Problems shape, with the member's mark and
the English fallbacks), and the sizing (`boltFor`, `boltShearKN`, `boltEnKN`, `sizeShearTab`, `sizeEndPlate`,
`sizeBasePlate`, `baseColumns`, `reactionOf`; the project's EN code gives EN 1993-1-8 counts and EN params). Expected
values are a Node run of the reference (`detail/tests/data/autopilot_oracle.json`; the `autopilot_016_oracle` test,
including apply/undo through `Model`). The `connection_autopilot` assistant tool is wired to the module. The Autopilot
tab (`autopilot-ui.js`) is a deferred UI slice; see [`docs/gaps.md`](../../docs/gaps.md) under "Against 0.16.0".

DetailCraft's plate edge preparations and cone holes (`prep.js`, 0.16.0; FX.1153 / FX.1154) are in
[`detail/src/prep.rs`](detail/src/prep.rs): `cleanPrep`/`cleanCone`/`coneDepth`/`coneWall`/`coneProblem`/`prepProblem`
(the stored edge preparation and countersink records, their ranges and the reasons they do not fit), `prepGeo`,
`edgesOf`, `partPreps`, `partCones`, `prepMark`/`coneMark` and `mirrorPreps` (the edge geometry, marks and the
mirrored outline's edges), `sideText`/`typeText`/`prepText`/`coneText`, the list (`COLUMNS`, `prepRows`, `cellText`,
`prepCsv`, `prepJson`) and the DSTV NC and DXF texts (`ncPrepValues`, `ncNoteLines`, `dxfNotes`). Expected values are a
Node run of the reference (`detail/tests/data/prep_oracle.json`; the `prep_016_oracle` test). The Prep UI
(`prep-ui.js`), the drawings' preparation block (`prep-draw.js`) and the NC/DXF callers are not ported yet; the
model's read/save of `preps` and `hole.cone` and its edits (`addPrep`, `removePrep`, `setHoleCone`) are in
`detail/src/model.rs` (DET-022); see [`docs/gaps.md`](../../docs/gaps.md) under "Against 0.16.0".

DetailCraft's IFC profile outline reader (`ifc-outline.js`, 0.16.0; FX.852) is in
[`detail/src/ifc_outline.rs`](detail/src/ifc_outline.rs): `curveReader` over an abstract `OutlineSource` reads
`IfcPolyline`, `IfcIndexedPolyCurve` (line and three-point arc segments), `IfcCircle`, `IfcTrimmedCurve` (line and
circle bases) and `IfcCompositeCurve`, returning a closed loop of `[x, y, bulge?]` points, a circle, or none. Expected
values are a Node run of the reference (`detail/tests/data/ifc_outline_oracle.json`; the `ifc_outline_016_oracle`
test). The `IfcFile` adapter and the `ifc-import.js` callers (shaped plate profiles and voids) are not ported yet; see
[`docs/gaps.md`](../../docs/gaps.md) under "Against 0.16.0".

DetailCraft's rebar shop splicing (`nest-splice.js`, 0.16.0) is in
[`detail/src/nest_splice.rs`](detail/src/nest_splice.rs): `splice_zones` gives the safe zones along a mark's parts at
least `clear` away from holes, copes and welded parts (their section boxes projected onto the member's frame), and
`splice_bars` nests items longest first, cutting a piece longer than a bar in two or three inside its zones and giving
up the emptiest bar first when its cuts fit in what the others leave over, with at most `per` splices for every bar
saved; a spliced cut is `{ mark, length, of, seg, segs, at }` and items that cannot be cut are returned in `tooLong`.
Expected values are a Node run of the reference (`detail/tests/data/nest_splice_oracle.json`; the
`nest_splice_016_oracle` test). The `nest.js` callers (`nestBars`'s `splice` option, `piecesFromMarks`'s zones,
`spliceList` and the cut-list splice rows) are not wired to the module yet; see [`docs/gaps.md`](../../docs/gaps.md)
under "Against 0.16.0".

DetailCraft's remaining model work (`model.js`, 0.16.0) is in [`detail/src/model.rs`](detail/src/model.rs):
`modelFromImport` (a part an add-on importer read: members end to end along x a metre apart, a `fallback` custom
profile registered when the catalogue does not know one, a plate with its true contour given its outline's box and
plate name with the holes shifted onto the steel, holes on a face the profile does not have refused and counted, the
notes that said a contour was lost dropped for the parts whose contour came in, and `importLossCode`/`importLossText`
with the losses by reason); `readModel` cleaning the 0.14/0.16 records — a plate's edge preparations
(`cleanMemberPreps`: one per edge, ids `g<n>`), a hole's cone, the member `panel`, `gen` (kept while the plant id it
names is in the file) and `noLift` fields, generator stair records (the steel stair generator's `clean`), plant steel
records, `state.corbels`, `state.weldQc` and `state.spotWelds`, with the JS order of the optional state fields; and
the edit methods (`addPrep`, `removePrep`, `setHoleCone`, `setWeldClass`, `setWeldOverride`, `setWeldOverrides`,
`setWeldTreatments`, `addSpotWelds`, `removeSpotWelds`, `dropBuiltup`, `addMember`/`updateMember`'s
`panel`/`gen`/`noLift`, generator stairs through `addStair`/`updateStair` and the `stair.cleanStair` script op), all
through `Tx::call`. Expected values are a Node run of the reference (`detail/tests/data/model_oracle.json`; the
`model_016_tests`: 9 imports, 54 loss codes, 6 loss texts, 4 files read and 47 edits). Open: `olderCopy`; the add-on
importer callers (`addons.js`, `detailcraft.js`'s `openFromAddon`); `readModel` still does not read `keptMarks`,
`regs`, `problems`, `ids`, `analysis`, `erection`, `framing`, `calcs`/`reasons`/`docinfo`, `issuelog` or `pictures`;
no engine command or assistant tool calls the import or the new edits yet. With DET-022 finished, DetailCraft's
non-UI queue is complete and only UI slices remain; see [`docs/gaps.md`](../../docs/gaps.md) under "Against 0.16.0".

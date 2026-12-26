# CadCraft 0.16.0 gap pass — suite integration

Branch `feat/fp-suite-0.16-gaps` merges the 0.16.0 gap-pass slice branches into one suite branch on `main`
(`df41cd4b`, which carries the 0.16.0 slices and the FP17 CadCraft modules). The slice branches stay where they are;
this pass did not delete or rewrite them.

## Merge stack

| App | Branch / tip | Commits |
|---|---|---|
| MarkupCraft | `slice/w16-mrk001-base-content` `12a98438` | MRK-001..008, 010..015 (engine + UI) |
| TakeoffCraft | `slice/w16-tak001-agents` `3378c34d` | TAK-001..007 (engine + review fixes + UI) |
| ModelCraft | `slice/w16-moc001-print-split` `5e953833` (squashed tip `e961d9ab`) | MOC-001..012 |
| BimCraft | `slice/w16-bim001-family-model` `79155621` | BIM-001..009 |
| CivilCraft | `slice/w16-civ001-landxml` `98720fb9` | CIV-001..004, 006..012, 017 |
| DetailCraft | `slice/w16-det003-agents` `9d5635bb` | DET-003, 007..009, 013, 014, 017..019, 022 |
| PartCraft | `slice/w16-par001-ws-manufacture` `7a0de1bf` | PAR-001..012 |
| CadCraft | cherry-picks from `slice/w16-cad006-diagram` | CAD-012..015 only |
| Docs plan | `docs/replan-0.16` `ec851de7` | plan, worklists, queue |

Merge (or pick) commits, oldest first: MarkupCraft `b6d5624a`, TakeoffCraft `b00ca775`, ModelCraft `ba0bdd9f`,
BimCraft `106f9485`, CivilCraft `3f3e0fb3`, DetailCraft `40e07b87`, PartCraft `04f346e6`, CAD-012 `3ede2f59`,
CAD-013 `5f3944ee`, CAD-014 `d5c27acb`, CAD-015 `30303946`, docs plan `52413b4c`, then the integration fixes
`fefa6678` (INTEGRATION.1), `086818cd` (INTEGRATION.2) and `cecf7bfc` (TIDY.1).

**Not merged:** CAD-006..011 (diagram, metafile, ole) and CAD-016 (pdf-vector). Main's FP17.112/121/122/113 landed the
same modules; the overlapping slices were dropped and their docs entries excluded. CAD-016's in-progress work was
discarded.

## Merge resolution

- `CHANGELOG.md`, `docs/gaps.md`, `docs/forward-port-0.16.0.md`, per-app docs: union-merged; both sides' entries kept
  (`docs/gaps.md` keeps its FP17 entries and the whole "Against 0.16.0" section). The corrupted line the CAD-015 commit
  had captured was restored from its fix commit.
- `studio/ui-egui/src/pdfview.rs`: code union of the MarkupCraft (areacopy, touch) and TakeoffCraft
  (countall, learn) branches.
- `lib/manifold`: ModelCraft and PartCraft both ported Clipper2 offset. Kept PartCraft's `CrossSection::offset` /
  `Offset` (`inflate_paths_64`) and dropped ModelCraft's duplicate `ClipperOffset` / `inflate_paths_d`; the shared
  clipper helpers were deduplicated. Both offset oracles pass.
- CadCraft cherry-picks were cut from a branch carrying the superseded slices: their docs conflicts were resolved by
  keeping the target branch's docs and adding only each picked commit's own entries.
- `MOC-004` (4 commits) and `CAD-015` + its fix were squashed to one commit each; every slice id appears once
  (80 ids / 80 commits). All commits are authored and committed by Erkin Alp Güney <erkinalp9035@gmail.com>.
- `Cargo.lock` / `Cargo.toml` merged cleanly; `cargo metadata --lockfile` passes.

## Integration fixes

- **INTEGRATION.1** (`fefa6678`): `studio/ui-egui` LandXML export callers adapted to the 0.16 writer — alignment
  `cant`, feature lines and `Element::Spiral`'s `dir_in` (`civilexport.rs`, `civilpanel.rs`).
- **INTEGRATION.2** (`086818cd`): `CrossSection::try_offset` divides by the precision scale (as ModelCraft and the
  wasm oracle do); ModelCraft's exact-vertex oracle and PartCraft's slice oracle both pass.
- **TIDY.1** (`cecf7bfc`): the GIS import test expects the 0.16.0 `meters` wording.

## Verification

Host: `RUSTUP_TOOLCHAIN=1.99.1`, `RUSTFLAGS="-C opt-level=0 -C debuginfo=0"`, `CARGO_INCREMENTAL=0`, `-j 1`,
`RUST_MIN_STACK=8 GiB`, `taskset --cpu-list 0-4,6-31` (the machine's CPU 5 is faulty), shared target directory.

- `cargo fmt --all -- --check`: clean.
- `cargo metadata --format-version 1 --locked`: ok.
- `cargo check --workspace --locked`: exit 0.
- Merged-suite tests: `cc-manifold` (lib 32, cross_section_tree 3, golden 1, hostile 6, offset 1, offset_slice 1,
  doctest 1); `cc-cad-geom` arrays (lib 12, `arrays2` 8); `cc-engine --test arrays` (6); `cc-m3d --test model_extra`
  (18); `cc-bim libitem` (15); `cc-mcp --lib` (23); `cc-io-m3d --test print_split` (12); `cc-io-takeoff`
  export016/learn_page/countall_page (4+1+1); `cc-io-markup` (base_content, base_edit, base_lex_writer,
  base_content_writer, base_content_clip, pages_replace: 43); `cc-io-civil --test gis` (20). All pass.
- Not run on this host: the full `cargo test --workspace --locked` (flaky: random rustc/LLVM SIGSEGV/ICE) and the
  `cc-ui-egui` test target (four host crashes in `cc-civil` codegen; `cargo check --workspace` passes and each slice
  ran its own `cc-ui-egui --lib` tests).
- Text-integrity scan of all tracked text files: zero corrupt. `git fsck --connectivity-only --no-dangling`: clean.

## Open items

See `docs/gaps.md` ("Against 0.16.0") and each `docs/forward-port-<app>-*.md`. In short: CadCraft's remaining
`docs/port-worklist-0.16` modules; ModelCraft MOC-013..; BimCraft analysis-bim 2/2 and later; CivilCraft eg-agent,
ifc-civil/ifc-native, asbuilt, detention, drawing-arcs, featureline-pi, parcel-styles, site3d, civil-agent and the
river remainders; DetailCraft UI slices and `olderCopy`; PartCraft's remaining sheet-mesh installers, sheet-form
geometry and `Manifold::Project`; MarkupCraft and TakeoffCraft queues are complete, with the honest gaps recorded in
`docs/gaps.md`.

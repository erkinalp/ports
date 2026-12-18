# CadCraft 0.14 suite integration

Branch `feat/fp-suite-0.14` merges the seven 0.14 forward-port branches into one suite:

- `feat/fp-markupcraft-0.14` (base)
- `feat/fp-takeoffcraft-0.14`
- `feat/fp-modelcraft-0.14`
- `feat/fp-bimcraft-0.14`
- `feat/fp-civilcraft-0.14`
- `feat/fp-detailcraft-0.14`
- `feat/fp-partcraft-0.14`

The old helper worktrees (`*-helper`, `*-lead-1`, etc.) were left untouched; they are not part of the seven app branches.

## Merge resolution

- Shared `CHANGELOG.md`, `ROADMAP.md`, `docs/gaps.md` and `ASSETS.md` were union-merged so both apps' entries remain.
- The MarkupCraft and TakeoffCraft language catalogs were deep-merged (no differing keys).
- `markuparc.rs` keeps the MarkupCraft Arc UI and the shared `tkarc` module (MarkupCraft's file already contained the superset).
- `takeofftools.rs` takes the TakeoffCraft field set.
- `presenceoverlay.rs` takes the expanded TakeoffCraft implementation, which serves both apps' overlay data.
- `live.rs` makes the people-list presence and follow labels app-aware for both `markup` and `takeoff`.
- `lib.rs`/`pdfview.rs` keep both apps' state; the MarkupCraft-only UI state was renamed to `markup_class_ui`,
  `markup_presence_state`, `markup_presence_t`, `markup_follow` and `markup_follow_*` methods so it cannot collide with
  TakeoffCraft's `class_ui`, `presence_state`, `follow` and follow methods.
- MarkupCraft and TakeoffCraft keep separate page-size helpers (`page_size_of` and `takeoff_page_size_of`).

## Verification

- Immediately after merging MarkupCraft + TakeoffCraft, `cargo check -p cc-ui-egui --lib` passed.
- After the other five app branches were added, the same check reaches rustc's stack limit (SIGSEGV/abort even with a 60 GiB
  compiler stack on this 64 GiB machine); no type errors were reported before the abort. The individual forward-port
  branches had their own `cargo check -p cc-ui-egui --lib` runs before this integration.

The merge stack is therefore complete; the seven-app UI build still needs a compiler-stack/tidy pass (splitting the
shared UI crate or lowering its compile-time stack demand) before the suite can be declared build-verified.

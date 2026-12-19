# CadCraft 0.14 suite integration

Branch `feat/fp-suite-0.14` merges the seven 0.14 forward-port branches into one suite. The old helper worktrees
(`*-helper`, `*-lead-1`, etc.) were left untouched; they are not part of the seven app branches.

## Merge stack

| App | Branch merged | Merge commit |
|---|---|---|
| MarkupCraft | `feat/fp-markupcraft-0.14` (base, `0eb49fe1`) | — |
| TakeoffCraft | `feat/fp-takeoffcraft-0.14` | `2550774d` |
| ModelCraft | `feat/fp-modelcraft-0.14` | `f030e5cf` |
| BimCraft | `feat/fp-bimcraft-0.14` | `da532fd6` |
| CivilCraft | `feat/fp-civilcraft-0.14` | `d78f5900` |
| DetailCraft | `feat/fp-detailcraft-0.14` | `21cfc33d` |
| PartCraft | `feat/fp-partcraft-0.14` | `a16ad582` |

The shared-state tidy is `2ac9b164`. The original integration record commit was `aba0479a`; this document was refreshed
with the exact merge stack on 2026-12-19.

## Merge resolution

- Shared `CHANGELOG.md`, `ROADMAP.md`, `docs/gaps.md` and `ASSETS.md` were union-merged so every app's entries remain.
- The MarkupCraft and TakeoffCraft language catalogs were deep-merged (no differing keys).
- `markuparc.rs` keeps the MarkupCraft Arc UI and the shared `tkarc` module (MarkupCraft's file already contained the
  superset).
- `takeofftools.rs` takes the TakeoffCraft field set.
- `presenceoverlay.rs` takes the expanded TakeoffCraft implementation, which serves both apps' overlay data.
- `live.rs` makes the people-list presence and follow labels app-aware for both `markup` and `takeoff`.
- `lib.rs`/`pdfview.rs` keep both apps' state; the MarkupCraft-only UI state was renamed to `markup_class_ui`,
  `markup_presence_state`, `markup_presence_t`, `markup_follow` and `markup_follow_*` methods so it cannot collide with
  TakeoffCraft's `class_ui`, `presence_state`, `follow` and follow methods.
- MarkupCraft and TakeoffCraft keep separate page-size helpers (`page_size_of` and `takeoff_page_size_of`).

## Verification

- Immediately after merging MarkupCraft + TakeoffCraft, `cargo check -p cc-ui-egui --lib` passed.
- After the other five app branches were added, the same check reaches rustc's stack limit on this 64 GiB machine
  (SIGSEGV/abort at 32, 40 and 60 GiB compiler stacks); no type errors were reported before the abort. The individual
  forward-port branches had their own `cargo check -p cc-ui-egui --lib` runs before this integration.

The merge stack is therefore complete, but the seven-app UI build is not build-verified yet. The next tidy pass needs to
split the shared UI crate (or otherwise reduce its compile-time stack demand) before the full check can close.

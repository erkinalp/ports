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

All commits in this pass are authored and committed by Erkin Alp Güney (the pre-rewrite hashes remain in the local `backup/pre-authorfix-*` branches).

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

## Second suite pass (2026-12-21)

Branch `feat/fp-suite-0.14-next` continues from `5861dffd` (PR #2) on main. It adds a further round of the five
apps' 0.14 forward-ports (ModelCraft, BimCraft Path A and Path B, CivilCraft, DetailCraft, PartCraft), the roadmap
SP.3 wording change and the refreshed other-apps docs.

### Merge stack

| App | Branch merged | Merge commit |
|---|---|---|
| Docs refresh + SP.3 | on the suite branch | `08a08cff`, `5010b6f7` |
| ModelCraft | `feat/fp-modelcraft-0.14` (head `914ff46c`, `.168`) | `776336ce` |
| PartCraft | `feat/fp-partcraft-0.14` (head `8b54acc8`, `.114`) | `21c46ff1` |
| CivilCraft | `feat/fp-civilcraft-0.14` (head `8d03aaad`, `.141`) | `d00a9227` |
| DetailCraft | `feat/fp-detailcraft-0.14` (head `fe506b11`, `.131`) | `8b6a8c09` |
| BimCraft Path A | `feat/fp-bimcraft-0.14` (head `77d03444`, `.104`) | `2e376ff0` |
| BimCraft Path B | `feat/fp-bimcraft-0.14-b` (head `b7edc7fa`, `.234`) | `fa287763` |

The formatting tidy after the merges is `5ee8a9c1`; later docs/roadmap commits follow it. In total the branch carries 324 commits since `5861dffd`:
318 non-merge commits (311 app slices + SP.3 + the docs refresh + the fmt commit + four suite/roadmap doc commits) and the 6 merge commits.

### Merge resolution

- `CHANGELOG.md`: union of the ModelCraft `2026-12-21` entries with the SP.3 entry (ModelCraft merge), and the
  BimCraft heading range combined to `FP14.bimcraft.1–104, 201–234` with both Path A (`B80`–`B104`) and Path B
  (`B201`–`B234`) bullet blocks (Path B merge).
- `ROADMAP.md`: union of the ModelCraft / DetailCraft / BimCraft A / BimCraft B history lines.
- `docs/gaps.md`: the BimCraft paragraph merged into one: Path A's `B80`–`B104` additions followed by Path B's
  `B201`–`B234` entries before the shared `Open:` text.
- `apps/bimcraft/bim/src/lib.rs`: module declarations unioned in order (`export_collada` + `fee_time`;
  `frame_chart`, `frame_spectrum`, `furnish_model`, `guides_model`). The rest of `cc-bim` merged cleanly.
- `docs/forward-port-bimcraft-0.14.md`: auto-merged with both Path A and Path B rows (136 rows).
- `Cargo.lock`, `Cargo.toml`, `lib/interop` merged cleanly.
- The other four apps' branches merged without conflicts.

### Verification

- `cargo fmt --all -- --check`: clean after `5ee8a9c1`.
- Merged-suite tests on node1 under `flock`, `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`,
  `RUST_MIN_STACK=4294967296`, `CARGO_PROFILE_DEV_OPT_LEVEL=0`, one shared target directory:
  - `cargo test -p cc-bim --lib --locked`: **260 passed, 0 failed, 0 ignored** (15.37 s; Path A and Path B combined).
  - `cargo test -p cc-m3d --locked` (all tests, 93 test binaries): **178 passed, 0 failed**.
  - `cargo test -p cc-civil --locked` (all tests, 84 test binaries): **275 passed, 0 failed**.
  - `cargo test -p cc-io-civil --locked`: **58 passed, 0 failed, 2 ignored**.
  - `cargo test -p cc-detail --lib --locked`: **139 passed, 0 failed, 1 ignored** (53.87 s).
  - `cargo test -p cc-io-detail --locked`: **8 passed, 0 failed** (1.52 s). The first attempt hit the host's
    toolchain instability (rustc stack SIGSEGV while compiling `cc-bim`, then `rust-lld` SIGSEGV linking the test);
    the 8 GiB stack retry passed.
  - `cargo test -p cc-part --lib --locked`: **204 passed, 0 failed, 0 ignored** (91.72 s).
  - Total: **1,122 passed, 0 failed, 3 ignored**.
- Not run: `cc-ui-egui` builds/tests (recorded pending on these machines, as on the app branches) and clippy
  (pre-existing lint noise). The per-slice JS-oracle comparisons are the app branches' own tests and are unchanged.

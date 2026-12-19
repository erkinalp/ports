# The apps on SerenityOS

All eight CadCraft apps run on SerenityOS inside one program, `cadcraft-egui` (in [`../studio/`](../studio/)). A second program,
`cadcraft-serenity`, is CadCraft alone as a plain `LibGUI` window drawn on the CPU.

State on 2026-12-19. "Seen running" means started in a QEMU guest and looked at; it is not a test of every tool. The
guest runs below are from earlier dates; the 0.14 forward-port work is recorded in the linked docs and in
[`docs/suite-0.14.md`](../docs/suite-0.14.md).

| App | What it is | Seen running on SerenityOS | Level |
|---|---|---|---|
| CadCraft | 2D drafting and 3D modeling | 2026-12-11: new drawing, the PRO-cad1 ribbon, and the 0.14.0 commands READYOUTLINE, QRCODE, POLYGON Star, COPY Divide and LAYWALK typed at the command line | the 0.12.1 slices, the chosen 0.14.0 slices ([`docs/forward-port-0.14.0.md`](../docs/forward-port-0.14.0.md)) the 0.14.2 slices ([`docs/forward-port-0.14.2.md`](../docs/forward-port-0.14.2.md); the hole notes typed in a guest 2026-12-13) and the 0.15.0 slices ([`docs/forward-port-0.15.0.md`](../docs/forward-port-0.15.0.md); not yet typed in a guest); open items in [`docs/gaps.md`](../docs/gaps.md) |
| ModelCraft | 3D modeling for design | 2026-12-11: opened on its sample from its tile on the start screen | 0.14.0 forward-port ([`docs/forward-port-modelcraft-0.14.md`](../docs/forward-port-modelcraft-0.14.md)); merged on `feat/fp-suite-0.14` |
| BimCraft | BIM review and editing | 2026-12-06: its sample, drawn in a guest by the interface running without a window; not looked at in the window | 0.14.0 forward-port ([`docs/forward-port-bimcraft-0.14.md`](../docs/forward-port-bimcraft-0.14.md)); merged on `feat/fp-suite-0.14` |
| CivilCraft | Civil and site design | 2026-12-06: its sample, drawn in a guest by the interface running without a window; not looked at in the window | 0.14.0 forward-port ([`docs/forward-port-civilcraft-0.14.md`](../docs/forward-port-civilcraft-0.14.md)); merged on `feat/fp-suite-0.14` |
| DetailCraft | Steel and rebar detailing | 2026-12-06: its sample, drawn in a guest by the interface running without a window; not looked at in the window | 0.14.0 forward-port ([`docs/forward-port-detailcraft-0.14.md`](../docs/forward-port-detailcraft-0.14.md)); merged on `feat/fp-suite-0.14` |
| PartCraft | Parametric parts and assemblies | 2026-12-06: its sample, drawn in a guest by the interface running without a window; not looked at in the window | 0.14.0 forward-port ([`docs/forward-port-partcraft-0.14.md`](../docs/forward-port-partcraft-0.14.md)); merged on `feat/fp-suite-0.14` |
| MarkupCraft | Drawing review and markup | 2026-12-06: a PDF opened in the window | 0.14.0 forward-port ([`docs/forward-port-markupcraft-0.14.md`](../docs/forward-port-markupcraft-0.14.md)); merged on `feat/fp-suite-0.14` |
| TakeoffCraft | Quantity takeoff and estimating | 2026-12-06: a PDF opened in the window | 0.14.0 forward-port ([`docs/forward-port-takeoffcraft-0.14.md`](../docs/forward-port-takeoffcraft-0.14.md)); merged on `feat/fp-suite-0.14` |

Also checked in a guest on 2026-12-06, in the all-apps program: Open and Save through SerenityOS's own file dialogs
(a saved drawing was a valid DWG), the clipboard, the keyboard and resizing the window.

What each app's 0.14.0 forward-port covers is in its linked `forward-port-*-0.14.md` plan and in
[`docs/gaps.md`](../docs/gaps.md); the merge stack and current integration verification state are in
[`docs/suite-0.14.md`](../docs/suite-0.14.md). The start screen shows the install's version, 0.15.0, on every tile.

![CadCraft in a SerenityOS guest: a star and a QR code drawn with 0.14.0's commands](../docs/shots/serenity-cadcraft.png)

![ModelCraft in a SerenityOS guest, opened from the start screen](../docs/shots/serenity-modelcraft.png)

## Starting them

```sh
cadcraft-egui            # the start screen (CadCraft Studio)
cadcraft-egui --new      # CadCraft on a new drawing
cadcraft-egui --model    # ModelCraft on its sample
cadcraft-serenity        # the CadCraft-only window
```

## The code in this directory

One directory per app, holding that app's engine and its files:

| Directory | App |
|---|---|
| [`cadcraft/`](cadcraft/) | CadCraft, and the CadCraft-only SerenityOS program `cadcraft-serenity` (needs a SerenityOS with the LibGfx rotated-text patch: [`tools/port/RELEASE.md`](../tools/port/RELEASE.md)) |
| [`modelcraft/`](modelcraft/) | ModelCraft |
| [`bimcraft/`](bimcraft/) | BimCraft |
| [`civilcraft/`](civilcraft/) | CivilCraft |
| [`detailcraft/`](detailcraft/) | DetailCraft |
| [`partcraft/`](partcraft/) | PartCraft |
| [`markupcraft/`](markupcraft/) | MarkupCraft |
| [`takeoffcraft/`](takeoffcraft/) | TakeoffCraft |

The apps do not have a window each. Their interface is one crate, [`studio/ui-egui`](../studio/ui-egui/), and the
program that shows it is in [`../studio/`](../studio/). Code that more than one app uses is in [`../lib/`](../lib/).

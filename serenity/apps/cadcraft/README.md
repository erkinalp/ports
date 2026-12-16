# CadCraft

2D drafting and 3D modeling. This directory is CadCraft's own code: its engine and its files, with no window in it.

| Directory | What it is |
|---|---|
| [`cad/`](cad/) | the editable drawing: objects, layers, blocks, layouts |
| [`cad-geom/`](cad-geom/) | the drafting geometry: dimensions, units and the geometry the commands use |
| [`engine/`](engine/) | the session, every command, undo and recovery |
| [`io-cad/`](io-cad/) | reading and writing drawings: DWG and DXF in and out, SVG in, backups |
| [`lisp/`](lisp/) | CadCraft's LISP |
| [`gcons/`](gcons/) | 2D constraints and parameters on a drawing |
| [`cadcraft-serenity/`](cadcraft-serenity/) | the program `cadcraft-serenity`: CadCraft alone as a SerenityOS window drawn on the CPU |

CadCraft's interface (panels, tools, ribbon) is in [`studio/ui-egui`](../../studio/ui-egui/), with the interface of the
other apps; the code it shares with them is in [`lib/`](../../lib/). State on SerenityOS: [`../README.md`](../README.md).

On SerenityOS CadCraft takes chosen parts of the 0.14.0 release, of the 0.14.2 patch and of the 0.15.0 release; what is in and what is not:
[`docs/forward-port-0.14.0.md`](../../docs/forward-port-0.14.0.md),
[`docs/forward-port-0.14.2.md`](../../docs/forward-port-0.14.2.md),
[`docs/forward-port-0.15.0.md`](../../docs/forward-port-0.15.0.md) and [`docs/gaps.md`](../../docs/gaps.md).

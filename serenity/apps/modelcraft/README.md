# ModelCraft

3D modeling for design. This directory is ModelCraft's own code: its engine and its files, with no window in it.

| Directory | What it is |
|---|---|
| [`m3d/`](m3d/) | the 3D model kernel (models, meshes, solids, the vase, the lamp shade and night light, the photo match, the scatter copies, component attribute tables) |
| [`m3d-tools/`](m3d-tools/) | camera, inference, picking, the tools and the component attributes and formulas |
| [`m3d-files/`](m3d-files/) | opening and saving models, and the OpenUSD adapter (`usd_modelcraft`, over the shared cc-usd codec in `cc_detail`) |
| [`io-m3d/`](io-m3d/) | ModelCraft's file formats and solid tools (solids, print-split, channel-route, mold-solid, …) |

ModelCraft's interface (panels, tools, ribbon) is in [`studio/ui-egui`](../../studio/ui-egui/), with the interface of the
other apps; the code it shares with them is in [`lib/`](../../lib/). State on SerenityOS: [`../README.md`](../README.md).

ModelCraft here is at the level it was ported at, from the 0.5 app: see [`docs/roadmap.md`](../../docs/roadmap.md).

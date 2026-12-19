# PartCraft

Parametric parts and assemblies. This directory is PartCraft's own code: its engine and its files, with no window in it.

| Directory | What it is |
|---|---|
| [`part/`](part/) | the engine: the part document, parameters and configurations, sketches |

PartCraft's interface (panels, tools, ribbon) is in [`studio/ui-egui`](../../studio/ui-egui/), with the interface of the
other apps; the code it shares with them is in [`lib/`](../../lib/). State on SerenityOS: [`../README.md`](../README.md).

PartCraft's engine is complete at the 0.5 level; the 0.14.0 forward-port is under way in
[`docs/forward-port-partcraft-0.14.md`](../../docs/forward-port-partcraft-0.14.md) (the pure models landed so far
are in `cc-part`: the unit table and preference, configuration rules, the size reader and part units, the lean and
start offset, the My objects folder tree, and the undo reporter with the marking menu's pure part).

# Shared code

What more than one app uses: the math, the display model, the readers of other programs' files.

| Directory | What it is |
|---|---|
| [`geom/`](geom/) | points, vectors, transforms, tolerances |
| [`clock/`](clock/) | the host's clock and time zone |
| [`lang/`](lang/) | the words the apps speak (en, es-MX) |
| [`platform/`](platform/) | the thin OS layer: files, directories, time, environment (with a SerenityOS backend) |
| [`drawing/`](drawing/) | the 2D display model: spaces, layers, batches of lines, fills and texts |
| [`render/`](render/) | drawing to GPU buffers and draw calls |
| [`tools/`](tools/) | tool state machines: pointer events to actions |
| [`io-dwg/`](io-dwg/) | the DWG reader |
| [`io-ifc/`](io-ifc/) | the IFC reader |
| [`io-skp/`](io-skp/) | the SketchUp reader |
| [`manifold/`](manifold/) | mesh booleans (Manifold, ported to Rust) |
| [`proj/`](proj/) | coordinate reference systems (proj4js, ported to Rust) |
| [`print/`](print/) | one print job's settings and named presets (the Print dialog's model) |

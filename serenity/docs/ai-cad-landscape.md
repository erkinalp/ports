# Open-access AI-CAD work: landscape, licences, benchmark fixtures, beyond-minimum notes

Read 2026-12-15 while the 0.14 forward-port runs. Purpose: (1) know the state of the art so our own
benchmark fixtures follow the same shapes of task and scoring; (2) know which third-party data can
legally go into fixtures; (3) keep a list of "beyond minimum" improvements for after the port.
Nothing here changes the port's scope.

## 1. Drawing takeoff — the closest family to TakeoffCraft / MarkupCraft

- **Construction's Last Exam** (Togal.AI) — "a multimodal benchmark for quantity takeoff — wall
  centerlines, areas, and symbol search on construction drawings". 33 task instances, geometry-only
  release: 12 Areas (room, finish, and site regions), 12 Counting (symbol and fixture locate), 9
  Linear (wall runs, centerlines, building outlines, openings, boundary geometry). Answers are
  browsable at `cle.togal.ai/answers.html`; the score is the mean of Areas, Linear and Counting;
  the public mirror is <https://github.com/Togal-ai-Team/tle-bench-public> with the drawings and
  prediction assets in a Google Drive folder; each task ships `environment/manifest.jsonl` and the
  instances live under `tasks/<family>/t-<instance-id>/`. This is the shape our takeoff fixtures
  should copy: one task = one drawing + a question + expected geometry in PDF user space.
- Licence of the TLE repo/drawings was not verified here (the repo page did not show its licence in
  the fetched text) — check before reusing the actual PDFs. The *task format* and *metric* can be
  copied freely, and our own fixtures can be generated (vector PDFs with known geometry).

## 2. Programmatic / parametric CAD generation benchmarks

- **CAD-Recode** (ICCV 2025, open access:
  <https://openaccess.thecvf.com/content/ICCV2025/papers/Rukhovich_CAD-Recode_Reverse_Engineering_CAD_Code_from_Point_Clouds_ICCV_2025_paper.pdf>):
  reverse-engineers sketch-and-extrude CAD *code* from point clouds; ten-fold improvement in mean
  Chamfer Distance and >10% IoU on DeepCAD and Fusion360 vs the previous best. Evaluation pattern:
  execute the generated program, compare geometry (CD / IoU).
- **CADBench** (arXiv 2605.10873, <https://arxiv.org/abs/2605.10873>, project
  <https://anniedoris.github.io/CADBench/>): a unified benchmark for *multimodal CAD program
  generation*; 18,000 evaluation samples in six benchmark families; reports IoU measures.
- **BenchCAD** (arXiv 2605.10865, <https://arxiv.org/abs/2605.10865>): "industry-standard
  benchmark for programmatic CAD" — executable parametric programs from visual or textual input;
  beyond the outer shape it requires understanding 3D structure, inferring engineering parameters,
  and choosing CAD operations.
- **Text2CAD-Bench** (arXiv 2605.18430, <https://arxiv.org/abs/2605.18430>; dataset
  <https://huggingface.co/datasets/AICAD/Text2CAD-Bench>): benchmark for LLM-based
  text-to-parametric-CAD generation; targets the advanced features (fillets, patterns, …) the
  earlier benchmarks lacked. The HF dataset card says 600 human-curated examples in four levels;
  v1.0 (2026-02) released 30% of prompts for preview. The HF API record lists no licence tag, so
  check the dataset page before any reuse.
- **CADGenBench** (<https://github.com/huggingface/cadgenbench>): "a benchmark for AI-driven CAD
  generation and editing"; HF Space plus a submissions dataset.
- **CAD-Assistant** (<https://cadassistant.github.io/>): tool-augmented VLLMs that generate
  actions iteratively executed on a Python interpreter with the FreeCAD Python API — the
  "agent drives the CAD API" pattern. Our per-app `script` modules (cc_takeoff::script,
  cc_markup::script, cc_part::script, …) are exactly such a surface for benchmarks.
- Also seen: BrepGen (arXiv 2401.15563, B-rep diffusion), GenCAD (2409.16294), Text2CAD (NeurIPS
  2024, arXiv 2409.17106), CME-CAD (arXiv 2512.23333, Dec 2025 — multi-expert RL for CAD code).

## 3. Datasets and their licences

The clearest source is the Glasa Lab licence comparison (15 Nov 2026,
<https://glasalab.com/blog/cad-datasets-for-machine-learning>) — "seventeen public CAD datasets,
what is in each one, and what its licence actually says". Key facts from it:

| Dataset | Content | Licence | Commercial use |
|---|---|---|---|
| ABC (1M models) | B-rep STEP/Parasolid, meshes, Onshape FeatureScript | creators keep copyright (Onshape terms) | unclear |
| DeepCAD (178,238) | sketch-and-extrude sequences (JSON) | code MIT; data from Onshape | unclear |
| SketchGraphs (15M) | 2D sketches with constraint graphs | code MIT; creators keep copyright | unclear |
| Fusion 360 Gallery | 8,625 construction sequences; 8,251 assemblies | Autodesk non-commercial research only | no |
| Text2CAD (~170K models, 660K prompts) | DeepCAD models + text | CC BY-NC-SA 4.0 | no |
| CAD-Recode (~1M sequences) | procedural sketch-extrude sequences as Python code | CC BY-NC 4.0 | no |
| SldprtNet (242,606 parts) | .sldprt/STEP + parametric text + renders + NL | no dataset licence | no (treat as NC) |
| ShapeNet | meshes | non-commercial research/education | no |
| MFCAD (15,488) | synthetic B-rep STEP, 16 machining-feature face classes | MIT | yes |
| MFCAD++ (59,665) | synthetic B-rep STEP + B-rep graph files | CC BY (attribution) | yes |
| NIST MBE PMI test models | a few dozen native CAD + STEP AP242 with semantic PMI | "can be used without any restrictions"; acknowledgement asked | yes |
| Thingi10K (10,000) | 3D-printing meshes | per-model licences (10 kinds) | partly |
| ModelNet, MCB, CADParser, WHUCAD, HistCAD | meshes / SolidWorks / histories | none stated or unclear | unclear |

Rule from the article worth repeating: *a code licence is not a data licence*; and for Onshape-
derived data the platform terms reserve rights for pre-2018 documents with a LICENSE tab and for
paid users, so the datasets' status is unclear.

**Usable in our fixtures without a rights problem**: our own generated data (repo licence);
MFCAD (MIT); MFCAD++ (CC BY, attribution); the NIST PMI models (no restrictions, acknowledge).
Not usable: Fusion 360 Gallery, Text2CAD, CAD-Recode, ShapeNet, SldprtNet (non-commercial), and
the Onshape-derived ones until clarified.

## 4. BIM / AEC

- **BIMCompNet** — "Multimodal Dataset for Geometric Deep Learning in Building Information Model",
  ACM MM 2025 (<https://dl.acm.org/doi/10.1145/3746027.3758238>) — notes the absence of large
  labelled BIM datasets.
- **"Developing large language model for BIM-based design with domain…"** (arXiv 2602.20812) —
  argues the lack of BIM datasets and LLM evaluation benchmarks.
- aec-geometric-bench (<https://github.com/kamaienterprises/aec-geometric-bench>) — pointer only,
  content not retrieved.
- We already ship `apps/bimcraft/.../bimcraft-house.ifc` and have `cc-ifc`; an IFC fixture family
  can be built from our own small generated IFCs.

## 5. Fixture plan (to build while the port runs / right after)

Suggested home: a new top-level `benchmarks/` dir in this repo (its own README + a `LICENSES.md`
recording provenance of any third-party file). Fixtures are our own JSON/PDF/IFC/STEP files, so
they carry the repo licence; the *task shape* copies CLE (one folder per task, a manifest, geometry
or values as the answer).

Families and what they exercise:

1. `takeoff-linear` — wall centerlines / open polylines in PDF user space; answer = total length
   in the drawing's units. Covers TakeoffCraft's length calculation and `lencalc`.
2. `takeoff-areas` — closed polygons / rooms; answer = area (and gross/net where relevant).
3. `takeoff-counting` — placed symbols; answer = count per type; exercises `matchbox::suppress`,
   `legend::keep_best/tally`, `countall::decide/plan_items` (all pure now).
4. `part-script` — PartCraft: a part script (our script API) → expected signed volume, bbox,
   triangle count, closedness. This is the "execute the CAD program and compare geometry" style
   (CAD-Recode / CADBench / BenchCAD).
5. `model-swept` — slide/turn cases with expected closedness, volume (tolerance documented), bbox,
   step count — directly uses `cc_io_m3d::swept`.
6. `detail-checks` — footing / weld / frame / connection inputs → expected pass/fail + values
   (the "engineering parameters" axis of BenchCAD).
7. `civil-grading` — clip/merge/grading cases → expected volumes / areas.
8. `bim-ifc` — small IFC models → expected element/material/carbon/energy totals.
9. `markup-worksheet` — worksheet / table formula cases → expected CSV/XLSX/laid-out values.
   (Cheap: `worksheet.rs`, `tables_formula.rs` exist.)

Runner idea: one small binary (`tools/bench` or an ignored `#[test]` in a `bench` crate) that walks
`benchmarks/**/task.json`, runs the app's pure API, prints per-family pass/total and a mean score
(the CLE score = mean of families). Keep it dependency-free (serde_json is already there). Add
optional third-party fixtures later (MFCAD/MFCAD++ STEP, NIST PMI) with a provenance file.

## 6. Beyond-minimum improvements to keep in mind after the port

- Execution-based benchmark over the seven script APIs (CAD-Assistant style): one command-line
  entry point → run → compare → report; per-family scores with the CLE mean.
- Geometric invariants as standard oracles: closed/manifold, signed volume, bbox, face/edge
  counts — our tests mostly compare JSON exactly; add property tests for the geometry kernels.
- Swept solid: the volume tolerance was relaxed from the JS 0.01 mm³ to 1 mm³ because the manifold
  output mesh is coarser (19999.94 vs 20000). A benchmark family that measures volume error would
  keep that visible; tighten the mesh or the tolerance when the kernel allows.
- Fixture generator for takeoff drawings: vector PDFs with known rooms/wall runs/symbols (and a
  little noise), like CLE but ours.
- Metrics for symbol matching: precision/recall of counts at thresholds (we have the pure
  `decide`/`keep_best` pieces to score them).
- Licence hygiene: `benchmarks/LICENSES.md` with per-file provenance (MFCAD MIT; MFCAD++ CC BY
  attribution; NIST acknowledgement).

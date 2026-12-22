# CadCraft on SerenityOS

[CadCraft](https://getcadcraft.com) for [SerenityOS](https://serenityos.org): CadCraft Studio's start screen and all
eight apps as one native program, built from a Rust version of the apps. CadCraft itself is the JavaScript build;
this is a port, and it does not have everything the apps have.

| | |
|---|---|
| [`studio/`](studio/) | CadCraft Studio: the start screen, the interface of every app, and the programs you run |
| [`apps/`](apps/) | the eight apps, one directory each: their engines and their files |
| [`lib/`](lib/) | what the apps share: math, the display model, the DWG, IFC and SketchUp readers |
| [`addons/`](addons/) | add-ons (none ported yet) |
| [`tools/port/`](tools/port/) | building for SerenityOS: the target, the toolchain, the OS build, software OpenGL, the release script |
| [`packaging/serenity/`](packaging/serenity/) | the package, its installers and the SerenityOS port recipe |
| [`docs/`](docs/) | plans, gaps and progress; start with [`docs/gaps.md`](docs/gaps.md) |

**Version 0.16.0** (2026-12-22): CadCraft carries chosen parts of the 0.14.0, 0.14.2, 0.15.0 and 0.16.0 releases, not all of
any of them. Test packages have been built and run in guests; no package has been published. What a release takes is
in [`tools/port/RELEASE.md`](tools/port/RELEASE.md).

## Release notes

Every change, task by task, is in [CHANGELOG.md](CHANGELOG.md).

### 0.16.0 (2026-12-22)

Chosen parts of CadCraft 0.16.0 ([plan and what is left for later](docs/forward-port-0.16.0.md),
[open items](docs/gaps.md)).

- **New commands:** LEADER (LEAD), ATTOUT and ATTIN (block attribute values out to a file and back in), MLEADERSTYLE (the
  list), UCSICON and UCSMAN, PBTABLE (size tables of parametric blocks), NEWTEMPLATE.
- **Fixes and additions:** DIMREBUILD reads angular dimensions; block matching can ignore a plain text; leaders draw dot
  and open arrowheads and curves; the snap list Tab steps through is in the snap search.
- **Not in it:** pasting from the system clipboard, review links, embedding, text drawn by the graphics card, the new
  dialogs (multileader styles, coordinate systems, template, size-table grid), the PDF import's curves and fills, and the
  other seven apps' own changes.

### 0.15.0 (2026-12-16)

Chosen parts of CadCraft 0.15.0 ([plan and what is left for later](docs/forward-port-0.15.0.md),
[open items](docs/gaps.md)).

- **New commands:** LAYMCH and COPYTOLAYER move or copy objects to another layer, LAYDUP duplicates a layer, CHPROP
  and CHANGE set object properties, MOCORO moves, copies, rotates and scales in one command, SCRIPT runs a `.scr` file
  as one Undo step, BESTFIT moves a drawing onto surveyed points.
- **US survey feet** as a drawing unit, kept in DWG and DXF.
- **Fixes:** QR codes keep their timing squares; selection counts read "2 lines"; a plain list of aliases is read;
  one Undo takes back a whole command when the undo list is full.
- **Not in it:** text from lines, multiline editing, rulers and guides, blend modes and clipping masks, SVG and `.ai`
  export, and the new screen layouts and dialogs.
- **Checked:** the quality gate's tests pass (2,003); its dependency check is clean after the lockfile bumps and the
  accepted RUSTSEC-2026-0620 note in `deny.toml` (SP.5). Both programs start in two of three test images; in the third,
  without the LibGfx patch, only CadCraft Studio does. The new commands have not been typed in a SerenityOS guest.

### 0.14.2 (2026-12-13)

Chosen parts of the CadCraft 0.14.2 patch ([details](docs/forward-port-0.14.2.md)): hole, thread, counterbore and
countersink notes; UNITS says that angles stay in degrees; Report a problem in the title bar.

### 0.14.0 (2026-12-11)

Chosen parts of CadCraft 0.14.0 ([details](docs/forward-port-0.14.0.md)): new drawing tools, layer tools, selection
sets, dimensions, viewports and files, and a start screen that follows Studio 0.14.0.

The programs are built on Linux and tested there; SerenityOS cannot build them itself.

Status of the Rust version as a whole: [ROADMAP.md](ROADMAP.md) and [docs/roadmap.md](docs/roadmap.md).

## Clone and run

This is the way it was run on 2026-12-11, on Linux (WSL 2 on Windows 11), command for command. It needs three files:

| File | Where it comes from today |
|---|---|
| the CadCraft package, `cadcraft-serenity-<version>-x86_64-serenity.tar.gz` | not published yet: [build it](#build-the-package) |
| a SerenityOS disk image, `disk.ext2` | a SerenityOS build makes it |
| that build's kernel, the file `Kernel` | the same build, `Build/<arch>/Kernel/Kernel` |

and on the Linux machine QEMU with KVM, `e2fsprogs`, Python 3 and ImageMagick. Nothing is compiled.

```sh
git clone https://github.com/getcadcraft/ports
cd ports/serenity

# 1. work on a copy of the image, so the original stays as it was
cp --sparse=always /path/to/disk.ext2 ~/cadcraft-try.ext2

# 2. install the package into the copy
packaging/serenity/install-into-image.sh --image ~/cadcraft-try.ext2 \
    --tarball /path/to/cadcraft-serenity-0.15.0-x86_64-serenity.tar.gz

# 3. start SerenityOS from the copy, open CadCraft Studio in it, and leave it running
tools/port/e2e.py --disk ~/cadcraft-try.ext2 --kernel /path/to/Kernel \
    --command /bin/cadcraft-egui --no-canvas-check --settle 25 --shot studio.png --keep --vnc 0
```

Step 3 takes about 40 seconds. It starts QEMU, waits for the desktop, types the command into Terminal, saves a
screenshot as `studio.png`, and ends with:

```
e2e: PASS (canvas check skipped)
e2e: QEMU left running, QMP /tmp/cadcraft-e2e-…/qmp.sock, serial /tmp/cadcraft-e2e-…/serial.log
e2e: its screen is on VNC: host 127.0.0.1, port 5900 (no password)
e2e: stop it with: kill <number>
```

- **To use it**, connect a VNC viewer to host `127.0.0.1`, port `5900`, no password. Host and port are two fields
  in most viewers; `127.0.0.1:5900` typed into the host field does not work in all of them. Under WSL the viewer can
  run on the Windows side with the same address.
- **To stop it**, run the `kill` line it printed.
- The lines QEMU prints at the start (`multiboot knows VBE. we don't`, two `pw.conf` lines about `client.conf`) are
  harmless.
- QEMU needs `/dev/kvm`. If your user is in the `kvm` group but the shell does not have the group yet, wrap step 3:
  `sg kvm -c "tools/port/e2e.py …"`.

In SerenityOS, from the Start menu under Graphics or from Terminal:

| Start menu | Terminal | What opens |
|---|---|---|
| CadCraft Studio | `cadcraft-egui` | the start screen with all eight apps |
| | `cadcraft-egui plan.dwg` | the file, in the app that reads it |
| CadCraft | `cadcraft-serenity plan.dxf` | CadCraft alone |

CadCraft Studio draws with software OpenGL and takes some seconds to appear.

If you start SerenityOS your own way instead of step 3, steps 1 and 2 are all that is needed: the Start menu
entries are in the image after step 2.

Which SerenityOS commits this has run on, and what does not work there:
[`tools/port/RELEASE.md`](tools/port/RELEASE.md). The CadCraft-only program needs a SerenityOS with the LibGfx
patch in [`tools/port/`](tools/port/PAINTER-ROTATED-TEXT.md); CadCraft Studio does not.

## Build the package

A clone alone cannot build the package: the build machine (Linux) needs a setup that is made once. On a machine
without it, `tools/port/release.sh` stops at the first missing piece and says so. To see everything a machine has
and lacks:

```sh
tools/port/provision/check.sh      # each piece: ok, or MISSING with the command that makes it
```

The setup is SerenityOS built from source at a pinned commit (this is also where the disk image and the kernel
come from), a Rust toolchain with a patched standard library, and LLVM, libc++ and Mesa built for SerenityOS: the
pieces and their order are in [`tools/port/provision/README.md`](tools/port/provision/README.md), then
[`tools/port/softgl/build.sh`](tools/port/softgl/build.sh). On the machine the packages are built on it takes 9.6 GB.
That machine was set up by hand before the `provision` scripts existed; the scripts are a contributor's and have not
been run from nothing there. Once the setup is in place:

```sh
tools/port/release.sh 0.15.0       # builds both programs and dist/cadcraft-serenity-0.15.0-x86_64-serenity.tar.gz
```

Measured on 2026-12-11 on that machine, from a fresh clone of this repository: 287 s at 8 jobs for both programs, the
package (65 MB) and a start of each program in the test image. `OSMESA_DIR` was set, because Mesa is built in a
different folder there than `softgl/build.sh` uses.

## Install a built package

Once you have the package, installing needs no compiler and no SerenityOS source tree:
[`packaging/serenity/README.md`](packaging/serenity/README.md).

- **Into a disk image, from Linux**: `packaging/serenity/install-into-image.sh`, as in step 2. This is the normal
  way, because a running SerenityOS mounts `/bin` read-only.
- **Into a SerenityOS root you can write**: unpack the package and run its `./install.sh --root <dir>`.

Both write the `/usr/Ports/installed.db` line that `PackageManager -l` lists.

## Work on the code

```sh
cargo xtask ci                 # the quality gate; run it on Linux before a commit
```

The toolchain is pinned in `rust-toolchain.toml`. Agents: read [AGENTS.md](AGENTS.md).

## Licence

Apache-2.0. See [LICENSE](LICENSE), [NOTICE](NOTICE) and [THIRD_PARTY.md](THIRD_PARTY.md).

# CadCraft ports

[CadCraft](https://getcadcraft.com) on platforms the main apps do not reach. One directory per platform.

| Platform | Directory | Version and state (2026-12-16) |
|---|---|---|
| [SerenityOS](https://serenityos.org) | [`serenity/`](serenity/) | CadCraft Studio's start screen and all eight apps run as one native program. **0.15.0** ([release notes](serenity/README.md#release-notes)). CadCraft carries chosen parts of 0.14.0, 0.14.2 and 0.15.0; the other seven apps are at the level they were ported at. Test builds only: no package has been published. |

Inside a platform's directory is the code people clone to build and run:

| Directory | What it holds |
|---|---|
| [`serenity/studio/`](serenity/studio/) | CadCraft Studio: the start screen, the interface of every app, and the programs you run |
| [`serenity/apps/`](serenity/apps/) | the eight apps, one directory each: their engines and their files |
| [`serenity/lib/`](serenity/lib/) | what the apps share |
| [`serenity/addons/`](serenity/addons/) | add-ons (none ported yet) |

How to clone, build and run: [`serenity/README.md`](serenity/README.md).

## Where this came from

This repository continues [`getcadcraft/cadcraft-rust`](https://github.com/getcadcraft/cadcraft-rust), which was
archived on 2026-12-11 and keeps its pull requests and branches. Its whole history is here: the same commits, with the same
authors and dates. Until 2026-12-11 the tree sat at the top of that repository; commit `REPO.1` moved it under
`serenity/` without changing a file, and `REPO.5` sorted the
crates into `studio/`, `apps/<app>/` and `lib/`, so `git log --follow` and `git blame` reach the earlier history.

## Licence

Apache-2.0. See [LICENSE](LICENSE), and [`serenity/NOTICE`](serenity/NOTICE) and
[`serenity/THIRD_PARTY.md`](serenity/THIRD_PARTY.md) for what the builds include.

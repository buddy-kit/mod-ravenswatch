# Ravenswatch plugin for Buddy

This repository is the standalone plugin, preserving the upstream Ravenswatch Buddy recorder, analytics and original egui review. The fork's code and license notices remain intact; its legacy packaging scripts remain available for standalone installation if needed. The Buddy host starts the independent executable, rather than using unstable Rust dynamic-library ABI.

## Discovery

`cargo run --locked --features desktop -- --buddy-plugin-info` prints one JSON line (`id`, `version`, `api`) and exits without opening the game, changing settings, starting a recorder or opening a window. `plugin.json` is the source metadata; version tracks the Cargo package version. `desktop,buddy-plugin-ui` are the package build features because Windows must retain stdout for the discovery probe and embedded UI transport. During development, `desktop` alone still enables the original standalone viewer. To compile any feature combination, check out the Buddy SDK as sibling `../Buddy` (the release workflow pins its revision). The distributed executable needs no source checkout.

Original report support is available as the `report-index` feature (headless archive parser) and through `plugin::ReportViewer` (`desktop`, same renderer on native and WASM). These modules retain the existing report archive integration. The general Buddy host must implement the report transport and WASM composition contract; the standalone executable itself does not send reports merely by being discovered or launched.

## Experimental embedded UI process

`ravenswatch-buddy --buddy-plugin-ui` uses the original Ravenswatch desktop view, fonts and theme in its own egui Context and serves Buddy SDK frame protocol v1 over stdin/stdout. An explicit `--library PATH` may follow to open an imported recording library. This is a frame-only experimental UI adapter; native secondary viewports, clipboard/output commands and the host report service are not yet carried by this transport. Launch the standalone viewer for its full native capabilities; the default CLI behavior remains unchanged. No Rust dynamic-library ABI is used.

## Release contract

The build hook is `scripts/build-plugin.py --target <Rust target triple> --stage <absolute directory>`. It copies the executable, documentation and required license notices. Ravenswatch's own game-derived textures are not redistributed. Its embedded Chronicle font and reference catalog travel with the binary.

Supported targets:

- `x86_64-pc-windows-msvc` — `ravenswatch-buddy.exe`
- `x86_64-unknown-linux-gnu` — `ravenswatch-buddy`
- `aarch64-apple-darwin` — `ravenswatch-buddy`
- `x86_64-apple-darwin` — `ravenswatch-buddy`

The shared Buddy release wrapper generates root `manifest.json`, a uniform `buddy-plugin-ravenswatch-<version>-<target>.zip` for every platform, checksums, and `plugin-release.json`. The host can install from those archives without depending on Ravenswatch-specific package formats. Use the exact immutable Buddy commit or tag; no source checkout is needed at runtime.

The active `.github/workflows/release.yml` invokes `buddy-kit/buddy/.github/workflows/plugin-release.yml@v-ci-1` with the separate immutable SDK pin `buddy_ref: v0.1.0`. Publish the Buddy source and this SDK tag first, then publish the Ravenswatch source and tag. Manual dispatch builds and tests artifacts without creating a release; an exact plugin-version tag permits release publication. The optional narrowly scoped `BUDDY_READ_TOKEN` secret is needed only if the SDK repository is private. Neither repository has been published by this local setup.

Original recorder/viewer upstream: [pegasd/mod-ravenswatch-buddy](https://github.com/pegasd/mod-ravenswatch-buddy). The new plugin homepage is [buddy-kit/mod-ravenswatch](https://github.com/buddy-kit/mod-ravenswatch).

The existing CI verifies Rust builds and tests independently and does not publish the old standalone installer on new plugin-version tags. Do not publish until the shared release workflow is available.

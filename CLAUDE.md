# CLAUDE.md

This file provides guidance to AI coding agents (Claude Code, OpenCode, GitHub Copilot, Codex) working in `star-paws`.

## Repository Overview

`star-paws` (**Star Paws: Kasimir's Holiday Run**) is a standalone pure-Rust **3D WebAssembly + WebGL2 Arcade Space Shooter** deployed on **SAP BTP Cloud Foundry** via [`sap-tutorials/sap-btp-rs`](https://github.com/sap-tutorials/sap-btp-rs):

- **`crates/star-paws-wasm/`** — Client 3D game engine (`wasm32-unknown-unknown` + `+simd128`, `#![forbid(unsafe_code)]`, `web-sys` WebGL2 `#version 300 es` + WebAudio procedural synthwave).
- **`bins/star-paws-btp/`** — Standalone BTP Cloud Foundry static & operational HTTP server (`binary_buildpack`, `cflinuxfs5`, `64M` RAM, static `x86_64-unknown-linux-musl` binary) built on `sap-btp-env`, `sap-btp-observability`, and `sap-xs-router`.
- **`site/`** — `xs-app.json` security/routing descriptor (`'wasm-unsafe-eval'` CSP) and `static/` frontend shell + pre-baked `.spmesh` 3D models, `2048×2048` texture atlases, and Co-Pilot WebP portraits.
- **`tools/`** — Offline Python/Blender 5.3+ asset generators (`generate_textures.py`, `export_blender.py`, `pack_portraits.py`).

## Engineering Guardrails

1. **No `unsafe` code:** `[workspace.lints.rust] unsafe_code = "forbid"` applies across both server and WASM crates.
2. **Pure-Rust TLS & crypto:** Inherited via `sap-btp-rs` (`rustls` + `ring`, zero OpenSSL/CMake dependencies) so static `x86_64-unknown-linux-musl` builds succeed cleanly.
3. **Never leak secrets or local user paths:** `/diagnostics` never serializes service credentials; offline `tools/` scripts resolve source art directories from environment variables or CLI flags rather than hardcoded user paths.
4. **Cache busting:** Bump `ASSET_VER` in `site/static/app.js` and query strings in `site/static/index.html` whenever changing `.wasm`, `.spmesh`, or `.webp` assets.

## Essential Commands

```sh
# Format, lint (host + wasm32), shellcheck, and run unit tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -p star-paws-wasm -- -D warnings
cargo test --workspace
shellcheck scripts/*.sh

# Build WASM bundle into site/static/pkg/
bash scripts/build-wasm.sh

# Package Cloud Foundry MTA (.mtar) and deploy to tutorial-system / prod
mbt build -t mta_archives
cf deploy mta_archives/star-paws_0.1.0.mtar -e mta-prod.mtaext --strategy blue-green --skip-testing-phase
```

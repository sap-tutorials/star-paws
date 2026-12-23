# Star Paws: Kasimir's Holiday Run

[![CI](https://github.com/sap-tutorials/star-paws/actions/workflows/ci.yml/badge.svg)](https://github.com/sap-tutorials/star-paws/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.88+](https://img.shields.io/badge/MSRV-1.88-orange.svg)](Cargo.toml)

A standalone, pure-Rust **3D WebAssembly + WebGL2 Arcade Space Shooter** built as a holiday gift for the SAP Developer Community — starring **Kasimir the Cat** in the **Sleigh-Fighter Mk. IX** alongside **21 SAP Developer Advocate Co-Pilots**, served on **SAP BTP Cloud Foundry** via [`sap-tutorials/sap-btp-rs`](https://github.com/sap-tutorials/sap-btp-rs).

---

## Architecture & Highlights

- **100% Safe Pure-Rust Stack (`#![forbid(unsafe_code)]`, Edition 2024):**
  - **Client (`crates/star-paws-wasm`):** `~121 KB` gzipped `.wasm` binary (`wasm32-unknown-unknown` + `+simd128`), custom WebGL2 (`#version 300 es`) pipeline with ray-cast Holiday Nebulae, Ringed Ice Planet, `2048×2048` Cartoon Squadron Livery UV atlases, cel-band + comic-ink silhouette shading, single-draw-call GPU-instanced streaking stars/lasers/explosions, selective emissive Bloom, optional **8-Bit NES / Atari 2600 CRT** mode, and procedural WebAudio *Carol of the Bells* synthwave + SFX.
  - **Server (`bins/star-paws-btp`):** Built on `sap-btp-env`, `sap-btp-observability`, and `sap-xs-router` (`xs-app.json` CSP with `'wasm-unsafe-eval'`, `ETag`/`304`, Gzip compression, `/health/live`, `/health/ready`, and secret-redacted `/diagnostics`). Deploys as a single static `x86_64-unknown-linux-musl` binary in **`64M` RAM** on `cflinuxfs5` / `cflinuxfs4`.
- **100% Serverless Persistence:** Local Top-10 Hall of Fame, Co-Pilot Completion Stars, and a client-side downloadable **Holiday Pilot Score Card (PNG)**.
- **Cross-OS & Mobile Ready:** Desktop Mouse + `WASD`/Arrows, HTML5 Gamepad, and auto-detected Mobile Virtual Thumbstick + Arcade Buttons.

---

## Quick Start (Local Development)

```sh
# 1. Build the WebAssembly client into site/static/pkg/
bash scripts/build-wasm.sh

# 2. Format, lint, and run all workspace tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 3. Launch the standalone BTP Rust web server locally (http://localhost:8080)
cargo run -p star-paws-btp
```

---

## Deploy to SAP BTP Cloud Foundry (`tutorial-system` / `prod`)

### Option A — Interactive PowerShell Deploy (SSO Supported)

```powershell
# Targets https://api.cf.eu10-005.hana.ondemand.com (org: tutorial-system, space: prod),
# prompts for `cf login --sso` if your token expired, builds the .mtar, runs blue-green deploy,
# and verifies /health/ready:
.\scripts\deploy-cf.ps1 -Space prod
```

### Option B — Manual MTA CLI

```sh
mbt build -t mta_archives
cf target -a https://api.cf.eu10-005.hana.ondemand.com -o tutorial-system -s prod
cf deploy mta_archives/star-paws_0.1.0.mtar -e mta-prod.mtaext --strategy blue-green --skip-testing-phase -f
```

### Option C — GitHub Actions (`Deploy to SAP BTP Cloud Foundry`)

Trigger `.github/workflows/deploy-btp.yml` via **Actions → Deploy to SAP BTP Cloud Foundry → Run workflow** (`space: prod` or `dev`). Configure `CF_USERNAME` and `CF_PASSWORD` (and optional `CF_ORIGIN`) secrets in the `btp-prod` / `btp-dev` GitHub Environments, or download the built `star-paws-mtar` workflow artifact directly.

---

## Asset Regeneration Tools (`tools/`)

Pre-built `.spmesh` 3D models, `2048×2048` texture atlases, and `256×256` WebP portraits are committed under `site/static/assets/` so CI and contributors can build without Blender. To regenerate them:

- `python tools/generate_textures.py` — Generates `hero_holiday_atlas.webp` and `cosmic_krampus_atlas.webp`.
- `tools/export_blender.py` — Non-destructively builds and exports all 10 high-poly `.spmesh` (`SPMS v2`) 3D models via Blender 5.3+.
- `python tools/pack_portraits.py` — Crops and packs the 21 Developer Advocate WebP portraits, Kasimir HUD emblem, and OpenGraph preview card.

---

## Licensing

Copyright 2026 SAP SE or an SAP affiliate company and star-paws contributors. Please see our [LICENSE](LICENSE) for copyright and license information. Detailed information including third-party components and their licensing/copyright information is available [via the REUSE tool](https://api.reuse.software/info/github.com/sap-tutorials/star-paws).

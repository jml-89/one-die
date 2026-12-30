# one-die

A minimalist 3D WebGL2 game written in pure Rust and WebAssembly.

One die. Living risograph ink on warm cotton paper. Tap to roll. No UI.

## Philosophy

Too many dice-based roguelikes bury the object itself under rules, pools, counters, and chrome. This first vertical strips everything back to the single irreducible core: one tactile 3D die, an intimate camera locked onto it, and a living risograph print shader.

## Architecture

- **Zero TypeScript, zero hand-written JavaScript.** Built and bundled directly from Rust via [Trunk](https://trunkrs.dev/) (`wasm-bindgen` + `web-sys` + `glam` + `getrandom`).
- **Procedural 3D Die & World Meshes (`src/die_mesh.rs`, `src/world_meshes.rs`)** — Watertight Minkowski-sum rounded cube with sculpted hemispherical recessed pips (opposite faces sum to 7; vermilion ace on 1), plus six procedural 3D paper-craft risograph sculptures (Sun-Blossom, Twin Cairns, Wind Vanes, Loom Lanterns, Origami Stars, and Stepped Obelisk).
- **Diegetic World & Six Face Effects (`src/world.rs`)** — Every settled roll permanently enriches the cotton paper with distinct 3D structures, printed marks, and physical synergies — zero UI:
  - **1 (Sun-Bloom)** — Vermilion sun-seal bounce pad + 3D blossom that nourishes and blooms nearby landmarks.
  - **2 (Twin Cairns)** — Two physical 3D standing stones along the 2-pip diagonal that deflect and spin incoming rolls.
  - **3 (Wind Stream)** — Calligraphic cobalt wind ribbons + fluttering vanes that accelerate and curve the die along the flow.
  - **4 (Loom Sanctuary)** — Printmaker crop-marks + four corner lanterns that weave dotted cartographic survey threads to nearby landmarks.
  - **5 (Star-Chart)** — Celestial astrolabe + five orbiting 3D origami stars the die can sweep into its orbit to supercharge its next settled roll.
  - **6 (Grand Obelisk & Ink Tide)** — Stepped 3D risograph obelisk + expanding double-plate Ink Tide that cascades harmonic echoes across everything you've built.
- **Rigid-Body Physics (`src/physics.rs`)** — Frame-rate-independent Minkowski rounded-cube ground-plane impulse solver with Coulomb friction, velocity-dependent restitution, cairn ricochets, wind currents, sun-pad bounces, crypto-seeded rolls, face detection, and tabletop ink-stamp ripple events.
- **Cinema Camera (`src/camera.rs`)** — Spring-damped follow camera that tracks the die across an infinite paper plane, breathes with its arc and surrounding landmark richness, and projects taps onto the 3D die or tabletop waves.
- **3-Pass WebGL2 Living Risograph Renderer (`src/renderer.rs`, `src/shaders/`)** — Shadow depth pass, MRT ink-density + normal/depth pass, and a fullscreen risograph print compositor with 3-plate misregistration (Cobalt, Fluorescent Vermilion, Soy Charcoal), rotated halftone dot screens, ~7.5 fps living paper/ink boil, Sobel hand-inked contours, and subtractive soy-ink overprint blending.
- **Procedural Web Audio (`src/audio.rs`)** — Pure-Rust synthesized wooden/ivory clacks, warm paper thuds, and pentatonic acoustic chimes/breezes scaled by impact velocity and face effects.

## Local Development

### Prerequisites

```bash
make setup
# or directly:
# rustup component add rustfmt clippy
# rustup target add wasm32-unknown-unknown
# cargo install --locked trunk
```

### Run locally

```bash
make serve   # or: trunk serve
```

Then open `http://127.0.0.1:8080`. Tap or click anywhere (or press `Space` / `Enter`) to roll.

### Local CI, production build & tests

Run the exact remote CI suite locally (formatting check, unit tests, native & wasm32 Clippy, and release WASM build):

```bash
make ci      # or: ./scripts/ci.sh
```

You can also run individual steps (see `make help` or `./scripts/ci.sh --help`):

```bash
make check   # fmt-check, test, clippy (native + wasm32)
make fmt     # auto-format Rust code
make test    # cargo test
make clippy  # native + wasm32 clippy (-D warnings)
make build   # trunk build --release
```

The optimized static WebGL build is emitted to `dist/`.

## Deployment

Pushes to `main` automatically build the release WebAssembly bundle with Trunk and deploy `dist/` to GitHub Pages via [`.github/workflows/pages.yml`](.github/workflows/pages.yml).

Play live at https://jml-89.github.io/one-die/.

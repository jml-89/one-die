# one-die

A minimalist 3D WebGL2 game written in pure Rust and WebAssembly.

One die. Living risograph ink on warm cotton paper. Tap to roll. No UI.

## Philosophy

Too many dice-based roguelikes bury the object itself under rules, pools, counters, and chrome. This first vertical strips everything back to the single irreducible core: one tactile 3D die, an intimate camera locked onto it, and a living risograph print shader.

## Architecture

- **Zero TypeScript, zero hand-written JavaScript.** Built and bundled directly from Rust via [Trunk](https://trunkrs.dev/) (`wasm-bindgen` + `web-sys` + `glam` + `getrandom`).
- **Procedural 3D Die Mesh (`src/die_mesh.rs`)** — Watertight Minkowski-sum rounded cube with sculpted hemispherical recessed pips in standard right-handed western layout (opposite faces sum to 7; vermilion ace on 1).
- **Rigid-Body Physics (`src/physics.rs`)** — Exact rounded-cube ground-plane impulse solver with Coulomb friction, velocity-dependent restitution, crypto-seeded rolls, face detection, and tabletop ink-stamp ripple events.
- **Cinema Camera (`src/camera.rs`)** — Spring-damped follow camera that tracks the die across an infinite paper plane, breathes with its arc, and projects off-center taps into natural directional flicks.
- **3-Pass WebGL2 Living Risograph Renderer (`src/renderer.rs`, `src/shaders/`)** — Shadow depth pass, MRT ink-density + normal/depth pass, and a fullscreen risograph print compositor with 3-plate misregistration (Cobalt, Fluorescent Vermilion, Soy Charcoal), rotated halftone dot screens, ~7.5 fps living paper/ink boil, Sobel hand-inked contours, and subtractive soy-ink overprint blending.
- **Procedural Web Audio (`src/audio.rs`)** — Pure-Rust synthesized wooden/ivory clacks and warm paper thuds scaled by impact velocity.

## Local Development

### Prerequisites

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk
```

### Run locally

```bash
trunk serve
```

Then open `http://127.0.0.1:8080`. Tap or click anywhere (or press `Space` / `Enter`) to roll.

### Production build & tests

```bash
cargo test
trunk build --release
```

The optimized static WebGL build is emitted to `dist/`.

## Deployment

Pushes to `main` automatically build the release WebAssembly bundle with Trunk and deploy `dist/` to GitHub Pages via [`.github/workflows/pages.yml`](.github/workflows/pages.yml).

Play live at **https://jml-89.github.io/one-die/** (once GitHub Pages is enabled with source set to **GitHub Actions**).

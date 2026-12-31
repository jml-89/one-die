# one-die

A minimalist 3D WebGL2 game written in pure Rust and WebAssembly.

One die. Living risograph ink on warm cotton paper. Tap to roll. No UI.

## Philosophy

Too many dice-based roguelikes bury the object itself under rules, pools, counters, and chrome. This first vertical strips everything back to the single irreducible core: one tactile 3D die, an intimate camera locked onto it, and a living risograph print shader.

## Architecture

- **Zero TypeScript, zero hand-written JavaScript.** Built and bundled directly from Rust via [Trunk](https://trunkrs.dev/) (`wasm-bindgen` + `web-sys` + `glam` + `getrandom`).
- **Procedural 3D Die & Aqueous Pond Meshes (`src/die_mesh.rs`, `src/world_meshes.rs`)** — Watertight Minkowski-sum rounded cube with sculpted hemispherical recessed pips (opposite faces sum to 7; vermilion ace on 1), plus procedural origami-risograph 3D pond creatures and features (Calico Koi, Schooling Minnows, Paddling Pond Turtle, Giant Whiskered Leviathan, Floating Lily Pads, Swaying Kelp, Food Pellets, Rising Bubbles, Sunken Stone Ring, Subdivided Bathymetry Floor, and Living Water-Skin).
- **Living Water-Skin Over Autonomous Aqueous Bathymetry (`src/pond_field.rs`, `src/world.rs`)** — The die is a portal resting on surface tension between our world above and a pre-existing pond ecology below (sunlit pebble shallows with schooling minnows, calico koi, and native lotus lily pads; drop-off shelves patrolled by koi and turtles; deep indigo Spiral Basins inhabited by solitary ancient Leviathans). The die never spawns creatures; instead, each settled face opens a distinct transmission across the membrane — paired along opposite faces summing to 7 — and curious inhabitants can gently nudge the resting die back from underneath:
  - **1 (Vermilion Offering)** — Drops buoyant vermilion food crumbs through the meniscus (with heavier crumbs sinking deeper over abyssal troughs); nearby creatures surge upward to feast, growing visibly plumper and more trusting of the portal.
  - **2 (Twin Current)** — Presses a swirling directional silk-stream along the 2-pip diagonal, sweeping petals, bubbles, swaying kelp, and passing swimmers into graceful currents while softly drifting the die.
  - **3 (Ink Rain)** — Patters delicate ink-rain droplets across the water-skin for a few seconds; sprightly minnows dart up to chase refracted light glints while shy koi and turtles tuck beneath native lily pads for shelter.
  - **4 (Sunbeam Hearth)** — Pours a warm four-cornered pool of sunlit caustics down through the portal, blooming native lotus lily pads, inviting nearby creatures to bask below, and coaxing dormant lotus seeds in bare shallows.
  - **5 (Mirror Window)** — Opens a crystal-clear aperture in the water-skin, instantly calming chop, dissolving deep indigo fog to reveal the seabed and deep silhouettes below, and drawing cautious creatures up to dimple the glass.
  - **6 (The Deep Bell)** — Rings a solemn underwater temple-bell wave across the pond as living sonar: unseen inhabitants echo back with musical chimes and reply ripples, and any dwelling Leviathan rises slowly from the deep indigo floor to meet the portal.
- **Rigid-Body Physics & Weird-Attractor Drift (`src/physics.rs`)** — Frame-rate-independent Minkowski rounded-cube water-skin impulse solver with living surface-tension swells, two-way under-surface creature nudges, depth-coupled restitution, hit-point tap impulses, Spiral Basin push-and-pull orbital drift, water-skin tap waves, crypto-seeded rolls, and face detection.
- **Cinema Camera (`src/camera.rs`)** — Spring-damped follow camera that tracks the die across the infinite water-skin, breathes gently wider as the pond floor drops into deep basins or portal windows open, and projects taps onto the 3D die or surface.
- **3-Pass WebGL2 Living Risograph Renderer (`src/renderer.rs`, `src/shaders/`)** — Animated shadow depth pass (casting dual-layer shadows onto both the water-skin and sculpted 3D bathymetry bed), MRT underwater + die + premultiplied-alpha living water-skin pass (with Mirror Window clarity apertures, Sunbeam Hearth caustic pools, Twin Current silk ribbons, domain-warped liquid shimmers, Spiral Basin orbital wefts, underside creature meniscus dimples, ripple interference moiré, deep indigo ink-fog, and sunlit caustics), and a fullscreen risograph print compositor with 3-plate misregistration (Cobalt, Fluorescent Vermilion, Soy Charcoal), rotated halftone dot screens, ~7.5 fps living paper/ink boil, Sobel hand-inked contours, and subtractive soy-ink overprint blending.
- **Procedural Web Audio (`src/audio.rs`)** — Pure-Rust synthesized depth-resonant skips and hollow deep-basin thrums, water-skin knocks, liquid food offerings, swirling currents, glassy raindrop plinks, sunlit lotus chords, crystalline clarity tones, resonant Deep Bell sonar echoes, opposite-face harmonic shimmers, under-surface nudges, and Spiral Basin awakenings.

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

Run the exact remote CI suite locally (formatting check, unit tests, strict native & wasm32 Clippy, rustdoc check, and release WASM build):

```bash
make ci      # or: ./scripts/ci.sh
```

You can also run individual steps (see `make help` or `./scripts/ci.sh --help`):

```bash
make check   # fmt-check, test, clippy (native + wasm32), doc
make fmt     # auto-format Rust code
make test    # cargo test --locked
make clippy  # native + wasm32 clippy (-D warnings)
make doc     # native + wasm32 rustdoc (-D warnings)
make build   # trunk build --release
```

The optimized static WebGL build is emitted to `dist/`.

## Deployment

Pushes to `main` automatically build the release WebAssembly bundle with Trunk and deploy `dist/` to GitHub Pages via [`.github/workflows/pages.yml`](.github/workflows/pages.yml).

Play live at https://jml-89.github.io/one-die/.

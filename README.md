# one-die

A minimalist 3D WebGL2 game written in pure Rust and WebAssembly.

One die. Living risograph ink on warm cotton paper. Tap to roll. No UI.

## Philosophy

Too many dice-based roguelikes bury the object itself under rules, pools, counters, and chrome. This first vertical strips everything back to the single irreducible core: one tactile 3D die, an intimate camera locked onto it, and a living risograph print shader.

## Architecture

- **Zero TypeScript, zero hand-written JavaScript.** Built and bundled directly from Rust via [Trunk](https://trunkrs.dev/) (`wasm-bindgen` + `web-sys` + `glam` + `getrandom`).
- **Procedural 3D Die & Aqueous Pond Meshes (`src/die_mesh.rs`, `src/world_meshes.rs`)** — Watertight Minkowski-sum rounded cube with sculpted hemispherical recessed pips (opposite faces sum to 7; vermilion ace on 1), plus procedural origami-risograph 3D pond creatures and features (Calico Koi, Schooling Minnows, Paddling Pond Turtle, Giant Whiskered Leviathan, Floating Lily Pads, Swaying Kelp, Food Pellets, Rising Bubbles, Sunken Stone Ring, Subdivided Bathymetry Floor, and Living Water-Skin).
- **Living Water-Skin Over Deep Aqueous Bathymetry (`src/pond_field.rs`, `src/world.rs`)** — The die rides luminous surface tension across an endless body of water with sunlit pebble shallows, steep underwater drop-offs, deep indigo basins, and infinite procedural **Spiral Basin** weird attractors. Every settled roll drops new life, habitat, or food into the pond below — zero UI:
  - **1 (Food Shower)** — Drops a cluster of buoyant vermilion food pellets right under the surface; nearby creatures surge upward and swarm over to feast, growing visibly plumper and more attached to the die.
  - **2 (Twin Koi)** — Spawns two graceful calico koi that glide in sweeping curves, hesitate along steep underwater shelf drop-offs, and rise to peer at the die.
  - **3 (Minnow School)** — Releases three zippy schooling minnows that flock together and periodically scout toward nearby Spiral Basins before looping back.
  - **4 (Lily Pad & Kelp Sanctuary)** — Unfolds a notched lotus lily pad just beneath the surface with swaying underwater reeds rooted to the actual pond-floor bathymetry.
  - **5 (Pond Turtle)** — Introduces a plump, paddling domed-shell pond turtle that rows earnestly toward the die and enters a calm circular reverence orbit inside a Spiral Basin's Quiet Eye.
  - **6 (Giant Mystery Leviathan & Pond Call)** — Summons a giant whiskered royal carp rising out of the deep indigo veil along with royal food pellets and a sweeping double-plate Pond Call Wave that parts smaller fish and rallies the ecosystem.
- **Rigid-Body Physics & Weird-Attractor Drift (`src/physics.rs`)** — Frame-rate-independent Minkowski rounded-cube water-skin impulse solver with living surface-tension swells, depth-coupled restitution, hit-point tap impulses, Spiral Basin push-and-pull orbital drift, water-skin tap waves, crypto-seeded rolls, and face detection.
- **Cinema Camera (`src/camera.rs`)** — Spring-damped follow camera that tracks the die across the infinite water-skin, breathes gently wider as the pond floor drops into deep basins and Quiet Eyes, and projects taps onto the 3D die or surface.
- **3-Pass WebGL2 Living Risograph Renderer (`src/renderer.rs`, `src/shaders/`)** — Animated shadow depth pass (casting dual-layer shadows onto both the water-skin and sculpted 3D bathymetry bed), MRT underwater + die + premultiplied-alpha living water-skin pass (with domain-warped liquid shimmers, Spiral Basin orbital wefts, underside creature meniscus dimples, ripple interference moiré, deep indigo ink-fog, and sunlit caustics), and a fullscreen risograph print compositor with 3-plate misregistration (Cobalt, Fluorescent Vermilion, Soy Charcoal), rotated halftone dot screens, ~7.5 fps living paper/ink boil, Sobel hand-inked contours, and subtractive soy-ink overprint blending.
- **Procedural Web Audio (`src/audio.rs`)** — Pure-Rust synthesized depth-resonant skips and hollow deep-basin thrums, water-skin knocks, liquid food-drop plops, creature splashes, bubbly feeding bloops, underwater chimes, and Spiral Basin harmonic awakenings.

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

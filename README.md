# one-die

A minimalist 3D WebGL2 game written in pure Rust and WebAssembly.

One die. Living risograph ink on warm cotton paper. Tap to roll. No UI.

## Philosophy

Too many dice-based roguelikes bury the object itself under rules, pools, counters, and chrome. This first vertical strips everything back to the single irreducible core: one tactile 3D die, an intimate camera locked onto it, and a living risograph print shader.

## Architecture

- **Zero TypeScript, zero hand-written JavaScript.** Built and bundled directly from Rust via [Trunk](https://trunkrs.dev/) (`wasm-bindgen` + `web-sys` + `glam` + `getrandom`).
- **5-Crate Bounded-Context Workspace (Compiler-Enforced ACLs):**
  - **[`crates/one-die-sim`](crates/one-die-sim)** — Pure deterministic simulation domain and multi-rate time kernel (`glam` only — zero browser, mesh, camera, audio, or `getrandom` dependencies). Drives rigid-body die physics + water-skin contact at **120 Hz** (with fixed 3 substeps = 360 Hz contact solver), pond kinematics & timers at **60 Hz**, and creature AI/ecology decisions at **15 Hz**. Supports both real-time `FixedStepDriver` accumulation and headless mock-clock time zooming (`advance_ticks` / `advance_seconds`), exposing world-space `SimCommand`s in and `SimEvent`s + double-buffered `SimSnapshot`s out.
  - **[`crates/one-die-presentation`](crates/one-die-presentation)** — Pure-Rust Sim ↔ Render & Audio Anti-Corruption Layer (100% natively testable, zero `web-sys`). Owns the spring-damped cinema camera + screen-to-world tap raycasting (`DieCamera::tap_to_command`), procedural 3D meshes (`die_mesh`, `world_meshes`), snapshot interpolation into backend-agnostic `RenderFrame`s (`SceneExtractor`), and domain-event foley synthesis planning into `AudioCommand`s (`AudioPlanner`).
  - **[`crates/one-die-render-webgl`](crates/one-die-render-webgl)** — 3-pass WebGL2 living risograph renderer + GLSL shaders (`shadow.*`, `scene.*`, `risograph.*`). Depends strictly on `one-die-presentation` (never `one-die-sim`), consuming `&RenderFrame` with an independent wall-derived presentation clock for the ~7.5 fps paper/ink boil.
  - **[`crates/one-die-audio-webaudio`](crates/one-die-audio-webaudio)** — Thin `web_sys::AudioContext` execution adapter. Depends strictly on `one-die-presentation` (never `one-die-sim`), executing pure `AudioCommand` batches lazily after the first user gesture.
  - **[`crates/one-die-web`](crates/one-die-web)** — `cdylib` Trunk entrypoint and Wasm-World ACL / composition root. Owns browser DOM/Canvas/DPR lifecycle, crypto seeding (`getrandom/js`), `requestAnimationFrame` monotonic delta sanitization, queued pointer/keyboard input translation, and wiring of all four crates.
- **Living Water-Skin Over Autonomous Aqueous Bathymetry & Miniature Biomes (`crates/one-die-sim/src/pond_field.rs`, `crates/one-die-sim/src/world.rs`)** — The die is a portal resting on surface tension between our world above and an infinite, pre-existing pond ecology below woven into five miniature underwater biomes (**Lotus Shallows**, **Reed Meadow**, **Eelgrass Terrace**, **Lantern Grotto**, and **Basin Sanctuary**). Each biome pairs grounded benthic formations (river boulders, arched driftwood, stepped shale ledges, and glowing grotto arches) with stratified origami flora (lotus lily pads, duckweed, cattails, water ferns, hornwort, river fans, kelp, eelgrass, and bio-luminous spore pods), autonomous inhabitants (minnows, calico koi, turtles, Lantern fish, and solitary ancient Leviathans), and suspended 3D water motes (silt specks, drifting blossom petals, and rising bio-spores) carried by basin swirls, currents, and thermals. The die never spawns creatures or flora; instead, each settled face opens a distinct transmission across the membrane — paired along opposite faces summing to 7 — and curious inhabitants can gently nudge the resting die back from underneath:
  - **1 (Vermilion Offering)** — Drops buoyant vermilion food crumbs through the meniscus (with heavier crumbs sinking deeper over abyssal troughs); nearby creatures surge upward to feast, growing visibly plumper and more trusting of the portal.
  - **2 (Twin Current)** — Presses a swirling directional silk-stream along the 2-pip diagonal, sweeping petals, bubbles, swaying kelp, and passing swimmers into graceful currents while softly drifting the die.
  - **3 (Ink Rain)** — Patters delicate ink-rain droplets across the water-skin for a few seconds; sprightly minnows dart up to chase refracted light glints while shy koi and turtles tuck beneath native lily pads for shelter.
  - **4 (Warm Lantern Hearth)** — Casts a descending warm vermilion lantern cone and gentle rising thermal updraft through murky shelves, coaxing slow photosynthetic oxygen pearling from existing native flora, inviting shallow swimmers to bask, and drawing curious Lantern fish up from deep channels.
  - **5 (Mirror Window)** — Opens a crystal-clear aperture in the water-skin, instantly calming chop, dissolving deep indigo fog to reveal the seabed and deep silhouettes below, and drawing cautious creatures up to dimple the glass.
  - **6 (The Deep Bell)** — Rings a solemn underwater temple-bell wave across the pond as living sonar: unseen inhabitants echo back with musical chimes and reply ripples, and any dwelling Leviathan rises slowly from the deep indigo floor to meet the portal.
- **Hidden Pond Mysteries (`SunkenRelic`, `DeepDrifter`, & Celestial Reflections)** — Beneath the surface tension lie wordless secrets waiting to be noticed:
  - **Ancient Sunken Relics** — Half-buried origami monuments (**Sunken Obelisks**, **Sunken Gates**, and **Tide Dials**) rest along murky shelves and channels across every macro-cell. Ringing **Face 6 (The Deep Bell)** elicits hollow pentatonic stone-chime replies from unseen monuments; **Face 5 (Mirror Window)** and **Face 4 (Warm Lantern Hearth)** unveil carved lakebed seal rings etched with `1–6` pip-constellation nodes. Harmonizing a dormant relic with its attuned die face, opposite-face resonance, or a calm vigil ignites its ember core permanently into a warm underwater beacon, turns nearby motes into rising bio-spores, and traces a gossamer ley-line across the lakebed toward the nearest Spiral Basin.
  - **The Unseen Below (`DeepDrifter`)** — When the pond settles into quiet calm, an immense undulating silhouette occasionally glides across the deep lakebed below optical reach to a hushed sub-aquatic hum, parting cruising fish and briefly revealing bioluminescent dorsal star-pips when caught by Mirror Window, Warm Lantern Hearth, or Deep Bell sonar.
  - **Celestial Mirror Reflections** — In deep stillness, inside a Spiral Basin's Quiet Eye, or through Face 5's Mirror Window, the water-skin reflects faint twilight constellations and a gossamer crescent arc that shatter and scatter across passing ripples.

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

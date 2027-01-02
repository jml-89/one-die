# one-die

A minimalist 3D WebGL2 game written in pure Rust and WebAssembly.

One die. Living risograph ink on warm cotton paper. Tap to roll. No UI.

## Philosophy

Too many dice-based roguelikes bury the object itself under rules, pools, counters, and chrome. This first vertical strips everything back to the single irreducible core: one tactile 3D die, an intimate camera locked onto it, and a living risograph print shader.

## Architecture

- **Zero TypeScript, zero hand-written JavaScript.** Built and bundled directly from Rust via [Trunk](https://trunkrs.dev/) (`wasm-bindgen` + `web-sys` + `glam` + `getrandom`).
- **15-Crate Bounded-Context Workspace (Cargo-Enforced, CI-Checked).** The allowed dependency graph, layer rules, purity constraints, and a per-file line budget live in [`architecture.toml`](architecture.toml) and are enforced by `make arch` ([`scripts/check_arch.py`](scripts/check_arch.py)) on every CI run:
  - *Shared kernel* — **[`one-die-kernel`](crates/one-die-kernel)** (multi-rate `120 / 60 / 15 Hz` time kernel, seeded RNG) and **[`one-die-terrain`](crates/one-die-terrain)** (stateless bathymetry, Spiral Basins, biomes and flow fields).
  - *Domain contexts* — **[`one-die-die`](crates/one-die-die)** (rigid-body die physics at 120 Hz with a fixed 3-substep / 360 Hz contact solver), **[`one-die-surface`](crates/one-die-surface)** (the water-skin between them: taps, travelling tap waves, ink ripples), and **[`one-die-pond`](crates/one-die-pond)** (autonomous ecology, rites, relics, and mystery). They never depend on each other, and what one needs from outside it states itself as a value or trait for the mediator to fill (the die stands on a `Footing`, not on the pond). Inside, the pond is quantized the same way: a dozen small parts (shoal, flora, relics, ripples, …) that cannot see one another, composed by a few mediator modules; `make arch` enforces both levels. Each describes its context as a plain value and pure operations on it (state in, new state and events out), and publishes an immutable snapshot. The pond does not know what a die face is: it sees a floater on its water-skin and is asked to perform rites.
  - *Pure mediator* — **[`one-die-sim-core`](crates/one-die-sim-core)** is the only crate where die, water-skin, and pond meet, and it owns the portal rule between them (which face calls for which rite, opposite-face resonance, pushback). The whole domain is one `World` value and one function, `World::step(commands) -> (World, events)`.
  - *Functional core, hard-enforced* — the two kernel crates, the three contexts and the mediator are `#![no_std]`, forbid `unsafe`, expose no `&mut` in anything public, hold no statics or interior mutability, and keep their tests in `tests/` against the public API only. `make arch` checks those rules, `make purity` builds each crate alone for a target that has no `std`, and `make api` diffs each crate's public surface against a committed snapshot.
  - *Simulation façade* — **[`one-die-sim`](crates/one-die-sim)** is the domain's one stateful shell and all that presentation may see. It holds the current `World`, queues world-space `SimCommand`s, calls the pure step, and hands out `SimEvent`s and double-buffered `SimSnapshot`s; real-time `FixedStepDriver` accumulation or headless mock-clock time zooming (`advance_ticks` / `advance_seconds`).
  - *Pure presentation contexts* (see the domain only through the façade) — **[`one-die-view`](crates/one-die-view)** (spring-damped cinema camera + screen-tap raycasting into commands), **[`one-die-scene`](crates/one-die-scene)** (snapshot interpolation into backend-agnostic `RenderFrame`s), **[`one-die-sound`](crates/one-die-sound)** (domain-event foley planning into `AudioCommand`s), and **[`one-die-meshes`](crates/one-die-meshes)** (procedural mesh authoring behind the `MeshKind` catalog).
  - *Headless application* — **[`one-die-app`](crates/one-die-app)** composes all of the above into one pure per-frame loop (`App::frame`: inputs + frame delta in, `RenderFrame` + `AudioCommand`s out), so the entire pipeline is natively testable, including a golden end-to-end trace.
  - *Browser adapters* (can never see the domain) — **[`one-die-render-webgl`](crates/one-die-render-webgl)** (3-pass WebGL2 living risograph renderer + GLSL shaders `shadow.*`, `scene.*`, `risograph.*`, with an independent wall-derived presentation clock for the ~7.5 fps paper/ink boil) and **[`one-die-audio-webaudio`](crates/one-die-audio-webaudio)** (thin `web_sys::AudioContext` executor, woken lazily after the first user gesture).
  - *Composition root* — **[`one-die-web`](crates/one-die-web)**: `cdylib` Trunk entrypoint owning the DOM/Canvas/DPR lifecycle, crypto seeding (`getrandom/js`), `requestAnimationFrame` delta sanitization, and input capture; it wires `App` to the two adapters and nothing else.
- **Living Water-Skin Over Autonomous Aqueous Bathymetry & Miniature Biomes (`crates/one-die-terrain`, `crates/one-die-pond`)** — The die is a portal resting on surface tension between our world above and an infinite, pre-existing pond ecology below woven into five miniature underwater biomes (**Lotus Shallows**, **Reed Meadow**, **Eelgrass Terrace**, **Lantern Grotto**, and **Basin Sanctuary**). Each biome pairs grounded benthic formations (river boulders, arched driftwood, stepped shale ledges, and glowing grotto arches) with stratified origami flora (lotus lily pads, duckweed, cattails, water ferns, hornwort, river fans, kelp, eelgrass, and bio-luminous spore pods), autonomous inhabitants (minnows, calico koi, turtles, Lantern fish, and solitary ancient Leviathans), and suspended 3D water motes (silt specks, drifting blossom petals, and rising bio-spores) carried by basin swirls, currents, and thermals. The die never spawns creatures or flora; instead, each settled face opens a distinct transmission across the membrane — paired along opposite faces summing to 7 — and curious inhabitants can gently nudge the resting die back from underneath:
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

Run the exact remote CI suite locally (architecture and purity checks, dependency policy, formatting check, tests, strict native & wasm32 Clippy, rustdoc check, and release WASM build):

```bash
make ci      # or: ./scripts/ci.sh
```

You can also run individual steps (see `make help` or `./scripts/ci.sh --help`):

```bash
make check   # arch, purity, deny, api, fmt-check, test, clippy (native + wasm32), doc
make arch    # crate graph, layers, functional-core rules, file sizes
make purity  # each pure crate alone, for a target with no std (cargo-hack)
make deny    # dependency features, sources, advisories (cargo-deny)
make api     # public API of each pure crate vs api/<crate>.txt (cargo-public-api)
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

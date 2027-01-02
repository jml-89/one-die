# AGENTS.md

Instructions for coding agents working in `one-die`.

## Overview

`one-die` is a pure Rust/WebAssembly 3D WebGL2 application bundled with [Trunk](https://trunkrs.dev/). There is no TypeScript or hand-written JavaScript. The repository is a 15-crate Cargo workspace whose bounded contexts and Anti-Corruption Layers (ACLs) are declared in [`architecture.toml`](architecture.toml) and enforced in CI by `make arch`:

| Layer | Crate | Owns | May depend on (workspace) |
| --- | --- | --- | --- |
| domain (vocabulary, **pure**) | `one-die-kernel` | Multi-rate time kernel (`120 / 60 / 15 Hz`), seeded RNG | — |
| domain (vocabulary, **pure**) | `one-die-terrain` | Stateless pond medium: bed, basins, biomes and flow | — |
| domain (context, **pure**) | `one-die-die` | Rigid-body die physics, toss/impact/settle, and the die's own geometry; stands on whatever fills its `Footing` | kernel |
| domain (context, **pure**) | `one-die-surface` | The water-skin between die and pond: its swell, taps, travelling tap waves, ink ripples | — |
| domain (context, **pure**) | `one-die-pond` | Pond ecology, rites, relics and mystery | kernel, terrain |
| domain (mediator, **pure**) | `one-die-sim-core` | `World` and `World::step`: the only die ↔ surface ↔ pond mediator and owner of the portal rule (face → rite, resonance); composes the swell over the basins and stands the die on it | kernel, terrain, die, surface, pond |
| domain (façade, shell) | `one-die-sim` | `Simulation`: holds the `World`, queues commands, buffers snapshots; all that presentation sees | kernel, sim-core |
| presentation | `one-die-meshes` | Procedural CPU meshes behind the `MeshKind` catalog | sim |
| presentation | `one-die-view` | Camera, picking, tap → `SimCommand` (inbound ACL) | sim |
| presentation | `one-die-scene` | Snapshot interpolation → `RenderFrame` (render ACL) | sim, view, meshes |
| presentation | `one-die-sound` | `SimEvent` → `AudioCommand` planning (audio ACL) | sim |
| app | `one-die-app` | Headless per-frame loop: inputs → `RenderFrame` + `AudioCommand`s | sim, view, scene, sound |
| adapter | `one-die-render-webgl` | 3-pass WebGL2 Risograph renderer + GLSL shaders | scene, meshes |
| adapter | `one-die-audio-webaudio` | Thin `AudioContext` executor | sound |
| host | `one-die-web` | `cdylib` Trunk entrypoint: DOM/Canvas, `rAF` clock, input capture, `getrandom/js` seeding | app, render-webgl, audio-webaudio |

Everything above the adapters is free of browser crates (no `web-sys`, `wasm-bindgen`, `js-sys`, or `getrandom`, even transitively) and is tested natively; these crates are exactly the workspace `default-members`.

The six crates marked **pure** are the functional core, listed under `[fp]` in `architecture.toml`. There "pure" is meant strictly: state goes in as a value and comes back as a return value, and nothing is remembered between calls. `one-die-sim` is the imperative shell around them.

## Architecture Rules

`architecture.toml` is the source of truth and `scripts/check_arch.py` fails CI when the code drifts from it. Treat an edit to `architecture.toml` as an architecture change: make it deliberately, in its own commit, and say why in the PR.

- **Dependencies are an exact allowlist.** Each crate's direct workspace and crates.io dependencies (dev-dependencies included) must match its `internal` / `external` lists exactly; new edges and stale allowances both fail.
- **Vocabulary, bounded parts, mediators.** Every functional-core crate, and every module inside one, is exactly one of three kinds. `[fp.kinds]` and `[modules.<crate>]` in `architecture.toml` say which, and `make arch` holds them to it:
  - *Vocabulary* is values and stateless functions that everyone may see. It sees only other vocabulary.
  - *A bounded part* (a domain crate such as `one-die-die`; a module such as the pond's `shoal`, `flora` or `ripples`) sees vocabulary and its own submodules and nothing else. It cannot name a sibling, by `crate::sibling`, by `super::`, or through a root re-export.
  - *A mediator* (`one-die-sim-core`; the pond's `kinematics`, `rites`, `behavior`, `state`) is the only kind that may see two bounded parts. It holds no rules about any single part; it carries what one part produces to the parts it concerns.
  - **The consumer states its need.** When a bounded part needs something another provides, it declares the need itself, in its own words, and a mediator fills it: a trait (the die's `Footing`), a value (the shoal's `Surroundings`, the swell's `StillEye`) or a closure (`stir_at: impl Fn(Vec2) -> Stir`). What it wants done elsewhere it returns as a value (`Swim`, `BubbleSeed`, `RippleSeed`). Never reach for the provider.
  - **Start granular.** A new piece of state with its own rules starts as its own bounded module, and every module directly under `src/` must be listed with a kind. Two parts that prove to be one thing are melted by making one a submodule of the other; pulling a tangled module apart later is the expensive direction. A part that has grown too heavy shows it in its own file length and signatures: split it before it needs a `[limits.legacy]` entry.
  - Adding a module to `mediator`, or moving one from `bounded` to `mediator`, is an architecture change like any other edit to `architecture.toml`.
- **Contexts never reach into each other.** `one-die-die`, `one-die-surface` and `one-die-pond` must not depend on one another; put cross-context rules in `one-die-sim-core`, and pass values between them as named types in each context's own vocabulary (a `WaveStrike` for the die, a `PassingWave` or `Rite` for the pond), never as bare tuples or die face numbers. Presentation crates see the domain only through `one-die-sim`; adapters never see the domain at all.
- **Functional core, imperative shell.** The crates under `[fp]` are pure and `make arch` holds them to it:
  - `#![no_std]` and `#![forbid(unsafe_code)]`, so clocks, I/O, threads and `static mut` do not compile. `make purity` builds each crate alone for a target with no `std`. Float functions come from `num_traits::Float` (libm); `deny.toml` pins glam and num-traits to their libm backends.
  - Nothing public takes `&mut`. Write `fn op(self, input) -> (Self, Output)`, and thread randomness the same way (`Rng::range(self, ..) -> (f32, Self)`). Local `let mut` inside a body is fine.
  - No `static`, no `thread_local!`, no `Cell` / `RefCell` / atomics. Each pure crate's `clippy.toml` is a copy of `clippy-fp.toml`; after editing that file run `make fp-sync`.
  - No unit tests inside the crate (`[lib] test = false`). Tests go in `tests/`, use only the public API, and build the state they need as a literal (`PondState { calmness: 0.2, ..PondState::barren(1) }`). If a test seems to need a private hook, the API is missing a value.
  - Crate-private helpers that still take `&mut` are counted per crate under `[fp.legacy_private_mut]`. That number may only go down; do not add new ones.
  - A pure crate may depend only on other pure crates and on the crates.io set in `[fp].external_closure`.
  - Each pure crate's public surface is recorded in `api/<crate>.txt`. When you change it on purpose, run `make api-update` and commit the diff so reviewers see exactly what became public.
- **State is a value in the core and private in the shell.** `DiePhysics`, `WaterSkin`, `PondState` and `World` have public fields so the core can be tested without back doors. Presentation still never sees them: it depends only on `one-die-sim`, which re-exports snapshots, events and commands and nothing else. Expose new data to presentation by adding it to `DieSnapshot` / `WaterSkinSnapshot` / `PondSnapshot` (or an event). Keep the façade narrow: re-export an item only when an adapter concretely needs it.
- **One statement of each schedule.** `PondState::step_passes` decides which pond passes run on a tick and `World::step` orders the phases of a tick. Tests call those; they never re-implement the cadence.
- **The pond's shape is written once.** `one-die-terrain` is the only place bed, basin and biome formulas live, and `one-die-surface` the only place the water-skin's swell does; `one-die-sim-core` composes the two into the surface the die stands on and the scene draws. `one-die-scene` samples them into `FieldFrame`s (the bed field and the skin field) and backends draw from those samples; never re-derive terrain math in GLSL or an adapter. To show a new terrain quantity, add a channel to a field.
- **New meshes go through the catalog.** Add a `MeshKind` variant and its `build()` arm in `one-die-meshes`; backends upload `MeshKind::ALL` and must not name individual builders.
- **No file over 800 lines.** `[limits]` caps every `crates/**/*.rs` file; split the module rather than adding a `[limits.legacy]` entry (legacy ceilings may only be lowered).
- **Keep the kernel tiny.** `one-die-kernel` and `one-die-terrain` hold shared vocabulary and stateless math only; anything with behavior, or that only one context cares about (the die's geometry), belongs in that context.
- **Keep the shell thin.** `one-die-sim` owns what must persist between calls (the world, the command queue, the snapshot buffers) and no rules. A decision about what happens next belongs in a pure crate.
- **Determinism.** The pure crates cannot name a clock or a hash map at all. For the other crates `clippy.toml` disallows wall clocks (`Instant`, `SystemTime`) and randomly ordered hash containers. The domain runs on `SimTick` and explicit seeds.
- **Golden trace.** `crates/one-die-app/tests/golden_trace.rs` hashes every sim event/snapshot, audio command, and render frame of a scripted session. CI asserts the session is deterministic; because float results differ between machines, the hashes are compared between commits rather than hard-coded. For any change meant to be a pure refactor, run `make golden BASE=origin/main` and include the result in the PR: it must report the trace unchanged. A refactor that renames published types, fields, or data-carrying variants changes the `Debug`-based trace by construction; prove those with `make golden BASE=origin/main MODE=values`, which compares the same trace with names stripped.

## Git & Pull Request Workflow

Follow this end-to-end flow for every change:

1. **Implement on a feature branch.**
   - Never commit directly to `main`.
   - Start from an up-to-date `main` and create a descriptive branch (e.g., `feat/<topic>`, `fix/<topic>`, `chore/<topic>`, `docs/<topic>`).

2. **Commit often.**
   - Make small, focused, logical commits as you go rather than one large commit at the end.
   - Use conventional commit prefixes matching repository history (`feat:`, `fix:`, `style:`, `refactor:`, `docs:`, `ci:`, `chore:`).

3. **Run the remote CI suite locally before pushing.**
   - Run `make ci` (or `./scripts/ci.sh`) so the architecture and purity policy, the dependency policy, formatting, tests, native & wasm32 Clippy lints, and the release Trunk build are verified before opening or updating a PR.
   - If you only want fast feedback while iterating, use `make check` or individual targets (`make test`, `make clippy`, `make fmt-check`).

4. **Open a pull request to `main`.**
   - Push the feature branch and open a PR targeting `main`:
     ```bash
     git push -u origin <branch>
     gh pr create --base main --head <branch> --title "<title>" --body "<summary>"
     ```

5. **Watch the pull request.**
   - Monitor PR checks until every workflow completes:
     ```bash
     gh pr checks <pr-number> --watch
     ```
   - If any check fails, inspect the failure logs (`gh run view <run-id> --log-failed`), reproduce locally with `make ci`, commit the fix, push, and keep watching.

6. **Merge when it's all green.**
   - Once all checks pass and the PR is mergeable, merge it into `main` and delete the feature branch:
     ```bash
     gh pr merge <pr-number> --merge --delete-branch
     ```

## Running CI Locally

All remote CI operations in `.github/workflows/ci.yml` and `.github/workflows/pages.yml` delegate to `scripts/ci.sh`, which is wrapped by `Makefile`. Keep `scripts/ci.sh` as the single source of truth when adding or changing CI checks.

### One-time local setup

```bash
make setup
# or: ./scripts/ci.sh setup
```

Installs the `rustfmt` and `clippy` components, the `wasm32-unknown-unknown` and `thumbv6m-none-eabi` targets, and `trunk`, `cargo-hack`, `cargo-deny` and `cargo-public-api` (if not already on `PATH`), plus the pinned nightly toolchain `cargo-public-api` reads rustdoc JSON with. Only the API snapshot uses that nightly; everything else builds on stable.

### Commands

| Command | Equivalent | What it runs |
| --- | --- | --- |
| `make ci` | `./scripts/ci.sh` | Full CI suite: `arch`, `purity`, `deny`, `api`, `fmt-check`, `test`, `clippy-native`, `clippy-wasm`, `doc`, `build` |
| `make check` | `./scripts/ci.sh check` | Everything in CI except the release Trunk build |
| `make arch` | `./scripts/ci.sh arch` | `python3 scripts/check_arch.py`: crate graph, layers, browser-free purity, functional-core rules, crate and module kinds (who may see whom), and file-size limits vs `architecture.toml` |
| `make purity` | `./scripts/ci.sh purity` | `cargo hack check --each-feature --target thumbv6m-none-eabi`, one functional-core crate at a time: proves each builds with no `std` and without leaning on a sibling's features |
| `make deny` | `./scripts/ci.sh deny` | `cargo deny check bans sources advisories` against `deny.toml`: pinned libm feature sets, no duplicate versions, crates.io only, advisories |
| `make api` | `./scripts/ci.sh api` | `cargo public-api` for each functional-core crate, compared with `api/<crate>.txt`; any change to a pure crate's public surface shows up as a diff to review |
| `make api-update` | `./scripts/ci.sh api-update` | Rewrites `api/<crate>.txt`; commit the result alongside an intended API change |
| `make unsafe-report` | `./scripts/ci.sh unsafe-report` | `cargo geiger --forbid-only` beneath `one-die-sim-core`: shows which dependencies do not forbid `unsafe` (informational, needs `cargo-geiger`, not part of `make ci`) |
| `make fp-sync` | `./scripts/ci.sh fp-sync` | Copies `clippy-fp.toml` into each functional-core crate as its `clippy.toml` |
| `make golden BASE=<ref> [MODE=values]` | `./scripts/golden.sh <ref> [exact\|values]` | Records the golden trace of `<ref>` locally and requires the working tree to reproduce it; `MODE=values` compares the name-blind values trace for renames (not part of `make ci`) |
| `make fmt` | `./scripts/ci.sh fmt` | `cargo fmt --all` |
| `make fmt-check` | `./scripts/ci.sh fmt-check` | `cargo fmt --all -- --check` |
| `make test` | `./scripts/ci.sh test` | `cargo test --locked` (the browser-free `default-members`) |
| `make clippy` | `./scripts/ci.sh clippy` | Native browser-free-crate and full-workspace `wasm32-unknown-unknown` Clippy (`-D warnings`) |
| `make clippy-native` | `./scripts/ci.sh clippy-native` | `cargo clippy --locked --all-targets --all-features -- -D warnings` (the browser-free `default-members`) |
| `make clippy-wasm` | `./scripts/ci.sh clippy-wasm` | `cargo clippy --locked --workspace --target wasm32-unknown-unknown --all-features -- -D warnings` |
| `make doc` | `./scripts/ci.sh doc` | Rustdoc warnings check (`-D warnings`, private items included) on native browser-free crates & wasm32 workspace |
| `make build` | `./scripts/ci.sh build` | `trunk build --release` |
| `make serve` | `trunk serve` | Local dev server on `http://127.0.0.1:8080` |

Multiple operations can also be chained with `./scripts/ci.sh`, e.g. `./scripts/ci.sh fmt test clippy`.

## Code Quality Notes

- Strict `rustc`, `rustdoc`, and `clippy` lints (`all`, `pedantic`, `nursery`, `cargo`, plus targeted restriction and module-hygiene lints) are configured as the shared workspace baseline in root `Cargo.toml` (`[workspace.lints.*]`), `clippy.toml`, and `rustfmt.toml`.
- Preserve the crate ACL invariants in **Architecture Rules** above; `make arch` must pass.
- Both the native browser-free crates (workspace `default-members`) and the full `wasm32-unknown-unknown` workspace must pass Clippy and rustdoc with zero warnings (`-D warnings`).
- Never use bare `#[allow(...)]`; when a local override is genuinely required, use `#[expect(..., reason = "...")]` so stale suppressions fail CI automatically.
- Always run `make fmt` before committing Rust edits so `fmt-check` passes cleanly.

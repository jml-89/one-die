# AGENTS.md

Instructions for coding agents working in `one-die`.

## Overview

`one-die` is a pure Rust/WebAssembly 3D WebGL2 application bundled with [Trunk](https://trunkrs.dev/). There is no TypeScript or hand-written JavaScript. The repository is a 14-crate Cargo workspace whose bounded contexts and Anti-Corruption Layers (ACLs) are declared in [`architecture.toml`](architecture.toml) and enforced in CI by `make arch`:

| Layer | Crate | Owns | May depend on (workspace) |
| --- | --- | --- | --- |
| domain (shared kernel) | `one-die-kernel` | Multi-rate time kernel (`120 / 60 / 15 Hz`), seeded RNG, canonical die geometry | — |
| domain (shared kernel) | `one-die-terrain` | Stateless pond medium: bed, basins, biomes, water-skin surface and flow | — |
| domain (context) | `one-die-die` | Rigid-body die physics, toss/impact/settle | kernel, terrain |
| domain (context) | `one-die-surface` | The water-skin between die and pond: taps, travelling tap waves, ink ripples | — |
| domain (context) | `one-die-pond` | Pond ecology, rites, relics and mystery | kernel, terrain |
| domain (façade) | `one-die-sim` | `Simulation`: commands in, events + snapshots out; the only die ↔ surface ↔ pond mediator and owner of the portal rule (face → rite, resonance) | kernel, terrain, die, surface, pond |
| presentation | `one-die-meshes` | Procedural CPU meshes behind the `MeshKind` catalog | kernel |
| presentation | `one-die-view` | Camera, picking, tap → `SimCommand` (inbound ACL) | sim |
| presentation | `one-die-scene` | Snapshot interpolation → `RenderFrame` (render ACL) | sim, view, meshes |
| presentation | `one-die-sound` | `SimEvent` → `AudioCommand` planning (audio ACL) | sim |
| app | `one-die-app` | Headless per-frame loop: inputs → `RenderFrame` + `AudioCommand`s | sim, view, scene, sound |
| adapter | `one-die-render-webgl` | 3-pass WebGL2 Risograph renderer + GLSL shaders | scene, meshes |
| adapter | `one-die-audio-webaudio` | Thin `AudioContext` executor | sound |
| host | `one-die-web` | `cdylib` Trunk entrypoint: DOM/Canvas, `rAF` clock, input capture, `getrandom/js` seeding | app, render-webgl, audio-webaudio |

Everything above the adapters is pure Rust (no `web-sys`, `wasm-bindgen`, `js-sys`, or `getrandom`, even transitively) and is tested natively; these crates are exactly the workspace `default-members`.

## Architecture Rules

`architecture.toml` is the source of truth and `scripts/check_arch.py` fails CI when the code drifts from it. Treat an edit to `architecture.toml` as an architecture change: make it deliberately, in its own commit, and say why in the PR.

- **Dependencies are an exact allowlist.** Each crate's direct workspace and crates.io dependencies (dev-dependencies included) must match its `internal` / `external` lists exactly; new edges and stale allowances both fail.
- **Contexts never reach into each other.** `one-die-die`, `one-die-surface` and `one-die-pond` must not depend on one another; put cross-context rules in `one-die-sim`, and pass values between them as named types in each context's own vocabulary (a `WaveStrike` for the die, a `PassingWave` or `Rite` for the pond), never as bare tuples or die face numbers. Presentation crates see the domain only through `one-die-sim`; adapters never see the domain at all.
- **Live state is private; snapshots and events are the published language.** `DiePhysics`, `WaterSkin` and `PondState` fields are crate-private. Expose new data by adding it to `DieSnapshot` / `WaterSkinSnapshot` / `PondSnapshot` (or an event), not by making a field `pub`. Keep the `one-die-sim` façade narrow: re-export an item only when an adapter concretely needs it.
- **The pond's shape is written once.** `one-die-terrain` is the only place bed, basin, biome and water-skin formulas live. `one-die-scene` samples them into `FieldFrame`s (the bed field and the skin field) and backends draw from those samples; never re-derive terrain math in GLSL or an adapter. To show a new terrain quantity, add a channel to a field.
- **New meshes go through the catalog.** Add a `MeshKind` variant and its `build()` arm in `one-die-meshes`; backends upload `MeshKind::ALL` and must not name individual builders.
- **No file over 800 lines.** `[limits]` caps every `crates/**/*.rs` file; split the module rather than adding a `[limits.legacy]` entry (legacy ceilings may only be lowered).
- **Keep the kernel tiny.** `one-die-kernel` and `one-die-terrain` hold shared vocabulary and stateless math only; anything with behavior belongs in a context.
- **Determinism.** `clippy.toml` disallows wall clocks (`Instant`, `SystemTime`) and randomly ordered hash containers; the domain runs on `SimTick` and explicit seeds.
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
   - Run `make ci` (or `./scripts/ci.sh`) so the architecture policy, formatting, unit tests, native & wasm32 Clippy lints, and the release Trunk build are verified before opening or updating a PR.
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

Installs the `rustfmt` and `clippy` components, the `wasm32-unknown-unknown` target, and `trunk` (if not already on `PATH`).

### Commands

| Command | Equivalent | What it runs |
| --- | --- | --- |
| `make ci` | `./scripts/ci.sh` | Full CI suite: `arch`, `fmt-check`, `test`, `clippy-native`, `clippy-wasm`, `doc`, `build` |
| `make check` | `./scripts/ci.sh check` | Everything in CI except the release Trunk build |
| `make arch` | `./scripts/ci.sh arch` | `python3 scripts/check_arch.py`: crate graph, layers, purity, and file-size limits vs `architecture.toml` |
| `make golden BASE=<ref> [MODE=values]` | `./scripts/golden.sh <ref> [exact\|values]` | Records the golden trace of `<ref>` locally and requires the working tree to reproduce it; `MODE=values` compares the name-blind values trace for renames (not part of `make ci`) |
| `make fmt` | `./scripts/ci.sh fmt` | `cargo fmt --all` |
| `make fmt-check` | `./scripts/ci.sh fmt-check` | `cargo fmt --all -- --check` |
| `make test` | `./scripts/ci.sh test` | `cargo test --locked` (the pure `default-members`) |
| `make clippy` | `./scripts/ci.sh clippy` | Native pure-crate and full-workspace `wasm32-unknown-unknown` Clippy (`-D warnings`) |
| `make clippy-native` | `./scripts/ci.sh clippy-native` | `cargo clippy --locked --all-targets --all-features -- -D warnings` (the pure `default-members`) |
| `make clippy-wasm` | `./scripts/ci.sh clippy-wasm` | `cargo clippy --locked --workspace --target wasm32-unknown-unknown --all-features -- -D warnings` |
| `make doc` | `./scripts/ci.sh doc` | Rustdoc warnings check (`-D warnings`, private items included) on native pure crates & wasm32 workspace |
| `make build` | `./scripts/ci.sh build` | `trunk build --release` |
| `make serve` | `trunk serve` | Local dev server on `http://127.0.0.1:8080` |

Multiple operations can also be chained with `./scripts/ci.sh`, e.g. `./scripts/ci.sh fmt test clippy`.

## Code Quality Notes

- Strict `rustc`, `rustdoc`, and `clippy` lints (`all`, `pedantic`, `nursery`, `cargo`, plus targeted restriction and module-hygiene lints) are configured as the shared workspace baseline in root `Cargo.toml` (`[workspace.lints.*]`), `clippy.toml`, and `rustfmt.toml`.
- Preserve the crate ACL invariants in **Architecture Rules** above; `make arch` must pass.
- Both the native pure crates (workspace `default-members`) and the full `wasm32-unknown-unknown` workspace must pass Clippy and rustdoc with zero warnings (`-D warnings`).
- Never use bare `#[allow(...)]`; when a local override is genuinely required, use `#[expect(..., reason = "...")]` so stale suppressions fail CI automatically.
- Always run `make fmt` before committing Rust edits so `fmt-check` passes cleanly.

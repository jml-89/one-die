# AGENTS.md

Instructions for coding agents working in `one-die`.

## Overview

`one-die` is a pure Rust/WebAssembly 3D WebGL2 application bundled with [Trunk](https://trunkrs.dev/). There is no TypeScript or hand-written JavaScript. The repository is organized as a 5-crate Cargo workspace with compiler-enforced DDD Anti-Corruption Layers (ACLs):

- `crates/one-die-sim`: Pure deterministic simulation domain and multi-rate time kernel (`120 Hz` physics / `60 Hz` kinematics / `15 Hz` behavior). Depends only on `glam` (never `web-sys`, `wasm-bindgen`, or `getrandom`).
- `crates/one-die-presentation`: Pure-Rust Sim ↔ Render & Audio ACL (camera + raycast, procedural meshes, snapshot interpolation → `RenderFrame`, event planning → `AudioCommand`). Depends only on `one-die-sim` and `glam`.
- `crates/one-die-render-webgl`: 3-pass WebGL2 Risograph renderer + GLSL shaders. Depends strictly on `one-die-presentation` (never `one-die-sim`).
- `crates/one-die-audio-webaudio`: Thin `AudioContext` executor. Depends strictly on `one-die-presentation` (never `one-die-sim`).
- `crates/one-die-web`: `cdylib` Trunk browser entrypoint & Wasm-World ACL (DOM/Canvas, `rAF` clock, input queue, `getrandom/js` seeding, composition root).

## Git & Pull Request Workflow

Follow this end-to-end flow for every change:

1. **Implement on a feature branch.**
   - Never commit directly to `main`.
   - Start from an up-to-date `main` and create a descriptive branch (e.g., `feat/<topic>`, `fix/<topic>`, `chore/<topic>`, `docs/<topic>`).

2. **Commit often.**
   - Make small, focused, logical commits as you go rather than one large commit at the end.
   - Use conventional commit prefixes matching repository history (`feat:`, `fix:`, `style:`, `refactor:`, `docs:`, `ci:`, `chore:`).

3. **Run the remote CI suite locally before pushing.**
   - Run `make ci` (or `./scripts/ci.sh`) so formatting, unit tests, native & wasm32 Clippy lints, and the release Trunk build are verified before opening or updating a PR.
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
| `make ci` | `./scripts/ci.sh` | Full CI suite: `fmt-check`, `test`, `clippy-native`, `clippy-wasm`, `doc`, `build` |
| `make check` | `./scripts/ci.sh check` | Everything in CI except the release Trunk build |
| `make fmt` | `./scripts/ci.sh fmt` | `cargo fmt --all` |
| `make fmt-check` | `./scripts/ci.sh fmt-check` | `cargo fmt --all -- --check` |
| `make test` | `./scripts/ci.sh test` | `cargo test --locked -p one-die-sim -p one-die-presentation` |
| `make clippy` | `./scripts/ci.sh clippy` | Native pure-crate and full-workspace `wasm32-unknown-unknown` Clippy (`-D warnings`) |
| `make clippy-native` | `./scripts/ci.sh clippy-native` | `cargo clippy --locked -p one-die-sim -p one-die-presentation --all-targets --all-features -- -D warnings` |
| `make clippy-wasm` | `./scripts/ci.sh clippy-wasm` | `cargo clippy --locked --workspace --target wasm32-unknown-unknown --all-features -- -D warnings` |
| `make doc` | `./scripts/ci.sh doc` | Rustdoc warnings check (`-D warnings`, private items included) on native pure crates & wasm32 workspace |
| `make build` | `./scripts/ci.sh build` | `trunk build --release` |
| `make serve` | `trunk serve` | Local dev server on `http://127.0.0.1:8080` |

Multiple operations can also be chained with `./scripts/ci.sh`, e.g. `./scripts/ci.sh fmt test clippy`.

## Code Quality Notes

- Strict `rustc`, `rustdoc`, and `clippy` lints (`all`, `pedantic`, `nursery`, `cargo`, plus targeted restriction and module-hygiene lints) are configured as the shared workspace baseline in root `Cargo.toml` (`[workspace.lints.*]`), `clippy.toml`, and `rustfmt.toml`.
- Preserve crate ACL invariants: `one-die-sim` must never depend on browser, audio, mesh, camera, or `getrandom` crates; `one-die-render-webgl` and `one-die-audio-webaudio` must depend only on `one-die-presentation` (never `one-die-sim`).
- Both native pure crates (`one-die-sim`, `one-die-presentation`) and the full `wasm32-unknown-unknown` workspace must pass Clippy and rustdoc with zero warnings (`-D warnings`).
- Never use bare `#[allow(...)]`; when a local override is genuinely required, use `#[expect(..., reason = "...")]` so stale suppressions fail CI automatically.
- Always run `make fmt` before committing Rust edits so `fmt-check` passes cleanly.

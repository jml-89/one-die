#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# The pure-Rust crates (no browser dependencies) are exactly the workspace `default-members`,
# so plain `cargo test` / `cargo clippy` target them; scripts/check_arch.py keeps that list
# equal to the pure layers declared in architecture.toml.
usage() {
  cat <<'EOF'
Usage: ./scripts/ci.sh [command ...]

Run remote CI suite operations locally (single source of truth shared with
.github/workflows/ci.yml). With no arguments, runs the full CI suite (`all`).

Commands:
  all            Run full CI suite: arch, purity, deny, api, fmt-check, test, clippy-native,
                 clippy-wasm, doc, build
  check          Run fast checks (everything except release Trunk build)
  arch           Check crate boundaries, functional-core purity rules and file-size limits
                 against architecture.toml
  purity         Build each functional-core crate alone for a target without std (cargo-hack)
  deny           Check dependency features, sources and advisories (cargo-deny)
  api            Check each functional-core crate's public API against api/<crate>.txt
                 (cargo-public-api)
  api-update     Rewrite api/<crate>.txt from the current public API
  unsafe-report  Report which crates in the functional core's dependency tree forbid unsafe
                 (cargo-geiger; informational, not part of CI)
  fp-sync        Copy clippy-fp.toml into every functional-core crate as its clippy.toml
  fmt            Format all Rust code with rustfmt
  fmt-check      Check formatting (cargo fmt --all -- --check)
  test           Run unit tests (cargo test --locked)
  clippy         Run Clippy for both native and wasm32 targets
  clippy-native  Run Clippy for native targets (--locked --all-targets --all-features -D warnings)
  clippy-wasm    Run Clippy for wasm32-unknown-unknown (--locked --all-features -D warnings)
  doc            Check rustdoc warnings on native and wasm32 targets
  build          Build release WASM bundle (trunk build --release)
  setup          Install required Rust components, targets, trunk, cargo-hack, cargo-deny,
                 cargo-public-api and the pinned nightly it reads rustdoc JSON with
  help           Show this help message
EOF
}

step() {
  printf '\n==> %s\n' "$1"
}

require_wasm_target() {
  if command -v rustup >/dev/null 2>&1; then
    if ! rustup target list --installed | grep -qx 'wasm32-unknown-unknown'; then
      echo "error: rust target 'wasm32-unknown-unknown' is not installed." >&2
      echo "hint: run './scripts/ci.sh setup' or 'rustup target add wasm32-unknown-unknown'" >&2
      exit 1
    fi
  fi
}

require_trunk() {
  if ! command -v trunk >/dev/null 2>&1; then
    echo "error: 'trunk' is not installed or not on PATH." >&2
    echo "hint: run './scripts/ci.sh setup' or 'cargo install --locked trunk'" >&2
    exit 1
  fi
}

# cargo-public-api reads rustdoc's JSON output, which only a nightly toolchain emits and whose
# format changes between nightlies. Pin one so the snapshots under api/ are reproducible; bump
# it together with cargo-public-api and regenerate with `make api-update`.
API_TOOLCHAIN="nightly-2027-01-01"

# Target without `std` that the functional-core crates must build for ([fp] in architecture.toml).
fp_target() {
  python3 scripts/check_arch.py --fp-target
}

require_cargo_tool() {
  if ! command -v "cargo-$1" >/dev/null 2>&1; then
    echo "error: 'cargo $1' is not installed or not on PATH." >&2
    echo "hint: run './scripts/ci.sh setup' or 'cargo install --locked cargo-$1'" >&2
    exit 1
  fi
}

install_cargo_tool() {
  if command -v "cargo-$1" >/dev/null 2>&1; then
    step "cargo-$1 already installed"
  elif command -v cargo-binstall >/dev/null 2>&1; then
    step "Installing cargo-$1"
    cargo binstall -y "cargo-$1"
  else
    step "Installing cargo-$1"
    cargo install --locked "cargo-$1"
  fi
}

install_trunk_prebuilt() {
  local os arch target url bin_dir tmp_dir
  os="$(uname -s)"
  arch="$(uname -m)"

  case "$os/$arch" in
    Linux/x86_64) target="x86_64-unknown-linux-gnu" ;;
    Linux/aarch64|Linux/arm64) target="aarch64-unknown-linux-gnu" ;;
    Darwin/x86_64) target="x86_64-apple-darwin" ;;
    Darwin/arm64|Darwin/aarch64) target="aarch64-apple-darwin" ;;
    *) return 1 ;;
  esac

  command -v curl >/dev/null 2>&1 || return 1
  command -v tar >/dev/null 2>&1 || return 1

  bin_dir="${CARGO_HOME:-$HOME/.cargo}/bin"
  mkdir -p "$bin_dir"
  url="https://github.com/trunk-rs/trunk/releases/latest/download/trunk-${target}.tar.gz"
  tmp_dir="$(mktemp -d)"

  if curl -fsSL "$url" | tar -xz -C "$tmp_dir" trunk; then
    install -m 0755 "$tmp_dir/trunk" "$bin_dir/trunk"
    rm -rf "$tmp_dir"
    return 0
  fi

  rm -rf "$tmp_dir"
  return 1
}

run_setup() {
  step "Installing Rust components (rustfmt, clippy) and the wasm32 and no-std targets"
  if command -v rustup >/dev/null 2>&1; then
    rustup component add rustfmt clippy
    rustup target add wasm32-unknown-unknown "$(fp_target)"
  else
    echo "warning: 'rustup' not found; skipping component/target installation." >&2
  fi

  if command -v trunk >/dev/null 2>&1; then
    step "Trunk already installed ($(trunk --version))"
  else
    step "Installing Trunk"
    if command -v cargo-binstall >/dev/null 2>&1; then
      cargo binstall -y trunk
    elif install_trunk_prebuilt; then
      echo "Installed prebuilt $(trunk --version)"
    else
      cargo install --locked trunk
    fi
  fi

  install_cargo_tool hack
  install_cargo_tool deny
  install_cargo_tool public-api
  if command -v rustup >/dev/null 2>&1; then
    step "Installing $API_TOOLCHAIN (rustdoc JSON for cargo-public-api)"
    rustup toolchain install "$API_TOOLCHAIN" --profile minimal
  fi
}

run_arch() {
  step "Checking architecture policy (architecture.toml)"
  python3 scripts/check_arch.py
}

run_purity() {
  require_cargo_tool hack
  local target crate packages=()
  target="$(fp_target)"
  if command -v rustup >/dev/null 2>&1; then
    if ! rustup target list --installed | grep -qx "$target"; then
      echo "error: rust target '$target' is not installed." >&2
      echo "hint: run './scripts/ci.sh setup' or 'rustup target add $target'" >&2
      exit 1
    fi
  fi
  for crate in $(python3 scripts/check_arch.py --fp-crates); do
    packages+=(-p "$crate")
  done
  step "Building each functional-core crate alone for $target (a target with no std)"
  # cargo-hack builds one package per invocation, so no crate can lean on a feature that only a
  # sibling switches on; the target has no std, so nothing can reach a clock, a file or a thread.
  cargo hack check --locked --each-feature --target "$target" "${packages[@]}"
}

run_deny() {
  require_cargo_tool deny
  step "Checking dependency features, sources and advisories (deny.toml)"
  cargo deny --locked check bans sources advisories
}

# Prints the public API of functional-core crate "$1", one item per line.
public_api_of() {
  cargo "+$API_TOOLCHAIN" public-api --package "$1" -sss
}

require_api_toolchain() {
  require_cargo_tool public-api
  if command -v rustup >/dev/null 2>&1; then
    if ! rustup toolchain list | grep -q "^$API_TOOLCHAIN"; then
      echo "error: toolchain '$API_TOOLCHAIN' is not installed." >&2
      echo "hint: run './scripts/ci.sh setup' or 'rustup toolchain install $API_TOOLCHAIN --profile minimal'" >&2
      exit 1
    fi
  fi
}

run_api() {
  require_api_toolchain
  step "Checking functional-core public APIs against api/"
  local crate current status=0
  current="$(mktemp)"
  for crate in $(python3 scripts/check_arch.py --fp-crates); do
    public_api_of "$crate" >"$current"
    if ! diff -u "api/$crate.txt" "$current"; then
      echo "error: the public API of $crate differs from api/$crate.txt." >&2
      status=1
    fi
  done
  rm -f "$current"
  if [[ $status -ne 0 ]]; then
    echo "hint: if the change above is intended, run 'make api-update' and commit the result." >&2
    exit 1
  fi
}

run_api_update() {
  require_api_toolchain
  step "Rewriting api/ from the current functional-core public APIs"
  local crate
  mkdir -p api
  for crate in $(python3 scripts/check_arch.py --fp-crates); do
    public_api_of "$crate" >"api/$crate.txt"
  done
}

run_unsafe_report() {
  require_cargo_tool geiger
  step "Reporting unsafe usage beneath the functional core (informational)"
  (cd crates/one-die-sim-core && cargo geiger --forbid-only)
}

run_fp_sync() {
  step "Syncing clippy-fp.toml into the functional-core crates"
  python3 scripts/check_arch.py --sync-fp-clippy
}

run_fmt() {
  step "Formatting Rust code"
  cargo fmt --all
}

run_fmt_check() {
  step "Checking formatting"
  cargo fmt --all -- --check
}

run_test() {
  step "Running unit tests (pure-Rust crates)"
  cargo test --locked
}

run_clippy_native() {
  step "Running Clippy (native: pure-Rust crates)"
  cargo clippy --locked --all-targets --all-features -- -D warnings
}

run_clippy_wasm() {
  require_wasm_target
  step "Running Clippy (wasm32: full workspace)"
  cargo clippy --locked --workspace --target wasm32-unknown-unknown --all-features -- -D warnings
}

run_doc() {
  require_wasm_target
  step "Checking rustdoc (native pure crates & wasm32 full workspace)"
  RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --document-private-items
  RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --document-private-items --target wasm32-unknown-unknown
}

run_build() {
  require_wasm_target
  require_trunk
  step "Building release WASM bundle"
  trunk build --release
}

run_command() {
  case "$1" in
    all|ci)
      run_arch
      run_purity
      run_deny
      run_api
      run_fmt_check
      run_test
      run_clippy_native
      run_clippy_wasm
      run_doc
      run_build
      ;;
    check)
      run_arch
      run_purity
      run_deny
      run_api
      run_fmt_check
      run_test
      run_clippy_native
      run_clippy_wasm
      run_doc
      ;;
    arch)
      run_arch
      ;;
    purity)
      run_purity
      ;;
    deny)
      run_deny
      ;;
    api)
      run_api
      ;;
    api-update)
      run_api_update
      ;;
    unsafe-report)
      run_unsafe_report
      ;;
    fp-sync)
      run_fp_sync
      ;;
    fmt)
      run_fmt
      ;;
    fmt-check)
      run_fmt_check
      ;;
    test)
      run_test
      ;;
    clippy)
      run_clippy_native
      run_clippy_wasm
      ;;
    clippy-native)
      run_clippy_native
      ;;
    clippy-wasm)
      run_clippy_wasm
      ;;
    doc)
      run_doc
      ;;
    build)
      run_build
      ;;
    setup)
      run_setup
      ;;
    help|-h|--help)
      usage
      ;;
    *)
      echo "error: unknown command '$1'" >&2
      echo >&2
      usage >&2
      exit 1
      ;;
  esac
}

if [[ $# -eq 0 ]]; then
  run_command all
else
  for cmd in "$@"; do
    run_command "$cmd"
  done
fi

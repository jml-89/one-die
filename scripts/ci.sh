#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

usage() {
  cat <<'EOF'
Usage: ./scripts/ci.sh [command ...]

Run remote CI suite operations locally (single source of truth shared with
.github/workflows/ci.yml). With no arguments, runs the full CI suite (`all`).

Commands:
  all            Run full CI suite: fmt-check, test, clippy-native, clippy-wasm, build
  check          Run fast checks (everything except release Trunk build)
  fmt            Format all Rust code with rustfmt
  fmt-check      Check formatting (cargo fmt --all -- --check)
  test           Run unit tests (cargo test)
  clippy         Run Clippy for both native and wasm32 targets
  clippy-native  Run Clippy for native targets (-D warnings)
  clippy-wasm    Run Clippy for wasm32-unknown-unknown (-D warnings)
  build          Build release WASM bundle (trunk build --release)
  setup          Install required Rust components, wasm32 target, and trunk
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

run_setup() {
  step "Installing Rust components (rustfmt, clippy) and wasm32-unknown-unknown target"
  if command -v rustup >/dev/null 2>&1; then
    rustup component add rustfmt clippy
    rustup target add wasm32-unknown-unknown
  else
    echo "warning: 'rustup' not found; skipping component/target installation." >&2
  fi

  if command -v trunk >/dev/null 2>&1; then
    step "Trunk already installed ($(trunk --version))"
  else
    step "Installing Trunk"
    if command -v cargo-binstall >/dev/null 2>&1; then
      cargo binstall -y trunk
    else
      cargo install --locked trunk
    fi
  fi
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
  step "Running unit tests"
  cargo test
}

run_clippy_native() {
  step "Running Clippy (native)"
  cargo clippy --all-targets -- -D warnings
}

run_clippy_wasm() {
  require_wasm_target
  step "Running Clippy (wasm32)"
  cargo clippy --target wasm32-unknown-unknown -- -D warnings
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
      run_fmt_check
      run_test
      run_clippy_native
      run_clippy_wasm
      run_build
      ;;
    check)
      run_fmt_check
      run_test
      run_clippy_native
      run_clippy_wasm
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

#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# Pure-Rust crates (no browser dependencies) tested and linted natively. These are exactly the
# workspace `default-members`; scripts/check_arch.py keeps that list honest.
PURE_CRATES=(
  -p one-die-kernel
  -p one-die-terrain
  -p one-die-die
  -p one-die-pond
  -p one-die-sim
  -p one-die-presentation
)

usage() {
  cat <<'EOF'
Usage: ./scripts/ci.sh [command ...]

Run remote CI suite operations locally (single source of truth shared with
.github/workflows/ci.yml). With no arguments, runs the full CI suite (`all`).

Commands:
  all            Run full CI suite: arch, fmt-check, test, clippy-native, clippy-wasm, doc, build
  check          Run fast checks (everything except release Trunk build)
  arch           Check crate boundaries and file-size limits against architecture.toml
  fmt            Format all Rust code with rustfmt
  fmt-check      Check formatting (cargo fmt --all -- --check)
  test           Run unit tests (cargo test --locked)
  clippy         Run Clippy for both native and wasm32 targets
  clippy-native  Run Clippy for native targets (--locked --all-targets --all-features -D warnings)
  clippy-wasm    Run Clippy for wasm32-unknown-unknown (--locked --all-features -D warnings)
  doc            Check rustdoc warnings on native and wasm32 targets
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
    elif install_trunk_prebuilt; then
      echo "Installed prebuilt $(trunk --version)"
    else
      cargo install --locked trunk
    fi
  fi
}

run_arch() {
  step "Checking architecture policy (architecture.toml)"
  python3 scripts/check_arch.py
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
  cargo test --locked "${PURE_CRATES[@]}"
}

run_clippy_native() {
  step "Running Clippy (native: pure-Rust crates)"
  cargo clippy --locked "${PURE_CRATES[@]}" --all-targets --all-features -- -D warnings
}

run_clippy_wasm() {
  require_wasm_target
  step "Running Clippy (wasm32: full workspace)"
  cargo clippy --locked --workspace --target wasm32-unknown-unknown --all-features -- -D warnings
}

run_doc() {
  require_wasm_target
  step "Checking rustdoc (native pure crates & wasm32 full workspace)"
  RUSTDOCFLAGS="-D warnings" cargo doc --locked "${PURE_CRATES[@]}" --no-deps --document-private-items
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
      run_fmt_check
      run_test
      run_clippy_native
      run_clippy_wasm
      run_doc
      run_build
      ;;
    check)
      run_arch
      run_fmt_check
      run_test
      run_clippy_native
      run_clippy_wasm
      run_doc
      ;;
    arch)
      run_arch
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

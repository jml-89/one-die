#!/usr/bin/env bash
# Behavior-preservation check for refactors: records the golden end-to-end trace of a baseline
# git ref on this machine, then requires the current working tree to reproduce it exactly.
#
# Usage: ./scripts/golden.sh [base-ref] [exact|values]      (default: origin/main exact)
#
# `exact` compares the full trace. `values` compares the name-blind values trace instead, for
# refactors that rename published types, fields, or data-carrying variants.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

BASE_REF="${1:-origin/main}"
MODE="${2:-exact}"
case "$MODE" in
  exact) LINE=GOLDEN_TRACE; EXPECTED_VAR=ONE_DIE_GOLDEN_TRACE ;;
  values) LINE=GOLDEN_VALUES; EXPECTED_VAR=ONE_DIE_GOLDEN_VALUES ;;
  *) echo "error: unknown mode '$MODE' (expected exact or values)." >&2; exit 2 ;;
esac
TEST_ARGS=(--locked -p one-die-app --test golden_trace -- --nocapture)
# The baseline must build into its own target directory: a shared one lets Cargo reuse the
# baseline's test binary for the working tree, which would make this check pass vacuously.
BASELINE_TARGET_DIR="$ROOT_DIR/target/golden-baseline"

worktree="$(mktemp -d)"
cleanup() {
  git worktree remove --force "$worktree" >/dev/null 2>&1 || true
  rm -rf "$worktree"
}
trap cleanup EXIT

printf '==> Recording golden trace of %s\n' "$BASE_REF"
git worktree add --detach --quiet "$worktree" "$BASE_REF"
if [[ ! -f "$worktree/crates/one-die-app/tests/golden_trace.rs" ]]; then
  echo "error: $BASE_REF predates the golden trace test; choose a newer base ref." >&2
  exit 1
fi
baseline="$(cd "$worktree" && env -u ONE_DIE_GOLDEN_TRACE -u ONE_DIE_GOLDEN_VALUES \
  CARGO_TARGET_DIR="$BASELINE_TARGET_DIR" cargo test "${TEST_ARGS[@]}" \
  | sed -n "s/^$LINE=//p")"
if [[ -z "$baseline" ]]; then
  echo "error: $BASE_REF did not print a $LINE line." >&2
  exit 1
fi
printf '    baseline: %s\n' "$baseline"

printf '==> Checking the working tree reproduces it\n'
env -u ONE_DIE_GOLDEN_TRACE -u ONE_DIE_GOLDEN_VALUES "$EXPECTED_VAR=$baseline" \
  cargo test "${TEST_ARGS[@]}"
if [[ "$MODE" == exact ]]; then
  printf 'golden trace unchanged: observable behavior is identical to %s.\n' "$BASE_REF"
else
  printf 'golden values unchanged: every published value is identical to %s (names may differ).\n' "$BASE_REF"
fi

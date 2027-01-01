#!/usr/bin/env python3
"""Fail when the workspace drifts from the policy in `architecture.toml`.

Uses only `cargo metadata` and the Python standard library, so it runs anywhere CI does.
"""

from __future__ import annotations

import json
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load_metadata() -> dict:
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(out)


def check_graph(policy: dict, meta: dict, errors: list[str]) -> None:
    declared: dict = policy["crates"]
    layers: dict = policy["layers"]
    members = set(meta["workspace_members"])
    packages = {p["id"]: p for p in meta["packages"]}
    workspace = {packages[i]["name"]: packages[i] for i in members}

    for name in sorted(set(workspace) - set(declared)):
        errors.append(f"{name}: workspace crate is not declared in architecture.toml")
    for name in sorted(set(declared) - set(workspace)):
        errors.append(f"{name}: declared in architecture.toml but not a workspace crate")

    for name, rule in sorted(declared.items()):
        if rule["layer"] not in layers:
            errors.append(f"{name}: unknown layer '{rule['layer']}'")
        pkg = workspace.get(name)
        if pkg is None:
            continue
        # Dev-dependencies are held to the same lists: tests may not tunnel through a boundary.
        direct = {d["name"] for d in pkg["dependencies"]}
        internal = direct & set(workspace)
        external = direct - set(workspace)
        for kind, actual, allowed in (
            ("internal", internal, set(rule["internal"])),
            ("external", external, set(rule["external"])),
        ):
            for dep in sorted(actual - allowed):
                errors.append(f"{name}: forbidden {kind} dependency on '{dep}'")
            for dep in sorted(allowed - actual):
                errors.append(
                    f"{name}: architecture.toml allows {kind} dependency '{dep}' that is unused"
                    " (remove the stale allowance)"
                )
        for dep in sorted(set(rule["internal"])):
            dep_rule = declared.get(dep)
            if dep_rule and dep_rule["layer"] not in layers.get(rule["layer"], []):
                errors.append(
                    f"{name} ({rule['layer']}) may not depend on {dep} ({dep_rule['layer']}):"
                    " layer rule violated"
                )

    # Transitive purity: walk the resolved graph from every pure crate.
    purity = policy["purity"]
    forbidden = set(purity["forbidden"])
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    for name, rule in sorted(declared.items()):
        pkg = workspace.get(name)
        if pkg is None or rule["layer"] not in purity["layers"]:
            continue
        seen: set[str] = set()
        stack = [pkg["id"]]
        while stack:
            pid = stack.pop()
            if pid in seen:
                continue
            seen.add(pid)
            stack.extend(nodes[pid]["dependencies"])
        for hit in sorted({packages[i]["name"] for i in seen} & forbidden):
            errors.append(f"{name}: pure crate transitively depends on forbidden '{hit}'")


def check_file_sizes(policy: dict, errors: list[str]) -> None:
    limits = policy["limits"]
    max_lines: int = limits["max_lines"]
    legacy: dict[str, int] = limits.get("legacy", {})
    seen_legacy: set[str] = set()

    for path in sorted((ROOT / "crates").rglob("*.rs")):
        rel = path.relative_to(ROOT).as_posix()
        with path.open(encoding="utf-8") as handle:
            lines = sum(1 for _ in handle)
        ceiling = legacy.get(rel)
        if ceiling is None:
            if lines > max_lines:
                errors.append(
                    f"{rel}: {lines} lines exceeds the {max_lines}-line limit (split the module)"
                )
            continue
        seen_legacy.add(rel)
        if lines > ceiling:
            errors.append(f"{rel}: {lines} lines exceeds its legacy ceiling of {ceiling}")
        elif lines <= max_lines:
            errors.append(f"{rel}: now within the limit; delete its [limits.legacy] entry")
        elif lines < ceiling:
            errors.append(
                f"{rel}: shrank to {lines} lines; ratchet its legacy ceiling down from {ceiling}"
            )

    for rel in sorted(set(legacy) - seen_legacy):
        errors.append(f"{rel}: [limits.legacy] entry points at a file that no longer exists")


def main() -> int:
    with (ROOT / "architecture.toml").open("rb") as handle:
        policy = tomllib.load(handle)
    errors: list[str] = []
    check_graph(policy, load_metadata(), errors)
    check_file_sizes(policy, errors)
    if errors:
        print(f"architecture check failed ({len(errors)} violation(s)):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1
    print(f"architecture check passed ({len(policy['crates'])} crates).")
    return 0


if __name__ == "__main__":
    sys.exit(main())

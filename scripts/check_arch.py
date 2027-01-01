#!/usr/bin/env python3
"""Fail when the workspace drifts from the policy in `architecture.toml`.

Uses only `cargo metadata` and the Python standard library, so it runs anywhere CI does.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def cargo_metadata(*extra: str) -> dict | None:
    proc = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", *extra],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        print(proc.stderr, file=sys.stderr)
        return None
    return json.loads(proc.stdout)


def check_graph(policy: dict, meta: dict, resolved: dict | None, errors: list[str]) -> None:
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
    pure = {n for n, r in declared.items() if r["layer"] in purity["layers"]}
    defaults = {packages[i]["name"] for i in meta["workspace_default_members"]}
    for name in sorted(pure - defaults):
        errors.append(f"{name}: pure crate missing from workspace default-members (untested)")
    for name in sorted(defaults - pure):
        errors.append(f"{name}: browser crate listed in workspace default-members")
    forbidden = set(purity["forbidden"])
    if resolved is None:
        errors.append(
            "could not resolve the dependency graph with --locked (see cargo output above);"
            " update Cargo.lock so transitive purity can be checked"
        )
        return
    resolved_names = {p["id"]: p["name"] for p in resolved["packages"]}
    nodes = {n["id"]: n for n in resolved["resolve"]["nodes"]}
    for name in sorted(pure & set(workspace)):
        seen: set[str] = set()
        stack = [workspace[name]["id"]]
        while stack:
            pid = stack.pop()
            if pid in seen:
                continue
            seen.add(pid)
            stack.extend(nodes[pid]["dependencies"])
        for hit in sorted({resolved_names[i] for i in seen} & forbidden):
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


# A function head: indentation, visibility (if any), and name. rustfmt (enforced by CI) puts
# every `fn` at the start of its line, so a line-anchored match finds each one exactly once.
FN_HEAD = re.compile(
    r"^(?P<indent>[ \t]*)(?P<vis>pub(?:\([^)]*\))?[ \t]+)?"
    r"(?:(?:const|async|unsafe|extern(?:[ \t]+\"[^\"]*\")?)[ \t]+)*fn[ \t]+(?P<name>\w+)",
    re.M,
)
# An item that opens a block of associated functions, at the start of its (rustfmt) line.
BLOCK_HEAD = re.compile(r"^[ \t]*(?:pub(?:\([^)]*\))?[ \t]+)?(?:unsafe[ \t]+)?(impl\b|trait\b)")
TRAIT_IMPL = re.compile(r"^[ \t]*(?:unsafe[ \t]+)?impl\b.*\bfor\b")


def strip_comments(text: str) -> str:
    """Blank out comments (keeping line numbers) so prose never looks like code."""
    text = re.sub(r"/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m.group()), text, flags=re.S)
    return re.sub(r"//[^\n]*", "", text)


def mut_signatures(text: str) -> tuple[list[tuple[int, str]], list[tuple[int, str]]]:
    """Functions whose signature takes `&mut`, split into (public, crate-private).

    Public means callable from outside the crate: a `pub fn`, or a method of a trait this crate
    declares or implements (those have no visibility keyword of their own).
    """
    lines = text.split("\n")
    public: list[tuple[int, str]] = []
    private: list[tuple[int, str]] = []
    for head in FN_HEAD.finditer(text):
        stops = [i for i in (text.find("{", head.end()), text.find(";", head.end())) if i != -1]
        signature = text[head.start() : min(stops, default=len(text))]
        if "&mut" not in signature:
            continue
        line_no = text.count("\n", 0, head.start()) + 1
        vis = (head.group("vis") or "").strip()
        exposed = vis == "pub"
        if not vis:
            # Find the enclosing `impl`/`trait` block: the nearest less-indented block head.
            for above in range(line_no - 2, -1, -1):
                line = lines[above]
                if not line.strip() or len(line) - len(line.lstrip()) >= len(head.group("indent")):
                    continue
                kind = BLOCK_HEAD.match(line)
                exposed = bool(kind) and (kind.group(1) == "trait" or bool(TRAIT_IMPL.match(line)))
                break
        (public if exposed else private).append((line_no, head.group("name")))
    return public, private


def check_functional_core(
    policy: dict, meta: dict, resolved: dict | None, errors: list[str]
) -> None:
    fp: dict = policy.get("fp", {})
    fp_crates: list[str] = fp.get("crates", [])
    legacy: dict[str, int] = fp.get("legacy_private_mut", {})
    packages = {p["name"]: p for p in meta["packages"] if p["id"] in set(meta["workspace_members"])}
    template = ROOT / "clippy-fp.toml"

    for name in sorted(set(legacy) - set(fp_crates)):
        errors.append(f"{name}: [fp.legacy_private_mut] entry for a crate that is not in [fp].crates")

    for name in fp_crates:
        pkg = packages.get(name)
        if pkg is None:
            errors.append(f"{name}: listed in [fp].crates but not a workspace crate")
            continue
        crate_dir = Path(pkg["manifest_path"]).parent
        rel_dir = crate_dir.relative_to(ROOT).as_posix()

        for dep in sorted({d["name"] for d in pkg["dependencies"] if d["kind"] != "dev"}):
            if dep in packages and dep not in fp_crates:
                errors.append(
                    f"{name}: functional-core crate depends on '{dep}', which is not in [fp].crates"
                )

        lib = next((t for t in pkg["targets"] if "lib" in t["kind"]), None)
        if lib is None:
            errors.append(f"{name}: functional-core crate has no library target")
            continue
        if lib["test"]:
            errors.append(
                f"{name}: set `test = false` under [lib] (tests of a pure crate live in tests/)"
            )
        root_src = strip_comments(Path(lib["src_path"]).read_text(encoding="utf-8"))
        for attr in ("#![no_std]", "#![forbid(unsafe_code)]"):
            if attr not in root_src:
                errors.append(f"{name}: {rel_dir}/src/lib.rs must declare `{attr}`")

        crate_clippy = crate_dir / "clippy.toml"
        if not crate_clippy.is_file() or crate_clippy.read_bytes() != template.read_bytes():
            errors.append(
                f"{name}: {rel_dir}/clippy.toml must be a copy of clippy-fp.toml (run `make fp-sync`)"
            )

        private_count = 0
        private_sites: list[str] = []
        for path in sorted((crate_dir / "src").rglob("*.rs")):
            rel = path.relative_to(ROOT).as_posix()
            text = strip_comments(path.read_text(encoding="utf-8"))
            public, private = mut_signatures(text)
            private_count += len(private)
            private_sites += [f"{rel}:{line_no} `{fn_name}`" for line_no, fn_name in private]
            for line_no, fn_name in public:
                errors.append(
                    f"{rel}:{line_no}: public fn `{fn_name}` takes `&mut`"
                    " (take the value and return the new one)"
                )
            for pattern, what in (
                (r"^[ \t]*(?:pub(?:\([^)]*\))?[ \t]+)?static\b", "a `static`"),
                (r"\bthread_local!", "`thread_local!`"),
                (r"#\[(?:cfg\(test\)|test)\]", "a unit test (move it to tests/)"),
            ):
                for hit in re.finditer(pattern, text, re.M):
                    line_no = text.count("\n", 0, hit.start()) + 1
                    errors.append(f"{rel}:{line_no}: functional-core crate declares {what}")

        ceiling = legacy.get(name, 0)
        if private_count > ceiling:
            errors.append(
                f"{name}: {private_count} crate-private fn(s) take `&mut`, over its ceiling of"
                f" {ceiling} (return the new value instead): " + ", ".join(private_sites)
            )
        elif private_count < ceiling:
            errors.append(
                f"{name}: down to {private_count} crate-private `&mut` fn(s); ratchet"
                f" [fp.legacy_private_mut] down from {ceiling}"
                + (" (delete the entry)" if private_count == 0 else "")
            )

    # Everything a functional-core crate can reach must be another one or an allowed crate.
    if resolved is None:
        return
    allowed = set(fp.get("external_closure", [])) | set(fp_crates)
    names = {p["id"]: p["name"] for p in resolved["packages"]}
    nodes = {n["id"]: n for n in resolved["resolve"]["nodes"]}
    ids = {p["name"]: p["id"] for p in resolved["packages"] if p["name"] in packages}
    reached: set[str] = set()
    for name in fp_crates:
        if name not in ids:
            continue
        seen: set[str] = set()
        stack = [ids[name]]
        while stack:
            pid = stack.pop()
            if pid in seen:
                continue
            seen.add(pid)
            stack.extend(
                d["pkg"]
                for d in nodes[pid]["deps"]
                if any(k["kind"] != "dev" for k in d["dep_kinds"])
            )
        reached |= {names[i] for i in seen}
        for dep in sorted({names[i] for i in seen} - allowed):
            errors.append(
                f"{name}: functional-core crate reaches '{dep}', which is not in"
                " [fp].external_closure"
            )
    for dep in sorted(set(fp.get("external_closure", [])) - reached):
        errors.append(f"[fp].external_closure allows '{dep}', which no functional-core crate uses")


def sync_fp_clippy(policy: dict, meta: dict) -> int:
    """Copies clippy-fp.toml into every functional-core crate as its clippy.toml."""
    packages = {p["name"]: p for p in meta["packages"]}
    template = (ROOT / "clippy-fp.toml").read_bytes()
    for name in policy.get("fp", {}).get("crates", []):
        target = Path(packages[name]["manifest_path"]).parent / "clippy.toml"
        if not target.is_file() or target.read_bytes() != template:
            target.write_bytes(template)
            print(f"updated {target.relative_to(ROOT).as_posix()}")
    return 0


def main() -> int:
    with (ROOT / "architecture.toml").open("rb") as handle:
        policy = tomllib.load(handle)
    errors: list[str] = []
    # Direct edges come from the manifests alone, so a new edge is reported even before
    # Cargo.lock is regenerated; transitive purity needs the locked resolution.
    manifests = cargo_metadata("--no-deps")
    if manifests is None:
        return 1
    if sys.argv[1:] == ["--fp-crates"]:
        print(" ".join(policy.get("fp", {}).get("crates", [])))
        return 0
    if sys.argv[1:] == ["--fp-target"]:
        print(policy["fp"]["no_std_target"])
        return 0
    if sys.argv[1:] == ["--sync-fp-clippy"]:
        return sync_fp_clippy(policy, manifests)
    resolved = cargo_metadata("--locked")
    check_graph(policy, manifests, resolved, errors)
    check_functional_core(policy, manifests, resolved, errors)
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

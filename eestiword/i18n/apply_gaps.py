#!/usr/bin/env python3
"""Add the remaining Estonian catalog rows without rewriting existing translations."""

from __future__ import annotations

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parent
ET = ROOT / "locales" / "et"


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / f"{name}.py")
    if spec is None or spec.loader is None:
        raise SystemExit(f"cannot load {name}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def unescape(s: str) -> str:
    out: list[str] = []
    i = 0
    while i < len(s):
        if s[i] == "\\" and i + 1 < len(s):
            mapping = {"n": "\n", "t": "\t", "\\": "\\"}
            nxt = mapping.get(s[i + 1])
            if nxt is not None:
                out.append(nxt)
                i += 2
                continue
        out.append(s[i])
        i += 1
    return "".join(out)


def escape(s: str) -> str:
    return s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n")


def parse_catalog(path: Path) -> tuple[list[str], dict[tuple[str, str], str]]:
    header: list[str] = []
    rows: dict[tuple[str, str], str] = {}
    seen_data = False
    for line in path.read_text(encoding="utf-8").splitlines():
        if not seen_data and (not line.strip() or line.startswith("#")):
            header.append(line)
            continue
        seen_data = True
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 3:
            continue
        rows[(parts[0], unescape(parts[1]))] = unescape(parts[2])
    return header, rows


def write_catalog(path: Path, header: list[str], rows: dict[tuple[str, str], str]) -> None:
    lines = list(header)
    if lines and lines[-1] != "":
        lines.append("")
    for (ctx, en), tr in sorted(rows.items(), key=lambda item: (item[0][0], item[0][1].lower(), item[0][1])):
        lines.append(f"{ctx}\t{escape(en)}\t{escape(tr)}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def add_plain(rows: dict[tuple[str, str], str], known: set[str], translations: dict[str, str]) -> int:
    added = 0
    for en, tr in translations.items():
        if en in known or ("", en) in rows:
            continue
        rows[("", en)] = tr
        known.add(en)
        added += 1
    return added


def add_keyed(rows: dict[tuple[str, str], str], translations: dict) -> int:
    added = 0
    for key, tr in translations.items():
        if isinstance(key, tuple):
            pair = key
        else:
            pair = ("@plural", key)
        if pair in rows:
            continue
        rows[pair] = tr
        added += 1
    return added


def apply_gaps(
    common: dict[tuple[str, str], str],
    app: dict[tuple[str, str], str],
) -> tuple[int, int]:
    gaps = load("et_gaps")
    shared = load("et_gaps_common")
    known = {en for _, en in common} | {en for _, en in app}
    added_common = add_plain(common, known, shared.COMMON)
    added_app = add_plain(app, known, gaps.WORDCRAFT)
    added_common += add_keyed(common, gaps.COMMON_CONTEXT)
    added_common += add_keyed(common, gaps.PLURALS_COMMON)
    added_app += add_keyed(app, gaps.WORDCRAFT_CONTEXT)
    added_app += add_keyed(app, gaps.PLURALS_WORDCRAFT)
    return added_common, added_app


def main() -> None:
    common_header, common = parse_catalog(ET / "common.tsv")
    app_header, app = parse_catalog(ET / "wordcraft.tsv")
    added_common, added_app = apply_gaps(common, app)
    write_catalog(ET / "common.tsv", common_header, common)
    write_catalog(ET / "wordcraft.tsv", app_header, app)
    print(f"added {added_common} common rows and {added_app} wordcraft rows")


if __name__ == "__main__":
    main()

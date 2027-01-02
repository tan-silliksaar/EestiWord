#!/usr/bin/env python3
"""Write the complete EestiWord Estonian catalogs into eestiword/i18n/locales/et.

Starts from the vendored craft-i18n et catalogs, fills every missing UI string,
and aligns Word command names with Microsoft Estonian terminology.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parent
ET = ROOT / "locales" / "et"
MISSING_PATH = ROOT / "et_missing.py"

# Exact English keys whose Estonian wording should match Microsoft Word.
TERM_UPDATES = {
    ("", "Help"): "Spikker",
    ("", "Italic"): "Kursiiv",
    ("", "Options"): "Suvandid",
    ("", "Styles"): "Laadid",
    ("", "Underline"): "Allakriipsutus",
    ("", "Close"): "Sule",
    ("", "Underline Color"): "Allakriipsutuse värv",
    ("", "Underline color"): "Allakriipsutuse värv",
}

# Keep attribution and upstream identity; brand the running product as EestiWord.
KEEP_WORDCRAFT = (
    "WordCraft contributors",
    "WordCrafti kaasautorid",
    "Based on WordCraft",
    "Upstream WordCraft",
    "Algne WordCraft",
    "modified version of WordCraft",
    "WordCrafti muudetud versioon",
)


def load_missing() -> dict[str, str]:
    spec = importlib.util.spec_from_file_location("et_missing", MISSING_PATH)
    if spec is None or spec.loader is None:
        raise SystemExit(f"cannot load {MISSING_PATH}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return dict(mod.MISSING)


def unescape(s: str) -> str:
    out: list[str] = []
    i = 0
    while i < len(s):
        if s[i] == "\\" and i + 1 < len(s):
            nxt = s[i + 1]
            mapping = {"n": "\n", "t": "\t", "\\": "\\"}
            if nxt in mapping:
                out.append(mapping[nxt])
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


def brand_translation(text: str) -> str:
    if any(keep in text for keep in KEEP_WORDCRAFT):
        return text.replace("ArtCrafti kogukonnaga Discordis", "EestiWord GitHubis")
    return text.replace("WordCraft", "EestiWord")


def write_catalog(path: Path, header: list[str], rows: dict[tuple[str, str], str]) -> None:
    lines = list(header)
    if lines and lines[-1] != "":
        lines.append("")
    for (ctx, en), tr in sorted(rows.items(), key=lambda item: (item[0][0], item[0][1].lower(), item[0][1])):
        lines.append(f"{ctx}\t{escape(en)}\t{escape(tr)}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def apply_terms(rows: dict[tuple[str, str], str]) -> None:
    for key, value in TERM_UPDATES.items():
        if key in rows:
            rows[key] = value
    for key, value in list(rows.items()):
        rows[key] = brand_translation(value)


def main() -> None:
    missing = load_missing()
    common_header, common = parse_catalog(ET / "common.tsv")
    app_header, app = parse_catalog(ET / "wordcraft.tsv")
    apply_terms(common)
    apply_terms(app)

    known = {en for _, en in common} | {en for _, en in app}
    added = 0
    for en, tr in missing.items():
        if en in known:
            # Prefer the new wording for keys we just translated, including rebranded ones.
            if ("", en) in app:
                app[("", en)] = tr
            elif ("", en) in common:
                common[("", en)] = tr
            else:
                app[("", en)] = tr
            continue
        app[("", en)] = tr
        added += 1

    import sys

    sys.path.insert(0, str(ROOT))
    from apply_gaps import apply_gaps

    added_common, added_app = apply_gaps(common, app)
    added += added_app

    # Header notes: EestiWord overlay, Microsoft Word terms where they exist.
    def rewrite_header(header: list[str], title: str) -> list[str]:
        out = [title, *header[1:]]
        note = "# EestiWord overlay: missing strings filled; Word command names follow Microsoft Estonian terminology where a public term exists."
        if note not in out:
            # Keep the original header, then add the overlay note after the clean-room block.
            insert_at = 0
            for i, line in enumerate(out):
                if line.startswith("# Clean room") or "consulted or copied" in line:
                    insert_at = i + 1
            if insert_at == 0:
                insert_at = min(len(out), 12)
            out.insert(insert_at, note)
        return out

    write_catalog(ET / "common.tsv", rewrite_header(common_header, "# Eesti (et) interface catalog for every Crafting App."), common)
    write_catalog(ET / "wordcraft.tsv", rewrite_header(app_header, "# Eesti (et) interface catalog for WordCraft / EestiWord."), app)
    print(
        f"updated Estonian catalogs: {added} new wordcraft rows, {added_common} new common rows, {len(missing)} overlay translations"
    )


if __name__ == "__main__":
    main()

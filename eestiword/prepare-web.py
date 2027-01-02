#!/usr/bin/env python3
"""Rename Trunk's WordCraft web outputs to EestiWord names and assemble the Bunny upload.

Trunk still builds the `wordcraft-web` binary, so a WordCraft merge stays small. This script
rewrites the built site so the published files are `eestiword-*.ico`, `eestiword-*.js` and
`eestiword-*_bg.wasm`. The marketing site is copied beside the app, with `index.html` stored as
`home.html` for Bunny's subdomain rules.
"""

from __future__ import annotations

import argparse
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist" / "web"
WWW = ROOT / "eestiword" / "www"
PUBLISH = ROOT / "dist" / "eestiword-publish"

JS_RE = re.compile(r"^wordcraft-web-([0-9a-f]+)\.js$")
WASM_RE = re.compile(r"^wordcraft-web-([0-9a-f]+)_bg\.wasm$")
ICO_RE = re.compile(r"^(?:wordcraft|eestiword)-([0-9a-f]+)\.ico$")


def rename_built_site(site: Path) -> None:
    if not (site / "index.html").is_file():
        raise SystemExit(f"missing {site / 'index.html'}; build the web app first")
    replacements: dict[str, str] = {}
    for path in list(site.iterdir()):
        if not path.is_file():
            continue
        new_name = None
        if match := JS_RE.match(path.name):
            new_name = f"eestiword-{match.group(1)}.js"
        elif match := WASM_RE.match(path.name):
            new_name = f"eestiword-{match.group(1)}_bg.wasm"
        elif match := ICO_RE.match(path.name):
            new_name = f"eestiword-{match.group(1)}.ico"
        if new_name and new_name != path.name:
            dest = site / new_name
            path.replace(dest)
            replacements[path.name] = new_name
    index = site / "index.html"
    text = index.read_text(encoding="utf-8")
    for old, new in replacements.items():
        text = text.replace(old, new)
    leftover = [token for token in ("wordcraft-web-", "wordcraft-") if token in text]
    if leftover:
        raise SystemExit(f"{index} still names WordCraft web files: {', '.join(leftover)}")
    if "<title>Eesti Word</title>" not in text:
        raise SystemExit(f"{index} is missing the Eesti Word title")
    index.write_text(text, encoding="utf-8")
    names = [p.name for p in site.iterdir() if p.is_file()]
    if not any(n.startswith("eestiword-") and n.endswith(".js") for n in names):
        raise SystemExit("renamed site is missing eestiword-*.js")
    if not any(n.startswith("eestiword-") and n.endswith("_bg.wasm") for n in names):
        raise SystemExit("renamed site is missing eestiword-*_bg.wasm")
    if not any(n.startswith("eestiword-") and n.endswith(".ico") for n in names):
        raise SystemExit("renamed site is missing eestiword-*.ico")


def assemble_publish(site: Path, dest: Path) -> None:
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(site, dest)
    home = WWW / "index.html"
    if not home.is_file():
        raise SystemExit(f"missing marketing site {home}")
    for path in WWW.iterdir():
        target_name = "home.html" if path.name == "index.html" else path.name
        target = dest / target_name
        if path.is_dir():
            if target.exists():
                shutil.rmtree(target)
            shutil.copytree(path, target)
        else:
            shutil.copy2(path, target)
    if not (dest / "home.html").is_file():
        raise SystemExit("publish folder is missing home.html")
    if not (dest / "index.html").is_file():
        raise SystemExit("publish folder is missing the app index.html")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--site", type=Path, default=DIST)
    parser.add_argument("--publish", type=Path, default=PUBLISH)
    parser.add_argument("--assemble", action="store_true", help="also copy the marketing site as home.html")
    args = parser.parse_args()
    rename_built_site(args.site)
    if args.assemble:
        assemble_publish(args.site, args.publish)
        print(f"prepared {args.publish}")
    else:
        print(f"renamed {args.site}")


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        sys.exit(0)

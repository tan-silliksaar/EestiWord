#!/bin/sh
# Rebuild the repository README.md from the EestiWord README and the WordCraft README.
# First section: EestiWord. Second section: WordCraft.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
EESTIWORD_README="$ROOT/eestiword/README.md"
WORDCRAFT_README="$ROOT/eestiword/README.wordcraft.md"
OUT="$ROOT/README.md"

if [ ! -f "$EESTIWORD_README" ]; then
  echo "missing $EESTIWORD_README" >&2
  exit 1
fi

# Prefer the current upstream README when the upstream remote is available.
if git -C "$ROOT" rev-parse --verify --quiet upstream/main >/dev/null; then
  git -C "$ROOT" show upstream/main:README.md > "$WORDCRAFT_README"
elif [ ! -f "$WORDCRAFT_README" ]; then
  echo "missing $WORDCRAFT_README and upstream/main" >&2
  exit 1
fi

# Keep the upstream snapshot intact, but omit ArtCraft mark images from the
# generated WordCraft section: those files are removed from this modified fork.
WORDCRAFT_SECTION=$(mktemp)
trap 'rm -f "$WORDCRAFT_SECTION"' EXIT
python3 - "$WORDCRAFT_README" "$WORDCRAFT_SECTION" <<'PY'
import pathlib, re, sys
src, dst = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
text = src.read_text(encoding="utf-8")
text = re.sub(
    r'<p align="center">\s*<a href="https://getartcraft.com/">\s*<picture>.*?</picture>\s*</a>\s*</p>\s*',
    "",
    text,
    count=1,
    flags=re.S,
)
dst.write_text(text, encoding="utf-8")
PY

{
  printf '%s\n\n' '# EestiWord'
  cat "$EESTIWORD_README"
  printf '\n\n---\n\n'
  printf '%s\n\n' '# WordCraft'
  cat "$WORDCRAFT_SECTION"
} > "$OUT"

echo "wrote $OUT"

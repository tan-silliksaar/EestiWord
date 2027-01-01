#!/bin/sh
# Fetch WordCraft, merge it into the current branch, reapply EestiWord branding,
# and regenerate README.md with EestiWord first and WordCraft second.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT"

if ! git remote get-url upstream >/dev/null 2>&1; then
  git remote add upstream https://github.com/storytold/wordcraft.git
fi

git fetch upstream
git merge --no-edit upstream/main || {
  echo "Merge stopped. Resolve conflicts, then run: eestiword/apply-branding.py" >&2
  echo "If README.md conflicted, take either side; apply-branding.py regenerates it." >&2
  exit 1
}

python3 "$ROOT/eestiword/apply-branding.py"
echo "Upstream WordCraft is merged and EestiWord branding is reapplied."

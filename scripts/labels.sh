#!/bin/sh
# Create or update the labels in .github/labels.yml on a GitHub repository.
# Usage: scripts/labels.sh [owner/repo]   (default: tympan-dev/tympan). Needs an authenticated `gh`.
# Idempotent: existing labels are updated, none are deleted except GitHub's unused defaults when
# --prune-defaults is given.
set -eu
repo="${1:-tympan-dev/tympan}"
cd "$(dirname "$0")/.."
python3 - "$repo" <<'PY'
import re, subprocess, sys
repo = sys.argv[1]
for line in open(".github/labels.yml"):
    m = re.match(r'- \{name: "?([^",]+)"?, color: ([0-9a-f]{6}), description: "(.*)"\}$', line.strip())
    if not m:
        continue
    name, color, desc = m.groups()
    subprocess.run(["gh", "label", "create", name, "--repo", repo, "--color", color,
                    "--description", desc, "--force"], check=True, stdout=subprocess.DEVNULL)
    print("label", name)
PY
if [ "${2:-}" = "--prune-defaults" ]; then
    for l in "duplicate" "invalid" "question" "wontfix"; do
        gh label delete "$l" --repo "$repo" --yes 2>/dev/null || true
    done
fi

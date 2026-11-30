#!/usr/bin/env bash
# Prints the body of the CHANGELOG.md section for a version (the lines under "## <version>" up to
# the next "## " heading). Fails if the section is missing or empty.
# Usage: scripts/changelog-section.sh <version> [changelog-file]
set -euo pipefail

version=${1:?usage: changelog-section.sh <version> [changelog-file]}
file=${2:-"$(dirname "$0")/../CHANGELOG.md"}

body=$(awk -v v="$version" '
  /^## / {
    if (inside) exit
    split($0, parts, " ")
    inside = (parts[2] == v)
    next
  }
  inside { print }
' "$file")

if [ -z "$(printf '%s' "$body" | tr -d '[:space:]')" ]; then
  echo "CHANGELOG.md has no entry for $version" >&2
  exit 1
fi
printf '%s\n' "$body"

#!/usr/bin/env bash
# Prints the version shared by every workspace crate. Fails if the crates disagree.
# Usage: scripts/workspace-version.sh
set -euo pipefail

cd "$(dirname "$0")/.."
versions=$(cargo metadata --no-deps --locked --format-version 1 \
  | jq -r '. as $m | .packages[] | select(.id as $id | $m.workspace_members | index($id)) | .version' \
  | sort -u)
if [ "$(printf '%s\n' "$versions" | wc -l)" -ne 1 ]; then
  echo "workspace crates have different versions:" >&2
  printf '%s\n' "$versions" >&2
  exit 1
fi
printf '%s\n' "$versions"

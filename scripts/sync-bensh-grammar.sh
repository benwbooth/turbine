#!/usr/bin/env bash
# Copy bensh's tree-sitter grammar from bensh into vendor/.
set -euo pipefail
src="${1:-$HOME/src/bensh/tree-sitter-bensh}"
here="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$here/vendor/tree-sitter-bensh"
rsync -a --delete --exclude target --exclude node_modules "$src/" "$here/vendor/tree-sitter-bensh/"
echo "Synced $src -> vendor/tree-sitter-bensh"

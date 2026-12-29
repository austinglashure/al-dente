#!/usr/bin/env bash
# Records what Leña's adapters print for this fixture, so tests need no adapter.
# Usage: fixtures/poly-mini/record.sh <directory with the lena-adapter-* programs>
set -euo pipefail
bin=$(realpath "$1")
root=$(realpath "$(dirname "$0")")
cd "$(mktemp -d)"
record() { # language, adapter, extensions...
  local lang=$1 adapter=$2 args=()
  shift 2
  [ "$adapter" = treesitter ] && args=(--lang "$lang")
  python3 -I - "$root" "$@" >m.json <<'PY'
import json, os, sys
root, exts = sys.argv[1], tuple("." + e for e in sys.argv[2:])
files = sorted(
    os.path.relpath(os.path.join(d, f), root).replace(os.sep, "/")
    for d, _, fs in os.walk(root) for f in fs
    if f.endswith(exts) and f != "record.sh")
print(json.dumps({"version": 1, "adapter": "x", "target_dir": root, "files": [
    {"path": os.path.join(root, f), "rel_path": f, "bytes": 0, "content_hash": "0" * 32}
    for f in files]}))
PY
  "$bin/lena-adapter-$adapter" --manifest m.json "${args[@]}" "$root" 2>/dev/null |
    sed "s|$root|/repo|g" >"$root/recorded/$lang.edn"
}
record bash treesitter sh
record clojure clojure clj
record go go go
record java treesitter java
record javascript treesitter js
record php treesitter php
record python treesitter py
record ruby treesitter rb
record rust rust rs
record typescript treesitter ts

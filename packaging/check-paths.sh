#!/bin/sh
# Stops when a program holds a folder of the computer that built it.
set -eu
for f in "$@"; do
  found=$(LC_ALL=C grep -aoE '[A-Za-z]:[\\/]+(Users|a)[\\/][ -~]{0,60}|/(Users|home)/[A-Za-z0-9._-]+/[ -~]{0,60}|[\\/]\.(cargo|rustup)[\\/][ -~]{0,60}' "$f" | sort | uniq -c | sort -rn | head -20 || true)
  [ -z "$found" ] || { echo "$f holds folders of the computer that built it:"; echo "$found"; exit 1; }
  echo "$f: no folders of this computer"
done

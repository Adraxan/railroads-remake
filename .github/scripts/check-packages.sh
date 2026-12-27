#!/bin/sh
# Every file in a package must be on this list, so that game data can never slip into a release, and the program must
# not hold a folder of the computer that built it.
set -eu
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/packaging/edition.sh"
allowed="^(README\.txt|LICENSE|THIRD-PARTY-NOTICES\.txt|$name\.exe|$name\.app/(Contents/(Info\.plist|MacOS/($name)?|Resources/(LICENSE|THIRD-PARTY-NOTICES\.txt|AppIcon\.icns)?|_CodeSignature/(CodeResources)?)?)?)\$"
for zip in "$@"; do
  names=$(unzip -Z1 "$zip")
  [ -n "$names" ] || { echo "$zip is empty"; exit 1; }
  extra=$(echo "$names" | sed 's#^\./##' | grep -v '^$' | grep -vE "$allowed" || true)
  [ -z "$extra" ] || { echo "$zip holds unexpected files:"; echo "$extra"; exit 1; }
  size=$(stat -c %s "$zip")
  [ "$size" -lt 50000000 ] || { echo "$zip is too large for the program alone: $size bytes"; exit 1; }
  all=$(mktemp); unzip -p "$zip" > "$all"
  sh "$here/packaging/check-paths.sh" "$all" || exit 1
  rm -f "$all"
  echo "$zip: fine, $size bytes"
done

#!/usr/bin/env bash
# G7: fail when a Linux file needs a newer glibc than the oldest system we support.
# Usage: scripts/glibc-floor.sh [--floor X.Y] <ELF file | .deb | .AppImage | dir>...
# A package or directory is checked file by file (every ELF inside). Exit 0 = all within
# the floor, 1 = something needs more (named, with the version), 2 = nothing to check or bad
# use, so a wrong path can never pass. Reads version needs only (readelf -V): runs nothing
# but an AppImage's own unpacker. Unpacked copies go to a temp dir.
set -euo pipefail
FLOOR=2.35 # Ubuntu 22.04. release.yml's linux runner must have exactly this glibc or older.
[ "${1:-}" = --print ] && { echo "$FLOOR"; exit 0; }
[ "${1:-}" = --floor ] && { FLOOR=${2:?--floor needs X.Y}; shift 2; }
[[ $FLOOR =~ ^[0-9]+\.[0-9]+$ ]] || { echo "glibc-floor: bad floor '$FLOOR'"; exit 2; }
[ $# -gt 0 ] || { echo "usage: scripts/glibc-floor.sh [--floor X.Y] <file|deb|AppImage|dir>..."; exit 2; }
command -v readelf >/dev/null || { echo "glibc-floor: readelf is missing (apt: binutils)"; exit 2; }
tmp=$(mktemp -d "${TMPDIR:-/tmp}/glibc-floor.XXXXXX")
cleanup() {
  find "$tmp" -type d -exec chmod u+rwx -- {} +
  find "$tmp" ! -type d -exec rm -f -- {} +
  find "$tmp" -depth -type d -exec rmdir -- {} +
}
trap cleanup EXIT

seen=0; bad=0
elf() { [ "$(head -c 4 -- "$1" | od -An -tx1 | tr -d ' \n')" = 7f454c46 ]; }
check() { # check <ELF file> <shown name>
  local need
  need=$(LC_ALL=C readelf -V -- "$1")
  need=$(grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' <<<"$need" | sed 's/^GLIBC_//' | sort -uV | tail -1 || true)
  seen=$((seen + 1))
  [ -n "$need" ] || return 0 # static, or no versioned glibc symbol
  if [ "$(printf '%s\n%s\n' "$need" "$FLOOR" | sort -V | tail -1)" != "$FLOOR" ]; then
    echo "FAIL glibc: $2 needs $need, the floor is $FLOOR"; bad=1
  fi
}
walk() { # walk <dir> <shown prefix>
  local f
  while IFS= read -r -d '' f; do
    if elf "$f"; then check "$f" "$2${f#"$1"}"; fi
  done < <(find "$1" -type f -print0)
}
n=0
for a in "$@"; do
  n=$((n + 1)); before=$seen; d=$tmp/$n; mkdir "$d"
  if [ -d "$a" ]; then walk "$a" "$a"
  elif [ ! -f "$a" ]; then echo "glibc-floor: no such file: $a"; exit 2
  else case "$a" in
    *.deb) dpkg-deb -x "$a" "$d"; walk "$d" "$(basename "$a"):";;
    *.AppImage) abs=$(realpath -- "$a")
      (cd "$d" && "$abs" --appimage-extract >/dev/null); walk "$d" "$(basename "$a"):";;
    *) if elf "$a"; then check "$a" "$a"; fi;;
  esac; fi
  [ "$seen" -gt "$before" ] || { echo "glibc-floor: no ELF file in $a"; exit 2; }
done
[ "$bad" = 0 ] || exit 1
echo "ok   glibc: $seen ELF file(s) run on glibc $FLOOR or newer"

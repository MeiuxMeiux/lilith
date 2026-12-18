#!/usr/bin/env bash
# fontcap.sh [root]: the vendored font kit (ui/kit/fonts) stays within its cap and licences.
# files/* total <= 1572864 B; every file is woff2 by magic bytes (wOF2), not by extension;
# every url() in fonts.css and every file in fonts.toml exists under files/; every entry's
# licence_file exists and holds the OFL text; no stray file in files/ that neither names.
# Absent ui/kit/fonts/fonts.toml = no kit = ok. Reads files only, no network.
set -euo pipefail
root=${1:-"$(cd "$(dirname "$0")/.." && pwd)"}
kit="$root/ui/kit/fonts"
cap=1572864
[ -f "$kit/fonts.toml" ] || { echo "fontcap: no kit"; exit 0; }
fail=0
# files named by the manifest and by fonts.css, as paths relative to the kit
named=$(sed -nE 's/^file[[:space:]]*=[[:space:]]*"(.*)"/\1/p' "$kit/fonts.toml")
while IFS= read -r f; do
  [ -f "$kit/$f" ] || { echo "fontcap: fonts.toml names missing $f"; fail=1; }
done < <(sed -nE 's/^file[[:space:]]*=[[:space:]]*"(.*)"/\1/p' "$kit/fonts.toml")
if [ -f "$kit/fonts.css" ]; then
  while IFS= read -r u; do
    u=${u#./}
    case "$u" in files/*) ;; *) echo "fontcap: fonts.css url outside files/: $u"; fail=1; continue ;; esac
    case "$u" in *..*) echo "fontcap: fonts.css url climbs: $u"; fail=1; continue ;; esac
    named+=$'\n'"$u"
    [ -f "$kit/$u" ] || { echo "fontcap: fonts.css url to missing $u"; fail=1; }
  done < <(grep -oE 'url\([[:space:]]*["'\'']?[^"'\'')]+' "$kit/fonts.css" | sed -E 's/^url\([[:space:]]*["'\'']?//')
fi
# licences: one per family, present and OFL
while IFS='|' read -r fam lic; do
  if [ -z "$lic" ]; then echo "fontcap: $fam has no licence_file"; fail=1
  elif [ ! -f "$kit/$lic" ]; then echo "fontcap: $fam licence missing: $lic"; fail=1
  elif ! grep -q 'SIL Open Font License' "$kit/$lic"; then echo "fontcap: $fam licence is not OFL text: $lic"; fail=1
  fi
done < <(awk -F'"' '
  /^\[\[font\]\]/ { if (fam != "") print fam "|" lic; fam = ""; lic = "" }
  /^family[[:space:]]*=/ { fam = $2 }
  /^licence_file[[:space:]]*=/ { lic = $2 }
  END { if (fam != "") print fam "|" lic }' "$kit/fonts.toml" | sort -u)
# files: magic bytes, size cap, strays
total=0
if [ -d "$kit/files" ]; then
  while IFS= read -r p; do
    rel=${p#"$kit/"}
    [ "$(head -c 4 "$p")" = wOF2 ] || { echo "fontcap: not woff2 (magic): $rel"; fail=1; }
    total=$((total + $(wc -c <"$p")))
    grep -qxF -- "$rel" <<<"$named" || { echo "fontcap: stray file not in fonts.toml/fonts.css: $rel"; fail=1; }
  done < <(find "$kit/files" -type f | sort)
fi
[ "$total" -le "$cap" ] || { echo "fontcap: kit is $total bytes > cap $cap"; fail=1; }
[ "$fail" = 0 ] && echo "fontcap: ok ($total / $cap)"
exit "$fail"

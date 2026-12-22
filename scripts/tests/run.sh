#!/usr/bin/env bash
# Guard self-tests (card Q0-02). Each case under fixtures/ is overlaid on fixtures/clean
# in a fresh temp tree; the ".fx" suffix is stripped on copy so the live repo scan never
# sees the forbidden patterns. clean must pass; every other case must make check.sh exit 1.
# Generated cases cover line budgets. Temp trees are removed file by file on exit.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
fx="$here/fixtures"
check="$here/../check.sh"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-guards.XXXXXX")
cleanup() {
  find "$tmp" -type f -exec rm -f -- {} +
  find "$tmp" -depth -type d -exec rmdir -- {} +
}
trap cleanup EXIT

overlay() { # overlay <case dir> <dest>
  (cd "$1" && find . -type f -name '*.fx') | while IFS= read -r f; do
    mkdir -p "$2/$(dirname "$f")"
    cp "$1/$f" "$2/${f%.fx}"
  done
  find "$2/scripts" -name '*.sh' -exec chmod +x {} + 2>/dev/null || true
}
tree() { # tree <name> [case dir]: fresh clean tree, optionally overlaid
  local d="$tmp/$1"; mkdir -p "$d"; overlay "$fx/clean" "$d"
  [ -z "${2:-}" ] || overlay "$2" "$d"
  echo "$d"
}

pass=0; failed=0
expect() { # expect <want exit> <name> <tree>
  local got=0 out; out=$("$check" "$3" 2>&1) || got=$?
  [ "$got" -ne 0 ] && got=1
  if [ "$got" = "$1" ]; then pass=$((pass + 1)); echo "ok   $2"
  else failed=$((failed + 1)); echo "FAIL $2 (want exit $1, got $got)"; echo "$out" | sed 's/^/     /'; fi
}

expect 0 clean "$(tree clean)"
for c in "$fx"/*/; do
  name=$(basename "$c"); [ "$name" = clean ] && continue
  expect 1 "$name" "$(tree "$name" "$c")"
done

d=$(tree long-rs); seq 151 | sed 's|^|// line |' > "$d/crates/demo/src/long.rs"
expect 1 long-rs "$d"
d=$(tree long-sh); { echo '#!/usr/bin/env bash'; seq 150 | sed 's|^|# |'; } > "$d/scripts/long.sh"
expect 1 long-sh "$d"
d=$(tree at-cap); seq 150 | sed 's|^|// line |' > "$d/crates/demo/src/cap.rs"
expect 0 at-cap "$d"
d=$(tree no-cards); sed -i '/^### /d' "$d/docs/CARDS.md"
expect 1 no-cards "$d"
# G7: the release's linux runner is pinned to the glibc floor
runner() { # runner <name> <os>: clean tree plus a release workflow
  local d; d=$(tree "$1"); mkdir -p "$d/.github/workflows"
  printf 'on:\n  workflow_dispatch:\njobs:\n          - { os: %s, target: linux }\n' "$2" > "$d/.github/workflows/release.yml"
  echo "$d"
}
expect 0 runner-pinned "$(runner runner-pinned ubuntu-22.04)"
expect 1 runner-latest "$(runner runner-latest ubuntu-latest)"
expect 1 runner-above-floor "$(runner runner-above-floor ubuntu-24.04)"

# font kit cap (FONT-CAP): a tiny valid kit passes, each break fails
kit() { # kit <name>: clean tree plus a one-face kit (wOF2 magic, OFL licence, css url)
  local d; d=$(tree "$1"); local k="$d/ui/kit/fonts"; mkdir -p "$k/files" "$k/licenses"
  printf 'wOF2tiny' > "$k/files/demo.woff2"
  echo 'SIL Open Font License, Version 1.1' > "$k/licenses/demo-OFL.txt"
  printf '[[font]]\nfamily = "Demo"\nfile = "files/demo.woff2"\nlicence = "OFL-1.1"\nlicence_file = "licenses/demo-OFL.txt"\n' > "$k/fonts.toml"
  echo "$d"
}
expect 0 font-kit-ok "$(kit font-kit-ok)"
d=$(kit font-over-cap); { printf 'wOF2'; head -c 1572864 /dev/zero; } > "$d/ui/kit/fonts/files/demo.woff2"
expect 1 font-over-cap "$d"
d=$(kit font-ttf-as-woff2); printf '\0\1\0\0ttf' > "$d/ui/kit/fonts/files/demo.woff2"
expect 1 font-ttf-as-woff2 "$d"
d=$(kit font-css-missing); sed -i 's|files/demo.woff2|files/gone.woff2|' "$d/ui/kit/fonts/fonts.css"
expect 1 font-css-missing "$d"
d=$(kit font-no-licence); sed -i '/^licence_file/d' "$d/ui/kit/fonts/fonts.toml"
expect 1 font-no-licence "$d"
d=$(kit font-stray); printf 'wOF2' > "$d/ui/kit/fonts/files/extra.woff2"
expect 1 font-stray "$d"
d=$(kit font-toml-missing); sed -i 's|^file = .*|file = "files/gone.woff2"|' "$d/ui/kit/fonts/fonts.toml"
expect 1 font-toml-missing "$d"
d=$(kit font-licence-gone); rm -f -- "$d/ui/kit/fonts/licenses/demo-OFL.txt"
expect 1 font-licence-gone "$d"
d=$(kit font-non-ofl); sed -i 's|^licence = .*|licence = "MIT"|' "$d/ui/kit/fonts/fonts.toml"
expect 1 font-non-ofl "$d"

# host preflight (W8-04): the C: floor and the trim box, on overridden readings
pf="$here/../preflight.sh"
pre() { # pre <want exit> <name> <want text> <args...>
  local want=$1 name=$2 text=$3 got=0 out; shift 3
  out=$(LILITH_HOST_FREE_GB="${GB:-}" "$pf" "$@" 2>&1) || got=$?
  if [ "$got" = "$want" ] && grep -q -- "$text" <<<"$out"; then pass=$((pass + 1)); echo "ok   $name"
  else failed=$((failed + 1)); echo "FAIL $name (exit $got)"; echo "$out" | sed 's/^/     /'; fi
}
GB=100 pre 0 preflight-ok "ok (100 GB"
GB=50 pre 0 preflight-warn "warn: 50 GB"
GB=40 pre 1 preflight-refuse "sudo fstrim -v /"
GB=100 pre 0 preflight-freed "OWNER RUNS THIS" --freed 30
GB=100 pre 2 preflight-freed-bad "whole GB" --freed x

echo "guards: $pass passed, $failed failed"
[ "$failed" = 0 ]

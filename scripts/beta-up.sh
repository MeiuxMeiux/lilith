#!/usr/bin/env bash
# BETA-RUN-01: boot a local beta from a NEW scratch dir target/beta/<UTC stamp>/.
#   scripts/beta-up.sh            build, seed (nocturne-site imported), serve on 127.0.0.1:8787
#   scripts/beta-up.sh releases   same, lilithd built with feature `releases` (opt-in; default off):
#                                 enable the plugin in admin, drop artifacts in <dir>/data/releases/inbox
#   scripts/beta-up.sh guard      scripted check: the seed refuses a .lilith-production tree
#                                 and any dir not under target/beta/
# NO WIPES: every dir is created new (refuses if it exists); nothing here deletes a dir.
# Called bare from `just beta-up`; the build takes its own nb slot (never nest nb).
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)
listen=127.0.0.1:8787
seed=target/debug/examples/beta_seed
die() { echo "beta-up: $*" >&2; exit 1; }

build() { # "$@": extra cargo flags (only `releases` passes any)
  nb nice -n 10 cargo build -p lilithd --bin lilithd --example beta_seed -j4 "$@"
}

guard() { # every case must exit 5 and create nothing
  local t
  t="$root/target/beta-guard/$(date -u +%Y%m%dT%H%M%SZ)-$$"
  mkdir -p "$t/prod/target/beta" "$t/elsewhere"
  : >"$t/prod/.lilith-production"
  local cases=("$t/prod/target/beta/x" "$t/elsewhere/x" "$t/prod/target/beta/../x")
  for c in "${cases[@]}"; do
    local code=0
    "$seed" "$c" fixtures/nocturne-site 2>/dev/null || code=$?
    [ "$code" = 5 ] || die "guard: $c: want exit 5, got $code"
    [ ! -e "$c" ] || die "guard: $c: was created"
  done
  echo "beta-up guard: ok (${#cases[@]} refusals, nothing created; tree kept at $t)"
}

busy() { (exec 3<>"/dev/tcp/${listen%:*}/${listen#*:}") 2>/dev/null; }

up() {
  busy && die "port $listen is busy; stop the other server first"
  for d in "$root" "$root/target"; do
    [ ! -e "$d/.lilith-production" ] || die "$d holds .lilith-production"
  done
  mkdir -p target/beta
  local dir
  dir="target/beta/$(date -u +%Y%m%dT%H%M%SZ)"
  [ ! -e "$dir" ] || die "$dir exists (never reused); retry in a second"
  "$seed" "$dir" fixtures/nocturne-site
  busy && die "port $listen became busy"
  # stdout (the one-time setup link) stays on this terminal; logs go to the scratch dir.
  # Clean env (like the test rig): lilithd refuses secret-looking vars, and none belong here.
  env -i PATH="$PATH" HOME="$HOME" target/debug/lilithd --config "$dir/lilith.toml" --listen "$listen" \
    --ui ui/admin/shell/dist 2>>"$dir/lilithd.log" &
  local pid=$!
  echo "$pid" >"$dir/lilithd.pid"
  for _ in $(seq 1 100); do
    curl -fsS -o /dev/null "http://$listen/" 2>/dev/null && break
    kill -0 "$pid" 2>/dev/null || die "lilithd exited; see $dir/lilithd.log"
    sleep 0.1
  done
  curl -fsS -o /dev/null "http://$listen/" || die "lilithd not answering; see $dir/lilithd.log"
  echo "beta-up: serving http://$listen/ from $root/$dir (pid $pid)"
  echo "beta-up: stop with: kill $pid   (the dir is kept)"
}

case "${1:-up}" in
  up) build; up ;;
  releases) build --features releases; up
    echo "beta-up: releases on: enable the plugin in admin, inbox <dir>/data/releases/inbox" ;;
  guard) build; guard ;;
  *) die "usage: scripts/beta-up.sh [up|releases|guard]" ;;
esac

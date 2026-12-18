#!/usr/bin/env bash
# DOGFOOD-07: the W8-07 Nocturne run as a recipe (`just dogfood`). In a NEW temp dir (never the
# repo, no data dir touched): `lilith new nocturne --profile site`, fixtures in, offline build
# (CARGO_TARGET_DIR=target/dogfood), seed, `just ui`, boot on a free port, probe. Asserts the
# W8-07 pass list plus one check per fixed gap (01..06, 11). One line on pass; each failure on fail;
# SKIP line when a tool is missing. The temp dir is kept (path printed); nothing is deleted.
# Called bare from `just dogfood`; cargo takes its own nb slot (never nest nb). `--admin` adds
# DOGFOOD-14 (e2e/flows/dogfood_admin.sh): real-browser owner sign-in, About edit, audit verify.
set -euo pipefail
cd "$(dirname "$0")/.." && root=$(pwd) t0=$SECONDS admin=0
[ "${1:-}" = --admin ] && admin=1
for tool in cargo curl just nb; do
  command -v "$tool" >/dev/null || { echo "dogfood: SKIP: $tool not on PATH"; exit 0; }
done
tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-dogfood.XXXXXX") && log="$tmp/dogfood.log"
die() { echo "dogfood: FAIL: $* (log: $log)" >&2; exit 1; }
fails=() n=0
check() { # check <name> <command...>: record pass/fail, never stop the run
  local name=$1; shift; n=$((n + 1))
  "$@" >>"$log" 2>&1 || fails+=("$name")
}
cb() { CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true nb nice -n 10 cargo build -j4 "$@" >>"$log" 2>&1; }

# 1. the CLI, the product, its fixtures and lock
cb -p lilith-cli || die "build lilith-cli"
(cd "$tmp" && "$root/target/debug/lilith" new nocturne --profile site \
  --domain nocturne.example --no-git >>"$log" 2>&1) || die "lilith new"
p="$tmp/nocturne"
cp fixtures/nocturne/pages/*.toml "$p/site/pages/"
cp fixtures/nocturne/copy.toml "$p/site/"
cp Cargo.lock "$p/"
sed -i '/^summary/d' "$p/site/pages/about.toml" # gap 04: one page derives its description
(cd "$p" && CARGO_TARGET_DIR="$root/target/dogfood" cb -p nocturne-server) || die "build nocturne-server"
bin="$root/target/dogfood/debug/nocturne-server"
srv() { (cd "$p" && exec env -i PATH=/usr/bin:/bin "$bin" "$@"); }

# 2. seed (gap 05: no snapshot of a database that holds no content yet)
out=$(srv seed 2>&1) || die "seed: $out"
echo "$out" >>"$log"
check "seed adds 6 pages" grep -q "6 added" <<<"$out"
snaps=$(find "$p/data/db" -name '*.snapshot' | wc -l)
check "05 fresh seed writes no snapshot (got $snaps)" test "$snaps" = 0
dmode=$(stat -c '%a' "$p/data")
doc=$("$root/target/debug/lilith" doctor --config "$p/lilith.toml" --json 2>>"$log" || true)
echo "$doc" >>"$log"
doc_ok() { [ "$dmode" = 700 ] && tr -d ' \n' <<<"$doc" | grep -qF '"id":"perms.data_dir","status":"pass"'; }
check "11 data dir 700 (got $dmode) + doctor perms.data_dir pass" doc_ok

# 3. gap 01: `just ui` fills ui-dist before boot
ui=0
if command -v npm >/dev/null; then
  (cd "$p" && just ui >>"$log" 2>&1) && ui=1 || fails+=("01 just ui")
  n=$((n + 1))
else
  echo "dogfood: SKIP 01: npm not on PATH (no admin bundle build)"
fi

# 4. boot on a free port, bare env
port=0
for _ in $(seq 1 50); do
  c=$((20000 + RANDOM % 20000))
  (exec 3<>"/dev/tcp/127.0.0.1/$c") 2>/dev/null || { port=$c; break; }
done
[ "$port" != 0 ] || die "no free port"
base="http://127.0.0.1:$port"
(cd "$p" && exec env -i PATH=/usr/bin:/bin "$bin" --config lilith.toml --listen "127.0.0.1:$port") \
  >>"$tmp/out.log" 2>>"$tmp/err.log" &
pid=$!
trap 'kill $pid 2>/dev/null && wait $pid 2>/dev/null || true' EXIT
for _ in $(seq 1 100); do
  curl -fsS -o /dev/null "$base/" 2>/dev/null && break
  kill -0 "$pid" 2>/dev/null || die "server exited; see $tmp/err.log"
  sleep 0.1
done
code() { curl -s -o /dev/null -w '%{http_code}' "$base$1"; }
is() { [ "$(code "$1")" = "$2" ]; }
get() { curl -fsS "$base$1"; }

# 5. the W8-07 pass list
pages=(/ /about /pricing /features /changelog /contact)
for u in "${pages[@]}"; do check "GET $u = 200" is "$u" 200; done
check "GET /nope = 404" is /nope 404
links_ok() {
  local u
  for u in $(get / | grep -oE '(href|src)="/[^"]*"' | cut -d'"' -f2 | sort -u); do
    is "$u" 200 || { echo "dead link $u"; return 1; }
  done
}
check "every href/src on / resolves" links_ok
sitemap_ok() {
  local s u; s=$(get /sitemap.xml)
  for u in "${pages[@]}"; do grep -qF "<loc>https://nocturne.example$u</loc>" <<<"$s" || return 1; done
}
check "sitemap lists 6 pages on the domain" sitemap_ok
check "robots.txt disallows /admin" grep -qx 'Disallow: /admin' <(get /robots.txt)
links=$(grep -c '/admin/setup' "$tmp/out.log" || true)
check "setup link printed once (got $links)" test "$links" = 1

# 6. one check per fixed gap
admin_ok() { # 01: the shell loads a real bundle
  local s; s=$(get /admin | grep -oE 'src="/admin/assets/li-admin-shell[^"]*\.js"' | cut -d'"' -f2)
  [ -n "$s" ] && ! grep -q 'no admin UI' "$tmp/err.log" || return 1
  local c n=0 # the entry is a stub re-exporting chunks/: each must load and be real code
  for c in $(get "$s" | grep -oE '"\./chunks/[^"]+\.js"' | tr -d '"' | sort -u); do
    [ "$(get "${s%/*}/${c#./}" | wc -c)" -gt 1000 ] || return 1; n=$((n + 1))
  done
  [ "$n" -gt 0 ]
}
[ "$ui" = 1 ] && check "01 /admin loads li-admin-shell after just ui" admin_ok
home=$(get /)
for want in '"li-site-name" href="/">Nocturne<' '<p>Nocturne</p>' 'og:site_name" content="Nocturne"' \
  '"name":"Nocturne","url":"https://nocturne.example"}'; do
  check "02 site name Nocturne: $want" grep -qF "$want" <<<"$home"
done
check "02 admin <title> uses Nocturne" grep -qF '<title>Nocturne admin</title>' <(get /admin)
for u in "${pages[@]}"; do
  check "03 exactly one <h1> on $u" test "$(get "$u" | grep -o '<h1[ >]' | wc -l)" = 1
done
desc=$(get /about | grep -oE '<meta name="description" content="[^"]*"' | cut -d'"' -f4)
check "04 derived description reads as sentences: '$desc'" grep -qE '^Our story[.:] A small team' <<<"$desc"
sed -i 's/Focus after dark/Focus after midnight/' "$p/site/pages/home.toml"
rc=0 out=$(srv seed 2>&1) || rc=$?
echo "$out" >>"$log"
said() { # said <ok|fail> <text>: the last seed's outcome and output
  local st=fail; [ "$rc" = 0 ] && st=ok; [ "$st" = "$1" ] && grep -qF "$2" <<<"$out"
}
check "06 edited page: seed exits non-zero naming home (exit $rc)" said fail "home: changed"
rc=0 out=$(srv seed --update 2>&1) || rc=$?
echo "$out" >>"$log"
check "06 seed --update lands a revision (exit $rc)" said ok "1 revised, 0 conflicts"
check "06 GET / shows the edit" grep -qF '<h1>Focus after midnight</h1>' <(get /)

# 10. local sign-in: --dev on loopback = localhost link; --dev on 0.0.0.0 = refused
kill "$pid" 2>/dev/null && wait "$pid" 2>/dev/null || true; rc=0
out=$(srv --dev --listen "0.0.0.0:$port" 2>&1) || rc=$?; echo "$out" >>"$log"
check "10 --dev on 0.0.0.0 refused (exit $rc)" said fail "needs a loopback listen"
(cd "$p" && exec env -i PATH=/usr/bin:/bin "$bin" --dev --listen "127.0.0.1:$port") \
  >>"$tmp/dev.log" 2>>"$tmp/err.log" & pid=$!
for _ in $(seq 1 100); do grep -q 'serving' "$tmp/dev.log" 2>/dev/null && break; sleep 0.1; done
check "10 --dev setup link on http://localhost:$port" grep -q "^  http://localhost:$port/admin/setup#" "$tmp/dev.log"
[ "$admin" = 1 ] && . e2e/flows/dogfood_admin.sh # 14: the owner's first admin session

secs=$((SECONDS - t0))
if [ ${#fails[@]} = 0 ]; then
  echo "dogfood: PASS $n checks in ${secs}s (kept: $tmp)"
else
  for f in "${fails[@]}"; do echo "dogfood: FAIL: $f"; done
  echo "dogfood: ${#fails[@]}/$n failed in ${secs}s (log: $log)"
  exit 1
fi

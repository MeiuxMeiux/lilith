# shellcheck shell=bash disable=SC2154 # sourced by scripts/dogfood.sh: ui port tmp root p n fails check
# DOGFOOD-14: the `just dogfood --admin` stage, sourced by scripts/dogfood.sh after check 10 with
# the --dev server still up on 127.0.0.1:$port (setup link in $tmp/dev.log). Runs
# dogfood_admin.spec.js (headless Chromium, CDP virtual authenticator: the passkey lives only in
# that browser context, no real key, nothing deployed), then `lilith audit verify` on the
# product data dir (read-only). SKIP line when pnpm or Playwright's Chromium is missing.
# Each failed spec assertion becomes one `14 ...` failure; results stay in $tmp/admin.
pw_home=${PLAYWRIGHT_BROWSERS_PATH:-$HOME/.cache/ms-playwright}
if ! command -v pnpm >/dev/null; then
  echo "dogfood: SKIP 14: pnpm not on PATH (no admin browser run)"
elif ! compgen -G "$pw_home/chromium*" >/dev/null; then
  echo "dogfood: SKIP 14: no Playwright Chromium under $pw_home"
elif [ "$ui" != 1 ]; then
  n=$((n + 1)) && fails+=("14 admin flow needs the admin bundle (01 just ui failed or skipped)")
else
  setup=$(grep -oE "http://localhost:$port/admin/setup#[A-Za-z0-9_-]+" "$tmp/dev.log" | head -1 || true)
  alog="$tmp/admin.log" && rc=0 && n=$((n + 1))
  (cd e2e && pnpm install --frozen-lockfile --ignore-scripts --silent &&
    DOGFOOD_BASE="http://localhost:$port" DOGFOOD_SETUP="$setup" DOGFOOD_OUT="$tmp/admin" \
      prlimit --core=1 nice pnpm exec playwright test -c flows/dogfood_admin.config.js) >"$alog" 2>&1 || rc=$?
  if [ "$rc" != 0 ]; then # one failure per distinct assertion (soft GAP checks included)
    errs=$(grep -E '^ +Error: ' "$alog" | sed -E 's/^ +Error: //' | sort -u)
    [ -n "$errs" ] || errs="playwright exit $rc"
    while IFS= read -r e; do fails+=("14 admin: $e (log: $alog)"); done <<<"$errs"
  fi
  check "14 audit chain verifies" "$root/target/debug/lilith" audit verify --data "$p/data"
fi

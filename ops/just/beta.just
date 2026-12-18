# local beta: host preflight, beta-up, factory proofs (imported by the root justfile; uses its cargo/jobs vars)
# W8-04 host preflight: warn < 60 GB free on Windows C:, refuse < 45; `just preflight --freed 30` prints the trim box
preflight *args='':
    scripts/preflight.sh {{args}}

# BETA-RUN-01: local beta in a NEW target/beta/<stamp>/ on 127.0.0.1:8787 (`guard` = refusal check)
beta-up *args='up':
    scripts/beta-up.sh {{args}}

# BETA-NEW-01/02 factory proofs: site profile -> its `just ci` -> boot -> GET /; desktop profile -> cargo check (temp dirs, offline)
beta-factory:
    {{cargo}} test -p lilith-cli --test it {{jobs}} -- --ignored --nocapture new_e2e_site:: new_desktop_build::

# REL-17 soak: release lilithd on a NEW target/e2e/run-*/ instance, N s of local GETs (5 paths, expected statuses); one JSON line: p50/p95/p99, req/s, RSS start/peak/end
soak secs='300' conc='8':
    {{cargo}} build --release -p lilithd {{jobs}}
    cd e2e && pnpm install --frozen-lockfile --ignore-scripts --silent && SOAK_SECS={{secs}} SOAK_CONC={{conc}} nice node rig/soak.js

# REL-17 probe: /health says ok, /admin/ and /robots.txt answer 200 (default the local beta; any other base is the keeper's or desk's to run)
probe base='http://127.0.0.1:8787':
    @for p in /health /admin/ /robots.txt; do c=$(curl -s -o /dev/null -m 10 -w '%{http_code} %{time_total}' "{{base}}$p") || c="000 -"; echo "probe {{base}}$p -> $c"; [ "${c%% *}" = 200 ] || exit 5; done; [ "$(curl -s -m 10 '{{base}}/health')" = ok ] || { echo "probe: /health body is not ok" >&2; exit 5; }; echo "probe: ok"

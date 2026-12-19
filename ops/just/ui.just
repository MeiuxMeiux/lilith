# ui suites: kit, islands, admin panels, bundles, Playwright e2e (imported by the root justfile; uses its cargo/jobs vars)
# quiet ui tests: kit, islands, every admin panel (same as the three ui test recipes)
ui-test-q:
    @just _q ui-test-q {{just_executable()}} ui-test
    @just _q ui-islands-test-q {{just_executable()}} ui-islands-test
    @just _q ui-admin-panels-test-q {{just_executable()}} ui-admin-panels-test

# every UI suite (kit + the admin panels); builds the kit first (its bundle test reads ui/kit/dist), the admin bundle last (budget)
ui-ci: ui-build ui-test ui-islands-test ui-admin-panels-test ui-admin-build

# ui kit: install from the lockfile (no scripts), then vitest (keyboard + ARIA per component)
ui-test:
    cd ui/kit && pnpm install --frozen-lockfile --ignore-scripts --silent && nice pnpm run test

# public-page islands (ui/site-islands): textfx upgrade (happy-dom), CSP-clean, 8 kB gzip budget
ui-islands-test:
    cd ui/site-islands && pnpm install --frozen-lockfile --ignore-scripts --silent && nice pnpm run test

# one admin panel (ui/admin/<pkg>): lockfile install (no scripts), then vitest (happy-dom); per-panel coverage lives in notes/ui.md
ui-panel $pkg:
    @case "$pkg" in ""|*/*|*..*) echo "ui-panel: refused pkg name '$pkg'" >&2; exit 2;; esac; [ -f "ui/admin/$pkg/package.json" ] || { echo "ui-panel: no ui/admin/$pkg/package.json" >&2; exit 2; }
    cd "ui/admin/$pkg" && pnpm install --frozen-lockfile --ignore-scripts --silent && nice pnpm run test

# every ui/admin/*/package.json panel in sorted order (account commerce community costs desk fonts held keys mail plugin-settings plugins roles shell site skins sms ...); stops at the first failure and names it
ui-admin-panels-test:
    @export LC_ALL=C; n=0; for d in ui/admin/*/package.json; do p="${d#ui/admin/}"; p="${p%/package.json}"; echo "== ui-panel $p"; "{{just_executable()}}" ui-panel "$p" || { echo "ui-admin-panels-test: FAILED at panel '$p'" >&2; exit 1; }; n=$((n+1)); done; echo "ui-admin-panels-test: $n panels green"

# ui kit: one ES bundle in ui/kit/dist, gzip size vs the 60 kB budget, CSP/origin scan
ui-build:
    cd ui/kit && pnpm install --frozen-lockfile --ignore-scripts --silent && nice pnpm run build

# BETA-E2E-01: real-browser passkey flow (Playwright, headless Chromium under prlimit --core=1) against lilithd on a free 127.0.0.1 port over a NEW mktemp dir in target/e2e/ (never deleted, never reused)
e2e: ui-admin-build
    @{ df -h /mnt/c 2>/dev/null || df -h .; } | tail -1
    {{cargo}} build -p lilithd {{jobs}}
    mkdir -p target/e2e
    @t0=$SECONDS; dir="$(mktemp -d "$PWD/target/e2e/run-XXXXXX")"; echo "e2e: run dir $dir"; rc=0; (cd e2e && pnpm install --frozen-lockfile --ignore-scripts --silent && E2E_DIR="$dir" prlimit --core=1 nice pnpm exec playwright test) || rc=$?; echo "e2e: $((SECONDS - t0)) s, exit $rc"; { df -h /mnt/c 2>/dev/null || df -h .; } | tail -1; exit $rc

# W6-06b: the Dantalion Listen page in Playwright (360/1440: li-player + li-viz, CSP, overflow, native controls, scrollbars); lilithd with --features dantalion; shots to LISTEN_SHOTS (default <run>/listen-shots)
e2e-listen: ui-build ui-admin-build
    @{ df -h /mnt/c 2>/dev/null || df -h .; } | tail -1
    {{cargo}} build -p lilithd --features dantalion {{jobs}}
    mkdir -p target/e2e
    @dir="$(mktemp -d "$PWD/target/e2e/run-XXXXXX")"; echo "e2e-listen: run dir $dir"; cd e2e && pnpm install --frozen-lockfile --ignore-scripts --silent && E2E_DIR="$dir" prlimit --core=1 nice pnpm exec playwright test flows/listen.spec.js

# DS-49: the feedback kit in Playwright (admin Feedback bug + shot, idea -> roadmap, pin on a curtained page); lilithd with --features tickets
e2e-feedback: ui-build ui-admin-build
    @{ df -h /mnt/c 2>/dev/null || df -h .; } | tail -1
    {{cargo}} build -p lilithd --features tickets {{jobs}}
    mkdir -p target/e2e
    @dir="$(mktemp -d "$PWD/target/e2e/run-XXXXXX")"; echo "e2e-feedback: run dir $dir"; cd e2e && pnpm install --frozen-lockfile --ignore-scripts --silent && E2E_DIR="$dir" prlimit --core=1 nice pnpm exec playwright test flows/feedback.spec.js

# DS-61: roadmap voting in Playwright (idea -> roadmap from Tickets, publish, voting switch, one vote at 390 px); lilithd with --features tickets
e2e-roadmap-votes: ui-build ui-admin-build
    @{ df -h /mnt/c 2>/dev/null || df -h .; } | tail -1
    {{cargo}} build -p lilithd --features tickets {{jobs}}
    mkdir -p target/e2e
    @dir="$(mktemp -d "$PWD/target/e2e/run-XXXXXX")"; echo "e2e-roadmap-votes: run dir $dir"; cd e2e && pnpm install --frozen-lockfile --ignore-scripts --silent && E2E_DIR="$dir" prlimit --core=1 nice pnpm exec playwright test flows/roadmap-votes.spec.js

# admin bundle: ui/admin/shell/dist (entry + kit/shell core eager, one lazy chunk per panel); initial graph gzip vs the 80 kB target, largest lazy chunk vs 16 kB (exact rows: docs/BUDGETS.md)
ui-admin-build:
    cd ui/admin/shell && pnpm install --frozen-lockfile --ignore-scripts --silent && nice pnpm run build
    @gz=$(gzip -9c ui/admin/shell/dist/size/initial.js | wc -c); lz=$(gzip -9c ui/admin/shell/dist/size/lazy-max.js | wc -c); echo "li-admin-shell initial gzip: $((gz/1024)) kB ($gz B) / 80 kB; largest lazy chunk: $lz B / 16 kB"; [ "$gz" -le 81920 ] && [ "$lz" -le 16384 ] || { echo "over budget"; exit 1; }

# DS-64 first-run checklist: steps file beside the data dir, live ticks, Open, Hide (default features)
e2e-onboarding: ui-build ui-admin-build
    @{ df -h /mnt/c 2>/dev/null || df -h .; } | tail -1
    {{cargo}} build -p lilithd {{jobs}}
    mkdir -p target/e2e
    @dir="$(mktemp -d "$PWD/target/e2e/run-XXXXXX")"; echo "e2e-onboarding: run dir $dir"; cd e2e && pnpm install --frozen-lockfile --ignore-scripts --silent && E2E_DIR="$dir" prlimit --core=1 nice pnpm exec playwright test flows/onboarding.spec.js

# REL2-B L-04: splash faces-fan captures per splash skin (Site + 390, Portal, Admin, Installer, shared Desktop; lilithd built with the portal plugins releases,runs,household) into a NEW target/shots/faces-XXXXXX (or SHOTS_OUT), PNG kept + webp beside (PIL), faces.json; copy into instance/splash/shots/ by hand
shots-faces: ui-admin-build
    {{cargo}} build -p lilithd --features releases,runs,household {{jobs}}
    mkdir -p target/shots target/e2e
    @out="${SHOTS_OUT:-$(mktemp -d "$PWD/target/shots/faces-XXXXXX")}"; echo "shots-faces: $out"; (cd e2e && SHOTS_OUT="$out" E2E_DIR="$(mktemp -d "$PWD/../target/e2e/run-XXXXXX")" prlimit --core=1 nice -n 10 ./node_modules/.bin/playwright test --config shots/faces.config.js) && python3 -I -c 'import sys,pathlib; from PIL import Image; [ (Image.open(p).convert("RGB").save(p.with_suffix(".webp"), "WEBP", quality=82, method=6)) for p in sorted(pathlib.Path(sys.argv[1]).glob("*.png")) ]' "$out" && ls "$out" | wc -l

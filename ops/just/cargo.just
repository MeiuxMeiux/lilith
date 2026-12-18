# cargo recipes: build, test, lint (+ quiet runner _q), budgets, doctor (imported by the root justfile; uses its cargo/jobs vars)
# build the workspace (debug)
build:
    {{cargo}} build --workspace {{jobs}}

# size-optimized release build of the CLI
release:
    {{cargo}} build --release -p lilith-cli {{jobs}}

# run tests (pass a package: just test -p lilith-kernel)
test *args='--workspace':
    {{cargo}} test {{args}} {{jobs}}

# quiet tests: one line on pass (test count), failures + tail on fail (just test-q -p lilith-kernel)
test-q *args='--workspace':
    @just _q test-q {{cargo}} test {{args}} {{jobs}}

# REL-16: every prop_ suite (skin blocks/url, sdk manifest, kernel packs, lease, multipart) at n
# cases each; a failure prints LILITH_PROP_SEED + iteration to replay. Slow: run by hand.
fuzz n='20000':
    @LILITH_PROP_N={{n}} just _q fuzz {{cargo}} test -p lilith-skin -p lilith-sdk -p lilith-kernel -p lilith-plugin-licensing -p lilithd --test it {{jobs}} prop_

# quiet fmt check + clippy -D warnings + lean sets (same as lint)
lint-q:
    @just _q fmt-q {{cargo}} fmt --all -- --check
    @just _q clippy-q {{cargo}} clippy --workspace --all-targets {{jobs}} -- -D warnings
    @just _q lint-lean-q {{just_executable()}} lint-lean

# quiet runner: full log to a file, core dumps off; cargo test counts summed
[private]
[positional-arguments]
_q label +cmd:
    #!/usr/bin/env bash
    label=$1; shift
    log=$(mktemp "${TMPDIR:-/tmp}/q-lilith-$label-XXXX.log"); s=$SECONDS
    prlimit --core=1 -- "$@" >"$log" 2>&1; rc=$?; n=$(wc -l <"$log")
    sum=$(awk '/^test result:/ {for (i = 1; i <= NF; i++) {if ($(i+1) ~ /^passed/) p += $i; if ($(i+1) ~ /^failed/) f += $i} b++}
      / Tests +[0-9]+ passed/ {for (i = 1; i <= NF; i++) if ($(i+1) ~ /^passed/) v += $i}
      END {if (b) printf "%d passed, %d failed in %d binaries", p, f, b; else if (v) printf "%d vitest passed", v}' "$log")
    if [ $rc -eq 0 ]; then echo "$label: ok $((SECONDS - s))s${sum:+ ($sum)} log=$log"; exit 0; fi
    echo "$label: FAILED rc=$rc $((SECONDS - s))s${sum:+ ($sum)} $n lines log=$log"
    if [ "$n" -le 120 ]; then cat "$log"
    else grep -nE -m 30 '^error|^test .* FAILED|panicked at|^failures:|FAIL|Error:' "$log"; echo "... last 60 of $n lines:"; tail -n 60 "$log"; fi
    exit $rc

# format check + clippy, warnings are errors
lint:
    {{cargo}} fmt --all -- --check
    {{cargo}} clippy --workspace --all-targets {{jobs}} -- -D warnings
    just lint-lean

# W1-41: the lean feature sets of the shared libs still build warning-free
lint-lean:
    {{cargo}} clippy -p lilith-sdk -p lilith-kernel --no-default-features --lib {{jobs}} -- -D warnings
    {{cargo}} clippy -p lilith-auth --no-default-features --lib {{jobs}} -- -D warnings
    {{cargo}} clippy -p lilith-kernel --no-default-features --features store --lib {{jobs}} -- -D warnings
    {{cargo}} clippy -p lilith-sdk --no-default-features --features store --lib {{jobs}} -- -D warnings
    {{cargo}} clippy -p lilith-sdk --no-default-features --features http --lib {{jobs}} -- -D warnings

# size budgets (docs/BUDGETS.md): kernel-only release lilithd, the headless Nocturne home weight, then the self-test + measure (ui bundles come from ui-ci)
budgets:
    {{cargo}} build --release -p lilithd --no-default-features {{jobs}}
    LILITH_BUDGET_OUT={{justfile_directory()}}/target/budgets/page-home.bin {{cargo}} test -p lilithd --test it page_weight:: {{jobs}}
    scripts/tests/budgets.sh && scripts/budgets.sh

# what is missing on this machine
doctor:
    {{cargo}} run -q -p lilith-cli {{jobs}} -- doctor

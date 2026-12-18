# L1-10 funnels in a real browser: waitlist starter -> live in the panel (390 + 1440 px) -> a
# signed-out sign-up with no script -> the lead in the panel. Builds lilithd with funnels.
e2e-funnels: ui-build ui-admin-build
    @{ df -h /mnt/c 2>/dev/null || df -h .; } | tail -1
    {{cargo}} build -p lilithd --features funnels {{jobs}}
    mkdir -p target/e2e
    @dir="$(mktemp -d "$PWD/target/e2e/run-XXXXXX")"; echo "e2e-funnels: run dir $dir"; cd e2e && pnpm install --frozen-lockfile --ignore-scripts --silent && E2E_DIR="$dir" prlimit --core=1 nice pnpm exec playwright test flows/funnels.spec.js

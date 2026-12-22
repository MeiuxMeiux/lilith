set shell := ["bash", "-euo", "pipefail", "-c"]
# lilith: `just` lists recipes (agents: prefer them to ad-hoc shell); cargo calls: low priority, 4 jobs,
# through the optional `nb` build-slot wrapper when it is on PATH (plain cargo otherwise)
cargo := `command -v nb >/dev/null 2>&1 && echo "nb nice -n 10 cargo" || echo "nice -n 10 cargo"`
jobs := "-j4"
# REL-11: recipes that need a private file (session notes, cards, the host desk) live in
# ops/just/instance.just, which the public export does not carry; `?` = fine without it
set allow-duplicate-recipes
import? 'ops/just/instance.just'
import? 'ops/just/dogfood.just'
import 'ops/just/cargo.just'
import 'ops/just/client.just'
import 'ops/just/ui.just'
import 'ops/just/beta.just'
import 'ops/just/guards.just'
import 'ops/just/funnels.just'
import 'ops/just/faces.just'
import 'ops/just/dist.just'
import 'ops/just/mobile.just'
import 'ops/just/android.just'

default:
    @just --list

# house guards: no-wipe scan, card shape, line budgets, CI trigger gate; cards check via the cached binary (no build)
check:
    scripts/check.sh
    @if [ ! -f docs/CARDS.md ]; then echo "SKIP cards check: no docs/CARDS.md"; elif [ -x target/debug/lilith ]; then target/debug/lilith cards check --dir .; else echo "SKIP cards check: no target/debug/lilith (build lilith-cli)"; fi

# everything CI runs (ci.yml runs these same steps); run before every push
ci: lint check test build scan deny audit ui-ci budgets

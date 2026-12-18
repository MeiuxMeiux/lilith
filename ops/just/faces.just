# The faces (REL-12, docs/public/MONOREPO.md): one entry per face, thin aliases over the
# recipes that already exist. No new logic; an unknown action is a usage error (exit 2).

# splash / site face: dev (local beta on :8787), build (workspace debug), check (renderer tests + islands)
[group('splash')]
splash action='check':
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{action}}" in
      dev) just beta-up ;;
      build) just build ;;
      check) just test-q -p lilith-skin && just ui-islands-test ;;
      *) echo "usage: just splash dev|build|check" >&2; exit 2 ;;
    esac

# client portal face: test (skin portal render tests), check (+ the islands it mounts)
[group('portal')]
portal action='check':
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{action}}" in
      test) just test-q -p lilith-skin portal ;;
      check) just test-q -p lilith-skin portal && just ui-islands-test ;;
      *) echo "usage: just portal test|check" >&2; exit 2 ;;
    esac

# admin portal face: build (shell bundle + budget), test (every admin panel)
[group('admin')]
admin action='test':
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{action}}" in
      build) just ui-admin-build ;;
      test) just ui-admin-panels-test ;;
      *) echo "usage: just admin build|test" >&2; exit 2 ;;
    esac

# installers / binaries face: build <target> (client bundles), smoke (AppImage), manifest (Hermes verify)
[group('installer')]
installer action='smoke' target='linux':
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{action}}" in
      build) just client-build "{{target}}" ;;
      smoke) just client-smoke ;;
      manifest) just hermes ;;
      *) echo "usage: just installer build <target>|smoke|manifest" >&2; exit 2 ;;
    esac

# docs face: check (prose lint of docs/public/*.md via the cached lilith binary; SKIP without it)
[group('docs')]
docs action='check':
    #!/usr/bin/env bash
    set -euo pipefail
    [ "{{action}}" = check ] || { echo "usage: just docs check" >&2; exit 2; }
    bin=target/debug/lilith
    [ -x "$bin" ] || { echo "SKIP docs check: no $bin (build lilith-cli)"; exit 0; }
    for f in docs/public/*.md; do "$bin" lint prose "$f" --kind doc >/dev/null || { echo "docs check: $f is heavy (lilith lint prose $f)"; exit 1; }; done
    echo "docs check: ok ($(ls docs/public/*.md | wc -l) files)"

# shared design kit face: build (ES bundle + 60 kB budget), test (keyboard + ARIA per component)
[group('kit')]
kit action='test':
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{action}}" in
      build) just ui-build ;;
      test) just ui-test ;;
      *) echo "usage: just kit build|test" >&2; exit 2 ;;
    esac

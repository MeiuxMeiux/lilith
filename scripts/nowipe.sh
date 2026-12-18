#!/usr/bin/env bash
# No-wipe invariant: nothing in this repo may drop, truncate or replace a whole
# database, log or data directory. Fails on any hit. There is no allow-comment.
# Skipped: build output only (target, node_modules, dist: all git-ignored, never source).
# Usage: scripts/nowipe.sh [root]   (root defaults to the repo; tests pass a temp tree)
set -euo pipefail
root=${1:-"$(dirname "$0")/.."}
cd "$root"
dirs=()
for d in crates plugins apps templates scripts ui fixtures e2e .github; do
  [ -d "$d" ] && dirs+=("$d")
done
[ -f justfile ] && dirs+=(justfile)
[ "${#dirs[@]}" -gt 0 ] || { echo "nowipe: ok (nothing to scan)"; exit 0; }

ext='\.(db|sqlite3?|log|wal)\b'
# SQL, raw or embedded in code strings
sql='DROP[[:space:]]+(TABLE|DATABASE|SCHEMA)|TRUNCATE[[:space:]]|ALTER[[:space:]]+TABLE.*DROP'
sql+='|DELETE[[:space:]]+FROM[[:space:]]+[A-Za-z_."`]+[[:space:]]*(;|"|'"'"'|`|\)|$)'
# Rust std::fs and file handles
rs='remove_dir_all|remove_file.*'"$ext"'|File::create.*'"$ext"'|fs::write.*'"$ext"
rs+='|fs::rename.*\.(db|sqlite3?)\b|\.truncate\([[:space:]]*true|\.set_len\([[:space:]]*0[[:space:]]*\)'
# shell: recursive rm, find -delete, shred, truncate, clobbering redirects, git clean
sh='(^|[^[:alnum:]_-])rm([[:space:]]+-[[:alnum:]-]*)*[[:space:]]+(-[[:alnum:]]*r|--recursive)'
sh+='|find[[:space:]].*-delete|(^|[^[:alnum:]_-])shred[[:space:]]|(^|[^[:alnum:]_-])truncate[[:space:]]+-'
sh+='|(^|[^>&0-9-])>[[:space:]]*["'"'"']?[^[:space:]>|]*'"$ext"
sh+='|git[[:space:]]+clean[[:space:]]+-[[:alnum:]]*f'

scan() { # scan <label> <pattern> <include globs...>
  local label=$1 pat=$2; shift 2
  local inc=(); for g in "$@"; do inc+=(--include="$g"); done
  grep -rnEi "$pat" "${dirs[@]}" "${inc[@]}" --exclude=nowipe.sh \
    --exclude-dir=target --exclude-dir=node_modules --exclude-dir=dist | sed "s/^/[$label] /" || true
}
code=('*.rs' '*.sql' '*.ts' '*.js' '*.mjs' '*.py' '*.toml')
shell=('*.sh' '*.bash' 'justfile' '*.just' '*.yml' '*.yaml' '*.toml' '*.ts' '*.js' '*.mjs' '*.py')
hits=$(scan sql "$sql" "${code[@]}"; scan rust "$rs" '*.rs'; scan shell "$sh" "${shell[@]}")
if [ -n "$hits" ]; then
  echo "NO-WIPE VIOLATION (docs/PLAN.md section 8):"; echo "$hits"; exit 1
fi
echo "nowipe: ok"

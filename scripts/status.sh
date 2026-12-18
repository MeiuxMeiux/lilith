#!/usr/bin/env bash
# Card status, read-only: a card in docs/CARDS.md ("### <ID> ...") is done when a commit
# subject starts with its ID. Two commits shipped with the bare subject "--help"; they are
# mapped by hash below (see docs/STATUS.md). Prints one line per card, one per wave, then
# "done N / TOTAL" as the last line. Writes nothing.
set -euo pipefail
cd "$(dirname "$0")/.."

declare -A alias=([C6-09]=d4243f8 [A2-09]=d133f52)

subjects=$(git log --format=%s)
done_ids=$(printf '%s\n' "$subjects" | grep -oE '^[A-Z][0-9]+-[0-9]+' | sort -u || true)

is_done() {
  local id=$1
  grep -qxF "$id" <<<"$done_ids" && return 0
  local h=${alias[$id]:-}
  [ -n "$h" ] && git merge-base --is-ancestor "$h" HEAD 2>/dev/null
}

total=0; ndone=0; wave=""; wdone=0; wtotal=0
flush() {
  [ -n "$wave" ] && echo "wave: $wave  $wdone / $wtotal"
  wdone=0; wtotal=0
}

while IFS= read -r line; do
  case "$line" in
    "## Wave "*)
      flush
      wave=${line#\#\# }
      ;;
    "### "*)
      rest=${line#\#\#\# }
      id=${rest%% *}
      total=$((total + 1)); wtotal=$((wtotal + 1))
      if is_done "$id"; then
        ndone=$((ndone + 1)); wdone=$((wdone + 1))
        echo "done  $rest"
      else
        echo "open  $rest"
      fi
      ;;
  esac
done < docs/CARDS.md
flush

echo "done $ndone / $total"

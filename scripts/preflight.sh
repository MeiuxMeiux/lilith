#!/usr/bin/env bash
# Host preflight before heavy work (guardrail W8-04). Under WSL the Linux disk is a
# sparse image on Windows C:, which `df /` cannot see.
#   preflight.sh            warn under 60 GB free on C:, refuse (exit 1) under 45 GB
#   preflight.sh --freed N  after deleting N GB: print the owner box for `sudo fstrim -v /`
#                           (space goes back to Windows only after a trim; N >= 5 only)
# Off WSL (no /mnt/c) it passes. LILITH_HOST_FREE_GB overrides the reading (tests).
set -euo pipefail
warn=60 floor=45
box() {
  echo "+==============================================================+"
  printf '|  OWNER RUNS THIS  --  WHERE: %-32s|\n' "$1"
  echo "+==============================================================+"
  echo "  $2"
}
if [ "${1:-}" = --freed ]; then
  n="${2:?usage: preflight.sh --freed <GB>}"
  case "$n" in '' | *[!0-9]*) echo "preflight: --freed takes whole GB" >&2; exit 2 ;; esac
  [ "$n" -ge 5 ] || exit 0
  echo "preflight: ${n} GB deleted inside WSL; Windows C: gets it back only after a trim"
  box "this WSL machine, any dir" "sudo fstrim -v /"
  exit 0
fi
[ $# = 0 ] || { echo "usage: preflight.sh [--freed <GB>]" >&2; exit 2; }
gb="${LILITH_HOST_FREE_GB:-}"
if [ -z "$gb" ]; then
  [ -d /mnt/c ] || { echo "preflight: ok (no Windows C: here)"; exit 0; }
  gb=$(df -BG --output=avail /mnt/c | tail -1 | tr -dc 0-9)
fi
if [ "$gb" -lt "$floor" ]; then
  echo "preflight: REFUSED: ${gb} GB free on C: (floor ${floor} GB); start no builds"
  echo "preflight: free C: (crash dumps, old cargo targets), then trim:"
  box "this WSL machine, any dir" "sudo fstrim -v /"
  exit 1
elif [ "$gb" -lt "$warn" ]; then
  echo "preflight: warn: ${gb} GB free on C: (< ${warn} GB); no new heavy jobs"
else
  echo "preflight: ok (${gb} GB free on C:)"
fi

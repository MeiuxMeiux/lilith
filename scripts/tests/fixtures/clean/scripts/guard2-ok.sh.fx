#!/usr/bin/env bash
# passing case for guardrails part 2: capped, prlimited, one ssh connection, config read
set -euo pipefail
prlimit --core=1 lighthouse "http://127.0.0.1:8080" --output json --quiet
printf '%s\n' a b | xargs -P 4 -n1 echo
o=(-o ControlMaster=auto -o ControlPath=/tmp/cm-%r@%h -o ControlPersist=60)
n=1
until ssh "${o[@]}" box true; do sleep "$n"; n=$((n * 2)); done
cat ops/bael.toml config/mail.toml

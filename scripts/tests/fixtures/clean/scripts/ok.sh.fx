#!/usr/bin/env bash
set -euo pipefail
rm -f build/out.txt
echo "started" >> data/nocturne.log
perform -r

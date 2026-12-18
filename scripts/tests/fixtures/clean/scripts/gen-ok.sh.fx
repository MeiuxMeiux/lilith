#!/usr/bin/env bash
# writes only with --write (dry run by default)
[ "${1:-}" = --write ] || { echo "dry run"; exit 0; }

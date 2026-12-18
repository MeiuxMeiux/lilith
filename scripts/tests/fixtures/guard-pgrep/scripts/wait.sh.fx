#!/usr/bin/env bash
while pgrep -f "cargo build" >/dev/null; do sleep 1; done

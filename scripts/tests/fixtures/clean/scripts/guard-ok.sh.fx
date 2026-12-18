#!/usr/bin/env bash
# guardrail passing cases: plain ssh, exact-name pgrep, a dry-run generator flag
ssh box uptime
pgrep -x cargo >/dev/null || true

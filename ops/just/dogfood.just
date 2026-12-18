# DOGFOOD-07: the W8-07 Nocturne run (new -> fixtures -> offline build -> seed -> just ui -> boot -> probe)
# in a NEW temp dir; W8-07 pass list + one check per gap; one line on pass (scripts/dogfood.sh).
# DOGFOOD-14 --admin: virtual passkey setup, About edit, publish, live /about, sign in again, audit verify
# Nocturne dogfood run; `--admin` adds the owner's first admin session in headless Chromium
dogfood *args:
    scripts/dogfood.sh {{args}}

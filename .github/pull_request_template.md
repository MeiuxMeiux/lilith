## What and why

## How it was tested
- [ ] `just lint` and `just check`
- [ ] `just test-q -p <crate>` for each crate touched (`just ui-test-q` if you touched `ui/`)

## Made to fail
How you saw the new test go red without the change (for example: revert the fix, run the test,
watch it fail, restore the fix):

## Checklist
- [ ] No secrets, keys, `.env` files, real names or hosts (fixtures use "Nocturne")
- [ ] Migrations only add; nothing drops, truncates or replaces data

This repository is a release export: an accepted pull request lands through the next release
(CONTRIBUTING.md), with you kept as the commit author.

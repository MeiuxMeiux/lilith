# Governance

Lilith is maintained by a small team that also runs it in production. The maintainers decide
what lands and when it ships.

- The source of truth is the maintainers' private working tree. This repository receives one
  export commit per release tag; its history is the list of releases.
- Pull requests are reviewed here and land through the next release export (see CONTRIBUTING).
- Files that exist only here (README, LICENSE, these guides, issue templates, CI) are edited by
  the maintainers.
- Releases follow semantic versioning once 1.0 ships; before that, any minor version may change
  public interfaces, and the CHANGELOG says how.

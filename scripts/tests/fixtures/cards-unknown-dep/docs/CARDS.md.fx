# Nocturne cards

## Wave 0: foundations (2)

### Q0-01 Workspace
Wave 0 | Depends: none | Paths: Cargo.toml
Goal: Build the Nocturne workspace.
Accept: `just build` is green.

### Q0-02 Guards
Wave 0 | Depends: Q0-09 | Paths: scripts/
Goal: Guard scripts.
Accept: fixtures fail, clean passes.

## Wave 1: kernel (1)

### K1-01 Config
Wave 1 | Depends: all of wave 0 | Paths: crates/lilith-kernel/src/config/
Goal: Typed config.
Accept: loads defaults.

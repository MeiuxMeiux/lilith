# REL2-A (L-02): same file names as .github/workflows/release.yml. Unsigned, updates off; the script refuses under
# 60G free on C: and takes the nb slot itself (never wrap in nb). macOS builds only in release.yml.
# installers into target/dist: `linux` -> lilith-<v>-linux-x86_64.{deb,AppImage}, `windows` -> lilith-<v>-windows-x86_64-setup.exe (cargo-xwin), + .sha256 each
dist target:
    scripts/dist.sh {{target}}

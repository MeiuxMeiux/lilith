# Fonts

Self-hosted OFL-1.1 faces (latin subset woff2, ~690 KB total, cap 1.5 MB). Manifest: `fonts.toml`;
`fonts.css` holds the `@font-face` rules (swap, unicode-range, relative URLs). Licences: `licenses/`.

| Family | Role | Files |
|---|---|---|
| Inter | modern sans body | variable, normal + italic |
| Outfit | geometric display | variable |
| Playfair Display | serif display (Ivory) | variable, normal + italic |
| Lora | elegant serif body | variable, normal + italic |
| Atkinson Hyperlegible | high-legibility sans (High-contrast) | 400, 700 |
| JetBrains Mono | mono | variable |
| Fraunces | gothic serif display (Vesper, default) | variable, normal + italic |
| Albert Sans | quiet sans body (Vesper) | variable |
| Victor Mono | mono labels (Vesper) | variable |

Skins pick faces by token only, in `skins/<name>/tokens.css`:
`--li-font-display`, `--li-font-body`, `--li-font-mono` (always end with a safe fallback stack).

Preload the one critical file (the body face) in `<head>`; `crossorigin` is required for fonts:

```html
<link rel="preload" as="font" type="font/woff2" href="/ui/fonts/files/albert-sans-normal.woff2" crossorigin>
```

`scripts/fontcdn.sh` (in `just check`) fails on any external font host or http(s) url in `@font-face`/`@import`.

# Fonts and icons: where they came from

All are stored here and served from the site itself; nothing is fetched from
another site.

| Files | Source | Version | Licence |
|---|---|---|---|
| `fonts/inter-*` | Inter, via the npm package `@fontsource/inter` | 5.3.0 | SIL Open Font License 1.1 (`inter-OFL.txt`) |
| `fonts/eb-garamond-*` | EB Garamond, via `@fontsource/eb-garamond` | 5.3.0 | SIL Open Font License 1.1 (`eb-garamond-OFL.txt`) |
| `fonts/ibm-plex-mono-*` | IBM Plex Mono, via `@fontsource/ibm-plex-mono` | 5.3.0 | SIL Open Font License 1.1 (`ibm-plex-mono-OFL.txt`) |
| `icons/*.svg` | Material Symbols Rounded, weight 400 (folders filled, others outlined), via `@material-symbols/svg-400` | 0.49.0 | Apache License 2.0 (`material-symbols-Apache-2.0.txt`) |

Fonts are the "latin" and "latin-ext" subsets only; a browser downloads the
"latin-ext" file only when a page uses one of its letters (such as ł).

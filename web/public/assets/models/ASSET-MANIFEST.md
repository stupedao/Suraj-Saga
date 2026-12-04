# Asset Manifest — Suraj Saga (web)

All 3D models in this folder are from **Kenney** (kenney.nl), licensed
**Creative Commons Zero (CC0 1.0** — public domain, no attribution required).

- Source (mirror used during development): https://github.com/shorepine/kenney
  (commit `3694c68`, folders `3d/nature`, `3d/fantasy-town`, `3d/pirate`)
- Original publisher: https://kenney.nl/assets
- License: https://creativecommons.org/publicdomain/zero/1.0/

## Kits used

| Folder          | Kenney kit        | Contents                                   | Role in game                                   |
| --------------- | ----------------- | ------------------------------------------ | ---------------------------------------------- |
| `nature/`       | Nature Kit        | trees, rocks, statues, logs, crops, tents  | forests, monuments, boat timber, farming       |
| `fantasy-town/` | Fantasy Town Kit  | walls, roofs, stalls, windmill, fountains  | villages, houses, market squares               |
| `pirate/`       | Pirate Kit        | row boat, ships, docks, towers, shovel     | the voyage boat, Arnala ships, watchtowers     |

Each kit's `Textures/colormap.png` is referenced by its GLBs (relative path).

## Procedural assets (no external source)

- Terrain, ocean, sky, grass blades, characters, weapons, beacons, rain:
  generated in code (three.js + custom GLSL) in `src/game/`.
- No AI-generated art is shipped.

## Verification

- 116 GLB files, ~2.1 MB total.
- All models load through `GLTFLoader` and are converted to cel-shaded toon
  materials at runtime (`src/game/assets.ts`).

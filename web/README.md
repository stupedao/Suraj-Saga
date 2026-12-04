# Suraj Saga — Web Edition

A Vinland-Saga-inspired 3D action-adventure that runs in the browser: the story of
Suraj of Tabhi Pada, the Arnala raid, ten winters of revenge, a 69-day voyage, and
the peaceful farm on Gangaland.

Built with **Next.js 16 + three.js r187**, following the
[awesome-gamedev-agent-skills](https://github.com/gamedev-skills/awesome-gamedev-agent-skills)
guides (threejs-scene-setup, threejs-materials-lighting, shader-programming,
procedural-gen, create-game-assets).

## Highlights

- **The full six-chapter saga** — dialogue ported verbatim from the native
  edition's `src/story.rs`: Childhood, the Raid, Ten Winters, the Boat, the
  Voyage, A Land Without War.
- **Ray-marched ocean** — every water pixel casts a reflection ray that is
  marched against an analytic copy of the terrain heightfield (shoreline
  reflections), plus depth absorption, shore foam and sun glitter. The wave
  function is mirrored in JS so the boat bobs on the exact same surface.
- **Volumetric god-rays** — GPU Gems 3 style radial scattering post-process,
  ACES tone mapping, cel-shaded toon materials.
- **Wind-swept grass** — 12,000 GPU instances swaying in a procedural wind,
  scattered deterministically around the player.
- **Infinite world** — chunked procedural terrain from a seeded SplitMix64
  hash: villages with houses/stalls/windmills, ancient monuments (stone
  circles, obelisk plazas, watchtowers, fountain parks), forests, beaches,
  cliffs, farms. Same seed → same world, forever.
- **Dynamic sky** — procedural clouds, sun, stars, storm mode and a green
  aurora (voyage day 46).

## Run it

```bash
cd web
bun install        # or npm install
bun run dev        # or npm run dev
```

Open http://localhost:3000. Click **Begin the Saga**.

The 3D assets (Kenney, CC0) load local-first from `public/assets/models`,
falling back to the CC0 mirror on GitHub when the folder is empty — so a
source-only checkout still runs. To vendor them locally:

```bash
bash scripts/download_assets.sh
```

## Controls

| Key | Action |
| --- | --- |
| WASD | move (camera-relative) |
| SHIFT | run |
| SPACE / left click | strike |
| E | talk / gather / plant / board |
| drag mouse | orbit camera |
| At sea | W row, A / D steer |

## Structure

```
src/game/
  engine.ts    renderer, lights, shadow frustum, Timer loop (threejs-scene-setup skill)
  noise.ts     seeded FBM terrain + island dome (procedural-gen skill)
  rng.ts       SplitMix64 PRNG + stateless hashes
  world.ts     infinite chunks, villages, monuments, baked toon geometry
  water.ts     ray-marched ocean shader (JS mirror of the wave function)
  sky.ts       sky dome: clouds, stars, aurora, storm
  grass.ts     12k instanced wind-blown blades
  postfx.ts    god-rays pass + OutputPass
  characters.ts procedural rigged toon characters + markers
  combat.ts    viking AI, hp bars, hit fx
  story.ts     the saga (ported from story.rs)
  game.ts      chapter state machine, player controller, voyage, farm
  assets.ts    CC0 GLB library + cel-shading conversion
  store.ts     zustand HUD bridge
```

Assets and licenses: `public/assets/models/ASSET-MANIFEST.md` (all CC0).

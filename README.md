# Suraj Saga

**A Vinland-Saga-inspired action-adventure about revenge, the sea, and a farm
at the end of the world.**

> Like Vinland Saga there lived a boy named **Suraj** in the peaceful village
> of **Tabhi Pada**, until the Vikings of **Arnala** raided it and killed his
> father **Rohit**. Blinded by fury, Suraj spends ten winters hunting the man
> who swung the sword — until he realises the years revenge stole from him.
> Then, with **Shlok Parmar**, he builds a boat and sails **69 days** west to
> an island called **Gangaland**, farms the land, raises **Raj** and
> **Sangitha** — and lives the rest of his days in peace.

The repo ships the saga in two editions:

| Edition | Path | Stack | Status |
| --- | --- | --- | --- |
| Native | `/` (Rust) | winit + glow + custom cel-shaded OpenGL engine | original draft |
| **Web** | [`web/`](./web) | Next.js 16 + three.js r187 | full six-chapter game, playable in the browser |

## The Web Edition (`web/`)

A complete 3D remake of the saga with:

- The **full story** — all six chapters with the dialogue from `src/story.rs`:
  *The Fields of Tabhi Pada → The Day the Sails Came → Ten Winters of Revenge →
  A Boat for Two → Sixty-Nine Days at Sea → A Land Without War*.
- **Shader ray tracing** — a ray-marched ocean: each water pixel's reflection
  ray is marched against an analytic copy of the terrain heightfield, giving
  real shoreline reflections, depth absorption, foam and sun glitter. The
  sailing chapter runs entirely on this water.
- **Best-graphics toolkit** — cel-shaded toon materials, ACES tone mapping,
  volumetric god-rays, procedural clouds/aurora/stars, 12,000 wind-blown
  grass instances, dynamic shadow frustum that follows the player.
- **An infinite world** — deterministic, seeded procedural generation:
  rolling terrain, forests, beaches, cliffs, **villages** (houses, market
  stalls, windmills, banners, crop fields) and **monuments** (stone circles,
  obelisk plazas, watchtowers, fountain parks) scattered to the horizon.
- **Adventure gameplay** — exploration, quest beacons, dialogue with a
  typewriter, duels against Viking raiders and Vardhan himself, log-gathering
  and boat-building, storm/aurora sailing, and a farming endgame where Raj
  and Sangitha appear. Progress saves to the browser and resumes per chapter.

All 3D assets are Kenney kits (CC0, no attribution required) — see
`web/public/assets/models/ASSET-MANIFEST.md`. The game was built following the
[awesome-gamedev-agent-skills](https://github.com/gamedev-skills/awesome-gamedev-agent-skills)
playbooks for three.js scene setup, materials & lighting, shader programming,
procedural generation and game-asset sourcing.

### Quick start

```bash
cd web
bun install   # or npm install
bun run dev
# open http://localhost:3000
```

Controls: **WASD** move · **SHIFT** run · **SPACE/click** strike · **E**
interact · drag to orbit. At sea: **W** row, **A/D** steer.

## The Native Edition (Rust)

The original draft lives in `src/` — a hand-written winit/glow engine with a
cel-shaded renderer, chapter flow and procedural music. Build with:

```bash
cargo run --release
```

## License

Code: see the repository license. 3D assets (web edition): Kenney, CC0 1.0.
Story: an original saga inspired by *Vinland Saga* (manga by Makoto Yukimura)
and the *Voyages to Vinland* text.

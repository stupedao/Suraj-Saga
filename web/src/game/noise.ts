// Deterministic 2D value noise + FBM. Mirrors the GLSL versions used by the
// water/sky shaders so JS and GPU agree on the shape of the world.
import { hash2f } from './rng';

export function valueNoise2(x: number, y: number, seed = 1337): number {
  const xi = Math.floor(x);
  const yi = Math.floor(y);
  const xf = x - xi;
  const yf = y - yi;
  const u = xf * xf * (3 - 2 * xf);
  const v = yf * yf * (3 - 2 * yf);
  const a = hash2f(xi, yi, seed);
  const b = hash2f(xi + 1, yi, seed);
  const c = hash2f(xi, yi + 1, seed);
  const d = hash2f(xi + 1, yi + 1, seed);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v; // 0..1
}

export function fbm(x: number, y: number, octaves = 4, seed = 1337): number {
  let amp = 1;
  let freq = 1;
  let sum = 0;
  let norm = 0;
  for (let i = 0; i < octaves; i++) {
    sum += amp * valueNoise2(x * freq, y * freq, seed + i * 101);
    norm += amp;
    amp *= 0.5;
    freq *= 2.03;
  }
  return sum / norm; // 0..1
}

/** World constants shared by JS terrain and GLSL water/sky. */
export const WORLD = {
  seed: 20261204,
  /** base height in metres of the mainland hills */
  hillAmp: 26,
  /** chapter-1 spawn (Tabhi Pada village square) */
  spawn: { x: 0, z: 0 },
  /** where the west coast begins (height starts dropping to sea) */
  coastX: -110,
  /** open-ocean band width before Gangaland rises */
  oceanStartX: -260,
  /** Gangaland island centre */
  gangaland: { x: -1400, z: 0 },
  /** island radius */
  islandR: 430,
};

/**
 * Terrain height (metres). < 0 means below sea level (ocean/lake).
 *  - Mainland: rolling FBM hills, coastline ramp to the west.
 *  - Ocean band, then the Gangaland island dome.
 */
export function terrainHeight(x: number, z: number): number {
  const s = WORLD.seed;
  // base rolling hills
  let h = (fbm(x * 0.0032, z * 0.0032, 4, s) - 0.45) * WORLD.hillAmp * 2;
  h += (fbm(x * 0.013, z * 0.013, 3, s + 77) - 0.5) * 3.2; // detail
  h += 4.0; // lift so plains sit above sea

  // mainland → west coast ramp into the ocean
  if (x < WORLD.coastX) {
    const t = Math.min(1, (WORLD.coastX - x) / 170);
    h -= t * t * 42; // falls below 0 around x ≈ -190
  }

  // Gangaland island: clean dome that pierces the sea at radius islandR
  const gx = x - WORLD.gangaland.x;
  const gz = z - WORLD.gangaland.z;
  const d2 = gx * gx + gz * gz;
  const R = WORLD.islandR;
  if (d2 < R * R * 1.1) {
    const dome = (1 - d2 / (R * R)) * 24; // 24 m peak, 0 at rim
    const detail = (fbm(x * 0.02, z * 0.02, 3, s + 909) - 0.5) * 8;
    const islandH = dome + detail * Math.min(1, Math.max(0, dome) / 5);
    h = Math.max(h, islandH);
  }

  // flatten a gentle plateau at Tabhi Pada so the village sits nicely
  const dx0 = x - WORLD.spawn.x;
  const dz0 = z - WORLD.spawn.z;
  const d0 = Math.sqrt(dx0 * dx0 + dz0 * dz0);
  if (d0 < 90) {
    const t = 1 - d0 / 90;
    const flat = t * t * (3 - 2 * t);
    h = h * (1 - flat * 0.85) + 6.5 * flat * 0.85;
  }

  // gentle bay at the dock (south-west of village)
  const bdx = x - -70;
  const bdz = z - 60;
  const bd = Math.sqrt(bdx * bdx + bdz * bdz);
  if (bd < 70) {
    const t = 1 - bd / 70;
    h -= t * t * 10;
  }
  return h;
}

/** true if the point is part of the Gangaland island region */
export function isGangaland(x: number, _z: number): boolean {
  return x < WORLD.gangaland.x + WORLD.islandR + 300 && x > WORLD.gangaland.x - WORLD.islandR - 300;
}

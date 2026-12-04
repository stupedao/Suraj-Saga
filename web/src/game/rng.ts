// Deterministic SplitMix64 PRNG — same seed, same world, on every run.
// Per procedural-gen skill: own the sequence; derive per-system child seeds.
export class SplitMix64 {
  private state: number;
  constructor(seed: number) {
    this.state = (seed >>> 0) || 0x9e3779b9;
  }
  next(): number {
    this.state = (this.state + 0x9e3779b97f4a7c15) >>> 0;
    let z = this.state;
    z = ((z ^ (z >>> 30)) * 0xbf58476d1ce4e5b9) >>> 0;
    z = ((z ^ (z >>> 27)) * 0x94d049bb133111eb) >>> 0;
    z = (z ^ (z >>> 31)) >>> 0;
    return z;
  }
  /** float in [0,1) */
  float(): number {
    return this.next() / 0x100000000;
  }
  /** float in [min,max) */
  range(min: number, max: number): number {
    return min + (max - min) * this.float();
  }
  /** int in [min,max] inclusive */
  int(min: number, max: number): number {
    return min + Math.floor(this.float() * (max - min + 1));
  }
  pick<T>(arr: T[]): T {
    return arr[Math.floor(this.float() * arr.length)];
  }
  /** gaussian-ish via central limit */
  gauss(): number {
    return (this.float() + this.float() + this.float() - 1.5) * 1.1547;
  }
}

/** Stateless hash → 32-bit uint. For per-chunk / per-grid determinism. */
export function hash2(x: number, y: number, seed: number): number {
  let h = (seed >>> 0) + x * 374761393 + y * 668265263;
  h = (h ^ (h >>> 13)) >>> 0;
  h = Math.imul(h, 1274126177) >>> 0;
  return (h ^ (h >>> 16)) >>> 0;
}

/** hash2 → float [0,1) */
export function hash2f(x: number, y: number, seed: number): number {
  return hash2(x, y, seed) / 0x100000000;
}

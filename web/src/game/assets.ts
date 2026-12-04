// Asset library: loads Kenney CC0 GLB kits and converts their materials to a
// cel-shaded (toon) look so the world reads like a painted saga.
// All assets © Kenney (kenney.nl), CC0 1.0 — see public/assets/models/ASSET-MANIFEST.md
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';

/** 4-step gradient → the cel-shaded banding */
function makeGradientMap(): THREE.DataTexture {
  const data = new Uint8Array([110, 110, 110, 255, 170, 170, 170, 255, 220, 220, 220, 255, 255, 255, 255, 255]);
  const tex = new THREE.DataTexture(data, 4, 1, THREE.RGBAFormat);
  tex.minFilter = THREE.NearestFilter;
  tex.magFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  tex.needsUpdate = true;
  return tex;
}

const MODELS: Record<string, string> = {
  // nature kit
  tree_detailed: 'nature/tree_detailed.glb',
  tree_default: 'nature/tree_default.glb',
  tree_tall: 'nature/tree_tall.glb',
  tree_fat: 'nature/tree_fat.glb',
  tree_oak: 'nature/tree_oak.glb',
  tree_cone: 'nature/tree_cone.glb',
  tree_pineTall: 'nature/tree_pineTallA.glb',
  tree_pineRound: 'nature/tree_pineRoundA.glb',
  tree_pineSmall: 'nature/tree_pineSmallA.glb',
  tree_small: 'nature/tree_small.glb',
  tree_thin: 'nature/tree_thin.glb',
  tree_palm: 'nature/tree_palm.glb',
  rock_largeA: 'nature/rock_largeA.glb',
  rock_largeB: 'nature/rock_largeB.glb',
  rock_largeD: 'nature/rock_largeD.glb',
  rock_smallA: 'nature/rock_smallA.glb',
  rock_smallB: 'nature/rock_smallB.glb',
  rock_smallE: 'nature/rock_smallE.glb',
  rock_tallA: 'nature/rock_tallA.glb',
  rock_tallB: 'nature/rock_tallB.glb',
  stone_largeA: 'nature/stone_largeA.glb',
  stone_tallA: 'nature/stone_tallA.glb',
  stone_tallB: 'nature/stone_tallB.glb',
  stone_smallA: 'nature/stone_smallA.glb',
  flower_red: 'nature/flower_redA.glb',
  flower_yellow: 'nature/flower_yellowA.glb',
  flower_purple: 'nature/flower_purpleA.glb',
  bush_large: 'nature/plant_bushLarge.glb',
  bush_small: 'nature/plant_bushSmall.glb',
  reeds: 'nature/plant_flatTall.glb',
  mushroom: 'nature/mushroom_red.glb',
  statue_obelisk: 'nature/statue_obelisk.glb',
  statue_column: 'nature/statue_column.glb',
  statue_broken: 'nature/statue_columnDamaged.glb',
  statue_head: 'nature/statue_head.glb',
  statue_ring: 'nature/statue_ring.glb',
  statue_block: 'nature/statue_block.glb',
  log: 'nature/log.glb',
  log_stack: 'nature/log_stack.glb',
  log_large: 'nature/log_large.glb',
  stump: 'nature/stump_round.glb',
  campfire: 'nature/campfire_stones.glb',
  tent: 'nature/tent_detailedOpen.glb',
  tent_small: 'nature/tent_smallOpen.glb',
  wheat: 'nature/crops_wheatStageB.glb',
  carrot: 'nature/crop_carrot.glb',
  pumpkin: 'nature/crop_pumpkin.glb',
  turnip: 'nature/crop_turnip.glb',
  dirt: 'nature/crops_dirtSingle.glb',
  dirt_row: 'nature/crops_dirtRow.glb',
  fence: 'nature/fence_simple.glb',
  fence_gate: 'nature/fence_gate.glb',
  sign: 'nature/sign.glb',
  path_stone: 'nature/path_stone.glb',
  lily: 'nature/lily_large.glb',
  cliff: 'nature/cliff_rock.glb',
  cliff_block: 'nature/cliff_block_rock.glb',
  cliff_large: 'nature/cliff_large_rock.glb',
  grass_clump: 'nature/grass.glb',
  // fantasy town kit
  wall_wood: 'fantasy-town/wall-wood.glb',
  wall_corner: 'fantasy-town/wall-wood-corner.glb',
  door: 'fantasy-town/wall-wood-door.glb',
  window_shutters: 'fantasy-town/wall-wood-window-shutters.glb',
  window_small: 'fantasy-town/wall-wood-window-small.glb',
  wall_half: 'fantasy-town/wall-wood-half.glb',
  roof_gable: 'fantasy-town/roof-gable.glb',
  roof_high: 'fantasy-town/roof-high.glb',
  roof_point: 'fantasy-town/roof-point.glb',
  roof_high_gable: 'fantasy-town/roof-high-gable.glb',
  stall: 'fantasy-town/stall.glb',
  stall_red: 'fantasy-town/stall-red.glb',
  lantern: 'fantasy-town/lantern.glb',
  banner_red: 'fantasy-town/banner-red.glb',
  banner_green: 'fantasy-town/banner-green.glb',
  windmill: 'fantasy-town/windmill.glb',
  watermill: 'fantasy-town/watermill.glb',
  fountain: 'fantasy-town/fountain-square.glb',
  fountain_round: 'fantasy-town/fountain-round.glb',
  stairs_stone: 'fantasy-town/stairs-stone.glb',
  pillar_wood: 'fantasy-town/pillar-wood.glb',
  pillar_stone: 'fantasy-town/pillar-stone.glb',
  cart: 'fantasy-town/cart.glb',
  chimney: 'fantasy-town/chimney.glb',
  fence_ft: 'fantasy-town/fence.glb',
  hedge: 'fantasy-town/hedge.glb',
  planks: 'fantasy-town/planks.glb',
  tree_crooked: 'fantasy-town/tree-crooked.glb',
  tree_high: 'fantasy-town/tree-high.glb',
  // pirate kit
  boat: 'pirate/boat-row-small.glb',
  ship: 'pirate/ship-medium.glb',
  ship_small: 'pirate/ship-small.glb',
  shovel: 'pirate/tool-shovel.glb',
  paddle: 'pirate/tool-paddle.glb',
  barrel: 'pirate/barrel.glb',
  crate: 'pirate/crate.glb',
  chest: 'pirate/chest.glb',
  flag: 'pirate/flag-high.glb',
  watchtower: 'pirate/tower-watch.glb',
  tower_small: 'pirate/tower-complete-small.glb',
  dock: 'pirate/structure-platform-dock.glb',
  dock_small: 'pirate/structure-platform-dock-small.glb',
  palm: 'pirate/palm-straight.glb',
  palm_detailed: 'pirate/palm-detailed-straight.glb',
  sand_patch: 'pirate/patch-sand.glb',
};

/** which merge bucket a model belongs to (matches its colormap) */
export const MODEL_KITS: Record<string, string> = Object.fromEntries(
  Object.entries(MODELS).map(([name, path]) => [name, path.split('/')[0]])
);

/**
 * Assets are loaded LOCAL-FIRST (/assets/models, vendored by
 * scripts/download_assets.sh) and fall back to the CC0 source mirror on
 * GitHub so the game also runs from a source-only checkout.
 */
const MIRROR = 'https://raw.githubusercontent.com/shorepine/kenney/3694c6879e487c108f55677be7dd2ca75b07cc3b/3d';

export function mirrorUrl(path: string): string {
  return `${MIRROR}/${path}`;
}

export class AssetLibrary {
  private prototypes = new Map<string, THREE.Group>();
  private gradient = makeGradientMap();
  loader = new GLTFLoader();

  get loaded(): number {
    return this.prototypes.size;
  }
  get total(): number {
    return Object.keys(MODELS).length;
  }

  /** Load all GLBs (local first, CC0 mirror fallback); progress callback 0..1 */
  async loadAll(onProgress?: (frac: number) => void): Promise<void> {
    const names = Object.keys(MODELS);
    let done = 0;
    await Promise.all(
      names.map(async (name) => {
        const path = MODELS[name];
        try {
          const gltf = await this.loader.loadAsync(`/assets/models/${path}`);
          this.toonify(gltf.scene);
          this.prototypes.set(name, gltf.scene);
        } catch {
          try {
            const gltf = await this.loader.loadAsync(mirrorUrl(path));
            this.toonify(gltf.scene);
            this.prototypes.set(name, gltf.scene);
          } catch (e) {
            console.warn('asset failed:', name, e);
          }
        }
        done++;
        onProgress?.(done / names.length);
      })
    );
  }

  /** Convert glTF PBR materials to cel-shaded toon materials. */
  private toonify(root: THREE.Object3D) {
    root.traverse((o) => {
      const mesh = o as THREE.Mesh;
      if (!mesh.isMesh) return;
      const src = mesh.material as THREE.MeshStandardMaterial;
      const toon = new THREE.MeshToonMaterial({
        color: src.color?.clone() ?? new THREE.Color(0xffffff),
        map: src.map ?? null,
        gradientMap: this.gradient,
        vertexColors: src.vertexColors ?? false,
        transparent: src.transparent ?? false,
        alphaTest: src.alphaTest ?? 0,
        side: src.side ?? THREE.FrontSide,
      });
      if (toon.map) toon.map.colorSpace = THREE.SRGBColorSpace;
      mesh.material = toon;
      mesh.castShadow = true;
      mesh.receiveShadow = true;
    });
  }

  /** Clone a prototype. Returns null for missing assets (graceful degradation). */
  spawn(name: string): THREE.Group | null {
    const proto = this.prototypes.get(name);
    if (!proto) return null;
    const clone = proto.clone(true);
    clone.traverse((o) => {
      const mesh = o as THREE.Mesh;
      if (mesh.isMesh) {
        // materials are shared read-only — clone so per-instance tint is safe
        const m = mesh.material as THREE.Material;
        mesh.material = m.clone();
      }
    });
    return clone;
  }

  has(name: string): boolean {
    return this.prototypes.has(name);
  }
}

// Procedurally rigged toon characters (Suraj, Rohit, Shlok, Vardhan, vikings,
// villagers, the kids). Fully hand-animated walk / attack / row / farm cycles.
import * as THREE from 'three';

function toonMat(color: number): THREE.MeshToonMaterial {
  const data = new Uint8Array([110, 110, 110, 255, 170, 170, 170, 255, 220, 220, 220, 255, 255, 255, 255, 255]);
  const grad = new THREE.DataTexture(data, 4, 1, THREE.RGBAFormat);
  grad.minFilter = THREE.NearestFilter;
  grad.magFilter = THREE.NearestFilter;
  grad.needsUpdate = true;
  return new THREE.MeshToonMaterial({ color, gradientMap: grad });
}

export interface Style {
  skin: number;
  hair: number;
  cloth: number;
  pants: number;
  accent: number;
  scale?: number;
  beard?: boolean;
  braid?: boolean;
  headband?: boolean;
  helmet?: boolean;
  skirt?: boolean;
  weapon?: 'sword' | 'axe' | 'staff' | 'hoe' | 'none';
}

export const STYLES: Record<string, Style> = {
  surajBoy: { skin: 0xb57e52, hair: 0x241a12, cloth: 0x3f8f8a, pants: 0xe8e0ce, accent: 0xf2c35c, weapon: 'none' },
  surajMan: { skin: 0xb57e52, hair: 0x241a12, cloth: 0x2c6d68, pants: 0x8c6f4e, accent: 0xf2c35c, headband: true, weapon: 'sword' },
  rohit: { skin: 0xa06b42, hair: 0x3a2a1a, cloth: 0xc98f3d, pants: 0x7c5b36, accent: 0x7c2d2d, beard: true, weapon: 'staff' },
  shlok: { skin: 0xc98d63, hair: 0x1f1710, cloth: 0xd4628a, pants: 0xd4628a, accent: 0xf2c35c, braid: true, skirt: true },
  vardhan: { skin: 0xe0b08c, hair: 0xcf9a52, cloth: 0x4a4a52, pants: 0x2e2e34, accent: 0x8c2f2f, helmet: true, beard: true, weapon: 'axe' },
  viking: { skin: 0xd9a97f, hair: 0x8a6a3a, cloth: 0x5a5f66, pants: 0x3a3f45, accent: 0x8c2f2f, weapon: 'axe', scale: 1.06 },
  villager: { skin: 0xb57e52, hair: 0x241a12, cloth: 0x8fae5f, pants: 0xd8c9a0, accent: 0xc98f3d, weapon: 'none' },
  villagerWoman: { skin: 0xc98d63, hair: 0x241a12, cloth: 0x9a7bb8, pants: 0x9a7bb8, accent: 0xf2c35c, skirt: true, braid: true, weapon: 'none' },
  raj: { skin: 0xb57e52, hair: 0x241a12, cloth: 0x4f9fd8, pants: 0x8c6f4e, accent: 0xf2c35c, scale: 0.62 },
  sangitha: { skin: 0xc98d63, hair: 0x1f1710, cloth: 0xf0a03c, pants: 0xf0a03c, accent: 0xd4628a, braid: true, skirt: true, scale: 0.58 },
};

export class CharacterRig {
  root = new THREE.Group();
  private armL = new THREE.Group();
  private armR = new THREE.Group();
  private legL = new THREE.Group();
  private legR = new THREE.Group();
  private head = new THREE.Group();
  private torso = new THREE.Group();
  private foreL = new THREE.Group();
  private foreR = new THREE.Group();
  private walkPhase = Math.random() * 6.28;
  private breathe = Math.random() * 6.28;
  style: Style;

  constructor(styleName: keyof typeof STYLES | Style) {
    this.style = typeof styleName === 'string' ? STYLES[styleName] : styleName;
    const s = this.style;
    const skin = toonMat(s.skin);
    const hair = toonMat(s.hair);
    const cloth = toonMat(s.cloth);
    const pants = toonMat(s.pants);
    const accent = toonMat(s.accent);

    const box = (w: number, h: number, d: number, mat: THREE.Material, y = 0, x = 0, z = 0) => {
      const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), mat);
      m.position.set(x, y, z);
      m.castShadow = true;
      m.receiveShadow = true;
      return m;
    };

    // torso + hips
    this.torso.add(box(0.42, 0.55, 0.26, cloth, 1.22));
    this.torso.add(box(0.38, 0.16, 0.24, pants, 0.86));
    this.torso.add(box(0.46, 0.1, 0.28, accent, 0.95)); // sash/belt
    if (s.skirt) {
      const sk = new THREE.Mesh(new THREE.ConeGeometry(0.3, 0.55, 8, 1, true), cloth);
      sk.position.y = 0.62;
      sk.castShadow = true;
      this.torso.add(sk);
    }
    this.root.add(this.torso);

    // head
    this.head.position.y = 1.56;
    const skull = box(0.3, 0.32, 0.28, skin, 0.16);
    this.head.add(skull);
    const hairCap = box(0.32, 0.14, 0.3, hair, 0.27);
    hairCap.position.z = -0.01;
    this.head.add(hairCap);
    const hairBack = box(0.32, 0.22, 0.08, hair, 0.14, 0, -0.15);
    this.head.add(hairBack);
    // eyes
    const eyeMat = toonMat(0x1c1c24);
    this.head.add(box(0.05, 0.045, 0.02, eyeMat, 0.17, 0.07, 0.145));
    this.head.add(box(0.05, 0.045, 0.02, eyeMat, 0.17, -0.07, 0.145));
    if (s.beard) this.head.add(box(0.24, 0.12, 0.06, hair, 0.02, 0, 0.12));
    if (s.braid) this.head.add(box(0.07, 0.3, 0.07, hair, 0.0, 0, -0.18));
    if (s.headband) {
      const hb = box(0.32, 0.05, 0.3, accent, 0.22);
      this.head.add(hb);
    }
    if (s.helmet) {
      const helm = box(0.34, 0.16, 0.32, toonMat(0x8f939c), 0.28);
      this.head.add(helm);
      for (const sx of [-1, 1]) {
        const horn = new THREE.Mesh(new THREE.ConeGeometry(0.045, 0.22, 6), toonMat(0xe8ddc0));
        horn.position.set(sx * 0.2, 0.38, 0);
        horn.rotation.z = -sx * 0.8;
        horn.castShadow = true;
        this.head.add(horn);
      }
    }
    this.root.add(this.head);

    // arms
    const buildArm = (side: 1 | -1, upper: THREE.Group, fore: THREE.Group) => {
      upper.position.set(side * 0.27, 1.44, 0);
      upper.add(box(0.11, 0.34, 0.11, cloth, -0.17));
      fore.position.y = -0.34;
      fore.add(box(0.1, 0.3, 0.1, skin, -0.15));
      fore.add(box(0.11, 0.09, 0.11, skin, -0.32)); // hand
      upper.add(fore);
      this.torso.add(upper);
    };
    buildArm(1, this.armR, this.foreR);
    buildArm(-1, this.armL, this.foreL);

    // legs
    const buildLeg = (side: 1 | -1, leg: THREE.Group) => {
      leg.position.set(side * 0.12, 0.86, 0);
      leg.add(box(0.14, 0.42, 0.15, s.skirt ? skin : pants, -0.22));
      const shin = box(0.12, 0.4, 0.13, skin, -0.63);
      leg.add(shin);
      const foot = box(0.13, 0.08, 0.22, toonMat(0x4a3526), -0.85, 0, 0.05);
      leg.add(foot);
      this.root.add(leg);
    };
    buildLeg(1, this.legR);
    buildLeg(-1, this.legL);

    // weapon in right hand
    const w = s.weapon ?? 'none';
    if (w !== 'none') {
      const g = new THREE.Group();
      if (w === 'sword') {
        g.add(box(0.05, 0.62, 0.018, toonMat(0xd9dde3), 0.42));
        g.add(box(0.16, 0.04, 0.04, toonMat(0x8c6f2f), 0.1));
        g.add(box(0.04, 0.16, 0.04, toonMat(0x5b3a21), -0.02));
      } else if (w === 'axe') {
        g.add(box(0.045, 0.66, 0.045, toonMat(0x6b4a2a), 0.42));
        const headA = box(0.22, 0.14, 0.03, toonMat(0xb9bec8), 0.68, 0.08);
        g.add(headA);
      } else if (w === 'staff') {
        g.add(box(0.045, 1.1, 0.045, toonMat(0x8a6a45), 0.5));
      } else if (w === 'hoe') {
        g.add(box(0.045, 0.95, 0.045, toonMat(0x8a6a45), 0.42));
        g.add(box(0.2, 0.05, 0.05, toonMat(0x9aa0aa), 0.9, 0.09));
      }
      g.position.set(0, -0.34, 0.02);
      g.rotation.x = -0.2;
      this.foreR.add(g);
    }

    const sc = s.scale ?? 1;
    this.root.scale.setScalar(sc);
  }

  /**
   * Animate. state: moving 0..1, speed, attackT 1→0 (swing), rowing 0..1,
   * dead 0..1, farming 0..1.
   */
  update(dt: number, st: { moving?: number; attackT?: number; rowing?: number; dead?: number; farming?: number; speed?: number }) {
    const moving = st.moving ?? 0;
    const speed = st.speed ?? 4;
    const attackT = st.attackT ?? 0;
    const rowing = st.rowing ?? 0;
    const dead = st.dead ?? 0;
    const farming = st.farming ?? 0;

    this.walkPhase += dt * (2.4 + speed * 1.5) * Math.max(moving, rowing * 0.8, farming * 0.8, 0.001);
    this.breathe += dt * 2.2;
    const wp = this.walkPhase;

    // legs
    const swing = Math.sin(wp) * 0.62 * moving;
    this.legL.rotation.x = swing;
    this.legR.rotation.x = -swing;

    // arms default counter-swing
    let armRx = -swing * 0.55;
    let armLx = swing * 0.55;
    let armRz = 0.06;
    let armLz = -0.06;

    if (rowing > 0.01) {
      const r = Math.sin(wp * 1.6) * 0.9;
      armRx = -0.9 + r * 0.7;
      armLx = -0.9 + r * 0.7;
      this.foreR.rotation.x = -0.7 + Math.sin(wp * 1.6 + 1.2) * 0.4;
      this.foreL.rotation.x = this.foreR.rotation.x;
      this.torso.rotation.x = 0.12 + Math.sin(wp * 1.6) * 0.05;
    } else if (farming > 0.01) {
      const f = Math.sin(wp * 1.8);
      armRx = -1.5 + f * 0.9;
      armLx = -0.6 + f * 0.5;
      this.torso.rotation.x = 0.25;
    } else {
      this.foreR.rotation.x = THREE.MathUtils.lerp(this.foreR.rotation.x, -0.25, dt * 6);
      this.foreL.rotation.x = THREE.MathUtils.lerp(this.foreL.rotation.x, -0.25, dt * 6);
      this.torso.rotation.x = THREE.MathUtils.lerp(this.torso.rotation.x, 0, dt * 6);
    }

    // attack swing (overrides right arm)
    if (attackT > 0.001) {
      const t = 1 - attackT; // 0..1 progress
      const ease = t < 0.35 ? t / 0.35 : 1 - (t - 0.35) / 0.65;
      armRx = -2.6 * ease + 0.5 * (1 - ease);
      armRz = 0.5 * ease;
      this.foreR.rotation.x = -0.9 * ease;
    }

    this.armR.rotation.x = armRx;
    this.armL.rotation.x = armLx;
    this.armR.rotation.z = armRz;
    this.armL.rotation.z = armLz;

    // idle breathing + walk bob
    const bob = Math.abs(Math.sin(wp)) * 0.035 * moving;
    this.torso.position.y = bob + Math.sin(this.breathe) * 0.008;
    this.head.rotation.y = Math.sin(this.breathe * 0.6) * 0.06;

    // death: keel over
    if (dead > 0.001) {
      this.root.rotation.z = dead * Math.PI * 0.5;
      this.root.position.y = -dead * 0.25;
    }
  }
}

/** floating quest marker (canvas sprite) */
export function makeMarker(text: string, color = '#f2c35c', size = 1.4): THREE.Sprite {
  const c = document.createElement('canvas');
  c.width = 128;
  c.height = 128;
  const ctx = c.getContext('2d')!;
  ctx.font = 'bold 92px Georgia, serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.lineWidth = 12;
  ctx.strokeStyle = 'rgba(20,16,8,0.85)';
  ctx.strokeText(text, 64, 68);
  ctx.fillStyle = color;
  ctx.fillText(text, 64, 68);
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, depthTest: true }));
  sprite.scale.setScalar(size);
  return sprite;
}

/** name tag sprite */
export function makeNameTag(name: string, color = '#ffffff'): THREE.Sprite {
  const c = document.createElement('canvas');
  c.width = 256;
  c.height = 64;
  const ctx = c.getContext('2d')!;
  ctx.fillStyle = 'rgba(12,10,6,0.55)';
  ctx.roundRect(4, 4, 248, 56, 12);
  ctx.fill();
  ctx.font = 'bold 34px Georgia, serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = color;
  ctx.fillText(name, 128, 32);
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, depthTest: true }));
  sprite.scale.set(1.6, 0.4, 1);
  return sprite;
}

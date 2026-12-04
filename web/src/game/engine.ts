// Rendering engine per threejs-scene-setup skill: WebGLRenderer, clamped pixel
// ratio, Timer-driven setAnimationLoop, resize handling, fitted shadow camera.
import * as THREE from 'three';

export class Engine {
  renderer: THREE.WebGLRenderer;
  scene = new THREE.Scene();
  camera: THREE.PerspectiveCamera;
  timer = new THREE.Timer();
  sun: THREE.DirectionalLight;
  hemi: THREE.HemisphereLight;
  private onFrame: (dt: number, t: number) => void;
  fog = new THREE.Fog(0xbfd9f2, 90, 210);

  constructor(canvas: HTMLCanvasElement, onFrame: (dt: number, t: number) => void) {
    this.onFrame = onFrame;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 1.5)); // resolution budget
    this.renderer.setSize(window.innerWidth, window.innerHeight);
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.05;

    this.scene.fog = this.fog;

    this.camera = new THREE.PerspectiveCamera(55, window.innerWidth / window.innerHeight, 0.1, 1200);
    this.camera.position.set(0, 6, 10);

    // light rig (threejs-materials-lighting skill): hemi fill + key at ~2.6
    this.hemi = new THREE.HemisphereLight(0xcfe8ff, 0x5b6b3f, 1.0);
    this.scene.add(this.hemi);
    this.sun = new THREE.DirectionalLight(0xfff1d8, 2.6);
    this.sun.position.set(60, 90, 40);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(2048, 2048);
    const sc = this.sun.shadow.camera;
    sc.near = 1;
    sc.far = 260;
    sc.left = -60;
    sc.right = 60;
    sc.top = 60;
    sc.bottom = -60;
    this.sun.shadow.bias = -0.0006;
    this.sun.shadow.normalBias = 0.9;
    this.scene.add(this.sun);
    this.scene.add(this.sun.target); // keep target matrix updated

    window.addEventListener('resize', () => this.onResize());

    this.timer.connect(document);
    this.renderer.setAnimationLoop(() => {
      this.timer.update();
      const dt = Math.min(Math.max(this.timer.getDelta(), 0), 0.1); // clamp stalls
      this.onFrame(dt, performance.now() / 1000);
    });
  }

  /** shadow frustum follows the player so shadows stay crisp in an infinite world */
  followShadow(px: number, py: number, pz: number, sunDir: THREE.Vector3) {
    this.sun.position.set(px + sunDir.x * 120, py + sunDir.y * 120, pz + sunDir.z * 120);
    this.sun.target.position.set(px, py, pz);
    this.sun.target.updateMatrixWorld();
  }

  private onResize() {
    this.camera.aspect = window.innerWidth / window.innerHeight;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(window.innerWidth, window.innerHeight);
    this.resizeCb?.();
  }

  resizeCb: (() => void) | null = null;

  dispose() {
    this.renderer.setAnimationLoop(null);
    this.timer.dispose();
  }
}

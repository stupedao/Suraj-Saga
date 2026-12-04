// God-rays / volumetric light scattering post pass (GPU Gems 3 style radial
// gather toward the sun) + ACES tone mapping via OutputPass.
import * as THREE from 'three';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { ShaderPass } from 'three/addons/postprocessing/ShaderPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';

const GodRaysShader = {
  uniforms: {
    tDiffuse: { value: null as THREE.Texture | null },
    uSunPos: { value: new THREE.Vector2(0.5, 0.5) },
    uIntensity: { value: 0.42 },
    uDecay: { value: 0.94 },
    uDensity: { value: 0.9 },
    uSunVisible: { value: 0 },
    uTint: { value: new THREE.Color(1.0, 0.93, 0.78) },
  },
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    precision highp float;
    uniform sampler2D tDiffuse;
    uniform vec2 uSunPos;
    uniform float uIntensity;
    uniform float uDecay;
    uniform float uDensity;
    uniform float uSunVisible;
    uniform vec3 uTint;
    varying vec2 vUv;

    void main() {
      vec4 base = texture2D(tDiffuse, vUv);
      if (uSunVisible < 0.01) { gl_FragColor = base; return; }
      vec2 delta = (uSunPos - vUv) * uDensity / 24.0;
      vec2 p = vUv;
      float illum = 1.0;
      vec3 acc = vec3(0.0);
      for (int i = 0; i < 24; i++) {
        p += delta;
        vec3 s = texture2D(tDiffuse, clamp(p, 0.0, 1.0)).rgb;
        float lum = dot(s, vec3(0.299, 0.587, 0.114));
        float w = pow(max(lum - 0.35, 0.0), 1.5);
        acc += s * w * illum;
        illum *= uDecay;
      }
      vec3 rays = acc / 24.0 * uIntensity * uTint * 3.0;
      // soft vignette keeps the frame painterly
      float d = distance(vUv, vec2(0.5));
      float vig = 1.0 - smoothstep(0.55, 0.95, d) * 0.35;
      gl_FragColor = vec4((base.rgb + rays) * vig, 1.0);
    }
  `,
};

export class PostFX {
  composer: EffectComposer;
  godRays: ShaderPass;

  constructor(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.PerspectiveCamera) {
    this.composer = new EffectComposer(renderer);
    this.composer.addPass(new RenderPass(scene, camera));
    this.godRays = new ShaderPass(GodRaysShader);
    this.composer.addPass(this.godRays);
    this.composer.addPass(new OutputPass());
  }

  setSize(w: number, h: number) {
    this.composer.setSize(w, h);
  }

  /** project the sun into screen space and set pass uniforms */
  updateSun(camera: THREE.PerspectiveCamera, sunWorldDir: THREE.Vector3, strength = 1) {
    const pos = new THREE.Vector3().copy(camera.position).addScaledVector(sunWorldDir, 800);
    pos.project(camera);
    const ndc = pos as THREE.Vector3;
    const behind = ndc.z > 1 || ndc.z < -1;
    const onScreen = Math.abs(ndc.x) < 1.3 && Math.abs(ndc.y) < 1.3 && !behind;
    const u = this.godRays.uniforms;
    (u.uSunPos.value as THREE.Vector2).set(ndc.x * 0.5 + 0.5, ndc.y * 0.5 + 0.5);
    u.uSunVisible.value = onScreen ? strength : 0;
    // rays fade as the sun leaves the frame
    if (onScreen) {
      const edge = 1 - Math.min(1, Math.max(Math.abs(ndc.x), Math.abs(ndc.y)) - 0.7);
      u.uSunVisible.value = strength * Math.max(0, edge);
    }
  }

  render(dt: number) {
    this.composer.render(dt);
  }
}

// Sky dome: procedural gradient, sun disc, FBM clouds, night stars,
// aurora curtains (voyage day 46) and storm darkening.
import * as THREE from 'three';

const VERT = /* glsl */ `
varying vec3 vDir;
void main() {
  vDir = position;
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  gl_Position = projectionMatrix * mv;
  gl_Position.z = gl_Position.w; // always far plane depth
}
`;

const FRAG = /* glsl */ `
precision highp float;
varying vec3 vDir;
uniform float uTime;
uniform vec3 uSunDir;
uniform float uAurora;   // 0..1
uniform float uStorm;    // 0..1
uniform float uNight;    // 0..1
uniform vec3 uZenith;
uniform vec3 uHorizon;

float hash12(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
float vnoise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash12(i), hash12(i + vec2(1, 0)), u.x),
             mix(hash12(i + vec2(0, 1)), hash12(i + vec2(1, 1)), u.x), u.y);
}
float fbm(vec2 p) {
  float s = 0.0, a = 0.5;
  for (int i = 0; i < 4; i++) { s += a * vnoise(p); p *= 2.07; a *= 0.5; }
  return s;
}

void main() {
  vec3 dir = normalize(vDir);
  float h = clamp(dir.y, -0.15, 1.0);

  // day gradient
  vec3 sky = mix(uHorizon, uZenith, pow(max(h, 0.0), 0.55));

  // night: darken + stars
  if (uNight > 0.001) {
    vec3 night = mix(vec3(0.05, 0.08, 0.16), vec3(0.01, 0.02, 0.05), max(h, 0.0));
    sky = mix(sky, night, uNight);
    vec2 sp = dir.xz / (abs(dir.y) + 0.35) * 40.0;
    float star = pow(hash12(floor(sp)), 55.0);
    float twinkle = 0.6 + 0.4 * sin(uTime * 2.0 + hash12(floor(sp)) * 40.0);
    sky += vec3(0.9, 0.95, 1.0) * star * twinkle * uNight * smoothstep(0.02, 0.2, dir.y) * 1.6;
  }

  // sun disc + warm halo (sets at night, hides in storm)
  float sd = max(dot(dir, uSunDir), 0.0);
  float disc = smoothstep(0.9993, 0.9997, sd);
  float halo = pow(sd, 220.0) * 0.55 + pow(sd, 8.0) * 0.18 * (1.0 - uStorm);
  vec3 sunCol = mix(vec3(1.0, 0.95, 0.85), vec3(1.0, 0.6, 0.3), uNight + uStorm * 0.3);
  float sunVis = (1.0 - uNight * 0.92) * (1.0 - uStorm * 0.55);
  sky += sunCol * (disc * 3.2 + halo) * sunVis;
  sky *= 1.0 - uStorm * 0.55;

  // clouds on a projected plane
  if (dir.y > 0.015) {
    vec2 cp = dir.xz / (dir.y + 0.12) * 0.9 + vec2(uTime * 0.008, uTime * 0.004);
    float c = fbm(cp * 1.4);
    float coverage = mix(0.32, 0.72, uStorm);
    float cl = smoothstep(coverage, coverage + 0.28, c);
    vec3 cloudBright = mix(vec3(1.0, 0.99, 0.96), vec3(0.32, 0.34, 0.38), uStorm);
    vec3 cloudDark = mix(vec3(0.75, 0.78, 0.86), vec3(0.16, 0.17, 0.2), uStorm);
    float lightSide = 0.5 + 0.5 * dot(normalize(dir + vec3(0.0, 0.35, 0.0)), uSunDir);
    vec3 cloud = mix(cloudDark, cloudBright, lightSide);
    cloud *= 1.0 - uNight * 0.82;
    float fade = smoothstep(0.015, 0.14, dir.y);
    sky = mix(sky, cloud, cl * fade * 0.92);
  }

  // aurora curtains
  if (uAurora > 0.001 && dir.y > 0.02) {
    float t = uTime * 0.13;
    vec2 ap = dir.xz / (dir.y + 0.4);
    float band = sin(ap.x * 1.4 + fbm(ap * 1.1 + t) * 4.0 + t * 2.0);
    band = smoothstep(0.05, 0.9, band);
    float band2 = sin(ap.x * 2.6 - fbm(ap * 1.7 - t) * 3.0 - t * 1.4);
    band2 = smoothstep(0.3, 0.95, band2);
    float heightFall = smoothstep(0.02, 0.3, dir.y) * (1.0 - smoothstep(0.55, 1.0, dir.y));
    vec3 aurora = mix(vec3(0.1, 0.9, 0.45), vec3(0.35, 0.5, 0.95), fbm(ap * 2.0 - t));
    sky += aurora * (band * 0.9 + band2 * 0.5) * heightFall * uAurora;
  }

  gl_FragColor = vec4(sky, 1.0);
}
`;

export class SkyDome {
  mesh: THREE.Mesh;
  material: THREE.ShaderMaterial;

  constructor() {
    this.material = new THREE.ShaderMaterial({
      vertexShader: VERT,
      fragmentShader: FRAG,
      side: THREE.BackSide,
      depthWrite: false,
      uniforms: {
        uTime: { value: 0 },
        uSunDir: { value: new THREE.Vector3(0.45, 0.55, 0.3).normalize() },
        uAurora: { value: 0 },
        uStorm: { value: 0 },
        uNight: { value: 0 },
        uZenith: { value: new THREE.Color(0x3a7bd5) },
        uHorizon: { value: new THREE.Color(0xbfd9f2) },
      },
    });
    this.mesh = new THREE.Mesh(new THREE.SphereGeometry(900, 32, 16), this.material);
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = -100;
  }

  setMood(o: { storm?: number; night?: number; aurora?: number; zenith?: number; horizon?: number; sunDir?: THREE.Vector3 }) {
    const u = this.material.uniforms;
    if (o.storm !== undefined) u.uStorm.value = o.storm;
    if (o.night !== undefined) u.uNight.value = o.night;
    if (o.aurora !== undefined) u.uAurora.value = o.aurora;
    if (o.zenith !== undefined) (u.uZenith.value as THREE.Color).set(o.zenith);
    if (o.horizon !== undefined) (u.uHorizon.value as THREE.Color).set(o.horizon);
    if (o.sunDir) u.uSunDir.value.copy(o.sunDir).normalize();
  }

  get sunWorldDir(): THREE.Vector3 {
    return this.material.uniforms.uSunDir.value as THREE.Vector3;
  }

  update(time: number, camPos: THREE.Vector3) {
    this.material.uniforms.uTime.value = time;
    this.mesh.position.copy(camPos);
  }
}

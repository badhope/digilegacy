import { createCylinderZ, createGroundQuad, createQuadXY, createRoundedBox, createTorusXY, type MeshData } from "./geometry";
import {
  chain,
  identity,
  lookAt,
  multiply,
  normalMatrix,
  perspective,
  rotationX,
  rotationY,
  rotationZ,
  scaling,
  translation,
  type Mat4,
} from "./math";
import { createScenePhysics, type HandoffPhysics, type SceneFrame } from "./physics";

const TEXTURE_FILES = {
  ceramicAlbedo: "/textures/ceramic-albedo.webp",
  ceramicNormal: "/textures/ceramic-normal.webp",
  ceramicRough: "/textures/ceramic-rough.webp",
  slateAlbedo: "/textures/slate-albedo.webp",
  slateNormal: "/textures/slate-normal.webp",
  slateRough: "/textures/slate-rough.webp",
  copperAlbedo: "/textures/copper-albedo.webp",
  copperNormal: "/textures/copper-normal.webp",
  copperRough: "/textures/copper-rough.webp",
  sageAlbedo: "/textures/sage-albedo.webp",
  sageNormal: "/textures/sage-normal.webp",
  sageRough: "/textures/sage-rough.webp",
  docAlbedo: "/textures/doc-albedo.webp",
  docNormal: "/textures/doc-normal.webp",
  docRough: "/textures/doc-rough.webp",
  environment: "/textures/dawn-pano.webp",
} as const;

type TextureName = keyof typeof TEXTURE_FILES;

interface Material {
  albedo: TextureName | "solidDark";
  normal: TextureName | "flatNormal" | "solidDark";
  rough: TextureName | "flatRough" | "solidDark";
  metalness: number;
  normalScale: number;
  roughnessScale: number;
  environmentIntensity: number;
  exposure: number;
  tint: [number, number, number];
}

const MATERIALS: Record<string, Material> = {
  ceramic: {
    albedo: "ceramicAlbedo",
    normal: "ceramicNormal",
    rough: "ceramicRough",
    metalness: 0.02,
    normalScale: 0.5,
    roughnessScale: 1,
    environmentIntensity: 0.6,
    exposure: 1.05,
    tint: [1.03, 1.01, 0.97],
  },
  slate: {
    albedo: "slateAlbedo",
    normal: "slateNormal",
    rough: "slateRough",
    metalness: 0.78,
    normalScale: 0.48,
    roughnessScale: 0.95,
    environmentIntensity: 1.1,
    exposure: 1.08,
    tint: [1.03, 1.05, 1.08],
  },
  copper: {
    albedo: "copperAlbedo",
    normal: "copperNormal",
    rough: "copperRough",
    metalness: 0.72,
    normalScale: 0.46,
    roughnessScale: 1,
    environmentIntensity: 1.08,
    exposure: 1.1,
    tint: [1.03, 1.0, 0.96],
  },
  sage: {
    albedo: "sageAlbedo",
    normal: "sageNormal",
    rough: "sageRough",
    metalness: 0,
    normalScale: 0.45,
    roughnessScale: 1,
    environmentIntensity: 0.34,
    exposure: 0.98,
    tint: [1.02, 1.02, 1.0],
  },
  doc: {
    albedo: "docAlbedo",
    normal: "docNormal",
    rough: "docRough",
    metalness: 0,
    normalScale: 0.32,
    roughnessScale: 1,
    environmentIntensity: 0.34,
    exposure: 1.02,
    tint: [1.02, 1.02, 1.0],
  },
  dark: {
    albedo: "solidDark",
    normal: "flatNormal",
    rough: "flatRough",
    metalness: 0.35,
    normalScale: 0,
    roughnessScale: 1.45,
    environmentIntensity: 0.4,
    exposure: 1,
    tint: [1, 1, 1],
  },
};

const PBR_VERTEX = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPosition;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUv;
uniform mat4 uModel;
uniform mat4 uViewProjection;
uniform mat3 uNormalMatrix;
out vec3 vWorldPosition;
out vec3 vNormal;
out vec2 vUv;
void main() {
  vec4 world = uModel * vec4(aPosition, 1.0);
  vWorldPosition = world.xyz;
  vNormal = normalize(uNormalMatrix * aNormal);
  vUv = aUv;
  gl_Position = uViewProjection * world;
}`;

const PBR_FRAGMENT = `#version 300 es
precision highp float;
in vec3 vWorldPosition;
in vec3 vNormal;
in vec2 vUv;
uniform sampler2D uAlbedoMap;
uniform sampler2D uNormalMap;
uniform sampler2D uRoughMap;
uniform sampler2D uEnvironment;
uniform vec3 uCameraPosition;
uniform vec3 uTint;
uniform float uMetalness;
uniform float uRoughnessScale;
uniform float uNormalScale;
uniform float uEnvironmentIntensity;
uniform float uExposure;
out vec4 outColor;
const float PI = 3.14159265359;
vec2 equirect(vec3 d) {
  return vec2(atan(d.z, d.x) / (2.0 * PI) + 0.5, 1.0 - acos(clamp(d.y, -1.0, 1.0)) / PI);
}
vec3 srgbToLinear(vec3 c) { return pow(c, vec3(2.2)); }
vec3 linearToSrgb(vec3 c) { return pow(max(c, vec3(0.0)), vec3(1.0 / 2.2)); }
float distributionGGX(float NdotH, float a) {
  float a2 = a * a;
  float d = NdotH * NdotH * (a2 - 1.0) + 1.0;
  return a2 / (PI * d * d + 1e-5);
}
float geometrySchlick(float NdotV, float k) { return NdotV / (NdotV * (1.0 - k) + k + 1e-5); }
vec3 fresnelSchlick(float cosTheta, vec3 F0) { return F0 + (vec3(1.0) - F0) * pow(1.0 - cosTheta, 5.0); }
vec3 directLight(vec3 N, vec3 V, vec3 L, vec3 radiance, vec3 albedo, float metalness, float roughness, vec3 F0) {
  vec3 H = normalize(V + L);
  float NdotL = max(dot(N, L), 0.0);
  if (NdotL <= 0.0) return vec3(0.0);
  float NdotV = max(dot(N, V), 0.001);
  float NdotH = max(dot(N, H), 0.0);
  float HdotV = max(dot(H, V), 0.0);
  float a = max(roughness * roughness, 0.045);
  float D = distributionGGX(NdotH, a);
  float k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
  float G = geometrySchlick(NdotV, k) * geometrySchlick(NdotL, k);
  vec3 F = fresnelSchlick(HdotV, F0);
  vec3 spec = (D * G * F) / (4.0 * NdotV * NdotL + 0.001);
  vec3 kd = (vec3(1.0) - F) * (1.0 - metalness);
  return (kd * albedo / PI + spec) * radiance * NdotL;
}
void main() {
  vec3 albedo = srgbToLinear(texture(uAlbedoMap, vUv).rgb) * uTint;
  vec3 mapN = texture(uNormalMap, vUv).xyz * 2.0 - 1.0;
  vec3 N = normalize(vNormal);
  vec3 dp1 = dFdx(vWorldPosition);
  vec3 dp2 = dFdy(vWorldPosition);
  vec2 duv1 = dFdx(vUv);
  vec2 duv2 = dFdy(vUv);
  vec3 T = normalize(dp1 * duv2.y - dp2 * duv1.y + vec3(1e-6));
  vec3 B = normalize(cross(N, T));
  T = normalize(cross(B, N));
  N = normalize(N + T * mapN.x * uNormalScale + B * mapN.y * uNormalScale);
  float roughness = clamp(texture(uRoughMap, vUv).r * uRoughnessScale, 0.12, 0.95);
  vec3 V = normalize(uCameraPosition - vWorldPosition);
  vec3 F0 = mix(vec3(0.04), albedo, uMetalness);
  vec3 Lo = directLight(N, V, normalize(vec3(-0.55, 0.85, 0.7)), vec3(1.52, 1.44, 1.31), albedo, uMetalness, roughness, F0);
  Lo += directLight(N, V, normalize(vec3(0.85, 0.25, 0.45)), vec3(0.4, 0.53, 0.68), albedo, uMetalness, roughness, F0);
  Lo += directLight(N, V, normalize(vec3(-0.2, 0.45, -0.85)), vec3(0.72, 0.66, 0.56), albedo, uMetalness, roughness, F0);
  float NdotV = max(dot(N, V), 0.0);
  vec3 R = reflect(-V, N);
  vec3 env = srgbToLinear(texture(uEnvironment, equirect(R)).rgb);
  vec3 envSoft = mix(env, vec3(0.64, 0.67, 0.67) * (0.5 + 0.5 * uMetalness), roughness * 0.5);
  vec3 Fenv = fresnelSchlick(NdotV, F0);
  vec3 ambientDiffuse = albedo * (1.0 - uMetalness) * vec3(0.33, 0.35, 0.35);
  ambientDiffuse += albedo * (1.0 - uMetalness) * vec3(0.16, 0.16, 0.15) * max(N.y * 0.5 + 0.5, 0.0);
  vec3 ambientSpec = Fenv * envSoft * uEnvironmentIntensity * (1.0 - roughness * 0.52);
  vec3 color = ambientDiffuse + ambientSpec + Lo * uExposure;
  color = color / (color + vec3(0.95)) * 1.64;
  outColor = vec4(linearToSrgb(color), 1.0);
}`;

const SHADOW_VERTEX = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPosition;
layout(location = 2) in vec2 aUv;
uniform mat4 uModel;
uniform mat4 uViewProjection;
out vec2 vUv;
void main() {
  vUv = aUv;
  gl_Position = uViewProjection * uModel * vec4(aPosition, 1.0);
}`;

const SHADOW_FRAGMENT = `#version 300 es
precision highp float;
in vec2 vUv;
uniform float uAlpha;
out vec4 outColor;
void main() {
  vec2 p = vUv * 2.0 - 1.0;
  float d = length(vec2(p.x, p.y * 1.35)) * 0.84;
  float alpha = (smoothstep(1.0, 0.05, d) * 0.42 + smoothstep(0.5, 0.0, d) * 0.22) * uAlpha;
  outColor = vec4(0.055, 0.08, 0.105, alpha);
}`;

const POINT_VERTEX = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPosition;
layout(location = 1) in float aSize;
layout(location = 2) in float aWarmth;
uniform mat4 uViewProjection;
uniform float uDpr;
out float vWarmth;
out float vAlpha;
void main() {
  vec4 clip = uViewProjection * vec4(aPosition, 1.0);
  gl_Position = clip;
  gl_PointSize = aSize * uDpr * (3.7 / max(clip.w, 0.5));
  vWarmth = aWarmth;
  vAlpha = clamp(1.25 / max(clip.w, 1.0), 0.25, 0.95);
}`;

const POINT_FRAGMENT = `#version 300 es
precision highp float;
in float vWarmth;
in float vAlpha;
out vec4 outColor;
void main() {
  float d = length(gl_PointCoord - vec2(0.5)) * 2.0;
  if (d > 1.0) discard;
  float soft = (1.0 - d) * (1.0 - d);
  vec3 warm = mix(vec3(0.96, 0.95, 0.9), vec3(0.82, 0.63, 0.47), vWarmth);
  outColor = vec4(warm, soft * vAlpha);
}`;

const RING_VERTEX = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPosition;
layout(location = 2) in vec2 aUv;
uniform mat4 uModel;
uniform mat4 uViewProjection;
out vec2 vUv;
void main() {
  vUv = aUv;
  gl_Position = uViewProjection * uModel * vec4(aPosition, 1.0);
}`;

const RING_FRAGMENT = `#version 300 es
precision highp float;
in vec2 vUv;
uniform vec3 uColor;
uniform float uAlpha;
out vec4 outColor;
void main() {
  float r = length(vUv * 2.0 - 1.0);
  float ring = smoothstep(0.72, 0.84, r) * smoothstep(0.99, 0.86, r);
  float inner = smoothstep(0.42, 0.5, r) * smoothstep(0.57, 0.5, r) * 0.45;
  outColor = vec4(uColor, (ring + inner) * uAlpha);
}`;

interface ProgramBundle {
  program: WebGLProgram;
  uniforms: Record<string, WebGLUniformLocation | null>;
}

interface UploadedMesh {
  vao: WebGLVertexArrayObject;
  buffer: WebGLBuffer;
  indexBuffer: WebGLBuffer;
  count: number;
}

interface MeshSet {
  box: UploadedMesh;
  belt: UploadedMesh;
  handle: UploadedMesh;
  card: UploadedMesh;
  tag: UploadedMesh;
  emblem: UploadedMesh;
  emblemRing: UploadedMesh;
  keyRing: UploadedMesh;
  keyShaft: UploadedMesh;
  keyTooth: UploadedMesh;
  keyhole: UploadedMesh;
  mount: UploadedMesh;
  shadow: UploadedMesh;
  pulseQuad: UploadedMesh;
  particleBuffer: WebGLBuffer;
  particleVao: WebGLVertexArrayObject;
  particleData: Float32Array;
}

function compileShader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader {
  const shader = gl.createShader(type);
  if (!shader) throw new Error("shader allocation failed");
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const info = gl.getShaderInfoLog(shader) || "unknown shader error";
    gl.deleteShader(shader);
    throw new Error(info);
  }
  return shader;
}

function createProgram(gl: WebGL2RenderingContext, vertexSource: string, fragmentSource: string, uniformNames: string[]): ProgramBundle {
  const vertex = compileShader(gl, gl.VERTEX_SHADER, vertexSource);
  const fragment = compileShader(gl, gl.FRAGMENT_SHADER, fragmentSource);
  const program = gl.createProgram();
  if (!program) throw new Error("program allocation failed");
  gl.attachShader(program, vertex);
  gl.attachShader(program, fragment);
  gl.linkProgram(program);
  gl.deleteShader(vertex);
  gl.deleteShader(fragment);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    const info = gl.getProgramInfoLog(program) || "unknown program error";
    gl.deleteProgram(program);
    throw new Error(info);
  }
  const uniforms: Record<string, WebGLUniformLocation | null> = {};
  for (const name of uniformNames) uniforms[name] = gl.getUniformLocation(program, name);
  return { program, uniforms };
}

function uploadMesh(gl: WebGL2RenderingContext, data: MeshData): UploadedMesh {
  const vao = gl.createVertexArray();
  const buffer = gl.createBuffer();
  const indexBuffer = gl.createBuffer();
  if (!vao || !buffer || !indexBuffer) throw new Error("mesh allocation failed");
  gl.bindVertexArray(vao);
  const interleaved = new Float32Array((data.positions.length / 3) * 8);
  for (let i = 0; i < data.positions.length / 3; i += 1) {
    interleaved[i * 8 + 0] = data.positions[i * 3];
    interleaved[i * 8 + 1] = data.positions[i * 3 + 1];
    interleaved[i * 8 + 2] = data.positions[i * 3 + 2];
    interleaved[i * 8 + 3] = data.normals[i * 3];
    interleaved[i * 8 + 4] = data.normals[i * 3 + 1];
    interleaved[i * 8 + 5] = data.normals[i * 3 + 2];
    interleaved[i * 8 + 6] = data.uvs[i * 2];
    interleaved[i * 8 + 7] = data.uvs[i * 2 + 1];
  }
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, interleaved, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 32, 0);
  gl.enableVertexAttribArray(1);
  gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 32, 12);
  gl.enableVertexAttribArray(2);
  gl.vertexAttribPointer(2, 2, gl.FLOAT, false, 32, 24);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, data.indices, gl.STATIC_DRAW);
  gl.bindVertexArray(null);
  return { vao, buffer, indexBuffer, count: data.indices.length };
}

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.decoding = "async";
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error(`texture failed: ${url}`));
    image.src = url;
  });
}

function createSolidTexture(gl: WebGL2RenderingContext, rgba: [number, number, number, number]): WebGLTexture {
  const texture = gl.createTexture();
  if (!texture) throw new Error("texture allocation failed");
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(rgba));
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  return texture;
}

function uploadTexture(gl: WebGL2RenderingContext, source: TexImageSource, flip: boolean): WebGLTexture {
  const texture = gl.createTexture();
  if (!texture) throw new Error("texture allocation failed");
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, flip ? 1 : 0);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
  gl.generateMipmap(gl.TEXTURE_2D);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  const ext = gl.getExtension("EXT_texture_filter_anisotropic");
  if (ext) gl.texParameterf(gl.TEXTURE_2D, ext.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(4, gl.getParameter(ext.MAX_TEXTURE_MAX_ANISOTROPY_EXT) as number));
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0);
  return texture;
}

export interface RendererHooks {
  onReady?: () => void;
  onFail?: (error: Error) => void;
}

export class HandoffSceneRenderer {
  private readonly canvas: HTMLCanvasElement;
  private readonly hooks: RendererHooks;
  private gl: WebGL2RenderingContext | null = null;
  private pbr: ProgramBundle | null = null;
  private shadow: ProgramBundle | null = null;
  private points: ProgramBundle | null = null;
  private rings: ProgramBundle | null = null;
  private textures: Map<string, WebGLTexture> = new Map();
  private meshes: MeshSet | null = null;
  private physics: HandoffPhysics = createScenePhysics(44);
  private raf = 0;
  private lastTime = 0;
  private running = false;
  private disposed = false;
  private width = 1;
  private height = 1;
  private dpr = 1;
  private slowFrames = 0;
  private frameAccumulator = 0;
  private frameCount = 0;
  private viewProjection: Mat4 = identity();
  private readonly cameraPosition: [number, number, number] = [0, 0.6, 4.72];

  constructor(canvas: HTMLCanvasElement, hooks: RendererHooks = {}) {
    this.canvas = canvas;
    this.hooks = hooks;
  }

  async init(): Promise<void> {
    const gl = this.canvas.getContext("webgl2", {
      alpha: true,
      antialias: true,
      powerPreference: "high-performance",
      premultipliedAlpha: false,
    });
    if (!gl) throw new Error("WebGL2 unavailable");
    this.gl = gl;
    this.pbr = createProgram(gl, PBR_VERTEX, PBR_FRAGMENT, [
      "uModel",
      "uViewProjection",
      "uNormalMatrix",
      "uAlbedoMap",
      "uNormalMap",
      "uRoughMap",
      "uEnvironment",
      "uCameraPosition",
      "uTint",
      "uMetalness",
      "uRoughnessScale",
      "uNormalScale",
      "uEnvironmentIntensity",
      "uExposure",
    ]);
    this.shadow = createProgram(gl, SHADOW_VERTEX, SHADOW_FRAGMENT, ["uModel", "uViewProjection", "uAlpha"]);
    this.points = createProgram(gl, POINT_VERTEX, POINT_FRAGMENT, ["uViewProjection", "uDpr"]);
    this.rings = createProgram(gl, RING_VERTEX, RING_FRAGMENT, ["uModel", "uViewProjection", "uColor", "uAlpha"]);

    const names = Object.keys(TEXTURE_FILES) as TextureName[];
    const images = await Promise.all(names.map((name) => loadImage(TEXTURE_FILES[name])));
    if (this.disposed) return;
    names.forEach((name, index) => {
      const texture = uploadTexture(gl, images[index], true);
      this.textures.set(name, texture);
    });
    this.textures.set("solidDark", createSolidTexture(gl, [18, 28, 40, 255]));
    this.textures.set("flatNormal", createSolidTexture(gl, [128, 128, 255, 255]));
    this.textures.set("flatRough", createSolidTexture(gl, [150, 150, 150, 255]));
    this.meshes = this.uploadMeshes(gl);
    this.resize(this.canvas.clientWidth || 260, this.canvas.clientHeight || 260);
    this.hooks.onReady?.();
  }

  private uploadMeshes(gl: WebGL2RenderingContext): MeshSet {
    const boxMesh = uploadMesh(gl, createRoundedBox(0.8, 0.45, 0.54, 0.14, 18));
    const cardMesh = uploadMesh(gl, createRoundedBox(0.27, 0.18, 0.016, 0.014, 8));
    const particleVao = gl.createVertexArray();
    const particleBuffer = gl.createBuffer();
    if (!particleVao || !particleBuffer) throw new Error("particle allocation failed");
    const particleData = new Float32Array(this.physics.particles.length * 5);
    gl.bindVertexArray(particleVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, particleBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, particleData.byteLength, gl.DYNAMIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 20, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 1, gl.FLOAT, false, 20, 12);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 1, gl.FLOAT, false, 20, 16);
    gl.bindVertexArray(null);
    return {
      box: boxMesh,
      belt: uploadMesh(gl, createRoundedBox(0.83, 0.085, 0.57, 0.07, 10)),
      handle: uploadMesh(gl, createTorusXY(0.27, 0.055, Math.PI, 44, 12)),
      card: cardMesh,
      tag: uploadMesh(gl, createRoundedBox(0.115, 0.16, 0.018, 0.016, 8)),
      emblem: uploadMesh(gl, createCylinderZ(0.175, 0.05, 40)),
      emblemRing: uploadMesh(gl, createTorusXY(0.18, 0.012, Math.PI * 2, 48, 8)),
      keyRing: uploadMesh(gl, createTorusXY(0.105, 0.028, Math.PI * 2, 40, 10)),
      keyShaft: uploadMesh(gl, createRoundedBox(0.026, 0.16, 0.022, 0.018, 6)),
      keyTooth: uploadMesh(gl, createRoundedBox(0.07, 0.032, 0.022, 0.013, 6)),
      keyhole: uploadMesh(gl, createRoundedBox(0.034, 0.082, 0.022, 0.012, 6)),
      mount: uploadMesh(gl, createRoundedBox(0.07, 0.055, 0.1, 0.03, 8)),
      shadow: uploadMesh(gl, createGroundQuad()),
      pulseQuad: uploadMesh(gl, createQuadXY()),
      particleBuffer,
      particleVao,
      particleData,
    };
  }

  resize(cssWidth: number, cssHeight: number): void {
    this.width = Math.max(1, Math.round(cssWidth));
    this.height = Math.max(1, Math.round(cssHeight));
    this.dpr = Math.min(window.devicePixelRatio || 1, this.slowFrames >= 2 ? 1.25 : 2);
    this.canvas.width = Math.round(this.width * this.dpr);
    this.canvas.height = Math.round(this.height * this.dpr);
    const aspect = this.width / this.height;
    const projection = perspective((32 * Math.PI) / 180, aspect, 0.1, 30);
    const view = lookAt(this.cameraPosition, [0, 0.02, 0], [0, 1, 0]);
    this.viewProjection = multiply(projection, view);
    if (this.gl) this.gl.viewport(0, 0, this.canvas.width, this.canvas.height);
  }

  setPointer(x: number, y: number, active: boolean): void {
    this.physics.setPointer(x, y, active);
  }

  startDrag(): void {
    this.physics.startDrag();
  }

  dragBy(dx: number, dy: number, dt: number): void {
    this.physics.dragBy(dx, dy, dt);
  }

  endDrag(): void {
    this.physics.endDrag();
  }

  pulse(): void {
    this.physics.pulse();
  }

  nudge(dx: number, dy: number): void {
    this.physics.yawVelocity += dx * 2.4;
    this.physics.pitchVelocity += dy * 1.8;
    this.physics.liftVelocity += 0.35;
  }

  start(): void {
    if (this.running || this.disposed) return;
    this.running = true;
    this.lastTime = 0;
    const loop = (now: number) => {
      if (!this.running || this.disposed) return;
      if (!this.lastTime) this.lastTime = now;
      const delta = (now - this.lastTime) / 1000;
      this.lastTime = now;
      this.physics.step(delta);
      this.draw(this.physics.frame(), delta);
      this.raf = window.requestAnimationFrame(loop);
    };
    this.raf = window.requestAnimationFrame(loop);
  }

  stop(): void {
    this.running = false;
    if (this.raf) window.cancelAnimationFrame(this.raf);
    this.raf = 0;
  }

  destroy(): void {
    this.stop();
    this.disposed = true;
    const gl = this.gl;
    if (!gl) return;
    if (this.meshes) {
      const meshes: UploadedMesh[] = [
        this.meshes.box,
        this.meshes.belt,
        this.meshes.handle,
        this.meshes.card,
        this.meshes.tag,
        this.meshes.emblem,
        this.meshes.emblemRing,
        this.meshes.keyRing,
        this.meshes.keyShaft,
        this.meshes.keyTooth,
        this.meshes.keyhole,
        this.meshes.mount,
        this.meshes.shadow,
        this.meshes.pulseQuad,
      ];
      for (const mesh of meshes) {
        gl.deleteVertexArray(mesh.vao);
        gl.deleteBuffer(mesh.buffer);
        gl.deleteBuffer(mesh.indexBuffer);
      }
      gl.deleteVertexArray(this.meshes.particleVao);
      gl.deleteBuffer(this.meshes.particleBuffer);
    }
    for (const texture of this.textures.values()) gl.deleteTexture(texture);
    for (const bundle of [this.pbr, this.shadow, this.points, this.rings]) {
      if (bundle) gl.deleteProgram(bundle.program);
    }
    this.textures.clear();
    this.meshes = null;
    this.pbr = null;
    this.shadow = null;
    this.points = null;
    this.rings = null;
  }

  private setModelUniforms(bundle: ProgramBundle, model: Mat4): void {
    const gl = this.gl!;
    gl.uniformMatrix4fv(bundle.uniforms.uModel, false, model);
    gl.uniformMatrix4fv(bundle.uniforms.uViewProjection, false, this.viewProjection);
  }

  private drawPbr(mesh: UploadedMesh, materialKey: string, model: Mat4): void {
    const gl = this.gl!;
    const pbr = this.pbr!;
    const material = MATERIALS[materialKey] || MATERIALS.ceramic;
    gl.useProgram(pbr.program);
    this.setModelUniforms(pbr, model);
    gl.uniformMatrix3fv(pbr.uniforms.uNormalMatrix, false, normalMatrix(model));
    const slots: Array<[string, string]> = [
      ["uAlbedoMap", material.albedo],
      ["uNormalMap", material.normal],
      ["uRoughMap", material.rough],
      ["uEnvironment", "environment"],
    ];
    slots.forEach(([uniform, key], unit) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, this.textures.get(key) || null);
      gl.uniform1i(pbr.uniforms[uniform], unit);
    });
    gl.uniform3fv(pbr.uniforms.uCameraPosition, this.cameraPosition);
    gl.uniform3fv(pbr.uniforms.uTint, material.tint);
    gl.uniform1f(pbr.uniforms.uMetalness, material.metalness);
    gl.uniform1f(pbr.uniforms.uRoughnessScale, material.roughnessScale);
    gl.uniform1f(pbr.uniforms.uNormalScale, material.normalScale);
    gl.uniform1f(pbr.uniforms.uEnvironmentIntensity, material.environmentIntensity);
    gl.uniform1f(pbr.uniforms.uExposure, material.exposure);
    gl.bindVertexArray(mesh.vao);
    gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_SHORT, 0);
  }

  private draw(frame: SceneFrame, delta: number): void {
    const gl = this.gl;
    const meshes = this.meshes;
    if (!gl || !meshes || !this.pbr || !this.shadow || !this.points || !this.rings) return;
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.disable(gl.CULL_FACE);

    // Ground contact shadow
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.depthMask(false);
    gl.useProgram(this.shadow.program);
    const shadowScale = 1 + frame.lift * 0.14;
    const shadowModel = chain(translation(0, -0.68, 0.02), scaling(2.35 * shadowScale, 1, 1.7 * shadowScale));
    this.setModelUniforms(this.shadow, shadowModel);
    gl.uniform1f(this.shadow.uniforms.uAlpha, 0.74 - frame.lift * 0.3);
    gl.bindVertexArray(meshes.shadow.vao);
    gl.drawElements(gl.TRIANGLES, meshes.shadow.count, gl.UNSIGNED_SHORT, 0);
    gl.depthMask(true);
    gl.disable(gl.BLEND);

    const bob = Math.sin(frame.time * 0.92) * 0.018;
    const root = chain(
      translation(0, -0.07 + frame.lift * 0.42 + bob, 0),
      rotationY(frame.yaw),
      rotationX(frame.pitch),
    );

    // Main ceramic handoff case + copper belt
    this.drawPbr(meshes.box, "ceramic", root);
    this.drawPbr(meshes.belt, "copper", chain(root, translation(0, -0.025, 0)));
    this.drawPbr(meshes.emblem, "slate", chain(root, translation(0, 0.12, 0.542)));
    this.drawPbr(meshes.emblemRing, "copper", chain(root, translation(0, 0.12, 0.573)));
    this.drawPbr(meshes.keyhole, "dark", chain(root, translation(0, 0.108, 0.585)));
    // handle & mounts
    this.drawPbr(meshes.handle, "slate", chain(root, translation(0, 0.455, 0)));
    this.drawPbr(meshes.mount, "slate", chain(root, translation(-0.27, 0.445, 0)));
    this.drawPbr(meshes.mount, "slate", chain(root, translation(0.27, 0.445, 0)));
    // buckle
    this.drawPbr(meshes.tag, "slate", chain(root, translation(0, -0.025, 0.58), scaling(1.45, 0.72, 1.3)));
    this.drawPbr(meshes.mount, "copper", chain(root, translation(0, -0.025, 0.604), rotationZ(Math.PI / 2), scaling(0.9, 0.55, 0.4)));
    // paper tag hanging on the upper-left corner
    const tagSway = Math.sin(frame.time * 1.1 + 0.7) * 0.08;
    this.drawPbr(
      meshes.tag,
      "sage",
      chain(root, translation(-0.56, 0.2, 0.34), rotationY(-0.34), rotationZ(0.2 + tagSway), scaling(0.95, 0.9, 1)),
    );
    this.drawPbr(meshes.emblemRing, "copper", chain(root, translation(-0.56, 0.335, 0.365), rotationY(-0.34), rotationZ(0.2), scaling(0.36, 0.36, 0.36)));

    // Key charm swinging beside the case
    const keySwing = Math.sin(frame.time * 1.35 + 0.4) * 0.1;
    const keyRoot = chain(
      root,
      translation(0.84, -0.2 + Math.sin(frame.time * 1.1) * 0.02, 0.46),
      rotationY(0.28),
      rotationZ(-0.36 + keySwing),
    );
    this.drawPbr(meshes.keyRing, "copper", keyRoot);
    this.drawPbr(meshes.keyShaft, "copper", chain(keyRoot, translation(0, -0.22, 0), scaling(0.9, 1.15, 1)));
    this.drawPbr(meshes.keyTooth, "copper", chain(keyRoot, translation(0.036, -0.32, 0), scaling(1, 1, 1)));
    this.drawPbr(meshes.keyTooth, "copper", chain(keyRoot, translation(0.026, -0.255, 0), scaling(0.74, 0.85, 1)));

    // Floating document cards orbit the case on damped springs.
    for (const card of frame.cards) {
      const angle = card.baseAngle + frame.time * card.speed + frame.lift * 0.28;
      const x = Math.cos(angle) * card.radiusX;
      const z = Math.sin(angle) * card.radiusZ;
      const swayY = Math.sin(frame.time * 0.72 + card.phase) * 0.026;
      const cardModel = chain(
        translation(x, card.y + swayY + frame.lift * 0.16, z),
        rotationY(-angle * 0.34 + Math.sin(frame.time * 0.5 + card.phase) * 0.26),
        rotationX(card.tilt + Math.sin(frame.time * 0.62 + card.phase) * 0.055),
        rotationZ(Math.sin(frame.time * 0.46 + card.phase * 0.7) * 0.085),
        scaling(card.scale, card.scale, card.scale),
      );
      this.drawPbr(meshes.card, "doc", cardModel);
    }

    // Expanding pulse rings from a tap/click/keyboard activation.
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE);
    gl.depthMask(false);
    gl.useProgram(this.rings!.program);
    for (const pulse of frame.pulses) {
      if (pulse.age < 0) continue;
      const t = Math.min(pulse.age / pulse.duration, 1);
      const radius = 0.72 + t * 2.25;
      const ringModel = chain(translation(0, 0.02, 0.84), scaling(radius, radius, 1));
      this.setModelUniforms(this.rings!, ringModel);
      gl.uniform3f(this.rings!.uniforms.uColor, 0.93, 0.72, 0.54);
      gl.uniform1f(this.rings!.uniforms.uAlpha, Math.pow(1 - t, 1.8) * 0.72);
      gl.bindVertexArray(meshes.pulseQuad.vao);
      gl.drawElements(gl.TRIANGLES, meshes.pulseQuad.count, gl.UNSIGNED_SHORT, 0);
    }

    // Dust motes with their own light simulation.
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    const data = meshes.particleData;
    frame.particles.forEach((particle, index) => {
      const offset = index * 5;
      data[offset] = particle.x;
      data[offset + 1] = particle.y;
      data[offset + 2] = particle.z;
      data[offset + 3] = particle.size * (0.72 + Math.sin(frame.time * 1.3 + particle.phase) * 0.28);
      data[offset + 4] = particle.warmth;
    });
    gl.useProgram(this.points!.program);
    gl.uniformMatrix4fv(this.points!.uniforms.uViewProjection, false, this.viewProjection);
    gl.uniform1f(this.points!.uniforms.uDpr, this.dpr);
    gl.bindVertexArray(meshes.particleVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, meshes.particleBuffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, data);
    gl.drawArrays(gl.POINTS, 0, frame.particles.length);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.bindVertexArray(null);

    // Adapt resolution once if averaged frames stay slow for two 1.4s windows.
    this.frameAccumulator += delta;
    this.frameCount += 1;
    if (this.frameAccumulator > 1.4) {
      const average = this.frameAccumulator / this.frameCount;
      this.frameAccumulator = 0;
      this.frameCount = 0;
      if (average > 0.032) this.slowFrames += 1;
      else this.slowFrames = Math.max(0, this.slowFrames - 1);
      if (this.slowFrames >= 2 && this.dpr > 1.25) this.resize(this.width, this.height);
    }
  }
}
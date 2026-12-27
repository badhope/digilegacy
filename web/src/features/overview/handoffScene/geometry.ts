export interface MeshData {
  positions: Float32Array;
  normals: Float32Array;
  uvs: Float32Array;
  indices: Uint16Array;
}

interface Builder {
  positions: number[];
  normals: number[];
  uvs: number[];
  indices: number[];
}

function createBuilder(): Builder {
  return { positions: [], normals: [], uvs: [], indices: [] };
}

function finish(builder: Builder): MeshData {
  return {
    positions: new Float32Array(builder.positions),
    normals: new Float32Array(builder.normals),
    uvs: new Float32Array(builder.uvs),
    indices: new Uint16Array(builder.indices),
  };
}

export function createRoundedBox(hx: number, hy: number, hz: number, radius: number, segments = 14): MeshData {
  const r = Math.min(radius, hx, hy, hz);
  const b = createBuilder();
  type Axis = [number, number, number];
  const faces: Array<{ n: Axis; u: Axis; v: Axis }> = [
    { n: [1, 0, 0], u: [0, 0, -1], v: [0, 1, 0] },
    { n: [-1, 0, 0], u: [0, 0, 1], v: [0, 1, 0] },
    { n: [0, 1, 0], u: [1, 0, 0], v: [0, 0, 1] },
    { n: [0, -1, 0], u: [1, 0, 0], v: [0, 0, -1] },
    { n: [0, 0, 1], u: [1, 0, 0], v: [0, 1, 0] },
    { n: [0, 0, -1], u: [-1, 0, 0], v: [0, 1, 0] },
  ];
  const half: Axis = [hx, hy, hz];
  for (const face of faces) {
    const base = b.positions.length / 3;
    for (let j = 0; j <= segments; j += 1) {
      for (let i = 0; i <= segments; i += 1) {
        const su = (i / segments) * 2 - 1;
        const sv = (j / segments) * 2 - 1;
        const p: Axis = [0, 0, 0];
        for (let k = 0; k < 3; k += 1) {
          p[k] = (face.n[k] + face.u[k] * su + face.v[k] * sv) * half[k];
        }
        const q: Axis = [
          Math.max(-(hx - r), Math.min(hx - r, p[0])),
          Math.max(-(hy - r), Math.min(hy - r, p[1])),
          Math.max(-(hz - r), Math.min(hz - r, p[2])),
        ];
        const dx = p[0] - q[0];
        const dy = p[1] - q[1];
        const dz = p[2] - q[2];
        const len = Math.hypot(dx, dy, dz);
        const normal: Axis = len > 1e-6 ? [dx / len, dy / len, dz / len] : [face.n[0], face.n[1], face.n[2]];
        const pos: Axis = len > 1e-6 ? [q[0] + normal[0] * r, q[1] + normal[1] * r, q[2] + normal[2] * r] : [p[0], p[1], p[2]];
        b.positions.push(pos[0], pos[1], pos[2]);
        b.normals.push(normal[0], normal[1], normal[2]);
        b.uvs.push(i / segments, j / segments);
      }
    }
    for (let j = 0; j < segments; j += 1) {
      for (let i = 0; i < segments; i += 1) {
        const a = base + j * (segments + 1) + i;
        const c = a + segments + 1;
        b.indices.push(a, c, a + 1, a + 1, c, c + 1);
      }
    }
  }
  return finish(b);
}

/** Cylinder whose height runs along +Z, centred at the origin (used for badges and discs). */
export function createCylinderZ(radius: number, depth: number, segments = 40): MeshData {
  const b = createBuilder();
  const half = depth / 2;
  // side wall
  for (let i = 0; i <= segments; i += 1) {
    const a = (i / segments) * Math.PI * 2;
    const cx = Math.cos(a);
    const sy = Math.sin(a);
    b.positions.push(cx * radius, sy * radius, half, cx * radius, sy * radius, -half);
    b.normals.push(cx, sy, 0, cx, sy, 0);
    b.uvs.push(i / segments, 1, i / segments, 0);
  }
  for (let i = 0; i < segments; i += 1) {
    const a = i * 2;
    b.indices.push(a, a + 1, a + 2, a + 2, a + 1, a + 3);
  }
  // front & back caps
  for (const dir of [1, -1]) {
    const center = b.positions.length / 3;
    b.positions.push(0, 0, half * dir);
    b.normals.push(0, 0, dir);
    b.uvs.push(0.5, 0.5);
    for (let i = 0; i <= segments; i += 1) {
      const a = (i / segments) * Math.PI * 2;
      const cx = Math.cos(a);
      const sy = Math.sin(a);
      b.positions.push(cx * radius, sy * radius, half * dir);
      b.normals.push(0, 0, dir);
      b.uvs.push(cx * 0.5 + 0.5, sy * 0.5 + 0.5);
    }
    for (let i = 0; i < segments; i += 1) {
      if (dir > 0) b.indices.push(center, center + 1 + i, center + 2 + i);
      else b.indices.push(center, center + 2 + i, center + 1 + i);
    }
  }
  return finish(b);
}

/** Torus in the XY plane, arc from 0 to `arc` (0 rad points to +X). */
export function createTorusXY(radius: number, tube: number, arc = Math.PI * 2, segU = 56, segV = 14): MeshData {
  const b = createBuilder();
  for (let i = 0; i <= segU; i += 1) {
    const u = (i / segU) * arc;
    const cu = Math.cos(u);
    const su = Math.sin(u);
    for (let j = 0; j <= segV; j += 1) {
      const v = (j / segV) * Math.PI * 2;
      const cv = Math.cos(v);
      const sv = Math.sin(v);
      const rr = radius + tube * cv;
      b.positions.push(rr * cu, rr * su, tube * sv);
      b.normals.push(cv * cu, cv * su, sv);
      b.uvs.push(i / segU, j / segV);
    }
  }
  for (let i = 0; i < segU; i += 1) {
    for (let j = 0; j < segV; j += 1) {
      const a = i * (segV + 1) + j;
      const c = a + segV + 1;
      b.indices.push(a, c, a + 1, a + 1, c, c + 1);
    }
  }
  return finish(b);
}

/** Full torus in the XZ plane (used for ring accents lying flat). */
export function createTorusXZ(radius: number, tube: number, segU = 56, segV = 12): MeshData {
  const b = createBuilder();
  for (let i = 0; i <= segU; i += 1) {
    const u = (i / segU) * Math.PI * 2;
    const cu = Math.cos(u);
    const su = Math.sin(u);
    for (let j = 0; j <= segV; j += 1) {
      const v = (j / segV) * Math.PI * 2;
      const cv = Math.cos(v);
      const sv = Math.sin(v);
      const rr = radius + tube * cv;
      b.positions.push(rr * cu, tube * sv, rr * su);
      b.normals.push(cv * cu, sv, cv * su);
      b.uvs.push(i / segU, j / segV);
    }
  }
  for (let i = 0; i < segU; i += 1) {
    for (let j = 0; j < segV; j += 1) {
      const a = i * (segV + 1) + j;
      const c = a + segV + 1;
      b.indices.push(a, c, a + 1, a + 1, c, c + 1);
    }
  }
  return finish(b);
}

/** Billboard quad in the XY plane, x/y in [-1, 1], uv in [0, 1]. */
export function createQuadXY(): MeshData {
  return {
    positions: new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]),
    normals: new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]),
    uvs: new Float32Array([0, 0, 1, 0, 1, 1, 0, 1]),
    indices: new Uint16Array([0, 1, 2, 0, 2, 3]),
  };
}

/** Ground plane in XZ; uv spans [0, 1]. */
export function createGroundQuad(): MeshData {
  return {
    positions: new Float32Array([-1, 0, -1, 1, 0, -1, 1, 0, 1, -1, 0, 1]),
    normals: new Float32Array([0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0]),
    uvs: new Float32Array([0, 0, 1, 0, 1, 1, 0, 1]),
    indices: new Uint16Array([0, 1, 2, 0, 2, 3]),
  };
}
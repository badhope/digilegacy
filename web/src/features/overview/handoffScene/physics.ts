export interface ScenePointer {
  x: number;
  y: number;
  active: boolean;
  dragging: boolean;
}

export interface CardPhysics {
  baseAngle: number;
  radiusX: number;
  radiusZ: number;
  baseY: number;
  y: number;
  yVelocity: number;
  phase: number;
  speed: number;
  scale: number;
  tilt: number;
}

export interface ParticlePhysics {
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  size: number;
  warmth: number;
  phase: number;
}

export interface PulsePhysics {
  age: number;
  duration: number;
}

export interface SceneFrame {
  time: number;
  yaw: number;
  pitch: number;
  lift: number;
  pointer: ScenePointer;
  cards: CardPhysics[];
  particles: ParticlePhysics[];
  pulses: PulsePhysics[];
}

const PULSE_DURATION = 1.15;

function createRandom(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 0x100000000;
  };
}

export function createScenePhysics(particleCount = 42, seed = 0x54c0ffee): HandoffPhysics {
  return new HandoffPhysics(particleCount, seed);
}

export class HandoffPhysics {
  time = 0;
  yaw = -0.24;
  yawVelocity = 0;
  pitch = 0.08;
  pitchVelocity = 0;
  lift = 0;
  liftVelocity = 0;
  pointer: ScenePointer = { x: 0, y: 0, active: false, dragging: false };
  readonly cards: CardPhysics[];
  readonly particles: ParticlePhysics[] = [];
  readonly pulses: PulsePhysics[] = [];
  private readonly random: () => number;
  private dragYaw = 0;
  private dragPitch = 0;

  constructor(particleCount: number, seed: number) {
    this.random = createRandom(seed);
    this.cards = [
      { baseAngle: 2.52, radiusX: 1.04, radiusZ: 0.72, baseY: 0.36, y: 0.36, yVelocity: 0, phase: 0.2, speed: 0.16, scale: 1, tilt: -0.18 },
      { baseAngle: 0.62, radiusX: 1.02, radiusZ: 0.68, baseY: 0.3, y: 0.3, yVelocity: 0, phase: 1.9, speed: 0.18, scale: 0.94, tilt: 0.2 },
      { baseAngle: 2.86, radiusX: 1.08, radiusZ: 0.7, baseY: -0.3, y: -0.3, yVelocity: 0, phase: 3.4, speed: 0.14, scale: 0.98, tilt: 0.12 },
      { baseAngle: 0.26, radiusX: 1.06, radiusZ: 0.72, baseY: -0.36, y: -0.36, yVelocity: 0, phase: 4.7, speed: 0.17, scale: 1.02, tilt: -0.16 },
      { baseAngle: -1.32, radiusX: 0.84, radiusZ: 0.58, baseY: 0.56, y: 0.56, yVelocity: 0, phase: 5.5, speed: 0.12, scale: 0.82, tilt: 0.08 },
    ];
    for (let i = 0; i < particleCount; i += 1) {
      this.particles.push({
        x: (this.random() - 0.5) * 3.1,
        y: (this.random() - 0.5) * 1.8 + 0.14,
        z: -0.7 + this.random() * 1.7,
        vx: (this.random() - 0.5) * 0.05,
        vy: 0.015 + this.random() * 0.045,
        vz: (this.random() - 0.5) * 0.04,
        size: 1.2 + this.random() * 2.1,
        warmth: this.random(),
        phase: this.random() * Math.PI * 2,
      });
    }
  }

  setPointer(x: number, y: number, active: boolean) {
    this.pointer.x = Math.max(-1, Math.min(1, x));
    this.pointer.y = Math.max(-1, Math.min(1, y));
    this.pointer.active = active;
  }

  startDrag() {
    this.pointer.dragging = true;
    this.dragYaw = this.yaw;
    this.dragPitch = this.pitch;
  }

  dragBy(dx: number, dy: number, dt: number) {
    const safeDt = Math.max(dt, 0.004);
    this.dragYaw += dx * 0.0115;
    this.dragPitch = Math.max(-0.44, Math.min(0.44, this.dragPitch + dy * 0.007));
    this.yawVelocity = (dx * 0.0115) / safeDt * 0.55;
    this.pitchVelocity = (dy * 0.007) / safeDt * 0.5;
  }

  endDrag() {
    this.pointer.dragging = false;
  }

  pulse() {
    this.liftVelocity += 0.96;
    this.yawVelocity += 0.82;
    this.cards.forEach((card, index) => {
      card.yVelocity += 0.42 + (index % 3) * 0.12;
    });
    this.pulses.push({ age: 0, duration: PULSE_DURATION });
    this.pulses.push({ age: -0.13, duration: PULSE_DURATION * 0.9 });
    if (this.pulses.length > 6) this.pulses.splice(0, this.pulses.length - 6);
  }

  step(rawDt: number, pointer?: ScenePointer): SceneFrame {
    const dt = Math.min(Math.max(rawDt, 0.001), 0.05);
    this.time += dt;
    if (pointer) {
      this.pointer = { ...pointer, dragging: this.pointer.dragging };
    }
    const pointerX = this.pointer.active ? this.pointer.x : 0;
    const pointerY = this.pointer.active ? this.pointer.y : 0;

    // Yaw + pitch: damped spring, pointer parallax, inertia after dragging.
    const autoYaw = Math.sin(this.time * 0.24) * 0.16 + pointerX * 0.34;
    const targetYaw = this.pointer.dragging ? this.dragYaw : autoYaw;
    this.yawVelocity += (targetYaw - this.yaw) * (this.pointer.dragging ? 30 : 16) * dt;
    this.yawVelocity *= Math.exp(-dt * (this.pointer.dragging ? 4.2 : 5.2));
    this.yaw += this.yawVelocity * dt;
    const targetPitch = this.pointer.dragging ? this.dragPitch : pointerY * 0.2 + 0.04;
    this.pitchVelocity += (targetPitch - this.pitch) * (this.pointer.dragging ? 30 : 18) * dt;
    this.pitchVelocity *= Math.exp(-dt * 5.4);
    this.pitch = Math.max(-0.46, Math.min(0.46, this.pitch + this.pitchVelocity * dt));

    // Vertical spring for the whole handoff case.
    this.liftVelocity += -this.lift * 42 * dt;
    this.liftVelocity *= Math.exp(-dt * 6.6);
    this.lift += this.liftVelocity * dt;

    // Floating cards orbit slowly and bob on their own springs.
    for (const card of this.cards) {
      card.yVelocity += (card.baseY - card.y) * 17 * dt;
      card.yVelocity += -card.yVelocity * 3.6 * dt + (this.pointer.active ? -pointerX * 0.2 * card.scale * dt : 0);
      card.y += card.yVelocity * dt;
    }

    // Dust: gentle lift, pointer repulsion, radial kick from a pulse, wrap at bounds.
    const px = pointerX * 1.25;
    const py = pointerY * 0.86;
    for (const particle of this.particles) {
      particle.phase += dt;
      particle.x += particle.vx * dt;
      particle.y += particle.vy * dt;
      particle.z += particle.vz * dt;
      if (this.pointer.active && !this.pointer.dragging) {
        const dx = particle.x - px;
        const dy = particle.y - py;
        const dist = Math.hypot(dx, dy, particle.z * 0.4);
        if (dist < 0.48 && dist > 0.001) {
          const force = (0.48 - dist) * 1.7 * dt;
          particle.vx += (dx / dist) * force;
          particle.vy += (dy / dist) * force;
        }
      }
      for (const pulse of this.pulses) {
        if (pulse.age > 0 && pulse.age < 0.55) {
          const dx = particle.x;
          const dy = particle.y;
          const dist = Math.hypot(dx, dy) + 0.18;
          const push = (1 - pulse.age / 0.55) * 0.55 * dt / dist;
          particle.vx += dx * push;
          particle.vy += dy * push;
        }
      }
      particle.vx *= Math.exp(-dt * 0.8);
      particle.vz *= Math.exp(-dt * 0.8);
      if (particle.y > 1.15) {
        particle.y = -0.95;
        particle.x = (this.random() - 0.5) * 3.1;
        particle.vy = 0.015 + this.random() * 0.04;
      }
      if (particle.x > 1.75) particle.x = -1.75;
      if (particle.x < -1.75) particle.x = 1.75;
      if (particle.z > 1.1) particle.z = -0.7;
      if (particle.z < -0.8) particle.z = 1.05;
    }

    for (let i = this.pulses.length - 1; i >= 0; i -= 1) {
      this.pulses[i].age += dt;
      if (this.pulses[i].age > this.pulses[i].duration) this.pulses.splice(i, 1);
    }
    return this.frame();
  }

  frame(): SceneFrame {
    return {
      time: this.time,
      yaw: this.yaw,
      pitch: this.pitch,
      lift: this.lift,
      pointer: this.pointer,
      cards: this.cards,
      particles: this.particles,
      pulses: this.pulses,
    };
  }
}
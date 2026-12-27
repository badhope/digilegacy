import { describe, expect, it } from "vitest";
import { clamp, lookAt, multiply, normalMatrix, perspective, rotationY, translation } from "./math";
import { createScenePhysics } from "./physics";

describe("handoff scene math", () => {
  it("builds a finite view-projection matrix and orthonormal normal matrix", () => {
    const projection = perspective(Math.PI / 4, 1, 0.1, 30);
    const view = lookAt([0, 0.6, 4.7], [0, 0, 0], [0, 1, 0]);
    const vp = multiply(projection, view);
    expect([...vp].every(Number.isFinite)).toBe(true);
    expect(projection[11]).toBeCloseTo(-1, 5);
    expect(view[15]).toBeCloseTo(1, 5);
    const normal = normalMatrix(multiply(translation(1, 2, 3), rotationY(0.7)));
    const xLen = Math.hypot(normal[0], normal[1], normal[2]);
    const yLen = Math.hypot(normal[3], normal[4], normal[5]);
    const zLen = Math.hypot(normal[6], normal[7], normal[8]);
    expect(xLen).toBeCloseTo(1, 5);
    expect(yLen).toBeCloseTo(1, 5);
    expect(zLen).toBeCloseTo(1, 5);
    expect(clamp(4, -1, 1)).toBe(1);
  });
});

describe("handoff scene physics", () => {
  it("is deterministic for a seed and varies with another seed", () => {
    const a = createScenePhysics(12, 42);
    const b = createScenePhysics(12, 42);
    const c = createScenePhysics(12, 43);
    expect(a.frame().particles.map((p) => p.x)).toEqual(b.frame().particles.map((p) => p.x));
    expect(a.frame().particles.map((p) => p.x)).not.toEqual(c.frame().particles.map((p) => p.x));
    expect(a.frame().cards).toHaveLength(5);
  });

  it("answers a pulse with a damped lift, card bounce and expanding rings that later expire", () => {
    const physics = createScenePhysics(16, 7);
    physics.pulse();
    expect(physics.frame().pulses.length).toBeGreaterThanOrEqual(2);
    let peakLift = 0;
    let cardJolt = 0;
    for (let i = 0; i < 90; i += 1) {
      const frame = physics.step(1 / 60);
      peakLift = Math.max(peakLift, frame.lift);
      cardJolt = Math.max(cardJolt, Math.abs(frame.cards[0].yVelocity));
    }
    expect(peakLift).toBeGreaterThan(0.06);
    expect(cardJolt).toBeGreaterThan(0.2);
    for (let i = 0; i < 140; i += 1) physics.step(1 / 60);
    const rest = physics.frame();
    expect(rest.pulses).toHaveLength(0);
    expect(Math.abs(rest.lift)).toBeLessThan(0.03);
  });

  it("turns pointer movement into a spring-damped yaw and keeps particles bounded", () => {
    const physics = createScenePhysics(24, 9);
    const startYaw = physics.yaw;
    let frame = physics.frame();
    for (let i = 0; i < 120; i += 1) {
      frame = physics.step(1 / 60, { x: 0.9, y: -0.5, active: true, dragging: false });
    }
    expect(frame.yaw).toBeGreaterThan(startYaw + 0.12);
    for (const particle of frame.particles) {
      expect(Number.isFinite(particle.x)).toBe(true);
      expect(particle.x).toBeGreaterThanOrEqual(-1.8);
      expect(particle.x).toBeLessThanOrEqual(1.8);
      expect(particle.y).toBeLessThan(1.2);
      expect(particle.y).toBeGreaterThan(-1);
    }
  });

  it("drags with inertia and returns toward its resting pose after release", () => {
    const physics = createScenePhysics(8, 3);
    physics.startDrag();
    physics.dragBy(80, -10, 0.016);
    physics.endDrag();
    const releasedYaw = physics.yaw;
    expect(Math.abs(physics.yawVelocity)).toBeGreaterThan(0.5);
    let frame = physics.frame();
    for (let i = 0; i < 70; i += 1) frame = physics.step(1 / 60);
    expect(frame.yaw).not.toBe(releasedYaw);
    expect(Math.abs(physics.yawVelocity)).toBeLessThan(2);
  });
});
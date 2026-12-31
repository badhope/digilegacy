<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useReducedMotion } from "@/shared/useReducedMotion";

interface Mote {
  x: number;
  y: number;
  baseX: number;
  baseY: number;
  vx: number;
  vy: number;
  size: number;
  alpha: number;
  tone: number;
  phase: number;
}

const root = ref<HTMLDivElement | null>(null);
const canvas = ref<HTMLCanvasElement | null>(null);
let context: CanvasRenderingContext2D | null = null;
let frame = 0;
let last = 0;
let time = 0;
let width = 0;
let height = 0;
let dpr = 1;
let running = false;
let disposed = false;
let reduced = false;
let liveBound = false;
let resizeObserver: ResizeObserver | null = null;
let motes: Mote[] = [];
const pointer = { x: 0, y: 0, active: false };
const parallax = { x: 0, y: 0, vx: 0, vy: 0 };

function seedMotes(count: number) {
  const next: Mote[] = [];
  for (let i = 0; i < count; i += 1) {
    const baseX = (i * 0.61803398875 + 0.13) % 1;
    const baseY = (i * 0.38196601125 + 0.27) % 1;
    next.push({
      x: baseX,
      y: baseY,
      baseX,
      baseY,
      vx: (i % 2 === 0 ? 1 : -1) * (0.004 + (i % 5) * 0.001),
      vy: -0.006 - (i % 4) * 0.0015,
      size: 1.4 + (i % 5) * 0.55,
      alpha: 0.15 + (i % 4) * 0.06,
      tone: i % 3,
      phase: i * 0.7,
    });
  }
  motes = next;
}

function resize() {
  const el = canvas.value;
  if (!el) return;
  const ratio = window.devicePixelRatio || 1;
  dpr = Math.min(ratio, 1.5);
  width = window.innerWidth;
  height = window.innerHeight;
  el.width = Math.max(1, Math.round(width * dpr));
  el.height = Math.max(1, Math.round(height * dpr));
  const count = width < 700 ? 15 : width < 1200 ? 22 : 28;
  if (motes.length !== count) seedMotes(count);
  if (context) context.setTransform(dpr, 0, 0, dpr, 0, 0);
}

function onPointerMove(event: PointerEvent) {
  if (reduced) return;
  pointer.x = (event.clientX / Math.max(width, 1)) * 2 - 1;
  pointer.y = (event.clientY / Math.max(height, 1)) * 2 - 1;
  pointer.active = true;
}

function onPointerLeave() {
  pointer.active = false;
}

function paint() {
  const ctx = context;
  if (!ctx) return;
  ctx.clearRect(0, 0, width, height);
  const isDark = document.documentElement.dataset.theme === "dark";
  const colorA = isDark ? "rgba(156, 186, 172," : "rgba(78, 104, 126,";
  const colorB = isDark ? "rgba(220, 184, 144," : "rgba(125, 101, 71,";
  const px = pointer.active ? pointer.x : 0;
  const py = pointer.active ? pointer.y : 0;

  for (let i = 0; i < motes.length; i += 1) {
    const mote = motes[i];
    const x = mote.x * width;
    const y = mote.y * height;
    const alpha = mote.alpha * (0.62 + Math.sin(time * 0.7 + mote.phase) * 0.32);
    ctx.beginPath();
    ctx.arc(x, y, mote.size, 0, Math.PI * 2);
    ctx.fillStyle = `${mote.tone === 1 ? colorB : colorA}${alpha.toFixed(3)})`;
    ctx.fill();

    // A faint constellation line links nearby motes; it breathes instead of flickering.
    for (let j = i + 1; j < motes.length; j += 1) {
      const other = motes[j];
      const ox = other.x * width;
      const oy = other.y * height;
      const dx = ox - x;
      const dy = oy - y;
      const dist = Math.hypot(dx, dy);
      const linkRadius = width < 700 ? 110 : 156;
      if (dist > 8 && dist < linkRadius) {
        const strength = (1 - dist / linkRadius) * 0.13;
        ctx.strokeStyle = `${colorA}${strength.toFixed(3)})`;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(x, y);
        ctx.lineTo(ox, oy);
        ctx.stroke();
      }
    }
  }

  // Three slow handoff arcs with a travelling pulse, echoing paper being passed on.
  const arcs = [
    { y: height * 0.22, sway: 0.07, speed: 0.018, tone: colorA },
    { y: height * 0.62, sway: -0.085, speed: 0.013, tone: colorB },
    { y: height * 0.84, sway: 0.05, speed: 0.017, tone: colorA },
  ];
  arcs.forEach((arc, index) => {
    const startX = -width * 0.12;
    const endX = width * 1.12;
    const controlOneX = width * 0.3;
    const controlTwoX = width * 0.7;
    const c1y = arc.y - height * arc.sway + py * 10;
    const c2y = arc.y + height * arc.sway + py * 10;
    ctx.strokeStyle = `${arc.tone}0.085)`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(startX, arc.y);
    ctx.bezierCurveTo(controlOneX, c1y, controlTwoX, c2y, endX, arc.y);
    ctx.stroke();
    const t = (time * arc.speed + index * 0.31) % 1;
    const u = 1 - t;
    const x = u * u * u * startX + 3 * u * u * t * controlOneX + 3 * u * t * t * controlTwoX + t * t * t * endX;
    const y = u * u * u * arc.y + 3 * u * u * t * c1y + 3 * u * t * t * c2y + t * t * t * arc.y;
    ctx.fillStyle = `${arc.tone}0.36)`;
    ctx.beginPath();
    ctx.arc(x + px * 14, y, 2.2 + (index % 2) * 0.6, 0, Math.PI * 2);
    ctx.fill();
  });
}

function step(dt: number) {
  time += dt;
  // Camera parallax uses a damped spring so the background trails the pointer softly.
  const targetX = pointer.active ? pointer.x : 0;
  const targetY = pointer.active ? pointer.y : 0;
  parallax.vx += (targetX - parallax.x) * 11 * dt;
  parallax.vy += (targetY - parallax.y) * 11 * dt;
  parallax.vx *= Math.exp(-dt * 5.5);
  parallax.vy *= Math.exp(-dt * 5.5);
  parallax.x += parallax.vx * dt;
  parallax.y += parallax.vy * dt;
  root.value?.style.setProperty("--px", parallax.x.toFixed(3));
  root.value?.style.setProperty("--py", parallax.y.toFixed(3));

  const px = pointer.active ? pointer.x * width * 0.5 + width * 0.5 : -9999;
  const py = pointer.active ? pointer.y * height * 0.5 + height * 0.5 : -9999;
  for (const mote of motes) {
    mote.x += mote.vx * dt;
    mote.y += mote.vy * dt;
    // Soft spring back toward the seeded lane so the field never drifts away.
    mote.vx += (mote.baseX - mote.x) * 0.04 * dt;
    mote.vy += (Math.sin(time * 0.08 + mote.phase) * 0.03 + mote.baseY - mote.y) * 0.018 * dt;
    if (pointer.active) {
      const dx = mote.x * width - px;
      const dy = mote.y * height - py;
      const dist = Math.hypot(dx, dy);
      if (dist > 1 && dist < 130) {
        const push = ((130 - dist) / 130) * 0.42 * dt;
        mote.vx += (dx / dist) * push;
        mote.vy += (dy / dist) * push;
      }
    }
    if (mote.x > 1.05) mote.x = -0.05;
    if (mote.x < -0.05) mote.x = 1.05;
    if (mote.y < -0.06) mote.y = 1.04;
    if (mote.y > 1.06) mote.y = -0.04;
  }
  paint();
}

function loop(now: number) {
  if (!running || disposed) return;
  if (!last) last = now;
  const dt = Math.min(Math.max((now - last) / 1000, 0.001), 0.05);
  last = now;
  step(dt);
  frame = window.requestAnimationFrame(loop);
}

function syncPlayback() {
  if (reduced || disposed) return;
  const shouldRun = document.visibilityState !== "hidden";
  if (shouldRun && !running) {
    running = true;
    last = 0;
    frame = window.requestAnimationFrame(loop);
  } else if (!shouldRun && running) {
    running = false;
    window.cancelAnimationFrame(frame);
  }
}

const reducedMotion = useReducedMotion();

function bindLive() {
  if (liveBound) return;
  liveBound = true;
  window.addEventListener("resize", resize, { passive: true });
  window.addEventListener("pointermove", onPointerMove, { passive: true });
  document.addEventListener("pointerleave", onPointerLeave);
  document.addEventListener("visibilitychange", syncPlayback);
  if (typeof ResizeObserver !== "undefined") {
    resizeObserver = new ResizeObserver(resize);
    resizeObserver.observe(document.documentElement);
  }
}

function applyReduced(next: boolean) {
  const el = canvas.value;
  reduced = next;
  if (!el) return;
  if (next) {
    running = false;
    window.cancelAnimationFrame(frame);
    el.classList.add("is-static");
    return;
  }
  if (!context) return;
  el.classList.remove("is-static");
  bindLive();
  resize();
  paint();
  syncPlayback();
}

onMounted(() => {
  const el = canvas.value;
  if (!el) return;
  reduced = reducedMotion.value;
  try {
    context = el.getContext("2d", { alpha: true });
  } catch {
    context = null;
  }
  resize();
  seedMotes(width < 700 ? 15 : width < 1200 ? 22 : 28);
  if (context) paint();
  if (!context || reduced) {
    el.classList.add("is-static");
    return;
  }
  bindLive();
  syncPlayback();
});

// Follow OS-level prefers-reduced-motion changes for the lifetime of the backdrop.
watch(reducedMotion, (next) => {
  applyReduced(next);
});

onBeforeUnmount(() => {
  disposed = true;
  running = false;
  window.cancelAnimationFrame(frame);
  window.removeEventListener("resize", resize);
  window.removeEventListener("pointermove", onPointerMove);
  document.removeEventListener("pointerleave", onPointerLeave);
  document.removeEventListener("visibilitychange", syncPlayback);
  resizeObserver?.disconnect();
});
</script>

<template>
  <div ref="root" class="ambient" aria-hidden="true" :data-ambient="reducedMotion ? 'static' : 'live'">
    <div class="ambient-photo" />
    <div class="ambient-orb ambient-orb-a" />
    <div class="ambient-orb ambient-orb-b" />
    <div class="ambient-orb ambient-orb-c" />
    <canvas ref="canvas" class="ambient-canvas" />
    <div class="ambient-veil" />
  </div>
</template>

<style scoped>
.ambient {
  position: fixed;
  inset: 0;
  z-index: 0;
  overflow: hidden;
  pointer-events: none;
  background: var(--bg);
  --px: 0;
  --py: 0;
}

.ambient-photo {
  position: absolute;
  inset: -4%;
  background: url("/textures/dawn-pano.webp") center 38% / cover no-repeat;
  opacity: 0.34;
  filter: saturate(0.72) blur(0.5px);
  transform: translate3d(calc(var(--px) * -12px), calc(var(--py) * -8px), 0) scale(1.05);
  animation: ambient-drift 34s ease-in-out infinite alternate;
  will-change: transform;
}

.ambient-orb {
  position: absolute;
  border-radius: 999px;
  filter: blur(16px);
  opacity: 0.5;
  will-change: transform;
}

.ambient-orb-a {
  top: -14vh;
  right: -8vw;
  width: min(52vw, 720px);
  aspect-ratio: 1;
  background: radial-gradient(closest-side, color-mix(in srgb, var(--accent) 20%, transparent), transparent 72%);
  transform: translate3d(calc(var(--px) * -26px), calc(var(--py) * -18px), 0);
  animation: ambient-float-a 22s ease-in-out infinite alternate;
}

.ambient-orb-b {
  bottom: -20vh;
  left: -10vw;
  width: min(48vw, 640px);
  aspect-ratio: 1;
  background: radial-gradient(closest-side, color-mix(in srgb, var(--sage) 26%, transparent), transparent 72%);
  transform: translate3d(calc(var(--px) * 20px), calc(var(--py) * 16px), 0);
  animation: ambient-float-b 27s ease-in-out infinite alternate;
}

.ambient-orb-c {
  top: 28vh;
  left: 38vw;
  width: min(34vw, 460px);
  aspect-ratio: 1;
  background: radial-gradient(closest-side, color-mix(in srgb, var(--amber) 15%, transparent), transparent 70%);
  transform: translate3d(calc(var(--px) * 16px), calc(var(--py) * -12px), 0);
  animation: ambient-float-c 19s ease-in-out infinite alternate;
}

.ambient-canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  opacity: 0.9;
}

.ambient-veil {
  position: absolute;
  inset: 0;
  background:
    linear-gradient(180deg, color-mix(in srgb, var(--bg) 34%, transparent) 0%, transparent 26%, transparent 76%, color-mix(in srgb, var(--bg) 46%, transparent) 100%),
    radial-gradient(120% 80% at 50% 0%, transparent 40%, color-mix(in srgb, var(--bg) 26%, transparent) 100%);
}

@keyframes ambient-drift {
  from {
    transform: translate3d(calc(var(--px) * -12px - 1.4%), calc(var(--py) * -8px - 0.8%), 0) scale(1.05);
  }
  to {
    transform: translate3d(calc(var(--px) * -12px + 1.4%), calc(var(--py) * -8px + 0.8%), 0) scale(1.085);
  }
}

@keyframes ambient-float-a {
  from { margin: 0 0 0 0; }
  to { margin: 5vh 4vw 0 -3vw; }
}

@keyframes ambient-float-b {
  from { margin: 0 0 0 0; }
  to { margin: -6vh 3vw 4vh 3vw; }
}

@keyframes ambient-float-c {
  from { margin: 0 0 0 0; }
  to { margin: 4vh -5vw -3vh 2vw; }
}

@media (prefers-reduced-motion: reduce) {
  .ambient-photo,
  .ambient-orb {
    animation: none;
  }

  .ambient-canvas.is-static {
    opacity: 0.75;
  }
}

@media print {
  .ambient {
    display: none;
  }
}
</style>
<style>
[data-theme="dark"] .ambient-photo {
  opacity: 0.17;
  filter: saturate(0.55) brightness(0.72) blur(0.5px);
}

[data-theme="dark"] .ambient-orb {
  opacity: 0.3;
  filter: blur(22px);
}

[data-theme="dark"] .ambient-veil {
  background:
    linear-gradient(180deg, color-mix(in srgb, var(--bg) 46%, transparent) 0%, transparent 28%, transparent 72%, color-mix(in srgb, var(--bg) 58%, transparent) 100%),
    radial-gradient(120% 80% at 50% 0%, transparent 30%, color-mix(in srgb, var(--bg) 34%, transparent) 100%);
}
</style>

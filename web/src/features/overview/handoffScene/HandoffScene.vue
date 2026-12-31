<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useReducedMotion } from "@/shared/useReducedMotion";
import type { HandoffSceneRenderer } from "./renderer";

const props = defineProps<{
  ariaLabel: string;
  hint: string;
}>();

const stage = ref<HTMLDivElement | null>(null);
const canvas = ref<HTMLCanvasElement | null>(null);
const fallback = ref(false);
const ready = ref(false);
const dragging = ref(false);
let renderer: HandoffSceneRenderer | null = null;
let observer: IntersectionObserver | null = null;
let resizeObserver: ResizeObserver | null = null;
let visible = true;
let reduced = false;
let disposed = false;
let dragState: { id: number; x: number; y: number; time: number; moved: boolean } | null = null;

const state = computed(() => (fallback.value ? "fallback" : ready.value ? "ready" : "loading"));

function webgl2Available(): boolean {
  try {
    const probe = document.createElement("canvas");
    return Boolean(probe.getContext("webgl2"));
  } catch {
    return false;
  }
}

function normalizedPoint(event: PointerEvent): [number, number] {
  const rect = stage.value?.getBoundingClientRect();
  if (!rect || rect.width <= 0 || rect.height <= 0) return [0, 0];
  const x = ((event.clientX - rect.left) / rect.width) * 2 - 1;
  const y = -(((event.clientY - rect.top) / rect.height) * 2 - 1);
  return [Math.max(-1, Math.min(1, x)), Math.max(-1, Math.min(1, y))];
}

function syncPlayback() {
  if (!renderer || disposed || reduced || fallback.value) return;
  if (visible && document.visibilityState !== "hidden") renderer.start();
  else renderer.stop();
}

function onPointerEnter(event: PointerEvent) {
  if (!renderer) return;
  const [x, y] = normalizedPoint(event);
  renderer.setPointer(x, y, true);
}

function onPointerLeave() {
  if (!renderer || dragState) return;
  renderer.setPointer(0, 0, false);
}

function onPointerDown(event: PointerEvent) {
  if (!renderer || event.button !== 0) return;
  const target = event.currentTarget as HTMLElement;
  target.setPointerCapture?.(event.pointerId);
  dragState = { id: event.pointerId, x: event.clientX, y: event.clientY, time: performance.now(), moved: false };
  dragging.value = true;
  const [nx, ny] = normalizedPoint(event);
  renderer.setPointer(nx, ny, true);
  renderer.startDrag();
}

function onPointerMove(event: PointerEvent) {
  if (!renderer) return;
  if (!dragState || dragState.id !== event.pointerId) {
    const [x, y] = normalizedPoint(event);
    renderer.setPointer(x, y, true);
    return;
  }
  const dx = event.clientX - dragState.x;
  const dy = event.clientY - dragState.y;
  if (Math.hypot(dx, dy) > 3) dragState.moved = true;
  const dt = Math.max((performance.now() - dragState.time) / 1000, 0.004);
  renderer.dragBy(dx, dy, dt);
  dragState.x = event.clientX;
  dragState.y = event.clientY;
  dragState.time = performance.now();
}

function finishDrag(event: PointerEvent, allowPulse: boolean) {
  if (!dragState || dragState.id !== event.pointerId) return;
  const wasTap = allowPulse && !dragState.moved && performance.now() - dragState.time < 520;
  const target = event.currentTarget as HTMLElement;
  if (target.hasPointerCapture?.(event.pointerId)) target.releasePointerCapture(event.pointerId);
  dragState = null;
  dragging.value = false;
  renderer?.endDrag();
  if (wasTap) renderer?.pulse();
}

function onKeydown(event: KeyboardEvent) {
  if (!renderer) return;
  if (event.key === "ArrowLeft" || event.key === "ArrowRight" || event.key === "ArrowUp" || event.key === "ArrowDown") {
    event.preventDefault();
    const dx = event.key === "ArrowLeft" ? -1 : event.key === "ArrowRight" ? 1 : 0;
    const dy = event.key === "ArrowDown" ? -1 : event.key === "ArrowUp" ? 1 : 0;
    renderer.nudge(dx, dy);
  } else if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    renderer.pulse();
  }
}

const reducedMotion = useReducedMotion();

// OS-level toggle during the session: stop the render loop and show the static
// fallback image. Toggling back does not rebuild the WebGL context (see R6 note §6).
watch(reducedMotion, (next) => {
  reduced = next;
  if (!next || fallback.value) return;
  renderer?.stop();
  fallback.value = true;
  ready.value = false;
});

onMounted(async () => {
  reduced = reducedMotion.value;
  if (reduced || !webgl2Available()) {
    fallback.value = true;
    return;
  }
  const stageEl = stage.value;
  const canvasEl = canvas.value;
  if (!stageEl || !canvasEl) return;
  try {
    const { HandoffSceneRenderer: Renderer } = await import("./renderer");
    if (disposed) return;
    renderer = new Renderer(canvasEl, {
      onReady: () => {
        if (disposed || reduced) return;
        ready.value = true;
        renderer?.resize(stageEl.clientWidth, stageEl.clientHeight);
        syncPlayback();
      },
      onFail: () => {
        fallback.value = true;
        ready.value = false;
      },
    });
    await renderer.init();
    if (disposed) {
      renderer.destroy();
      return;
    }
    if (reduced) {
      renderer.destroy();
      renderer = null;
      fallback.value = true;
      ready.value = false;
      return;
    }
    observer = new IntersectionObserver(
      (entries) => {
        visible = entries[0]?.isIntersecting ?? true;
        syncPlayback();
      },
      { threshold: 0.05 },
    );
    observer.observe(stageEl);
    resizeObserver = new ResizeObserver(() => {
      if (stageEl.clientWidth > 0) renderer?.resize(stageEl.clientWidth, stageEl.clientHeight);
    });
    resizeObserver.observe(stageEl);
    document.addEventListener("visibilitychange", syncPlayback);
  } catch {
    fallback.value = true;
    ready.value = false;
    renderer?.destroy();
    renderer = null;
  }
});

onBeforeUnmount(() => {
  disposed = true;
  observer?.disconnect();
  resizeObserver?.disconnect();
  document.removeEventListener("visibilitychange", syncPlayback);
  renderer?.destroy();
  renderer = null;
});
</script>

<template>
  <div
    ref="stage"
    class="hs-stage"
    :class="{ 'is-ready': state === 'ready', 'is-fallback': state === 'fallback', 'is-dragging': dragging }"
    :data-webgl="state"
    data-scene="handoff"
  >
    <div class="hs-glow" aria-hidden="true" />
    <img
      v-if="state === 'fallback' || state === 'loading'"
      class="hs-fallback"
      src="/illustrations/hero-webgl-still.webp"
      :alt="state === 'fallback' ? props.ariaLabel : ''"
      width="560"
      height="560"
      draggable="false"
    />
    <canvas
      v-show="state === 'ready'"
      ref="canvas"
      class="hs-canvas"
      role="img"
      tabindex="0"
      :aria-label="props.ariaLabel"
      @pointerenter="onPointerEnter"
      @pointerleave="onPointerLeave"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="finishDrag($event, true)"
      @pointercancel="finishDrag($event, false)"
      @keydown="onKeydown"
    />
    <span v-if="state === 'ready'" class="hs-hint">{{ props.hint }}</span>
  </div>
</template>

<style scoped>
.hs-stage {
  position: relative;
  width: 100%;
  aspect-ratio: 1;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--line) 82%, transparent);
  border-radius: 28px;
  background:
    radial-gradient(88% 78% at 26% 18%, rgba(255, 255, 255, 0.88), transparent 62%),
    radial-gradient(75% 70% at 82% 84%, rgba(111, 142, 125, 0.26), transparent 72%),
    url("/textures/dawn-pano.webp") center / cover no-repeat,
    var(--surface-soft);
  box-shadow:
    0 24px 48px -24px rgba(24, 35, 48, 0.34),
    0 2px 8px rgba(24, 35, 48, 0.05),
    inset 0 1px 0 rgba(255, 255, 255, 0.7);
  isolation: isolate;
  touch-action: pan-y;
  user-select: none;
  -webkit-user-select: none;
}

.hs-glow {
  position: absolute;
  inset: 12% 14% auto;
  height: 64%;
  border-radius: 999px;
  background: radial-gradient(closest-side, rgba(255, 247, 232, 0.8), transparent 74%);
  filter: blur(10px);
  pointer-events: none;
  z-index: 0;
}

.hs-fallback,
.hs-canvas {
  position: absolute;
  inset: 0;
  z-index: 1;
  width: 100%;
  height: 100%;
  display: block;
}

.hs-fallback {
  width: 100%;
  height: 100%;
  object-fit: cover;
  pointer-events: none;
}

.hs-canvas {
  opacity: 0;
  cursor: grab;
  outline: none;
  transition: opacity 0.35s ease;
}

.hs-stage.is-ready .hs-canvas {
  opacity: 1;
}

.hs-stage.is-dragging .hs-canvas {
  cursor: grabbing;
}

.hs-canvas:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: -5px;
  border-radius: 24px;
}

.hs-hint {
  position: absolute;
  left: 50%;
  bottom: 12px;
  z-index: 2;
  padding: 4px 10px;
  border: 1px solid color-mix(in srgb, var(--line) 78%, transparent);
  border-radius: 999px;
  background: color-mix(in srgb, var(--surface) 82%, transparent);
  color: var(--muted-strong);
  font-size: 11px;
  line-height: 1.4;
  letter-spacing: 0.01em;
  white-space: nowrap;
  pointer-events: none;
  backdrop-filter: blur(8px);
  transform: translateX(-50%);
}

@media (prefers-reduced-motion: reduce) {
  .hs-canvas {
    transition: none;
  }
}
</style>
<style>
[data-theme="dark"] .hs-stage {
  background:
    radial-gradient(88% 78% at 26% 18%, rgba(96, 122, 146, 0.35), transparent 62%),
    radial-gradient(75% 70% at 82% 84%, rgba(111, 142, 125, 0.24), transparent 72%),
    url("/textures/dawn-pano.webp") center / cover no-repeat,
    var(--surface-soft);
  box-shadow:
    0 24px 48px -24px rgba(0, 0, 0, 0.55),
    inset 0 1px 0 rgba(255, 255, 255, 0.08);
}

[data-theme="dark"] .hs-glow {
  background: radial-gradient(closest-side, rgba(217, 183, 140, 0.26), transparent 74%);
}
</style>

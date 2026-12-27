import type { Directive } from "vue";

interface TiltState {
  x: number;
  y: number;
  vx: number;
  vy: number;
  tx: number;
  ty: number;
  raf: number;
  last: number;
  active: boolean;
  cleanup: () => void;
}

const states = new WeakMap<HTMLElement, TiltState>();
let reducedQuery: MediaQueryList | null = null;

function prefersReduced(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  if (!reducedQuery) reducedQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
  return reducedQuery.matches;
}

function apply(el: HTMLElement, state: TiltState) {
  const transform = `perspective(760px) rotateX(${(-state.y * 7).toFixed(2)}deg) rotateY(${(-state.x * 9).toFixed(2)}deg) translateY(${(-Math.hypot(state.x, state.y) * 2.4).toFixed(2)}px)`;
  el.style.transform = transform;
}

function settle(el: HTMLElement, state: TiltState) {
  const settled = Math.abs(state.tx - state.x) < 0.002 && Math.abs(state.ty - state.y) < 0.002 && Math.abs(state.vx) < 0.01 && Math.abs(state.vy) < 0.01;
  if (settled && state.tx === 0 && state.ty === 0) {
    el.style.removeProperty("transform");
    state.raf = 0;
    return;
  }
  state.raf = window.requestAnimationFrame((now) => tick(el, state, now));
}

function tick(el: HTMLElement, state: TiltState, now: number) {
  if (!state.active) {
    state.raf = 0;
    return;
  }
  if (!state.last) state.last = now;
  const dt = Math.min(Math.max((now - state.last) / 1000, 0.001), 0.04);
  state.last = now;
  const damping = Math.exp(-dt * 16);
  state.vx = (state.vx + (state.tx - state.x) * 150 * dt) * damping;
  state.vy = (state.vy + (state.ty - state.y) * 150 * dt) * damping;
  state.x += state.vx * dt;
  state.y += state.vy * dt;
  apply(el, state);
  settle(el, state);
}

function ensureFrame(el: HTMLElement, state: TiltState) {
  state.active = true;
  if (!state.raf) {
    state.last = 0;
    state.raf = window.requestAnimationFrame((now) => tick(el, state, now));
  }
}

function setup(el: HTMLElement) {
  if (states.has(el) || prefersReduced()) return;
  el.dataset.artTilt = "true";
  const state: TiltState = { x: 0, y: 0, vx: 0, vy: 0, tx: 0, ty: 0, raf: 0, last: 0, active: true, cleanup: () => {} };
  const onMove = (event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    const rect = el.getBoundingClientRect();
    if (rect.width < 1 || rect.height < 1) return;
    state.tx = Math.max(-1, Math.min(1, ((event.clientX - rect.left) / rect.width) * 2 - 1));
    state.ty = Math.max(-1, Math.min(1, ((event.clientY - rect.top) / rect.height) * 2 - 1));
    ensureFrame(el, state);
  };
  const onLeave = () => {
    state.tx = 0;
    state.ty = 0;
    ensureFrame(el, state);
  };
  el.addEventListener("pointermove", onMove, { passive: true });
  el.addEventListener("pointerleave", onLeave, { passive: true });
  el.addEventListener("pointercancel", onLeave, { passive: true });
  state.cleanup = () => {
    el.removeEventListener("pointermove", onMove);
    el.removeEventListener("pointerleave", onLeave);
    el.removeEventListener("pointercancel", onLeave);
    if (state.raf) window.cancelAnimationFrame(state.raf);
    el.style.removeProperty("transform");
    delete el.dataset.artTilt;
  };
  states.set(el, state);
}

export const artTilt: Directive<HTMLElement> = {
  mounted(el) {
    setup(el);
  },
  beforeUnmount(el) {
    const state = states.get(el);
    if (!state) return;
    state.active = false;
    state.cleanup();
    states.delete(el);
  },
};
import { onBeforeUnmount, onMounted, readonly, ref, type Ref } from "vue";

/**
 * Reactive `prefers-reduced-motion` (R6 · C-22c).
 *
 * Follows the VueUse `usePreferredReducedMotion` mechanism — read the initial
 * media-query value once, then subscribe to its `change` event so an OS-level
 * toggle during the session takes effect — without pulling in the library.
 * Without `matchMedia` (SSR, jsdom defaults) the value is always `false`.
 */
const QUERY = "(prefers-reduced-motion: reduce)";

export function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia(QUERY).matches;
}

export function useReducedMotion(): Readonly<Ref<boolean>> {
  const reduced = ref(prefersReducedMotion());
  let query: MediaQueryList | null = null;
  const onChange = (event: MediaQueryListEvent) => {
    reduced.value = event.matches;
  };
  onMounted(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    query = window.matchMedia(QUERY);
    reduced.value = query.matches;
    query.addEventListener?.("change", onChange);
  });
  onBeforeUnmount(() => {
    query?.removeEventListener?.("change", onChange);
    query = null;
  });
  return readonly(reduced);
}

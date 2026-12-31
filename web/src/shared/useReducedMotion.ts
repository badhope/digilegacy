import { usePreferredReducedMotion } from "@vueuse/core";
import { computed, type ComputedRef } from "vue";

/**
 * Reactive boolean view of `prefers-reduced-motion: reduce`.
 *
 * The media-query subscription (SSR fallback, listener lifecycle) is delegated
 * to VueUse's `usePreferredReducedMotion` instead of a hand-written copy.
 */
export function useReducedMotion(): ComputedRef<boolean> {
  const motion = usePreferredReducedMotion();
  return computed(() => motion.value === "reduce");
}

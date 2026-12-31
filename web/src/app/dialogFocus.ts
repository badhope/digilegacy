import { createFocusTrap, type FocusTrap } from "focus-trap";
import { nextTick, onBeforeUnmount, watch, type Ref } from "vue";

/**
 * Keep keyboard focus inside a modal and return it to the opener on close.
 *
 * Tab cycling, initial focus, fallback focus and listener cleanup are delegated
 * to the `focus-trap` library. Components still own Escape handling because not
 * every layer is dismissible.
 */
export function useDialogFocus(
  open: Ref<boolean>,
  panel: Ref<HTMLElement | null>,
  initial: "panel" | "first" = "panel",
  restoreFocus: Ref<boolean> | boolean = true,
): void {
  let trap: FocusTrap | null = null;
  let previous: HTMLElement | null = null;
  let generation = 0;

  async function activate(): Promise<void> {
    const current = ++generation;
    await nextTick();
    if (current !== generation || !open.value) return;
    const root = panel.value;
    if (!root) return;
    previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    trap = createFocusTrap(root, {
      escapeDeactivates: false,
      delayInitialFocus: false,
      clickOutsideDeactivates: false,
      returnFocusOnDeactivate: false,
      fallbackFocus: () => root,
      initialFocus: () => {
        if (initial === "first") {
          const first = root.querySelector<HTMLElement>(
            'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
          );
          if (first) return first;
        }
        return root;
      },
    });
    try {
      trap.activate();
    } catch {
      trap = null;
    }
  }

  function shouldRestoreFocus(): boolean {
    return typeof restoreFocus === "boolean" ? restoreFocus : restoreFocus.value;
  }

  function restorePrevious(): void {
    const target = previous;
    previous = null;
    if (shouldRestoreFocus() && target?.isConnected) target.focus();
  }

  async function deactivate(): Promise<void> {
    generation += 1;
    trap?.deactivate();
    trap = null;
    await nextTick();
    restorePrevious();
  }

  watch(
    open,
    (value) => {
      if (value) void activate();
      else void deactivate();
    },
    { immediate: true },
  );

  onBeforeUnmount(() => {
    generation += 1;
    trap?.deactivate();
    trap = null;
    // Layers rendered with `v-if` disappear before the `open` watcher runs,
    // so unmount is the last chance to hand focus back to the opener.
    restorePrevious();
  });
}

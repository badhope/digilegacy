<script setup lang="ts">
withDefaults(
  defineProps<{
    variant?: "primary" | "secondary" | "ghost" | "quiet" | "danger";
    size?: "sm" | "md";
    type?: "button" | "submit";
    disabled?: boolean;
  }>(),
  { variant: "secondary", size: "md", type: "button", disabled: false },
);
</script>

<template>
  <button
    :type="type"
    :disabled="disabled"
    class="app-button"
    :class="[`variant-${variant}`, `size-${size}`]"
  >
    <slot />
  </button>
</template>

<style scoped>
.app-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  font-weight: 600;
  letter-spacing: 0.005em;
  white-space: nowrap;
  transition:
    background var(--fast) var(--ease),
    border-color var(--fast) var(--ease),
    color var(--fast) var(--ease),
    box-shadow var(--fast) var(--ease),
    transform var(--fast) var(--ease);
}

.app-button:active:not(:disabled) {
  transform: translateY(1px);
}

.app-button:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}

.size-md {
  min-height: 44px;
  padding: 0 18px;
  font-size: 13.5px;
}

.size-sm {
  min-height: 36px;
  padding: 0 14px;
  font-size: 12.5px;
}

.variant-primary {
  background: var(--accent);
  color: var(--accent-ink);
  box-shadow: 0 14px 24px -20px color-mix(in srgb, var(--accent) 82%, transparent);
}

.variant-primary:hover:not(:disabled) {
  background: var(--accent-strong);
}

.variant-secondary {
  border-color: var(--line-strong);
  background: var(--surface);
  color: var(--ink-soft);
}

.variant-secondary:hover:not(:disabled) {
  border-color: var(--accent);
  background: var(--surface);
  color: var(--accent-strong);
}

.variant-ghost {
  color: var(--muted-strong);
}

.variant-ghost:hover:not(:disabled) {
  background: var(--surface-soft);
  color: var(--ink);
}

.variant-danger {
  border-color: color-mix(in srgb, var(--danger) 40%, var(--line));
  background: var(--danger-soft);
  color: var(--danger);
}

.variant-danger:hover:not(:disabled) {
  border-color: var(--danger);
  background: color-mix(in srgb, var(--danger) 16%, var(--surface));
}

.variant-quiet {
  color: var(--muted);
  font-weight: 500;
}

.variant-quiet:hover:not(:disabled) {
  color: var(--ink);
}
</style>
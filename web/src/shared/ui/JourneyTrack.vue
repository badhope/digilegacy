<script setup lang="ts">
import { RouterLink } from "vue-router";
import AppIcon from "@/shared/icons/AppIcon.vue";

defineProps<{
  steps: Array<{
    key: string;
    label: string;
    note?: string;
    state: "done" | "todo" | "warn" | "active";
    to?: string;
  }>;
  ariaLabel: string;
}>();
</script>

<template>
  <ol class="journey-track" :aria-label="ariaLabel">
    <li v-for="(step, index) in steps" :key="step.key" class="journey-item">
      <component
        :is="step.to ? RouterLink : 'div'"
        class="journey-step"
        :class="`state-${step.state}`"
        :to="step.to"
      >
        <span class="journey-mark" aria-hidden="true">
          <AppIcon v-if="step.state === 'done'" name="check" :size="16" />
          <AppIcon v-else-if="step.state === 'warn'" name="alert" :size="16" />
          <span v-else-if="step.state === 'active'" class="active-dot" />
          <span v-else class="todo-num">{{ index + 1 }}</span>
        </span>
        <span class="journey-copy">
          <strong>{{ step.label }}</strong>
          <small v-if="step.note">{{ step.note }}</small>
        </span>
      </component>
    </li>
  </ol>
</template>

<style scoped>
.journey-track {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 12px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.journey-item {
  position: relative;
  min-width: 0;
}

.journey-step {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  width: 100%;
  height: 100%;
  min-height: 92px;
  padding: 16px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
  color: inherit;
  text-align: left;
  transition:
    border-color var(--fast) var(--ease),
    background var(--fast) var(--ease);
}

a.journey-step:hover {
  border-color: var(--accent);
  background: var(--surface);
}

.journey-mark {
  display: grid;
  flex-shrink: 0;
  width: 34px;
  height: 34px;
  border: 1px solid var(--line-strong);
  border-radius: 50%;
  background: var(--surface);
  color: var(--muted-strong);
  place-items: center;
}

.state-done .journey-mark {
  border-color: transparent;
  background: var(--accent);
  color: var(--accent-ink);
}

.state-warn .journey-mark {
  border-color: color-mix(in srgb, var(--amber) 42%, var(--line));
  background: var(--amber-soft);
  color: var(--amber);
}

.state-active .journey-mark {
  border-color: var(--accent);
  background: var(--surface);
}

.active-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--accent);
}

.todo-num {
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
}

.journey-copy {
  display: grid;
  gap: 3px;
  min-width: 0;
}

.journey-copy strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 500;
  line-height: 1.25;
}

.journey-copy small {
  color: var(--muted);
  font-size: 13px;
  line-height: 1.5;
}

.state-warn .journey-copy small {
  color: var(--amber);
}

.state-done .journey-copy small {
  color: var(--accent-strong);
}

@media (max-width: 640px) {
  .journey-track {
    grid-template-columns: 1fr;
    gap: 8px;
  }

  .journey-step {
    min-height: 0;
    padding: 12px 14px;
    align-items: center;
  }

  .journey-mark {
    width: 30px;
    height: 30px;
  }

  .journey-copy {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 10px;
  }

  .journey-copy strong {
    font-size: 16px;
  }
}
</style>
<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    value: number;
    label: string;
    size?: number;
    stroke?: number;
    tone?: "accent" | "clay" | "amber" | "info";
  }>(),
  { size: 112, stroke: 9, tone: "accent" },
);

const clamped = computed(() => {
  const numeric = Number.isFinite(props.value) ? props.value : 0;
  return Math.min(100, Math.max(0, numeric));
});
const radius = computed(() => (props.size - props.stroke) / 2);
const circumference = computed(() => 2 * Math.PI * radius.value);
const offset = computed(() => circumference.value * (1 - clamped.value / 100));
</script>

<template>
  <div
    class="progress-ring"
    :class="`tone-${tone}`"
    role="img"
    :aria-label="label"
    :style="{ width: `${size}px`, height: `${size}px` }"
  >
    <svg :width="size" :height="size" :viewBox="`0 0 ${size} ${size}`" aria-hidden="true">
      <circle
        class="ring-track"
        :cx="size / 2"
        :cy="size / 2"
        :r="radius"
        :stroke-width="stroke"
        fill="none"
      />
      <circle
        class="ring-value"
        :cx="size / 2"
        :cy="size / 2"
        :r="radius"
        :stroke-width="stroke"
        fill="none"
        :stroke-dasharray="circumference"
        :stroke-dashoffset="offset"
        :transform="`rotate(-90 ${size / 2} ${size / 2})`"
      />
    </svg>
    <div class="ring-center">
      <slot>{{ Math.round(clamped) }}%</slot>
    </div>
  </div>
</template>

<style scoped>
.progress-ring {
  position: relative;
  flex-shrink: 0;
  display: grid;
  place-items: center;
}

.progress-ring svg {
  display: block;
}

.ring-track {
  stroke: var(--surface-strong);
}

.ring-value {
  stroke: var(--ring-color, var(--accent));
  stroke-linecap: round;
  transition: stroke-dashoffset 600ms var(--ease);
}

.tone-accent {
  --ring-color: var(--accent);
}

.tone-clay {
  --ring-color: var(--clay);
}

.tone-amber {
  --ring-color: var(--amber);
}

.tone-info {
  --ring-color: var(--info);
}

.ring-center {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 2px;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 28px;
  line-height: 1;
}

.ring-center :deep(small) {
  color: var(--muted);
  font-family: var(--font-body);
  font-size: 13px;
}
</style>
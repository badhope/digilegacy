<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    value: number;
    max?: number;
    segments?: number;
    tone?: "accent" | "clay" | "amber" | "info" | "danger";
    ariaLabel: string;
  }>(),
  { max: 100, segments: 0, tone: "accent" },
);

const safeMax = computed(() => Math.max(1, props.max));
const clamped = computed(() => Math.min(safeMax.value, Math.max(0, props.value)));
const percent = computed(() => (clamped.value / safeMax.value) * 100);
const filled = computed(() => Math.round((clamped.value / safeMax.value) * props.segments));
</script>

<template>
  <div
    class="meter-bar"
    :class="[`tone-${tone}`, { segmented: segments > 0 }]"
    role="progressbar"
    :aria-label="ariaLabel"
    aria-valuemin="0"
    :aria-valuemax="max"
    :aria-valuenow="clamped"
  >
    <template v-if="segments > 0">
      <span
        v-for="index in segments"
        :key="index"
        class="meter-segment"
        :class="{ 'is-on': index <= filled }"
      />
    </template>
    <span v-else class="meter-fill" :style="{ width: `${percent}%` }" />
  </div>
</template>

<style scoped>
.meter-bar {
  position: relative;
  width: 100%;
  height: 10px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-strong);
}

.meter-bar.segmented {
  display: flex;
  gap: 6px;
  height: 10px;
  overflow: visible;
  border-radius: 0;
  background: transparent;
}

.meter-segment {
  flex: 1;
  border-radius: 999px;
  background: var(--surface-strong);
  transition: background var(--fast) var(--ease);
}

.meter-segment.is-on {
  background: var(--meter-color, var(--accent));
}

.meter-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--meter-color, var(--accent));
  transition: width 500ms var(--ease);
}

.tone-accent {
  --meter-color: var(--accent);
}

.tone-clay {
  --meter-color: var(--clay);
}

.tone-amber {
  --meter-color: var(--amber);
}

.tone-info {
  --meter-color: var(--info);
}

.tone-danger {
  --meter-color: var(--danger);
}
</style>
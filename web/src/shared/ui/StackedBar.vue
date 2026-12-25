<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    segments: Array<{
      key: string;
      label: string;
      value: number;
      tone?: "accent" | "clay" | "amber" | "info" | "danger" | "neutral";
    }>;
    ariaLabel: string;
    showLegend?: boolean;
  }>(),
  { showLegend: true },
);

const total = computed(() => Math.max(0, props.segments.reduce((sum, item) => sum + item.value, 0)));

function width(value: number): string {
  if (!total.value) return "0%";
  return `${(value / total.value) * 100}%`;
}
</script>

<template>
  <div class="stacked-wrap">
    <div
      class="stacked-bar"
      :class="{ empty: !total }"
      role="img"
      :aria-label="ariaLabel"
    >
      <template v-if="total">
        <span
          v-for="item in segments"
          v-show="item.value > 0"
          :key="item.key"
          class="stacked-seg"
          :class="`tone-${item.tone ?? 'neutral'}`"
          :style="{ width: width(item.value) }"
        />
      </template>
    </div>
    <ul v-if="showLegend" class="stacked-legend">
      <li v-for="item in segments" :key="item.key">
        <span class="legend-dot" :class="`tone-${item.tone ?? 'neutral'}`" aria-hidden="true" />
        <span class="legend-label">{{ item.label }}</span>
        <strong>{{ item.value }}</strong>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.stacked-wrap {
  display: grid;
  gap: 12px;
}

.stacked-bar {
  display: flex;
  width: 100%;
  height: 14px;
  gap: 2px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-strong);
}

.stacked-bar.empty {
  opacity: 0.7;
}

.stacked-seg {
  height: 100%;
  min-width: 4px;
  background: var(--seg-color, var(--line-strong));
}

.stacked-seg:first-child {
  border-radius: 999px 0 0 999px;
}

.stacked-seg:last-child {
  border-radius: 0 999px 999px 0;
}

.tone-accent {
  --seg-color: var(--accent);
}

.tone-clay {
  --seg-color: var(--clay);
}

.tone-amber {
  --seg-color: var(--amber);
}

.tone-info {
  --seg-color: var(--info);
}

.tone-danger {
  --seg-color: var(--danger);
}

.tone-neutral {
  --seg-color: var(--line-strong);
}

.stacked-legend {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 18px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.stacked-legend li {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  color: var(--muted-strong);
  font-size: 13.5px;
}

.stacked-legend strong {
  color: var(--ink);
  font-family: var(--font-mono);
  font-size: 13.5px;
}

.legend-dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: var(--seg-color, var(--line-strong));
}
</style>
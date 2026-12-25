<script setup lang="ts">
import { computed } from "vue";

const props = defineProps<{
  items: Array<{ key: string; label: string; value: number; display: string }>;
  ariaLabel: string;
  startLabel?: string;
  endLabel?: string;
}>();

const max = computed(() => Math.max(1, ...props.items.map((item) => item.value)));

function height(value: number): string {
  if (value <= 0) return "3px";
  return `${Math.max(6, Math.round((value / max.value) * 100))}%`;
}
</script>

<template>
  <figure class="spark-figure">
    <div class="spark-bars" role="img" :aria-label="ariaLabel">
      <span
        v-for="item in items"
        :key="item.key"
        class="spark-bar"
        :class="{ empty: item.value <= 0 }"
        :style="{ height: height(item.value) }"
        :title="`${item.label} · ${item.display}`"
      />
    </div>
    <figcaption v-if="startLabel || endLabel" class="spark-axis">
      <span>{{ startLabel }}</span>
      <span>{{ endLabel }}</span>
    </figcaption>
  </figure>
</template>

<style scoped>
.spark-figure {
  margin: 0;
}

.spark-bars {
  display: flex;
  align-items: flex-end;
  gap: 5px;
  height: 92px;
  padding: 6px 2px 0;
  border-bottom: 1px solid var(--line);
}

.spark-bar {
  flex: 1;
  min-width: 4px;
  max-width: 22px;
  border-radius: 4px 4px 2px 2px;
  background: var(--accent);
  opacity: 0.88;
  transition: opacity var(--fast) var(--ease);
}

.spark-bar.empty {
  border-radius: 2px;
  background: var(--surface-strong);
  opacity: 1;
}

.spark-axis {
  display: flex;
  justify-content: space-between;
  margin-top: 7px;
  color: var(--muted);
  font-size: 12px;
}
</style>
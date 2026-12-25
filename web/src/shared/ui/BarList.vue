<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    items: Array<{ key: string; label: string; value: number; display?: string }>;
    ariaLabel: string;
    interactive?: boolean;
    activeKey?: string;
  }>(),
  { interactive: false, activeKey: "" },
);

defineEmits<{ select: [key: string] }>();

const max = computed(() => Math.max(1, ...props.items.map((item) => item.value)));

function width(value: number): string {
  return `${Math.max(4, Math.round((value / max.value) * 100))}%`;
}
</script>

<template>
  <ul class="bar-list" :aria-label="ariaLabel">
    <li v-for="(item, index) in items" :key="item.key">
      <component
        :is="interactive ? 'button' : 'div'"
        class="bar-row"
        :class="{ active: activeKey === item.key, 'is-clickable': interactive }"
        :type="interactive ? 'button' : undefined"
        :aria-pressed="interactive ? activeKey === item.key : undefined"
        @click="interactive && $emit('select', item.key)"
      >
        <span class="bar-label">{{ item.label }}</span>
        <span class="bar-track" aria-hidden="true">
          <span class="bar-fill" :class="`tone-${index % 4}`" :style="{ width: width(item.value) }" />
        </span>
        <span class="bar-count">{{ item.display ?? item.value }}</span>
      </component>
    </li>
  </ul>
</template>

<style scoped>
.bar-list {
  display: grid;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.bar-list li {
  min-width: 0;
}

.bar-row {
  display: grid;
  grid-template-columns: minmax(78px, 6.8em) minmax(0, 1fr) 34px;
  align-items: center;
  gap: 14px;
  width: 100%;
  min-height: 38px;
  padding: 4px 8px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: transparent;
  color: inherit;
  text-align: left;
}

.bar-row.is-clickable {
  cursor: pointer;
  transition:
    background var(--fast) var(--ease),
    border-color var(--fast) var(--ease);
}

.bar-row.is-clickable:hover {
  background: var(--surface-soft);
}

.bar-row.active {
  border-color: color-mix(in srgb, var(--accent) 35%, var(--line));
  background: var(--accent-soft);
}

.bar-label {
  overflow: hidden;
  color: var(--ink-soft);
  font-size: 14px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bar-track {
  height: 12px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-strong);
}

.bar-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--bar-color, var(--accent));
  transition: width 500ms var(--ease);
}

.tone-0 {
  --bar-color: var(--accent);
}

.tone-1 {
  --bar-color: var(--clay);
}

.tone-2 {
  --bar-color: var(--amber);
}

.tone-3 {
  --bar-color: var(--info);
}

.bar-count {
  color: var(--ink-soft);
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
  text-align: right;
}

@media (max-width: 520px) {
  .bar-row {
    grid-template-columns: minmax(66px, 5.9em) minmax(0, 1fr) 28px;
    gap: 9px;
    padding: 4px 4px;
  }

  .bar-label {
    font-size: 13px;
  }
}
</style>
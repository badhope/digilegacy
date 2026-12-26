<script setup lang="ts">
defineProps<{
  label: string;
  value: string | number;
  unit?: string;
  note?: string;
}>();
</script>

<template>
  <article class="metric-card">
    <div class="metric-top">
      <span class="metric-label">{{ label }}</span>
      <slot name="icon" />
    </div>
    <div class="metric-value">
      <span>{{ value }}</span>
      <small v-if="unit">{{ unit }}</small>
    </div>
    <p v-if="note" class="metric-note">{{ note }}</p>
    <slot />
  </article>
</template>

<style scoped>
.metric-card {
  position: relative;
  min-height: 138px;
  padding: 19px 21px 17px;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.metric-top {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  color: var(--muted);
}

.metric-label {
  font-size: 12px;
  font-weight: 500;
  letter-spacing: 0.02em;
}

.metric-value {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: baseline;
  gap: 5px;
  margin-top: 18px;
}

.metric-value span {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: clamp(32px, 3vw, 42px);
  font-weight: 800;
  line-height: 0.96;
  letter-spacing: -0.045em;
}

.metric-value small {
  color: var(--muted);
  font-family: var(--font-mono);
  font-size: 13px;
  line-height: 1.5;
}

.metric-note {
  position: relative;
  z-index: 1;
  margin: 12px 0 0;
  color: var(--muted);
  font-size: 11px;
}
</style>

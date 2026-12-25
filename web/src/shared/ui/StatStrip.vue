<script setup lang="ts">
withDefaults(
  defineProps<{
    items: Array<{
      key?: string;
      label: string;
      value: string | number;
      unit?: string;
      note?: string;
      tone?: "plain" | "accent" | "clay" | "amber" | "info" | "danger";
    }>;
    ariaLabel?: string;
    compact?: boolean;
  }>(),
  { ariaLabel: "", compact: false },
);
</script>

<template>
  <dl class="stat-strip" :class="{ compact }" :aria-label="ariaLabel || undefined">
    <div v-for="(item, index) in items" :key="item.key ?? index" class="stat-tile" :class="`tone-${item.tone ?? 'plain'}`">
      <dt>{{ item.label }}</dt>
      <dd>
        <span class="stat-value">
          <strong>{{ item.value }}</strong>
          <small v-if="item.unit">{{ item.unit }}</small>
        </span>
        <span v-if="item.note" class="stat-note">{{ item.note }}</span>
      </dd>
    </div>
  </dl>
</template>

<style scoped>
.stat-strip {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(178px, 1fr));
  gap: 12px;
  margin: 0;
}

.stat-tile {
  position: relative;
  min-width: 0;
  padding: 18px 20px 16px;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.stat-tile::before {
  position: absolute;
  inset: 0 auto 0 0;
  width: 4px;
  background: var(--tile-color, var(--line-strong));
  content: "";
}

.tone-accent {
  --tile-color: var(--accent);
}

.tone-clay {
  --tile-color: var(--clay);
}

.tone-amber {
  --tile-color: var(--amber);
}

.tone-info {
  --tile-color: var(--info);
}

.tone-danger {
  --tile-color: var(--danger);
}

.tone-plain {
  --tile-color: var(--line-strong);
}

.stat-tile dt {
  color: var(--muted-strong);
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.01em;
}

.stat-tile dd {
  display: grid;
  gap: 6px;
  margin: 8px 0 0;
}

.stat-value {
  display: flex;
  align-items: baseline;
  gap: 5px;
}

.stat-tile strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 34px;
  font-weight: 500;
  line-height: 1.05;
}

.stat-tile small {
  color: var(--muted);
  font-size: 13px;
}

.stat-note {
  display: -webkit-box;
  overflow: hidden;
  color: var(--muted);
  font-size: 12.5px;
  line-height: 1.5;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.compact .stat-tile {
  padding: 14px 16px 12px;
}

.compact .stat-tile strong {
  font-size: 28px;
}

@media (max-width: 640px) {
  .stat-strip {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .stat-tile {
    padding: 14px 14px 12px 16px;
  }

  .stat-tile strong {
    font-size: 27px;
  }

  .stat-tile dt {
    font-size: 12.5px;
  }
}
</style>
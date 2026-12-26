<script setup lang="ts">
defineProps<{
  eyebrow: string;
  title: string;
  description?: string;
}>();</script>

<template>
  <header class="page-header">
    <div class="page-copy">
      <span class="eyebrow">{{ eyebrow }}</span>
      <h1>{{ title }}</h1>
      <p v-if="description">{{ description }}</p>
    </div>
    <div v-if="$slots.actions" class="page-actions">
      <slot name="actions" />
    </div>
  </header>
</template>

<style scoped>
.page-header {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: clamp(24px, 5vw, 72px);
  margin-bottom: 26px;
}

.page-copy {
  max-width: 720px;
}

.page-copy h1 {
  margin-top: 13px;
  font-size: clamp(34px, 4.2vw, 50px);
  font-weight: 800;
  line-height: 1.22;
  letter-spacing: -0.035em;
}

.page-copy p {
  max-width: 620px;
  margin: 14px 0 0;
  color: var(--muted);
  font-size: 14.5px;
  line-height: 1.85;
}

.page-actions {
  display: flex;
  flex-shrink: 0;
  flex-wrap: wrap;
  gap: 10px;
}

@media (max-width: 700px) {
  .page-header {
    align-items: flex-start;
    flex-direction: column;
    gap: 16px;
    margin-bottom: 20px;
  }

  .page-copy h1 {
    font-size: clamp(28px, 8vw, 36px);
    line-height: 1.25;
  }

  .page-copy p {
    font-size: 13.5px;
    line-height: 1.75;
  }

  .page-actions {
    width: 100%;
  }
}
</style>
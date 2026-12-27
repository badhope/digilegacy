<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import {
  PROCEDURE_CATEGORIES,
  PROCEDURES,
  proceduresByCategory,
  procedureCategoryLabel,
  procedureLifecycleLabel,
  procedureProvenanceLabel,
  procedureProvenanceTone,
  type ProcedureCategory,
} from "./catalog";

const router = useRouter();
const category = ref<ProcedureCategory | "all">("all");
const filtered = computed(() => proceduresByCategory(category.value));
const expanded = ref<string>(PROCEDURES[0]?.id ?? "");

function toggle(id: string) {
  expanded.value = expanded.value === id ? "" : id;
}

watch(category, () => {
  expanded.value = filtered.value[0]?.id ?? "";
});

function printPage() {
  window.print();
}
</script>

<template>
  <div class="procedures-page">
    <PageHeader
      eyebrow="官方办理路径"
      title="政务、金融与身后事：先找对门，再跑一趟"
      description="14 条官方路径：先办什么、带什么、去哪办、打哪个电话。生前应急与身后继承分开，只索引官方渠道。"
    >
      <template #actions>
        <AppButton variant="ghost" @click="router.push('/first-day')">
          <AppIcon name="arrow-right" :size="15" />
          回第一天行动路径
        </AppButton>
      </template>
    </PageHeader>

    <section class="proc-notice" aria-label="边界说明">
      <div>
        <strong>只索引官方渠道：</strong>不卖殡葬套餐、不做收费代办、不接商业“一条龙”；出发前请拨官方电话确认材料。
      </div>
      <span class="proc-notice-count">共 {{ PROCEDURES.length }} 条 · 核对日期 2026-12-26 · 下次复核 2027-03-26</span>
    </section>

    <div class="proc-toolbar">
      <div class="proc-filters" role="group" aria-label="按类别筛选">
        <button
          v-for="item in PROCEDURE_CATEGORIES"
          :key="item.id"
          type="button"
          class="proc-filter"
          :class="{ active: category === item.id }"
          :aria-pressed="category === item.id"
          @click="category = item.id"
        >
          {{ item.label }}
        </button>
      </div>
      <AppButton variant="secondary" size="sm" @click="printPage">
        <AppIcon name="deliverables" :size="15" />
        打印这一页
      </AppButton>
    </div>

    <div class="proc-list">
      <article v-for="item in filtered" :key="item.id" class="proc-card" :class="{ 'is-open': expanded === item.id }">
        <header class="proc-card-head">
          <div class="proc-heading">
            <div class="proc-title-row">
              <span class="proc-chip">{{ procedureCategoryLabel(item.category) }}</span>
              <span class="proc-chip" :class="item.lifecycle === 'alive' ? 'is-alive' : 'is-after'">{{ procedureLifecycleLabel(item.lifecycle) }}</span>
              <h2>{{ item.title }}</h2>
            </div>
            <p class="proc-summary">{{ item.summary }}</p>
          </div>
          <div class="proc-head-actions">
            <StatusPill :tone="procedureProvenanceTone(item.provenance)" :label="procedureProvenanceLabel(item.provenance)" />
            <button
              type="button"
              class="proc-toggle"
              :aria-expanded="expanded === item.id"
              :aria-controls="`proc-details-${item.id}`"
              @click="toggle(item.id)"
            >
              {{ expanded === item.id ? "收起" : "展开步骤" }}
            </button>
          </div>
        </header>

        <div v-show="expanded === item.id" :id="`proc-details-${item.id}`" class="proc-details">
        <div class="proc-grid">
          <div class="proc-main">
            <h3>先做这几步</h3>
            <ol class="proc-steps">
              <li v-for="(step, index) in item.steps" :key="index">
                <span class="proc-step-num">{{ index + 1 }}</span>
                <span>{{ step }}</span>
              </li>
            </ol>
            <h3>可能需要带</h3>
            <p class="proc-materials">{{ item.materials }}</p>
          </div>
          <aside class="proc-side">
            <div class="proc-fact">
              <span>去哪办</span>
              <strong>{{ item.officialEntry }}</strong>
            </div>
            <div class="proc-fact">
              <span>官方电话</span>
              <strong>{{ item.hotline }}</strong>
            </div>
            <div class="proc-fact">
              <span>核对日期</span>
              <strong>{{ item.verifiedAt }}</strong>
            </div>
            <div class="proc-fact">
              <span>下次复核</span>
              <strong>{{ item.nextReviewAt }}</strong>
            </div>
            <div class="proc-sources">
              <span>官方来源</span>
              <a
                v-for="source in item.sources"
                :key="source.url"
                :href="source.url"
                target="_blank"
                rel="noopener noreferrer"
              >{{ source.title }} ↗</a>
            </div>
          </aside>
        </div>

        <p class="proc-region">
          <AppIcon name="alert" :size="15" />
          <span>{{ item.regionNote }}</span>
        </p>
        </div>
      </article>
    </div>

    <p class="proc-boundary">
      这是家庭应急参考，不是法律意见或官方办事承诺；优先级：先打官方电话确认材料与窗口，再决定谁去哪一趟。如果你需要让家里人直接照着走，请回到
      <button type="button" class="proc-inline-link" @click="router.push('/first-day')">第一天行动路径</button>
      生成按你家资产排序的行动单。
    </p>
  </div>
</template>

<style scoped>
.procedures-page {
  width: min(100%, 1080px);
  margin: 0 auto;
  padding-bottom: 28px;
}

.proc-notice {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 18px;
  margin-top: 18px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-left: 3px solid var(--accent);
  border-radius: var(--radius-md);
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.65;
}

.proc-notice strong {
  color: var(--ink);
}

.proc-notice-count {
  flex: 0 1 auto;
  min-width: 0;
  max-width: 100%;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.55;
  overflow-wrap: anywhere;
}

.proc-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-top: 16px;
}

.proc-filters {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.proc-filter {
  min-height: 36px;
  padding: 0 14px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-soft);
  font: inherit;
  font-size: 14px;
  cursor: pointer;
}

.proc-filter.active {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--surface);
  font-weight: 600;
}

.proc-filter:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.proc-list {
  display: grid;
  gap: 16px;
  margin-top: 16px;
}

.proc-card {
  padding: clamp(18px, 2.2vw, 26px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.proc-card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.proc-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.proc-title-row h2 {
  margin: 0;
  font-size: clamp(20px, 2.2vw, 25px);
  line-height: 1.3;
}

.proc-chip {
  display: inline-flex;
  align-items: center;
  padding: 2px 9px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--muted-strong);
  font-size: 12px;
  line-height: 1.6;
  white-space: nowrap;
}

.proc-chip.is-alive {
  border-color: var(--accent);
  color: var(--accent);
  font-weight: 600;
}

.proc-heading {
  min-width: 0;
}

.proc-head-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-shrink: 0;
}

.proc-toggle {
  height: 34px;
  padding: 0 13px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--accent-strong);
  font: inherit;
  font-size: 13px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}

.proc-toggle:hover {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.proc-toggle:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.proc-card:not(.is-open) {
  padding: 16px 20px;
}

.proc-details {
  padding-top: 2px;
}

.proc-summary {
  margin: 8px 0 0;
  color: var(--ink-soft);
  font-size: 15px;
  line-height: 1.7;
}

.proc-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr);
  gap: 18px;
  margin-top: 14px;
}

.proc-main h3 {
  margin: 14px 0 0;
  color: var(--muted-strong);
  font-size: 13px;
  font-weight: 700;
  letter-spacing: 0.04em;
}

.proc-main h3:first-child {
  margin-top: 0;
}

.proc-steps {
  display: grid;
  gap: 8px;
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
}

.proc-steps li {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  color: var(--ink);
  font-size: 14.5px;
  line-height: 1.65;
}

.proc-step-num {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 24px;
  height: 24px;
  margin-top: 1px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 13px;
  font-weight: 700;
}

.proc-materials {
  margin: 8px 0 0;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink);
  font-size: 14px;
  line-height: 1.65;
}

.proc-side {
  display: grid;
  align-content: start;
  gap: 10px;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.proc-fact span,
.proc-sources span {
  display: block;
  margin-bottom: 2px;
  color: var(--muted-strong);
  font-size: 12.5px;
}

.proc-fact strong {
  display: block;
  color: var(--ink);
  font-size: 14px;
  font-weight: 600;
  line-height: 1.55;
  word-break: break-word;
}

.proc-sources a {
  display: block;
  margin-top: 4px;
  color: var(--accent-strong);
  font-size: 13px;
  line-height: 1.55;
  text-decoration: underline;
  word-break: break-word;
}

.proc-region {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  margin: 14px 0 0;
  padding-top: 12px;
  border-top: 1px dashed var(--line);
  color: var(--muted-strong);
  font-size: 13.5px;
  line-height: 1.65;
}

.proc-region :deep(svg) {
  flex-shrink: 0;
  margin-top: 3px;
  color: var(--clay);
}

.proc-boundary {
  margin: 18px 0 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.7;
}

.proc-inline-link {
  border: 0;
  background: none;
  color: var(--accent-strong);
  font: inherit;
  font-weight: 600;
  text-decoration: underline;
  cursor: pointer;
}

@media (max-width: 760px) {
  .proc-grid {
    grid-template-columns: 1fr;
  }

  .proc-card-head {
    flex-direction: column;
  }

  .proc-head-actions {
    width: 100%;
    justify-content: space-between;
  }
}

@media print {
  .proc-toolbar,
  .proc-boundary,
  .proc-toggle {
    display: none;
  }

  .proc-details {
    display: block !important;
  }

  .proc-card {
    break-inside: auto;
    box-shadow: none;
  }
}
</style>
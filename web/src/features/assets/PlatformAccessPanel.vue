<script setup lang="ts">
import { computed, ref, watch } from "vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import { useI18n } from "@/platform/i18n";
import { platformEntry } from "./platformLinks";

interface GuideStep {
  zh: string;
  en: string;
}

interface PanelCopy {
  panelAria: string;
  kicker: string;
  title: string;
  note: string;
  open: string;
  stepsTitle: string;
  whyTitle: string;
  why1: string;
  why2: string;
  why3: string;
  foot: string;
  upload: string;
}

const props = defineProps<{
  platform?: string | null;
}>();

const { locale } = useI18n();
const entry = computed(() => platformEntry(props.platform));
const isEnglish = computed(() => locale.value === "en-US");
const hasPlatform = computed(() => Boolean(props.platform && props.platform.trim() && props.platform !== "未分类"));
const copy = ref<PanelCopy | null>(null);
const steps = ref<GuideStep[]>([]);

async function load(id: string) {
  copy.value = null;
  steps.value = [];
  if (typeof fetch !== "function") return;
  try {
    const response = await fetch("/platform-guides.json", { cache: "force-cache" });
    if (!response.ok) return;
    const data = (await response.json()) as Record<string, unknown>;
    if (entry.value?.id !== id) return;
    const packs = data._copy as Record<string, PanelCopy> | undefined;
    const pack = packs?.[isEnglish.value ? "en" : "zh"];
    if (pack) copy.value = pack;
    steps.value = Array.isArray(data[id]) ? (data[id] as GuideStep[]) : [];
  } catch {
    // In a unit-test DOM without fetch the official link and fallback text
    // still render; the full guide loads from the same origin in a browser.
  }
}

watch(() => entry.value?.id, (id) => { if (id) void load(id); }, { immediate: true });

function tx(template: string, platform?: string): string {
  return template.replaceAll("{platform}", platform ?? "");
}

function stepText(step: GuideStep): string {
  return isEnglish.value ? step.en : step.zh;
}
</script>

<template>
  <section v-if="entry" class="platform-panel" :aria-label="copy ? tx(copy.panelAria, entry.label) : entry.label">
    <div class="platform-head">
      <div class="platform-copy">
        <span class="platform-kicker">
          <AppIcon name="shield" :size="13" />
          {{ copy ? copy.kicker : (isEnglish ? "Official platform entry · no proxy login" : "官方平台入口 · 不代登录") }}
        </span>
        <h2>{{ copy ? tx(copy.title, entry.label) : entry.label }}</h2>
        <p v-if="copy">{{ copy.note }}</p>
        <p v-else>{{ isEnglish ? "Sign in yourself on the official site; we never receive your password, code or cookie." : "你本人在官方 App/官网登录；我们不接收密码、验证码或 Cookie。" }}</p>
      </div>
      <a
        class="platform-open"
        :href="entry.officialUrl"
        target="_blank"
        rel="noopener noreferrer"
        :aria-label="copy ? tx(copy.open, entry.label) : (isEnglish ? `Open ${entry.label} official entry` : `打开${entry.label}官方入口`)"
      >
        {{ copy ? tx(copy.open, entry.label) : (isEnglish ? "Open official entry" : "打开官方入口") }}
        <AppIcon name="external" :size="14" />
      </a>
    </div>

    <div v-if="copy && steps.length" class="platform-steps">
      <strong>{{ copy.stepsTitle }}</strong>
      <ol>
        <li v-for="(step, index) in steps" :key="index">{{ stepText(step) }}</li>
      </ol>
    </div>

    <details v-if="copy" class="platform-why">
      <summary>{{ copy.whyTitle }}</summary>
      <p>{{ copy.why1 }}</p>
      <p>{{ copy.why2 }}</p>
      <p>{{ copy.why3 }}</p>
    </details>

    <p v-if="copy" class="platform-foot">
      {{ copy.foot }}
      <a href="#asset-attachments">{{ copy.upload }}</a>
    </p>
  </section>

  <p v-else-if="hasPlatform" class="platform-unknown">
    <AppIcon name="info" :size="14" />
    <span>{{ isEnglish ? "No official entry is listed for this platform. Open the official app or a known website; never enter a password on ads or third-party pages." : "未收录该平台的官方入口；请从官方 App 或已知官网进入，勿在广告页或第三方页面输入密码。" }}</span>
  </p>
</template>

<style scoped>
.platform-panel {
  display: grid;
  gap: 14px;
  min-width: 0;
  margin: 0 0 18px;
  padding: 18px 20px;
  border: 1px solid color-mix(in srgb, var(--accent) 28%, var(--line));
  border-radius: var(--radius-md);
  background: color-mix(in srgb, var(--accent) 5%, var(--surface));
}

.platform-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}

.platform-copy {
  min-width: 0;
  flex: 1 1 260px;
}

.platform-kicker {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--accent-strong);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.06em;
}

.platform-copy h2 {
  margin: 6px 0 0;
  font-family: var(--font-display);
  font-size: 22px;
  font-weight: 500;
  line-height: 1.25;
}

.platform-copy p {
  margin: 6px 0 0;
  color: var(--muted-strong);
  font-size: 14px;
  line-height: 1.6;
}

.platform-open {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  flex: 0 0 auto;
  min-height: 40px;
  max-width: 100%;
  padding: 8px 14px;
  border: 1px solid var(--accent-strong);
  border-radius: var(--radius-sm);
  background: var(--accent-strong);
  color: var(--accent-fg, #fff);
  font-size: 14px;
  font-weight: 600;
  line-height: 1.3;
  text-align: center;
}

.platform-open:hover {
  filter: brightness(1.06);
}

.platform-steps {
  min-width: 0;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
}

.platform-steps strong {
  color: var(--ink);
  font-size: 14px;
}

.platform-steps ol {
  display: grid;
  gap: 6px;
  margin: 8px 0 0;
  padding-left: 20px;
  color: var(--ink-soft);
  font-size: 13.5px;
  line-height: 1.6;
}

.platform-steps li {
  color: var(--ink-soft);
}

.platform-why {
  min-width: 0;
  color: var(--ink-soft);
  font-size: 13.5px;
  line-height: 1.6;
}

.platform-why summary {
  min-height: 32px;
  cursor: pointer;
  color: var(--accent-strong);
  font-weight: 600;
}

.platform-why p {
  margin: 6px 0 0;
  color: var(--muted-strong);
}

.platform-foot {
  margin: 0;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.55;
}

.platform-foot a {
  display: inline-flex;
  align-items: center;
  min-height: 28px;
  color: var(--accent-strong);
  font-weight: 600;
  text-decoration: underline;
}

.platform-unknown {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  margin: 0 0 16px;
  padding: 10px 12px;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-sm);
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.55;
}

.platform-unknown :deep(svg) {
  flex: 0 0 auto;
  margin-top: 2px;
}

@media (max-width: 520px) {
  .platform-panel {
    padding: 15px 14px;
  }

  .platform-open {
    width: 100%;
  }
}
</style>
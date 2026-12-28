<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import { formatDateTime } from "@/shared/format";
import type { ReleaseVerifier, ReleaseView } from "@/platform/types";

const emit = defineEmits<{ (event: "changed"): void }>();
const { locale } = useI18n();
const isEnglish = computed(() => locale.value === "en-US");

const copy = computed(() =>
  isEnglish.value
    ? {
        eyebrow: "Trusted release",
        title: "Verifier confirmation + cooling window",
        desc: "When a check-in is missed and the waiting periods end, the family link does not open immediately. Named verifiers must confirm first, then a cooling window must pass. Any check-in cancels the release and revokes links.",
        enabled: "Enable trusted release gate",
        quorum: "Required confirmations",
        cooling: "Cooling window",
        verifiers: "Verifiers",
        add: "Add verifier",
        name: "Name",
        relation: "Relationship",
        email: "Email",
        phone: "Phone",
        namePlaceholder: "e.g. Ms. Wang",
        relationPlaceholder: "Colleague / neighbor",
        emailPlaceholder: "name@example.com",
        phonePlaceholder: "Phone (if no email)",
        save: "Save trusted release",
        saving: "Saving…",
        saved: "Trusted release settings saved.",
        noVerifiers: "No verifiers yet. Add at least one before enabling.",
        stateIdle: "Ready, waiting for trigger",
        stateOff: "Disabled",
        stateAwaiting: "Waiting for verifier confirmation",
        stateCooldown: "Cooling window",
        stateReleased: "Released",
        stateDeclined: "Paused: a verifier declined",
        quorumOne: "1 person",
        quorumTwo: "2 people",
        quorumUnit: "person(s)",
        coolingUnit: "hours",
        confirmLink: "Copy confirmation link",
        copylinkDone: "Confirmation link copied.",
        copyFailed: "Could not copy — long-press the link instead.",
        verifyLink: "Verifier confirmation link",
        confirmedAt: "Confirmed",
        declinedAt: "Declined",
        pending: "Pending",
        quorumHint: "2 confirmations requires at least two verifiers.",
        enabledHint: "Strongly recommended: your family link then needs a human witness before release.",
        cooling0: "0 hours (immediate after quorum)",
        cooling24: "24 hours",
        cooling48: "48 hours",
        cooling72: "72 hours (recommended)",
        cooling168: "7 days",
        needVerifier: "An enabled gate needs at least the selected number of verifiers with a name and email or phone.",
        errorSave: "Could not save trusted release settings.",
        errorLoad: "Could not load trusted release settings.",
      }
    : {
        eyebrow: "可信释放",
        title: "见证人确认 + 冷却期",
        desc: "签到超期并走完等待期后，不会立刻打开家人领取链接：先由指定的见证人确认，再经过冷却期才释放。持有人任何一次签到都会取消本轮释放并撤销链接。",
        enabled: "启用可信释放门槛",
        quorum: "需要确认人数",
        cooling: "释放前冷却期",
        verifiers: "见证人",
        add: "添加见证人",
        name: "姓名",
        relation: "与持有人关系",
        email: "邮箱",
        phone: "电话",
        namePlaceholder: "例如：王阿姨",
        relationPlaceholder: "同事 / 邻居 / 亲友",
        emailPlaceholder: "name@example.com",
        phonePlaceholder: "没有邮箱时填电话",
        save: "保存可信释放设置",
        saving: "保存中…",
        saved: "可信释放设置已保存。",
        noVerifiers: "还没有见证人；启用前至少添加一位。",
        stateIdle: "已就绪，等待触发",
        stateOff: "未启用",
        stateAwaiting: "等待见证人确认",
        stateCooldown: "冷却期",
        stateReleased: "已释放",
        stateDeclined: "已暂停：见证人拒绝",
        quorumOne: "1 人",
        quorumTwo: "2 人",
        quorumUnit: "人",
        coolingUnit: "小时",
        confirmLink: "复制确认链接",
        copylinkDone: "见证人确认链接已复制。",
        copyFailed: "复制失败，请长按链接手动复制。",
        verifyLink: "见证人确认链接",
        confirmedAt: "已确认",
        declinedAt: "已拒绝",
        pending: "待确认",
        quorumHint: "选 2 人确认时至少需要两位见证人。",
        enabledHint: "强烈建议开启：开启后家人领取链接必须经过一位真实见证人确认才能释放。",
        cooling0: "0 小时（达到门槛后立即）",
        cooling24: "24 小时",
        cooling48: "48 小时",
        cooling72: "72 小时（推荐）",
        cooling168: "7 天",
        needVerifier: "启用可信释放时，至少需要满足确认门槛的见证人，且每位填写姓名与邮箱/电话。",
        errorSave: "保存可信释放设置失败。",
        errorLoad: "读取可信释放设置失败。",
      },
);

interface VerifierDraft {
  id?: string;
  name: string;
  relation: string;
  email: string;
  phone: string;
}

const release = ref<ReleaseView | null>(null);
const loading = ref(true);
const busy = ref(false);
const error = ref("");
const notice = ref("");
const copiedId = ref("");
const form = reactive({
  enabled: false,
  quorum: 1,
  coolingHours: 72,
  verifiers: [] as VerifierDraft[],
});

function hydrate(view: ReleaseView) {
  release.value = view;
  form.enabled = view.enabled;
  form.quorum = view.quorum;
  form.coolingHours = view.coolingHours;
  form.verifiers = view.verifiers.map((v: ReleaseVerifier) => ({
    id: v.id,
    name: v.name,
    relation: v.relation,
    email: v.email,
    phone: v.phone,
  }));
}

async function load() {
  loading.value = true;
  error.value = "";
  try {
    const envelope = await platformClient.getRelease();
    if (envelope.success && envelope.data) hydrate(envelope.data);
    else error.value = envelope.message || copy.value.errorLoad;
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : copy.value.errorLoad;
  } finally {
    loading.value = false;
  }
}

function addVerifier() {
  if (form.verifiers.length >= 3) return;
  form.verifiers.push({ name: "", relation: "", email: "", phone: "" });
}

function removeVerifier(index: number) {
  form.verifiers.splice(index, 1);
  if (form.quorum > Math.max(1, form.verifiers.length)) form.quorum = 1;
}

async function save() {
  error.value = "";
  notice.value = "";
  const valid = form.verifiers.filter((v) => v.name.trim() && (v.email.trim() || v.phone.trim()));
  if (form.enabled && valid.length < form.quorum) {
    error.value = copy.value.needVerifier;
    return;
  }
  for (const v of form.verifiers) {
    if (!v.name.trim() && !v.email.trim() && !v.phone.trim()) continue;
    if (!v.name.trim()) {
      error.value = copy.value.needVerifier;
      return;
    }
    if (!v.email.trim() && !v.phone.trim()) {
      error.value = copy.value.needVerifier;
      return;
    }
    if (v.email.trim() && (!v.email.includes("@") || !v.email.split("@")[1]?.includes("."))) {
      error.value = isEnglish.value ? "Verifier email format is invalid." : "见证人邮箱格式不正确。";
      return;
    }
  }
  busy.value = true;
  try {
    const envelope = await platformClient.configureRelease({
      enabled: form.enabled,
      quorum: form.quorum,
      coolingHours: form.coolingHours,
      verifiers: form.verifiers
        .filter((v) => v.name.trim() || v.email.trim() || v.phone.trim())
        .map((v) => ({
          ...(v.id ? { id: v.id } : {}),
          name: v.name.trim(),
          relation: v.relation.trim(),
          email: v.email.trim(),
          phone: v.phone.trim(),
        })),
    });
    if (!envelope.success || !envelope.data) {
      error.value = envelope.message || copy.value.errorSave;
      return;
    }
    hydrate(envelope.data);
    notice.value = copy.value.saved;
    emit("changed");
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : copy.value.errorSave;
  } finally {
    busy.value = false;
  }
}

const stateLabel = computed(() => {
  const view = release.value;
  if (!view || !view.enabled) return copy.value.stateOff;
  switch (view.state) {
    case "awaiting":
      return `${copy.value.stateAwaiting}（${view.confirmedCount}/${view.quorum}）`;
    case "cooldown":
      return view.releaseAt
        ? `${copy.value.stateCooldown} · ${formatDateTime(view.releaseAt, locale.value, true)}`
        : copy.value.stateCooldown;
    case "released":
      return copy.value.stateReleased;
    case "declined":
      return copy.value.stateDeclined;
    default:
      return copy.value.stateIdle;
  }
});

const stateTone = computed(() => {
  const state = release.value?.state;
  if (!release.value?.enabled) return "planned";
  if (state === "released") return "ready";
  if (state === "declined") return "warn";
  if (state === "awaiting" || state === "cooldown") return "planned";
  return "ready";
});

function verifierUrl(verifier: ReleaseVerifier): string {
  if (/^https?:\/\//.test(verifier.verifyUrl)) return verifier.verifyUrl;
  const origin = typeof window !== "undefined" ? window.location.origin : "";
  return `${origin}${verifier.verifyUrl.startsWith("/") ? "" : "/"}${verifier.verifyUrl}`;
}

async function copyVerifierLink(verifier: ReleaseVerifier) {
  const url = verifierUrl(verifier);
  try {
    if (navigator.clipboard?.writeText) await navigator.clipboard.writeText(url);
    else throw new Error("no clipboard");
    copiedId.value = verifier.id;
    notice.value = copy.value.copylinkDone;
    window.setTimeout(() => {
      if (copiedId.value === verifier.id) copiedId.value = "";
    }, 1800);
  } catch {
    error.value = copy.value.copyFailed;
  }
}

function verifierState(v: ReleaseVerifier): string {
  if (v.confirmedAt) return `${copy.value.confirmedAt} · ${formatDateTime(v.confirmedAt, locale.value, true)}`;
  if (v.declinedAt) return `${copy.value.declinedAt} · ${formatDateTime(v.declinedAt, locale.value, true)}`;
  return copy.value.pending;
}

onMounted(load);
</script>

<template>
  <SectionCard :title="copy.title" :subtitle="copy.desc" class="trusted-release">
    <div class="tr-head">
      <span class="tr-eyebrow">{{ copy.eyebrow }}</span>
      <StatusPill :tone="stateTone" :label="stateLabel" />
    </div>

    <div v-if="loading" class="tr-skeleton" aria-hidden="true"></div>
    <template v-else>
      <p v-if="error" class="tr-error" role="alert">{{ error }}</p>
      <p v-if="notice" class="tr-notice" role="status">{{ notice }}</p>

      <div class="tr-grid">
        <label class="tr-check">
          <input v-model="form.enabled" type="checkbox" />
          <span><strong>{{ copy.enabled }}</strong><small>{{ copy.enabledHint }}</small></span>
        </label>
        <label class="tr-field">
          <span>{{ copy.quorum }}</span>
          <select v-model.number="form.quorum">
            <option :value="1">{{ copy.quorumOne }}</option>
            <option :value="2">{{ copy.quorumTwo }}</option>
          </select>
          <small>{{ copy.quorumHint }}</small>
        </label>
        <label class="tr-field">
          <span>{{ copy.cooling }}</span>
          <select v-model.number="form.coolingHours">
            <option :value="0">{{ copy.cooling0 }}</option>
            <option :value="24">{{ copy.cooling24 }}</option>
            <option :value="48">{{ copy.cooling48 }}</option>
            <option :value="72">{{ copy.cooling72 }}</option>
            <option :value="168">{{ copy.cooling168 }}</option>
          </select>
        </label>
      </div>

      <div class="tr-verifiers-head">
        <h3>{{ copy.verifiers }}（{{ form.verifiers.length }}/3）</h3>
        <AppButton size="sm" variant="ghost" :disabled="form.verifiers.length >= 3" @click="addVerifier">
          <AppIcon name="plus" :size="14" />{{ copy.add }}
        </AppButton>
      </div>
      <p v-if="!form.verifiers.length" class="tr-empty">{{ copy.noVerifiers }}</p>
      <div v-else class="tr-verifiers">
        <div v-for="(v, index) in form.verifiers" :key="v.id ?? `new-${index}`" class="tr-verifier">
          <div class="tr-verifier-row">
            <label class="tr-field">
              <span>{{ copy.name }}</span>
              <input v-model="v.name" type="text" maxlength="80" :placeholder="copy.namePlaceholder" autocomplete="off" />
            </label>
            <label class="tr-field">
              <span>{{ copy.relation }}</span>
              <input v-model="v.relation" type="text" maxlength="80" :placeholder="copy.relationPlaceholder" autocomplete="off" />
            </label>
            <label class="tr-field">
              <span>{{ copy.email }}</span>
              <input v-model="v.email" type="email" maxlength="254" :placeholder="copy.emailPlaceholder" autocomplete="off" />
            </label>
            <label class="tr-field">
              <span>{{ copy.phone }}</span>
              <input v-model="v.phone" type="tel" maxlength="40" :placeholder="copy.phonePlaceholder" autocomplete="off" />
            </label>
            <button type="button" class="tr-remove" :aria-label="copy.verifiers" @click="removeVerifier(index)">×</button>
          </div>
          <div v-if="release && release.verifiers[index]" class="tr-verifier-live">
            <span class="tr-vstate">{{ verifierState(release.verifiers[index]) }}</span>
            <code class="tr-link">{{ verifierUrl(release.verifiers[index]) }}</code>
            <button type="button" class="tr-copy" @click="copyVerifierLink(release.verifiers[index])">
              {{ copiedId === release.verifiers[index].id ? "✓" : copy.confirmLink }}
            </button>
          </div>
        </div>
      </div>

      <div class="tr-actions">
        <AppButton variant="primary" :disabled="busy" @click="save">
          {{ busy ? copy.saving : copy.save }}
        </AppButton>
      </div>
    </template>
  </SectionCard>
</template>

<style scoped>
.trusted-release { margin-top: 22px; }
.tr-title { display: inline-flex; align-items: center; gap: 8px; }
.tr-head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 14px; }
.tr-eyebrow { color: var(--muted-strong); font-size: 11px; font-weight: 700; letter-spacing: 0.14em; text-transform: uppercase; }
.tr-grid { display: grid; grid-template-columns: 1.4fr 1fr 1fr; gap: 12px; }
.tr-check { display: flex; align-items: flex-start; gap: 10px; padding: 12px 14px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface-soft); cursor: pointer; }
.tr-check input { width: 18px; height: 18px; margin-top: 2px; accent-color: var(--accent); }
.tr-check strong { display: block; color: var(--ink); font-size: 14px; }
.tr-check small, .tr-field small { display: block; margin-top: 2px; color: var(--muted-strong); font-size: 12px; line-height: 1.5; }
.tr-field { display: flex; flex-direction: column; gap: 5px; color: var(--ink-soft); font-size: 12.5px; font-weight: 600; }
.tr-field input, .tr-field select { width: 100%; min-height: 40px; padding: 8px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font: inherit; font-size: 13.5px; font-weight: 400; }
.tr-field select:focus-visible, .tr-field input:focus-visible, .tr-copy:focus-visible, .tr-remove:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.tr-verifiers-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; margin: 18px 0 8px; }
.tr-verifiers-head h3 { margin: 0; color: var(--ink); font-size: 14.5px; }
.tr-empty { margin: 0; padding: 14px; border: 1px dashed var(--line); border-radius: var(--radius-sm); color: var(--muted-strong); font-size: 13.5px; }
.tr-verifiers { display: grid; gap: 10px; }
.tr-verifier { padding: 12px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface); }
.tr-verifier-row { display: grid; grid-template-columns: 1fr 1fr 1.2fr 1fr auto; align-items: end; gap: 8px; }
.tr-remove { width: 34px; height: 40px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface-soft); color: var(--muted-strong); font-size: 20px; line-height: 1; cursor: pointer; }
.tr-verifier-live { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 10px; padding-top: 10px; border-top: 1px dashed var(--line); }
.tr-vstate { color: var(--ink-soft); font-size: 12.5px; }
.tr-link { flex: 1 1 200px; overflow-wrap: anywhere; color: var(--muted-strong); font-size: 11.5px; }
.tr-copy { min-height: 34px; padding: 0 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface-soft); color: var(--accent-strong); font: inherit; font-size: 12.5px; font-weight: 600; cursor: pointer; }
.tr-actions { display: flex; justify-content: flex-end; margin-top: 16px; }
.tr-error { margin: 0 0 12px; padding: 10px 12px; border: 1px solid #e3c6bd; border-radius: 8px; background: #fbf1ee; color: #8a2f16; font-size: 13.5px; }
.tr-notice { margin: 0 0 12px; padding: 10px 12px; border: 1px solid #c9dfd0; border-radius: 8px; background: #eef7f1; color: #1f5c3a; font-size: 13.5px; }
.tr-skeleton { height: 120px; border-radius: var(--radius-sm); background: var(--surface-soft); }
@media (max-width: 860px) { .tr-grid { grid-template-columns: 1fr; } .tr-verifier-row { grid-template-columns: 1fr 1fr; } .tr-remove { width: 100%; grid-column: 1 / -1; height: 34px; } }
@media print { .tr-actions, .tr-copy, .tr-verifiers-head :deep(button) { display: none; } }
</style>

<script setup lang="ts">
import { computed, defineAsyncComponent, nextTick, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import PageHeader from "@/shared/ui/PageHeader.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { platformClient } from "@/platform/client";
import VaultSetup from "@/app/VaultSetup.vue";
import { ui } from "@/platform/ui";
import { useI18n } from "@/platform/i18n";
import { useResource } from "@/platform/useResource";
import { formatDateTime } from "@/shared/format";
import { loadAudit, loadConnections, loadSecurity } from "./api";
import type { AuditItem, AuditVerifyResult, ConnectionItem, ConnectionKind, ConnectionStatus, ConnectionUpsertInput } from "@/platform/types";

const route = useRoute();
const router = useRouter();
const { t, locale } = useI18n();
const { data: security, loading: securityLoading, error: securityError, reload: reloadSecurity } = useResource(loadSecurity);
const setupOpen = ref(false);
const setupDone = ref(false);
function onVaultSetupDone() {
  setupOpen.value = false;
  setupDone.value = true;
  ui.securityConfigured = true;
  ui.setupRequired = false;
  void reloadSecurity();
}
const AUDIT_KINDS = [
  "asset.create",
  "asset.update",
  "asset.delete",
  "asset.attachment.create",
  "asset.attachment.delete",
  "policy.provenance.set",
  "policy.sync",
  "deliver.export",
  "deliver.handoff.passcode",
  "deliver.handoff.revoke",
  "handoff.access",
  "handoff.passcode_failed",
  "trigger.checkin",
  "trigger.configure",
  "trigger.evaluate",
  "backup.create",
  "backup.export",
  "backup.import",
  "backup.restore",
  "connection.upsert",
  "connection.test",
  "connection.delete",
  "security.init",
  "security.unlock",
  "security.lock",
  "security.recover",
  "demo.load",
  "demo.reset",
  "demo.trigger",
  "agent.run.start",
  "agent.approval.decide",
];
const auditKind = ref("");
const audit = useResource(() => loadAudit({ limit: 20, ...(auditKind.value ? { kind: auditKind.value } : {}) }));
const auditMore = ref<AuditItem[]>([]);
const auditNextCursor = ref("");
const auditMoreLoaded = ref(false);
const auditMoreBusy = ref(false);
const auditItems = computed(() => [...(audit.data.value?.items ?? []), ...auditMore.value]);
const auditCursor = computed(() =>
  auditMoreLoaded.value ? auditNextCursor.value : (audit.data.value?.nextCursor ?? ""),
);
function changeAuditKind() {
  auditMore.value = [];
  auditNextCursor.value = "";
  auditMoreLoaded.value = false;
  void audit.reload();
}
async function loadMoreAudit() {
  if (auditMoreBusy.value || !auditCursor.value) return;
  auditMoreBusy.value = true;
  try {
    const envelope = await loadAudit({
      limit: 20,
      cursor: auditCursor.value,
      ...(auditKind.value ? { kind: auditKind.value } : {}),
    });
    if (envelope.success && envelope.data) {
      auditMoreLoaded.value = true;
      auditMore.value = [...auditMore.value, ...envelope.data.items];
      auditNextCursor.value = envelope.data.nextCursor ?? "";
    }
  } finally {
    auditMoreBusy.value = false;
  }
}
const auditVerify = ref<AuditVerifyResult | null>(null);
const auditVerifyBusy = ref(false);
const auditVerifyError = ref("");
const auditVerifyIssue = computed(
  () => !!auditVerify.value && (!auditVerify.value.chainValid || auditVerify.value.anchorStatus === "rollback"),
);
const auditVerifyRollback = computed(
  () => !!auditVerify.value && auditVerify.value.chainValid && auditVerify.value.anchorStatus === "rollback",
);
const auditVerifyLine = computed(() => {
  const result = auditVerify.value;
  if (!result) return "";
  if (!result.chainValid) {
    return t("settings.audit.verifyBroken", { id: result.brokenAt ?? "?" });
  }
  if (result.anchorStatus === "rollback") {
    return t("settings.audit.verifyRollback", { anchor: result.anchorId ? `#${result.anchorId}` : "—" });
  }
  const head = result.headId ? `#${result.headId}` : "—";
  const line = t("settings.audit.verifyPass", { checked: result.checked, head });
  if (!result.anchorId || result.anchorStatus === "none") return line;
  const anchor = `#${result.anchorId}`;
  const suffix =
    result.anchorStatus === "reanchored"
      ? t("settings.audit.reanchored", { anchor })
      : t("settings.audit.anchored", { anchor });
  return `${line} · ${suffix}`;
});
async function verifyAuditChain() {
  if (auditVerifyBusy.value) return;
  auditVerifyBusy.value = true;
  auditVerifyError.value = "";
  try {
    const envelope = await platformClient.verifyAudit();
    if (envelope.success && envelope.data) {
      auditVerify.value = envelope.data;
    } else {
      auditVerifyError.value = envelope.message || t("settings.audit.verifyFail");
    }
  } finally {
    auditVerifyBusy.value = false;
  }
}
async function acceptAuditAnchor() {
  if (auditVerifyBusy.value) return;
  auditVerifyBusy.value = true;
  auditVerifyError.value = "";
  try {
    const envelope = await platformClient.reanchorAudit();
    if (envelope.success && envelope.data) {
      auditVerify.value = envelope.data;
      auditMore.value = [];
      auditNextCursor.value = "";
      auditMoreLoaded.value = false;
      void audit.reload();
    } else {
      auditVerifyError.value = envelope.message || t("settings.audit.verifyFail");
    }
  } finally {
    auditVerifyBusy.value = false;
  }
}
const {
  data: connections,
  loading: connectionsLoading,
  error: connectionsLoadError,
  reload: reloadConnections,
  refresh: refreshConnections,
} = useResource(loadConnections);
const LocalModelsPanel = defineAsyncComponent(() => import("./LocalModelsPanel.vue"));
const HarnessPanel = defineAsyncComponent(() => import("./HarnessPanel.vue"));
const BackupPanel = defineAsyncComponent(() => import("./BackupPanel.vue"));
const SharesPanel = defineAsyncComponent(() => import("./SharesPanel.vue"));
const CONNECTION_KIND_LABELS: Record<ConnectionKind, { zh: string; en: string }> = {
  llm: { zh: "LLM", en: "LLM" },
  policy: { zh: "政策", en: "Policy" },
  smtp: { zh: "SMTP", en: "SMTP" },
  imap: { zh: "IMAP", en: "IMAP" },
  heartbeat: { zh: "心跳", en: "Heartbeat" },
  webhook: { zh: "Webhook", en: "Webhook" },
  feishu: { zh: "飞书", en: "Feishu" },
  wecom: { zh: "企业微信", en: "WeCom" },
  mcp: { zh: "MCP 服务器", en: "MCP server" },
};
const CONNECTION_STATUS_LABELS: Record<ConnectionStatus, { zh: string; en: string }> = {
  unconfigured: { zh: "未配置", en: "Unconfigured" },
  ok: { zh: "正常", en: "OK" },
  degraded: { zh: "降级", en: "Degraded" },
  error: { zh: "错误", en: "Error" },
  disabled: { zh: "已停用", en: "Disabled" },
};
const connectionCopy = computed(() =>
  locale.value === "zh-CN"
    ? {
        test: "测试",
        testing: "测试中…",
        tokenRequired: "缺少平台写令牌：到“安全与数据”填写 DIGILEGACY_API_TOKEN。",
        add: "新增连接",
        edit: "编辑",
        remove: "删除",
        save: "保存",
        saving: "保存中…",
        cancel: "取消",
        name: "名称",
        kind: "类型",
        endpoint: "连接地址",
        endpointHint: "HTTP 类型填完整 URL；SMTP/IMAP 填 host:port。",
        llmHint: "OpenAI 兼容地址，末尾通常带 /v1。本机模型直接填 http://127.0.0.1:端口/v1；局域网另一台电脑需在服务端设置 DIGILEGACY_ALLOW_PRIVATE_NETWORK=1。",
        llmPresets: "本机预设",
        model: "模型",
        modelHint: "OpenAI 兼容模型名（云端如 agnes-3.0-flash；本机如 qwen2.5:1.5b）；可先点“拉取真实模型”。",
        discoverModels: "拉取真实模型",
        discoveringModels: "拉取中…",
        modelsFound: "已发现 {n} 个模型，点下拉框选择",
        modelsEmpty: "没有发现模型；可手动填写模型名",
        token: "凭据 / API Key",
        tokenHint: "云端 API 填你自己的 Key；本机 Ollama / LM Studio / llama.cpp 可留空。编辑时需重新填写地址与凭据，旧值不回显。",
        tokenPlaceholder: "可留空（本机模型无需 Key）",
        username: "用户名",
        from: "发件人",
        security: "加密方式",
        enabled: "启用",
        envReadonly: "环境变量连接只读",
        editHint: "编辑已保存连接需要重新填写地址与凭据；模型可保留。",
        configKeyMissing: "服务端未配置连接配置密钥；请设置 DIGILEGACY_CONFIG_KEY_FILE 或 DIGILEGACY_DB_KEY_FILE。",
        deleteConfirm: "确定删除这条连接配置？",
        formTitleAdd: "新增连接",
        formTitleEdit: "编辑连接",
      }
    : {
        test: "Test",
        testing: "Testing…",
        tokenRequired: "Missing platform write token: fill DIGILEGACY_API_TOKEN in Security & data.",
        add: "Add connection",
        edit: "Edit",
        remove: "Delete",
        save: "Save",
        saving: "Saving…",
        cancel: "Cancel",
        name: "Label",
        kind: "Kind",
        endpoint: "Endpoint",
        endpointHint: "HTTP kinds use a full URL; SMTP/IMAP use host:port.",
        llmHint: "OpenAI-compatible endpoint, usually ending in /v1. Local models: http://127.0.0.1:PORT/v1. A model on another LAN computer needs DIGILEGACY_ALLOW_PRIVATE_NETWORK=1 on the server.",
        llmPresets: "Local presets",
        model: "Model",
        modelHint: "OpenAI-compatible model name (cloud: agnes-3.0-flash; local: qwen2.5:1.5b). Press Pull models first if available.",
        discoverModels: "Pull models",
        discoveringModels: "Pulling…",
        modelsFound: "{n} models found; choose from the dropdown",
        modelsEmpty: "No models returned; enter a model name manually",
        token: "Credential / API key",
        tokenHint: "Cloud APIs use your own key; local Ollama / LM Studio / llama.cpp may leave it blank. Editing requires re-entering the endpoint and credential; old values are never echoed.",
        tokenPlaceholder: "Optional for local models",
        username: "Username",
        from: "From",
        security: "Security",
        enabled: "Enabled",
        envReadonly: "Environment connection is read-only",
        editHint: "Editing a saved connection requires re-entering its endpoint and credential; the model is kept.",
        configKeyMissing: "Server connection key is not configured; set DIGILEGACY_CONFIG_KEY_FILE or DIGILEGACY_DB_KEY_FILE.",
        deleteConfirm: "Delete this connection config?",
        formTitleAdd: "Add connection",
        formTitleEdit: "Edit connection",
      },
);
function connectionKindLabel(kind: ConnectionKind): string {
  const label = CONNECTION_KIND_LABELS[kind] ?? { zh: kind, en: kind };
  return locale.value === "zh-CN" ? label.zh : label.en;
}
function connectionStatusLabel(status: ConnectionStatus): string {
  const label = CONNECTION_STATUS_LABELS[status] ?? { zh: status, en: status };
  return locale.value === "zh-CN" ? label.zh : label.en;
}
function connectionSourceLabel(item: ConnectionItem): string {
  const source = item.source === "env" ? "ENV" : "STORED";
  if (item.kind === "llm" && item.model) return `${item.label} · ${item.model} · ${source}`;
  return `${item.label} · ${source}`;
}
function connectionRowStatus(item: ConnectionItem): string {
  return item.enabled ? connectionStatusLabel(item.lastStatus) : CONNECTION_STATUS_LABELS.disabled[locale.value === "zh-CN" ? "zh" : "en"];
}

const testingId = ref<string | null>(null);
const modelOptions = ref<string[]>([]);
const modelDiscoveryLoading = ref(false);
const modelDiscoveryNotice = ref("");
const connectionNotice = ref("");
const connectionError = ref("");

const connectionFormOpen = ref(false);
const connectionSaving = ref(false);
const connectionFormError = ref("");
const editingConnectionId = ref("");
const connectionForm = ref<{
  kind: ConnectionKind;
  label: string;
  endpoint: string;
  model: string;
  token: string;
  username: string;
  from: string;
  security: "tls" | "starttls" | "none";
  enabled: boolean;
}>({
  kind: "webhook",
  label: "",
  endpoint: "",
  model: "",
  token: "",
  username: "",
  from: "",
  security: "starttls",
  enabled: true,
});
const isMailKind = computed(() => connectionForm.value.kind === "smtp" || connectionForm.value.kind === "imap");
const isLlmKind = computed(() => connectionForm.value.kind === "llm");

function resetConnectionForm() {
  connectionForm.value = {
    kind: "webhook",
    label: "",
    endpoint: "",
    model: "",
    token: "",
    username: "",
    from: "",
    security: "starttls",
    enabled: true,
  };
  editingConnectionId.value = "";
  connectionFormError.value = "";
  modelOptions.value = [];
  modelDiscoveryNotice.value = "";
}

function openAddConnection() {
  resetConnectionForm();
  connectionFormOpen.value = true;
}

const guideNotice = ref("");

function startGuidedConnection(kind: ConnectionKind) {
  resetConnectionForm();
  connectionForm.value.kind = kind;
  connectionForm.value.label = kind === "smtp" ? "work-mail" : kind;
  connectionFormOpen.value = true;
  guideNotice.value = "";
  window.requestAnimationFrame(() => {
    document.getElementById("connection-form")?.scrollIntoView({ behavior: "smooth", block: "start" });
  });
}

async function copyConnectionGuide() {
  const origin = typeof window === "undefined" ? "" : window.location.origin;
  const text =
    locale.value === "zh-CN"
      ? `DigiLegacy 账号接入填写说明
填写入口：${origin}/settings/connections

给填写人：用自己的账号填写，不要把密码或令牌发到群里；平台保存后不会回显凭据。

需要准备：
- SMTP：服务器地址 host:port、用户名、密码或授权码、发件人地址、加密方式（465 用 TLS，587 用 STARTTLS）
- LLM：OpenAI 兼容地址、模型名（如 agnes-3.0-flash / qwen2.5:1.5b）、API Key（本机 Ollama / LM Studio 可留空）
- Webhook：完整 URL、访问令牌（如服务商要求）
- 飞书 / 企业微信：机器人 Webhook 完整 URL

步骤：
1. 在“设置 → 安全与数据”填平台写令牌（向管理员索取，不要发到群里）。
2. 回到“连接”页，点“新增连接”，选择对应类型。
3. 填写名称、地址、凭据；SMTP 还要填用户名、发件人、加密方式。
4. 保存后点“测试”，确认显示 OK。
5. 把连接名称和状态截图交给管理员；不要回传凭据。`
      : `DigiLegacy account setup note
Entry: ${origin}/settings/connections

For the filler: use your own account. Do not post passwords or tokens in chat; the platform never echoes the credential after saving.

Prepare:
- SMTP: host:port, username, password or app password, From address, security (465 uses TLS, 587 uses STARTTLS)
- LLM: OpenAI-compatible endpoint, model name (e.g. agnes-3.0-flash / qwen2.5:1.5b), API key (blank for local Ollama / LM Studio)
- Webhook: full URL and access token if the provider requires one
- Feishu / WeCom: full bot webhook URL

Steps:
1. In Settings → Security & data, enter the platform write token (ask the owner; do not post it in chat).
2. Return to Connections and press Add connection.
3. Fill the label, endpoint and credential; for SMTP also fill username, From and security.
4. Save, press Test, and confirm it reports OK.
5. Send the connection label and status screenshot back; never send the credential.`;
  guideNotice.value = "";
  try {
    if (!navigator.clipboard) throw new Error("clipboard unavailable");
    await navigator.clipboard.writeText(text);
    guideNotice.value = t("settings.connections.guide.copied");
  } catch {
    guideNotice.value = t("settings.connections.guide.copyFailed");
  }
}

function openEditConnection(item: ConnectionItem) {
  resetConnectionForm();
  editingConnectionId.value = item.id;
  connectionForm.value.kind = item.kind;
  connectionForm.value.label = item.label;
  connectionForm.value.model = item.model ?? "";
  connectionForm.value.enabled = item.enabled;
  connectionFormOpen.value = true;
}

function closeConnectionForm() {
  connectionFormOpen.value = false;
  connectionFormError.value = "";
}

const llmPresets = [
  { id: "ollama", label: "Ollama :11434", endpoint: "http://127.0.0.1:11434/v1" },
  { id: "lm-studio", label: "LM Studio :1234", endpoint: "http://127.0.0.1:1234/v1" },
  { id: "llama-cpp", label: "llama.cpp :8080", endpoint: "http://127.0.0.1:8080/v1" },
  { id: "vllm", label: "vLLM :8000", endpoint: "http://127.0.0.1:8000/v1" },
];

function applyLlmPreset(endpoint: string) {
  connectionForm.value.endpoint = endpoint;
  if (!connectionForm.value.label.trim() || connectionForm.value.label.trim() === "default") {
    connectionForm.value.label = "local-llm";
  }
  modelOptions.value = [];
  modelDiscoveryNotice.value = "";
  connectionFormError.value = "";
  void discoverModels();
}

async function discoverModels() {
  if (!isLlmKind.value) return;
  const endpoint = connectionForm.value.endpoint.trim();
  if (!endpoint) {
    modelDiscoveryNotice.value = connectionCopy.value.modelsEmpty;
    return;
  }
  modelDiscoveryLoading.value = true;
  modelDiscoveryNotice.value = "";
  connectionFormError.value = "";
  try {
    const envelope = await platformClient.testConnection({
      kind: "llm",
      endpoint,
      token: connectionForm.value.token.trim() || undefined,
    });
    if (!envelope.success || !envelope.data) {
      connectionFormError.value =
        envelope.code === "AUTH_REQUIRED" || envelope.code === "FORBIDDEN"
          ? connectionCopy.value.tokenRequired
          : envelope.message || envelope.code;
      return;
    }
    const models = envelope.data.models ?? [];
    modelOptions.value = models;
    if (models.length) {
      modelDiscoveryNotice.value = connectionCopy.value.modelsFound.replace("{n}", String(models.length));
      if (!models.includes(connectionForm.value.model)) {
        connectionForm.value.model = models[0] ?? "";
      }
    } else {
      modelDiscoveryNotice.value = connectionCopy.value.modelsEmpty;
    }
  } catch (cause) {
    connectionFormError.value = cause instanceof Error ? cause.message : "error";
  } finally {
    modelDiscoveryLoading.value = false;
  }
}

function setConnectionFormError(message: string) {
  connectionFormError.value = message;
  void nextTick(() => {
    document.querySelector(".connection-error")?.scrollIntoView({ behavior: "smooth", block: "nearest" });
  });
}

const HTTP_CONNECTION_KINDS = new Set<ConnectionKind>([
  "llm",
  "policy",
  "heartbeat",
  "webhook",
  "feishu",
  "wecom",
  "mcp",
]);

async function saveConnection() {
  connectionFormError.value = "";
  connectionNotice.value = "";
  const endpoint = connectionForm.value.endpoint.trim();
  if (!endpoint) {
    setConnectionFormError(t("settings.connections.endpointRequired"));
    return;
  }
  if (HTTP_CONNECTION_KINDS.has(connectionForm.value.kind) && !/^https?:\/\//i.test(endpoint)) {
    setConnectionFormError(t("settings.connections.endpointInvalid"));
    return;
  }
  connectionSaving.value = true;
  try {
    const payload: ConnectionUpsertInput = {
      kind: connectionForm.value.kind,
      label: connectionForm.value.label.trim() || "default",
      endpoint,
      token: connectionForm.value.token.trim() || undefined,
      enabled: connectionForm.value.enabled,
    };
    if (editingConnectionId.value) payload.id = editingConnectionId.value;
    if (connectionForm.value.kind === "llm") {
      payload.model = connectionForm.value.model.trim() || undefined;
    }
    if (connectionForm.value.kind === "smtp" || connectionForm.value.kind === "imap") {
      payload.username = connectionForm.value.username.trim() || undefined;
      payload.from = connectionForm.value.from.trim() || undefined;
      payload.security = connectionForm.value.security;
    }
    const envelope = await platformClient.saveConnection(payload);
    if (!envelope.success || !envelope.data) {
      setConnectionFormError(
        envelope.code === "CONFIG_KEY_MISSING"
          ? connectionCopy.value.configKeyMissing
          : envelope.code === "AUTH_REQUIRED" || envelope.code === "FORBIDDEN"
            ? connectionCopy.value.tokenRequired
            : envelope.message || envelope.code,
      );
      return;
    }
    connectionNotice.value = `${envelope.data.kind} / ${envelope.data.label} · ${t("common.ready")}`;
    connectionFormOpen.value = false;
    await refreshConnections();
  } catch (cause) {
    setConnectionFormError(cause instanceof Error ? cause.message : t("error.generic"));
  } finally {
    connectionSaving.value = false;
  }
}

async function removeConnection(item: ConnectionItem) {
  if (!window.confirm(connectionCopy.value.deleteConfirm)) return;
  connectionNotice.value = "";
  connectionError.value = "";
  try {
    const envelope = await platformClient.deleteConnection(item.id);
    if (!envelope.success) {
      connectionError.value =
        envelope.code === "AUTH_REQUIRED" || envelope.code === "FORBIDDEN"
          ? connectionCopy.value.tokenRequired
          : envelope.message || envelope.code;
      return;
    }
    connectionNotice.value = `${item.kind} / ${item.label} · ${connectionCopy.value.remove}`;
    await reloadConnections();
  } catch (cause) {
    connectionError.value = cause instanceof Error ? cause.message : "error";
  }
}

const writeToken = ref(platformClient.getWriteToken());
const tokenSaved = ref(false);
function saveWriteToken() {
  platformClient.setWriteToken(writeToken.value.trim());
  tokenSaved.value = true;
}
function clearWriteToken() {
  writeToken.value = "";
  platformClient.setWriteToken("");
  tokenSaved.value = true;
}

function connectionTone(status: ConnectionItem["lastStatus"]): "ready" | "degraded" | "danger" | "planned" {
  if (status === "ok") return "ready";
  if (status === "degraded") return "degraded";
  if (status === "error") return "danger";
  return "planned";
}

async function testConnection(item: ConnectionItem) {
  testingId.value = item.id;
  connectionNotice.value = "";
  connectionError.value = "";
  try {
    const envelope = await platformClient.testConnection(
      item.source === "env" ? { kind: item.kind } : { kind: item.kind, id: Number(item.id) },
    );
    if (!envelope.success || !envelope.data) {
      connectionError.value =
        envelope.code === "AUTH_REQUIRED" || envelope.code === "FORBIDDEN"
          ? connectionCopy.value.tokenRequired
          : envelope.message || envelope.code;
      return;
    }
    const result = envelope.data;
    connectionNotice.value = `${result.status} · ${result.latencyMs} ms · ${result.message}`;
    await refreshConnections();
  } catch (cause) {
    connectionError.value = cause instanceof Error ? cause.message : "error";
  } finally {
    testingId.value = null;
  }
}

const sections = ["connections", "security", "harness"] as const;
type Section = (typeof sections)[number];
const sectionLabels: Record<Section, string> = {
  connections: "settings.tab.connections",
  security: "settings.tab.securityData",
  harness: "settings.tab.harness",
};
const active = computed<Section>(() => {
  const value = route.params.section;
  return typeof value === "string" && sections.includes(value as Section) ? (value as Section) : "connections";
});

function go(section: Section) {
  router.push(`/settings/${section}`);
}
</script>

<template>
  <div class="settings-page">
    <PageHeader :eyebrow="t('settings.eyebrow')" :title="t('settings.title')" :description="t('settings.description')" />

    <div class="settings-shell">
      <nav class="settings-tabs" :aria-label="t('settings.title')">
        <button
          v-for="section in sections"
          :key="section"
          type="button"
          class="settings-tab"
          :class="{ active: active === section }"
          @click="go(section)"
        >
          {{ t(sectionLabels[section]) }}
        </button>
      </nav>

      <div class="settings-content">
        <SectionCard v-if="active === 'connections'" :title="t('settings.tab.connections')" :subtitle="t('settings.tab.connections.note')">
          <div class="connection-primary">
            <div class="connection-toolbar">
              <strong class="connection-toolbar-title">{{ t("settings.connections.savedTitle") }}</strong>
              <div class="connection-toolbar-actions">
                <button type="button" class="link-button" @click="openAddConnection">{{ connectionCopy.add }}</button>
                <button type="button" class="link-button" @click="reloadConnections()">{{ t("common.refresh") }}</button>
              </div>
            </div>

            <form v-if="connectionFormOpen" id="connection-form" class="connection-form" @submit.prevent="saveConnection">
              <div class="connection-form-head">
                <strong>{{ editingConnectionId ? connectionCopy.formTitleEdit : connectionCopy.formTitleAdd }}</strong>
                <span v-if="editingConnectionId" class="mono">#{{ editingConnectionId }}</span>
              </div>
              <p v-if="editingConnectionId" class="setting-hint">{{ connectionCopy.editHint }}</p>
              <div class="connection-form-grid">
                <label>
                  <span>{{ connectionCopy.kind }}</span>
                  <select v-model="connectionForm.kind">
                    <option v-for="kind in Object.keys(CONNECTION_KIND_LABELS) as ConnectionKind[]" :key="kind" :value="kind">
                      {{ connectionKindLabel(kind) }}
                    </option>
                  </select>
                </label>
                <label>
                  <span>{{ connectionCopy.name }}</span>
                  <input v-model="connectionForm.label" maxlength="80" autocomplete="off" placeholder="default" />
                </label>
                <label class="connection-form-wide">
                  <span>{{ connectionCopy.endpoint }}</span>
                  <input v-model="connectionForm.endpoint" required autocomplete="off" :placeholder="isLlmKind ? 'http://127.0.0.1:11434/v1' : connectionCopy.endpointHint" />
                  <small>{{ isLlmKind ? connectionCopy.llmHint : connectionCopy.endpointHint }}</small>
                </label>
                <div v-if="isLlmKind" class="connection-form-wide llm-presets">
                  <span>{{ connectionCopy.llmPresets }}</span>
                  <div class="llm-preset-row">
                    <button
                      v-for="preset in llmPresets"
                      :key="preset.id"
                      type="button"
                      class="preset-chip"
                      :class="{ active: connectionForm.endpoint.trim() === preset.endpoint }"
                      @click="applyLlmPreset(preset.endpoint)"
                    >
                      {{ preset.label }}
                    </button>
                  </div>
                </div>
                <label v-if="isLlmKind" class="connection-form-wide">
                  <span>{{ connectionCopy.model }}</span>
                  <div class="model-picker-row">
                    <select v-if="modelOptions.length" v-model="connectionForm.model" :required="isLlmKind">
                      <option v-for="model in modelOptions" :key="model" :value="model">{{ model }}</option>
                    </select>
                    <input
                      v-else
                      v-model="connectionForm.model"
                      :required="isLlmKind"
                      maxlength="120"
                      autocomplete="off"
                      placeholder="qwen2.5:1.5b / agnes-3.0-flash"
                    />
                    <button
                      type="button"
                      class="link-button"
                      :disabled="modelDiscoveryLoading || !connectionForm.endpoint.trim()"
                      @click="discoverModels"
                    >
                      {{ modelDiscoveryLoading ? connectionCopy.discoveringModels : connectionCopy.discoverModels }}
                    </button>
                  </div>
                  <small>{{ connectionCopy.modelHint }}</small>
                  <small v-if="modelDiscoveryNotice" class="model-picker-note">{{ modelDiscoveryNotice }}</small>
                </label>
                <label>
                  <span>{{ connectionCopy.token }}</span>
                  <input
                    v-model="connectionForm.token"
                    type="password"
                    autocomplete="new-password"
                    :placeholder="isLlmKind ? connectionCopy.tokenPlaceholder : ''"
                  />
                  <small>{{ connectionCopy.tokenHint }}</small>
                </label>
                <label v-if="isMailKind">
                  <span>{{ connectionCopy.username }}</span>
                  <input v-model="connectionForm.username" autocomplete="off" />
                </label>
                <label v-if="isMailKind">
                  <span>{{ connectionCopy.from }}</span>
                  <input v-model="connectionForm.from" autocomplete="off" placeholder="digilegacy@example.com" />
                </label>
                <label v-if="isMailKind">
                  <span>{{ connectionCopy.security }}</span>
                  <select v-model="connectionForm.security">
                    <option value="tls">TLS</option>
                    <option value="starttls">STARTTLS</option>
                    <option value="none">None</option>
                  </select>
                </label>
                <label class="connection-check">
                  <input v-model="connectionForm.enabled" type="checkbox" />
                  <span>{{ connectionCopy.enabled }}</span>
                </label>
              </div>
              <p v-if="connectionFormError" class="connection-error" role="alert">{{ connectionFormError }}</p>
              <div class="connection-form-actions">
                <button type="button" class="link-button" @click="closeConnectionForm">{{ connectionCopy.cancel }}</button>
                <button type="submit" class="solid-button" :disabled="connectionSaving">
                  {{ connectionSaving ? connectionCopy.saving : connectionCopy.save }}
                </button>
              </div>
            </form>

            <div v-if="connectionsLoading" class="empty-note">{{ t("common.loading") }}</div>
            <div v-else-if="connectionsLoadError" class="empty-note">{{ connectionsLoadError }}</div>
            <div v-else-if="!connections?.items.length" class="empty-note">{{ t("settings.connections.empty") }}</div>
            <div v-else class="connection-list">
              <div v-for="item in connections.items" :key="item.id" class="connection-row">
                <div class="connection-main">
                  <strong>{{ connectionKindLabel(item.kind) }}</strong>
                  <span class="mono">{{ connectionSourceLabel(item) }}</span>
                </div>
                <StatusPill
                  :tone="item.enabled ? connectionTone(item.lastStatus) : 'planned'"
                  :label="connectionRowStatus(item)"
                />
                <span class="mono connection-checked">
                  {{ item.lastCheckAt ? formatDateTime(item.lastCheckAt, locale) : "—" }}
                </span>
                <div class="connection-actions">
                  <button
                    type="button"
                    class="link-button"
                    :disabled="!item.enabled || testingId === item.id"
                    @click="testConnection(item)"
                  >
                    {{ testingId === item.id ? connectionCopy.testing : connectionCopy.test }}
                  </button>
                  <button v-if="item.source === 'stored'" type="button" class="link-button" @click="openEditConnection(item)">
                    {{ connectionCopy.edit }}
                  </button>
                  <button v-if="item.source === 'stored'" type="button" class="link-button danger-link" @click="removeConnection(item)">
                    {{ connectionCopy.remove }}
                  </button>
                </div>
                <p v-if="item.lastError" class="connection-error">{{ item.lastError }}</p>
              </div>
            </div>
            <div v-if="connectionNotice" class="connection-notice">{{ connectionNotice }}</div>
            <div v-if="connectionError" class="connection-error">{{ connectionError }}</div>

          </div>

          <LocalModelsPanel @changed="reloadConnections()" />

          <div class="connection-guide">
            <div class="connection-guide-head">
              <div>
                <strong>{{ t("settings.connections.guide.title") }}</strong>
                <p class="setting-hint">{{ t("settings.connections.guide.note") }}</p>
              </div>
              <StatusPill tone="planned" :label="t('settings.connections.guide.handoff')" />
            </div>
            <ol class="connection-guide-steps">
              <li>{{ t("settings.connections.guide.step1") }}</li>
              <li>{{ t("settings.connections.guide.step2") }}</li>
              <li>{{ t("settings.connections.guide.step3") }}</li>
            </ol>
            <div class="connection-guide-actions">
              <button type="button" class="link-button" @click="startGuidedConnection('smtp')">
                {{ t("settings.connections.guide.smtp") }}
              </button>
              <button type="button" class="link-button" @click="startGuidedConnection('webhook')">
                {{ t("settings.connections.guide.webhook") }}
              </button>
              <button type="button" class="link-button" @click="startGuidedConnection('feishu')">
                {{ t("settings.connections.guide.feishu") }}
              </button>
              <button type="button" class="link-button" @click="startGuidedConnection('wecom')">
                {{ t("settings.connections.guide.wecom") }}
              </button>
              <button type="button" class="link-button" @click="copyConnectionGuide">
                {{ t("settings.connections.guide.copy") }}
              </button>
            </div>
            <p v-if="guideNotice" class="connection-notice">{{ guideNotice }}</p>
          </div>
        </SectionCard>

        <HarnessPanel v-else-if="active === 'harness'" />

        <div v-else class="settings-stack">
          <SectionCard :title="t('settings.tab.securityData')" :subtitle="t('settings.tab.security.note')">
            <div v-if="securityLoading" class="empty-note">{{ t("common.loading") }}</div>
            <div v-else-if="securityError" class="empty-note">{{ securityError }}</div>
            <template v-else-if="security">
              <div class="setting-row">
                <span>{{ t("settings.security.configured") }}</span>
                <StatusPill :tone="security.configured ? 'ready' : 'planned'" :label="security.configured ? t('settings.security.configured.yes') : t('settings.security.configured.no')" />
              </div>
              <div class="setting-row">
                <span>{{ t("settings.security.locked") }}</span>
                <StatusPill :tone="security.locked ? 'planned' : 'ready'" :label="security.locked ? t('settings.security.locked.yes') : t('settings.security.locked.no')" />
              </div>
              <p v-if="!security.configured" class="setting-hint">{{ t("settings.security.setupHint") }}</p>
              <div v-if="!security.configured" class="settings-block">
                <div class="settings-block-head">
                  <div>
                    <strong>{{ t("settings.security.setupBlock") }}</strong>
                    <p class="setting-hint">{{ t("settings.security.setupBlockHint") }}</p>
                  </div>
                  <button v-if="!setupOpen" type="button" class="link-button" @click="setupOpen = true">
                    {{ t("settings.security.setupAction") }}
                  </button>
                </div>
                <VaultSetup v-if="setupOpen" @done="onVaultSetupDone" />
                <p v-if="setupDone" class="empty-note" role="status">{{ t("settings.security.setupDone") }}</p>
              </div>
              <div class="setting-row">
                <span>{{ t("settings.security.recovery") }}</span>
                <strong>{{ security.recoveryConfigured ? t("common.ready") : t("settings.security.notConfigured") }}</strong>
              </div>
              <div class="setting-row">
                <span>{{ t("settings.security.keySource") }}</span>
                <strong class="mono">{{ security.keySource === "passphrase" ? t("settings.security.key.passphrase") : security.keySource }}</strong>
              </div>
              <div class="setting-row">
                <span>{{ t("settings.security.refresh") }}</span>
                <button type="button" class="link-button" @click="reloadSecurity">{{ t("common.retry") }}</button>
              </div>
            </template>

            <div class="settings-block">
              <div class="settings-block-head">
                <div>
                  <strong>{{ t("settings.security.access") }}</strong>
                  <p class="setting-hint">{{ t("settings.connections.tokenHint") }}</p>
                </div>
                <StatusPill :tone="writeToken ? 'ready' : 'planned'" :label="writeToken ? t('settings.connections.tokenSet') : t('settings.connections.tokenUnset')" />
              </div>
              <div class="token-form">
                <input v-model="writeToken" type="password" autocomplete="off" :placeholder="t('settings.connections.tokenPlaceholder')" />
                <button type="button" class="link-button" @click="saveWriteToken">{{ t("settings.connections.save") }}</button>
                <button type="button" class="link-button" @click="clearWriteToken">{{ t("settings.connections.clear") }}</button>
              </div>
              <div v-if="tokenSaved" class="empty-note">{{ t("settings.connections.saved") }}</div>
              <p class="setting-hint setting-warn">{{ t("settings.security.tokenWarning") }}</p>
            </div>

            <div class="settings-block">
              <strong>{{ t("settings.security.data") }}</strong>
              <div class="setting-row">
                <span>{{ t("settings.security.lastBackup") }}</span>
                <strong class="mono">{{ security?.lastBackupAt ? formatDateTime(security.lastBackupAt, locale, true) : t("settings.security.none") }}</strong>
              </div>
              <p class="setting-hint">{{ t("settings.security.dataNote") }}</p>
            </div>
          </SectionCard>

          <BackupPanel />

          <SharesPanel />

          <SectionCard :title="t('settings.audit.title')" :subtitle="t('settings.tab.audit.note')">
            <div class="audit-toolbar">
              <label class="select-field">
                <span>{{ t("settings.audit.kind") }}</span>
                <select v-model="auditKind" @change="changeAuditKind">
                  <option value="">{{ t("common.all") }}</option>
                  <option v-for="kind in AUDIT_KINDS" :key="kind" :value="kind">{{ kind }}</option>
                </select>
              </label>
              <div style="display: flex; align-items: center; justify-content: flex-end; flex-wrap: wrap; gap: 8px 12px">
                <span class="mono audit-total">{{ t("settings.audit.count", { count: audit.data.value?.total ?? 0 }) }}</span>
                <button
                  type="button"
                  class="link-button"
                  data-testid="audit-verify"
                  :disabled="auditVerifyBusy"
                  @click="verifyAuditChain"
                >
                  {{ auditVerifyBusy ? t("settings.audit.verifying") : t("settings.audit.verify") }}
                </button>
              </div>
            </div>
            <div v-if="auditVerifyError" class="empty-note" role="alert" style="color: var(--danger)">{{ auditVerifyError }}</div>
            <div
              v-if="auditVerify"
              class="empty-note"
              role="status"
              data-testid="audit-verify-result"
              :style="auditVerifyIssue ? { color: 'var(--danger)' } : undefined"
            >
              {{ auditVerifyLine }}
              <button
                v-if="auditVerifyRollback"
                type="button"
                class="link-button"
                data-testid="audit-reanchor"
                :disabled="auditVerifyBusy"
                @click="acceptAuditAnchor"
                style="margin-left: 10px"
              >
                {{ auditVerifyBusy ? t("settings.audit.reanchoring") : t("settings.audit.reanchor") }}
              </button>
            </div>
            <div v-if="audit.loading.value" class="empty-note">{{ t("common.loading") }}</div>
            <div v-else-if="audit.error.value" class="empty-note">{{ audit.error.value }}</div>
            <div v-else-if="!auditItems.length" class="empty-note">{{ t("settings.tab.audit.empty") }}</div>
            <div v-else class="audit-table-wrap" tabindex="0">
              <table class="audit-table">
                <thead>
                  <tr>
                    <th>{{ t("settings.audit.time") }}</th>
                    <th>{{ t("settings.audit.kind") }}</th>
                    <th>{{ t("settings.audit.subject") }}</th>
                    <th>{{ t("settings.audit.outcome") }}</th>
                    <th>hash</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="entry in auditItems" :key="entry.id">
                    <td class="mono" :title="entry.at">{{ formatDateTime(entry.at, locale, true) }}</td>
                    <td class="mono">{{ entry.kind }}</td>
                    <td>{{ entry.subject }}</td>
                    <td><StatusPill :tone="entry.outcome === 'ok' ? 'ready' : 'planned'" :label="entry.outcome" /></td>
                    <td class="mono hash-cell" :title="entry.hash">{{ entry.hash.slice(0, 12) }}…</td>
                  </tr>
                </tbody>
              </table>
            </div>
            <div v-if="auditCursor" class="audit-more">
              <button type="button" class="link-button" :disabled="auditMoreBusy" @click="loadMoreAudit">
                {{ auditMoreBusy ? t("common.loading") : t("common.loadMore") }}
              </button>
            </div>
          </SectionCard>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.settings-page {
  max-width: 1100px;
  margin: 0 auto;
}

.settings-shell {
  display: grid;
  grid-template-columns: 220px minmax(0, 1fr);
  gap: 24px;
  align-items: start;
  min-width: 0;
}

.settings-tabs {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
}

.settings-content { min-width: 0; }

.settings-tab {
  min-height: 42px;
  padding: 10px 14px;
  border-radius: var(--radius-sm);
  color: var(--muted-strong);
  font-size: 14.5px;
  text-align: left;
  transition:
    color var(--fast) var(--ease),
    background var(--fast) var(--ease);
}

.settings-tab:hover {
  color: var(--ink);
}

.settings-tab.active {
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-weight: 600;
}

.setting-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px 18px;
  padding: 15px 0;
  border-top: 1px solid var(--line);
  color: var(--ink-soft);
  font-size: 14.5px;
  line-height: 1.5;
}

.setting-row strong {
  min-width: 0;
  max-width: 100%;
  overflow-wrap: anywhere;
  word-break: break-word;
}

.setting-row:first-child {
  border-top: 0;
}

.setting-row > :first-child {
  color: var(--muted);
}

.audit-toolbar { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px 12px; padding: 0 0 10px; }
.audit-toolbar .select-field { display: flex; align-items: center; gap: 9px; min-height: 42px; padding: 0 14px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--muted-strong); font-size: 13.5px; }
.audit-toolbar .select-field span { white-space: nowrap; }
.audit-toolbar select { min-width: 0; max-width: 160px; border: 0; outline: 0; background: transparent; color: var(--ink); font: inherit; font-size: 13.5px; }
.audit-total { color: var(--muted); font-size: 13px; white-space: nowrap; }
.audit-table-wrap { overflow-x: auto; }
.audit-table { width: 100%; border-collapse: collapse; font-size: 13px; }
.audit-table th { padding: 10px 12px; border-bottom: 1px solid var(--line); color: var(--muted); font-weight: 500; text-align: left; white-space: nowrap; }
.audit-table td { padding: 11px 12px; border-bottom: 1px solid var(--line); color: var(--ink-soft); vertical-align: middle; }
.audit-table .hash-cell { color: var(--muted); }
.audit-more { display: flex; justify-content: center; padding-top: 12px; }
.audit-more .link-button { min-height: 36px; padding: 0 16px; }
.llm-presets { display: grid; gap: 6px; }
.llm-presets > span { color: var(--muted-strong); font-size: 13px; font-weight: 600; }
.llm-preset-row { display: flex; flex-wrap: wrap; gap: 7px; }
.preset-chip { min-height: 32px; padding: 5px 11px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--ink-soft); font: inherit; font-size: 12.5px; cursor: pointer; }
.preset-chip:hover, .preset-chip.active { border-color: var(--accent); color: var(--accent-strong); background: var(--accent-soft); }
@media (max-width: 700px) {
  .audit-table-wrap { overflow: visible; }
  .audit-table, .audit-table tbody, .audit-table tr, .audit-table td { display: block; width: 100%; }
  .audit-table thead { display: none; }
  .audit-table tr { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 5px 10px; padding: 12px 0; border-bottom: 1px solid var(--line); }
  .audit-table td { padding: 0; border: 0; min-width: 0; }
  .audit-table td:nth-child(1) { grid-column: 1 / -1; color: var(--muted); font-size: 11.5px; overflow-wrap: anywhere; }
  .audit-table td:nth-child(2) { color: var(--ink); font-size: 13.5px; font-weight: 600; overflow-wrap: anywhere; }
  .audit-table td:nth-child(3) { grid-column: 1 / -1; font-size: 13px; overflow-wrap: anywhere; }
  .audit-table td:nth-child(4) { justify-self: end; }
  .audit-table td:nth-child(5) { grid-column: 1 / -1; color: var(--muted); font-size: 11.5px; }
}
.connection-guide { display: grid; gap: 12px; margin: 0 0 16px; padding: 16px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: color-mix(in srgb, var(--accent) 5%, var(--surface)); }
.connection-guide-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; }
.connection-guide-head strong { color: var(--ink); font-size: 16px; }
.connection-guide-head .setting-hint { margin: 6px 0 0; max-width: 68ch; }
.connection-guide-steps { display: grid; gap: 7px; margin: 0; padding-left: 20px; color: var(--ink-soft); font-size: 14px; line-height: 1.6; }
.connection-guide-actions { display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; }
.connection-guide-actions .link-button { min-height: 36px; padding: 6px 13px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); font-size: 13px; }
.connection-guide-actions .link-button:hover { border-color: var(--accent); color: var(--accent-strong); }
.settings-stack { display: grid; gap: 16px; }
.settings-block { display: grid; gap: 10px; margin-top: 18px; padding-top: 16px; border-top: 1px solid var(--line); }
.settings-block-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; }
.settings-block strong { color: var(--ink); font-size: 15px; }
.setting-hint { max-width: 54ch; margin: 6px 0 0; color: var(--muted-strong); font-size: 13.5px; line-height: 1.55; }
.token-form { display: flex; align-items: center; gap: 8px; padding: 0 0 12px; }
.token-form input { flex: 1; min-width: 0; min-height: 44px; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface); color: var(--ink); font: inherit; font-size: 14px; }

.empty-note {
  margin: 8px 0 2px;
  padding: 18px;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-sm);
  color: var(--muted-strong);
  font-size: 14px;
}

.connection-primary { margin: 0 0 20px; }
.connection-toolbar { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 0 0 10px; }
.connection-toolbar-title { color: var(--ink); font-size: 15px; font-weight: 700; }
.connection-toolbar-actions { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
.connection-toolbar .setting-hint { margin: 0; }
.connection-list { display: grid; gap: 0; border-top: 1px solid var(--line); }
.connection-row { display: grid; grid-template-columns: minmax(150px, 1.5fr) auto auto auto; gap: 12px; align-items: center; padding: 15px 2px; border-bottom: 1px solid var(--line); min-width: 0; }
.connection-main { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
.connection-main strong { color: var(--ink); font-size: 15px; font-weight: 600; }
.connection-main .mono { color: var(--muted); font-size: 12.5px; overflow-wrap: anywhere; }
.connection-checked { color: var(--muted); font-size: 12.5px; white-space: nowrap; }
.connection-row .link-button:disabled { cursor: not-allowed; opacity: 0.55; }
.connection-notice { margin-top: 10px; padding: 9px 12px; border: 1px solid color-mix(in srgb, var(--accent) 24%, transparent); border-radius: var(--radius-sm); background: var(--accent-soft); color: var(--accent-strong); font-size: 13.5px; line-height: 1.5; overflow-wrap: anywhere; }
.connection-error { grid-column: 1 / -1; margin: 0; color: var(--danger); font-size: 13.5px; line-height: 1.5; overflow-wrap: anywhere; }
.connection-row .connection-error { padding-bottom: 2px; }
.connection-actions { display: flex; align-items: center; gap: 10px; justify-self: end; }
.danger-link { color: var(--danger); }
.connection-form { display: grid; gap: 12px; margin: 4px 0 14px; padding: 16px; border: 1px solid var(--line-strong); border-radius: var(--radius-sm); background: var(--surface-soft); }
.connection-form-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; color: var(--ink); font-size: 15px; }
.connection-form-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.connection-form-grid label { display: flex; flex-direction: column; gap: 6px; min-width: 0; color: var(--muted-strong); font-size: 13px; font-weight: 600; }
.connection-form-grid input, .connection-form-grid select { min-width: 0; min-height: 44px; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface); color: var(--ink); font: inherit; font-size: 14px; font-weight: 400; }
.connection-form-grid small { color: var(--muted); font-size: 12.5px; line-height: 1.45; }
.connection-form-wide { grid-column: 1 / -1; }
.connection-check { flex-direction: row !important; align-items: center; gap: 7px !important; text-transform: none !important; letter-spacing: 0 !important; }
.connection-check input { width: auto; }
.model-picker-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.model-picker-row .link-button {
  flex: 0 0 auto;
  min-height: 36px;
  padding: 6px 11px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 12.5px;
  white-space: nowrap;
}

.model-picker-row .link-button:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--accent-strong);
}

.model-picker-row select,
.model-picker-row input {
  flex: 1;
  min-width: 0;
}

.model-picker-note {
  color: var(--accent-strong);
}

.connection-form-actions { display: flex; justify-content: flex-end; gap: 10px; }
.connection-form-actions .solid-button { min-height: 42px; padding: 9px 18px; border: 1px solid var(--accent-strong); border-radius: var(--radius-sm); background: var(--accent-strong); color: var(--surface); font-size: 14px; }
.connection-form-actions .solid-button:disabled { opacity: 0.55; }
.settings-page .link-button { min-height: 34px; font-size: 13.5px; }
.settings-page .model-picker-row { flex-wrap: wrap; }

@media (max-width: 640px) {
  .connection-form-grid { grid-template-columns: 1fr; }
  .connection-form-wide { grid-column: auto; }
  .model-picker-row > :first-child { flex: 1 1 100%; width: 100%; }
  .connection-row { grid-template-columns: minmax(0, 1fr) auto; gap: 8px 10px; }
  .connection-checked { grid-column: 1; }
  .connection-row .link-button { justify-self: end; }
  .connection-actions { grid-column: 1 / -1; justify-self: stretch; justify-content: flex-end; }
  .token-form { flex-wrap: wrap; }
  .connection-toolbar { align-items: flex-start; }
  .connection-guide-head { flex-direction: column; }
  .connection-guide-actions .link-button { flex: 1 1 44%; }
}
@media (max-width: 900px) {
  .settings-shell {
    grid-template-columns: minmax(0, 1fr);
  }

  .settings-tabs {
    flex-direction: row;
    flex-wrap: wrap;
  }
}
</style>

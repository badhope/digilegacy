<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { platformClient } from "@/platform/client";
import { useI18n } from "@/platform/i18n";
import { useResource } from "@/platform/useResource";
import { loadLocalModels } from "./api";
import type { LocalModelItem, LocalModelService } from "@/platform/types";

const emit = defineEmits<{ (event: "changed"): void }>();
const { t, locale } = useI18n();
const {
  data: localModels,
  loading: localModelsLoading,
  error: localModelsError,
  reload: reloadLocalModels,
  refresh: refreshLocalModels,
} = useResource(loadLocalModels);
const services = ref<LocalModelService[]>([]);
const discovering = ref(false);
const discoverError = ref("");
const selectedModels = ref<Record<string, string>>({});
const usingServiceId = ref("");
const serviceNotice = ref("");
const serviceError = ref("");
const localModelNotice = ref("");
const localModelError = ref("");
const downloadingModelId = ref("");
const confirmModelId = ref("");
const activatingModelId = ref("");
const hasWriteToken = ref(!!platformClient.getWriteToken());
let localModelTimer: number | null = null;

const copy = computed(() =>
  locale.value === "zh-CN"
    ? {
        title: "本地模型与 API 兼容",
        intro: "小电脑也能离线跑：Ollama / LM Studio / llama.cpp / vLLM 等 OpenAI 兼容服务会自动发现，一键设为 Agent 规划模型。云端 API 也可在这里配置，API Key 由你自己保管。",
        servicesTitle: "本机模型服务（推荐）",
        servicesNote: "自动扫描本机常用端口，不下载权重、不依赖 Python。",
        scan: "扫描本机服务",
        scanning: "扫描中…",
        rescans: "重新扫描",
        model: "选择模型",
        use: "设为规划模型",
        using: "正在保存并测试…",
        noModels: "服务在线，但还没有模型。先在对应工具里拉取一个模型（如 ollama pull qwen2.5:1.5b）。",
        loadingModel: "模型正在加载，稍候重新扫描即可选择。",
        authRequired: "该服务要求 API Key（/v1/models 返回 401/403）：在下方连接里填写 Key，或给服务端关闭鉴权。",
        noneFound: "没有发现本机模型服务",
        noneFoundHint: "先启动 Ollama、LM Studio、llama.cpp 或 vLLM 的本地服务器，再点“扫描本机服务”。",
        serviceReady: "已设为规划模型",
        connectionOk: "连接测试通过",
        connectionWarn: "已保存，但测试未通过：{msg}",
        tokenRequired: "先在“安全与数据”填写平台写令牌，才能保存或启用模型。",
        guideTitle: "怎么在本机启动一个模型服务？",
        guideOllama: "Ollama：安装后运行 ollama pull qwen2.5:1.5b，默认监听 http://127.0.0.1:11434/v1（小内存建议 1.5B–3B 量化模型）。",
        guideLm: "LM Studio：在 Developer 页开启本地服务器，默认 http://127.0.0.1:1234/v1。",
        guideLlama: "llama.cpp：llama-server -m 模型.gguf --port 8080，兼容地址 http://127.0.0.1:8080/v1。",
        guideApi: "云端 API：在下方「连接」新增 LLM，填 OpenAI 兼容地址、模型名和你的 API Key；本机服务 Key 可留空。",
        lanHint: "本机地址直接可用；如果模型跑在局域网另一台电脑，请给服务端设置 DIGILEGACY_ALLOW_PRIVATE_NETWORK=1。",
        builtinTitle: "内置离线 GGUF（可选）",
        note: "内置目录只预置元数据与下载地址，权重按需下载、不随安装包分发。启用需要本机已有 Python 3 + fastapi、uvicorn、jinja2、llama-cpp-python。",
        builtinGuideTitle: "内置推理依赖与模型目录",
        runtimeHint: "启用会启动本地推理 sidecar，默认 8K 运行时上下文，可用 DIGILEGACY_LOCAL_MODEL_CTX 调整。已保存的 LLM 连接（含上面的本机服务）优先于内置模型。",
        pythonHint: "安装依赖：pip install fastapi uvicorn jinja2 llama-cpp-python；也可直接使用上面的 Ollama / LM Studio 服务，无需 Python 依赖。",
        root: "模型目录",
        download: "下载",
        downloading: "下载中",
        confirmDownload: "将下载 {size} 的模型权重，占用磁盘和网络流量。",
        confirm: "确认下载",
        cancel: "取消",
        activate: "启用",
        activating: "启用中…",
        active: "已启用",
        notActive: "未启用",
        runtimeActive: "内置推理已启用",
        runtimeIdle: "内置推理未启用",
        stop: "停止",
        retry: "重试",
        verified: "SHA256 已校验",
        empty: "暂无可测试模型。",
        downloaded: "已下载",
        failed: "失败",
        partial: "未完成",
        missing: "未下载",
        context: "上下文",
        catalogBadge: "内置目录",
        items: {
          "minicpm5-1b": {
            params: "1.08B 稠密",
            description: "1.08B 稠密、128K；轻量规划候选，复杂多步工具调用仍弱。",
          },
          "minicpm5-2b": {
            params: "2.52B 稠密",
            description: "2.52B 稠密、128K；工具调用候选；Q4 有重复循环风险，保留 repeat penalty 或选 Q8。",
          },
        },
      }
    : {
        title: "Local models & API compatibility",
        intro: "Runs on a small computer, even offline: OpenAI-compatible servers such as Ollama / LM Studio / llama.cpp / vLLM are discovered automatically and become the Agent planner model in one click. Cloud APIs use the same form; you keep your own API key.",
        servicesTitle: "Local model servers (recommended)",
        servicesNote: "Scans common loopback ports — no weights to download, no Python dependency.",
        scan: "Scan local servers",
        scanning: "Scanning…",
        rescans: "Scan again",
        model: "Model",
        use: "Use as planner model",
        using: "Saving and testing…",
        noModels: "Server is online but has no model yet. Pull one first (for example: ollama pull qwen2.5:1.5b).",
        loadingModel: "The model is still loading — scan again in a moment to pick it.",
        authRequired: "This server requires an API key (/v1/models returned 401/403): add the key in a connection below, or turn off auth on the server.",
        noneFound: "No local model server found",
        noneFoundHint: "Start the local server of Ollama, LM Studio, llama.cpp or vLLM, then press Scan local servers.",
        serviceReady: "Planner model updated",
        connectionOk: "connection test passed",
        connectionWarn: "saved, but test failed: {msg}",
        tokenRequired: "Set the platform write token in Security & data before saving or enabling a model.",
        guideTitle: "How do I start a local model server?",
        guideOllama: "Ollama: install, run ollama pull qwen2.5:1.5b, default endpoint http://127.0.0.1:11434/v1 (1.5B–3B quantized models suit small machines).",
        guideLm: "LM Studio: enable the local server in Developer, default http://127.0.0.1:1234/v1.",
        guideLlama: "llama.cpp: llama-server -m model.gguf --port 8080, compatible endpoint http://127.0.0.1:8080/v1.",
        guideApi: "Cloud API: add an LLM in Connections below with an OpenAI-compatible endpoint, model name and your own API key; local servers can leave the key blank.",
        lanHint: "Loopback works directly; if the model runs on another computer in your LAN, set DIGILEGACY_ALLOW_PRIVATE_NETWORK=1 on the server.",
        builtinTitle: "Built-in offline GGUF (optional)",
        note: "The built-in catalog holds metadata and download URLs only; weights are fetched on demand and never bundled. Enabling it needs Python 3 with fastapi, uvicorn, jinja2 and llama-cpp-python on this machine.",
        builtinGuideTitle: "Built-in runtime dependencies & model folder",
        runtimeHint: "Enabling starts the local inference sidecar with an 8K runtime context by default (set DIGILEGACY_LOCAL_MODEL_CTX to raise it). A saved LLM connection (including the local servers above) takes precedence over the built-in model.",
        pythonHint: "Install dependencies: pip install fastapi uvicorn jinja2 llama-cpp-python — or simply use the Ollama / LM Studio server above, which needs no Python packages.",
        root: "Model directory",
        download: "Download",
        downloading: "Downloading",
        confirmDownload: "This will download {size} of model weights and use disk space and bandwidth.",
        confirm: "Confirm download",
        cancel: "Cancel",
        activate: "Enable",
        activating: "Enabling…",
        active: "Enabled",
        notActive: "Not enabled",
        runtimeActive: "Built-in runtime on",
        runtimeIdle: "Built-in runtime off",
        stop: "Stop",
        retry: "Retry",
        verified: "SHA256 verified",
        empty: "No test models.",
        downloaded: "Downloaded",
        failed: "Failed",
        partial: "Incomplete",
        missing: "Not downloaded",
        context: "context",
        catalogBadge: "Built-in catalog",
        items: {
          "minicpm5-1b": {
            params: "1.08B dense",
            description: "1.08B dense, 128K; lightweight planning candidate, weak at complex multi-step tool calls.",
          },
          "minicpm5-2b": {
            params: "2.52B dense",
            description: "2.52B dense, 128K; tool-calling candidate. Q4 can loop, so keep repeat penalty or use Q8.",
          },
        },
      },
);

function formatBytes(value: number): string {
  if (value >= 1024 * 1024 * 1024) return `${(value / (1024 * 1024 * 1024)).toFixed(1)} GB`;
  if (value >= 1024 * 1024) return `${(value / (1024 * 1024)).toFixed(0)} MB`;
  if (value >= 1024) return `${(value / 1024).toFixed(0)} KB`;
  return `${value} B`;
}

function contextLabel(value: number): string {
  if (value >= 1024 * 1024) return `${Math.round(value / (1024 * 1024))}M`;
  return `${Math.round(value / 1024)}K`;
}

function itemCopy(item: LocalModelItem): { params: string; description: string } {
  const items = copy.value.items as Record<string, { params: string; description: string }>;
  return items[item.id] ?? { params: item.params, description: item.description };
}

function localModelStatusLabel(item: LocalModelItem): string {
  if (item.active) return copy.value.active;
  if (item.status === "downloading") return copy.value.downloading;
  if (item.status === "ready") return copy.value.downloaded;
  if (item.status === "failed") return copy.value.failed;
  if (item.status === "partial") return copy.value.partial;
  return copy.value.missing;
}

function localModelTone(item: LocalModelItem): "ready" | "degraded" | "danger" | "planned" {
  if (item.active || item.status === "ready") return "ready";
  if (item.status === "downloading") return "degraded";
  if (item.status === "failed") return "danger";
  return "planned";
}

function syncWriteToken() {
  hasWriteToken.value = !!platformClient.getWriteToken();
}

function stopLocalModelPolling() {
  if (localModelTimer !== null) {
    window.clearInterval(localModelTimer);
    localModelTimer = null;
  }
}

function startLocalModelPolling() {
  if (localModelTimer !== null) return;
  localModelTimer = window.setInterval(async () => {
    await refreshLocalModels();
    const busy = localModels.value?.items.some((item: LocalModelItem) => item.status === "downloading");
    if (!busy) {
      localModelNotice.value = "";
      stopLocalModelPolling();
    }
  }, 1500);
}

async function scanServices() {
  discovering.value = true;
  discoverError.value = "";
  serviceError.value = "";
  try {
    const envelope = await platformClient.discoverLocalModels();
    if (!envelope.success || !envelope.data) {
      discoverError.value =
        envelope.code === "AUTH_REQUIRED" || envelope.code === "FORBIDDEN"
          ? copy.value.tokenRequired
          : envelope.message || envelope.code;
      return;
    }
    services.value = envelope.data.services ?? [];
    const next: Record<string, string> = {};
    for (const service of services.value) {
      next[service.id] = service.models[0] ?? "";
    }
    selectedModels.value = { ...selectedModels.value, ...next };
  } catch (cause) {
    discoverError.value = cause instanceof Error ? cause.message : "error";
  } finally {
    discovering.value = false;
  }
}

async function useService(service: LocalModelService) {
  serviceNotice.value = "";
  serviceError.value = "";
  const model = selectedModels.value[service.id] || service.models[0] || "";
  if (!model) return;
  if (!hasWriteToken.value) {
    serviceError.value = copy.value.tokenRequired;
    return;
  }
  usingServiceId.value = service.id;
  try {
    if (platformClient.useMock) {
      serviceNotice.value = `${copy.value.serviceReady}: ${service.name} · ${model} · ${copy.value.connectionOk}`;
      emit("changed");
      return;
    }
    const label = `local-${service.id}`;
    let existingId: string | undefined;
    try {
      const page = await platformClient.listConnections();
      const existing = page.data?.items.find(
        (item) => item.kind === "llm" && item.source === "stored" && item.label === label,
      );
      if (existing) existingId = existing.id;
    } catch {
      // Fall through and create a fresh connection if listing fails.
    }
    const saved = await platformClient.saveConnection({
      ...(existingId ? { id: existingId } : {}),
      kind: "llm",
      label,
      endpoint: service.baseUrl,
      model,
      enabled: true,
    });
    if (!saved.success || !saved.data) {
      serviceError.value =
        saved.code === "AUTH_REQUIRED" || saved.code === "FORBIDDEN"
          ? copy.value.tokenRequired
          : saved.message || saved.code;
      return;
    }
    let suffix = "";
    try {
      const tested = await platformClient.testConnection({ kind: "llm", id: Number(saved.data.id) });
      if (!tested.success) {
        suffix = ` · ${copy.value.connectionWarn.replace("{msg}", tested.message || tested.code)}`;
      } else if (tested.data?.ok) {
        suffix = ` · ${copy.value.connectionOk}`;
      } else {
        suffix = ` · ${copy.value.connectionWarn.replace("{msg}", tested.data?.message ?? tested.message)}`;
      }
    } catch {
      // Saving already succeeded; a failed probe is shown only as a warning.
    }
    serviceNotice.value = `${copy.value.serviceReady}：${service.name} · ${model}${suffix}`;
    emit("changed");
  } catch (cause) {
    serviceError.value = cause instanceof Error ? cause.message : "error";
  } finally {
    usingServiceId.value = "";
  }
}

function confirmDownloadText(item: LocalModelItem) {
  return copy.value.confirmDownload.replace("{size}", formatBytes(item.sizeBytes));
}

function confirmLargeDownload(item: LocalModelItem) {
  localModelNotice.value = "";
  localModelError.value = "";
  confirmModelId.value = item.id;
}

async function downloadLocalModel(item: LocalModelItem) {
  confirmModelId.value = "";
  localModelNotice.value = "";
  localModelError.value = "";
  downloadingModelId.value = item.id;
  try {
    const envelope = await platformClient.downloadLocalModel(item.id);
    if (!envelope.success) {
      localModelError.value =
        envelope.code === "AUTH_REQUIRED" || envelope.code === "FORBIDDEN"
          ? copy.value.tokenRequired
          : envelope.message || envelope.code;
      return;
    }
    localModelNotice.value = `${item.name} · ${copy.value.downloading}`;
    await refreshLocalModels();
    startLocalModelPolling();
  } catch (cause) {
    localModelError.value = cause instanceof Error ? cause.message : "error";
  } finally {
    downloadingModelId.value = "";
  }
}

async function activateLocalModel(item: LocalModelItem) {
  localModelNotice.value = "";
  localModelError.value = "";
  activatingModelId.value = item.id;
  try {
    const envelope = await platformClient.activateLocalModel(item.id);
    if (!envelope.success || !envelope.data) {
      localModelError.value =
        envelope.code === "AUTH_REQUIRED" || envelope.code === "FORBIDDEN"
          ? copy.value.tokenRequired
          : envelope.message || envelope.code;
      return;
    }
    localModels.value = envelope.data;
    localModelNotice.value = `${item.name} · ${copy.value.active}`;
    emit("changed");
  } catch (cause) {
    localModelError.value = cause instanceof Error ? cause.message : "error";
  } finally {
    activatingModelId.value = "";
  }
}

async function stopLocalModel() {
  localModelNotice.value = "";
  localModelError.value = "";
  try {
    const envelope = await platformClient.stopLocalModel();
    if (!envelope.success) {
      localModelError.value = envelope.message || envelope.code;
      return;
    }
    localModelNotice.value = copy.value.stop;
    await refreshLocalModels();
    emit("changed");
  } catch (cause) {
    localModelError.value = cause instanceof Error ? cause.message : "error";
  }
}

onMounted(() => {
  window.addEventListener("digilegacy:write-token", syncWriteToken);
  void scanServices();
});

onUnmounted(() => {
  stopLocalModelPolling();
  window.removeEventListener("digilegacy:write-token", syncWriteToken);
});
</script>

<template>
  <div class="local-model-block">
    <div class="settings-block-head">
      <div>
        <strong>{{ copy.title }}</strong>
        <p class="setting-hint">{{ copy.intro }}</p>
      </div>
      <StatusPill
        :tone="localModels?.runtime.running ? 'ready' : 'planned'"
        :label="localModels?.runtime.running ? copy.runtimeActive : copy.runtimeIdle"
      />
    </div>

    <section class="local-services" aria-labelledby="local-services-title">
      <div class="local-subhead">
        <div>
          <strong id="local-services-title">{{ copy.servicesTitle }}</strong>
          <p class="setting-hint">{{ copy.servicesNote }}</p>
        </div>
        <button type="button" class="pill-button" :disabled="discovering" @click="scanServices">
          {{ discovering ? copy.scanning : services.length ? copy.rescans : copy.scan }}
        </button>
      </div>
      <p v-if="discoverError" class="connection-error">{{ discoverError }}</p>
      <div v-if="services.length" class="local-service-list">
        <article v-for="service in services" :key="service.baseUrl" class="local-service-card">
          <div class="local-service-title">
            <span class="service-dot" aria-hidden="true"></span>
            <strong>{{ service.name }}</strong>
            <code>{{ service.baseUrl }}</code>
            <code v-if="service.version" data-testid="local-service-version">v{{ service.version }}</code>
          </div>
          <p v-if="service.status === 'loading'" class="local-service-empty" data-testid="local-service-loading">{{ copy.loadingModel }}</p>
          <p v-else-if="service.status === 'auth_required'" class="local-service-empty" data-testid="local-service-auth">{{ copy.authRequired }}</p>
          <p v-else-if="!service.models.length" class="local-service-empty">{{ copy.noModels }}</p>
          <div v-else class="local-service-controls">
            <label class="local-service-model">
              <span>{{ copy.model }}</span>
              <select v-model="selectedModels[service.id]">
                <option v-for="model in service.models" :key="model" :value="model">{{ model }}</option>
              </select>
            </label>
            <button
              type="button"
              class="solid-mini"
              :disabled="!hasWriteToken || usingServiceId === service.id"
              @click="useService(service)"
            >
              {{ usingServiceId === service.id ? copy.using : copy.use }}
            </button>
          </div>
        </article>
      </div>
      <div v-else-if="!discovering" class="local-service-empty-box">
        <strong>{{ copy.noneFound }}</strong>
        <p>{{ copy.noneFoundHint }}</p>
      </div>
      <p v-if="!hasWriteToken" class="setting-hint">{{ copy.tokenRequired }}</p>
      <div v-if="serviceNotice" class="connection-notice" role="status">{{ serviceNotice }}</div>
      <div v-if="serviceError" class="connection-error" role="alert">{{ serviceError }}</div>
      <details class="local-guide">
        <summary>{{ copy.guideTitle }}</summary>
        <ul>
          <li>{{ copy.guideOllama }}</li>
          <li>{{ copy.guideLm }}</li>
          <li>{{ copy.guideLlama }}</li>
          <li>{{ copy.guideApi }}</li>
        </ul>
        <p class="setting-hint">{{ copy.lanHint }}</p>
      </details>
    </section>

    <section class="local-builtin" aria-labelledby="local-builtin-title">
      <div class="local-subhead">
        <div>
          <strong id="local-builtin-title">{{ copy.builtinTitle }}</strong>
          <p class="setting-hint">{{ copy.note }}</p>
        </div>
        <button type="button" class="link-button" @click="reloadLocalModels()">{{ t("common.refresh") }}</button>
      </div>
      <p class="setting-hint local-model-root">{{ copy.root }}: <span class="mono">{{ localModels?.root || "data/models" }}</span></p>
      <div v-if="localModelsLoading" class="empty-note">{{ t("common.loading") }}</div>
      <div v-else-if="localModelsError" class="empty-note">{{ localModelsError }}</div>
      <div v-else-if="!localModels?.items.length" class="empty-note">{{ copy.empty }}</div>
      <div v-else class="local-model-list">
        <article v-for="item in localModels?.items" :key="item.id" class="local-model-card">
          <div class="local-model-card-head">
            <div>
              <strong>{{ item.name }}</strong>
              <small class="model-catalog-badge">{{ copy.catalogBadge }}</small>
            </div>
            <StatusPill :tone="localModelTone(item)" :label="localModelStatusLabel(item)" />
          </div>
          <p class="local-model-description">{{ itemCopy(item).description }}</p>
          <div class="local-model-meta">
            <span>{{ itemCopy(item).params }}</span>
            <span>{{ contextLabel(item.context) }} {{ copy.context }}</span>
            <span>{{ formatBytes(item.sizeBytes) }}</span>
            <span>{{ item.license }}</span>
          </div>
          <div v-if="item.status === 'downloading'" class="local-model-progress">
            <div class="local-model-progress-track">
              <div class="local-model-progress-bar" :style="{ width: `${Math.round(item.progress * 100)}%` }"></div>
            </div>
            <span class="mono">{{ Math.round(item.progress * 100) }}% · {{ formatBytes(item.downloadedBytes) }} / {{ formatBytes(item.sizeBytes) }}</span>
          </div>
          <p v-if="item.error" class="connection-error">{{ item.error }}</p>
          <div class="local-model-actions">
            <span v-if="item.verified" class="model-verified">{{ copy.verified }}</span>
            <template v-if="item.status !== 'ready' && item.status !== 'downloading'">
              <template v-if="confirmModelId === item.id">
                <span class="model-download-confirm" role="status">{{ confirmDownloadText(item) }}</span>
                <button
                  type="button"
                  class="link-button danger-link"
                  :disabled="!hasWriteToken || downloadingModelId === item.id"
                  @click="downloadLocalModel(item)"
                >
                  {{ copy.confirm }}
                </button>
                <button type="button" class="link-button" @click="confirmModelId = ''">{{ copy.cancel }}</button>
              </template>
              <button
                v-else
                type="button"
                class="link-button"
                :disabled="!hasWriteToken || downloadingModelId === item.id"
                @click="confirmLargeDownload(item)"
              >
                {{ item.status === 'failed' || item.status === 'partial' ? copy.retry : copy.download }}
              </button>
            </template>
            <button
              v-if="item.status === 'ready' && !item.active"
              type="button"
              class="link-button"
              :disabled="!hasWriteToken || activatingModelId === item.id"
              @click="activateLocalModel(item)"
            >
              {{ activatingModelId === item.id ? copy.activating : copy.activate }}
            </button>
            <button v-if="item.active" type="button" class="link-button danger-link" :disabled="!hasWriteToken" @click="stopLocalModel">
              {{ copy.stop }}
            </button>
          </div>
        </article>
      </div>
      <details class="local-guide">
        <summary>{{ copy.builtinGuideTitle }}</summary>
        <p class="setting-hint">{{ copy.runtimeHint }}</p>
        <p class="setting-hint">{{ copy.pythonHint }}</p>
      </details>
      <div v-if="localModelNotice" class="connection-notice" role="status">{{ localModelNotice }}</div>
      <div v-if="localModelError" class="connection-error" role="alert">{{ localModelError }}</div>
    </section>
  </div>
</template>

<style scoped>
.local-model-block { display: grid; gap: 14px; margin: 0 0 18px; padding: 16px; border: 1px solid var(--line); border-radius: var(--radius-md); background: color-mix(in srgb, var(--accent) 3%, var(--surface)); }
.local-model-block .settings-block-head { align-items: flex-start; }
.local-model-block .setting-hint { max-width: 68ch; }
.local-subhead { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
.local-subhead strong { color: var(--ink); font-size: 15px; }
.pill-button { flex: 0 0 auto; min-height: 34px; padding: 6px 12px; border: 1px solid var(--line-strong); border-radius: 999px; background: var(--surface); color: var(--ink-soft); font: inherit; font-size: 13px; font-weight: 600; cursor: pointer; }
.pill-button:hover:not(:disabled) { border-color: var(--accent); color: var(--accent-strong); }
.pill-button:disabled { opacity: 1; border-color: var(--line); background: var(--surface-soft); color: var(--muted-strong); cursor: default; }
.local-services, .local-builtin { display: grid; gap: 10px; padding-top: 12px; border-top: 1px solid var(--line); }
.local-service-list { display: grid; gap: 8px; }
.local-service-card { display: grid; gap: 10px; padding: 12px; border: 1px solid color-mix(in srgb, var(--accent) 26%, var(--line)); border-radius: var(--radius-sm); background: var(--surface); }
.local-service-title { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.local-service-title strong { font-size: 15px; color: var(--ink); }
.local-service-title code { min-width: 0; padding: 2px 7px; border-radius: 6px; background: var(--surface-soft); color: var(--muted-strong); font-size: 12px; overflow-wrap: anywhere; }
.service-dot { width: 8px; height: 8px; border-radius: 50%; background: var(--ok); box-shadow: 0 0 0 3px color-mix(in srgb, var(--ok) 18%, transparent); }
.local-service-empty { margin: 0; color: var(--muted-strong); font-size: 13px; line-height: 1.55; }
.local-service-controls { display: flex; align-items: flex-end; gap: 10px; flex-wrap: wrap; }
.local-service-model { display: grid; gap: 4px; flex: 1 1 180px; min-width: 0; color: var(--muted-strong); font-size: 12.5px; }
.local-service-model select { width: 100%; min-height: 38px; padding: 7px 10px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface); color: var(--ink); font: inherit; font-size: 13.5px; }
.solid-mini { min-height: 38px; padding: 8px 14px; border: 0; border-radius: var(--radius-sm); background: var(--accent); color: var(--accent-ink); font: inherit; font-size: 13px; font-weight: 600; cursor: pointer; }
.solid-mini:hover:not(:disabled) { background: var(--accent-strong); }
.solid-mini:disabled { opacity: .55; cursor: default; }
.local-service-empty-box { padding: 14px; border: 1px dashed var(--line-strong); border-radius: var(--radius-sm); background: var(--surface-soft); }
.local-service-empty-box strong { display: block; margin-bottom: 4px; color: var(--ink-soft); font-size: 14px; }
.local-service-empty-box p { margin: 0; color: var(--muted-strong); font-size: 13px; line-height: 1.55; }
.local-guide { border-top: 1px dashed var(--line); padding-top: 10px; }
.local-guide summary { color: var(--ink-soft); font-size: 13px; font-weight: 600; cursor: pointer; }
.local-guide ul { display: grid; gap: 5px; margin: 8px 0; padding-left: 18px; color: var(--muted-strong); font-size: 12.5px; line-height: 1.6; }
.local-guide .setting-hint { margin-top: 6px; font-size: 12.5px; }
.model-catalog-badge { display: inline-block; margin-left: 6px; padding: 1px 6px; border: 1px solid var(--line); border-radius: 999px; color: var(--ink-muted); font-size: 12px; font-weight: 500; }
.local-model-root { margin-top: 0; overflow-wrap: anywhere; }
.local-model-list { display: grid; gap: 8px; }
.local-model-card { display: grid; gap: 7px; padding: 12px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface); }
.local-model-card-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
.local-model-card-head strong { color: var(--ink); font-size: 15px; }
.local-model-description { margin: 0; color: var(--ink-soft); font-size: 13.5px; line-height: 1.6; }
.local-model-meta { display: flex; flex-wrap: wrap; gap: 4px 12px; color: var(--muted-strong); font-size: 12.5px; }
.local-model-progress { display: flex; align-items: center; gap: 10px; }
.local-model-progress-track { flex: 1; height: 6px; overflow: hidden; border-radius: 999px; background: var(--line); }
.local-model-progress-bar { height: 100%; border-radius: inherit; background: var(--accent); transition: width var(--fast) var(--ease); }
.local-model-progress .mono { color: var(--muted); font-size: 12px; white-space: nowrap; }
.local-model-actions { display: flex; align-items: center; justify-content: flex-end; flex-wrap: wrap; gap: 10px; min-height: 26px; }
.local-model-actions .setting-hint { margin: 0; max-width: 46ch; }
.model-verified { color: var(--accent); font-size: 12.5px; }
.local-model-block .empty-note { margin: 4px 0 0; padding: 16px; border: 1px dashed var(--line-strong); border-radius: var(--radius-sm); color: var(--muted-strong); font-size: 13.5px; line-height: 1.55; }
@media (max-width: 640px) {
  .local-model-block { padding: 13px; }
  .local-subhead { flex-direction: column; }
  .local-model-card-head { flex-direction: column; gap: 6px; }
  .local-model-progress { flex-direction: column; align-items: stretch; }
  .local-service-controls { align-items: stretch; }
  .solid-mini { width: 100%; }
}
.model-download-confirm { color: var(--ink-soft); font-size: 12.5px; line-height: 1.5; }
</style>

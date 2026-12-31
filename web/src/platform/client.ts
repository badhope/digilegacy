import { WRITE_TOKEN_KEY } from "./bootstrapToken";
import { COMMAND_PERMISSION, COMMANDS, INVOKE_PATH, type CommandName } from "./generated/ipc";
import { mockInvoke } from "./generated/mock";
import { cachedQuery, clearQueryCache, invalidateQuery, queryCacheKey } from "./queryCache";
import type {
  ReleaseView,
  ReleaseConfigureInput,
  ClaimCaseView, CheckupFixStep, HandoffCheckup, DemoStatus, DemoTriggerResult, DrillPage, DrillRecordInput, DrillRun, HandoffPasscodeResult, HandoffRevokeResult, HandoffStatus, HeirDraft, UsageSummary, AgentRuns, ApprovalPage, Approval, AssetsPage, Asset, AssetMutationInput, AssetDeleteResult, Attachment, AttachmentPage, AttachmentContent, AttachmentDeleteResult, Checkpoint, CheckpointPage, CheckpointVerify, CheckpointDrillResult, CheckpointRestore, CheckpointExport, LocalModelsPayload, LocalModelDiscovery, ConnectionKind,
  ConnectionItem,
  ConnectionUpsertInput,
  ConnectionDeleteResult, ConnectionPage, ConnectionTestResult, DiscoveryResult, HarnessStatus, AgentSkillPage, AgentSkill, SkillUpsertInput, SkillDeleteResult, BulkCreateResult, AuditPage, AuditVerifyResult, CheckinResult, DeliverableExport, Envelope, JobDetail, NotificationPage, NotificationSendResult, Overview, Plan, PoliciesPage, Policy, PolicyCandidate, PolicyCandidatePage, PolicySyncResult, RunDetail, RunPlan, SecuritySharesCreateInput, SecuritySharesKit, SecuritySharesRecoverInput, SecurityStatus, Trigger, TriggerEventPage } from "./types";

const USE_MOCK = import.meta.env.VITE_USE_MOCK === "true";
const API_BASE = import.meta.env.VITE_API_BASE ?? "";

function readWriteToken(): string {
  if (typeof window === "undefined") return "";
  return window.sessionStorage.getItem(WRITE_TOKEN_KEY) ?? "";
}

function persistWriteToken(token: string): void {
  if (typeof window === "undefined") return;
  if (token) {
    window.sessionStorage.setItem(WRITE_TOKEN_KEY, token);
  } else {
    window.sessionStorage.removeItem(WRITE_TOKEN_KEY);
  }
}

function traceId(): string {
  return `tr_web_${Date.now().toString(36)}_${Math.random().toString(16).slice(2, 8)}`;
}

const mockAttachments: Attachment[] = [];
const mockAttachmentContents = new Map<string, string>();
const mockCheckpoints: Checkpoint[] = [];
let mockDemoMode = false;
let mockDemoTriggered = false;
let mockCheckupFixed = false;
let mockFixApproval: Approval | null = null;
let mockOverlayReady = false;

function mockCheckupReport(score: number, fixed: boolean): HandoffCheckup {
  const findings = fixed
    ? [
        {
          id: "asset-credential-3",
          severity: "warning" as const,
          category: "asset",
          title: "「个人域名与博客」未注明凭据位置",
          detail: "家人知道这项资产存在，但不知道密码、恢复码或关键设备放在哪里。",
          suggestion: "在资产详情补充存放位置（只写位置，不写密码本身），或上传加密凭据附件。",
          targetType: "asset",
          targetId: "ast_01",
          targetName: "个人域名与博客",
          autoFixable: false,
          fixLabel: "",
          actionRoute: "/assets/ast_01",
        },
        {
          id: "drill-none",
          severity: "info" as const,
          category: "drill",
          title: "还没有完成一次交接演练",
          detail: "演练能让家人提前知道从哪里进入领取页、需要准备什么材料。",
          suggestion: "在交付页完成一次三步演练，记录演练结果。",
          targetType: "drill",
          targetId: "",
          targetName: "",
          autoFixable: false,
          fixLabel: "",
          actionRoute: "/deliverables#drill",
        },
      ]
    : [
        {
          id: "asset-beneficiary-3",
          severity: "warning" as const,
          category: "asset",
          title: "「云端家庭照片」未指定受益人",
          detail: "发生交付时，家人无法确认这项资产应由谁接手。",
          suggestion: "可由 Agent 按主要执行人「林晓梅」补全受益人姓名与联系方式，写入前需要你审批。",
          targetType: "asset",
          targetId: "ast_01",
          targetName: "云端家庭照片",
          autoFixable: true,
          fixLabel: "请 Agent 按主要执行人林晓梅补全",
          actionRoute: "/assets/ast_01",
        },
        {
          id: "heir-email-2",
          severity: "warning" as const,
          category: "heir",
          title: "继承人「林晓峰」缺少邮箱",
          detail: "触发后无法直接通知这位家人；家人领取链接需要由其他继承人转达。",
          suggestion: "在规划页补充接收邮箱；这是家人能否独立打开领取页的关键一环。",
          targetType: "heir",
          targetId: "2",
          targetName: "林晓峰",
          autoFixable: false,
          fixLabel: "",
          actionRoute: "/planning",
        },
        {
          id: "drill-none",
          severity: "info" as const,
          category: "drill",
          title: "还没有完成一次交接演练",
          detail: "演练能让家人提前知道从哪里进入领取页、需要准备什么材料。",
          suggestion: "在交付页完成一次三步演练，记录演练结果。",
          targetType: "drill",
          targetId: "",
          targetName: "",
          autoFixable: false,
          fixLabel: "",
          actionRoute: "/deliverables#drill",
        },
      ];
  return {
    score,
    grade: score >= 85 ? "交接就绪" : score >= 60 ? "基本稳妥" : "需要完善",
    summary: fixed
      ? "6 项资产中 6 项资料完整；发现 2 个待完善点，其中 0 项可由 Agent 在你审批后修复。"
      : "6 项资产中 5 项资料完整；发现 3 个待完善点，其中 1 项可由 Agent 在你审批后修复。",
    checkedAt: new Date().toISOString(),
    assetsScanned: 6,
    assetsReady: fixed ? 6 : 5,
    heirsTotal: 2,
    heirsReady: 1,
    criticalCount: 0,
    warningCount: fixed ? 1 : 2,
    infoCount: 1,
    findings,
    fixSteps: fixed
      ? []
      : [
          {
            findingId: "asset-beneficiary-3",
            label: "按主要执行人补全「云端家庭照片」的受益人",
            tool: "assets.update",
            args: { id: "ast_01", name: "云端家庭照片", kind: "file", beneficiary: "林晓梅", beneficiaryContact: "xiaomei.lin@example.com" },
          } satisfies CheckupFixStep,
        ],
  };
}

function mockDemoStatus(): DemoStatus {
  return {
    demoMode: mockDemoMode,
    hasData: mockDemoMode,
    seededAt: mockDemoMode ? new Date().toISOString() : "",
    triggered: mockDemoMode && mockDemoTriggered,
    familyPath: mockDemoMode && mockDemoTriggered ? "/family/demo-family-token" : "",
    holderName: mockDemoMode ? "林建国" : "",
    sampleAssets: mockDemoMode ? 6 : 0,
    sampleHeirs: mockDemoMode ? 2 : 0,
    releasedAt: mockDemoMode && mockDemoTriggered ? new Date().toISOString() : "",
  };
}

function ensureMockOverlay(): void {
  if (mockOverlayReady) return;
  mockOverlayReady = true;
  const page = mockInvoke(COMMANDS.assetsAttachmentsList) as AttachmentPage;
  for (const item of page.items) {
    mockAttachments.push(item.assetId === "1" ? { ...item, assetId: "ast_01" } : item);
  }
  const content = mockInvoke(COMMANDS.assetsAttachmentsGet) as AttachmentContent;
  mockAttachmentContents.set(content.id, content.contentBase64);
  const checkpoints = mockInvoke(COMMANDS.securityCheckpointList) as CheckpointPage;
  mockCheckpoints.push(...checkpoints.items);
}

function mockData(name: CommandName, args: Record<string, unknown>): unknown {
  ensureMockOverlay();
  const now = new Date().toISOString();
  switch (name) {
    case COMMANDS.assetsAttachmentsList: {
      const items = mockAttachments.filter((item) => item.assetId === String(args.assetId ?? ""));
      return { items, total: items.length };
    }
    case COMMANDS.assetsAttachmentsCreate: {
      const contentBase64 = String(args.contentBase64 ?? "");
      const created: Attachment = {
        id: `att_mock_${Date.now().toString(36)}`,
        assetId: String(args.assetId ?? ""),
        name: String(args.name ?? "附件"),
        mime: String(args.mime ?? "application/octet-stream"),
        size: Math.floor((contentBase64.length * 3) / 4),
        sha256: "mock-sha256",
        createdAt: now,
      };
      mockAttachments.unshift(created);
      mockAttachmentContents.set(created.id, contentBase64);
      return created;
    }
    case COMMANDS.assetsAttachmentsGet: {
      const id = String(args.id ?? "");
      const item = mockAttachments.find((entry) => entry.id === id);
      if (!item) throw new Error("not found");
      return { ...item, contentBase64: mockAttachmentContents.get(id) ?? "" };
    }
    case COMMANDS.assetsAttachmentsDelete: {
      const id = String(args.id ?? "");
      const index = mockAttachments.findIndex((entry) => entry.id === id);
      const [removed] = index >= 0 ? mockAttachments.splice(index, 1) : [];
      mockAttachmentContents.delete(id);
      return { id, assetId: removed?.assetId ?? "", deleted: true };
    }
    case COMMANDS.securityCheckpointList:
      return { items: mockCheckpoints, total: mockCheckpoints.length };
    case COMMANDS.securityCheckpointCreate: {
      const created: Checkpoint = {
        id: `${now.replace(/[-:.TZ]/g, "").slice(0, 20)}`,
        label: String(args.label ?? "") || "手动检查点",
        createdAt: now,
        schemaVersion: 22,
        size: 3584000,
        auto: false,
      };
      mockCheckpoints.unshift(created);
      return created;
    }
    case COMMANDS.securityCheckpointVerify: {
      const item = mockCheckpoints.find((entry) => entry.id === String(args.id ?? ""));
      return { verified: true, id: item?.id ?? "", schemaVersion: item?.schemaVersion ?? 22, createdAt: item?.createdAt ?? now };
    }
    case COMMANDS.securityCheckpointRestore: {
      const item = mockCheckpoints.find((entry) => entry.id === String(args.id ?? ""));
      return {
        scheduled: true,
        restartRequired: true,
        checkpointId: item?.id ?? "",
        label: item?.label ?? "",
        createdAt: item?.createdAt ?? now,
        schemaVersion: item?.schemaVersion ?? 22,
      };
    }
    case COMMANDS.handoffCheckup:
      return mockCheckupReport(mockCheckupFixed ? 81 : 73, mockCheckupFixed);
    case COMMANDS.demoStatus:
      return mockDemoStatus();
    case COMMANDS.demoLoad:
    case COMMANDS.demoReset:
      mockDemoMode = true;
      mockDemoTriggered = false;
      mockCheckupFixed = false;
      mockFixApproval = null;
      return mockDemoStatus();
    case COMMANDS.agentRunsStart: {
      const steps = Array.isArray(args.steps) ? (args.steps as Array<{ tool: string; args: Record<string, unknown> }>) : [];
      const first = steps[0] ?? { tool: "assets.update", args: {} };
      mockFixApproval = {
        id: "apr_fix_mock",
        runId: "run_fix_mock",
        tool: first.tool,
        objectKey: String(first.args.id ?? "ast_01"),
        diff: JSON.stringify(
          { asset: "云端家庭照片", beneficiary: { before: "", after: "林晓梅" }, beneficiaryContact: { before: "", after: "xiaomei.lin@example.com" } },
          null,
          2,
        ),
        status: "pending",
        reason: "",
        createdAt: now,
        decidedAt: "",
      };
      const detail: RunDetail = {
        id: "run_fix_mock",
        status: "waiting_approval",
        task: String(args.task ?? "修复交接体检发现的问题"),
        steps: steps.map((step, index) => ({
          tool: step.tool,
          args: step.args,
          status: index === 0 ? "pending_approval" : "queued",
          error: "",
          at: now,
        })),
        toolsUsed: first.tool,
        rounds: 1,
        startedAt: now,
        durationMs: 18,
        finalText: "等待审批 apr_fix_mock: assets.update",
        tokens: 0,
        tokensIn: 0,
        tokensOut: 0,
        costMicros: 0,
        usagePriced: false,
        planId: "",
      };
      return detail;
    }
    case COMMANDS.agentApprovalsList:
      if (mockFixApproval) {
        return { items: [mockFixApproval], pending: mockFixApproval.status === "pending" ? 1 : 0 };
      }
      return undefined;
    case COMMANDS.agentApprovalsDecide: {
      if (mockFixApproval && String(args.id ?? "") === mockFixApproval.id) {
        const decision = String(args.decision ?? "");
        mockFixApproval = {
          ...mockFixApproval,
          status: decision === "approve" ? "approved" : "rejected",
          reason: String(args.reason ?? ""),
          decidedAt: now,
        };
        if (decision === "approve") mockCheckupFixed = true;
        return mockFixApproval;
      }
      return undefined;
    }
    case COMMANDS.demoTrigger: {
      mockDemoMode = true;
      mockDemoTriggered = true;
      return {
        triggered: true,
        releasedAt: now,
        familyPath: "/family/demo-family-token",
        notifications: 2,
        events: 4,
      } satisfies DemoTriggerResult;
    }
    case COMMANDS.securityCheckpointExport: {
      const item = mockCheckpoints.find((entry) => entry.id === String(args.id ?? ""));
      const fixture = mockInvoke(name) as CheckpointExport;
      return {
        ...fixture,
        fileName: `digilegacy-${item?.id ?? "checkpoint"}.backup.json`,
        size: item?.size ?? fixture.size,
        manifest: { ...fixture.manifest, schemaVersion: item?.schemaVersion ?? 22 },
      };
    }
    case COMMANDS.securityCheckpointImport: {
      const manifest = (args.manifest ?? {}) as Record<string, unknown>;
      const label = String(args.label ?? "").trim() || `导入：${String(args.fileName ?? "备份.json")}`;
      const created: Checkpoint = {
        id: `${now.replace(/[-:.TZ]/g, "").slice(0, 20)}-import`,
        label,
        createdAt: now,
        schemaVersion: Number(manifest.schema_version ?? 22),
        size: Number(manifest.size ?? 0),
        auto: false,
      };
      mockCheckpoints.unshift(created);
      return {
        scheduled: true,
        restartRequired: true,
        checkpointId: created.id,
        label: created.label,
        createdAt: created.createdAt,
        schemaVersion: created.schemaVersion,
      } satisfies CheckpointRestore;
    }
    default:
      return undefined;
  }
}

function mockEnvelope<T>(name: CommandName, args: Record<string, unknown> = {}): Envelope<T> {
  const fixture = mockInvoke(name);
  let data: unknown = mockData(name, args);
  if (data === undefined) {
    data =
      name === COMMANDS.assetsUpdate || name === COMMANDS.assetsCreate
        ? { ...(fixture as Record<string, unknown>), ...args }
        : fixture;
  }
  return {
    success: true,
    code: "OK",
    message: "mock",
    data: data as T,
    details: null,
    traceId: traceId(),
  };
}

function networkFailure<T>(message: string): Envelope<T> {
  return {
    success: false,
    code: "NETWORK",
    message,
    data: null as T,
    details: null,
    traceId: traceId(),
  };
}

async function invoke<T>(name: CommandName, args: Record<string, unknown> = {}): Promise<Envelope<T>> {
  if (USE_MOCK) {
    await new Promise((resolve) => setTimeout(resolve, name === COMMANDS.appOverview ? 320 : 180));
    return mockEnvelope<T>(name, args);
  }

  const token = COMMAND_PERMISSION[name] === "write" ? readWriteToken() : "";
  const headers: Record<string, string> = { "Content-Type": "application/json" };
  if (token) headers.Authorization = `Bearer ${token}`;

  let response: Response;
  try {
    response = await fetch(`${API_BASE}${INVOKE_PATH}`, {
      method: "POST",
      headers,
      body: JSON.stringify({ name, args }),
    });
  } catch {
    return networkFailure<T>("无法连接平台 API，请确认服务已启动。");
  }

  let envelope: Envelope<T>;
  try {
    envelope = (await response.json()) as Envelope<T>;
  } catch {
    return networkFailure<T>(
      response.status >= 500
        ? `平台 API 暂不可用（HTTP ${response.status}）。`
        : `平台 API 返回了无法解析的响应（HTTP ${response.status}）。`,
    );
  }
  if (!response.ok && envelope.success) {
    return {
      ...envelope,
      success: false,
      code: `HTTP_${response.status}`,
      message: `Platform API 返回 HTTP ${response.status}`,
    };
  }
  return envelope;
}

async function read<T>(name: CommandName, args: Record<string, unknown>, scope: string): Promise<Envelope<T>> {
  return cachedQuery<T>(`${scope}:${queryCacheKey(name, args)}`, () => invoke<T>(name, args));
}

async function write<T>(
  name: CommandName,
  args: Record<string, unknown>,
  scopes: string[],
): Promise<Envelope<T>> {
  const envelope = await invoke<T>(name, args);
  if (envelope.success) {
    for (const scope of scopes) invalidateQuery(scope);
    invalidateQuery("audit");
  }
  return envelope;
}

const MOCK_LOCAL_MODELS: LocalModelsPayload = {
  items: [
    {
      id: "minicpm5-1b",
      name: "MiniCPM5-1B",
      params: "1.08B 稠密",
      context: 131072,
      sizeBytes: 688065920,
      sha256: "81b64d05a23b17b34c475f42b3e72fbde62d4b92cc34541f7a8031d0752deafa",
      license: "Apache-2.0",
      description: "轻量测试候选：1.08B 稠密参数，128K 上下文，标准 Llama 架构。",
      runtime: "llama.cpp",
      fileName: "MiniCPM5-1B-Q4_K_M.gguf",
      downloadUrl: "https://modelscope.cn/models/OpenBMB/MiniCPM5-1B-GGUF",
      modelId: "MiniCPM5-1B-Q4_K_M",
      downloadedBytes: 688065920,
      verified: true,
      status: "ready",
      progress: 1,
      error: null,
      active: false,
    },
  ],
  root: "data/models",
  active: null,
  runtime: { running: false },
};

const MOCK_LOCAL_DISCOVERY: LocalModelDiscovery = {
  services: [
    {
      id: "ollama",
      name: "Ollama",
      port: 11434,
      baseUrl: "http://127.0.0.1:11434/v1",
      models: ["qwen2.5:1.5b", "llama3.2:3b"],
    },
  ],
};

async function localModelRequest<T>(path: string, method: "GET" | "POST"): Promise<Envelope<T>> {
  if (USE_MOCK) {
    return {
      success: true,
      code: "OK",
      message: "mock",
      data: (path.endsWith("/discover") ? MOCK_LOCAL_DISCOVERY : MOCK_LOCAL_MODELS) as T,
      details: null,
      traceId: traceId(),
    };
  }
  const headers: Record<string, string> = { "Content-Type": "application/json" };
  const token = readWriteToken();
  if (token) headers.Authorization = `Bearer ${token}`;
  let response: Response;
  try {
    response = await fetch(`${API_BASE}${path}`, { method, headers });
  } catch {
    return networkFailure<T>("无法连接本地模型服务，请确认平台 API 已启动。");
  }
  let envelope: Envelope<T>;
  try {
    envelope = (await response.json()) as Envelope<T>;
  } catch {
    return networkFailure<T>(
      response.status >= 500
        ? `本地模型服务暂不可用（HTTP ${response.status}）。`
        : `本地模型服务返回了无法解析的响应（HTTP ${response.status}）。`,
    );
  }
  if (!response.ok && envelope.success) {
    return {
      ...envelope,
      success: false,
      code: `HTTP_${response.status}`,
      message: `Platform API 返回 HTTP ${response.status}`,
    };
  }
  return envelope;
}

export const platformClient = {
  commands: COMMANDS,
  useMock: USE_MOCK,
  getWriteToken: readWriteToken,
  setWriteToken: (token: string) => {
    persistWriteToken(token);
    clearQueryCache();
    if (typeof window !== "undefined") {
      window.dispatchEvent(new Event("digilegacy:write-token"));
    }
  },

  getOverview: () => read<Overview>(COMMANDS.appOverview, {}, "overview"),
  listAssets: (args: Record<string, unknown> = {}) => read<AssetsPage>(COMMANDS.assetsList, args, "assets"),
  getAsset: (id: string) => read<Asset>(COMMANDS.assetsGet, { id }, "assets"),
  createAsset: (args: AssetMutationInput) =>
    write<Asset>(COMMANDS.assetsCreate, { ...args } as Record<string, unknown>, ["assets", "overview"]),
  updateAsset: (args: AssetMutationInput & { id: string }) =>
    write<Asset>(COMMANDS.assetsUpdate, { ...args } as Record<string, unknown>, ["assets", "overview"]),
  deleteAsset: (id: string, confirm: boolean) =>
    write<AssetDeleteResult>(COMMANDS.assetsDelete, { id, confirm }, ["assets", "overview"]),
  discoverAssets: (args: { category?: string; q?: string } = {}) =>
    read<DiscoveryResult>(COMMANDS.assetsDiscover, args, "assets.discover"),
  bulkCreateAssets: (items: Array<{ name: string; kind: string; platform?: string; value?: string; note?: string }>) =>
    write<BulkCreateResult>(COMMANDS.assetsBulkCreate, { items }, ["assets", "overview", "assets.discover"]),
  getPlan: () => read<Plan>(COMMANDS.planGet, {}, "plan"),
  setPlanProfile: (name: string, email?: string) =>
    write<Plan>(
      COMMANDS.planProfileSet,
      email === undefined ? { name } : { name, email },
      ["plan", "overview"],
    ),
  setPlanHeirs: (heirs: HeirDraft[]) =>
    write<Plan>(COMMANDS.planHeirsSet, { heirs }, ["plan", "overview"]),
  configureTrigger: (args: { enabled?: boolean; days?: number; pauseDays?: number }) =>
    write<Trigger>(COMMANDS.triggerConfigure, args, ["plan", "trigger.events", "overview"]),
  evaluateTrigger: () => write<Trigger>(COMMANDS.triggerEvaluate, {}, ["plan", "trigger.events", "overview"]),
  triggerEvents: (args: Record<string, unknown> = {}) => read<TriggerEventPage>(COMMANDS.triggerEventsList, args, "trigger.events"),
  listConnections: (args: Record<string, unknown> = {}) => read<ConnectionPage>(COMMANDS.connectionsList, args, "connections"),
  testConnection: (args: { kind: ConnectionKind; id?: number; label?: string; endpoint?: string; token?: string }) =>
    write<ConnectionTestResult>(COMMANDS.connectionsTest, args, ["connections"]),
  saveConnection: (args: ConnectionUpsertInput) =>
    write<ConnectionItem>(COMMANDS.connectionsUpsert, { ...args } as Record<string, unknown>, ["connections", "overview"]),
  deleteConnection: (id: string) =>
    write<ConnectionDeleteResult>(COMMANDS.connectionsDelete, { id }, ["connections", "overview"]),
  harnessStatus: () => read<HarnessStatus>(COMMANDS.agentHarnessStatus, {}, "harness"),
  listSkills: () => read<AgentSkillPage>(COMMANDS.skillsList, {}, "skills"),
  listDrills: () => read<DrillPage>(COMMANDS.drillsList, {}, "drills"),
  recordDrill: (args: DrillRecordInput) =>
    write<DrillRun>(COMMANDS.drillsRecord, { ...args } as Record<string, unknown>, ["drills", "overview"]),
  handoffStatus: () => read<HandoffStatus>(COMMANDS.deliverHandoffList, {}, "handoff"),
  getRelease: () => read<ReleaseView>(COMMANDS.deliverReleaseGet, {}, "release"),
  configureRelease: (input: ReleaseConfigureInput) =>
    write<ReleaseView>(COMMANDS.deliverReleaseConfigure, { ...input } as unknown as Record<string, unknown>, ["release", "handoff", "overview"]),
  getClaimCase: () => read<ClaimCaseView>(COMMANDS.deliverClaimGet, {}, "claim"),
  updateClaimTask: (input: { id: string; status: string; assignee?: string; note?: string }) =>
    write<ClaimCaseView>(COMMANDS.deliverClaimUpdate, input, ["claim", "handoff", "overview"]),
  revokeHandoff: () =>
    write<HandoffRevokeResult>(COMMANDS.deliverHandoffRevoke, {}, ["handoff", "overview", "audit"]),
  setHandoffPasscode: (passcode: string) =>
    write<HandoffPasscodeResult>(COMMANDS.deliverHandoffPasscode, { passcode }, ["handoff", "overview", "audit"]),
  saveSkill: (args: SkillUpsertInput) =>
    write<AgentSkill>(COMMANDS.skillsUpsert, { ...args } as Record<string, unknown>, ["skills", "harness"]),
  deleteSkill: (id: string) =>
    write<SkillDeleteResult>(COMMANDS.skillsDelete, { id }, ["skills", "harness"]),
  listNotifications: (args: Record<string, unknown> = {}) => read<NotificationPage>(COMMANDS.notificationsList, args, "notifications"),
  sendNotifications: (args: Record<string, unknown> = {}) => write<NotificationSendResult>(COMMANDS.notificationsSend, args, ["notifications"]),
  checkin: () => write<CheckinResult>(COMMANDS.triggerCheckin, {}, ["plan", "trigger.events", "overview", "audit", "handoff"]),
  listPolicies: (args: Record<string, unknown> = {}) => read<PoliciesPage>(COMMANDS.policiesList, args, "policies"),
  getPolicy: (id: string) => read<Policy>(COMMANDS.policiesGet, { id }, "policies"),
  setPolicyProvenance: (args: { id: string; status: string; sourceUrl?: string; note?: string }) =>
    write<Policy>(COMMANDS.policiesProvenanceSet, args, ["policies", "overview"]),
  syncPolicies: (since = "") =>
    write<PolicySyncResult>(COMMANDS.policiesSync, { since }, ["policy.candidates", "audit", "overview"]),
  listPolicyCandidates: (args: Record<string, unknown> = {}) =>
    read<PolicyCandidatePage>(COMMANDS.policiesCandidatesList, args, "policy.candidates"),
  decidePolicyCandidate: (args: { id: string; action: "approve" | "reject"; note?: string }) =>
    write<PolicyCandidate>(COMMANDS.policiesCandidateDecide, args, ["policies", "policy.candidates", "audit", "overview"]),
  exportDeliverable: (kind: string, locale = "zh-CN") =>
    write<DeliverableExport>(COMMANDS.deliverExport, { kind, locale, wait: false }, ["jobs", "overview"]),
  // Job/run detail is polled or streamed; never cache volatile progress.
  getJob: (id: string) => invoke<JobDetail>(COMMANDS.jobsGet, { id }),
  cancelJob: (id: string) => write<JobDetail>(COMMANDS.jobsCancel, { id }, ["jobs"]),
  exportUrl: (path: string) => `${API_BASE}${path}`,
  listRuns: (args: Record<string, unknown> = {}) => read<AgentRuns>(COMMANDS.agentRunsList, args, "agent.runs"),
  getRun: (id: string) => invoke<RunDetail>(COMMANDS.agentRunsGet, { id }),
  usageSummary: (days = 30) => read<UsageSummary>(COMMANDS.agentUsageSummary, { days }, "agent.usage"),
  planRun: (task: string, maxSteps = 20) =>
    write<RunPlan>(COMMANDS.agentRunsPlan, { task, maxSteps }, ["agent.usage", "agent.runs"]),
  startRun: (task: string, steps: Array<{ tool: string; args: Record<string, unknown> }>, maxSteps = 20, maxWriteSteps = 5, planId = "") =>
    write<RunDetail>(COMMANDS.agentRunsStart, { task, steps, maxSteps, maxWriteSteps, ...(planId ? { planId } : {}) }, ["agent.runs", "agent.usage", "overview", "agent.approvals"]),
  cancelRun: (id: string) => write<RunDetail>(COMMANDS.agentRunsCancel, { id }, ["agent.runs", "overview", "agent.approvals"]),
  retryRun: (id: string) => write<RunDetail>(COMMANDS.agentRunsRetry, { id }, ["agent.runs", "overview", "agent.approvals"]),
  listLocalModels: () => localModelRequest<LocalModelsPayload>("/api/v1/local-models", "GET"),
  discoverLocalModels: () => localModelRequest<LocalModelDiscovery>("/api/v1/local-models/discover", "GET"),
  downloadLocalModel: (id: string) => localModelRequest<Record<string, unknown>>(`/api/v1/local-models/${encodeURIComponent(id)}/download`, "POST"),
  activateLocalModel: (id: string) => localModelRequest<LocalModelsPayload>(`/api/v1/local-models/${encodeURIComponent(id)}/activate`, "POST"),
  stopLocalModel: () => localModelRequest<Record<string, unknown>>("/api/v1/local-models/stop", "POST"),
  listAttachments: (assetId: string) =>
    read<AttachmentPage>(COMMANDS.assetsAttachmentsList, { assetId }, "attachments"),
  createAttachment: (args: { assetId: string; name: string; mime: string; contentBase64: string }) =>
    write<Attachment>(COMMANDS.assetsAttachmentsCreate, { ...args }, ["attachments"]),
  getAttachment: (id: string) => invoke<AttachmentContent>(COMMANDS.assetsAttachmentsGet, { id }),
  deleteAttachment: (id: string) =>
    write<AttachmentDeleteResult>(COMMANDS.assetsAttachmentsDelete, { id }, ["attachments"]),
  listCheckpoints: () => read<CheckpointPage>(COMMANDS.securityCheckpointList, {}, "checkpoints"),
  createCheckpoint: (label: string) =>
    write<Checkpoint>(COMMANDS.securityCheckpointCreate, { label }, ["checkpoints", "security"]),
  verifyCheckpoint: (id: string) => invoke<CheckpointVerify>(COMMANDS.securityCheckpointVerify, { id }),
  drillCheckpoint: (id: string) => invoke<CheckpointDrillResult>(COMMANDS.securityCheckpointDrill, { id }),
  restoreCheckpoint: (id: string) =>
    write<CheckpointRestore>(COMMANDS.securityCheckpointRestore, { id }, ["checkpoints", "security"]),
  exportCheckpoint: (id: string) => invoke<CheckpointExport>(COMMANDS.securityCheckpointExport, { id }),
  importCheckpoint: (payload: { fileName: string; label?: string; manifest: Record<string, unknown>; databaseBase64: string }) =>
    write<CheckpointRestore>(COMMANDS.securityCheckpointImport, payload, ["checkpoints", "security"]),
  getSecurity: () => read<SecurityStatus>(COMMANDS.securityStatus, {}, "security"),
  createSecurityShares: (input: SecuritySharesCreateInput) =>
    write<SecuritySharesKit>(
      COMMANDS.securitySharesCreate,
      {
        threshold: input.threshold,
        total: input.total,
        ...(input.passphrase ? { passphrase: input.passphrase } : {}),
      },
      ["security"],
    ),
  recoverSecurityShares: (input: SecuritySharesRecoverInput) =>
    invoke<SecurityStatus>(COMMANDS.securitySharesRecover, {
      codes: input.codes,
      ...(input.passphrase ? { passphrase: input.passphrase } : {}),
    }),
  listAudit: (args: Record<string, unknown> = {}) => read<AuditPage>(COMMANDS.auditList, args, "audit"),
  verifyAudit: () => invoke<AuditVerifyResult>(COMMANDS.auditVerify, {}),
  reanchorAudit: () => write<AuditVerifyResult>(COMMANDS.auditReanchor, {}, ["audit"]),
  handoffCheckup: () => invoke<HandoffCheckup>(COMMANDS.handoffCheckup, {}),
  getDemo: () => read<DemoStatus>(COMMANDS.demoStatus, {}, "demo"),
  loadDemo: () =>
    write<DemoStatus>(COMMANDS.demoLoad, {}, ["demo", "overview", "checkup", "assets", "plan", "handoff", "drills", "agent.approvals", "audit"]),
  resetDemo: () =>
    write<DemoStatus>(COMMANDS.demoReset, {}, ["demo", "overview", "checkup", "assets", "plan", "handoff", "drills", "agent.approvals", "audit"]),
  triggerDemo: () =>
    write<DemoTriggerResult>(COMMANDS.demoTrigger, {}, ["demo", "overview", "checkup", "plan", "trigger.events", "notifications", "handoff", "audit"]),
  listApprovals: (args: Record<string, unknown> = {}) => read<ApprovalPage>(COMMANDS.agentApprovalsList, args, "agent.approvals"),
  decideApproval: (id: string, decision: "approve" | "reject", reason = "") =>
    write<Approval>(COMMANDS.agentApprovalsDecide, { id, decision, reason }, ["agent.approvals", "agent.runs", "overview"]),
};

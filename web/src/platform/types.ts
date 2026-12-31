export type Locale = "zh-CN" | "en-US";

export interface Envelope<T> {
  success: boolean;
  code: string;
  message: string;
  data: T | null;
  details: Record<string, unknown> | null;
  traceId: string;
}

export type ModuleStatus = "ready" | "planned" | "degraded";

export interface OverviewModule {
  id: string;
  label: string;
  status: ModuleStatus;
}

export interface OverviewActivity {
  at: string;
  title: string;
  kind: string;
}

export interface OverviewAssetKind {
  kind: string;
  count: number;
}

export interface Overview {
  workspace: string;
  completion: number;
  assetsTotal: number;
  heirsTotal: number;
  approvalsPending: number;
  alerts: number;
  drillsTotal: number;
  drillsPassed: number;
  lastDrillAt: string;
  triggerEnabled: boolean;
  heirsMissingEmail: number;
  profileReady: boolean;
  assetKinds: OverviewAssetKind[];
  modules: OverviewModule[];
  activity: OverviewActivity[];
}

export type DrillResult = "passed" | "partial" | "blocked";
export type DrillCheckId =
  | "found_package"
  | "understood_steps"
  | "materials_ready"
  | "reach_heir"
  | "support_path"
  | "independent";

export interface DrillCheck {
  id: DrillCheckId;
  ok: boolean;
  note: string;
}

export type DrillScenario = "general" | "phone_unreachable" | "hospital" | "first_day";

export interface DrillRun {
  id: string;
  startedAt: string;
  finishedAt: string;
  result: DrillResult;
  scenario: DrillScenario;
  platformCount: number;
  checkCount: number;
  blockerCount: number;
  checks: DrillCheck[];
  blockers: string;
  suggestions: string;
  durationSeconds: number;
  planComplete: boolean;
  locale: string;
  createdAt: string;
}

export interface DrillPage {
  items: DrillRun[];
  total: number;
}

export interface DrillRecordInput {
  checks: Array<{ id: DrillCheckId; ok: boolean; note?: string }>;
  blockers?: string;
  suggestions?: string;
  durationSeconds?: number;
  locale?: "zh-CN" | "en-US";
  scenario?: DrillScenario;
}

export interface HandoffLink {
  id: number;
  triggerEventId: number;
  createdAt: string;
  lastUsedAt: string;
  expiresAt: string;
  useCount: number;
  revokedAt: string;
}

export interface HandoffStatus {
  released: boolean;
  triggerEnabled: boolean;
  heirsWithEmail: number;
  channelConfigured: boolean;
  publicBaseUrl: string;
  passcodeEnabled: boolean;
  links: HandoffLink[];
}

export interface HandoffRevokeResult {
  revoked: number;
  revokedAt: string;
}

export interface HandoffPasscodeResult {
  passcodeEnabled: boolean;
  updatedAt: string;
}

export type AssetKind =
  | "account"
  | "file"
  | "device"
  | "domain"
  | "subscription"
  | "physical"
  | "financial"
  | "real_estate"
  | "vehicle"
  | "intellectual_property"
  | "business"
  | "virtual_item"
  | "membership"
  | "identity"
  | "other";
export type AssetStatus = "active" | "archived";
export type AssetValueStatus = "market" | "appraised" | "insured" | "unknown";

export interface AssetDeleteResult {
  id: string;
  deleted: boolean;
}

export interface AssetMutationInput {
  id?: string;
  name: string;
  kind: AssetKind;
  platform?: string;
  value?: string;
  valueStatus?: AssetValueStatus;
  note?: string;
  identifier?: string;
  ownershipShare?: string;
  beneficiary?: string;
  beneficiaryContact?: string;
  credentialLocation?: string;
  expiresAt?: string;
  quantity?: string;
  unit?: string;
  status?: AssetStatus;
}

export interface Asset {
  id: string;
  name: string;
  kind: AssetKind;
  platform: string;
  status: AssetStatus;
  value: string;
  valueStatus: AssetValueStatus;
  note: string;
  identifier: string;
  ownershipShare: string;
  beneficiary: string;
  beneficiaryContact: string;
  credentialLocation: string;
  expiresAt: string;
  quantity: string;
  unit: string;
  updatedAt: string;
}

export interface AssetsPage {
  items: Asset[];
  nextCursor: string | null;
  total: number;
}

export interface DiscoveryCategory {
  id: string;
  label: string;
  labelEn: string;
  count: number;
}

export interface DiscoverySuggestion {
  id: string;
  name: string;
  kind: AssetKind;
  platform: string;
  category: string;
  reason: string;
  reasonEn: string;
  exists: boolean;
}

export interface DiscoveryResult {
  categories: DiscoveryCategory[];
  suggestions: DiscoverySuggestion[];
  total: number;
}

export interface BulkCreateResult {
  created: number;
  skipped: number;
  items: Asset[];
}

export interface Heir {
  id: string;
  name: string;
  role: string;
  email: string;
  phone: string;
}

export interface HeirDraft {
  id?: string;
  name: string;
  role?: string;
  email?: string;
  phone?: string;
  isExecutor?: boolean;
}

export interface CheckinResult {
  checkedInAt: string;
  nextCheckAt: string;
  status: string;
}

export interface Trigger {
  mode: string;
  days: number;
  status: "off" | "armed" | "paused" | "triggered" | string;
  lastCheckIn: string;
  nextCheckAt: string;
  pausedUntil: string;
  triggeredAt: string;
  stage: number;
}

export interface TriggerEvent {
  id: string;
  createdAt: string;
  kind: string;
  stage: number;
  detail: string;
}

export interface TriggerEventPage {
  items: TriggerEvent[];
  nextCursor: string | null;
  total: number;
}

export type NotificationStatus = "pending" | "sent" | "failed" | "blocked";

export interface NotificationItem {
  id: string;
  createdAt: string;
  triggerEventId: number;
  kind: string;
  recipient: string;
  recipientRole: string;
  subject: string;
  body: string;
  status: NotificationStatus;
  attempts: number;
  lastError: string;
  sentAt: string;
}

export interface NotificationPage {
  items: NotificationItem[];
  nextCursor: string | null;
  total: number;
}

export interface NotificationSendResult {
  configured: boolean;
  sent: number;
  failed: number;
  pending: number;
  errors: string[];
}

export type ConnectionKind = "llm" | "policy" | "smtp" | "imap" | "heartbeat" | "webhook" | "feishu" | "wecom" | "mcp";
export type ConnectionStatus = "unconfigured" | "ok" | "degraded" | "error" | "disabled";
export type ConnectionSource = "env" | "stored";

export interface ConnectionItem {
  id: string;
  kind: ConnectionKind;
  label: string;
  model?: string;
  enabled: boolean;
  lastCheckAt: string;
  lastStatus: ConnectionStatus;
  lastError: string;
  updatedAt: string;
  source: ConnectionSource;
}

export interface ConnectionPage {
  items: ConnectionItem[];
  total: number;
}

export interface ConnectionTestResult {
  ok: boolean;
  status: ConnectionStatus;
  latencyMs: number;
  message: string;
  connectionId?: string;
  checkedAt?: string;
  models?: string[];
}

export interface ConnectionUpsertInput {
  id?: string;
  kind: ConnectionKind;
  label?: string;
  endpoint: string;
  model?: string;
  token?: string;
  username?: string;
  from?: string;
  security?: "tls" | "starttls" | "none";
  enabled?: boolean;
}

export interface ConnectionDeleteResult {
  id: string;
  kind: string;
  label: string;
}

export interface Plan {
  holder: { name: string; email: string; updatedAt: string };
  heirs: Heir[];
  trigger: Trigger;
}

export type RunStatus = "queued" | "running" | "cancelling" | "waiting_approval" | "succeeded" | "failed" | "rejected" | "cancelled";

export interface AgentRun {
  id: string;
  status: RunStatus;
  title: string;
  steps: number;
  startedAt: string;
  durationMs: number;
  tokens: number;
}

export interface RunStep {
  tool: string;
  args: Record<string, unknown>;
  status: "queued" | "pending_approval" | "done" | "failed" | "rejected" | "cancelled";
  result?: unknown;
  error: string;
  at: string;
}

export interface RunDetail {
  id: string;
  status: RunStatus;
  task: string;
  steps: RunStep[];
  toolsUsed: string;
  rounds: number;
  startedAt: string;
  durationMs: number;
  finalText: string;
  tokens: number;
  tokensIn: number;
  tokensOut: number;
  costMicros: number;
  usagePriced: boolean;
  planId: string;
}

export interface RunPlanStep {
  tool: string;
  args: Record<string, unknown>;
}

export interface RunPlanUsage {
  tokensIn: number;
  tokensOut: number;
  costMicros: number;
  priced: boolean;
}

export interface RunPlan {
  planId: string;
  steps: RunPlanStep[];
  model: string;
  usage: RunPlanUsage;
}

export interface AgentRuns {
  items: AgentRun[];
}

export interface UsageTotals {
  plans: number;
  runs: number;
  tokensIn: number;
  tokensOut: number;
  tokens: number;
  costMicros: number;
  pricedPlans: number;
  unpricedPlans: number;
}

export interface UsageDay {
  day: string;
  plans: number;
  runs: number;
  tokensIn: number;
  tokensOut: number;
  tokens: number;
  costMicros: number;
  unpricedPlans: number;
}

export interface UsageModel {
  model: string;
  plans: number;
  tokensIn: number;
  tokensOut: number;
  tokens: number;
  costMicros: number;
  unpricedPlans: number;
}

export interface UsageSummary {
  since: string;
  days: number;
  totals: UsageTotals;
  byDay: UsageDay[];
  byModel: UsageModel[];
}

export type ProvenanceStatus = "unverified" | "source_cited" | "verified" | "disputed";

export interface PolicyProvenance {
  status: ProvenanceStatus;
  sourceUrl: string;
  verifiedAt: string;
  note: string;
}

export interface Policy {
  id: string;
  name: string;
  nameEn: string;
  category: string;
  subtype: string;
  hasProperty: boolean;
  hasPersonality: boolean;
  inheritable: boolean;
  requiredDocuments: string;
  processDescription: string;
  estimatedDifficulty: string;
  officialPolicyUrl: string;
  estimatedTimeDays: string;
  notes: string;
  dataSource: string;
  inheritanceFormUrl: string;
  monetizationPath: string;
  legalTemplateIds: string;
  riskWarnings: string;
  tags: string;
  provenance: PolicyProvenance;
}

export interface PoliciesPage {
  items: Policy[];
  nextCursor: string | null;
  total: number;
  categories: string[];
}

export type PolicyCandidateStatus = "pending" | "conflict" | "approved" | "rejected";

export interface PolicyCandidateDiff {
  field: string;
  before: string;
  after: string;
}

export interface PolicyCandidate {
  id: string;
  platformId: string;
  name: string;
  fetchedAt: string;
  source: string;
  status: PolicyCandidateStatus;
  hash: string;
  changedFields: string[];
  diff: PolicyCandidateDiff[];
  reviewedAt: string;
  reviewedBy: string;
}

export interface PolicyCandidatePage {
  items: PolicyCandidate[];
  nextCursor: string | null;
  total: number;
  lastSyncAt: string;
  lastStatus: string;
}

export interface PolicySyncResult {
  configured: boolean;
  source: string;
  fetched: number;
  changed: number;
  queued: number;
  conflict: number;
  skipped: number;
  notModified: boolean;
  cursor: string;
  lastSyncAt: string;
  message: string;
}

export interface DeliverableExport {
  jobId: string;
  status: string;
  progress: number;
  fileName?: string;
  downloadUrl?: string;
  generatedAt?: string;
  hash?: string;
}

export interface JobDetail {
  jobId: string;
  kind: string;
  status: string;
  progress: number;
  payload: Record<string, unknown>;
  result: Record<string, unknown>;
  errorCode: string;
  createdAt: string;
  updatedAt: string;
  finishedAt: string;
}

export interface SecurityStatus {
  configured: boolean;
  locked: boolean;
  recoveryConfigured: boolean;
  keySource: "os" | "passphrase" | "unknown";
  lastBackupAt: string;
}

export interface SecuritySharesKit {
  threshold: number;
  total: number;
  fingerprint: string;
  createdAt: string;
  passphraseProtected: boolean;
  codes: string[];
  html: string;
}

export interface SecuritySharesCreateInput {
  threshold: number;
  total: number;
  passphrase?: string;
}

export interface SecuritySharesRecoverInput {
  codes: string[];
  passphrase?: string;
}

export interface AuditItem {
  id: string;
  at: string;
  kind: string;
  subject: string;
  outcome: string;
  hash: string;
  prevHash: string;
}

export interface AuditPage {
  items: AuditItem[];
  nextCursor: string | null;
  total: number;
}

export interface Approval {
  id: string;
  runId: string;
  tool: string;
  objectKey: string;
  diff: string;
  status: "pending" | "approved" | "rejected" | "expired";
  reason: string;
  createdAt: string;
  decidedAt: string;
  jobId?: string;
}

export interface ApprovalPage {
  items: Approval[];
  pending: number;
}

export interface LocalModelItem {
  id: string;
  name: string;
  params: string;
  context: number;
  sizeBytes: number;
  sha256: string;
  license: string;
  description: string;
  runtime: "llama.cpp" | "experimental" | string;
  fileName: string;
  downloadUrl: string;
  modelId: string;
  downloadedBytes: number;
  verified: boolean;
  status: "missing" | "partial" | "downloading" | "ready" | "failed";
  progress: number;
  error: string | null;
  active: boolean;
}

export interface LocalModelRuntime {
  running: boolean;
  id?: string;
  port?: number;
  baseUrl?: string;
}

export interface LocalModelsPayload {
  items: LocalModelItem[];
  root: string;
  active: { id: string; model: string; baseUrl: string; apiKey: string; path: string } | null;
  runtime: LocalModelRuntime;
}

export interface LocalModelModelDetail {
  id: string;
  parameterSize?: string;
  quantization?: string;
  family?: string;
  sizeBytes?: number;
}

export interface LocalModelService {
  id: string;
  name: string;
  port: number;
  baseUrl: string;
  models: string[];
  probe?: "ollama-tags" | "openai-models" | "health";
  status?: "ready" | "loading" | "auth_required";
  version?: string;
  modelDetails?: LocalModelModelDetail[];
}

export interface LocalModelDiscovery {
  services: LocalModelService[];
}

export type PlannerSource = "stored" | "env" | "local" | "none";

export interface BuiltinMcpEntry {
  id: string;
  name: string;
  source: "bundled" | "official" | "vendor";
  transport: "stdio" | "http";
  command: string;
  description: string;
  docsUrl: string;
}

export interface HarnessStatus {
  planner: {
    configured: boolean;
    source: PlannerSource;
    model: string;
    endpointHost: string;
    timeoutSecs: number;
  };
  runs: { total: number; running: number; waitingApproval: number; failed: number };
  approvals: { pending: number };
  usage: { tokensIn: number; tokensOut: number; costMicros: number; priced: boolean };
  tools: { total: number; mcp: number; write: number; draft: number };
  mcp: { servers: number; enabled: number };
  skills: { total: number; enabled: number; builtin: number };
  builtinMcp: BuiltinMcpEntry[];
}

export interface AgentSkill {
  id: string;
  name: string;
  description: string;
  instructions: string;
  enabled: boolean;
  builtin: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface AgentSkillPage {
  items: AgentSkill[];
  total: number;
}

export interface SkillUpsertInput {
  id?: string;
  name: string;
  description?: string;
  instructions: string;
  enabled?: boolean;
}

export interface SkillDeleteResult {
  id: string;
  name: string;
}

export interface Attachment {
  id: string;
  assetId: string;
  name: string;
  mime: string;
  size: number;
  sha256: string;
  createdAt: string;
}

export interface AttachmentPage {
  items: Attachment[];
  total: number;
}

export interface AttachmentContent extends Attachment {
  contentBase64: string;
}

export interface AttachmentDeleteResult {
  id: string;
  assetId: string;
  deleted: boolean;
}

export interface Checkpoint {
  id: string;
  label: string;
  createdAt: string;
  schemaVersion: number;
  size: number;
  auto: boolean;
}

export interface CheckpointPage {
  items: Checkpoint[];
  total: number;
  pendingRestore?: CheckpointRestore | null;
}

export interface CheckpointVerify {
  verified: boolean;
  id: string;
  schemaVersion: number;
  createdAt: string;
}

export interface CheckpointDrillResult {
  id: string;
  ok: boolean;
  integrity: string;
  schemaVersion: number;
  tables: number;
  auditValid: boolean;
  auditChecked: number;
  auditHead: string;
}

export type AuditAnchorStatus = "created" | "advanced" | "ok" | "rollback" | "reanchored" | "none";

export interface AuditVerifyResult {
  valid: boolean;
  chainValid: boolean;
  checked: number;
  brokenAt: string | null;
  headId: string;
  headHash: string;
  anchorStatus: AuditAnchorStatus;
  anchorId: string | null;
  anchorHash: string | null;
  anchorVerifiedAt: string | null;
  verifiedAt: string;
}

export interface CheckpointRestore {
  scheduled: boolean;
  restartRequired: boolean;
  checkpointId: string;
  label: string;
  createdAt: string;
  schemaVersion: number;
}

export interface CheckpointExport {
  fileName: string;
  manifest: Record<string, unknown>;
  databaseBase64: string;
  size: number;
  sha256: string;
}

export interface CheckupFinding {
  id: string;
  severity: "critical" | "warning" | "info";
  category: string;
  title: string;
  detail: string;
  suggestion: string;
  targetType: string;
  targetId: string;
  targetName: string;
  autoFixable: boolean;
  fixLabel: string;
  actionRoute: string;
}

export interface CheckupFixStep {
  findingId: string;
  label: string;
  tool: string;
  args: Record<string, unknown>;
}

export interface HandoffCheckup {
  score: number;
  grade: string;
  summary: string;
  checkedAt: string;
  assetsScanned: number;
  assetsReady: number;
  heirsTotal: number;
  heirsReady: number;
  criticalCount: number;
  warningCount: number;
  infoCount: number;
  findings: CheckupFinding[];
  fixSteps: CheckupFixStep[];
}

export interface DemoStatus {
  demoMode: boolean;
  hasData: boolean;
  seededAt: string;
  triggered: boolean;
  familyPath: string;
  holderName: string;
  sampleAssets: number;
  sampleHeirs: number;
  releasedAt: string;
}

export interface DemoTriggerResult {
  triggered: boolean;
  releasedAt: string;
  familyPath: string;
  notifications: number;
  events: number;
}

export type ReleaseState = "idle" | "awaiting" | "cooldown" | "released" | "declined";

export interface ReleaseVerifier {
  id: string;
  name: string;
  relation: string;
  email: string;
  phone: string;
  verifyPath: string;
  verifyUrl: string;
  confirmedAt: string;
  declinedAt: string;
}

export interface ReleaseView {
  enabled: boolean;
  quorum: number;
  coolingHours: number;
  state: ReleaseState | string;
  awaitingAt: string;
  readyAt: string;
  releaseAt: string;
  releasedAt: string;
  updatedAt: string;
  triggerStage: number;
  released: boolean;
  confirmedCount: number;
  declinedCount: number;
  verifierCount: number;
  verifiers: ReleaseVerifier[];
  publicBaseUrl: string;
}

export interface ReleaseVerifierInput {
  id?: string;
  name: string;
  relation?: string;
  email?: string;
  phone?: string;
}

export interface ReleaseConfigureInput {
  enabled: boolean;
  quorum: number;
  coolingHours: number;
  verifiers: ReleaseVerifierInput[];
}

export type ClaimTaskStatus = "todo" | "preparing" | "in_progress" | "done" | "blocked";

export interface ClaimPack {
  hasPolicy: boolean;
  policyName: string;
  policyNameEn: string;
  policyStatus: string;
  policySourceUrl: string;
  policyProvenanceNote: string;
  requiredDocuments: string[];
  processSteps: string[];
  estimatedTime: string;
  difficulty: string;
  riskWarnings: string;
  notes: string;
  inheritanceFormUrl: string;
}

export interface ClaimTask {
  assetId: string;
  assetName: string;
  kind: string;
  platform: string;
  estimatedValue: string;
  beneficiary: string;
  beneficiaryContact: string;
  credentialLocation: string;
  assetNote: string;
  status: ClaimTaskStatus;
  assignee: string;
  note: string;
  updatedAt: string;
  updatedBy: string;
  pack: ClaimPack;
}

export interface ClaimActivity {
  at: string;
  by: string;
  assetId: string;
  assetName: string;
  status: string;
  note: string;
}

export interface ClaimCaseView {
  status: string;
  released: boolean;
  releaseState: string;
  total: number;
  done: number;
  counts: { todo: number; preparing: number; inProgress: number; done: number; blocked: number };
  updatedAt: string;
  tasks: ClaimTask[];
  activity: ClaimActivity[];
}

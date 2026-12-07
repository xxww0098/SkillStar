export type McpTransport = "stdio" | "http" | "sse";
export type ConflictStrategy = "rename" | "replace" | "keep";

export interface McpServerRecord {
  name: string;
  transport: McpTransport;
  command: string;
  args: string[];
  env: Record<string, string>;
  url: string;
  headers: Record<string, string>;
  paused: boolean;
  /** Reach agents through SkillStar's loopback MCP router instead of writing the
   * real endpoint: the agent config names `http://127.0.0.1:<port>/mcp/<agent>`
   * and the secrets stay in SkillStar. SSE servers always stay direct. */
  route: boolean;
  agents: string[];
  disabledTools: string[];
  startupTimeoutSec?: number;
  marketId?: string;
  updatedAt?: string;
}

export interface McpAgentTarget {
  id: string;
  name: string;
  installed: boolean;
  sharedHere: boolean;
  configPath: string;
  format: string;
  noRemote: boolean;
  noSse: boolean;
  supportsToolsOff: boolean;
  supportsStartupTimeout: boolean;
  notes?: string;
}

export interface FoundServer {
  agentId: string;
  agentName: string;
  configPath: string;
  format: string;
  server: McpServerRecord;
}

export interface SyncWarning {
  agentId: string;
  path: string;
  code: string;
  message: string;
}

export interface LibrarySnapshot {
  servers: McpServerRecord[];
  agents: McpAgentTarget[];
  found: FoundServer[];
  warnings: SyncWarning[];
}

export interface LibraryDelta {
  servers: McpServerRecord[];
  warnings: SyncWarning[];
}

export interface DiscoveredTool {
  name: string;
  description: string;
}

export interface CheckResult {
  ok: boolean;
  serverName: string;
  serverVersion: string;
  tools: DiscoveredTool[];
  error?: string;
  durationMs: number;
}

export interface ProjectSnippet {
  agentId: string;
  agentName: string;
  relPath: string;
  format: string;
  content: string;
}

export interface StoreInputSpec {
  key: string;
  whereField: string;
  label: string;
  description: string;
  placeholder: string;
  secret: boolean;
  required: boolean;
  format: string;
}

export interface StoreItem {
  id: string;
  name: string;
  title: string;
  description: string;
  publisher: string;
  icon: string;
  homepage: string;
  transport: McpTransport;
  runs: string;
  signIn: boolean;
  featured: boolean;
  matchByAddr: boolean;
  source: string;
  stars?: number;
  have?: string;
  inputs: StoreInputSpec[];
  template: McpServerRecord;
}

export interface StoreSearchResponse {
  items: StoreItem[];
  onlineUsed: boolean;
  onlineError?: string;
}

export interface StoreInstallRequest {
  item: StoreItem;
  name?: string;
  values: Record<string, string>;
  agents: string[];
}

export interface ParsedPasteResult {
  servers: McpServerRecord[];
  detectedKind: string;
}

export interface BackupEntry {
  id: string;
  fileName: string;
  targetPath?: string;
  createdAt: string;
  sizeBytes: number;
  existed: boolean;
}

export interface BackupRestoreResult {
  id: string;
  targetPath: string;
  removedNewFile: boolean;
  restoredBytes: number;
}

// --- MCP router & call activity (ss-mcp-hub `router` / `calls`) ---------------

/** Router preference plus whether a router answers on its port right now. */
export interface McpRouterStatus {
  enabled: boolean;
  port: number;
  /** A router answers `/healthz` on `port` (it may be off, or the port may belong to something else). */
  running: boolean;
  /** `http://127.0.0.1:<port>` — the base an agent's entries name. */
  url: string;
}

/** What saving the router preference leaves behind; `warning` is a failed agent re-sync. */
export interface McpRouterConfigResult {
  status: McpRouterStatus;
  warning?: string;
}

/** Activity windows the router log aggregates, shortest first. */
export type McpPeriod = "24h" | "7d" | "30d";

/** One failed call: when, who made it, how long it took. */
export interface McpCallPoint {
  atMs: number;
  agent: string;
  durationMs: number;
}

export interface McpToolActivity {
  name: string;
  calls: number;
  failed: number;
  p50Ms: number;
  p95Ms: number;
  /** Most recent call in the window, 0 when it had none. */
  lastMs: number;
  /** Message of the latest failure, absent while the tool has none. */
  lastError?: string;
  lastErrorMs: number;
}

export interface McpServerActivity {
  name: string;
  calls: number;
  failed: number;
  p50Ms: number;
  p95Ms: number;
  lastMs: number;
  series: number[];
  failedSeries: number[];
  tools: McpToolActivity[];
}

export interface McpAgentActivity {
  agent: string;
  calls: number;
  failed: number;
}

/** One tool's failures sharing one message. */
export interface McpFailure {
  server: string;
  tool: string;
  error: string;
  count: number;
  lastMs: number;
  /** The group's most recent failures, newest first. */
  calls: McpCallPoint[];
}

/** The call activity of one period: totals, per-bucket series and breakdowns. */
export interface McpActivity {
  period: string;
  /** `hour` or `day`. */
  bucket: string;
  startsMs: number[];
  untilMs: number;
  calls: number;
  failed: number;
  p50Ms: number;
  p95Ms: number;
  prevCalls: number;
  prevFailed: number;
  series: number[];
  failedSeries: number[];
  servers: McpServerActivity[];
  agents: McpAgentActivity[];
  failures: McpFailure[];
}

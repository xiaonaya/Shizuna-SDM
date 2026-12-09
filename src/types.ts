export type TaskStatus =
  | "queued"
  | "probing"
  | "downloading"
  | "paused"
  | "merging"
  | "verifying"
  | "completed"
  | "failed"
  | "cancelled";

export interface SourceView {
  url: string;
  host: string;
  primary: boolean;
  healthy: boolean;
  bytesFetched: number;
}

export interface SegmentView {
  index: number;
  start: number;
  end: number;
  received: number;
  totalReceived: number;
  active: boolean;
}

export interface TaskSnapshot {
  id: string;
  url: string;
  filename: string;
  savePath: string;
  domain: string;
  contentType: string | null;
  totalBytes: number | null;
  receivedBytes: number;
  speedBps: number;
  peakSpeedBps: number;
  avgSpeedBps: number;
  etaSecs: number | null;
  threads: number;
  activeWorkers: number;
  parts: number;
  status: TaskStatus;
  supportsRange: boolean | null;
  error: string | null;
  sha256: string | null;
  sha256Skipped: boolean;
  segments: SegmentView[];
  sources: SourceView[];
  createdAtMs: number;
  completedAtMs: number | null;
}

export interface ProbeResult {
  finalUrl: string;
  filename: string;
  totalBytes: number | null;
  supportsRange: boolean;
  contentType: string | null;
  recommendedThreads: number;
  warning: string | null;
}

export interface Tick {
  aggregateSpeedBps: number;
  peakSpeedBps: number;
  avgSpeedBps: number;
  active: number;
  queued: number;
  receivedToday: number;
}

export interface Notice {
  level: "info" | "warning" | "error";
  message: string;
  taskId?: string;
}

export interface BridgeInfo {
  port: number;
  running: boolean;
  secretMasked: string;
  secretSet: boolean;
}

export interface SettingsView {
  defaultThreads: number;
  maxConcurrent: number;
  globalLimitBps: number;
  defaultDir: string;
  autostart: boolean;
  closeToTray: boolean;
  notifyNative: boolean;
  ambientGlow: boolean;
  progressWindow: boolean;
  windowsOnTop: boolean;
  radiusSoft: boolean;
  updateChannel: "stable" | "preview";
  lastSeenVersion: string;
  clipboardWatch: boolean;
  clipboardRequireExt: boolean;
  clipboardExtensions: string[];
  autoCategorize: boolean;
  speedSchedule: SpeedSchedule;
  soundEnabled: boolean;
  soundComplete: boolean;
  soundError: boolean;
  soundVolume: number;
  theme: string;
  mirrorStrict: boolean;
  bridgePort: number;
  bridgePortActual: number;
  bridgeRunning: boolean;
  bridgeSecretMasked: string;
  bridgeSecretSet: boolean;
  hashAfterComplete: boolean;
  hashSizeLimit: number;
  autostartPromptDismissed: boolean;
}

export interface AboutInfo {
  version: string;
  author: string;
  license: string;
  aiCredit: string;
  notice: string;
}


export interface SpeedWindow {
  id: string;
  days: number[];
  start: string;
  end: string;
  limitBps: number;
}

export interface SpeedSchedule {
  enabled: boolean;
  fallbackLimitBps: number;
  windows: SpeedWindow[];
}

export interface CategoryRule {
  id: string;
  name: string;
  extensions: string[];
  target: string;
  color: string;
  priority: number;
  enabled: boolean;
  builtin: boolean;
}

export interface CategoryStore {
  schemaVersion: number;
  rules: CategoryRule[];
}

export interface CategoryPreview {
  name: string;
  color: string;
  target: string;
}

export interface RecoveryInfo {
  count: number;
  ids: string[];
}

export interface ErrorInfo {
  taskId: string | null;
  code: string;
  message: string;
  detail: string | null;
  httpStatus: number | null;
  retryable: boolean;
  actions: string[];
  icon: string;
}

export interface ClipboardCandidate {
  url: string;
  host: string;
  filename: string | null;
}

export type FileKind = "image" | "pdf" | "text" | "document" | "audio" | "video" | "other";

export interface Palette {
  r: number;
  g: number;
  b: number;
  brightness: number;
  saturation: number;
  greenRatio: number;
  blueRatio: number;
}

export interface Gps {
  lat: number;
  lon: number;
}

export interface Metadata {
  title?: string | null;
  artist?: string | null;
  album?: string | null;
  year?: number | null;
  genre?: string | null;
  track?: number | null;
  durationSecs?: number | null;
  bitrateKbps?: number | null;
  width?: number | null;
  height?: number | null;
  takenAt?: string | null;
  camera?: string | null;
  gps?: Gps | null;
  pageCount?: number | null;
  wordCount?: number | null;
  excerpt?: string | null;
  mime?: string | null;
  palette?: Palette | null;
}

export interface Analysis {
  title: string;
  stem: string;
  category: string;
  description: string;
  confidence: number;
  tags: string[];
  engine: string;
  model: string;
  needsReview: boolean;
  warning?: string | null;
  cached: boolean;
}

export interface FileItem {
  id: string;
  path: string;
  relPath: string;
  name: string;
  ext: string;
  kind: FileKind;
  size: number;
  modifiedMs: number;
  metadata: Metadata;
  analysis?: Analysis | null;
  signature: string;
}

export type ProviderKind = "heuristic" | "ollama" | "llamacpp" | "mistral" | "openai" | "gemini";
export type NamingStyle = "snake" | "kebab" | "title" | "lower";

export interface ProviderSettings {
  kind: ProviderKind;
  baseUrl: string;
  model: string;
  apiKey: string;
  vision: boolean;
  concurrency: number;
  timeoutSecs: number;
  temperature: number;
}

export interface NamingSettings {
  style: NamingStyle;
  organize: boolean;
  includeYear: boolean;
  audioTemplate: string;
  customCategories: string[];
}

export interface PrivacySettings {
  offlineOnly: boolean;
}

export interface Settings {
  provider: ProviderSettings;
  naming: NamingSettings;
  privacy: PrivacySettings;
  recentFolders: string[];
}

export interface ScanResult {
  root: string;
  items: FileItem[];
  skipped: number;
  truncated: boolean;
  elapsedMs: number;
}

export interface ProgressEvent {
  jobId: string;
  id: string;
  state: "analyzing" | "ready" | "error" | "cancelled" | "done";
  analysis?: Analysis | null;
  error?: string | null;
  done: number;
  total: number;
}

export interface AnalysisDone {
  jobId: string;
  total: number;
  done: number;
  cancelled: boolean;
  failures: number;
  error?: string | null;
  provider: string;
}

export interface ApplyItem {
  id: string;
  stem: string;
  category: string;
}

export interface MovedFile {
  id: string;
  from: string;
  to: string;
  relTo: string;
  category: string;
}

export interface FailedFile {
  id: string;
  name: string;
  error: string;
}

export interface ApplyReport {
  batchId?: string | null;
  moved: MovedFile[];
  skipped: number;
  failed: FailedFile[];
  elapsedMs: number;
}

export interface UndoReport {
  batchId?: string | null;
  restored: MovedFile[];
  failed: FailedFile[];
  skipped: number;
}

export interface ModelInfo {
  id: string;
  label: string;
  vision?: boolean | null;
}

export interface ProviderStatus {
  ok: boolean;
  message: string;
  models: ModelInfo[];
  latencyMs: number;
}

export interface CategoryCount {
  category: string;
  count: number;
}

export interface MemoryExample {
  kind: FileKind;
  originalName: string;
  finalStem: string;
  category: string;
  acceptedAt: string;
}

export interface MemoryStats {
  decisions: number;
  batches: number;
  undoable: number;
  cachedAnalyses: number;
  topCategories: CategoryCount[];
  recent: MemoryExample[];
}

export interface AppInfo {
  version: string;
  platform: string;
  dataDir: string;
  configPath: string;
  providerLabel: string;
  ffprobe: boolean;
}

export interface StemUpdate {
  id: string;
  stem: string;
}

export type RowState = "idle" | "analyzing" | "ready" | "error" | "moved";

export interface Row {
  file: FileItem;
  stem: string;
  category: string;
  selected: boolean;
  skipped: boolean;
  state: RowState;
  error?: string | null;
  thumb?: string | null;
  thumbTried: boolean;
  touchedStem: boolean;
  touchedCategory: boolean;
}

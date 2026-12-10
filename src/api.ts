import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type {
  AnalysisDone,
  AppInfo,
  ApplyItem,
  ApplyReport,
  FileItem,
  MemoryStats,
  ModelInfo,
  ProgressEvent,
  ProviderSettings,
  ProviderStatus,
  ScanResult,
  Settings,
  StemUpdate,
  UndoReport,
} from "./types";

export const api = {
  scanFolder: (path: string, recursive = true) =>
    invoke<ScanResult>("scan_folder", { path, recursive }),

  getStartupFolder: () => invoke<string | null>("get_startup_folder"),

  getSettings: () => invoke<Settings>("get_settings"),

  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),

  analyzeFiles: (ids: string[]) => invoke<string>("analyze_files", { ids }),

  cancelAnalysis: (jobId: string) => invoke<boolean>("cancel_analysis", { jobId }),

  applyChanges: (items: ApplyItem[]) => invoke<ApplyReport>("apply_changes", { items }),

  undoLast: () => invoke<UndoReport>("undo_last"),

  restyleItems: () => invoke<StemUpdate[]>("restyle_items"),

  testProvider: (provider: ProviderSettings) =>
    invoke<ProviderStatus>("test_provider", { provider }),

  listModels: (provider: ProviderSettings) =>
    invoke<ModelInfo[]>("list_models", { provider }),

  getThumbnail: (id: string) => invoke<string | null>("get_thumbnail", { id }),

  getMemory: () => invoke<MemoryStats>("get_memory"),

  clearMemory: () => invoke<MemoryStats>("clear_memory"),

  getAppInfo: () => invoke<AppInfo>("get_app_info"),

  onProgress: (handler: (event: ProgressEvent) => void): Promise<UnlistenFn> =>
    listen<ProgressEvent>("analysis-progress", (event) => handler(event.payload)),

  onAnalysisDone: (handler: (event: AnalysisDone) => void): Promise<UnlistenFn> =>
    listen<AnalysisDone>("analysis-done", (event) => handler(event.payload)),
};

export async function pickFolder(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Choose a folder to sift",
  });
  if (typeof selected === "string") return selected;
  return null;
}

export async function revealPath(path: string): Promise<void> {
  try {
    await revealItemInDir(path);
  } catch {
    // Some Linux file managers are not supported; failing quietly is fine.
  }
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export type { FileItem };

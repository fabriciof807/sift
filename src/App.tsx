import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { api, isTauri, pickFolder, revealPath } from "./api";
import type {
  AnalysisDone,
  AppInfo,
  FileItem,
  MemoryStats,
  Row,
  Settings,
} from "./types";
import { Header } from "./components/Header";
import { Welcome } from "./components/Welcome";
import { Sidebar } from "./components/Sidebar";
import { Toolbar, type KindFilter, type StatusFilter } from "./components/Toolbar";
import { FileTable } from "./components/FileTable";
import { DetailsDrawer } from "./components/DetailsDrawer";
import { SettingsModal, type SettingsTab } from "./components/SettingsModal";
import { ApplyModal } from "./components/ApplyModal";
import { Toasts, type ToastItem, type ToastTone } from "./components/Toasts";
import { DoneScreen } from "./components/DoneScreen";
import {
  ArrowRightIcon,
  CheckIcon,
  FolderOpenIcon,
  SparklesIcon,
  UndoIcon,
} from "./components/Icons";
import {
  BASE_CATEGORIES,
  folderName,
  isLocalProvider,
  plural,
  providerLabel,
} from "./lib/format";

const FALLBACK_SETTINGS: Settings = {
  provider: {
    kind: "heuristic",
    baseUrl: "",
    model: "",
    apiKey: "",
    vision: true,
    concurrency: 3,
    timeoutSecs: 120,
    temperature: 0.2,
  },
  naming: {
    style: "snake",
    organize: true,
    includeYear: false,
    audioTemplate: "{year}_{artist}_{album}_{title}",
    customCategories: [],
  },
  privacy: { offlineOnly: true },
  recentFolders: [],
};

type View = "welcome" | "review" | "done";

function makeRow(file: FileItem): Row {
  return {
    file,
    stem: file.analysis?.stem ?? "",
    category: file.analysis?.category ?? "",
    selected: true,
    skipped: false,
    state: file.analysis ? "ready" : "idle",
    error: null,
    thumbTried: false,
    touchedStem: false,
    touchedCategory: false,
  };
}

function needsReview(row: Row): boolean {
  if (row.state === "error") return true;
  const analysis = row.file.analysis;
  if (!analysis) return false;
  return analysis.needsReview || analysis.confidence < 0.55;
}

function cleanError(error: unknown): string {
  const text = typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
  return text.replace(/^Error:\s*/i, "");
}

function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

function relativeTo(root: string, path: string): string {
  const cleanRoot = root.replace(/\\/g, "/").replace(/\/+$/, "");
  const cleanPath = path.replace(/\\/g, "/");
  if (cleanPath.startsWith(`${cleanRoot}/`)) return cleanPath.slice(cleanRoot.length + 1);
  return baseName(path);
}

function initialTheme(): "light" | "dark" {
  const saved = typeof localStorage !== "undefined" ? localStorage.getItem("sift-theme") : null;
  if (saved === "light" || saved === "dark") return saved;
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export default function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [memory, setMemory] = useState<MemoryStats | null>(null);
  const [view, setView] = useState<View>("welcome");
  const [rows, setRows] = useState<Row[]>([]);
  const [root, setRoot] = useState("");
  const [scanMeta, setScanMeta] = useState<{ elapsedMs: number; skipped: number; truncated: boolean } | null>(
    null,
  );
  const [scanning, setScanning] = useState(false);
  const [analyzing, setAnalyzing] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [query, setQuery] = useState("");
  const [kindFilter, setKindFilter] = useState<KindFilter>("all");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [activeCategory, setActiveCategory] = useState<string | null>(null);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [detailsId, setDetailsId] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("model");
  const [applyOpen, setApplyOpen] = useState(false);
  const [applying, setApplying] = useState(false);
  const [undoing, setUndoing] = useState(false);
  const [report, setReport] = useState<import("./types").ApplyReport | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [dragging, setDragging] = useState(false);
  const [theme, setTheme] = useState<"light" | "dark">(initialTheme);
  const [pendingStartup, setPendingStartup] = useState<string | null>(null);

  const settingsRef = useRef<Settings | null>(null);
  const rowsRef = useRef<Row[]>([]);
  const analyzingRef = useRef(false);
  const scanningRef = useRef(false);
  const jobIdRef = useRef<string | null>(null);
  const scanSeq = useRef(0);
  const toastSeq = useRef(0);

  const pushToast = useCallback((tone: ToastTone, title: string, message?: string) => {
    const id = (toastSeq.current += 1);
    setToasts((current) => [...current, { id, tone, title, message }]);
    window.setTimeout(
      () => setToasts((current) => current.filter((toast) => toast.id !== id)),
      tone === "error" ? 9000 : 5200,
    );
  }, []);

  useEffect(() => {
    rowsRef.current = rows;
  }, [rows]);

  useEffect(() => {
    settingsRef.current = settings;
  }, [settings]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem("sift-theme", theme);
  }, [theme]);

  // Boot: settings, app info, memory, and an optional folder from the CLI.
  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const [loadedSettings, info, mem, startup] = await Promise.all([
          api.getSettings(),
          api.getAppInfo(),
          api.getMemory(),
          api.getStartupFolder(),
        ]);
        if (!alive) return;
        settingsRef.current = loadedSettings;
        setSettings(loadedSettings);
        setAppInfo(info);
        setMemory(mem);
        if (startup) setPendingStartup(startup);
      } catch (error) {
        if (!alive) return;
        settingsRef.current = FALLBACK_SETTINGS;
        setSettings(FALLBACK_SETTINGS);
        pushToast(
          "error",
          "Sift could not reach its desktop backend",
          cleanError(error),
        );
      }
    })();
    return () => {
      alive = false;
    };
  }, [pushToast]);

  const runAnalysis = useCallback(
    async (ids: string[]) => {
      if (ids.length === 0 || analyzingRef.current) return;
      analyzingRef.current = true;
      setAnalyzing(true);
      setProgress({ done: 0, total: ids.length });
      setRows((current) =>
        current.map((row) =>
          ids.includes(row.file.id) ? { ...row, state: "analyzing", error: null } : row,
        ),
      );
      try {
        const job = await api.analyzeFiles(ids);
        jobIdRef.current = job;
      } catch (error) {
        analyzingRef.current = false;
        setAnalyzing(false);
        setProgress(null);
        jobIdRef.current = null;
        setRows((current) =>
          current.map((row) =>
            ids.includes(row.file.id)
              ? { ...row, state: row.file.analysis ? "ready" : "idle" }
              : row,
          ),
        );
        pushToast("error", "Analysis could not start", cleanError(error));
      }
    },
    [pushToast],
  );

  const scanPath = useCallback(
    async (path: string) => {
      if (scanningRef.current) return;
      scanningRef.current = true;
      setScanning(true);
      setDetailsId(null);
      setActiveId(null);
      setApplyOpen(false);
      setReport(null);
      scanSeq.current += 1;
      const seq = scanSeq.current;

      if (analyzingRef.current) {
        if (jobIdRef.current) void api.cancelAnalysis(jobIdRef.current).catch(() => undefined);
        analyzingRef.current = false;
        setAnalyzing(false);
        setProgress(null);
        jobIdRef.current = null;
      }

      try {
        const result = await api.scanFolder(path, true);
        if (seq !== scanSeq.current) return;
        const nextRows = result.items.map(makeRow);
        setRows(nextRows);
        setRoot(result.root);
        setScanMeta({
          elapsedMs: result.elapsedMs,
          skipped: result.skipped,
          truncated: result.truncated,
        });
        setQuery("");
        setKindFilter("all");
        setStatusFilter("all");
        setActiveCategory(null);
        setView("review");
        setSettings((current) => {
          if (!current) return current;
          const next = {
            ...current,
            recentFolders: [
              result.root,
              ...current.recentFolders.filter((existing) => existing !== result.root),
            ].slice(0, 8),
          };
          settingsRef.current = next;
          return next;
        });

        if (result.items.length === 0) {
          pushToast("info", "Nothing to sort here", "That folder has no readable files.");
        }
        if (result.truncated) {
          pushToast(
            "info",
            "Showing the first 4,000 files",
            "Split very large folders into smaller batches.",
          );
        }

        const currentSettings = settingsRef.current;
        if (currentSettings && result.items.length > 0) {
          const local = isLocalProvider(
            currentSettings.provider.kind,
            currentSettings.provider.baseUrl,
          );
          if (local) {
            const ids = result.items.map((item) => item.id);
            window.setTimeout(() => {
              if (seq === scanSeq.current) void runAnalysis(ids);
            }, 220);
          } else {
            pushToast(
              "info",
              "Ready when you are",
              `Review the files, then click Analyze to send excerpts to ${providerLabel(
                currentSettings.provider.kind,
              )}.`,
            );
          }
        }
      } catch (error) {
        if (seq !== scanSeq.current) return;
        pushToast("error", "Could not read that folder", cleanError(error));
        if (rowsRef.current.length === 0) setView("welcome");
      } finally {
        scanningRef.current = false;
        setScanning(false);
      }
    },
    [pushToast, runAnalysis],
  );

  useEffect(() => {
    if (settings && pendingStartup) {
      const path = pendingStartup;
      setPendingStartup(null);
      void scanPath(path);
    }
  }, [settings, pendingStartup, scanPath]);

  const handleDone = useCallback(
    (done: AnalysisDone) => {
      if (jobIdRef.current && done.jobId !== jobIdRef.current) return;
      analyzingRef.current = false;
      setAnalyzing(false);
      setProgress(null);
      jobIdRef.current = null;
      setRows((current) =>
        current.map((row) =>
          row.state === "analyzing"
            ? { ...row, state: row.file.analysis ? "ready" : "idle" }
            : row,
        ),
      );
      if (done.cancelled) {
        pushToast("info", "Analysis stopped", "Your reviewed names are still here.");
      } else if (done.failures > 0) {
        pushToast(
          "error",
          `Model fallback on ${plural(done.failures, "file")}`,
          done.error ?? "Sift used its offline heuristic for those files.",
        );
      }
      api.getMemory().then(setMemory).catch(() => undefined);
    },
    [pushToast],
  );

  useEffect(() => {
    let mounted = true;
    const listeners: (() => void)[] = [];
    api
      .onProgress((event) => {
        if (!mounted) return;
        if (event.total > 0) setProgress({ done: event.done, total: event.total });
        if (!event.id) return;
        setRows((current) =>
          current.map((row) => {
            if (row.file.id !== event.id) return row;
            if (event.state === "analyzing") {
              return { ...row, state: "analyzing", error: null };
            }
            if (event.state === "ready" && event.analysis) {
              const analysis = event.analysis;
              return {
                ...row,
                state: "ready",
                error: null,
                stem: row.touchedStem ? row.stem : analysis.stem,
                category: row.touchedCategory ? row.category : analysis.category,
                file: { ...row.file, analysis },
              };
            }
            if (event.state === "cancelled") {
              return { ...row, state: row.file.analysis ? "ready" : "idle" };
            }
            if (event.state === "error") {
              return { ...row, state: "error", error: event.error ?? "Analysis failed" };
            }
            return row;
          }),
        );
      })
      .then((unlisten) => {
        if (mounted) listeners.push(unlisten);
        else unlisten();
      })
      .catch(() => undefined);

    api
      .onAnalysisDone((event) => {
        if (mounted) handleDone(event);
      })
      .then((unlisten) => {
        if (mounted) listeners.push(unlisten);
        else unlisten();
      })
      .catch(() => undefined);

    return () => {
      mounted = false;
      listeners.forEach((unlisten) => unlisten());
    };
  }, [handleDone]);

  useEffect(() => {
    if (!isTauri()) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter") {
          setDragging(true);
        } else if (payload.type === "leave") {
          setDragging(false);
        } else if (payload.type === "drop") {
          setDragging(false);
          const path = payload.paths[0];
          if (!path) return;
          if (payload.paths.length > 1) {
            pushToast("info", "One folder at a time", "Using the first dropped folder.");
          }
          void scanPath(path);
        }
      })
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [scanPath, pushToast]);

  useEffect(() => {
    const prevent = (event: DragEvent) => event.preventDefault();
    window.addEventListener("dragover", prevent);
    window.addEventListener("drop", prevent);
    return () => {
      window.removeEventListener("dragover", prevent);
      window.removeEventListener("drop", prevent);
    };
  }, []);

  const chooseFolder = useCallback(async () => {
    try {
      const path = await pickFolder();
      if (path) await scanPath(path);
    } catch (error) {
      pushToast("error", "The folder picker failed", cleanError(error));
    }
  }, [scanPath, pushToast]);

  const openSettings = useCallback(
    (tab: SettingsTab = "model") => {
      setSettingsTab(tab);
      setSettingsOpen(true);
      api.getMemory().then(setMemory).catch(() => undefined);
    },
    [],
  );

  const cancelAnalysis = useCallback(() => {
    if (!jobIdRef.current) return;
    void api.cancelAnalysis(jobIdRef.current).catch(() => undefined);
    pushToast("info", "Stopping the model…", "Already finished files will be kept.");
  }, [pushToast]);

  const toggleRow = useCallback((id: string) => {
    setRows((current) =>
      current.map((row) => (row.file.id === id ? { ...row, selected: !row.selected } : row)),
    );
  }, []);

  const skipRow = useCallback((id: string) => {
    setRows((current) =>
      current.map((row) => (row.file.id === id ? { ...row, skipped: !row.skipped } : row)),
    );
  }, []);

  const changeStem = useCallback((id: string, stem: string) => {
    setRows((current) =>
      current.map((row) =>
        row.file.id === id ? { ...row, stem, touchedStem: true } : row,
      ),
    );
  }, []);

  const changeCategory = useCallback((id: string, category: string) => {
    setRows((current) =>
      current.map((row) =>
        row.file.id === id ? { ...row, category, touchedCategory: true } : row,
      ),
    );
  }, []);

  const setThumb = useCallback((id: string, thumb: string | null) => {
    setRows((current) =>
      current.map((row) =>
        row.file.id === id ? { ...row, thumb, thumbTried: true } : row,
      ),
    );
  }, []);

  const filteredRows = useMemo(() => {
    const term = query.trim().toLowerCase();
    return rows.filter((row) => {
      if (activeCategory && row.category !== activeCategory) return false;
      if (statusFilter === "review" && !needsReview(row)) return false;
      if (statusFilter === "skipped" && !row.skipped) return false;
      if (kindFilter === "image" && row.file.kind !== "image") return false;
      if (
        kindFilter === "docs" &&
        !["pdf", "text", "document"].includes(row.file.kind)
      ) {
        return false;
      }
      if (kindFilter === "audio" && row.file.kind !== "audio") return false;
      if (kindFilter === "video" && row.file.kind !== "video") return false;
      if (kindFilter === "other" && !["other"].includes(row.file.kind)) return false;
      if (term) {
        const haystack = [
          row.file.name,
          row.stem,
          row.category,
          row.file.analysis?.title,
          row.file.analysis?.description,
          ...(row.file.analysis?.tags ?? []),
          row.file.metadata.excerpt?.slice(0, 2_000),
        ]
          .filter(Boolean)
          .join(" ")
          .toLowerCase();
        if (!haystack.includes(term)) return false;
      }
      return true;
    });
  }, [rows, query, activeCategory, statusFilter, kindFilter]);

  const applyRows = useMemo(
    () =>
      rows.filter(
        (row) =>
          row.selected &&
          !row.skipped &&
          row.state === "ready" &&
          row.stem.trim().length > 0 &&
          row.category.trim().length > 0,
      ),
    [rows],
  );

  const readyCount = rows.filter((row) => row.state === "ready" || row.state === "moved").length;
  const skippedCount = rows.filter((row) => row.skipped).length;
  const reviewCount = rows.filter(needsReview).length;
  const errorCount = rows.filter((row) => row.state === "error").length;

  const allVisibleSelected =
    filteredRows.length > 0 && filteredRows.every((row) => row.selected);
  const someVisibleSelected = filteredRows.some((row) => row.selected);

  const toggleAllVisible = useCallback(() => {
    const visible = new Set(filteredRows.map((row) => row.file.id));
    const makeSelected = !filteredRows.every((row) => row.selected);
    setRows((current) =>
      current.map((row) =>
        visible.has(row.file.id) ? { ...row, selected: makeSelected } : row,
      ),
    );
  }, [filteredRows]);

  const handleAnalyze = useCallback(() => {
    const pending = rows.filter((row) => row.state !== "ready" && row.state !== "moved");
    const targets = pending.length > 0 ? pending : filteredRows.length > 0 ? filteredRows : rows;
    void runAnalysis(targets.map((row) => row.file.id));
  }, [rows, filteredRows, runAnalysis]);

  const confirmApply = useCallback(async () => {
    if (applyRows.length === 0) return;
    setApplying(true);
    try {
      const result = await api.applyChanges(
        applyRows.map((row) => ({
          id: row.file.id,
          stem: row.stem,
          category: row.category,
        })),
      );
      setReport(result);
      setApplyOpen(false);
      setDetailsId(null);
      setRows((current) =>
        current.map((row) => {
          const moved = result.moved.find((item) => item.id === row.file.id);
          if (moved) {
            return {
              ...row,
              state: "moved",
              file: {
                ...row.file,
                path: moved.to,
                relPath: moved.relTo,
                name: baseName(moved.to),
                analysis: row.file.analysis
                  ? { ...row.file.analysis, category: moved.category }
                  : row.file.analysis,
              },
            };
          }
          const failed = result.failed.find((item) => item.id === row.file.id);
          if (failed) return { ...row, state: "error", error: failed.error };
          return row;
        }),
      );
      const mem = await api.getMemory();
      setMemory(mem);
      if (result.moved.length > 0) {
        setView("done");
        pushToast(
          "success",
          `${plural(result.moved.length, "file")} moved`,
          "The whole batch can be undone.",
        );
      } else if (result.failed.length > 0) {
        pushToast("error", "Nothing moved", result.failed[0]?.error);
      } else {
        pushToast("info", "Nothing to move", "The selected files were already in place.");
      }
    } catch (error) {
      pushToast("error", "Could not apply the changes", cleanError(error));
    } finally {
      setApplying(false);
    }
  }, [applyRows, pushToast]);

  const undo = useCallback(async () => {
    if (undoing) return;
    setUndoing(true);
    try {
      const result = await api.undoLast();
      if (!result.batchId) {
        pushToast("info", "Nothing to undo", "No applied batch is waiting.");
        return;
      }
      setRows((current) =>
        current.map((row) => {
          const restored = result.restored.find((item) => item.id === row.file.id);
          if (!restored) return row;
          return {
            ...row,
            state: "ready",
            selected: true,
            skipped: false,
            error: null,
            file: {
              ...row.file,
              path: restored.to,
              name: baseName(restored.to),
              relPath: relativeTo(root, restored.to),
            },
          };
        }),
      );
      setReport(null);
      setView("review");
      const mem = await api.getMemory();
      setMemory(mem);
      if (result.failed.length > 0) {
        pushToast(
          "error",
          `${plural(result.failed.length, "file")} could not be restored`,
          result.failed[0]?.error,
        );
      } else {
        pushToast(
          "success",
          "Batch undone",
          `${plural(result.restored.length, "file")} back in the original folder.`,
        );
      }
    } catch (error) {
      pushToast("error", "Could not undo", cleanError(error));
    } finally {
      setUndoing(false);
    }
  }, [undoing, pushToast, root]);

  const saveSettings = useCallback(
    async (next: Settings) => {
      const previousStyle = settingsRef.current?.naming.style;
      const saved = await api.saveSettings(next);
      settingsRef.current = saved;
      setSettings(saved);
      if (previousStyle && saved.naming.style !== previousStyle) {
        try {
          const updates = await api.restyleItems();
          const byId = new Map(updates.map((update) => [update.id, update.stem]));
          setRows((current) =>
            current.map((row) =>
              row.touchedStem || !byId.has(row.file.id)
                ? row
                : { ...row, stem: byId.get(row.file.id)! },
            ),
          );
        } catch (error) {
          pushToast("info", "Style saved — names will update on the next analysis", cleanError(error));
        }
      }
      pushToast("success", "Preferences saved");
    },
    [pushToast],
  );

  const clearMemory = useCallback(async () => {
    const mem = await api.clearMemory();
    setMemory(mem);
    pushToast("success", "Memory cleared", "Your files were not touched.");
  }, [pushToast]);

  const startOver = useCallback(() => {
    setView("welcome");
    setRows([]);
    setRoot("");
    setReport(null);
    setScanMeta(null);
    setActiveId(null);
    setDetailsId(null);
    setQuery("");
    setActiveCategory(null);
    setStatusFilter("all");
    setKindFilter("all");
  }, []);

  const openRoot = useCallback(() => {
    if (root) void revealPath(root);
  }, [root]);

  const toggleTheme = useCallback(() => {
    setTheme((current) => (current === "dark" ? "light" : "dark"));
  }, []);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      const mod = event.metaKey || event.ctrlKey;
      if (mod && event.key.toLowerCase() === "o") {
        event.preventDefault();
        void chooseFolder();
      } else if (mod && event.key === ",") {
        event.preventDefault();
        openSettings("model");
      } else if (mod && event.key.toLowerCase() === "z") {
        const target = event.target as HTMLElement | null;
        const typing =
          target?.tagName === "INPUT" ||
          target?.tagName === "TEXTAREA" ||
          target?.isContentEditable;
        if (!typing && (memory?.undoable ?? 0) > 0 && !undoing) {
          event.preventDefault();
          void undo();
        }
      } else if (
        mod &&
        event.key === "Enter" &&
        view === "review" &&
        applyRows.length > 0 &&
        !analyzing &&
        !applyOpen
      ) {
        event.preventDefault();
        setApplyOpen(true);
      } else if (event.key === "Escape") {
        if (applyOpen) setApplyOpen(false);
        else if (detailsId) setDetailsId(null);
        else if (settingsOpen) setSettingsOpen(false);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [
    chooseFolder,
    openSettings,
    view,
    applyRows.length,
    analyzing,
    applyOpen,
    detailsId,
    settingsOpen,
    memory?.undoable,
    undoing,
    undo,
  ]);

  const detailsRow = detailsId ? rows.find((row) => row.file.id === detailsId) ?? null : null;
  const categoryOptions = useMemo(() => {
    const set = new Set<string>(BASE_CATEGORIES);
    for (const category of settings?.naming.customCategories ?? []) set.add(category);
    for (const row of rows) if (row.category) set.add(row.category);
    return [...set];
  }, [settings?.naming.customCategories, rows]);

  const resetKey = `${query}|${kindFilter}|${statusFilter}|${activeCategory ?? ""}`;

  if (!settings) {
    return (
      <div className="boot-screen">
        <span className="boot-logo">
          <SparklesIcon size={26} />
        </span>
        <strong>Opening Sift</strong>
        <span>Reading your local preferences…</span>
      </div>
    );
  }

  return (
    <div className="app">
      <Header
        view={view}
        folderName={root ? folderName(root) : undefined}
        provider={settings.provider}
        offlineOnly={settings.privacy.offlineOnly}
        memoryDecisions={memory?.decisions ?? 0}
        theme={theme}
        onHome={() => setView("welcome")}
        onSettings={() => openSettings("model")}
        onToggleTheme={toggleTheme}
      />

      {analyzing && progress && progress.total > 0 && (
        <div className="top-progress" aria-hidden="true">
          <span
            style={{
              width: `${Math.min(100, Math.round((progress.done / progress.total) * 100))}%`,
            }}
          />
        </div>
      )}

      {view === "welcome" && (
        <Welcome
          recentFolders={settings.recentFolders}
          provider={settings.provider}
          dragging={dragging}
          onChoose={chooseFolder}
          onRecent={(path) => void scanPath(path)}
          onSettings={() => openSettings("model")}
          resumeCount={rows.length}
          onResume={() => setView(report ? "done" : "review")}
        />
      )}

      {view === "review" && (
        <main className="review">
          <div className="review-head">
            <div className="folder-title">
              <button
                className="folder-back"
                onClick={() => setView("welcome")}
                title="Back to start"
                aria-label="Back to start"
              >
                <FolderOpenIcon size={19} />
              </button>
              <div>
                <div className="folder-name-row">
                  <h1>{folderName(root) || "This folder"}</h1>
                  <span className="folder-count">{rows.length} files</span>
                </div>
                <p className="folder-path" title={root}>
                  {root}
                  {scanMeta
                    ? ` · scanned in ${scanMeta.elapsedMs} ms${
                        scanMeta.skipped ? ` · ${scanMeta.skipped} skipped` : ""
                      }`
                    : ""}
                </p>
              </div>
            </div>
            <div className="review-stats">
              <span className="stat-badge ready">
                <CheckIcon size={13} />
                {readyCount} ready
              </span>
              <span className={`stat-badge review ${reviewCount > 0 ? "has-items" : ""}`}>
                {reviewCount} need review
              </span>
              {errorCount > 0 && <span className="stat-badge error">{errorCount} failed</span>}
              {skippedCount > 0 && <span className="stat-badge muted">{skippedCount} skipped</span>}
            </div>
          </div>

          <Toolbar
            query={query}
            onQuery={setQuery}
            kindFilter={kindFilter}
            onKind={setKindFilter}
            statusFilter={statusFilter}
            onStatus={setStatusFilter}
            rows={rows}
            analyzing={analyzing}
            progress={progress}
            onAnalyze={handleAnalyze}
            onCancel={cancelAnalysis}
          />

          <div className="review-body">
            <Sidebar
              rows={rows}
              activeCategory={activeCategory}
              reviewOnly={statusFilter === "review"}
              memoryDecisions={memory?.decisions ?? 0}
              onCategory={(category) => {
                setActiveCategory(category);
                setStatusFilter("all");
              }}
              onReviewOnly={(value) => setStatusFilter(value ? "review" : "all")}
              onOpenMemory={() => openSettings("memory")}
            />
            <FileTable
              rows={filteredRows}
              naming={settings.naming}
              activeId={activeId}
              allSelected={allVisibleSelected}
              someSelected={someVisibleSelected}
              resetKey={resetKey}
              categoryOptions={categoryOptions}
              onSelect={(id) => {
                setActiveId(id);
                setDetailsId(id);
              }}
              onToggle={toggleRow}
              onToggleAll={toggleAllVisible}
              onSkip={skipRow}
              onStem={changeStem}
              onCategory={changeCategory}
              onInfo={(id) => {
                setActiveId(id);
                setDetailsId(id);
              }}
              onThumb={setThumb}
              onClearFilters={() => {
                setQuery("");
                setKindFilter("all");
                setStatusFilter("all");
                setActiveCategory(null);
              }}
            />
          </div>

          <div className="action-bar">
            <div className="action-summary">
              <span className="action-strong">
                {plural(applyRows.length, "file")} ready to move
              </span>
              {skippedCount > 0 && <span className="action-muted">· {skippedCount} skipped</span>}
              {reviewCount > 0 && (
                <span className="action-muted">· {reviewCount} low confidence</span>
              )}
              {(memory?.undoable ?? 0) > 0 && (
                <button className="link-button compact" onClick={undo} disabled={undoing}>
                  <UndoIcon size={13} />
                  {undoing ? "Undoing…" : "Undo last batch"}
                </button>
              )}
            </div>
            <div className="action-buttons">
              <button
                className="button subtle"
                onClick={toggleAllVisible}
                disabled={filteredRows.length === 0}
              >
                {allVisibleSelected ? "Clear selection" : "Select all visible"}
              </button>
              <button
                className="button primary"
                onClick={() => setApplyOpen(true)}
                disabled={applyRows.length === 0 || analyzing || applying}
                title={
                  analyzing
                    ? "Wait for the current analysis to finish"
                    : "Preview and confirm the moves"
                }
              >
                <SparklesIcon size={15} />
                Move {plural(applyRows.length, "file")}
                <ArrowRightIcon size={14} />
              </button>
            </div>
          </div>
        </main>
      )}

      {view === "done" && report && (
        <DoneScreen
          report={report}
          root={root}
          memoryDecisions={memory?.decisions ?? 0}
          undoing={undoing}
          onAnother={startOver}
          onUndo={undo}
          onOpen={openRoot}
        />
      )}

      {scanning && (
        <div className="scan-overlay">
          <div className="scan-card">
            <span className="scan-folder">
              <FolderOpenIcon size={26} />
            </span>
            <strong>Reading your folder</strong>
            <span className="scan-note">Tags, text, dates and dimensions — all local.</span>
            <span className="scan-bar" />
          </div>
        </div>
      )}

      <DetailsDrawer
        row={detailsRow}
        naming={settings.naming}
        onClose={() => setDetailsId(null)}
        onSkip={skipRow}
      />

      <SettingsModal
        open={settingsOpen}
        settings={settings}
        appInfo={appInfo}
        memory={memory}
        initialTab={settingsTab}
        onClose={() => setSettingsOpen(false)}
        onSave={saveSettings}
        onClearMemory={clearMemory}
      />

      <ApplyModal
        open={applyOpen}
        rows={applyRows}
        root={root}
        naming={settings.naming}
        applying={applying}
        onCancel={() => setApplyOpen(false)}
        onConfirm={confirmApply}
      />

      <Toasts
        items={toasts}
        onDismiss={(id) =>
          setToasts((current) => current.filter((toast) => toast.id !== id))
        }
      />
    </div>
  );
}

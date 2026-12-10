import { useEffect, useMemo, useState } from "react";
import { api, revealPath } from "../api";
import type {
  AppInfo,
  MemoryStats,
  NamingStyle,
  ProviderKind,
  ProviderStatus,
  Settings,
} from "../types";
import {
  audioTemplatePreview,
  isLocalProvider,
  NAMING_STYLES,
  providerLabel,
  slugify,
} from "../lib/format";
import {
  AlertIcon,
  CheckIcon,
  CloseIcon,
  ExternalIcon,
  HardDriveIcon,
  LockIcon,
  RefreshIcon,
  ShieldIcon,
  SlidersIcon,
  SparklesIcon,
  TagIcon,
  TrashIcon,
} from "./Icons";

export type SettingsTab = "model" | "naming" | "privacy" | "memory";

interface Props {
  open: boolean;
  settings: Settings;
  appInfo: AppInfo | null;
  memory: MemoryStats | null;
  initialTab: SettingsTab;
  onClose: () => void;
  onSave: (settings: Settings) => Promise<void>;
  onClearMemory: () => Promise<void>;
}

interface Preset {
  kind: ProviderKind;
  label: string;
  detail: string;
  baseUrl: string;
  model: string;
  tag: string;
}

const PRESETS: Preset[] = [
  {
    kind: "heuristic",
    label: "Offline rules",
    detail: "No model, no setup. Reads metadata, text and tags instantly.",
    baseUrl: "",
    model: "",
    tag: "Built in",
  },
  {
    kind: "ollama",
    label: "Ollama",
    detail: "Local models, including vision models like llava or qwen2.5-vl.",
    baseUrl: "http://127.0.0.1:11434",
    model: "llava:7b",
    tag: "Local",
  },
  {
    kind: "llamacpp",
    label: "llama.cpp · LM Studio",
    detail: "Any OpenAI-compatible server running on this machine.",
    baseUrl: "http://127.0.0.1:8080/v1",
    model: "local-model",
    tag: "Local",
  },
  {
    kind: "mistral",
    label: "Mistral",
    detail: "Mistral's API with your own key. Pixtral models can see images.",
    baseUrl: "https://api.mistral.ai/v1",
    model: "mistral-small-latest",
    tag: "Cloud",
  },
  {
    kind: "openai",
    label: "OpenAI",
    detail: "GPT models with your own key and vision support.",
    baseUrl: "https://api.openai.com/v1",
    model: "gpt-4o-mini",
    tag: "Cloud",
  },
  {
    kind: "gemini",
    label: "Google Gemini",
    detail: "Gemini Flash with your own key. Strong on documents and images.",
    baseUrl: "https://generativelanguage.googleapis.com/v1beta",
    model: "gemini-2.5-flash",
    tag: "Cloud",
  },
];

const SAMPLE_META = {
  artist: "Neon Harbor",
  album: "City Lights",
  title: "Midnight Drive",
  year: 2024,
  track: 3,
};

function Toggle({
  checked,
  onChange,
  label,
  description,
  disabled,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
  description?: string;
  disabled?: boolean;
}) {
  return (
    <label className={`toggle-row ${disabled ? "is-disabled" : ""}`}>
      <span className="toggle-copy">
        <strong>{label}</strong>
        {description && <span>{description}</span>}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        className={`switch ${checked ? "is-on" : ""}`}
        onClick={() => !disabled && onChange(!checked)}
        disabled={disabled}
      >
        <span />
      </button>
    </label>
  );
}

export function SettingsModal({
  open,
  settings,
  appInfo,
  memory,
  initialTab,
  onClose,
  onSave,
  onClearMemory,
}: Props) {
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [draft, setDraft] = useState<Settings>(settings);
  const [testing, setTesting] = useState(false);
  const [status, setStatus] = useState<ProviderStatus | null>(null);
  const [models, setModels] = useState<string[]>([]);
  const [loadingModels, setLoadingModels] = useState(false);
  const [showKey, setShowKey] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [customCategory, setCustomCategory] = useState("");
  const [confirmForget, setConfirmForget] = useState(false);
  const [clearing, setClearing] = useState(false);

  useEffect(() => {
    if (!open) return;
    setDraft(structuredClone(settings));
    setTab(initialTab);
    setStatus(null);
    setError(null);
    setConfirmForget(false);
    setModels([]);
  }, [open, settings, initialTab]);

  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !saving) onClose();
    };
    window.addEventListener("keydown", onKey);
    document.body.classList.add("modal-open");
    return () => {
      window.removeEventListener("keydown", onKey);
      document.body.classList.remove("modal-open");
    };
  }, [open, saving, onClose]);

  const provider = draft.provider;
  const preset = PRESETS.find((item) => item.kind === provider.kind) ?? PRESETS[0];
  const cloud = !isLocalProvider(provider.kind, provider.baseUrl);
  const needsKey = ["mistral", "openai", "gemini"].includes(provider.kind);
  const localSample = useMemo(
    () => slugify("Clouds over a lake at sunset", draft.naming.style),
    [draft.naming.style],
  );

  if (!open) return null;

  const pickPreset = (next: Preset) => {
    setDraft((current) => ({
      ...current,
      provider: {
        ...current.provider,
        kind: next.kind,
        baseUrl: next.baseUrl,
        model: next.model,
        apiKey: next.kind === current.provider.kind ? current.provider.apiKey : "",
        vision: next.kind === "heuristic" ? false : true,
      },
    }));
    setStatus(null);
    setModels([]);
  };

  const patchProvider = (patch: Partial<typeof provider>) => {
    setDraft((current) => ({ ...current, provider: { ...current.provider, ...patch } }));
    setStatus(null);
  };

  const test = async () => {
    setTesting(true);
    setStatus(null);
    try {
      const result = await api.testProvider(provider);
      setStatus(result);
      if (result.models.length > 0) {
        setModels(result.models.map((model) => model.id));
        if (!result.models.some((model) => model.id === provider.model)) {
          const exact = result.models.find(
            (model) => model.id.toLowerCase().includes(provider.model.toLowerCase()),
          );
          if (exact) {
            setDraft((current) => ({
              ...current,
              provider: { ...current.provider, model: exact.id },
            }));
          }
        }
      }
    } catch (err) {
      setStatus({
        ok: false,
        message: String(err),
        models: [],
        latencyMs: 0,
      });
    } finally {
      setTesting(false);
    }
  };

  const loadModels = async () => {
    setLoadingModels(true);
    try {
      const list = await api.listModels(provider);
      setModels(list.map((model) => model.id));
      if (list.length === 0) {
        setError("The server is reachable but listed no models.");
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingModels(false);
    }
  };

  const addCategory = () => {
    const value = customCategory.trim();
    if (!value) return;
    if (draft.naming.customCategories.some((c) => c.toLowerCase() === value.toLowerCase())) {
      setCustomCategory("");
      return;
    }
    setDraft((current) => ({
      ...current,
      naming: {
        ...current.naming,
        customCategories: [...current.naming.customCategories, value],
      },
    }));
    setCustomCategory("");
  };

  const removeCategory = (value: string) => {
    setDraft((current) => ({
      ...current,
      naming: {
        ...current.naming,
        customCategories: current.naming.customCategories.filter((c) => c !== value),
      },
    }));
  };

  const save = async () => {
    setError(null);
    if (provider.kind !== "heuristic") {
      if (!provider.baseUrl.trim()) {
        setError("Add the base URL of your model server.");
        return;
      }
      if (!provider.model.trim()) {
        setError("Choose a model name.");
        return;
      }
      if (draft.privacy.offlineOnly && !isLocalProvider(provider.kind, provider.baseUrl)) {
        setError(
          "Strict offline mode is on, but this is a cloud endpoint. Use a localhost server or turn off strict offline mode.",
        );
        return;
      }
    }
    setSaving(true);
    try {
      await onSave(draft);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  const forget = async () => {
    if (!confirmForget) {
      setConfirmForget(true);
      return;
    }
    setClearing(true);
    try {
      await onClearMemory();
      setConfirmForget(false);
    } catch (err) {
      setError(String(err));
    } finally {
      setClearing(false);
    }
  };

  return (
    <div className="modal-scrim" onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
      <div className="settings-modal" role="dialog" aria-modal="true" aria-label="Settings">
        <div className="settings-head">
          <div>
            <span className="settings-eyebrow">Preferences</span>
            <h2>Settings</h2>
          </div>
          <button className="icon-button" onClick={onClose} aria-label="Close settings">
            <CloseIcon size={19} />
          </button>
        </div>

        <div className="settings-body">
          <nav className="settings-tabs" aria-label="Settings sections">
            <button className={tab === "model" ? "is-active" : ""} onClick={() => setTab("model")}>
              <SparklesIcon size={16} />
              Model
            </button>
            <button className={tab === "naming" ? "is-active" : ""} onClick={() => setTab("naming")}>
              <TagIcon size={16} />
              Naming
            </button>
            <button className={tab === "privacy" ? "is-active" : ""} onClick={() => setTab("privacy")}>
              <ShieldIcon size={16} />
              Privacy
            </button>
            <button className={tab === "memory" ? "is-active" : ""} onClick={() => setTab("memory")}>
              <HardDriveIcon size={16} />
              Memory
            </button>
            <div className="settings-tabs-foot">
              <span>Sift {appInfo?.version ?? "0.1.0"}</span>
              <span>{appInfo?.platform ?? ""}</span>
            </div>
          </nav>

          <div className="settings-panel">
            {tab === "model" && (
              <>
                <section className="settings-section">
                  <h3>Intelligence</h3>
                  <p className="settings-lede">
                    Pick where the naming happens. Local models keep everything on this
                    machine; cloud models use your own API key.
                  </p>
                  <div className="preset-grid">
                    {PRESETS.map((item) => (
                      <button
                        key={item.kind}
                        className={`preset-card ${provider.kind === item.kind ? "is-active" : ""}`}
                        onClick={() => pickPreset(item)}
                      >
                        <span className="preset-top">
                          <strong>{item.label}</strong>
                          <span className={`preset-tag ${item.tag === "Cloud" ? "cloud" : "local"}`}>
                            {item.tag}
                          </span>
                        </span>
                        <span className="preset-detail">{item.detail}</span>
                        {provider.kind === item.kind && (
                          <span className="preset-check">
                            <CheckIcon size={13} />
                          </span>
                        )}
                      </button>
                    ))}
                  </div>
                </section>

                {provider.kind === "heuristic" ? (
                  <section className="settings-section">
                    <div className="info-card">
                      <SparklesIcon size={18} />
                      <div>
                        <strong>Zero setup, fully offline</strong>
                        <p>
                          Offline rules read embedded tags, document text, EXIF, dimensions and
                          color histograms. It cannot describe what is inside a photo — connect a
                          local vision model for that.
                        </p>
                      </div>
                    </div>
                  </section>
                ) : (
                  <>
                    <section className="settings-section">
                      <h3>Connection</h3>
                      <div className="form-grid">
                        <label className="field">
                          <span>Base URL</span>
                          <input
                            value={provider.baseUrl}
                            onChange={(event) => patchProvider({ baseUrl: event.target.value })}
                            placeholder={preset.baseUrl}
                            spellCheck={false}
                          />
                        </label>
                        <label className="field">
                          <span>Model</span>
                          <div className="field-row">
                            <input
                              value={provider.model}
                              onChange={(event) => patchProvider({ model: event.target.value })}
                              list="model-options"
                              placeholder={preset.model}
                              spellCheck={false}
                            />
                            <datalist id="model-options">
                              {models.map((model) => (
                                <option value={model} key={model} />
                              ))}
                            </datalist>
                            <button
                              type="button"
                              className="icon-button bordered"
                              onClick={loadModels}
                              title="List models from the server"
                              disabled={loadingModels}
                            >
                              <RefreshIcon size={16} className={loadingModels ? "spin" : ""} />
                            </button>
                          </div>
                        </label>
                      </div>

                      {needsKey && (
                        <label className="field">
                          <span>
                            API key <em>stored locally with 0600 permissions</em>
                          </span>
                          <div className="field-row">
                            <input
                              type={showKey ? "text" : "password"}
                              value={provider.apiKey}
                              onChange={(event) => patchProvider({ apiKey: event.target.value })}
                              placeholder={
                                provider.kind === "openai"
                                  ? "sk-… (or set OPENAI_API_KEY)"
                                  : provider.kind === "gemini"
                                    ? "AIza… (or set GEMINI_API_KEY)"
                                    : "… (or set MISTRAL_API_KEY)"
                              }
                              spellCheck={false}
                              autoComplete="off"
                            />
                            <button
                              type="button"
                              className="button subtle small"
                              onClick={() => setShowKey((value) => !value)}
                            >
                              {showKey ? "Hide" : "Show"}
                            </button>
                          </div>
                        </label>
                      )}

                      <div className="test-row">
                        <button className="button subtle small" onClick={test} disabled={testing}>
                          {testing ? <span className="mini-spinner" /> : <RefreshIcon size={14} />}
                          {testing ? "Testing…" : "Test connection"}
                        </button>
                        {status && (
                          <span className={`test-status ${status.ok ? "ok" : "bad"}`}>
                            {status.ok ? <CheckIcon size={13} /> : <AlertIcon size={13} />}
                            {status.message}
                            {status.ok && status.latencyMs > 0 ? ` · ${status.latencyMs} ms` : ""}
                          </span>
                        )}
                      </div>

                      {provider.kind === "ollama" && (
                        <div className="hint-line">
                          Need a vision model? Run <code>ollama pull llava:7b</code> or{" "}
                          <code>ollama pull qwen2.5vl:7b</code>.
                        </div>
                      )}
                      {provider.kind === "llamacpp" && (
                        <div className="hint-line">
                          Start a server with{" "}
                          <code>llama-server -m model.gguf --port 8080</code>. Sift also works
                          with LM Studio on port 1234.
                        </div>
                      )}
                      {cloud && (
                        <div className="warning-line">
                          <AlertIcon size={14} />
                          File excerpts and images will be sent to {providerLabel(provider.kind)}.
                          Never to Sift.
                        </div>
                      )}
                    </section>

                    <section className="settings-section">
                      <h3>Behavior</h3>
                      <Toggle
                        checked={provider.vision}
                        onChange={(value) => patchProvider({ vision: value })}
                        label="Send images to the model"
                        description="Lets vision-capable models describe photos and video frames. Turn off if your model is text-only."
                      />
                      <div className="form-grid two">
                        <label className="field">
                          <span>
                            Parallel requests <em>{provider.concurrency}</em>
                          </span>
                          <input
                            type="range"
                            min={1}
                            max={8}
                            step={1}
                            value={provider.concurrency}
                            onChange={(event) =>
                              patchProvider({ concurrency: Number(event.target.value) })
                            }
                          />
                        </label>
                        <label className="field">
                          <span>
                            Temperature <em>{provider.temperature.toFixed(1)}</em>
                          </span>
                          <input
                            type="range"
                            min={0}
                            max={1}
                            step={0.1}
                            value={provider.temperature}
                            onChange={(event) =>
                              patchProvider({ temperature: Number(event.target.value) })
                            }
                          />
                        </label>
                      </div>
                      <details className="advanced">
                        <summary>
                          <SlidersIcon size={14} /> Advanced
                        </summary>
                        <label className="field">
                          <span>Request timeout (seconds)</span>
                          <input
                            type="number"
                            min={15}
                            max={600}
                            value={provider.timeoutSecs}
                            onChange={(event) =>
                              patchProvider({ timeoutSecs: Number(event.target.value) })
                            }
                          />
                        </label>
                      </details>
                    </section>
                  </>
                )}
              </>
            )}

            {tab === "naming" && (
              <>
                <section className="settings-section">
                  <h3>Filename style</h3>
                  <p className="settings-lede">
                    New names follow one style. You can still edit any suggestion in the
                    review list before applying it.
                  </p>
                  <div className="style-grid">
                    {NAMING_STYLES.map((style) => (
                      <button
                        key={style.id}
                        className={`style-card ${draft.naming.style === style.id ? "is-active" : ""}`}
                        onClick={() =>
                          setDraft((current) => ({
                            ...current,
                            naming: { ...current.naming, style: style.id as NamingStyle },
                          }))
                        }
                      >
                        <span className="style-label">{style.label}</span>
                        <span className="style-sample">{style.sample}</span>
                        <span className="style-hint">{style.hint}</span>
                      </button>
                    ))}
                  </div>
                  <div className="preview-line">
                    Preview: <code>{localSample}.jpg</code>
                  </div>
                </section>

                <section className="settings-section">
                  <h3>Folders</h3>
                  <Toggle
                    checked={draft.naming.organize}
                    onChange={(value) =>
                      setDraft((current) => ({
                        ...current,
                        naming: { ...current.naming, organize: value },
                      }))
                    }
                    label="Move files into category folders"
                    description="Nature/clouds_over_lake_sunset.jpg instead of renaming in place."
                  />
                  <Toggle
                    checked={draft.naming.includeYear}
                    onChange={(value) =>
                      setDraft((current) => ({
                        ...current,
                        naming: { ...current.naming, includeYear: value },
                      }))
                    }
                    label="Add a year subfolder"
                    description="Uses photo EXIF, tag year, or the release date when known."
                    disabled={!draft.naming.organize}
                  />
                </section>

                <section className="settings-section">
                  <h3>Music naming</h3>
                  <label className="field">
                    <span>Template</span>
                    <input
                      className="mono-input"
                      value={draft.naming.audioTemplate}
                      onChange={(event) =>
                        setDraft((current) => ({
                          ...current,
                          naming: { ...current.naming, audioTemplate: event.target.value },
                        }))
                      }
                      spellCheck={false}
                    />
                  </label>
                  <div className="token-row">
                    {["{year}", "{artist}", "{album}", "{title}", "{track}"].map((token) => (
                      <code key={token}>{token}</code>
                    ))}
                  </div>
                  <div className="preview-line">
                    Preview:{" "}
                    <code>
                      {audioTemplatePreview(
                        draft.naming.audioTemplate,
                        SAMPLE_META,
                        draft.naming.style,
                      )}
                      .mp3
                    </code>
                  </div>
                  <p className="field-note">
                    Missing tags are skipped cleanly. Sift never invents an artist or album.
                  </p>
                </section>

                <section className="settings-section">
                  <h3>Your categories</h3>
                  <p className="settings-lede">
                    The model chooses from Sift's vocabulary plus any categories you add.
                  </p>
                  <div className="chip-editor">
                    {draft.naming.customCategories.map((category) => (
                      <span className="editable-chip" key={category}>
                        {category}
                        <button
                          onClick={() => removeCategory(category)}
                          aria-label={`Remove ${category}`}
                        >
                          ×
                        </button>
                      </span>
                    ))}
                    <input
                      value={customCategory}
                      onChange={(event) => setCustomCategory(event.target.value)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter" || event.key === ",") {
                          event.preventDefault();
                          addCategory();
                        }
                      }}
                      onBlur={addCategory}
                      placeholder="Add a category…"
                      aria-label="Add a custom category"
                    />
                  </div>
                </section>
              </>
            )}

            {tab === "privacy" && (
              <>
                <section className="settings-section">
                  <div className={`privacy-hero ${draft.privacy.offlineOnly ? "is-secure" : "is-open"}`}>
                    <span className="privacy-hero-icon">
                      {draft.privacy.offlineOnly ? <LockIcon size={22} /> : <AlertIcon size={22} />}
                    </span>
                    <div>
                      <strong>
                        {draft.privacy.offlineOnly ? "Strict offline is on" : "Strict offline is off"}
                      </strong>
                      <p>
                        {draft.privacy.offlineOnly
                          ? "Sift refuses to talk to any non-localhost endpoint, even if a cloud provider is selected."
                          : "Cloud endpoints are allowed. File text and images will leave this machine when you analyze with a cloud model."}
                      </p>
                    </div>
                  </div>
                  <Toggle
                    checked={draft.privacy.offlineOnly}
                    onChange={(value) =>
                      setDraft((current) => ({
                        ...current,
                        privacy: { ...current.privacy, offlineOnly: value },
                      }))
                    }
                    label="Strict offline mode"
                    description="Only allow model servers on localhost. This is the safest default."
                  />
                </section>

                <section className="settings-section">
                  <h3>What leaves this machine?</h3>
                  <ul className="privacy-list">
                    <li>
                      <CheckIcon size={14} />
                      No telemetry, analytics, crash reports, accounts or update pings.
                    </li>
                    <li>
                      <CheckIcon size={14} />
                      {isLocalProvider(provider.kind, provider.baseUrl)
                        ? "Your current model is local, so nothing is uploaded at all."
                        : "Only the current model endpoint receives file excerpts or images."}
                    </li>
                    <li>
                      <CheckIcon size={14} />
                      Accepted choices and caches live in a local SQLite file. No sync.
                    </li>
                    <li>
                      <CheckIcon size={14} />
                      Sift makes no network request until you click Analyze.
                    </li>
                  </ul>
                </section>

                <section className="settings-section">
                  <h3>Data on this machine</h3>
                  <div className="data-list">
                    <div>
                      <span>Data directory</span>
                      <code title={appInfo?.dataDir}>{appInfo?.dataDir ?? "—"}</code>
                      {appInfo?.dataDir && (
                        <button
                          className="icon-button tiny"
                          onClick={() => revealPath(appInfo.dataDir)}
                          aria-label="Open data directory"
                        >
                          <ExternalIcon size={14} />
                        </button>
                      )}
                    </div>
                    <div>
                      <span>Settings file</span>
                      <code title={appInfo?.configPath}>{appInfo?.configPath ?? "—"}</code>
                    </div>
                    <div>
                      <span>Video metadata</span>
                      <code>{appInfo?.ffprobe ? "ffprobe detected" : "ffprobe not found — filename only"}</code>
                    </div>
                    <div>
                      <span>Platform</span>
                      <code>{appInfo?.platform ?? "—"}</code>
                    </div>
                  </div>
                  <p className="field-note">
                    API keys in the settings file are written with owner-only permissions. For
                    extra safety, unset the key in the UI and use an environment variable
                    instead.
                  </p>
                </section>
              </>
            )}

            {tab === "memory" && (
              <>
                <section className="settings-section">
                  <h3>What Sift has learned</h3>
                  <p className="settings-lede">
                    Every accepted batch becomes a small, local example. Sift uses recent
                    choices to bias categories and match your naming habits. Nothing is sent
                    anywhere.
                  </p>
                  <div className="memory-stats">
                    <div>
                      <strong>{memory?.decisions ?? 0}</strong>
                      <span>choices learned</span>
                    </div>
                    <div>
                      <strong>{memory?.batches ?? 0}</strong>
                      <span>batches applied</span>
                    </div>
                    <div>
                      <strong>{memory?.cachedAnalyses ?? 0}</strong>
                      <span>cached analyses</span>
                    </div>
                  </div>

                  {(memory?.topCategories.length ?? 0) > 0 && (
                    <div className="memory-bars">
                      {memory!.topCategories.map((item) => {
                        const max = Math.max(...memory!.topCategories.map((c) => c.count), 1);
                        return (
                          <div className="memory-bar" key={item.category}>
                            <span className="memory-bar-label">{item.category}</span>
                            <span className="memory-bar-track">
                              <span style={{ width: `${(item.count / max) * 100}%` }} />
                            </span>
                            <span className="memory-bar-count">{item.count}</span>
                          </div>
                        );
                      })}
                    </div>
                  )}

                  {(memory?.recent.length ?? 0) > 0 && (
                    <div className="memory-recent">
                      <div className="memory-recent-title">Recent decisions</div>
                      {memory!.recent.map((example, index) => (
                        <div className="memory-example" key={`${example.finalStem}-${index}`}>
                          <span className="memory-example-old">{example.originalName}</span>
                          <span className="memory-example-arrow">→</span>
                          <span className="memory-example-new">
                            {example.category}/{example.finalStem}
                          </span>
                        </div>
                      ))}
                    </div>
                  )}

                  {!memory?.decisions && (
                    <div className="info-card">
                      <SparklesIcon size={18} />
                      <div>
                        <strong>Nothing learned yet</strong>
                        <p>Apply your first batch and Sift will start remembering your taste.</p>
                      </div>
                    </div>
                  )}
                </section>

                <section className="settings-section danger-zone">
                  <h3>Forget everything</h3>
                  <p className="settings-lede">
                    Deletes all learned choices, batch history and cached analyses. Your files
                    are never touched.
                  </p>
                  <button
                    className={`button ${confirmForget ? "danger" : "subtle"} small`}
                    onClick={forget}
                    disabled={clearing}
                  >
                    <TrashIcon size={14} />
                    {clearing
                      ? "Forgetting…"
                      : confirmForget
                        ? "Yes, forget all choices"
                        : "Clear learned memory"}
                  </button>
                  {confirmForget && (
                    <button className="link-button compact" onClick={() => setConfirmForget(false)}>
                      Cancel
                    </button>
                  )}
                </section>
              </>
            )}
          </div>
        </div>

        <div className="settings-foot">
          {error ? (
            <span className="settings-error">
              <AlertIcon size={14} />
              {error}
            </span>
          ) : (
            <span className="settings-foot-note">
              {provider.kind === "heuristic"
                ? "Offline rules · no model calls"
                : `${providerLabel(provider.kind)} · ${provider.model}`}
            </span>
          )}
          <button className="button subtle" onClick={onClose} disabled={saving}>
            Cancel
          </button>
          <button className="button primary" onClick={save} disabled={saving}>
            {saving ? <span className="mini-spinner" /> : null}
            {saving ? "Saving…" : "Save changes"}
          </button>
        </div>
      </div>
    </div>
  );
}

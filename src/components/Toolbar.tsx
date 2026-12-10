import type { Row } from "../types";
import {
  FileTextIcon,
  ImageIcon,
  MusicIcon,
  PlayIcon,
  RefreshIcon,
  SearchIcon,
  SparklesIcon,
  StopIcon,
  VideoIcon,
} from "./Icons";

export type KindFilter = "all" | "image" | "docs" | "audio" | "video" | "other";
export type StatusFilter = "all" | "review" | "skipped";

interface Props {
  query: string;
  onQuery: (value: string) => void;
  kindFilter: KindFilter;
  onKind: (value: KindFilter) => void;
  statusFilter: StatusFilter;
  onStatus: (value: StatusFilter) => void;
  rows: Row[];
  analyzing: boolean;
  progress: { done: number; total: number } | null;
  onAnalyze: () => void;
  onCancel: () => void;
}

const KINDS: { id: KindFilter; label: string; icon: React.ReactNode }[] = [
  { id: "all", label: "All", icon: null },
  { id: "image", label: "Photos", icon: <ImageIcon size={14} /> },
  { id: "docs", label: "Docs", icon: <FileTextIcon size={14} /> },
  { id: "audio", label: "Audio", icon: <MusicIcon size={14} /> },
  { id: "video", label: "Video", icon: <VideoIcon size={14} /> },
  { id: "other", label: "Other", icon: null },
];

export function Toolbar({
  query,
  onQuery,
  kindFilter,
  onKind,
  statusFilter,
  onStatus,
  rows,
  analyzing,
  progress,
  onAnalyze,
  onCancel,
}: Props) {
  const analyzed = rows.filter((row) => row.state === "ready" || row.state === "moved").length;
  const pending = rows.length - analyzed;
  const label = analyzed === 0 ? "Analyze" : pending > 0 ? `Analyze ${pending}` : "Re-analyze";

  return (
    <div className="toolbar">
      <div className="search-box">
        <SearchIcon size={16} />
        <input
          value={query}
          onChange={(event) => onQuery(event.target.value)}
          placeholder="Search names, tags, or file text…"
          aria-label="Search files"
          spellCheck={false}
        />
        {query && (
          <button className="search-clear" onClick={() => onQuery("")} aria-label="Clear search">
            ×
          </button>
        )}
      </div>

      <div className="kind-tabs" role="tablist" aria-label="File type filter">
        {KINDS.map((kind) => (
          <button
            key={kind.id}
            className={`kind-tab ${kindFilter === kind.id ? "is-active" : ""}`}
            onClick={() => onKind(kind.id)}
            role="tab"
            aria-selected={kindFilter === kind.id}
          >
            {kind.icon}
            {kind.label}
          </button>
        ))}
      </div>

      <div className="toolbar-spacer" />

      <select
        className="status-select"
        value={statusFilter}
        onChange={(event) => onStatus(event.target.value as StatusFilter)}
        aria-label="Filter by status"
      >
        <option value="all">Every status</option>
        <option value="review">Needs review</option>
        <option value="skipped">Skipped</option>
      </select>

      {analyzing ? (
        <div className="analyze-running">
          <span className="equalizer" aria-hidden="true">
            <i />
            <i />
            <i />
          </span>
          <span className="analyze-running-text">
            Reading {progress ? `${progress.done} of ${progress.total}` : "files"}
          </span>
          <button className="button subtle small" onClick={onCancel} title="Stop analyzing">
            <StopIcon size={14} />
            Stop
          </button>
        </div>
      ) : (
        <button
          className={`button ${analyzed === 0 ? "primary" : "subtle"} small`}
          onClick={onAnalyze}
          disabled={rows.length === 0}
          title={analyzed === 0 ? "Ask the model to name these files" : "Analyze remaining files again"}
        >
          {analyzed === 0 ? <SparklesIcon size={15} /> : <RefreshIcon size={14} />}
          {label}
          {analyzed === 0 && <PlayIcon size={12} />}
        </button>
      )}
    </div>
  );
}

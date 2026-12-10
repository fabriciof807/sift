import { memo, useEffect, useRef } from "react";
import { api } from "../api";
import type { NamingSettings, Row } from "../types";
import {
  categoryHue,
  confidenceTone,
  formatBytes,
  formatDate,
  kindLabel,
  previewFolder,
  previewRelativePath,
  withExtension,
} from "../lib/format";
import {
  AlertIcon,
  EyeOffIcon,
  FileIcon,
  ImageIcon,
  InfoIcon,
  MusicIcon,
  VideoIcon,
} from "./Icons";

interface Props {
  row: Row;
  naming: NamingSettings;
  active: boolean;
  onSelect: (id: string) => void;
  onToggle: (id: string) => void;
  onSkip: (id: string) => void;
  onStem: (id: string, stem: string) => void;
  onCategory: (id: string, category: string) => void;
  onInfo: (id: string) => void;
  onThumb: (id: string, thumb: string | null) => void;
}

function Thumb({ row }: { row: Row }) {
  if (row.thumb) {
    return <img className="file-thumb-img" src={row.thumb} alt="" draggable={false} />;
  }
  const icon =
    row.file.kind === "image" ? (
      <ImageIcon size={18} />
    ) : row.file.kind === "audio" ? (
      <MusicIcon size={18} />
    ) : row.file.kind === "video" ? (
      <VideoIcon size={18} />
    ) : (
      <FileIcon size={18} />
    );
  return (
    <span className={`file-thumb-fallback k-${row.file.kind}`}>
      {icon}
      {row.file.ext && <span className="file-ext">{row.file.ext.slice(0, 4)}</span>}
    </span>
  );
}

export const FileRow = memo(function FileRow({
  row,
  naming,
  active,
  onSelect,
  onToggle,
  onSkip,
  onStem,
  onCategory,
  onInfo,
  onThumb,
}: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const analysis = row.file.analysis;
  const tone = analysis ? confidenceTone(analysis.confidence) : "low";
  const preview = previewRelativePath(row, naming);
  const folder = previewFolder(row, naming);
  const meta = [
    kindLabel(row.file.kind),
    formatBytes(row.file.size),
    row.file.metadata.takenAt?.slice(0, 10) || formatDate(row.file.modifiedMs),
    row.file.metadata.camera ?? "",
    row.file.metadata.durationSecs
      ? `${Math.round(row.file.metadata.durationSecs / 60)} min`
      : "",
    row.file.metadata.wordCount ? `${row.file.metadata.wordCount.toLocaleString()} words` : "",
  ]
    .filter(Boolean)
    .join(" · ");

  useEffect(() => {
    if (row.thumbTried || !ref.current) return;
    if (!["image", "audio", "video"].includes(row.file.kind)) return;
    const node = ref.current;
    let cancelled = false;
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        observer.disconnect();
        api
          .getThumbnail(row.file.id)
          .then((thumb) => {
            if (!cancelled) onThumb(row.file.id, thumb);
          })
          .catch(() => {
            if (!cancelled) onThumb(row.file.id, null);
          });
      },
      { rootMargin: "240px" },
    );
    observer.observe(node);
    return () => {
      cancelled = true;
      observer.disconnect();
    };
  }, [row.file.id, row.file.kind, row.thumbTried, onThumb]);

  const isBusy = row.state === "analyzing";
  const hasContent = isBusy || row.state === "idle";

  return (
    <div
      ref={ref}
      className={`file-row ${active ? "is-active" : ""} ${row.skipped ? "is-skipped" : ""} ${
        row.state === "moved" ? "is-moved" : ""
      } ${row.state === "error" ? "has-error" : ""}`}
      onClick={() => onSelect(row.file.id)}
      role="row"
      aria-selected={active}
    >
      <div className="cell check-cell" onClick={(event) => event.stopPropagation()}>
        <input
          type="checkbox"
          className="row-check"
          checked={row.selected}
          onChange={() => onToggle(row.file.id)}
          aria-label={`Select ${row.file.name}`}
        />
      </div>

      <div className="cell file-cell">
        <div className={`file-thumb ${isBusy ? "is-loading" : ""}`}>
          <Thumb row={row} />
        </div>
        <div className="file-copy">
          <span className="file-name" title={row.file.path}>
            {row.file.name}
          </span>
          <span className="file-meta" title={row.file.relPath}>
            {meta}
          </span>
        </div>
      </div>

      <div className="cell name-cell" onClick={(event) => event.stopPropagation()}>
        {isBusy ? (
          <div className="skeleton skeleton-name" aria-label="Naming file" />
        ) : hasContent ? (
          <span className="name-waiting">Waiting to be read</span>
        ) : row.state === "error" ? (
          <span className="name-error">
            <AlertIcon size={14} />
            {row.error ?? "Analysis failed"}
          </span>
        ) : (
          <>
            <div className={`name-input-wrap ${row.touchedStem ? "is-edited" : ""}`}>
              <input
                className="name-input"
                value={row.stem}
                onChange={(event) => onStem(row.file.id, event.target.value)}
                aria-label={`New name for ${row.file.name}`}
                spellCheck={false}
              />
            </div>
            <span className="name-path" title={preview}>
              {folder ? `${folder}/` : ""}
              <span className="name-path-file">{withExtension(row.stem, row.file.ext)}</span>
            </span>
          </>
        )}
      </div>

      <div className="cell category-cell" onClick={(event) => event.stopPropagation()}>
        {isBusy ? (
          <div className="skeleton skeleton-category" />
        ) : hasContent ? (
          <span className="category-placeholder">—</span>
        ) : (
          <div
            className={`category-input-wrap ${row.touchedCategory ? "is-edited" : ""}`}
            style={{ ["--cat-h" as string]: categoryHue(row.category) }}
          >
            <span className="category-dot" />
            <input
              className="category-input"
              value={row.category}
              list="category-options"
              onChange={(event) => onCategory(row.file.id, event.target.value)}
              aria-label={`Category for ${row.file.name}`}
              spellCheck={false}
            />
          </div>
        )}
      </div>

      <div className="cell confidence-cell">
        {analysis && !hasContent ? (
          <span
            className={`confidence ${tone}`}
            title={`${analysis.engine}${analysis.model ? ` · ${analysis.model}` : ""}${
              analysis.cached ? " · from cache" : ""
            }\n${analysis.description}`}
          >
            <span className="confidence-track">
              <span
                className="confidence-fill"
                style={{ width: `${Math.max(8, Math.round(analysis.confidence * 100))}%` }}
              />
            </span>
            <span className="confidence-pct">{Math.round(analysis.confidence * 100)}</span>
            {analysis.needsReview && <AlertIcon size={12} className="confidence-warn" />}
          </span>
        ) : (
          <span className="confidence-empty">—</span>
        )}
      </div>

      <div className="cell actions-cell" onClick={(event) => event.stopPropagation()}>
        <button
          className="row-action"
          onClick={() => onInfo(row.file.id)}
          title="Why this name?"
          aria-label={`Details for ${row.file.name}`}
        >
          <InfoIcon size={16} />
        </button>
        <button
          className={`row-action ${row.skipped ? "is-on" : ""}`}
          onClick={() => onSkip(row.file.id)}
          title={row.skipped ? "Include this file again" : "Skip this file"}
          aria-label={row.skipped ? `Include ${row.file.name}` : `Skip ${row.file.name}`}
        >
          <EyeOffIcon size={16} />
        </button>
      </div>

      {row.state === "moved" && <span className="moved-badge">Moved</span>}
      {analysis?.warning && !isBusy && (
        <span className="row-warning" title={analysis.warning}>
          <AlertIcon size={12} />
        </span>
      )}
    </div>
  );
});

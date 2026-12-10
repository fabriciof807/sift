import { useEffect } from "react";
import { revealPath } from "../api";
import type { NamingSettings, Row } from "../types";
import {
  categoryHue,
  confidenceLabel,
  confidenceTone,
  formatBytes,
  formatDate,
  formatDuration,
  fromSnapshotDate,
  kindLabel,
  previewRelativePath,
} from "../lib/format";
import {
  AlertIcon,
  CloseIcon,
  ExternalIcon,
  EyeIcon,
  EyeOffIcon,
  SparklesIcon,
} from "./Icons";

interface Props {
  row: Row | null;
  naming: NamingSettings;
  onClose: () => void;
  onSkip: (id: string) => void;
}

function MetaRow({ label, value }: { label: string; value?: string | number | null }) {
  if (value === null || value === undefined || value === "") return null;
  return (
    <div className="meta-row">
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

export function DetailsDrawer({ row, naming, onClose, onSkip }: Props) {
  useEffect(() => {
    if (!row) return;
    const handler = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [row, onClose]);

  if (!row) return null;
  const analysis = row.file.analysis;
  const meta = row.file.metadata;
  const preview = previewRelativePath(row, naming);
  const tone = analysis ? confidenceTone(analysis.confidence) : "low";

  return (
    <>
      <div className="drawer-scrim" onClick={onClose} />
      <aside className="drawer" role="dialog" aria-label={`Details for ${row.file.name}`}>
        <div className="drawer-head">
          <div className="drawer-heading">
            <span className="drawer-eyebrow">File details</span>
            <h2>{row.file.name}</h2>
          </div>
          <button className="icon-button" onClick={onClose} aria-label="Close details">
            <CloseIcon size={18} />
          </button>
        </div>

        <div className="drawer-media">
          <div className={`drawer-thumb k-${row.file.kind}`}>
            {row.thumb ? (
              <img src={row.thumb} alt="" />
            ) : (
              <span className="drawer-thumb-glyph">{row.file.ext.slice(0, 4).toUpperCase() || "FILE"}</span>
            )}
          </div>
          <div className="drawer-facts">
            <span>
              {kindLabel(row.file.kind)} · {formatBytes(row.file.size)}
            </span>
            <span>{formatDate(row.file.modifiedMs)}</span>
            <span className="drawer-path" title={row.file.path}>
              {row.file.relPath}
            </span>
          </div>
        </div>

        {analysis ? (
          <>
            <section className="drawer-section">
              <div className="drawer-section-title">
                <SparklesIcon size={14} />
                What Sift saw
                <span className={`confidence-pill ${tone}`}>{confidenceLabel(analysis.confidence)}</span>
              </div>
              <p className="drawer-description">{analysis.description}</p>
              {analysis.warning && (
                <div className="drawer-warning">
                  <AlertIcon size={14} />
                  {analysis.warning}
                </div>
              )}
            </section>

            <section className="drawer-section">
              <div className="drawer-section-title">New name</div>
              <div className="drawer-destination">
                <span className="drawer-dest-folder">{preview.includes("/") ? preview.slice(0, preview.lastIndexOf("/")) : "Same folder"}</span>
                <span className="drawer-dest-file">{preview.slice(preview.lastIndexOf("/") + 1)}</span>
              </div>
              <div className="drawer-chips">
                <span
                  className="category-chip"
                  style={{ ["--cat-h" as string]: categoryHue(row.category) }}
                >
                  {row.category}
                </span>
                {analysis.tags.map((tag) => (
                  <span className="tag-chip" key={tag}>
                    {tag}
                  </span>
                ))}
              </div>
              <p className="drawer-engine">
                {analysis.engine}
                {analysis.model ? ` · ${analysis.model}` : ""}
                {analysis.cached ? " · cached" : ""}
              </p>
            </section>

            {meta.excerpt && (
              <section className="drawer-section">
                <div className="drawer-section-title">What Sift read</div>
                <pre className="drawer-excerpt">{meta.excerpt}</pre>
              </section>
            )}

            <section className="drawer-section">
              <div className="drawer-section-title">Metadata</div>
              <div className="meta-grid">
                <MetaRow label="Type" value={meta.mime} />
                <MetaRow
                  label="Dimensions"
                  value={meta.width && meta.height ? `${meta.width} × ${meta.height}` : null}
                />
                <MetaRow label="Taken" value={meta.takenAt ? fromSnapshotDate(meta.takenAt) : null} />
                <MetaRow label="Camera" value={meta.camera} />
                <MetaRow
                  label="GPS"
                  value={meta.gps ? `${meta.gps.lat.toFixed(4)}, ${meta.gps.lon.toFixed(4)}` : null}
                />
                <MetaRow label="Artist" value={meta.artist} />
                <MetaRow label="Album" value={meta.album} />
                <MetaRow label="Year" value={meta.year} />
                <MetaRow label="Genre" value={meta.genre} />
                <MetaRow label="Duration" value={formatDuration(meta.durationSecs)} />
                <MetaRow label="Pages" value={meta.pageCount} />
                <MetaRow label="Words" value={meta.wordCount?.toLocaleString()} />
                <MetaRow label="Bitrate" value={meta.bitrateKbps ? `${meta.bitrateKbps} kbps` : null} />
              </div>
            </section>
          </>
        ) : (
          <section className="drawer-section">
            <div className="drawer-section-title">Not analyzed yet</div>
            <p className="drawer-description">
              Run Analyze to read this file and get a suggested name and category.
            </p>
          </section>
        )}

        <div className="drawer-actions">
          <button className="button subtle small" onClick={() => revealPath(row.file.path)}>
            <ExternalIcon size={14} />
            Show in folder
          </button>
          <button
            className={`button ${row.skipped ? "primary" : "subtle"} small`}
            onClick={() => onSkip(row.file.id)}
          >
            {row.skipped ? <EyeIcon size={14} /> : <EyeOffIcon size={14} />}
            {row.skipped ? "Include file" : "Skip file"}
          </button>
        </div>
      </aside>
    </>
  );
}

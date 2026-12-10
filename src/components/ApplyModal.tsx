import { useEffect } from "react";
import type { NamingSettings, Row } from "../types";
import { formatBytes, plural, previewRelativePath } from "../lib/format";
import { AlertIcon, CloseIcon, FolderOpenIcon, SparklesIcon } from "./Icons";

interface Props {
  open: boolean;
  rows: Row[];
  root: string;
  naming: NamingSettings;
  applying: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}

export function ApplyModal({ open, rows, root, naming, applying, onCancel, onConfirm }: Props) {
  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !applying) onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, applying, onCancel]);

  if (!open) return null;

  const folders = new Map<string, number>();
  for (const row of rows) {
    const path = previewRelativePath(row, naming);
    const folder = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : ".";
    folders.set(folder, (folders.get(folder) ?? 0) + 1);
  }
  const totalSize = rows.reduce((sum, row) => sum + row.file.size, 0);
  const preview = rows.slice(0, 9);

  return (
    <div className="modal-scrim" onMouseDown={(event) => event.target === event.currentTarget && !applying && onCancel()}>
      <div className="apply-modal" role="dialog" aria-modal="true" aria-label="Confirm changes">
        <div className="apply-head">
          <div className="apply-icon">
            <SparklesIcon size={22} />
          </div>
          <div>
            <span className="settings-eyebrow">Last look</span>
            <h2>Move {plural(rows.length, "file")}?</h2>
          </div>
          <button className="icon-button" onClick={onCancel} disabled={applying} aria-label="Close">
            <CloseIcon size={18} />
          </button>
        </div>

        <p className="apply-lede">
          {plural(rows.length, "file")} ({formatBytes(totalSize)}) will move into{" "}
          {plural(folders.size, "folder")} under <code>{root}</code>. Existing files are never
          overwritten — Sift adds <code>(2)</code> to a colliding name.
        </p>

        <div className="apply-folders">
          {[...folders.entries()].map(([folder, count]) => (
            <span className="apply-folder" key={folder}>
              <FolderOpenIcon size={14} />
              {folder}
              <em>{count}</em>
            </span>
          ))}
        </div>

        <div className="apply-list">
          {preview.map((row) => (
            <div className="apply-row" key={row.file.id}>
              <span className="apply-old" title={row.file.relPath}>
                {row.file.name}
              </span>
              <span className="apply-arrow">→</span>
              <span className="apply-new" title={previewRelativePath(row, naming)}>
                {previewRelativePath(row, naming)}
              </span>
            </div>
          ))}
          {rows.length > preview.length && (
            <div className="apply-more">+ {rows.length - preview.length} more</div>
          )}
        </div>

        <div className="apply-note">
          <AlertIcon size={14} />
          You can undo this entire batch from the confirmation screen.
        </div>

        <div className="apply-foot">
          <button className="button subtle" onClick={onCancel} disabled={applying}>
            Keep reviewing
          </button>
          <button className="button primary" onClick={onConfirm} disabled={applying}>
            {applying ? <span className="mini-spinner" /> : null}
            {applying ? "Moving files…" : `Move ${plural(rows.length, "file")}`}
          </button>
        </div>
      </div>
    </div>
  );
}

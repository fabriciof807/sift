import type { ApplyReport } from "../types";
import { folderName, plural } from "../lib/format";
import {
  AlertIcon,
  ArrowRightIcon,
  CheckIcon,
  FolderOpenIcon,
  SparklesIcon,
  UndoIcon,
} from "./Icons";

interface Props {
  report: ApplyReport;
  root: string;
  memoryDecisions: number;
  undoing: boolean;
  onAnother: () => void;
  onUndo: () => void;
  onOpen: () => void;
}

export function DoneScreen({
  report,
  root,
  memoryDecisions,
  undoing,
  onAnother,
  onUndo,
  onOpen,
}: Props) {
  const folders = new Map<string, number>();
  for (const moved of report.moved) {
    const rel = moved.relTo.replace(/\\/g, "/");
    const folder = rel.includes("/") ? rel.slice(0, rel.lastIndexOf("/")) : folderName(root);
    folders.set(folder, (folders.get(folder) ?? 0) + 1);
  }

  return (
    <main className="done-screen">
      <div className="done-card">
        <div className="done-mark">
          <CheckIcon size={30} />
        </div>
        <span className="settings-eyebrow">Batch complete</span>
        <h1>
          {report.moved.length > 0
            ? `${plural(report.moved.length, "file")} found a home.`
            : "No files were moved."}
        </h1>
        <p className="done-lede">
          {report.moved.length > 0
            ? `Sorted into ${plural(folders.size, "folder")} under ${root}. Every move is logged and reversible.`
            : "Nothing changed on disk. Fix the failed files and try again."}
        </p>

        <div className="done-stats">
          <div>
            <strong>{report.moved.length}</strong>
            <span>moved</span>
          </div>
          <div>
            <strong>{folders.size}</strong>
            <span>folders</span>
          </div>
          <div>
            <strong>{report.elapsedMs} ms</strong>
            <span>elapsed</span>
          </div>
          <div>
            <strong>{memoryDecisions}</strong>
            <span>choices learned</span>
          </div>
        </div>

        {folders.size > 0 && (
          <div className="done-folders">
            {[...folders.entries()].map(([folder, count]) => (
              <span className="done-folder" key={folder}>
                <FolderOpenIcon size={14} />
                {folder}
                <em>{count}</em>
              </span>
            ))}
          </div>
        )}

        {report.failed.length > 0 && (
          <div className="done-failures">
            <div className="done-failures-title">
              <AlertIcon size={15} />
              {plural(report.failed.length, "file")} could not be moved
            </div>
            {report.failed.slice(0, 6).map((failure) => (
              <div className="done-failure" key={failure.id}>
                <span>{failure.name}</span>
                <em>{failure.error}</em>
              </div>
            ))}
          </div>
        )}

        <div className="done-memory">
          <SparklesIcon size={15} />
          Sift added these choices to its local memory. Similar files will be easier next
          time.
        </div>

        <div className="done-actions">
          <button className="button subtle" onClick={onOpen}>
            <FolderOpenIcon size={16} />
            Open folder
          </button>
          <button className="button subtle" onClick={onUndo} disabled={undoing || !report.batchId}>
            <UndoIcon size={16} />
            {undoing ? "Undoing…" : "Undo this batch"}
          </button>
          <button className="button primary" onClick={onAnother}>
            Sift another folder
            <ArrowRightIcon size={15} />
          </button>
        </div>
      </div>
    </main>
  );
}

import type { Row } from "../types";
import { categoryHue, plural } from "../lib/format";
import { AlertIcon, FolderIcon, SparklesIcon } from "./Icons";

interface Props {
  rows: Row[];
  activeCategory: string | null;
  reviewOnly: boolean;
  memoryDecisions: number;
  onCategory: (category: string | null) => void;
  onReviewOnly: (value: boolean) => void;
  onOpenMemory: () => void;
}

export function Sidebar({
  rows,
  activeCategory,
  reviewOnly,
  memoryDecisions,
  onCategory,
  onReviewOnly,
  onOpenMemory,
}: Props) {
  const counts = new Map<string, number>();
  let unsorted = 0;
  let needsReview = 0;
  for (const row of rows) {
    if (row.state !== "ready" && row.state !== "moved") {
      unsorted += 1;
      continue;
    }
    const category = row.category || "Other";
    counts.set(category, (counts.get(category) ?? 0) + 1);
    if (row.file.analysis?.needsReview || (row.file.analysis?.confidence ?? 1) < 0.55) {
      needsReview += 1;
    }
  }
  const categories = [...counts.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));

  return (
    <aside className="sidebar">
      <nav className="sidebar-nav">
        <button
          className={`side-item ${!activeCategory && !reviewOnly ? "is-active" : ""}`}
          onClick={() => {
            onCategory(null);
            onReviewOnly(false);
          }}
        >
          <span className="side-icon">
            <FolderIcon size={16} />
          </span>
          <span className="side-label">All files</span>
          <span className="side-count">{rows.length}</span>
        </button>

        <button
          className={`side-item ${reviewOnly ? "is-active" : ""}`}
          onClick={() => {
            onReviewOnly(true);
            onCategory(null);
          }}
        >
          <span className="side-icon warn">
            <AlertIcon size={16} />
          </span>
          <span className="side-label">Needs review</span>
          <span className={`side-count ${needsReview > 0 ? "is-warn" : ""}`}>{needsReview}</span>
        </button>

        {unsorted > 0 && (
          <div className="side-item is-muted" title="Waiting for analysis">
            <span className="side-icon">
              <span className="side-spinner" />
            </span>
            <span className="side-label">Unsorted</span>
            <span className="side-count">{unsorted}</span>
          </div>
        )}
      </nav>

      <div className="sidebar-section">
        <div className="sidebar-heading">Categories</div>
        {categories.length === 0 ? (
          <p className="sidebar-empty">
            Categories appear as Sift reads your files.
          </p>
        ) : (
          <div className="sidebar-categories">
            {categories.map(([category, count]) => (
              <button
                key={category}
                className={`side-item ${activeCategory === category ? "is-active" : ""}`}
                onClick={() => {
                  onCategory(activeCategory === category ? null : category);
                  onReviewOnly(false);
                }}
                style={{ ["--cat-h" as string]: categoryHue(category) }}
              >
                <span className="category-dot" />
                <span className="side-label">{category}</span>
                <span className="side-count">{count}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="sidebar-memory">
        <div className="memory-orb">
          <SparklesIcon size={16} />
        </div>
        <div>
          <strong>Sift remembers</strong>
          <p>
            {memoryDecisions > 0
              ? `${plural(memoryDecisions, "choice")} learned so far.`
              : "Accepted names train your category habits."}
          </p>
          <button className="link-button compact" onClick={onOpenMemory}>
            View memory
          </button>
        </div>
      </div>
    </aside>
  );
}

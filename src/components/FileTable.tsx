import { useEffect, useRef, useState } from "react";
import type { NamingSettings, Row } from "../types";
import { FileRow } from "./FileRow";
import { FolderOpenIcon, SearchIcon } from "./Icons";

const ROW_HEIGHT = 68;
const OVERSCAN = 6;

interface Props {
  rows: Row[];
  naming: NamingSettings;
  activeId: string | null;
  allSelected: boolean;
  someSelected: boolean;
  resetKey: string;
  categoryOptions: string[];
  onSelect: (id: string) => void;
  onToggle: (id: string) => void;
  onToggleAll: () => void;
  onSkip: (id: string) => void;
  onStem: (id: string, stem: string) => void;
  onCategory: (id: string, category: string) => void;
  onInfo: (id: string) => void;
  onThumb: (id: string, thumb: string | null) => void;
  onClearFilters: () => void;
}

export function FileTable({
  rows,
  naming,
  activeId,
  allSelected,
  someSelected,
  resetKey,
  categoryOptions,
  onSelect,
  onToggle,
  onToggleAll,
  onSkip,
  onStem,
  onCategory,
  onInfo,
  onThumb,
  onClearFilters,
}: Props) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const headCheck = useRef<HTMLInputElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(640);

  useEffect(() => {
    const node = scrollRef.current;
    if (!node) return;
    const resize = () => setViewport(node.clientHeight);
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: 0 });
    setScrollTop(0);
  }, [resetKey]);

  useEffect(() => {
    if (headCheck.current) {
      headCheck.current.indeterminate = someSelected && !allSelected;
    }
  }, [someSelected, allSelected]);

  const start = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const end = Math.min(rows.length, start + Math.ceil(viewport / ROW_HEIGHT) + OVERSCAN * 2);
  const visible = rows.slice(start, end);

  return (
    <div className="table-wrap">
      <datalist id="category-options">
        {categoryOptions.map((category) => (
          <option value={category} key={category} />
        ))}
      </datalist>

      <div className="table-head" role="row">
        <div className="cell check-cell">
          <input
            ref={headCheck}
            type="checkbox"
            className="row-check"
            checked={allSelected}
            onChange={onToggleAll}
            aria-label={allSelected ? "Deselect all files" : "Select all files"}
          />
        </div>
        <div className="cell">File</div>
        <div className="cell">Suggested name</div>
        <div className="cell">Category</div>
        <div className="cell confidence-head">Confidence</div>
        <div className="cell actions-head" />
      </div>

      <div
        className="table-scroll"
        ref={scrollRef}
        onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
        role="rowgroup"
      >
        {rows.length === 0 ? (
          <div className="table-empty">
            <span className="empty-icon">
              <SearchIcon size={22} />
            </span>
            <strong>Nothing matches those filters</strong>
            <p>Try a different search, category, or file type.</p>
            <button className="button subtle small" onClick={onClearFilters}>
              Clear filters
            </button>
          </div>
        ) : (
          <div className="table-body-inner" style={{ height: rows.length * ROW_HEIGHT }}>
            {visible.map((row, index) => (
              <div
                className="virtual-row"
                key={row.file.id}
                style={{ top: (start + index) * ROW_HEIGHT, height: ROW_HEIGHT }}
              >
                <FileRow
                  row={row}
                  naming={naming}
                  active={activeId === row.file.id}
                  onSelect={onSelect}
                  onToggle={onToggle}
                  onSkip={onSkip}
                  onStem={onStem}
                  onCategory={onCategory}
                  onInfo={onInfo}
                  onThumb={onThumb}
                />
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="table-foot">
        <span>
          <FolderOpenIcon size={13} /> Showing {rows.length.toLocaleString()} file
          {rows.length === 1 ? "" : "s"}
        </span>
        <span className="table-foot-hint">Click a row for details</span>
      </div>
    </div>
  );
}

import type { ProviderSettings } from "../types";
import { folderName, isLocalProvider, providerLabel } from "../lib/format";
import {
  ArrowRightIcon,
  FolderOpenIcon,
  ImageIcon,
  LockIcon,
  MusicIcon,
  ShieldIcon,
  SparklesIcon,
  UploadIcon,
} from "./Icons";

interface Props {
  recentFolders: string[];
  provider: ProviderSettings;
  dragging: boolean;
  onChoose: () => void;
  onRecent: (path: string) => void;
  onSettings: () => void;
  resumeCount?: number;
  onResume?: () => void;
}

const SAMPLE_ROWS = [
  {
    old: "IMG_2048.jpg",
    next: "clouds_over_lake_sunset.jpg",
    category: "Nature",
    kind: "image",
    gradient: "linear-gradient(140deg, #2f4858 0%, #7b9aa5 45%, #f0a35e 100%)",
  },
  {
    old: "scan_0043.pdf",
    next: "acme_design_invoice_march.pdf",
    category: "Finance",
    kind: "doc",
    gradient: "",
  },
  {
    old: "track01.mp3",
    next: "2024_Neon Harbor_City Lights_Midnight Drive.mp3",
    category: "Music",
    kind: "audio",
    gradient: "",
  },
];

export function Welcome({
  recentFolders,
  provider,
  dragging,
  onChoose,
  onRecent,
  onSettings,
  resumeCount = 0,
  onResume,
}: Props) {
  const local = isLocalProvider(provider.kind, provider.baseUrl);
  const setupLabel =
    provider.kind === "heuristic"
      ? "Offline rules are on — add a local vision model any time."
      : `${providerLabel(provider.kind)}${provider.model ? ` · ${provider.model}` : ""} ${
          local ? "runs on this machine" : "is a cloud model"
        }.`;

  return (
    <main className="welcome">
      <section className="hero">
        <div className="hero-copy">
          <div className="eyebrow">
            <span className="eyebrow-dot" />
            Private by default · no account · no telemetry
          </div>
          <h1>
            Messy folders in.
            <br />
            <em>Clear names out.</em>
          </h1>
          {resumeCount > 0 && onResume && (
            <button className="resume-banner" onClick={onResume}>
              <span className="resume-dot" />
              <span>
                Continue where you left off — <strong>{resumeCount} files</strong>
              </span>
              <ArrowRightIcon size={15} />
            </button>
          )}
          <p className="hero-lede">
            Drop a folder of downloads. Sift looks inside photos, PDFs, documents, songs
            and videos — then proposes a tidy name and a sensible folder for every file.
            Nothing moves until you approve it.
          </p>

          <div
            className={`drop-card ${dragging ? "is-dragging" : ""}`}
            onClick={onChoose}
            role="button"
            tabIndex={0}
            onKeyDown={(event) => {
              if (event.key === "Enter" || event.key === " ") onChoose();
            }}
            aria-label="Choose a folder to organize"
          >
            <div className="drop-icon">
              <UploadIcon size={26} />
            </div>
            <div className="drop-text">
              <strong>{dragging ? "Drop it — Sift has it" : "Drop a folder anywhere"}</strong>
              <span>or choose one from your computer</span>
            </div>
            <button
              className="button primary"
              onClick={(event) => {
                event.stopPropagation();
                onChoose();
              }}
            >
              <FolderOpenIcon size={17} />
              Choose folder
            </button>
          </div>

          <div className="hero-meta">
            <span>
              <ShieldIcon size={14} /> {local ? "Runs on your machine" : "Uses your cloud key"}
            </span>
            <span className="dot-sep" />
            <span>Photos, PDFs, text, audio, video</span>
            <span className="dot-sep" />
            <span>Undo anytime</span>
          </div>

          <button className="link-button" onClick={onSettings}>
            <SparklesIcon size={15} />
            {setupLabel}
            <ArrowRightIcon size={14} />
          </button>
        </div>

        <div className="hero-preview" aria-hidden="true">
          <div className="preview-window">
            <div className="preview-window-bar">
              <span className="window-dots">
                <i />
                <i />
                <i />
              </span>
              <span className="preview-window-title">Downloads · 3 of 47</span>
            </div>
            <div className="preview-rows">
              {SAMPLE_ROWS.map((row, index) => (
                <div className="sample-row" key={row.old} style={{ animationDelay: `${index * 90}ms` }}>
                  <div
                    className={`sample-thumb ${row.kind}`}
                    style={row.gradient ? { backgroundImage: row.gradient } : undefined}
                  >
                    {row.kind === "audio" ? <MusicIcon size={17} /> : null}
                    {row.kind === "doc" ? <span className="sample-pdf">PDF</span> : null}
                    {row.kind === "image" ? <ImageIcon size={15} /> : null}
                  </div>
                  <div className="sample-names">
                    <span className="sample-old">{row.old}</span>
                    <span className="sample-new">{row.next}</span>
                  </div>
                  <span className={`category-chip cat-${row.category.toLowerCase()}`}>
                    {row.category}
                  </span>
                </div>
              ))}
            </div>
            <div className="preview-foot">
              <span className="preview-check">✓</span>
              <span>Every change is a preview. Nothing has moved.</span>
            </div>
          </div>
          <div className="preview-glow" />
        </div>
      </section>

      {recentFolders.length > 0 && (
        <section className="recent">
          <div className="section-label">Pick up where you left off</div>
          <div className="recent-list">
            {recentFolders.slice(0, 5).map((path) => (
              <button className="recent-item" key={path} onClick={() => onRecent(path)} title={path}>
                <span className="recent-icon">
                  <FolderOpenIcon size={17} />
                </span>
                <span className="recent-text">
                  <strong>{folderName(path)}</strong>
                  <span>{path}</span>
                </span>
                <ArrowRightIcon size={15} />
              </button>
            ))}
          </div>
        </section>
      )}

      <section className="features">
        <article className="feature-card">
          <span className="feature-icon coral">
            <ImageIcon size={19} />
          </span>
          <h3>Sees the picture</h3>
          <p>
            A local vision model describes what is actually in a photo, then names it:
            <span className="mono"> clouds_over_lake_sunset.jpg</span>.
          </p>
        </article>
        <article className="feature-card">
          <span className="feature-icon teal">
            <FolderOpenIcon size={19} />
          </span>
          <h3>Reads the fine print</h3>
          <p>
            PDFs, text and office documents are read for meaning. Music and video tags
            become neat names like{" "}
            <span className="mono">2024_Artist_Album_Title.mp3</span>.
          </p>
        </article>
        <article className="feature-card">
          <span className="feature-icon amber">
            <LockIcon size={19} />
          </span>
          <h3>Moves nothing without you</h3>
          <p>
            Edit a name, change a category, or skip a file. Strict offline mode keeps every
            byte on this machine, and every batch can be undone.
          </p>
        </article>
      </section>

      <footer className="welcome-foot">
        <ShieldIcon size={14} />
        No telemetry, no analytics, no uploads unless you explicitly configure a cloud model.
        <span className="dot-sep" />
        Your choices stay in a local database.
      </footer>
    </main>
  );
}

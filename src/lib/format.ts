import type { FileKind, Metadata, NamingStyle, Row } from "../types";

export const BASE_CATEGORIES = [
  "Photos",
  "Nature",
  "Travel",
  "People",
  "Screenshots",
  "Scans",
  "Receipts",
  "Finance",
  "Contracts",
  "Work",
  "Notes",
  "Career",
  "Education",
  "Books",
  "Manuals",
  "Music",
  "Podcasts",
  "Audiobooks",
  "Videos",
  "Clips",
  "Other",
];

export const NAMING_STYLES: { id: NamingStyle; label: string; sample: string; hint: string }[] = [
  { id: "snake", label: "snake_case", sample: "clouds_over_lake_sunset", hint: "Great for scripts and cross-platform sync" },
  { id: "kebab", label: "kebab-case", sample: "clouds-over-lake-sunset", hint: "Web-friendly and easy to read" },
  { id: "title", label: "Title Case", sample: "Clouds Over Lake Sunset", hint: "Most readable in file managers" },
  { id: "lower", label: "lowercase words", sample: "clouds over lake sunset", hint: "Simple and searchable" },
];

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value >= 10 ? value.toFixed(0) : value.toFixed(1)} ${units[unit]}`;
}

export function formatDate(ms: number): string {
  if (!ms) return "—";
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return "—";
  return new Intl.DateTimeFormat("en-GB", {
    day: "2-digit",
    month: "short",
    year: "numeric",
  }).format(date);
}

export function formatDateTime(ms: number): string {
  if (!ms) return "—";
  const date = new Date(ms);
  return new Intl.DateTimeFormat("en-GB", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

export function relativeTime(iso: string): string {
  const then = new Date(iso).getTime();
  if (Number.isNaN(then)) return "";
  const diff = Date.now() - then;
  const mins = Math.round(diff / 60_000);
  if (mins < 1) return "just now";
  if (mins < 60) return `${mins}m ago`;
  const hours = Math.round(mins / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.round(hours / 24);
  if (days < 30) return `${days}d ago`;
  return formatDate(then);
}

export function formatDuration(seconds: number | null | undefined): string {
  if (!seconds || seconds <= 0) return "";
  const total = Math.round(seconds);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return `${h}h ${m}m`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

export function kindLabel(kind: FileKind): string {
  switch (kind) {
    case "image":
      return "Photo";
    case "pdf":
      return "PDF";
    case "text":
      return "Text";
    case "document":
      return "Document";
    case "audio":
      return "Audio";
    case "video":
      return "Video";
    default:
      return "File";
  }
}

export function kindPlural(kind: FileKind): string {
  switch (kind) {
    case "image":
      return "Photos";
    case "pdf":
      return "PDFs";
    case "text":
      return "Text files";
    case "document":
      return "Documents";
    case "audio":
      return "Audio";
    case "video":
      return "Videos";
    default:
      return "Other";
  }
}

export function plural(count: number, singular: string, pluralForm?: string): string {
  return `${count} ${count === 1 ? singular : pluralForm ?? `${singular}s`}`;
}

export function folderName(path: string): string {
  const clean = path.replace(/[\\/]+$/, "");
  const parts = clean.split(/[\\/]/);
  return parts[parts.length - 1] || clean;
}

export function parentPath(path: string): string {
  const clean = path.replace(/[\\/]+$/, "");
  const idx = Math.max(clean.lastIndexOf("/"), clean.lastIndexOf("\\"));
  return idx > 0 ? clean.slice(0, idx) : "";
}

export function dirnameRelative(relPath: string): string {
  const clean = relPath.replace(/\\/g, "/");
  const idx = clean.lastIndexOf("/");
  return idx >= 0 ? clean.slice(0, idx) : "";
}

export function extensionOf(name: string): string {
  const idx = name.lastIndexOf(".");
  return idx > 0 ? name.slice(idx + 1).toLowerCase() : "";
}

export function stripExtension(name: string): string {
  const idx = name.lastIndexOf(".");
  return idx > 0 ? name.slice(0, idx) : name;
}

/** Mirrors the Rust slugifier closely enough for live previews. */
export function slugify(input: string, style: NamingStyle): string {
  const prepared = input
    .replace(/['’‘]/g, "")
    .replace(/&/g, " and ")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
  const words = prepared
    .split(/[^a-zA-Z0-9]+/)
    .map((word) => word.toLowerCase())
    .filter(Boolean)
    .slice(0, 12);
  if (words.length === 0) return "untitled";
  let joined: string;
  switch (style) {
    case "kebab":
      joined = words.join("-");
      break;
    case "title":
      joined = words
        .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
        .join(" ");
      break;
    case "lower":
      joined = words.join(" ");
      break;
    default:
      joined = words.join("_");
  }
  if (joined.length <= 110) return joined;
  const cut = joined.slice(0, 110);
  const boundary = Math.max(cut.lastIndexOf("_"), cut.lastIndexOf("-"), cut.lastIndexOf(" "));
  return (boundary > 55 ? cut.slice(0, boundary) : cut).replace(/[_\-\s]+$/, "");
}

export function sanitizeStem(input: string): string {
  const cleaned = input
    .replace(/[\\/:*?"<>|]/g, "_")
    .replace(/[\u0000-\u001f]/g, "")
    .replace(/_{2,}/g, "_")
    .replace(/\s{2,}/g, " ")
    .trim()
    .replace(/^[.\-_\s]+|[.\-_\s]+$/g, "");
  if (!cleaned || cleaned === "." || cleaned === "..") return "untitled";
  return cleaned.slice(0, 110);
}

export function withExtension(stem: string, ext: string): string {
  const cleanExt = ext.replace(/^\./, "").toLowerCase();
  if (!cleanExt) return stem;
  const lower = stem.toLowerCase();
  if (lower.endsWith(`.${cleanExt}`)) return stem;
  return `${stem}.${cleanExt}`;
}

export function yearOf(meta: Metadata): number | null {
  if (meta.year && meta.year >= 1900 && meta.year <= 2100) return meta.year;
  if (meta.takenAt) {
    const year = Number.parseInt(meta.takenAt.slice(0, 4), 10);
    if (year >= 1900 && year <= 2100) return year;
  }
  return null;
}

export function previewRelativePath(row: Row, naming: { organize: boolean; includeYear: boolean }): string {
  const stem = sanitizeStem(row.stem || "untitled");
  const filename = withExtension(stem, row.file.ext);
  if (!naming.organize) {
    const dir = dirnameRelative(row.file.relPath);
    return dir ? `${dir}/${filename}` : filename;
  }
  const category = sanitizeStem(row.category || "Other");
  const year = yearOf(row.file.metadata);
  const parts = [category];
  if (naming.includeYear && year) parts.push(String(year));
  parts.push(filename);
  return parts.join("/");
}

export function previewFolder(row: Row, naming: { organize: boolean; includeYear: boolean }): string {
  const path = previewRelativePath(row, naming);
  const idx = path.lastIndexOf("/");
  return idx >= 0 ? path.slice(0, idx) : "";
}

export function confidenceLabel(confidence: number): string {
  if (confidence >= 0.75) return "High";
  if (confidence >= 0.5) return "Medium";
  return "Low";
}

export function confidenceTone(confidence: number): "high" | "medium" | "low" {
  if (confidence >= 0.75) return "high";
  if (confidence >= 0.5) return "medium";
  return "low";
}

export function categoryHue(category: string): number {
  let hash = 0;
  for (let i = 0; i < category.length; i += 1) {
    hash = (hash * 31 + category.charCodeAt(i)) >>> 0;
  }
  return hash % 360;
}

export function audioTemplatePreview(
  template: string,
  meta: Metadata,
  style: NamingStyle = "snake",
): string {
  const year = yearOf(meta);
  const tag = (value: string) => {
    const clean = sanitizeStem(value);
    if (style === "snake") return clean.replace(/\s+/g, "_");
    if (style === "kebab") return clean.replace(/\s+/g, "-");
    return clean;
  };
  const values: Record<string, string> = {
    "{year}": year ? String(year) : "",
    "{artist}": tag(meta.artist ?? ""),
    "{album}": tag(meta.album ?? ""),
    "{title}": tag(meta.title ?? ""),
    "{track}": meta.track ? String(meta.track).padStart(2, "0") : "",
  };
  let out = template;
  for (const [token, value] of Object.entries(values)) {
    out = out.split(token).join(value);
  }
  out = out.replace(/_{2,}/g, "_").replace(/-{2,}/g, "-").replace(/\s{2,}/g, " ");
  out = out.replace(/^[_\-\s.]+|[_\-\s.]+$/g, "");
  return out || "artist_album_title";
}

export function shortPath(path: string, max = 52): string {
  if (path.length <= max) return path;
  const keep = Math.floor((max - 1) / 2);
  return `${path.slice(0, keep)}…${path.slice(-keep)}`;
}

export function providerLabel(kind: string): string {
  switch (kind) {
    case "ollama":
      return "Ollama";
    case "llamacpp":
      return "llama.cpp";
    case "mistral":
      return "Mistral";
    case "openai":
      return "OpenAI";
    case "gemini":
      return "Gemini";
    default:
      return "Offline rules";
  }
}

export function isLocalProvider(kind: string, baseUrl: string): boolean {
  if (kind === "heuristic") return true;
  if (["mistral", "openai", "gemini"].includes(kind)) return false;
  try {
    const url = new URL(baseUrl);
    return ["localhost", "127.0.0.1", "::1", "[::1]"].includes(url.hostname) || url.hostname.startsWith("127.");
  } catch {
    return true;
  }
}

export function fromSnapshotDate(value: string | null | undefined): string {
  if (!value) return "";
  return value.replace("T", " ").replace("Z", "").slice(0, 16);
}

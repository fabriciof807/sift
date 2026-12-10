import type { ProviderSettings } from "../types";
import { isLocalProvider, providerLabel } from "../lib/format";
import {
  GearIcon,
  LogoMark,
  MoonIcon,
  ShieldIcon,
  SunIcon,
} from "./Icons";

interface Props {
  view: "welcome" | "review" | "done";
  folderName?: string;
  provider: ProviderSettings;
  offlineOnly: boolean;
  memoryDecisions: number;
  theme: "light" | "dark";
  onHome: () => void;
  onSettings: () => void;
  onToggleTheme: () => void;
}

export function Header({
  view,
  folderName,
  provider,
  offlineOnly,
  memoryDecisions,
  theme,
  onHome,
  onSettings,
  onToggleTheme,
}: Props) {
  const cloud = !isLocalProvider(provider.kind, provider.baseUrl);
  const local = !cloud;
  const providerText =
    provider.kind === "heuristic"
      ? "Offline rules"
      : `${providerLabel(provider.kind)}${provider.model ? ` · ${provider.model}` : ""}`;

  return (
    <header className="app-header">
      <button className="brand" onClick={onHome} title="Sift home" aria-label="Sift home">
        <LogoMark size={30} />
        <span className="brand-name">Sift</span>
      </button>

      {view !== "welcome" && folderName && (
        <div className="header-folder" title={folderName}>
          <span className="header-folder-dot" />
          <span className="header-folder-name">{folderName}</span>
        </div>
      )}

      <div className="header-spacer" />

      {memoryDecisions > 0 && (
        <span className="header-memory" title={`${memoryDecisions} accepted choices remembered`}>
          {memoryDecisions} learned
        </span>
      )}

      <button
        className={`pill provider-pill ${cloud ? "is-cloud" : "is-local"}`}
        onClick={onSettings}
        title="Change the model Sift uses"
      >
        <span className={`status-dot ${cloud ? "cloud" : "local"}`} />
        <span className="provider-pill-label">{providerText}</span>
      </button>

      <span
        className={`pill privacy-pill ${local ? "is-local" : "is-cloud"}`}
        title={
          local
            ? "Files and metadata stay on this machine."
            : "The text and images Sift reads are sent to your configured cloud model."
        }
      >
        <ShieldIcon size={14} />
        {local ? (offlineOnly ? "On-device" : "Local") : "Cloud"}
      </span>

      <button
        className="icon-button"
        onClick={onToggleTheme}
        title={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
        aria-label="Toggle theme"
      >
        {theme === "dark" ? <SunIcon size={18} /> : <MoonIcon size={18} />}
      </button>

      <button
        className="icon-button"
        onClick={onSettings}
        title="Settings"
        aria-label="Settings"
      >
        <GearIcon size={19} />
      </button>
    </header>
  );
}

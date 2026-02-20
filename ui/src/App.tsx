import { useState, useEffect, useCallback } from "react";
import { usePersistedState } from "./hooks/usePersistedState";
import { getHomeClaudePath, scanClaudeFolder } from "./hooks/useTauri";
import { SessionsTab } from "./components/SessionsTab";
import { SkillsTab } from "./components/SkillsTab";
import { PlansTab } from "./components/PlansTab";
import { HooksTab } from "./components/HooksTab";
import { CommandsTab } from "./components/CommandsTab";
import { ThemeSelector } from "./components/ThemeSelector";
import { ZoomControls } from "./components/ZoomControls";
import { FolderSelector } from "./components/FolderSelector";
import type { TabType, ThemeName, ClaudeFolder } from "./types";

const TABS: { id: TabType; label: string }[] = [
  { id: "sessions", label: "Sessions" },
  { id: "skills", label: "Skills" },
  { id: "plans", label: "Plans" },
  { id: "hooks", label: "Hooks" },
  { id: "commands", label: "Commands" },
];

export default function App() {
  const [theme, setTheme] = usePersistedState<ThemeName>("ccv-theme", "github-dark");
  const [zoom, setZoom] = usePersistedState<number>("ccv-zoom", 100);
  const [activeTab, setActiveTab] = usePersistedState<TabType>("ccv-tab", "sessions");
  const [claudePath, setClaudePath] = usePersistedState<string>("ccv-claude-path", "");
  const [folderInfo, setFolderInfo] = useState<ClaudeFolder | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadFolder = useCallback(async (path: string) => {
    try {
      setError(null);
      const info = await scanClaudeFolder(path);
      setFolderInfo(info);
      setClaudePath(path);
    } catch (e) {
      setError(String(e));
      setFolderInfo(null);
    }
  }, [setClaudePath]);

  useEffect(() => {
    async function init() {
      if (claudePath) {
        loadFolder(claudePath);
      } else {
        try {
          const homePath = await getHomeClaudePath();
          loadFolder(homePath);
        } catch (e) {
          setError(String(e));
        }
      }
    }
    init();
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  const effectivePath = folderInfo?.path || claudePath;

  return (
    <div
      className="h-screen flex flex-col overflow-hidden"
      style={{
        fontSize: `${zoom}%`,
        backgroundColor: "var(--bg-primary)",
        color: "var(--text-primary)",
      }}
    >
      {/* Top Bar */}
      <div
        className="flex items-center gap-2 px-3 py-1.5 border-b shrink-0"
        style={{
          backgroundColor: "var(--bg-secondary)",
          borderColor: "var(--border)",
        }}
      >
        {/* Tabs */}
        <div className="flex gap-0.5">
          {TABS.map((tab) => (
            <button
              key={tab.id}
              onClick={() => setActiveTab(tab.id)}
              className="px-3 py-1.5 text-xs font-medium rounded-t cursor-pointer"
              style={{
                backgroundColor:
                  activeTab === tab.id
                    ? "var(--tab-active-bg)"
                    : "var(--tab-bg)",
                color:
                  activeTab === tab.id
                    ? "var(--text-primary)"
                    : "var(--text-secondary)",
                borderBottom:
                  activeTab === tab.id
                    ? "2px solid var(--accent)"
                    : "2px solid transparent",
              }}
            >
              {tab.label}
            </button>
          ))}
        </div>

        <div className="flex-1" />

        {/* Right side controls */}
        <FolderSelector
          currentPath={effectivePath}
          onSelect={loadFolder}
        />
        <ZoomControls zoom={zoom} onZoomChange={setZoom} />
        <ThemeSelector theme={theme} onThemeChange={setTheme} />
      </div>

      {/* Error display */}
      {error && (
        <div
          className="px-4 py-2 text-xs shrink-0"
          style={{ backgroundColor: "#5c1a1a", color: "#ff8080" }}
        >
          {error}
        </div>
      )}

      {/* Main content */}
      <div className="flex-1 overflow-hidden">
        {activeTab === "sessions" && <SessionsTab claudePath={effectivePath} />}
        {activeTab === "skills" && <SkillsTab claudePath={effectivePath} />}
        {activeTab === "plans" && <PlansTab claudePath={effectivePath} />}
        {activeTab === "hooks" && <HooksTab claudePath={effectivePath} />}
        {activeTab === "commands" && <CommandsTab claudePath={effectivePath} />}
      </div>
    </div>
  );
}

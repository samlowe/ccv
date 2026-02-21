import { useState, useEffect, useCallback, useRef } from "react";
import { usePersistedState } from "./hooks/usePersistedState";
import { getHomeClaudePath, scanClaudeFolder } from "./hooks/useTauri";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PhysicalSize } from "@tauri-apps/api/dpi";
import { SessionsTab } from "./components/SessionsTab";
import { SkillsTab } from "./components/SkillsTab";
import { PlansTab } from "./components/PlansTab";
import { HooksTab } from "./components/HooksTab";
import { CommandsTab } from "./components/CommandsTab";
import { ThemeSelector } from "./components/ThemeSelector";
import { ZoomControls } from "./components/ZoomControls";
import { FolderSelector } from "./components/FolderSelector";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@/components/ui/tabs";
import type { TabType, ThemeName, ClaudeFolder } from "./types";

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

  // Apply zoom to the html element so all rem-based sizes scale
  useEffect(() => {
    document.documentElement.style.fontSize = `${zoom}%`;
    return () => {
      document.documentElement.style.fontSize = "";
    };
  }, [zoom]);

  // Persist window size across restarts
  const saveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    const win = getCurrentWindow();

    // Restore saved size on startup
    try {
      const saved = localStorage.getItem("ccv-window-size");
      if (saved) {
        const { width, height } = JSON.parse(saved);
        if (width > 200 && height > 200) {
          win.setSize(new PhysicalSize(width, height)).catch(() => {});
        }
      }
    } catch {
      // ignore
    }

    // Listen for resize and save (debounced)
    const unlisten = win.onResized(({ payload: size }) => {
      if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
      saveTimerRef.current = setTimeout(() => {
        try {
          localStorage.setItem(
            "ccv-window-size",
            JSON.stringify({ width: size.width, height: size.height }),
          );
        } catch {
          // ignore
        }
      }, 500);
    });

    return () => {
      unlisten.then((fn) => fn());
      if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
    };
  }, []);

  const effectivePath = folderInfo?.path || claudePath;

  return (
    <div
      className="h-screen flex flex-col overflow-hidden"
      style={{
        backgroundColor: "var(--bg-primary)",
        color: "var(--text-primary)",
      }}
    >
      <Tabs
        value={activeTab}
        onValueChange={(v) => setActiveTab(v as TabType)}
        className="flex flex-col h-full"
      >
        {/* Top Bar */}
        <div
          className="flex items-center gap-2 px-3 py-1.5 border-b shrink-0"
          style={{
            backgroundColor: "var(--bg-secondary)",
            borderColor: "var(--border)",
          }}
        >
          <TabsList>
            <TabsTrigger value="sessions">Sessions</TabsTrigger>
            <TabsTrigger value="skills">Skills</TabsTrigger>
            <TabsTrigger value="plans">Plans</TabsTrigger>
            <TabsTrigger value="hooks">Hooks</TabsTrigger>
            <TabsTrigger value="commands">Commands</TabsTrigger>
          </TabsList>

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
            className="px-4 py-2 text-sm shrink-0"
            style={{ backgroundColor: "#5c1a1a", color: "#ff8080" }}
          >
            {error}
          </div>
        )}

        {/* Main content */}
        <TabsContent value="sessions" className="flex-1 overflow-hidden mt-0">
          <SessionsTab claudePath={effectivePath} />
        </TabsContent>
        <TabsContent value="skills" className="flex-1 overflow-hidden mt-0">
          <SkillsTab claudePath={effectivePath} />
        </TabsContent>
        <TabsContent value="plans" className="flex-1 overflow-hidden mt-0">
          <PlansTab claudePath={effectivePath} />
        </TabsContent>
        <TabsContent value="hooks" className="flex-1 overflow-hidden mt-0">
          <HooksTab claudePath={effectivePath} />
        </TabsContent>
        <TabsContent value="commands" className="flex-1 overflow-hidden mt-0">
          <CommandsTab claudePath={effectivePath} />
        </TabsContent>
      </Tabs>
    </div>
  );
}

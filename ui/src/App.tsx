import { Moon, Sun } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { PhysicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { CommandsTab } from "./components/CommandsTab";
import { FolderSelector } from "./components/FolderSelector";
import { HooksTab } from "./components/HooksTab";
import { PlansTab } from "./components/PlansTab";
import { SessionsTab } from "./components/SessionsTab";
import { SkillsTab } from "./components/SkillsTab";
import { ThemeSelector } from "./components/ThemeSelector";
import { ZoomControls } from "./components/ZoomControls";
import { usePersistedState } from "./hooks/usePersistedState";
import { getHomeClaudePath, scanClaudeFolder } from "./hooks/useTauri";
import type { ClaudeFolder, TabType, ThemeName } from "./types";

export default function App() {
  const [uiTheme, setUiTheme] = usePersistedState<"light" | "dark">(
    "ccv-ui-theme",
    "dark",
  );
  const [theme, setTheme] = usePersistedState<ThemeName>(
    "ccv-markdown-theme",
    "github-dark",
  );
  const [zoom, setZoom] = usePersistedState<number>("ccv-zoom", 100);
  const [activeTab, setActiveTab] = usePersistedState<TabType>(
    "ccv-tab",
    "sessions",
  );
  const [claudePath, setClaudePath] = usePersistedState<string>(
    "ccv-claude-path",
    "",
  );
  const [folderInfo, setFolderInfo] = useState<ClaudeFolder | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadFolder = useCallback(
    async (path: string) => {
      try {
        setError(null);
        const info = await scanClaudeFolder(path);
        setFolderInfo(info);
        setClaudePath(path);
      } catch (e) {
        setError(String(e));
        setFolderInfo(null);
      }
    },
    [setClaudePath],
  );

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
    document.documentElement.setAttribute("data-markdown-theme", theme);
  }, [theme]);

  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle("dark", uiTheme === "dark");
    root.style.colorScheme = uiTheme;
  }, [uiTheme]);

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
    <div className="h-screen flex flex-col overflow-hidden bg-background text-foreground font-sans">
      <Tabs
        value={activeTab}
        onValueChange={(v) => setActiveTab(v as TabType)}
        className="flex flex-col h-full"
      >
        {/* Top Bar */}
        <div className="flex items-center gap-3 px-3 py-2 border-b shrink-0 bg-card border-border">
          <TabsList className="h-10 p-1">
            <TabsTrigger value="sessions">Sessions</TabsTrigger>
            <TabsTrigger value="skills">Skills</TabsTrigger>
            <TabsTrigger value="plans">Plans</TabsTrigger>
            <TabsTrigger value="hooks">Hooks</TabsTrigger>
            <TabsTrigger value="commands">Commands</TabsTrigger>
          </TabsList>

          <div className="flex-1" />

          {/* Right side controls */}
          <FolderSelector currentPath={effectivePath} onSelect={loadFolder} />
          <ZoomControls zoom={zoom} onZoomChange={setZoom} />
          <Button
            variant="outline"
            size="sm"
            onClick={() => setUiTheme(uiTheme === "dark" ? "light" : "dark")}
            title={`Switch to ${uiTheme === "dark" ? "light" : "dark"} mode`}
            className="gap-1.5"
          >
            {uiTheme === "dark" ? (
              <Sun className="size-4" />
            ) : (
              <Moon className="size-4" />
            )}
          </Button>
          <ThemeSelector theme={theme} onThemeChange={setTheme} />
        </div>

        {/* Error display */}
        {error && <div className="px-4 py-2 text-sm shrink-0">{error}</div>}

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

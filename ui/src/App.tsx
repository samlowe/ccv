import { Info, Loader2, Moon, Sun, X } from "lucide-react";
import { useCallback, useDeferredValue, useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";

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
  const [uiTheme, setUiTheme] = usePersistedState<"light" | "dark">("ccv-ui-theme", "dark");
  const [theme, setTheme] = usePersistedState<ThemeName>("ccv-markdown-theme", "github-dark");
  const [zoom, setZoom] = usePersistedState<number>("ccv-zoom", 100);
  const [activeTab, setActiveTab] = usePersistedState<TabType>("ccv-tab", "sessions");
  const [claudePath, setClaudePath] = usePersistedState<string>("ccv-claude-path", "");
  const [recentPaths, setRecentPaths] = usePersistedState<string[]>("ccv-recent-paths", []);
  const [folderInfo, setFolderInfo] = useState<ClaudeFolder | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);

  const loadFolder = useCallback(
    async (path: string) => {
      try {
        setError(null);
        const info = await scanClaudeFolder(path);
        setFolderInfo(info);
        setClaudePath(path);
        setRecentPaths((prev) => {
          const deduped = [path, ...prev.filter((p) => p !== path)];
          return deduped.slice(0, 20);
        });
      } catch (e) {
        setError(String(e));
        setFolderInfo(null);
      }
    },
    [setClaudePath, setRecentPaths]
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

  const effectivePath = folderInfo?.path || claudePath;
  const deferredTab = useDeferredValue(activeTab);
  const handleTabChange = (tab: string) => {
    setActiveTab(tab as TabType);
  };
  const isTabPending = (tab: TabType) => tab === activeTab && deferredTab !== activeTab;
  const renderTabLoading = (label: string) => (
    <div className="flex h-full items-center justify-center gap-2 text-sm text-muted-foreground">
      <Loader2 className="size-4 animate-spin" />
      <span>{label}</span>
    </div>
  );

  return (
    <div className="h-screen flex flex-col overflow-hidden bg-background text-foreground font-sans">
      <Tabs value={activeTab} onValueChange={handleTabChange} className="flex flex-col h-full">
        {/* Top Bar */}
        <div className="flex items-center gap-3 px-3 py-2 border-b shrink-0 bg-card border-border">
          <TabsList variant="line">
            <TabsTrigger value="sessions">
              Sessions
              {isTabPending("sessions") && (
                <Loader2 className="size-3 animate-spin text-muted-foreground" />
              )}
            </TabsTrigger>
            <TabsTrigger value="skills">
              Skills
              {isTabPending("skills") && (
                <Loader2 className="size-3 animate-spin text-muted-foreground" />
              )}
            </TabsTrigger>
            <TabsTrigger value="plans">
              Plans
              {isTabPending("plans") && (
                <Loader2 className="size-3 animate-spin text-muted-foreground" />
              )}
            </TabsTrigger>
            <TabsTrigger value="hooks">
              Hooks
              {isTabPending("hooks") && (
                <Loader2 className="size-3 animate-spin text-muted-foreground" />
              )}
            </TabsTrigger>
            <TabsTrigger value="commands">
              Commands
              {isTabPending("commands") && (
                <Loader2 className="size-3 animate-spin text-muted-foreground" />
              )}
            </TabsTrigger>
          </TabsList>

          <div className="flex-1" />

          {/* Right side controls */}
          <FolderSelector
            currentPath={effectivePath}
            recentPaths={recentPaths}
            onSelect={loadFolder}
          />
          <ZoomControls zoom={zoom} onZoomChange={setZoom} />
          <Button
            variant="outline"
            size="sm"
            onClick={() => setUiTheme(uiTheme === "dark" ? "light" : "dark")}
            title={`Switch to ${uiTheme === "dark" ? "light" : "dark"} mode`}
            className="gap-1.5"
          >
            {uiTheme === "dark" ? <Sun className="size-4" /> : <Moon className="size-4" />}
          </Button>
          <ThemeSelector theme={theme} onThemeChange={setTheme} />
          <Button
            variant="ghost"
            size="sm"
            onClick={() => setAboutOpen(true)}
            title="About"
            className="px-1.5"
          >
            <Info className="size-4" />
          </Button>
        </div>

        {/* Error display */}
        {error && <div className="px-4 py-2 text-sm shrink-0">{error}</div>}

        {/* Main content */}
        <TabsContent value="sessions" className="flex-1 overflow-hidden mt-0">
          {deferredTab === "sessions" ? (
            <SessionsTab claudePath={effectivePath} />
          ) : (
            renderTabLoading("Loading sessions...")
          )}
        </TabsContent>
        <TabsContent value="skills" className="flex-1 overflow-hidden mt-0">
          {deferredTab === "skills" ? (
            <SkillsTab claudePath={effectivePath} />
          ) : (
            renderTabLoading("Loading skills...")
          )}
        </TabsContent>
        <TabsContent value="plans" className="flex-1 overflow-hidden mt-0">
          {deferredTab === "plans" ? (
            <PlansTab claudePath={effectivePath} />
          ) : (
            renderTabLoading("Loading plans...")
          )}
        </TabsContent>
        <TabsContent value="hooks" className="flex-1 overflow-hidden mt-0">
          {deferredTab === "hooks" ? (
            <HooksTab claudePath={effectivePath} />
          ) : (
            renderTabLoading("Loading hooks...")
          )}
        </TabsContent>
        <TabsContent value="commands" className="flex-1 overflow-hidden mt-0">
          {deferredTab === "commands" ? (
            <CommandsTab claudePath={effectivePath} />
          ) : (
            renderTabLoading("Loading commands...")
          )}
        </TabsContent>
      </Tabs>

      {/* About modal */}
      {aboutOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
          onClick={() => setAboutOpen(false)}
        >
          <div
            className="relative rounded-lg border bg-card p-6 shadow-lg max-w-xs w-full text-center"
            onClick={(e) => e.stopPropagation()}
          >
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setAboutOpen(false)}
              className="absolute top-2 right-2 px-1.5"
            >
              <X className="size-4" />
            </Button>
            <img src="/app-icon.png" alt="CCV" className="size-48 mx-auto mb-3" />
            <h2 className="text-lg font-semibold">Claude Code Viewer</h2>
            <p className="text-sm text-muted-foreground mt-1">v0.2.6</p>
          </div>
        </div>
      )}
    </div>
  );
}

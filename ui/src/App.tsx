import { getVersion } from "@tauri-apps/api/app";
import { Info, Loader2, Moon, Sun, X } from "lucide-react";
import { useCallback, useDeferredValue, useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";

import { CommandsTab } from "./components/CommandsTab";
import { ConfigTab } from "./components/ConfigTab";
import { ErrorBanner } from "./components/ErrorBanner";
import { HooksTab } from "./components/HooksTab";
import { InstructionsTab } from "./components/InstructionsTab";
import { MemoriesTab } from "./components/MemoriesTab";
import { PlansTab } from "./components/PlansTab";
import { ProviderSelector } from "./components/ProviderSelector";
import { RulesTab } from "./components/RulesTab";
import { SessionsTab } from "./components/SessionsTab";
import { SkillsTab } from "./components/SkillsTab";
import { ThemeSelector } from "./components/ThemeSelector";
import { ZoomControls } from "./components/ZoomControls";
import { usePersistedState } from "./hooks/usePersistedState";
import { discoverProviders, scanProvider } from "./hooks/useTauri";
import type { ProviderId, ProviderInfo, TabType, ThemeName } from "./types";

export default function App() {
  const [uiTheme, setUiTheme] = usePersistedState<"light" | "dark">("ccv-ui-theme", "dark");
  const [theme, setTheme] = usePersistedState<ThemeName>("ccv-markdown-theme", "github-dark");
  const [zoom, setZoom] = usePersistedState<number>("ccv-zoom", 100);
  const [activeTab, setActiveTab] = usePersistedState<TabType>("ccv-tab", "sessions");
  const [selectedProviderId, setSelectedProviderId] = usePersistedState<ProviderId | "">(
    "ccv-provider",
    ""
  );
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [activeProvider, setActiveProvider] = useState<ProviderInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [appVersion, setAppVersion] = useState<string>("");

  useEffect(() => {
    getVersion()
      .then(setAppVersion)
      .catch(() => {});
  }, []);

  const selectProvider = useCallback(
    async (id: ProviderId) => {
      try {
        setError(null);
        const info = await scanProvider(id);
        setActiveProvider(info);
        setSelectedProviderId(id);

        // If current tab isn't available for this provider, switch to sessions
        if (!isTabAvailable(activeTab, info)) {
          setActiveTab("sessions");
        }
      } catch (e) {
        setError(String(e));
        setActiveProvider(null);
        setSelectedProviderId("");
      }
    },
    [activeTab, setSelectedProviderId, setActiveTab]
  );

  // Discover providers on startup
  useEffect(() => {
    async function init() {
      try {
        const discovered = await discoverProviders();
        setProviders(discovered);

        // Auto-select: use persisted provider if still available, otherwise first discovered
        const match = selectedProviderId
          ? discovered.find((p) => p.id === selectedProviderId)
          : null;
        const target = match ?? discovered[0];

        if (target) {
          selectProvider(target.id as ProviderId);
        }
      } catch (e) {
        setError(String(e));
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

  useEffect(() => {
    document.documentElement.style.fontSize = `${zoom}%`;
    return () => {
      document.documentElement.style.fontSize = "";
    };
  }, [zoom]);

  // Derive provider ID solely from activeProvider to prevent desync.
  // selectedProviderId is only used for persistence across restarts.
  const effectiveProviderId = activeProvider?.id ?? null;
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

  const caps = activeProvider?.capabilities;

  return (
    <div className="h-screen flex flex-col overflow-hidden bg-background text-foreground font-sans">
      <Tabs value={activeTab} onValueChange={handleTabChange} className="flex flex-col h-full">
        {/* Top Bar */}
        <div className="flex items-center gap-3 px-3 py-2 border-b shrink-0 bg-card border-border">
          <TabsList variant="line">
            {caps?.has_sessions && (
              <TabsTrigger value="sessions">
                Sessions
                {isTabPending("sessions") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
            {caps?.has_instructions && (
              <TabsTrigger value="instructions">
                Instructions
                {isTabPending("instructions") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
            {caps?.has_skills && (
              <TabsTrigger value="skills">
                Skills
                {isTabPending("skills") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
            {caps?.has_plans && (
              <TabsTrigger value="plans">
                Plans
                {isTabPending("plans") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
            {caps?.has_hooks && (
              <TabsTrigger value="hooks">
                Hooks
                {isTabPending("hooks") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
            {caps?.has_commands && (
              <TabsTrigger value="commands">
                Commands
                {isTabPending("commands") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
            {caps?.has_rules && (
              <TabsTrigger value="rules">
                Rules
                {isTabPending("rules") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
            {caps?.has_memories && (
              <TabsTrigger value="memories">
                Memories
                {isTabPending("memories") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
            {caps?.has_config && (
              <TabsTrigger value="config">
                Config
                {isTabPending("config") && (
                  <Loader2 className="size-3 animate-spin text-muted-foreground" />
                )}
              </TabsTrigger>
            )}
          </TabsList>

          <div className="flex-1" />

          {/* Provider selector */}
          <ProviderSelector
            providers={providers}
            selectedId={effectiveProviderId}
            onSelect={selectProvider}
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
        {error && <ErrorBanner message={error} />}

        {/* Main content */}
        {effectiveProviderId && (
          <>
            <TabsContent value="sessions" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "sessions" ? (
                <SessionsTab
                  providerId={effectiveProviderId}
                  hasSessionSearch={activeProvider?.capabilities.has_session_search ?? false}
                />
              ) : (
                renderTabLoading("Loading sessions...")
              )}
            </TabsContent>
            <TabsContent value="instructions" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "instructions" ? (
                <InstructionsTab providerId={effectiveProviderId} />
              ) : (
                renderTabLoading("Loading instructions...")
              )}
            </TabsContent>
            <TabsContent value="skills" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "skills" ? (
                <SkillsTab providerId={effectiveProviderId} />
              ) : (
                renderTabLoading("Loading skills...")
              )}
            </TabsContent>
            <TabsContent value="plans" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "plans" ? (
                <PlansTab providerId={effectiveProviderId} />
              ) : (
                renderTabLoading("Loading plans...")
              )}
            </TabsContent>
            <TabsContent value="hooks" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "hooks" ? (
                <HooksTab providerId={effectiveProviderId} />
              ) : (
                renderTabLoading("Loading hooks...")
              )}
            </TabsContent>
            <TabsContent value="commands" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "commands" ? (
                <CommandsTab providerId={effectiveProviderId} />
              ) : (
                renderTabLoading("Loading commands...")
              )}
            </TabsContent>
            <TabsContent value="rules" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "rules" ? (
                <RulesTab providerId={effectiveProviderId} />
              ) : (
                renderTabLoading("Loading rules...")
              )}
            </TabsContent>
            <TabsContent value="memories" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "memories" ? (
                <MemoriesTab providerId={effectiveProviderId} />
              ) : (
                renderTabLoading("Loading memories...")
              )}
            </TabsContent>
            <TabsContent value="config" className="flex-1 overflow-hidden mt-0">
              {deferredTab === "config" ? (
                <ConfigTab providerId={effectiveProviderId} />
              ) : (
                renderTabLoading("Loading config...")
              )}
            </TabsContent>
          </>
        )}

        {!effectiveProviderId && !error && (
          <div className="flex-1 flex items-center justify-center text-sm text-muted-foreground">
            No coding assistants detected. Install Claude Code, Codex CLI, or Cursor to get started.
          </div>
        )}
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
            <h2 className="text-lg font-semibold">Code Assistant Viewer</h2>
            <p className="text-sm text-muted-foreground mt-1">v{appVersion || "..."}</p>
            <p className="text-xs text-muted-foreground mt-2">
              Claude Code &middot; Codex CLI &middot; Cursor
            </p>
          </div>
        </div>
      )}
    </div>
  );
}

function isTabAvailable(tab: TabType, provider: ProviderInfo): boolean {
  const caps = provider.capabilities;
  switch (tab) {
    case "sessions":
      return caps.has_sessions;
    case "instructions":
      return caps.has_instructions;
    case "skills":
      return caps.has_skills;
    case "plans":
      return caps.has_plans;
    case "hooks":
      return caps.has_hooks;
    case "commands":
      return caps.has_commands;
    case "rules":
      return caps.has_rules;
    case "memories":
      return caps.has_memories;
    case "config":
      return caps.has_config;
    default:
      return false;
  }
}

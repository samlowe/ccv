import { useEffect, useMemo, useState } from "react";
import hljs from "highlight.js";

import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { listHooks, readFileContent } from "../hooks/useTauri";
import type { HookConfig, ProviderId } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { FileActions } from "./FileActions";
import { SearchFilter } from "./SearchFilter";

interface Props {
  providerId: ProviderId;
}

function hookMatchesFilter(hook: HookConfig, query: string): boolean {
  const lower = query.toLowerCase();
  return (
    hook.event.toLowerCase().includes(lower) ||
    hook.command.toLowerCase().includes(lower) ||
    hook.source.toLowerCase().includes(lower)
  );
}

function filterHooks(hooks: HookConfig[], filter: string): HookConfig[] {
  if (!filter.trim()) return hooks;
  return hooks.filter((h) => hookMatchesFilter(h, filter));
}

interface HookListItemProps {
  hook: HookConfig;
  isSelected: boolean;
  onSelect: () => void;
}

function HookListItem({ hook, isSelected, onSelect }: HookListItemProps) {
  const rowClass = isSelected ? "bg-accent border-primary" : "hover:bg-accent/50";

  return (
    <Card
      size="sm"
      role="button"
      tabIndex={0}
      onClick={onSelect}
      onKeyDown={(e) => e.key === "Enter" && onSelect()}
      className={`bg-accent/50 cursor-pointer transition-colors ${rowClass}`}
    >
      <CardHeader>
        <CardTitle>{hook.event}</CardTitle>
        <CardDescription className="text-xs truncate font-mono">{hook.command}</CardDescription>
      </CardHeader>
      <CardContent>
        <div className="flex items-center gap-2 text-xs text-muted-foreground">
          <Badge variant="secondary">{hook.hook_type}</Badge>
          {hook.matcher && <span className="truncate">matcher: {hook.matcher}</span>}
        </div>
      </CardContent>
    </Card>
  );
}

interface HookListBodyProps {
  loading: boolean;
  filtered: HookConfig[];
  selectedHook: HookConfig | null;
  onSelectHook: (hook: HookConfig) => void;
}

function HookListBody({ loading, filtered, selectedHook, onSelectHook }: HookListBodyProps) {
  if (loading) {
    return <div className="p-4 text-sm text-center text-muted-foreground">Loading hooks...</div>;
  }

  if (filtered.length === 0) {
    return <div className="p-4 text-sm text-center text-muted-foreground">No hooks found</div>;
  }

  return (
    <>
      {filtered.map((hook, idx) => (
        <HookListItem
          key={`${hook.event}-${idx}`}
          hook={hook}
          isSelected={selectedHook === hook}
          onSelect={() => onSelectHook(hook)}
        />
      ))}
    </>
  );
}

interface HookContentProps {
  hook: HookConfig;
  scriptContent: string | null;
}

function HookContent({ hook, scriptContent }: HookContentProps) {
  const highlightedScript = useMemo(() => {
    if (!scriptContent) return null;
    try {
      return hljs.highlightAuto(scriptContent).value;
    } catch {
      return null;
    }
  }, [scriptContent]);

  const highlightedHook = useMemo(() => {
    if (scriptContent) return null;
    try {
      return hljs.highlight(JSON.stringify(hook, null, 2), { language: "json" }).value;
    } catch {
      return null;
    }
  }, [hook, scriptContent]);

  if (scriptContent) {
    return (
      <pre
        className="text-xs font-mono p-4 rounded overflow-x-auto"
        style={{ backgroundColor: "var(--md-code-bg)", color: "var(--md-foreground)" }}
      >
        <code
          className="hljs"
          dangerouslySetInnerHTML={{ __html: highlightedScript ?? scriptContent }}
        />
      </pre>
    );
  }

  return (
    <div className="text-sm text-muted-foreground">
      <p className="mb-2">Hook configuration details:</p>
      <pre
        className="text-xs font-mono p-3 rounded"
        style={{ backgroundColor: "var(--md-code-bg)", color: "var(--md-foreground)" }}
      >
        <code
          className="hljs"
          dangerouslySetInnerHTML={{
            __html: highlightedHook ?? JSON.stringify(hook, null, 2),
          }}
        />
      </pre>
    </div>
  );
}

interface HookDetailPanelProps {
  hook: HookConfig | null;
  scriptContent: string | null;
}

function HookDetailPanel({ hook, scriptContent }: HookDetailPanelProps) {
  if (!hook) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select a hook to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b shrink-0 bg-card border-border">
        <div className="flex items-center gap-3">
          <span className="text-sm font-semibold text-foreground">{hook.event}</span>
          <Badge variant="secondary">{hook.hook_type}</Badge>
        </div>
        <div className="text-sm font-mono mt-1 text-muted-foreground">{hook.command}</div>
        {hook.matcher && (
          <div className="text-sm mt-1 text-muted-foreground">Matcher: {hook.matcher}</div>
        )}
        <div className="text-sm mt-1 text-muted-foreground">Source: {hook.source}</div>
      </div>
      <div className="flex-1 overflow-y-auto p-4 relative">
        <FileActions path={hook.source} />
        <HookContent hook={hook} scriptContent={scriptContent} />
      </div>
    </>
  );
}

function isFilePath(path: string | undefined): boolean {
  if (!path) return false;
  return path.startsWith("/") || path.startsWith("~");
}

export function HooksTab({ providerId }: Props) {
  const [hooks, setHooks] = useState<HookConfig[]>([]);
  const [selectedHook, setSelectedHook] = useState<HookConfig | null>(null);
  const [scriptContent, setScriptContent] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!providerId) return;
    setSelectedHook(null);
    setScriptContent(null);
    setFilter("");
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    setError(null);
    listHooks(providerId)
      .then((entries) => {
        if (cancelled) return;
        setHooks(entries);
      })
      .catch((e) => {
        if (cancelled) return;
        setHooks([]);
        setError(`Failed to load hooks: ${e}`);
      })
      .finally(() => {
        if (cancelled) return;
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [providerId]);

  const filtered = useMemo(() => filterHooks(hooks, filter), [hooks, filter]);

  const handleSelectHook = async (hook: HookConfig) => {
    setSelectedHook(hook);
    setScriptContent(null);

    if (isFilePath(hook.command)) {
      try {
        const content = await readFileContent(hook.command);
        setScriptContent(content);
      } catch {
        setScriptContent(null);
      }
    }
  };

  return (
    <div className="flex flex-col h-full">
      {error && <ErrorBanner message={error} />}
      <div className="flex flex-1 overflow-hidden">
        <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
          <SearchFilter
            value={filter}
            onChange={setFilter}
            placeholder="Filter hooks..."
            resultCount={filtered.length}
          />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            <HookListBody
              loading={loading}
              filtered={filtered}
              selectedHook={selectedHook}
              onSelectHook={handleSelectHook}
            />
          </div>
        </div>

        <div className="flex-1 overflow-hidden flex flex-col">
          <HookDetailPanel hook={selectedHook} scriptContent={scriptContent} />
        </div>
      </div>
    </div>
  );
}

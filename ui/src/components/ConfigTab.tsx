import hljs from "highlight.js";
import { useEffect, useMemo, useState } from "react";

import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { FileActions } from "./FileActions";

import { listConfigs, readConfig } from "../hooks/useTauri";
import type { ConfigEntry, ProviderId } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { ALL_SOURCES, SourceFilter } from "./SourceFilter";

interface Props {
  providerId: ProviderId;
}

function detectLanguage(providerId: ProviderId): string {
  switch (providerId) {
    case "codex":
      return "toml";
    default:
      return "json";
  }
}

function formatContent(content: string, language: string): string {
  if (language === "json") {
    try {
      return JSON.stringify(JSON.parse(content), null, 2);
    } catch {
      return content;
    }
  }
  return content;
}

function ConfigDetailPanel({ entry, language }: { entry: ConfigEntry | null; language: string }) {
  const formatted = entry ? formatContent(entry.content, entry.language || language) : "";
  const lang = entry?.language || language;

  const highlighted = useMemo(() => {
    if (!formatted) return null;
    try {
      return hljs.highlight(formatted, { language: lang }).value;
    } catch {
      return null;
    }
  }, [formatted, lang]);

  if (!entry) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select a config file to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
        <span className="text-sm font-semibold text-foreground">{entry.name}</span>
        <span className="text-sm font-mono truncate text-muted-foreground" title={entry.path}>
          {entry.path}
        </span>
      </div>
      <div className="flex-1 overflow-y-auto p-4 relative">
        <FileActions path={entry.path} />
        <pre
          className="text-xs font-mono p-4 rounded overflow-x-auto"
          style={{ backgroundColor: "var(--md-code-bg)", color: "var(--md-foreground)" }}
        >
          <code className="hljs" dangerouslySetInnerHTML={{ __html: highlighted ?? formatted }} />
        </pre>
      </div>
    </>
  );
}

export function ConfigTab({ providerId }: Props) {
  const [configs, setConfigs] = useState<ConfigEntry[]>([]);
  const [selected, setSelected] = useState<ConfigEntry | null>(null);
  const [projectFilter, setProjectFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const language = detectLanguage(providerId);

  useEffect(() => {
    if (!providerId) return;
    setSelected(null);
    setProjectFilter("");
    setLoading(true);
    setError(null);

    listConfigs(providerId)
      .then((entries) => {
        if (entries.length > 0) {
          setConfigs(entries);
          setSelected(entries[0]);
        } else {
          // Fallback to read_config for providers that don't implement list_configs
          readConfig(providerId).then((content) => {
            if (content && content !== "{}" && content.trim()) {
              const entry: ConfigEntry = {
                name: providerId === "codex" ? "config.toml" : "settings.json",
                path: "",
                project: "",
                content,
                language,
              };
              setConfigs([entry]);
              setSelected(entry);
            } else {
              setConfigs([]);
            }
          });
        }
      })
      .catch((e) => {
        setConfigs([]);
        setError(`Failed to load config: ${e}`);
      })
      .finally(() => setLoading(false));
  }, [providerId, language]);

  const projects = useMemo(
    () => [...new Set(configs.map((c) => c.project).filter((p) => p !== ""))].sort(),
    [configs]
  );

  const filtered = useMemo(() => {
    return projectFilter === ALL_SOURCES
      ? configs
      : projectFilter
        ? configs.filter((c) => c.project === projectFilter)
        : configs.filter((c) => c.project === "");
  }, [configs, projectFilter]);

  if (loading) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Loading config...
      </div>
    );
  }

  if (configs.length === 0 && !error) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        No configuration found
      </div>
    );
  }

  return (
    <div className="flex flex-col h-full">
      {error && <ErrorBanner message={error} />}
      <div className="flex flex-1 overflow-hidden">
        <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
          <SourceFilter projects={projects} value={projectFilter} onChange={setProjectFilter} />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            {filtered.map((entry) => (
              <Card
                key={entry.path || entry.name}
                size="sm"
                role="button"
                tabIndex={0}
                onClick={() => setSelected(entry)}
                onKeyDown={(e) => e.key === "Enter" && setSelected(entry)}
                className={`bg-accent/50 cursor-pointer transition-colors ${
                  selected?.path === entry.path ? "bg-accent border-primary" : "hover:bg-accent/50"
                }`}
              >
                <CardHeader>
                  <CardTitle>{entry.name}</CardTitle>
                </CardHeader>
                <CardContent>
                  <p className="text-xs text-muted-foreground truncate">{entry.path}</p>
                </CardContent>
              </Card>
            ))}
          </div>
        </div>
        <div className="flex-1 overflow-hidden flex flex-col">
          <ConfigDetailPanel entry={selected} language={language} />
        </div>
      </div>
    </div>
  );
}

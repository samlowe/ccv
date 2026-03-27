import { useEffect, useMemo, useState } from "react";

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { listCommands } from "../hooks/useTauri";
import type { CommandEntry, ProviderId } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { FileActions } from "./FileActions";
import { MarkdownViewer } from "./MarkdownViewer";
import { SearchFilter } from "./SearchFilter";
import { ALL_SOURCES, SourceFilter } from "./SourceFilter";

interface Props {
  providerId: ProviderId;
}

function commandMatchesFilter(cmd: CommandEntry, query: string): boolean {
  const lower = query.toLowerCase();
  return (
    cmd.name.toLowerCase().includes(lower) ||
    (cmd.description?.toLowerCase().includes(lower) ?? false) ||
    cmd.content.toLowerCase().includes(lower)
  );
}

function filterCommands(commands: CommandEntry[], filter: string): CommandEntry[] {
  if (!filter.trim()) return commands;
  return commands.filter((c) => commandMatchesFilter(c, filter));
}

interface CommandListItemProps {
  command: CommandEntry;
  isSelected: boolean;
  onSelect: () => void;
}

function CommandListItem({ command, isSelected, onSelect }: CommandListItemProps) {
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
        <CardTitle className="font-mono text-primary">/{command.name}</CardTitle>
        {command.description && (
          <CardDescription className="text-xs truncate">{command.description}</CardDescription>
        )}
      </CardHeader>
      <CardContent>
        <p className="text-xs text-muted-foreground truncate">{command.path}</p>
      </CardContent>
    </Card>
  );
}

interface CommandListBodyProps {
  loading: boolean;
  filtered: CommandEntry[];
  selectedCommand: CommandEntry | null;
  onSelectCommand: (cmd: CommandEntry) => void;
}

function CommandListBody({
  loading,
  filtered,
  selectedCommand,
  onSelectCommand,
}: CommandListBodyProps) {
  if (loading) {
    return <div className="p-4 text-sm text-center text-muted-foreground">Loading commands...</div>;
  }

  if (filtered.length === 0) {
    return <div className="p-4 text-sm text-center text-muted-foreground">No commands found</div>;
  }

  return (
    <>
      {filtered.map((cmd) => (
        <CommandListItem
          key={cmd.path}
          command={cmd}
          isSelected={selectedCommand?.path === cmd.path}
          onSelect={() => onSelectCommand(cmd)}
        />
      ))}
    </>
  );
}

function CommandDetailPanel({ command }: { command: CommandEntry | null }) {
  if (!command) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select a command to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
        <span className="text-sm font-semibold font-mono text-primary">/{command.name}</span>
        <span className="text-sm font-mono truncate text-muted-foreground" title={command.path}>
          {command.path}
        </span>
      </div>
      <div className="flex-1 overflow-y-auto relative">
        <FileActions path={command.path} showOpen />
        <MarkdownViewer content={command.content} />
      </div>
    </>
  );
}

export function CommandsTab({ providerId }: Props) {
  const [commands, setCommands] = useState<CommandEntry[]>([]);
  const [selectedCommand, setSelectedCommand] = useState<CommandEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [projectFilter, setProjectFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!providerId) return;
    setSelectedCommand(null);
    setFilter("");
    setProjectFilter("");
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    setError(null);
    listCommands(providerId)
      .then((entries) => {
        if (cancelled) return;
        setCommands(entries);
      })
      .catch((e) => {
        if (cancelled) return;
        setCommands([]);
        setError(`Failed to load commands: ${e}`);
      })
      .finally(() => {
        if (cancelled) return;
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [providerId]);

  const projects = useMemo(
    () => [...new Set(commands.map((c) => c.project).filter((p) => p !== ""))].sort(),
    [commands]
  );

  const filtered = useMemo(() => {
    let list =
      projectFilter === ALL_SOURCES
        ? commands
        : projectFilter
          ? commands.filter((c) => c.project === projectFilter)
          : commands.filter((c) => c.project === "");
    return filterCommands(list, filter);
  }, [commands, filter, projectFilter]);

  return (
    <div className="flex flex-col h-full">
      {error && <ErrorBanner message={error} />}
      <div className="flex flex-1 overflow-hidden">
        <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
          <SearchFilter
            value={filter}
            onChange={setFilter}
            placeholder="Filter commands..."
            resultCount={filtered.length}
          />
          <SourceFilter projects={projects} value={projectFilter} onChange={setProjectFilter} />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            <CommandListBody
              loading={loading}
              filtered={filtered}
              selectedCommand={selectedCommand}
              onSelectCommand={setSelectedCommand}
            />
          </div>
        </div>

        <div className="flex-1 overflow-hidden flex flex-col">
          <CommandDetailPanel command={selectedCommand} />
        </div>
      </div>
    </div>
  );
}

import { useState, useEffect, useMemo } from "react";
import { listCommands } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import { MarkdownViewer } from "./MarkdownViewer";
import type { CommandEntry } from "../types";

interface Props {
  claudePath: string;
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
  const rowClass = isSelected ? "bg-accent" : "bg-transparent hover:bg-accent/50";

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={onSelect}
      onKeyDown={(e) => e.key === "Enter" && onSelect()}
      className={`px-3 py-2 cursor-pointer border-b border-border ${rowClass}`}
    >
      <div className="text-sm font-semibold font-mono text-primary">/{command.name}</div>
      {command.description && (
        <div className="text-sm mt-0.5 truncate text-muted-foreground">{command.description}</div>
      )}
    </div>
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
      <div className="flex-1 overflow-y-auto">
        <MarkdownViewer content={command.content} />
      </div>
    </>
  );
}

export function CommandsTab({ claudePath }: Props) {
  const [commands, setCommands] = useState<CommandEntry[]>([]);
  const [selectedCommand, setSelectedCommand] = useState<CommandEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!claudePath) return;
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    listCommands(claudePath)
      .then((entries) => {
        if (cancelled) return;
        setCommands(entries);
      })
      .catch(() => {
        if (cancelled) return;
        setCommands([]);
      })
      .finally(() => {
        if (cancelled) return;
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [claudePath]);

  const filtered = useMemo(() => filterCommands(commands, filter), [commands, filter]);

  return (
    <div className="flex h-full">
      <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
        <SearchFilter
          value={filter}
          onChange={setFilter}
          placeholder="Filter commands..."
          resultCount={filtered.length}
        />
        <div className="flex-1 overflow-y-auto">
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
  );
}

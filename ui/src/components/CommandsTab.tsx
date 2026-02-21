import { useState, useEffect, useMemo } from "react";
import { listCommands } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import { MarkdownViewer } from "./MarkdownViewer";
import type { CommandEntry } from "../types";

interface Props {
  claudePath: string;
}

export function CommandsTab({ claudePath }: Props) {
  const [commands, setCommands] = useState<CommandEntry[]>([]);
  const [selectedCommand, setSelectedCommand] = useState<CommandEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!claudePath) return;
    setLoading(true);
    listCommands(claudePath)
      .then(setCommands)
      .catch(() => setCommands([]))
      .finally(() => setLoading(false));
  }, [claudePath]);

  const filtered = useMemo(() => {
    if (!filter.trim()) return commands;
    const lower = filter.toLowerCase();
    return commands.filter(
      (c) =>
        c.name.toLowerCase().includes(lower) ||
        (c.description?.toLowerCase().includes(lower) ?? false) ||
        c.content.toLowerCase().includes(lower),
    );
  }, [commands, filter]);

  return (
    <div className="flex h-full">
      {/* Commands list sidebar */}
      <div
        className="w-72 shrink-0 flex flex-col border-r overflow-hidden"
        style={{
          backgroundColor: "var(--sidebar)",
          borderColor: "var(--border)",
        }}
      >
        <SearchFilter
          value={filter}
          onChange={setFilter}
          placeholder="Filter commands..."
          resultCount={filtered.length}
        />
        <div className="flex-1 overflow-y-auto">
          {loading && (
            <div
              className="p-4 text-sm text-center"
              style={{ color: "var(--muted-foreground)" }}
            >
              Loading commands...
            </div>
          )}
          {!loading && filtered.length === 0 && (
            <div
              className="p-4 text-sm text-center"
              style={{ color: "var(--muted-foreground)" }}
            >
              No commands found
            </div>
          )}
          {filtered.map((cmd) => (
            <div
              key={cmd.path}
              onClick={() => setSelectedCommand(cmd)}
              className="px-3 py-2 cursor-pointer border-b"
              style={{
                backgroundColor:
                  selectedCommand?.path === cmd.path
                    ? "var(--sidebar-item-active)"
                    : "transparent",
                borderColor: "var(--border)",
              }}
              onMouseEnter={(e) => {
                if (selectedCommand?.path !== cmd.path) {
                  e.currentTarget.style.backgroundColor =
                    "var(--sidebar-item-hover)";
                }
              }}
              onMouseLeave={(e) => {
                if (selectedCommand?.path !== cmd.path) {
                  e.currentTarget.style.backgroundColor = "transparent";
                }
              }}
            >
              <div
                className="text-sm font-semibold font-mono"
                style={{ color: "var(--primary)" }}
              >
                /{cmd.name}
              </div>
              {cmd.description && (
                <div
                  className="text-sm mt-0.5 truncate"
                  style={{ color: "var(--muted-foreground)" }}
                >
                  {cmd.description}
                </div>
              )}
            </div>
          ))}
        </div>
      </div>

      {/* Main content */}
      <div className="flex-1 overflow-hidden flex flex-col">
        {selectedCommand ? (
          <>
            <div
              className="px-4 py-2 border-b flex items-center gap-3 shrink-0"
              style={{
                backgroundColor: "var(--card)",
                borderColor: "var(--border)",
              }}
            >
              <span
                className="text-sm font-semibold font-mono"
                style={{ color: "var(--primary)" }}
              >
                /{selectedCommand.name}
              </span>
              <span
                className="text-sm font-mono truncate"
                style={{ color: "var(--muted-foreground)" }}
                title={selectedCommand.path}
              >
                {selectedCommand.path}
              </span>
            </div>
            <div className="flex-1 overflow-y-auto">
              <MarkdownViewer content={selectedCommand.content} />
            </div>
          </>
        ) : (
          <div
            className="flex items-center justify-center h-full text-sm"
            style={{ color: "var(--muted-foreground)" }}
          >
            Select a command to view
          </div>
        )}
      </div>
    </div>
  );
}

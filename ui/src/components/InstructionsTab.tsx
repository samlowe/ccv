import { useEffect, useMemo, useState } from "react";

import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { listInstructions } from "../hooks/useTauri";
import type { InstructionEntry, ProviderId } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { FileActions } from "./FileActions";
import { MarkdownViewer } from "./MarkdownViewer";
import { SearchFilter } from "./SearchFilter";
import { ALL_SOURCES, SourceFilter } from "./SourceFilter";

interface Props {
  providerId: ProviderId;
}

function matchesFilter(entry: InstructionEntry, query: string): boolean {
  const lower = query.toLowerCase();
  return (
    entry.name.toLowerCase().includes(lower) ||
    (entry.description?.toLowerCase().includes(lower) ?? false) ||
    entry.content.toLowerCase().includes(lower)
  );
}

function InstructionListItem({
  entry,
  isSelected,
  onSelect,
}: {
  entry: InstructionEntry;
  isSelected: boolean;
  onSelect: () => void;
}) {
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
        <div className="flex items-center gap-2">
          <CardTitle>{entry.name}</CardTitle>
          <Badge variant="secondary">{entry.scope}</Badge>
        </div>
        {entry.description && (
          <CardDescription className="text-xs truncate">{entry.description}</CardDescription>
        )}
      </CardHeader>
      <CardContent>
        <p className="text-xs text-muted-foreground truncate">{entry.path}</p>
      </CardContent>
    </Card>
  );
}

function InstructionDetailPanel({ entry }: { entry: InstructionEntry | null }) {
  if (!entry) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select an instruction file to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
        <span className="text-sm font-semibold text-foreground">{entry.name}</span>
        <Badge variant="secondary">{entry.scope}</Badge>
        <span className="text-sm font-mono truncate text-muted-foreground" title={entry.path}>
          {entry.path}
        </span>
      </div>
      <div className="flex-1 overflow-y-auto relative">
        <FileActions path={entry.path} />
        <MarkdownViewer content={entry.content} frontmatter={entry.frontmatter} />
      </div>
    </>
  );
}

export function InstructionsTab({ providerId }: Props) {
  const [instructions, setInstructions] = useState<InstructionEntry[]>([]);
  const [selected, setSelected] = useState<InstructionEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [projectFilter, setProjectFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!providerId) return;
    setSelected(null);
    setFilter("");
    setProjectFilter("");
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    setError(null);
    listInstructions(providerId)
      .then((entries) => {
        if (cancelled) return;
        setInstructions(entries);
      })
      .catch((e) => {
        if (cancelled) return;
        setInstructions([]);
        setError(`Failed to load instructions: ${e}`);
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
    () => [...new Set(instructions.map((i) => i.project).filter((p) => p !== ""))].sort(),
    [instructions]
  );

  const filtered = useMemo(() => {
    let list =
      projectFilter === ALL_SOURCES
        ? instructions
        : projectFilter
          ? instructions.filter((i) => i.project === projectFilter)
          : instructions.filter((i) => i.project === "");
    if (!filter.trim()) return list;
    return list.filter((e) => matchesFilter(e, filter));
  }, [instructions, filter, projectFilter]);

  return (
    <div className="flex flex-col h-full">
      {error && <ErrorBanner message={error} />}
      <div className="flex flex-1 overflow-hidden">
        <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
          <SearchFilter
            value={filter}
            onChange={setFilter}
            placeholder="Filter instructions..."
            resultCount={filtered.length}
          />
          <SourceFilter projects={projects} value={projectFilter} onChange={setProjectFilter} />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            {loading ? (
              <div className="p-4 text-sm text-center text-muted-foreground">
                Loading instructions...
              </div>
            ) : filtered.length === 0 ? (
              <div className="p-4 text-sm text-center text-muted-foreground">
                No instructions found
              </div>
            ) : (
              filtered.map((entry) => (
                <InstructionListItem
                  key={entry.path}
                  entry={entry}
                  isSelected={selected?.path === entry.path}
                  onSelect={() => setSelected(entry)}
                />
              ))
            )}
          </div>
        </div>
        <div className="flex-1 overflow-hidden flex flex-col">
          <InstructionDetailPanel entry={selected} />
        </div>
      </div>
    </div>
  );
}

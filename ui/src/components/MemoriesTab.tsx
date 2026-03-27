import { ChevronLeft, ChevronRight } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { listMemories } from "../hooks/useTauri";
import type { MemoryEntry, ProviderId } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { FileActions } from "./FileActions";
import { MarkdownViewer } from "./MarkdownViewer";
import { ProjectFilter } from "./ProjectFilter";
import { SearchFilter } from "./SearchFilter";

const PAGE_SIZE = 50;

interface Props {
  providerId: ProviderId;
}

function memoryMatchesFilter(memory: MemoryEntry, query: string): boolean {
  const lower = query.toLowerCase();
  return (
    memory.name.toLowerCase().includes(lower) ||
    memory.project.toLowerCase().includes(lower) ||
    memory.content.toLowerCase().includes(lower)
  );
}

function filterMemories(memories: MemoryEntry[], filter: string): MemoryEntry[] {
  if (!filter.trim()) return memories;
  return memories.filter((m) => memoryMatchesFilter(m, filter));
}

function formatMemoryDate(ts: string | null): string {
  if (!ts) return "";
  try {
    const d = new Date(ts);
    return [
      d.toLocaleDateString(),
      d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }),
    ].join(" ");
  } catch {
    return ts;
  }
}

interface MemoryListItemProps {
  memory: MemoryEntry;
  isSelected: boolean;
  onSelect: () => void;
}

function MemoryListItem({ memory, isSelected, onSelect }: MemoryListItemProps) {
  const rowClass = isSelected ? "bg-accent border-primary" : "hover:bg-accent/50";
  const isIndex = memory.name === "MEMORY.md";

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
        <CardTitle>{isIndex ? "MEMORY.md (index)" : memory.name}</CardTitle>
        <CardDescription className="text-xs">
          {memory.project}
          {memory.modified && ` \u00B7 ${formatMemoryDate(memory.modified)}`}
        </CardDescription>
      </CardHeader>
      {memory.description && (
        <CardContent>
          <p className="text-xs truncate text-muted-foreground">{memory.description}</p>
        </CardContent>
      )}
    </Card>
  );
}

interface MemoriesListBodyProps {
  loading: boolean;
  paginatedMemories: MemoryEntry[];
  selectedMemory: MemoryEntry | null;
  onSelectMemory: (memory: MemoryEntry) => void;
}

function MemoriesListBody({
  loading,
  paginatedMemories,
  selectedMemory,
  onSelectMemory,
}: MemoriesListBodyProps) {
  if (loading) {
    return <div className="p-4 text-sm text-center text-muted-foreground">Loading memories...</div>;
  }

  if (paginatedMemories.length === 0) {
    return <div className="p-4 text-sm text-center text-muted-foreground">No memories found</div>;
  }

  return (
    <>
      {paginatedMemories.map((memory) => (
        <MemoryListItem
          key={memory.path}
          memory={memory}
          isSelected={selectedMemory?.path === memory.path}
          onSelect={() => onSelectMemory(memory)}
        />
      ))}
    </>
  );
}

interface MemoriesPaginationProps {
  page: number;
  totalPages: number;
  onPrev: () => void;
  onNext: () => void;
}

function MemoriesPagination({ page, totalPages, onPrev, onNext }: MemoriesPaginationProps) {
  if (totalPages <= 1) return null;

  return (
    <div className="flex items-center justify-between px-3 py-2 border-t shrink-0 border-border">
      <Button variant="ghost" size="sm" onClick={onPrev} disabled={page === 0}>
        <ChevronLeft className="h-4 w-4" />
      </Button>
      <span className="text-xs text-muted-foreground">
        {page + 1} / {totalPages}
      </span>
      <Button variant="ghost" size="sm" onClick={onNext} disabled={page >= totalPages - 1}>
        <ChevronRight className="h-4 w-4" />
      </Button>
    </div>
  );
}

interface MemoryDetailPanelProps {
  memory: MemoryEntry | null;
}

function MemoryDetailPanel({ memory }: MemoryDetailPanelProps) {
  if (!memory) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select a memory to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
        <span className="text-sm font-semibold text-foreground">{memory.name}</span>
        <span className="text-sm text-muted-foreground">{memory.project}</span>
        {memory.modified && (
          <span className="text-sm text-muted-foreground">{formatMemoryDate(memory.modified)}</span>
        )}
      </div>
      <div className="flex-1 overflow-y-auto relative">
        <FileActions path={memory.path} />
        <MarkdownViewer content={memory.content} />
      </div>
    </>
  );
}

export function MemoriesTab({ providerId }: Props) {
  const [memories, setMemories] = useState<MemoryEntry[]>([]);
  const [selectedMemory, setSelectedMemory] = useState<MemoryEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [projectFilter, setProjectFilter] = useState("");
  const [page, setPage] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!providerId) return;
    setSelectedMemory(null);
    setFilter("");
    setProjectFilter("");
    setPage(0);
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    setError(null);
    listMemories(providerId)
      .then((entries) => {
        if (cancelled) return;
        setMemories(entries);
      })
      .catch((e) => {
        if (cancelled) return;
        setMemories([]);
        setError(`Failed to load memories: ${e}`);
      })
      .finally(() => {
        if (cancelled) return;
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [providerId]);

  const projects = useMemo(() => [...new Set(memories.map((m) => m.project))].sort(), [memories]);

  const filteredMemories = useMemo(() => {
    let list = memories;
    if (projectFilter) {
      list = list.filter((m) => m.project === projectFilter);
    }
    return filterMemories(list, filter);
  }, [memories, filter, projectFilter]);

  const totalPages = Math.max(1, Math.ceil(filteredMemories.length / PAGE_SIZE));
  const paginatedMemories = useMemo(() => {
    const start = page * PAGE_SIZE;
    return filteredMemories.slice(start, start + PAGE_SIZE);
  }, [filteredMemories, page]);

  const goToPrevPage = () => setPage((p) => Math.max(0, p - 1));
  const goToNextPage = () => setPage((p) => Math.min(totalPages - 1, p + 1));
  const handleFilterChange = (value: string) => {
    setFilter(value);
    setPage(0);
  };
  const handleProjectFilterChange = (value: string) => {
    setProjectFilter(value);
    setPage(0);
  };

  return (
    <div className="flex flex-col h-full">
      {error && <ErrorBanner message={error} />}
      <div className="flex flex-1 overflow-hidden">
        <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
          <SearchFilter
            value={filter}
            onChange={handleFilterChange}
            placeholder="Filter memories..."
            resultCount={filteredMemories.length}
          />
          <ProjectFilter
            projects={projects}
            value={projectFilter}
            onChange={handleProjectFilterChange}
          />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            <MemoriesListBody
              loading={loading}
              paginatedMemories={paginatedMemories}
              selectedMemory={selectedMemory}
              onSelectMemory={setSelectedMemory}
            />
          </div>
          <MemoriesPagination
            page={page}
            totalPages={totalPages}
            onPrev={goToPrevPage}
            onNext={goToNextPage}
          />
        </div>
        <div className="flex-1 overflow-hidden flex flex-col">
          <MemoryDetailPanel memory={selectedMemory} />
        </div>
      </div>
    </div>
  );
}

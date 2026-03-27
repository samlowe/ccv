import { ChevronLeft, ChevronRight } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { listPlans } from "../hooks/useTauri";
import type { PlanEntry, ProviderId } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { FileActions } from "./FileActions";
import { MarkdownViewer } from "./MarkdownViewer";
import { SearchFilter } from "./SearchFilter";
import { ALL_SOURCES, SourceFilter } from "./SourceFilter";

const PAGE_SIZE = 50;

interface Props {
  providerId: ProviderId;
}

function planMatchesFilter(plan: PlanEntry, query: string): boolean {
  const lower = query.toLowerCase();
  return plan.name.toLowerCase().includes(lower) || plan.content.toLowerCase().includes(lower);
}

function filterPlans(plans: PlanEntry[], filter: string): PlanEntry[] {
  if (!filter.trim()) return plans;
  return plans.filter((p) => planMatchesFilter(p, filter));
}

function formatPlanDate(ts: string | null): string {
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

function planPreviewLine(content: string, maxLen: number): string {
  const first = content.split("\n")[0]?.slice(0, maxLen);
  return first || "(empty)";
}

interface PlanListItemProps {
  plan: PlanEntry;
  isSelected: boolean;
  onSelect: () => void;
}

function PlanListItem({ plan, isSelected, onSelect }: PlanListItemProps) {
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
        <CardTitle>{plan.name}</CardTitle>
        <CardDescription className="text-xs">{formatPlanDate(plan.modified)}</CardDescription>
      </CardHeader>
      <CardContent>
        <p className="text-xs truncate text-muted-foreground">
          {planPreviewLine(plan.content, 80)}
        </p>
      </CardContent>
    </Card>
  );
}

interface PlansListBodyProps {
  loading: boolean;
  paginatedPlans: PlanEntry[];
  selectedPlan: PlanEntry | null;
  onSelectPlan: (plan: PlanEntry) => void;
}

function PlansListBody({
  loading,
  paginatedPlans,
  selectedPlan,
  onSelectPlan,
}: PlansListBodyProps) {
  if (loading) {
    return <div className="p-4 text-sm text-center text-muted-foreground">Loading plans...</div>;
  }

  if (paginatedPlans.length === 0) {
    return <div className="p-4 text-sm text-center text-muted-foreground">No plans found</div>;
  }

  return (
    <>
      {paginatedPlans.map((plan) => (
        <PlanListItem
          key={plan.path}
          plan={plan}
          isSelected={selectedPlan?.path === plan.path}
          onSelect={() => onSelectPlan(plan)}
        />
      ))}
    </>
  );
}

interface PlansPaginationProps {
  page: number;
  totalPages: number;
  onPrev: () => void;
  onNext: () => void;
}

function PlansPagination({ page, totalPages, onPrev, onNext }: PlansPaginationProps) {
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

interface PlanDetailPanelProps {
  plan: PlanEntry | null;
}

function PlanDetailPanel({ plan }: PlanDetailPanelProps) {
  if (!plan) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select a plan to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
        <span className="text-sm font-semibold text-foreground">{plan.name}</span>
        <span className="text-sm text-muted-foreground">{formatPlanDate(plan.modified)}</span>
      </div>
      <div className="flex-1 overflow-y-auto relative">
        <FileActions path={plan.path} />
        <MarkdownViewer content={plan.content} />
      </div>
    </>
  );
}

export function PlansTab({ providerId }: Props) {
  const [plans, setPlans] = useState<PlanEntry[]>([]);
  const [selectedPlan, setSelectedPlan] = useState<PlanEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [projectFilter, setProjectFilter] = useState("");
  const [page, setPage] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!providerId) return;
    setSelectedPlan(null);
    setFilter("");
    setProjectFilter("");
    setPage(0);
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    setError(null);
    listPlans(providerId)
      .then((entries) => {
        if (cancelled) return;
        setPlans(entries);
      })
      .catch((e) => {
        if (cancelled) return;
        setPlans([]);
        setError(`Failed to load plans: ${e}`);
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
    () => [...new Set(plans.map((p) => p.project).filter((p) => p !== ""))].sort(),
    [plans]
  );

  const filteredPlans = useMemo(() => {
    let list =
      projectFilter === ALL_SOURCES
        ? plans
        : projectFilter
          ? plans.filter((p) => p.project === projectFilter)
          : plans.filter((p) => p.project === "");
    return filterPlans(list, filter);
  }, [plans, filter, projectFilter]);

  const totalPages = Math.max(1, Math.ceil(filteredPlans.length / PAGE_SIZE));
  const paginatedPlans = useMemo(() => {
    const start = page * PAGE_SIZE;
    return filteredPlans.slice(start, start + PAGE_SIZE);
  }, [filteredPlans, page]);

  const goToPrevPage = () => setPage((p) => Math.max(0, p - 1));
  const goToNextPage = () => setPage((p) => Math.min(totalPages - 1, p + 1));
  const handleFilterChange = (value: string) => {
    setFilter(value);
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
            placeholder="Filter plans..."
            resultCount={filteredPlans.length}
          />
          <SourceFilter projects={projects} value={projectFilter} onChange={setProjectFilter} />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            <PlansListBody
              loading={loading}
              paginatedPlans={paginatedPlans}
              selectedPlan={selectedPlan}
              onSelectPlan={setSelectedPlan}
            />
          </div>
          <PlansPagination
            page={page}
            totalPages={totalPages}
            onPrev={goToPrevPage}
            onNext={goToNextPage}
          />
        </div>
        <div className="flex-1 overflow-hidden flex flex-col">
          <PlanDetailPanel plan={selectedPlan} />
        </div>
      </div>
    </div>
  );
}

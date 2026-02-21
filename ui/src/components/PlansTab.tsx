import { useState, useEffect, useMemo } from "react";
import { listPlans } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import { MarkdownViewer } from "./MarkdownViewer";
import { Button } from "@/components/ui/button";
import { ChevronLeft, ChevronRight } from "lucide-react";
import type { PlanEntry } from "../types";

const PAGE_SIZE = 50;

interface Props {
  claudePath: string;
}

export function PlansTab({ claudePath }: Props) {
  const [plans, setPlans] = useState<PlanEntry[]>([]);
  const [selectedPlan, setSelectedPlan] = useState<PlanEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [page, setPage] = useState(0);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!claudePath) return;
    setLoading(true);
    listPlans(claudePath)
      .then(setPlans)
      .catch(() => setPlans([]))
      .finally(() => setLoading(false));
  }, [claudePath]);

  const filtered = useMemo(() => {
    if (!filter.trim()) return plans;
    const lower = filter.toLowerCase();
    return plans.filter(
      (p) =>
        p.name.toLowerCase().includes(lower) ||
        p.content.toLowerCase().includes(lower),
    );
  }, [plans, filter]);

  // Reset page when filter changes
  useEffect(() => {
    setPage(0);
  }, [filter]);

  const totalPages = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE));
  const paginated = useMemo(() => {
    const start = page * PAGE_SIZE;
    return filtered.slice(start, start + PAGE_SIZE);
  }, [filtered, page]);

  function formatDate(ts: string | null): string {
    if (!ts) return "";
    try {
      const d = new Date(ts);
      return d.toLocaleDateString() + " " + d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    } catch {
      return ts;
    }
  }

  return (
    <div className="flex h-full">
      {/* Plans list sidebar */}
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
          placeholder="Filter plans..."
          resultCount={filtered.length}
        />
        <div className="flex-1 overflow-y-auto">
          {loading && (
            <div
              className="p-4 text-sm text-center"
              style={{ color: "var(--muted-foreground)" }}
            >
              Loading plans...
            </div>
          )}
          {!loading && filtered.length === 0 && (
            <div
              className="p-4 text-sm text-center"
              style={{ color: "var(--muted-foreground)" }}
            >
              No plans found
            </div>
          )}
          {paginated.map((plan) => (
            <div
              key={plan.path}
              onClick={() => setSelectedPlan(plan)}
              className="px-3 py-2 cursor-pointer border-b"
              style={{
                backgroundColor:
                  selectedPlan?.path === plan.path
                    ? "var(--sidebar-item-active)"
                    : "transparent",
                borderColor: "var(--border)",
              }}
              onMouseEnter={(e) => {
                if (selectedPlan?.path !== plan.path) {
                  e.currentTarget.style.backgroundColor =
                    "var(--sidebar-item-hover)";
                }
              }}
              onMouseLeave={(e) => {
                if (selectedPlan?.path !== plan.path) {
                  e.currentTarget.style.backgroundColor = "transparent";
                }
              }}
            >
              <div
                className="text-sm font-semibold"
                style={{ color: "var(--foreground)" }}
              >
                {plan.name}
              </div>
              <div
                className="text-xs mt-0.5"
                style={{ color: "var(--muted-foreground)" }}
              >
                {formatDate(plan.modified)}
              </div>
              <div
                className="text-sm mt-0.5 truncate"
                style={{ color: "var(--muted-foreground)" }}
              >
                {plan.content.split("\n")[0]?.slice(0, 80) || "(empty)"}
              </div>
            </div>
          ))}
        </div>

        {/* Pagination */}
        {totalPages > 1 && (
          <div
            className="flex items-center justify-between px-3 py-2 border-t shrink-0"
            style={{ borderColor: "var(--border)" }}
          >
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setPage((p) => Math.max(0, p - 1))}
              disabled={page === 0}
              className="h-7 px-2"
            >
              <ChevronLeft className="h-4 w-4" />
            </Button>
            <span
              className="text-xs"
              style={{ color: "var(--muted-foreground)" }}
            >
              {page + 1} / {totalPages}
            </span>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setPage((p) => Math.min(totalPages - 1, p + 1))}
              disabled={page >= totalPages - 1}
              className="h-7 px-2"
            >
              <ChevronRight className="h-4 w-4" />
            </Button>
          </div>
        )}
      </div>

      {/* Main content */}
      <div className="flex-1 overflow-hidden flex flex-col">
        {selectedPlan ? (
          <>
            <div
              className="px-4 py-2 border-b flex items-center gap-3 shrink-0"
              style={{
                backgroundColor: "var(--card)",
                borderColor: "var(--border)",
              }}
            >
              <span
                className="text-sm font-semibold"
                style={{ color: "var(--foreground)" }}
              >
                {selectedPlan.name}
              </span>
              <span
                className="text-sm"
                style={{ color: "var(--muted-foreground)" }}
              >
                {formatDate(selectedPlan.modified)}
              </span>
            </div>
            <div className="flex-1 overflow-y-auto">
              <MarkdownViewer content={selectedPlan.content} />
            </div>
          </>
        ) : (
          <div
            className="flex items-center justify-center h-full text-sm"
            style={{ color: "var(--muted-foreground)" }}
          >
            Select a plan to view
          </div>
        )}
      </div>
    </div>
  );
}

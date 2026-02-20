import { useState, useEffect, useMemo } from "react";
import { listPlans } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import { MarkdownViewer } from "./MarkdownViewer";
import type { PlanEntry } from "../types";

interface Props {
  claudePath: string;
}

export function PlansTab({ claudePath }: Props) {
  const [plans, setPlans] = useState<PlanEntry[]>([]);
  const [selectedPlan, setSelectedPlan] = useState<PlanEntry | null>(null);
  const [filter, setFilter] = useState("");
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
          backgroundColor: "var(--sidebar-bg)",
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
              className="p-4 text-xs text-center"
              style={{ color: "var(--text-muted)" }}
            >
              Loading plans...
            </div>
          )}
          {!loading && filtered.length === 0 && (
            <div
              className="p-4 text-xs text-center"
              style={{ color: "var(--text-muted)" }}
            >
              No plans found
            </div>
          )}
          {filtered.map((plan) => (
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
                className="text-xs font-semibold"
                style={{ color: "var(--text-primary)" }}
              >
                {plan.name}
              </div>
              <div
                className="text-xs mt-0.5"
                style={{ color: "var(--text-muted)" }}
              >
                {formatDate(plan.modified)}
              </div>
              <div
                className="text-xs mt-0.5 truncate"
                style={{ color: "var(--text-secondary)" }}
              >
                {plan.content.split("\n")[0]?.slice(0, 80) || "(empty)"}
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Main content */}
      <div className="flex-1 overflow-hidden flex flex-col">
        {selectedPlan ? (
          <>
            <div
              className="px-4 py-2 border-b flex items-center gap-3 shrink-0"
              style={{
                backgroundColor: "var(--bg-secondary)",
                borderColor: "var(--border)",
              }}
            >
              <span
                className="text-xs font-semibold"
                style={{ color: "var(--text-primary)" }}
              >
                {selectedPlan.name}
              </span>
              <span
                className="text-xs"
                style={{ color: "var(--text-muted)" }}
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
            style={{ color: "var(--text-muted)" }}
          >
            Select a plan to view
          </div>
        )}
      </div>
    </div>
  );
}

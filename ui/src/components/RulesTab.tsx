import { useEffect, useMemo, useState } from "react";

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { listRules } from "../hooks/useTauri";
import type { ProviderId, RuleEntry } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { FileActions } from "./FileActions";
import { SearchFilter } from "./SearchFilter";

interface Props {
  providerId: ProviderId;
}

function ruleMatchesFilter(rule: RuleEntry, query: string): boolean {
  const lower = query.toLowerCase();
  return (
    rule.name.toLowerCase().includes(lower) ||
    (rule.description?.toLowerCase().includes(lower) ?? false) ||
    rule.content.toLowerCase().includes(lower)
  );
}

function RuleListItem({
  rule,
  isSelected,
  onSelect,
}: {
  rule: RuleEntry;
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
        <CardTitle className="font-mono">{rule.name}</CardTitle>
        {rule.description && (
          <CardDescription className="text-xs truncate">{rule.description}</CardDescription>
        )}
      </CardHeader>
      <CardContent>
        <p className="text-xs text-muted-foreground truncate">{rule.path}</p>
      </CardContent>
    </Card>
  );
}

function RuleDetailPanel({ rule }: { rule: RuleEntry | null }) {
  if (!rule) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select a rule to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
        <span className="text-sm font-semibold font-mono text-foreground">{rule.name}</span>
        <span className="text-sm font-mono truncate text-muted-foreground" title={rule.path}>
          {rule.path}
        </span>
      </div>
      <div className="flex-1 overflow-y-auto p-4 relative">
        <FileActions path={rule.path} />
        <pre
          className="text-xs font-mono whitespace-pre-wrap"
          style={{ color: "var(--md-foreground)" }}
        >
          {rule.content}
        </pre>
      </div>
    </>
  );
}

export function RulesTab({ providerId }: Props) {
  const [rules, setRules] = useState<RuleEntry[]>([]);
  const [selected, setSelected] = useState<RuleEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!providerId) return;
    setSelected(null);
    setFilter("");
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    setError(null);
    listRules(providerId)
      .then((entries) => {
        if (cancelled) return;
        setRules(entries);
      })
      .catch((e) => {
        if (cancelled) return;
        setRules([]);
        setError(`Failed to load rules: ${e}`);
      })
      .finally(() => {
        if (cancelled) return;
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [providerId]);

  const filtered = useMemo(() => {
    if (!filter.trim()) return rules;
    return rules.filter((r) => ruleMatchesFilter(r, filter));
  }, [rules, filter]);

  return (
    <div className="flex flex-col h-full">
      {error && <ErrorBanner message={error} />}
      <div className="flex flex-1 overflow-hidden">
        <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
          <SearchFilter
            value={filter}
            onChange={setFilter}
            placeholder="Filter rules..."
            resultCount={filtered.length}
          />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            {loading ? (
              <div className="p-4 text-sm text-center text-muted-foreground">Loading rules...</div>
            ) : filtered.length === 0 ? (
              <div className="p-4 text-sm text-center text-muted-foreground">No rules found</div>
            ) : (
              filtered.map((rule) => (
                <RuleListItem
                  key={rule.path}
                  rule={rule}
                  isSelected={selected?.path === rule.path}
                  onSelect={() => setSelected(rule)}
                />
              ))
            )}
          </div>
        </div>
        <div className="flex-1 overflow-hidden flex flex-col">
          <RuleDetailPanel rule={selected} />
        </div>
      </div>
    </div>
  );
}

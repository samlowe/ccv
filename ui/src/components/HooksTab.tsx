import { useState, useEffect, useMemo } from "react";
import { listHooks, readFileContent } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import type { HookConfig } from "../types";

interface Props {
  claudePath: string;
}

export function HooksTab({ claudePath }: Props) {
  const [hooks, setHooks] = useState<HookConfig[]>([]);
  const [selectedHook, setSelectedHook] = useState<HookConfig | null>(null);
  const [scriptContent, setScriptContent] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!claudePath) return;
    setLoading(true);
    listHooks(claudePath)
      .then(setHooks)
      .catch(() => setHooks([]))
      .finally(() => setLoading(false));
  }, [claudePath]);

  async function handleSelectHook(hook: HookConfig) {
    setSelectedHook(hook);
    setScriptContent(null);
    // Try to load script content if it's a file path
    if (hook.command && (hook.command.startsWith("/") || hook.command.startsWith("~"))) {
      try {
        const content = await readFileContent(hook.command);
        setScriptContent(content);
      } catch {
        setScriptContent(null);
      }
    }
  }

  const filtered = useMemo(() => {
    if (!filter.trim()) return hooks;
    const lower = filter.toLowerCase();
    return hooks.filter(
      (h) =>
        h.event.toLowerCase().includes(lower) ||
        h.command.toLowerCase().includes(lower) ||
        h.source.toLowerCase().includes(lower),
    );
  }, [hooks, filter]);

  return (
    <div className="flex h-full">
      {/* Hooks list sidebar */}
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
          placeholder="Filter hooks..."
          resultCount={filtered.length}
        />
        <div className="flex-1 overflow-y-auto">
          {loading && (
            <div
              className="p-4 text-xs text-center"
              style={{ color: "var(--text-muted)" }}
            >
              Loading hooks...
            </div>
          )}
          {!loading && filtered.length === 0 && (
            <div
              className="p-4 text-xs text-center"
              style={{ color: "var(--text-muted)" }}
            >
              No hooks found
            </div>
          )}
          {filtered.map((hook, idx) => (
            <div
              key={`${hook.event}-${idx}`}
              onClick={() => handleSelectHook(hook)}
              className="px-3 py-2 cursor-pointer border-b"
              style={{
                backgroundColor:
                  selectedHook === hook
                    ? "var(--sidebar-item-active)"
                    : "transparent",
                borderColor: "var(--border)",
              }}
              onMouseEnter={(e) => {
                if (selectedHook !== hook) {
                  e.currentTarget.style.backgroundColor =
                    "var(--sidebar-item-hover)";
                }
              }}
              onMouseLeave={(e) => {
                if (selectedHook !== hook) {
                  e.currentTarget.style.backgroundColor = "transparent";
                }
              }}
            >
              <div
                className="text-xs font-semibold"
                style={{ color: "var(--text-primary)" }}
              >
                {hook.event}
              </div>
              <div
                className="text-xs mt-0.5 font-mono truncate"
                style={{ color: "var(--text-muted)" }}
              >
                {hook.command}
              </div>
              <div className="flex items-center gap-2 mt-0.5">
                <span
                  className="text-xs px-1 rounded"
                  style={{
                    backgroundColor: "var(--bg-tertiary)",
                    color: "var(--text-secondary)",
                  }}
                >
                  {hook.hook_type}
                </span>
                {hook.matcher && (
                  <span
                    className="text-xs truncate"
                    style={{ color: "var(--text-muted)" }}
                  >
                    matcher: {hook.matcher}
                  </span>
                )}
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Main content */}
      <div className="flex-1 overflow-hidden flex flex-col">
        {selectedHook ? (
          <>
            <div
              className="px-4 py-2 border-b shrink-0"
              style={{
                backgroundColor: "var(--bg-secondary)",
                borderColor: "var(--border)",
              }}
            >
              <div className="flex items-center gap-3">
                <span
                  className="text-xs font-semibold"
                  style={{ color: "var(--text-primary)" }}
                >
                  {selectedHook.event}
                </span>
                <span
                  className="text-xs px-1.5 py-0.5 rounded"
                  style={{
                    backgroundColor: "var(--bg-tertiary)",
                    color: "var(--text-secondary)",
                  }}
                >
                  {selectedHook.hook_type}
                </span>
              </div>
              <div
                className="text-xs font-mono mt-1"
                style={{ color: "var(--text-muted)" }}
              >
                {selectedHook.command}
              </div>
              {selectedHook.matcher && (
                <div
                  className="text-xs mt-1"
                  style={{ color: "var(--text-muted)" }}
                >
                  Matcher: {selectedHook.matcher}
                </div>
              )}
              <div
                className="text-xs mt-1"
                style={{ color: "var(--text-muted)" }}
              >
                Source: {selectedHook.source}
              </div>
            </div>
            <div className="flex-1 overflow-y-auto p-4">
              {scriptContent ? (
                <pre
                  className="text-xs font-mono p-4 rounded overflow-x-auto"
                  style={{
                    backgroundColor: "var(--code-bg)",
                    color: "var(--text-primary)",
                  }}
                >
                  {scriptContent}
                </pre>
              ) : (
                <div
                  className="text-xs"
                  style={{ color: "var(--text-muted)" }}
                >
                  <p className="mb-2">Hook configuration details:</p>
                  <pre
                    className="font-mono p-3 rounded"
                    style={{
                      backgroundColor: "var(--code-bg)",
                      color: "var(--text-primary)",
                    }}
                  >
                    {JSON.stringify(selectedHook, null, 2)}
                  </pre>
                </div>
              )}
            </div>
          </>
        ) : (
          <div
            className="flex items-center justify-center h-full text-sm"
            style={{ color: "var(--text-muted)" }}
          >
            Select a hook to view
          </div>
        )}
      </div>
    </div>
  );
}

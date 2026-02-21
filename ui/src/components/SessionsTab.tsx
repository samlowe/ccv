import { useState, useEffect, useMemo } from "react";
import { listSessions, loadSession } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import { ChatView } from "./ChatView";
import { Button } from "@/components/ui/button";
import { Card, CardHeader, CardTitle, CardDescription, CardContent } from "@/components/ui/card";
import { ChevronLeft, ChevronRight } from "lucide-react";
import type { SessionEntry, SessionMessage } from "../types";

const PAGE_SIZE = 50;

interface Props {
  claudePath: string;
}

export function SessionsTab({ claudePath }: Props) {
  const [sessions, setSessions] = useState<SessionEntry[]>([]);
  const [selectedSession, setSelectedSession] = useState<SessionEntry | null>(null);
  const [messages, setMessages] = useState<SessionMessage[]>([]);
  const [filter, setFilter] = useState("");
  const [page, setPage] = useState(0);
  const [loading, setLoading] = useState(false);
  const [loadingMessages, setLoadingMessages] = useState(false);

  useEffect(() => {
    if (!claudePath) return;
    setLoading(true);
    listSessions(claudePath)
      .then(setSessions)
      .catch(() => setSessions([]))
      .finally(() => setLoading(false));
  }, [claudePath]);

  async function handleSelectSession(session: SessionEntry) {
    setSelectedSession(session);
    setLoadingMessages(true);
    try {
      const msgs = await loadSession(session.path);
      setMessages(msgs);
    } catch {
      setMessages([]);
    } finally {
      setLoadingMessages(false);
    }
  }

  const filtered = useMemo(() => {
    if (!filter.trim()) return sessions;
    const lower = filter.toLowerCase();
    return sessions.filter(
      (s) =>
        s.id.toLowerCase().includes(lower) ||
        s.project.toLowerCase().includes(lower) ||
        (s.first_message?.toLowerCase().includes(lower) ?? false),
    );
  }, [sessions, filter]);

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

  function formatSize(bytes: number): string {
    if (bytes < 1024) return `${bytes}B`;
    if (bytes < 1048576) return `${(bytes / 1024).toFixed(1)}KB`;
    return `${(bytes / 1048576).toFixed(1)}MB`;
  }

  function copyId(id: string) {
    navigator.clipboard.writeText(id);
  }

  return (
    <div className="flex h-full">
      {/* Session list sidebar */}
      <div
        className="w-80 shrink-0 flex flex-col border-r overflow-hidden"
        style={{
          backgroundColor: "var(--sidebar)",
          borderColor: "var(--border)",
        }}
      >
        <SearchFilter
          value={filter}
          onChange={setFilter}
          placeholder="Filter sessions..."
          resultCount={filtered.length}
        />
        <div className="flex-1 overflow-y-auto p-2 space-y-2">
          {loading && (
            <div
              className="p-4 text-sm text-center"
              style={{ color: "var(--muted-foreground)" }}
            >
              Loading sessions...
            </div>
          )}
          {!loading && filtered.length === 0 && (
            <div
              className="p-4 text-sm text-center"
              style={{ color: "var(--muted-foreground)" }}
            >
              No sessions found
            </div>
          )}
          {paginated.map((session) => {
            const isSelected = selectedSession?.id === session.id;
            return (
              <Card
                key={session.id}
                onClick={() => handleSelectSession(session)}
                className="cursor-pointer transition-colors"
                style={{
                  backgroundColor: isSelected
                    ? "var(--sidebar-item-active)"
                    : "var(--card)",
                  borderColor: isSelected
                    ? "var(--primary)"
                    : "var(--border)",
                }}
                onMouseEnter={(e) => {
                  if (!isSelected) {
                    e.currentTarget.style.backgroundColor =
                      "var(--sidebar-item-hover)";
                  }
                }}
                onMouseLeave={(e) => {
                  if (!isSelected) {
                    e.currentTarget.style.backgroundColor =
                      "var(--card)";
                  }
                }}
              >
                <CardHeader className="pb-0">
                  <div className="flex items-center justify-between gap-2">
                    <CardTitle
                      className="font-mono truncate"
                      style={{ color: "var(--primary)" }}
                      title={session.id}
                    >
                      {session.id.slice(0, 8)}...
                    </CardTitle>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={(e) => {
                        e.stopPropagation();
                        copyId(session.id);
                      }}
                      className="h-6 px-2 text-xs shrink-0"
                      title="Copy session ID"
                    >
                      copy
                    </Button>
                  </div>
                  <CardDescription className="truncate">
                    {session.project}
                  </CardDescription>
                </CardHeader>
                <CardContent>
                  <div
                    className="text-xs truncate"
                    style={{ color: "var(--muted-foreground)" }}
                  >
                    {session.first_message || "(no preview)"}
                  </div>
                  <div
                    className="flex items-center gap-2 mt-1.5 text-xs"
                    style={{ color: "var(--muted-foreground)" }}
                  >
                    <span>{formatDate(session.timestamp)}</span>
                    <span>·</span>
                    <span>{session.message_count} msgs</span>
                    <span>·</span>
                    <span>{formatSize(session.size_bytes)}</span>
                  </div>
                </CardContent>
              </Card>
            );
          })}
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

      {/* Main content - chat view */}
      <div className="flex-1 overflow-hidden flex flex-col">
        {selectedSession ? (
          <>
            <div
              className="px-4 py-2 border-b flex items-center gap-3 shrink-0"
              style={{
                backgroundColor: "var(--card)",
                borderColor: "var(--border)",
              }}
            >
              <span
                className="text-sm font-mono"
                style={{ color: "var(--primary)" }}
              >
                {selectedSession.id}
              </span>
              <span
                className="text-sm"
                style={{ color: "var(--muted-foreground)" }}
              >
                {selectedSession.project}
              </span>
              <span
                className="text-sm"
                style={{ color: "var(--muted-foreground)" }}
              >
                {formatDate(selectedSession.timestamp)}
              </span>
            </div>
            <div className="flex-1 overflow-y-auto">
              {loadingMessages ? (
                <div
                  className="p-4 text-sm text-center"
                  style={{ color: "var(--muted-foreground)" }}
                >
                  Loading session...
                </div>
              ) : (
                <ChatView messages={messages} />
              )}
            </div>
          </>
        ) : (
          <div
            className="flex items-center justify-center h-full text-sm"
            style={{ color: "var(--muted-foreground)" }}
          >
            Select a session to view
          </div>
        )}
      </div>
    </div>
  );
}

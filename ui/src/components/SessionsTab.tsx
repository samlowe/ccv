import { useState, useEffect, useMemo } from "react";
import { listSessions, loadSession } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import { ChatView } from "./ChatView";
import type { SessionEntry, SessionMessage } from "../types";

interface Props {
  claudePath: string;
}

export function SessionsTab({ claudePath }: Props) {
  const [sessions, setSessions] = useState<SessionEntry[]>([]);
  const [selectedSession, setSelectedSession] = useState<SessionEntry | null>(null);
  const [messages, setMessages] = useState<SessionMessage[]>([]);
  const [filter, setFilter] = useState("");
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
          backgroundColor: "var(--sidebar-bg)",
          borderColor: "var(--border)",
        }}
      >
        <SearchFilter
          value={filter}
          onChange={setFilter}
          placeholder="Filter sessions..."
          resultCount={filtered.length}
        />
        <div className="flex-1 overflow-y-auto">
          {loading && (
            <div
              className="p-4 text-xs text-center"
              style={{ color: "var(--text-muted)" }}
            >
              Loading sessions...
            </div>
          )}
          {!loading && filtered.length === 0 && (
            <div
              className="p-4 text-xs text-center"
              style={{ color: "var(--text-muted)" }}
            >
              No sessions found
            </div>
          )}
          {filtered.map((session) => (
            <div
              key={session.id}
              onClick={() => handleSelectSession(session)}
              className="px-3 py-2 cursor-pointer border-b"
              style={{
                backgroundColor:
                  selectedSession?.id === session.id
                    ? "var(--sidebar-item-active)"
                    : "transparent",
                borderColor: "var(--border)",
              }}
              onMouseEnter={(e) => {
                if (selectedSession?.id !== session.id) {
                  e.currentTarget.style.backgroundColor =
                    "var(--sidebar-item-hover)";
                }
              }}
              onMouseLeave={(e) => {
                if (selectedSession?.id !== session.id) {
                  e.currentTarget.style.backgroundColor = "transparent";
                }
              }}
            >
              <div className="flex items-center justify-between gap-2">
                <span
                  className="text-xs font-mono truncate"
                  style={{ color: "var(--accent)" }}
                  title={session.id}
                >
                  {session.id.slice(0, 8)}...
                </span>
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    copyId(session.id);
                  }}
                  className="text-xs px-1 rounded cursor-pointer shrink-0"
                  style={{
                    color: "var(--text-muted)",
                    backgroundColor: "var(--bg-tertiary)",
                  }}
                  title="Copy session ID"
                >
                  copy
                </button>
              </div>
              <div
                className="text-xs mt-0.5 truncate"
                style={{ color: "var(--text-secondary)" }}
              >
                {session.project}
              </div>
              <div
                className="text-xs mt-0.5 truncate"
                style={{ color: "var(--text-muted)" }}
              >
                {session.first_message || "(no preview)"}
              </div>
              <div
                className="flex items-center gap-2 mt-1 text-xs"
                style={{ color: "var(--text-muted)" }}
              >
                <span>{formatDate(session.timestamp)}</span>
                <span>{session.message_count} msgs</span>
                <span>{formatSize(session.size_bytes)}</span>
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Main content - chat view */}
      <div className="flex-1 overflow-hidden flex flex-col">
        {selectedSession ? (
          <>
            <div
              className="px-4 py-2 border-b flex items-center gap-3 shrink-0"
              style={{
                backgroundColor: "var(--bg-secondary)",
                borderColor: "var(--border)",
              }}
            >
              <span
                className="text-xs font-mono"
                style={{ color: "var(--accent)" }}
              >
                {selectedSession.id}
              </span>
              <span
                className="text-xs"
                style={{ color: "var(--text-muted)" }}
              >
                {selectedSession.project}
              </span>
              <span
                className="text-xs"
                style={{ color: "var(--text-muted)" }}
              >
                {formatDate(selectedSession.timestamp)}
              </span>
            </div>
            <div className="flex-1 overflow-y-auto">
              {loadingMessages ? (
                <div
                  className="p-4 text-xs text-center"
                  style={{ color: "var(--text-muted)" }}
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
            style={{ color: "var(--text-muted)" }}
          >
            Select a session to view
          </div>
        )}
      </div>
    </div>
  );
}

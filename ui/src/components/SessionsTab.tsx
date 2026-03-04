import { ChevronLeft, ChevronRight, Copy, Loader2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { listSessions, loadSession } from "../hooks/useTauri";
import type { ProviderId, SessionEntry, SessionMessage } from "../types";
import { ChatView } from "./ChatView";
import { ErrorBanner } from "./ErrorBanner";
import { SearchFilter } from "./SearchFilter";

const PAGE_SIZE = 50;

function formatSessionDate(ts: string | null): string {
  if (!ts) return "";
  try {
    const d = new Date(ts);
    return `${d.toLocaleDateString()} ${d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
  } catch {
    return ts;
  }
}

function formatByteSize(bytes: number): string {
  if (bytes < 1024) return `${bytes}B`;
  if (bytes < 1048576) return `${(bytes / 1024).toFixed(1)}KB`;
  return `${(bytes / 1048576).toFixed(1)}MB`;
}

function sessionMatchesFilter(session: SessionEntry, query: string): boolean {
  const lower = query.toLowerCase();
  return (
    session.id.toLowerCase().includes(lower) ||
    session.project.toLowerCase().includes(lower) ||
    (session.first_message?.toLowerCase().includes(lower) ?? false)
  );
}

interface SessionCardProps {
  session: SessionEntry;
  isSelected: boolean;
  onSelect: (session: SessionEntry) => void;
  onCopyId: (id: string) => void;
}

function SessionCard({ session, isSelected, onSelect, onCopyId }: SessionCardProps) {
  const cardClassName = isSelected ? "bg-accent border-primary" : "hover:bg-accent/50";

  function handleCopyClick(e: React.MouseEvent) {
    e.stopPropagation();
    onCopyId(session.id);
  }

  return (
    <Card
      size="sm"
      onClick={() => onSelect(session)}
      className={`cursor-pointer transition-colors ${cardClassName}`}
    >
      <CardHeader>
        <div className="flex items-center justify-between gap-2">
          <CardTitle
            className="font-mono truncate text-sm max-w-[220px] overflow-hidden"
            title={session.id}
          >
            {session.id}
          </CardTitle>
          <Button
            variant="ghost"
            size="sm"
            onClick={handleCopyClick}
            className="p-1 hover:cursor-pointer hover:border"
            title="Copy session ID"
          >
            <Copy className="h-2 w-2" />
          </Button>
        </div>
        <CardDescription className="truncate text-xs">{session.project}</CardDescription>
      </CardHeader>
      <CardContent>
        <div className="text-xs truncate italic">{session.first_message || "(no preview)"}</div>
        <div className="flex items-center gap-1 mt-1.5 text-xs">
          <span>{formatSessionDate(session.timestamp)}</span>
          <span>·</span>
          <span>{session.message_count} msgs</span>
          <span>·</span>
          <span>{formatByteSize(session.size_bytes)}</span>
        </div>
      </CardContent>
    </Card>
  );
}

interface PaginationBarProps {
  currentPage: number;
  totalPages: number;
  onPrevious: () => void;
  onNext: () => void;
}

function PaginationBar({ currentPage, totalPages, onPrevious, onNext }: PaginationBarProps) {
  if (totalPages <= 1) return null;

  return (
    <div className="flex items-center justify-between px-3 py-2 border-t shrink-0">
      <Button variant="ghost" size="sm" onClick={onPrevious} disabled={currentPage === 0}>
        <ChevronLeft className="h-4 w-4" />
      </Button>
      <span className="text-xs">
        {currentPage + 1} / {totalPages}
      </span>
      <Button variant="ghost" size="sm" onClick={onNext} disabled={currentPage >= totalPages - 1}>
        <ChevronRight className="h-4 w-4" />
      </Button>
    </div>
  );
}

interface SessionListBodyProps {
  loading: boolean;
  filteredSessions: SessionEntry[];
  paginatedSessions: SessionEntry[];
  selectedSession: SessionEntry | null;
  onSelectSession: (session: SessionEntry) => void;
  onCopyId: (id: string) => void;
}

function SessionListBody({
  loading,
  filteredSessions,
  paginatedSessions,
  selectedSession,
  onSelectSession,
  onCopyId,
}: SessionListBodyProps) {
  if (loading) {
    return (
      <div className="flex flex-col items-center justify-center gap-2 p-6 text-sm text-muted-foreground">
        <Loader2 className="h-5 w-5 animate-spin" />
        <span>Loading sessions...</span>
      </div>
    );
  }

  if (filteredSessions.length === 0) {
    return <div className="p-4 text-sm text-center">No sessions found</div>;
  }

  return (
    <>
      {paginatedSessions.map((session) => (
        <SessionCard
          key={session.id}
          session={session}
          isSelected={selectedSession?.id === session.id}
          onSelect={onSelectSession}
          onCopyId={onCopyId}
        />
      ))}
    </>
  );
}

interface MainContentProps {
  selectedSession: SessionEntry | null;
  messages: SessionMessage[];
  loadingMessages: boolean;
}

function SessionChatArea({ loading, messages }: { loading: boolean; messages: SessionMessage[] }) {
  if (loading) {
    return <div className="p-4 text-sm text-center">Loading session...</div>;
  }
  return <ChatView messages={messages} />;
}

function MainContent({ selectedSession, messages, loadingMessages }: MainContentProps) {
  if (!selectedSession) {
    return (
      <div className="flex items-center justify-center h-full text-sm">
        Select a session to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0">
        <span className="text-sm font-mono">{selectedSession.id}</span>
        <span className="text-sm">{selectedSession.project}</span>
        <span className="text-sm">{formatSessionDate(selectedSession.timestamp)}</span>
      </div>
      <div className="flex-1 overflow-y-auto">
        <SessionChatArea loading={loadingMessages} messages={messages} />
      </div>
    </>
  );
}

interface Props {
  providerId: ProviderId;
}

export function SessionsTab({ providerId }: Props) {
  const [sessions, setSessions] = useState<SessionEntry[]>([]);
  const [selectedSession, setSelectedSession] = useState<SessionEntry | null>(null);
  const [messages, setMessages] = useState<SessionMessage[]>([]);
  const [filter, setFilter] = useState("");
  const [page, setPage] = useState(0);
  const [loading, setLoading] = useState(false);
  const [loadingMessages, setLoadingMessages] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [messageError, setMessageError] = useState<string | null>(null);

  useEffect(() => {
    if (!providerId) return;
    setSelectedSession(null);
    setMessages([]);
    setMessageError(null);
    setFilter("");
    setPage(0);
    setLoading(true);
    setError(null);
    listSessions(providerId)
      .then(setSessions)
      .catch((e) => {
        setSessions([]);
        setError(`Failed to load sessions: ${e}`);
      })
      .finally(() => setLoading(false));
  }, [providerId]);

  useEffect(() => {
    setPage(0);
  }, [filter]);

  const filteredSessions = useMemo(() => {
    const trimmed = filter.trim();
    if (!trimmed) return sessions;
    return sessions.filter((s) => sessionMatchesFilter(s, trimmed));
  }, [sessions, filter]);

  const totalPages = Math.max(1, Math.ceil(filteredSessions.length / PAGE_SIZE));
  const paginatedSessions = useMemo(() => {
    const start = page * PAGE_SIZE;
    return filteredSessions.slice(start, start + PAGE_SIZE);
  }, [filteredSessions, page]);

  async function handleSelectSession(session: SessionEntry) {
    setSelectedSession(session);
    setLoadingMessages(true);
    setMessageError(null);
    try {
      const msgs = await loadSession(providerId, session.path);
      setMessages(msgs);
    } catch (e) {
      setMessages([]);
      setMessageError(`Failed to load session: ${e}`);
    } finally {
      setLoadingMessages(false);
    }
  }

  function handleCopyId(id: string) {
    navigator.clipboard.writeText(id);
  }

  function goToPreviousPage() {
    setPage((p) => Math.max(0, p - 1));
  }

  function goToNextPage() {
    setPage((p) => Math.min(totalPages - 1, p + 1));
  }

  return (
    <div className="flex flex-col h-full">
      {error && <ErrorBanner message={error} />}
      <div className="flex flex-1 overflow-hidden">
        <div className="w-80 shrink-0 flex flex-col border-r overflow-hidden">
          <SearchFilter
            value={filter}
            onChange={setFilter}
            placeholder="Filter sessions..."
            resultCount={filteredSessions.length}
          />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            <SessionListBody
              loading={loading}
              filteredSessions={filteredSessions}
              paginatedSessions={paginatedSessions}
              selectedSession={selectedSession}
              onSelectSession={handleSelectSession}
              onCopyId={handleCopyId}
            />
          </div>
          <PaginationBar
            currentPage={page}
            totalPages={totalPages}
            onPrevious={goToPreviousPage}
            onNext={goToNextPage}
          />
        </div>
        <div className="flex-1 overflow-hidden flex flex-col">
          {messageError && <ErrorBanner message={messageError} />}
          <MainContent
            selectedSession={selectedSession}
            messages={messages}
            loadingMessages={loadingMessages}
          />
        </div>
      </div>
    </div>
  );
}

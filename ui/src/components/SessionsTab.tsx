import {
  Check,
  ChevronLeft,
  ChevronRight,
  Copy,
  Loader2,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";

import { listSessions, loadSession, searchSessions } from "../hooks/useTauri";
import type { ContentSearchResult, ProviderId, SessionEntry, SessionMessage } from "../types";
import { ChatView } from "./ChatView";
import { FileActions } from "./FileActions";
import { ErrorBanner } from "./ErrorBanner";
import { getMessageDisplayType, MessageTypeFilter } from "./MessageTypeFilter";
import { ProjectFilter } from "./ProjectFilter";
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
  onReload: (session: SessionEntry) => void;
  matchInfo?: ContentSearchResult;
}

function SessionCard({
  session,
  isSelected,
  onSelect,
  onCopyId,
  onReload,
  matchInfo,
}: SessionCardProps) {
  const cardClassName = isSelected ? "bg-accent border-primary" : "hover:bg-accent/50";
  const [copied, setCopied] = useState(false);
  const [spinning, setSpinning] = useState(false);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout>>(undefined);
  const spinTimerRef = useRef<ReturnType<typeof setTimeout>>(undefined);

  function handleCopyClick(e: React.MouseEvent) {
    e.stopPropagation();
    onCopyId(session.id);
    clearTimeout(copyTimerRef.current);
    setCopied(true);
    copyTimerRef.current = setTimeout(() => setCopied(false), 1000);
  }

  function handleReloadClick(e: React.MouseEvent) {
    e.stopPropagation();
    onReload(session);
    clearTimeout(spinTimerRef.current);
    setSpinning(true);
    spinTimerRef.current = setTimeout(() => setSpinning(false), 1000);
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
          <div className="flex items-center border rounded-md">
            <Button
              variant="ghost"
              size="sm"
              onClick={handleCopyClick}
              className="p-1 hover:cursor-pointer rounded-r-none"
              title="Copy session ID"
            >
              {copied ? <Check className="h-2 w-2 text-green-500" /> : <Copy className="h-2 w-2" />}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              onClick={handleReloadClick}
              className="p-1 hover:cursor-pointer rounded-l-none border-l"
              title="Reload session from disk"
            >
              <RefreshCw className={`h-2 w-2 ${spinning ? "animate-spin" : ""}`} />
            </Button>
          </div>
        </div>
        <CardDescription className="truncate text-xs">{session.project}</CardDescription>
      </CardHeader>
      <CardContent>
        {matchInfo ? (
          <>
            <div className="text-xs flex items-center gap-1.5 mb-1 text-primary">
              <Search className="h-3 w-3 shrink-0" />
              <span>
                {matchInfo.match_count} match{matchInfo.match_count !== 1 ? "es" : ""}
              </span>
            </div>
            {matchInfo.snippet && (
              <div className="text-xs line-clamp-2 mb-1 text-muted-foreground">
                {matchInfo.snippet}
              </div>
            )}
          </>
        ) : (
          <div className="text-xs truncate italic">{session.first_message || "(no preview)"}</div>
        )}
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
  onReload: (session: SessionEntry) => void;
  searchMatchMap: Map<string, ContentSearchResult> | null;
}

function SessionListBody({
  loading,
  filteredSessions,
  paginatedSessions,
  selectedSession,
  onSelectSession,
  onCopyId,
  onReload,
  searchMatchMap,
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
          onReload={onReload}
          matchInfo={searchMatchMap?.get(session.id)}
        />
      ))}
    </>
  );
}

interface MainContentProps {
  selectedSession: SessionEntry | null;
  messages: SessionMessage[];
  filteredMessages: SessionMessage[];
  loadingMessages: boolean;
  messageTypeFilter: Set<string>;
  onMessageTypeFilterChange: (types: Set<string>) => void;
}

function SessionChatArea({ loading, messages }: { loading: boolean; messages: SessionMessage[] }) {
  if (loading) {
    return <div className="p-4 text-sm text-center">Loading session...</div>;
  }
  return <ChatView messages={messages} />;
}

function MainContent({
  selectedSession,
  messages,
  filteredMessages,
  loadingMessages,
  messageTypeFilter,
  onMessageTypeFilterChange,
}: MainContentProps) {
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
        <FileActions path={selectedSession.path} />
      </div>
      <MessageTypeFilter
        messages={messages}
        selectedTypes={messageTypeFilter}
        onSelectionChange={onMessageTypeFilterChange}
      />
      <div className="flex-1 overflow-y-auto">
        <SessionChatArea loading={loadingMessages} messages={filteredMessages} />
      </div>
    </>
  );
}

interface ContentSearchBarProps {
  searchQuery: string;
  onSearchQueryChange: (value: string) => void;
  searchResults: ContentSearchResult[] | null;
  searching: boolean;
  onSearch: () => void;
  onClear: () => void;
}

function ContentSearchBar({
  searchQuery,
  onSearchQueryChange,
  searchResults,
  searching,
  onSearch,
  onClear,
}: ContentSearchBarProps) {
  return (
    <div className="px-3 py-2 border-b shrink-0 space-y-1.5">
      <form
        className="flex items-center gap-1.5"
        onSubmit={(e) => {
          e.preventDefault();
          onSearch();
        }}
      >
        <Input
          type="text"
          value={searchQuery}
          onChange={(e) => onSearchQueryChange(e.target.value)}
          placeholder="Search in sessions..."
          className="text-sm flex-1"
        />
        {searchResults !== null ? (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={onClear}
            className="h-8 w-8 p-0 shrink-0"
            title="Clear search"
          >
            <X className="h-4 w-4" />
          </Button>
        ) : (
          <Button
            type="submit"
            variant="ghost"
            size="sm"
            disabled={searching || !searchQuery.trim()}
            className="h-8 w-8 p-0 shrink-0"
            title="Search content"
          >
            {searching ? (
              <Loader2 className="h-4 w-4 animate-spin" />
            ) : (
              <Search className="h-4 w-4" />
            )}
          </Button>
        )}
      </form>
      {searching && (
        <div className="text-xs text-muted-foreground">Searching session content...</div>
      )}
      {searchResults !== null && !searching && (
        <div className="text-xs text-muted-foreground">
          {searchResults.length} session{searchResults.length !== 1 ? "s" : ""} matched
        </div>
      )}
    </div>
  );
}

interface Props {
  providerId: ProviderId;
  hasSessionSearch: boolean;
}

export function SessionsTab({ providerId, hasSessionSearch }: Props) {
  const [sessions, setSessions] = useState<SessionEntry[]>([]);
  const [selectedSession, setSelectedSession] = useState<SessionEntry | null>(null);
  const [messages, setMessages] = useState<SessionMessage[]>([]);
  const [filter, setFilter] = useState("");
  const [page, setPage] = useState(0);
  const [loading, setLoading] = useState(false);
  const [loadingMessages, setLoadingMessages] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [messageError, setMessageError] = useState<string | null>(null);
  const [messageTypeFilter, setMessageTypeFilter] = useState<Set<string>>(new Set());

  const [projectFilter, setProjectFilter] = useState("");

  // Content search state
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<ContentSearchResult[] | null>(null);
  const [searching, setSearching] = useState(false);

  useEffect(() => {
    if (!providerId) return;
    setSelectedSession(null);
    setMessages([]);
    setMessageError(null);
    setFilter("");
    setProjectFilter("");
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
  }, [filter, projectFilter, searchResults]);

  // Build a lookup map from search results for quick access
  const searchMatchMap = useMemo(() => {
    if (!searchResults) return null;
    const map = new Map<string, ContentSearchResult>();
    for (const r of searchResults) {
      map.set(r.session_id, r);
    }
    return map;
  }, [searchResults]);

  const projects = useMemo(() => [...new Set(sessions.map((s) => s.project))].sort(), [sessions]);

  const filteredSessions = useMemo(() => {
    let list = sessions;

    // Apply project filter
    if (projectFilter) {
      list = list.filter((s) => s.project === projectFilter);
    }

    // Apply content search filter (by session ID)
    if (searchMatchMap) {
      list = list.filter((s) => searchMatchMap.has(s.id));
    }

    // Apply title/project filter on top
    const trimmed = filter.trim();
    if (trimmed) {
      list = list.filter((s) => sessionMatchesFilter(s, trimmed));
    }

    return list;
  }, [sessions, filter, projectFilter, searchMatchMap]);

  const totalPages = Math.max(1, Math.ceil(filteredSessions.length / PAGE_SIZE));
  const paginatedSessions = useMemo(() => {
    const start = page * PAGE_SIZE;
    return filteredSessions.slice(start, start + PAGE_SIZE);
  }, [filteredSessions, page]);

  async function handleSelectSession(session: SessionEntry) {
    setSelectedSession(session);
    setLoadingMessages(true);
    setMessageError(null);
    setMessageTypeFilter(new Set());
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

  async function handleReloadSession(session: SessionEntry) {
    setSelectedSession(session);
    setLoadingMessages(true);
    setMessageError(null);
    try {
      const msgs = await loadSession(providerId, session.path);
      setMessages(msgs);
    } catch (e) {
      setMessages([]);
      setMessageError(`Failed to reload session: ${e}`);
    } finally {
      setLoadingMessages(false);
    }
  }

  const filteredByType = useMemo(() => {
    if (messageTypeFilter.size === 0) return messages;
    return messages.filter((msg) => messageTypeFilter.has(getMessageDisplayType(msg)));
  }, [messages, messageTypeFilter]);

  const handleSearch = useCallback(async () => {
    const q = searchQuery.trim();
    if (!q || !providerId) return;
    setSearching(true);
    try {
      const results = await searchSessions(providerId, q);
      setSearchResults(results);
    } catch {
      setSearchResults([]);
    } finally {
      setSearching(false);
    }
  }, [searchQuery, providerId]);

  const clearSearch = useCallback(() => {
    setSearchQuery("");
    setSearchResults(null);
  }, []);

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
          <ProjectFilter projects={projects} value={projectFilter} onChange={setProjectFilter} />

          {hasSessionSearch && (
            <ContentSearchBar
              searchQuery={searchQuery}
              onSearchQueryChange={setSearchQuery}
              searchResults={searchResults}
              searching={searching}
              onSearch={handleSearch}
              onClear={clearSearch}
            />
          )}

          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            <SessionListBody
              loading={loading}
              filteredSessions={filteredSessions}
              paginatedSessions={paginatedSessions}
              selectedSession={selectedSession}
              onSelectSession={handleSelectSession}
              onCopyId={handleCopyId}
              onReload={handleReloadSession}
              searchMatchMap={searchMatchMap}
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
            filteredMessages={filteredByType}
            loadingMessages={loadingMessages}
            messageTypeFilter={messageTypeFilter}
            onMessageTypeFilterChange={setMessageTypeFilter}
          />
        </div>
      </div>
    </div>
  );
}

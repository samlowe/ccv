import { useEffect, useMemo, useState, useRef } from "react";

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { useProjectFilter } from "../hooks/useProjectFilter";
import { listSkills, listSkillFiles } from "../hooks/useTauri";
import type { ProviderId, SkillEntry, SkillFileEntry } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { FileActions } from "./FileActions";
import { MarkdownViewer } from "./MarkdownViewer";
import { SearchFilter } from "./SearchFilter";
import { SourceFilter } from "./SourceFilter";

interface Props {
  providerId: ProviderId;
}

function skillMatchesFilter(skill: SkillEntry, query: string): boolean {
  const lower = query.toLowerCase();
  return (
    skill.name.toLowerCase().includes(lower) ||
    (skill.description?.toLowerCase().includes(lower) ?? false) ||
    skill.content.toLowerCase().includes(lower)
  );
}

function filterSkills(skills: SkillEntry[], filter: string): SkillEntry[] {
  if (!filter.trim()) return skills;
  return skills.filter((s) => skillMatchesFilter(s, filter));
}

interface SkillListItemProps {
  skill: SkillEntry;
  isSelected: boolean;
  onSelect: () => void;
}

function SkillListItem({ skill, isSelected, onSelect }: SkillListItemProps) {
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
        <CardTitle>{skill.name}</CardTitle>
        {skill.description && (
          <CardDescription className="text-xs truncate">{skill.description}</CardDescription>
        )}
      </CardHeader>
      <CardContent>
        <p className="text-xs text-muted-foreground truncate">{skill.path}</p>
      </CardContent>
    </Card>
  );
}

function SkillsListBody({
  loading,
  filteredSkills,
  selectedSkill,
  onSelectSkill,
}: {
  loading: boolean;
  filteredSkills: SkillEntry[];
  selectedSkill: SkillEntry | null;
  onSelectSkill: (skill: SkillEntry) => void;
}) {
  if (loading) {
    return <div className="p-4 text-sm text-center text-muted-foreground">Loading skills...</div>;
  }

  if (filteredSkills.length === 0) {
    return <div className="p-4 text-sm text-center text-muted-foreground">No skills found</div>;
  }

  return (
    <>
      {filteredSkills.map((skill) => (
        <SkillListItem
          key={skill.path}
          skill={skill}
          isSelected={selectedSkill?.path === skill.path}
          onSelect={() => onSelectSkill(skill)}
        />
      ))}
    </>
  );
}

function isMarkdownFile(name: string): boolean {
  const lower = name.toLowerCase();
  return lower.endsWith(".md") || lower.endsWith(".mdx") || lower.endsWith(".markdown");
}

function CodeViewer({ content }: { content: string }) {
  return (
    <div className="p-4 overflow-auto h-full">
      <pre
        className="rounded p-3 text-xs font-mono overflow-x-auto"
        style={{
          backgroundColor: "var(--md-code-bg)",
          color: "var(--md-foreground)",
        }}
      >
        <code>{content}</code>
      </pre>
    </div>
  );
}

function SkillFileBadges({
  files,
  activeFile,
  onSelect,
}: {
  files: SkillFileEntry[];
  activeFile: SkillFileEntry | null;
  onSelect: (file: SkillFileEntry) => void;
}) {
  const [expanded, setExpanded] = useState(false);
  const contentRef = useRef<HTMLDivElement>(null);
  const [overflows, setOverflows] = useState(false);

  useEffect(() => {
    const el = contentRef.current;
    if (!el) return;
    // Check if content overflows a single row
    setOverflows(el.scrollHeight > el.clientHeight + 2);
  }, [files]);

  if (files.length <= 1) return null;

  return (
    <div className="border-b border-border bg-muted/30 shrink-0 relative">
      <div
        ref={contentRef}
        className={`px-4 py-1.5 flex items-start gap-1.5 flex-wrap overflow-y-auto transition-[max-height] duration-200 ${overflows ? "pr-16" : ""}`}
        style={{ maxHeight: expanded ? "50vh" : "1.75rem" }}
      >
        {files.map((file) => {
          const isActive = activeFile?.path === file.path;
          return (
            <button
              key={file.path}
              onClick={() => onSelect(file)}
              className={`px-2 py-0.5 text-xs font-mono rounded-md transition-colors shrink-0 ${
                isActive
                  ? "bg-primary text-primary-foreground"
                  : "bg-muted text-muted-foreground hover:bg-accent hover:text-foreground"
              }`}
              title={file.path}
            >
              {file.name}
            </button>
          );
        })}
      </div>
      {overflows && (
        <button
          onClick={() => setExpanded((v) => !v)}
          className="absolute right-2 top-1 px-1.5 py-0.5 text-[10px] text-muted-foreground hover:text-foreground bg-muted/80 hover:bg-accent rounded transition-colors backdrop-blur-sm"
        >
          {expanded ? "\u25B2 Less" : `\u25BC ${files.length}`}
        </button>
      )}
    </div>
  );
}

function SkillDetailPanel({ skill }: { skill: SkillEntry | null }) {
  const [files, setFiles] = useState<SkillFileEntry[]>([]);
  const [activeFile, setActiveFile] = useState<SkillFileEntry | null>(null);

  useEffect(() => {
    if (!skill) {
      setFiles([]);
      setActiveFile(null);
      return;
    }

    let cancelled = false;
    listSkillFiles(skill.path)
      .then((entries) => {
        if (cancelled) return;
        if (entries.length > 1) {
          setFiles(entries);
          const main = entries.find((f) => f.is_main) ?? entries[0];
          setActiveFile(main);
        } else {
          // Single file or no files — just show the skill content directly
          setFiles([]);
          setActiveFile(null);
        }
      })
      .catch(() => {
        if (cancelled) return;
        setFiles([]);
        setActiveFile(null);
      });
    return () => {
      cancelled = true;
    };
  }, [skill?.path]);

  if (!skill) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select a skill to view
      </div>
    );
  }

  const displayFile = activeFile;
  const displayContent = displayFile ? displayFile.content : skill.content;
  const displayPath = displayFile ? displayFile.path : skill.path;
  const showAsMarkdown = displayFile ? isMarkdownFile(displayFile.name) : true;

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
        <span className="text-sm font-semibold text-foreground">{skill.name}</span>
        <span className="text-sm font-mono truncate text-muted-foreground" title={displayPath}>
          {displayPath}
        </span>
        <FileActions path={displayPath} showOpen />
      </div>
      <SkillFileBadges files={files} activeFile={activeFile} onSelect={setActiveFile} />
      <div className="flex-1 overflow-y-auto">
        {showAsMarkdown ? (
          <MarkdownViewer
            content={displayContent}
            frontmatter={displayFile?.is_main ? skill.frontmatter : undefined}
          />
        ) : (
          <CodeViewer content={displayContent} />
        )}
      </div>
    </>
  );
}

export function SkillsTab({ providerId }: Props) {
  const [skills, setSkills] = useState<SkillEntry[]>([]);
  const [selectedSkill, setSelectedSkill] = useState<SkillEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [projectFilter, setProjectFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!providerId) return;
    setSelectedSkill(null);
    setFilter("");
    setProjectFilter("");
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    setError(null);
    listSkills(providerId)
      .then((entries) => {
        if (cancelled) return;
        setSkills(entries);
      })
      .catch((e) => {
        if (cancelled) return;
        setSkills([]);
        setError(`Failed to load skills: ${e}`);
      })
      .finally(() => {
        if (cancelled) return;
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [providerId]);

  const { projects, filtered: projectFiltered } = useProjectFilter(skills, projectFilter);

  const filteredSkills = useMemo(
    () => filterSkills(projectFiltered, filter),
    [projectFiltered, filter]
  );

  return (
    <div className="flex flex-col h-full">
      {error && <ErrorBanner message={error} />}
      <div className="flex flex-1 overflow-hidden">
        <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
          <SearchFilter
            value={filter}
            onChange={setFilter}
            placeholder="Filter skills..."
            resultCount={filteredSkills.length}
          />
          <SourceFilter projects={projects} value={projectFilter} onChange={setProjectFilter} />
          <div className="flex-1 overflow-y-auto p-2 space-y-2">
            <SkillsListBody
              loading={loading}
              filteredSkills={filteredSkills}
              selectedSkill={selectedSkill}
              onSelectSkill={setSelectedSkill}
            />
          </div>
        </div>

        <div className="flex-1 overflow-hidden flex flex-col">
          <SkillDetailPanel skill={selectedSkill} />
        </div>
      </div>
    </div>
  );
}

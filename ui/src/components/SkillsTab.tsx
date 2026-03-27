import { useEffect, useMemo, useState } from "react";

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

import { listSkills } from "../hooks/useTauri";
import type { ProviderId, SkillEntry } from "../types";
import { ErrorBanner } from "./ErrorBanner";
import { FileActions } from "./FileActions";
import { MarkdownViewer } from "./MarkdownViewer";
import { SearchFilter } from "./SearchFilter";
import { ALL_SOURCES, SourceFilter } from "./SourceFilter";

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

function SkillDetailPanel({ skill }: { skill: SkillEntry | null }) {
  if (!skill) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Select a skill to view
      </div>
    );
  }

  return (
    <>
      <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
        <span className="text-sm font-semibold text-foreground">{skill.name}</span>
        <span className="text-sm font-mono truncate text-muted-foreground" title={skill.path}>
          {skill.path}
        </span>
      </div>
      <div className="flex-1 overflow-y-auto relative">
        <FileActions path={skill.path} showOpen />
        <MarkdownViewer content={skill.content} frontmatter={skill.frontmatter} />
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

  const projects = useMemo(
    () => [...new Set(skills.map((s) => s.project).filter((p) => p !== ""))].sort(),
    [skills]
  );

  const filteredSkills = useMemo(() => {
    let list =
      projectFilter === ALL_SOURCES
        ? skills
        : projectFilter
          ? skills.filter((s) => s.project === projectFilter)
          : skills.filter((s) => s.project === "");
    return filterSkills(list, filter);
  }, [skills, filter, projectFilter]);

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

import { useState, useEffect, useMemo } from "react";
import { listSkills } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import { MarkdownViewer } from "./MarkdownViewer";
import type { SkillEntry } from "../types";

interface Props {
  claudePath: string;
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
  const rowClass = isSelected ? "bg-accent" : "bg-transparent hover:bg-accent/50";

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={onSelect}
      onKeyDown={(e) => e.key === "Enter" && onSelect()}
      className={`px-3 py-2 cursor-pointer border-b border-border ${rowClass}`}
    >
      <div className="text-sm font-semibold text-foreground">{skill.name}</div>
      {skill.description && (
        <div className="text-sm mt-0.5 truncate text-muted-foreground">{skill.description}</div>
      )}
    </div>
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
      <div className="flex-1 overflow-y-auto">
        <MarkdownViewer content={skill.content} frontmatter={skill.frontmatter} />
      </div>
    </>
  );
}

export function SkillsTab({ claudePath }: Props) {
  const [skills, setSkills] = useState<SkillEntry[]>([]);
  const [selectedSkill, setSelectedSkill] = useState<SkillEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!claudePath) return;
    let cancelled = false;
    Promise.resolve().then(() => {
      if (!cancelled) setLoading(true);
    });
    listSkills(claudePath)
      .then((entries) => {
        if (cancelled) return;
        setSkills(entries);
      })
      .catch(() => {
        if (cancelled) return;
        setSkills([]);
      })
      .finally(() => {
        if (cancelled) return;
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [claudePath]);

  const filteredSkills = useMemo(() => filterSkills(skills, filter), [skills, filter]);

  return (
    <div className="flex h-full">
      <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
        <SearchFilter
          value={filter}
          onChange={setFilter}
          placeholder="Filter skills..."
          resultCount={filteredSkills.length}
        />
        <div className="flex-1 overflow-y-auto">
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
  );
}

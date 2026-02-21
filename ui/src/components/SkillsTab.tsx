import { useState, useEffect, useMemo } from "react";
import { listSkills } from "../hooks/useTauri";
import { SearchFilter } from "./SearchFilter";
import { MarkdownViewer } from "./MarkdownViewer";
import type { SkillEntry } from "../types";

interface Props {
  claudePath: string;
}

export function SkillsTab({ claudePath }: Props) {
  const [skills, setSkills] = useState<SkillEntry[]>([]);
  const [selectedSkill, setSelectedSkill] = useState<SkillEntry | null>(null);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!claudePath) return;
    setLoading(true);
    listSkills(claudePath)
      .then(setSkills)
      .catch(() => setSkills([]))
      .finally(() => setLoading(false));
  }, [claudePath]);

  const filtered = useMemo(() => {
    if (!filter.trim()) return skills;
    const lower = filter.toLowerCase();
    return skills.filter(
      (s) =>
        s.name.toLowerCase().includes(lower) ||
        (s.description?.toLowerCase().includes(lower) ?? false) ||
        s.content.toLowerCase().includes(lower),
    );
  }, [skills, filter]);

  return (
    <div className="flex h-full">
      {/* Skills list sidebar */}
      <div className="w-72 shrink-0 flex flex-col border-r overflow-hidden bg-sidebar border-border">
        <SearchFilter
          value={filter}
          onChange={setFilter}
          placeholder="Filter skills..."
          resultCount={filtered.length}
        />
        <div className="flex-1 overflow-y-auto">
          {loading && (
            <div className="p-4 text-sm text-center text-muted-foreground">
              Loading skills...
            </div>
          )}
          {!loading && filtered.length === 0 && (
            <div className="p-4 text-sm text-center text-muted-foreground">
              No skills found
            </div>
          )}
          {filtered.map((skill) => (
            <div
              key={skill.path}
              onClick={() => setSelectedSkill(skill)}
              className={`px-3 py-2 cursor-pointer border-b border-border ${
                selectedSkill?.path === skill.path
                  ? "bg-accent"
                  : "bg-transparent hover:bg-accent/50"
              }`}
            >
              <div className="text-sm font-semibold text-foreground">
                {skill.name}
              </div>
              {skill.description && (
                <div className="text-sm mt-0.5 truncate text-muted-foreground">
                  {skill.description}
                </div>
              )}
            </div>
          ))}
        </div>
      </div>

      {/* Main content - markdown viewer */}
      <div className="flex-1 overflow-hidden flex flex-col">
        {selectedSkill ? (
          <>
            <div className="px-4 py-2 border-b flex items-center gap-3 shrink-0 bg-card border-border">
              <span className="text-sm font-semibold text-foreground">
                {selectedSkill.name}
              </span>
              <span
                className="text-sm font-mono truncate text-muted-foreground"
                title={selectedSkill.path}
              >
                {selectedSkill.path}
              </span>
            </div>
            <div className="flex-1 overflow-y-auto">
              <MarkdownViewer
                content={selectedSkill.content}
                frontmatter={selectedSkill.frontmatter}
              />
            </div>
          </>
        ) : (
          <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
            Select a skill to view
          </div>
        )}
      </div>
    </div>
  );
}

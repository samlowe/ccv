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
      <div
        className="w-72 shrink-0 flex flex-col border-r overflow-hidden"
        style={{
          backgroundColor: "var(--sidebar)",
          borderColor: "var(--border)",
        }}
      >
        <SearchFilter
          value={filter}
          onChange={setFilter}
          placeholder="Filter skills..."
          resultCount={filtered.length}
        />
        <div className="flex-1 overflow-y-auto">
          {loading && (
            <div
              className="p-4 text-sm text-center"
              style={{ color: "var(--muted-foreground)" }}
            >
              Loading skills...
            </div>
          )}
          {!loading && filtered.length === 0 && (
            <div
              className="p-4 text-sm text-center"
              style={{ color: "var(--muted-foreground)" }}
            >
              No skills found
            </div>
          )}
          {filtered.map((skill) => (
            <div
              key={skill.path}
              onClick={() => setSelectedSkill(skill)}
              className="px-3 py-2 cursor-pointer border-b"
              style={{
                backgroundColor:
                  selectedSkill?.path === skill.path
                    ? "var(--sidebar-item-active)"
                    : "transparent",
                borderColor: "var(--border)",
              }}
              onMouseEnter={(e) => {
                if (selectedSkill?.path !== skill.path) {
                  e.currentTarget.style.backgroundColor =
                    "var(--sidebar-item-hover)";
                }
              }}
              onMouseLeave={(e) => {
                if (selectedSkill?.path !== skill.path) {
                  e.currentTarget.style.backgroundColor = "transparent";
                }
              }}
            >
              <div
                className="text-sm font-semibold"
                style={{ color: "var(--foreground)" }}
              >
                {skill.name}
              </div>
              {skill.description && (
                <div
                  className="text-sm mt-0.5 truncate"
                  style={{ color: "var(--muted-foreground)" }}
                >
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
            <div
              className="px-4 py-2 border-b flex items-center gap-3 shrink-0"
              style={{
                backgroundColor: "var(--card)",
                borderColor: "var(--border)",
              }}
            >
              <span
                className="text-sm font-semibold"
                style={{ color: "var(--foreground)" }}
              >
                {selectedSkill.name}
              </span>
              <span
                className="text-sm font-mono truncate"
                style={{ color: "var(--muted-foreground)" }}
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
          <div
            className="flex items-center justify-center h-full text-sm"
            style={{ color: "var(--muted-foreground)" }}
          >
            Select a skill to view
          </div>
        )}
      </div>
    </div>
  );
}

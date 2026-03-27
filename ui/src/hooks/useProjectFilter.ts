import { useMemo } from "react";
import { ALL_SOURCES } from "../components/SourceFilter";

/**
 * Shared hook for filtering items by project using the SourceFilter dropdown.
 * Extracts unique project names from items and filters based on the selected project.
 */
export function useProjectFilter<T extends { project: string }>(
  items: T[],
  projectFilter: string
): { projects: string[]; filtered: T[] } {
  const projects = useMemo(
    () => [...new Set(items.map((i) => i.project).filter((p) => p !== ""))].sort(),
    [items]
  );

  const filtered = useMemo(
    () =>
      projectFilter === ALL_SOURCES
        ? items
        : projectFilter
          ? items.filter((i) => i.project === projectFilter)
          : items.filter((i) => i.project === ""),
    [items, projectFilter]
  );

  return { projects, filtered };
}

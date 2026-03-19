import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

const ALL_PROJECTS = "__all__";

interface ProjectFilterProps {
  projects: string[];
  value: string;
  onChange: (project: string) => void;
}

export function ProjectFilter({ projects, value, onChange }: ProjectFilterProps) {
  if (projects.length <= 1) return null;

  return (
    <div className="px-3 py-2 border-b shrink-0 border-border">
      <Select
        value={value || ALL_PROJECTS}
        onValueChange={(v) => onChange(v === ALL_PROJECTS ? "" : v)}
      >
        <SelectTrigger size="sm" className="w-full text-xs">
          <SelectValue placeholder="All projects" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={ALL_PROJECTS}>All projects</SelectItem>
          {projects.map((p) => (
            <SelectItem key={p} value={p}>
              {p}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}

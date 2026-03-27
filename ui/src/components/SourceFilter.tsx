import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

const HOME_SOURCE = "__home__";

interface SourceFilterProps {
  projects: string[];
  value: string;
  onChange: (project: string) => void;
}

export function SourceFilter({ projects, value, onChange }: SourceFilterProps) {
  if (projects.length === 0) return null;

  return (
    <div className="px-3 py-2 border-b shrink-0 border-border">
      <Select
        value={value || HOME_SOURCE}
        onValueChange={(v) => onChange(v === HOME_SOURCE ? "" : v)}
      >
        <SelectTrigger size="sm" className="w-full text-xs">
          <SelectValue placeholder="Home" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={HOME_SOURCE}>Home</SelectItem>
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

import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

const HOME_SOURCE = "__home__";
const ALL_SOURCES = "__all__";

export { ALL_SOURCES };

interface SourceFilterProps {
  projects: string[];
  value: string;
  onChange: (project: string) => void;
}

export function SourceFilter({ projects, value, onChange }: SourceFilterProps) {
  if (projects.length === 0) return null;

  const selectValue = value === ALL_SOURCES ? ALL_SOURCES : value || HOME_SOURCE;

  return (
    <div className="px-3 py-2 border-b shrink-0 border-border">
      <Select
        value={selectValue}
        onValueChange={(v) => {
          if (v === ALL_SOURCES) onChange(ALL_SOURCES);
          else if (v === HOME_SOURCE) onChange("");
          else onChange(v);
        }}
      >
        <SelectTrigger size="sm" className="w-full text-xs">
          <SelectValue placeholder="Home" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={ALL_SOURCES}>All</SelectItem>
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

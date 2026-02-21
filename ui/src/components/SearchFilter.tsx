import { Input } from "@/components/ui/input";

interface Props {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  resultCount?: number;
}

export function SearchFilter({ value, onChange, placeholder, resultCount }: Props) {
  return (
    <div
      className="flex items-center gap-2 px-3 py-2 border-b shrink-0"
      style={{ borderColor: "var(--border)" }}
    >
      <Input
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder || "Filter..."}
        className="h-8 text-sm"
      />
      {resultCount !== undefined && (
        <span className="text-sm whitespace-nowrap" style={{ color: "var(--muted-foreground)" }}>
          {resultCount} items
        </span>
      )}
    </div>
  );
}

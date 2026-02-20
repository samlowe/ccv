interface Props {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  resultCount?: number;
}

export function SearchFilter({ value, onChange, placeholder, resultCount }: Props) {
  return (
    <div className="flex items-center gap-2 px-3 py-1.5 border-b shrink-0"
      style={{ borderColor: "var(--border)" }}
    >
      <input
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder || "Filter..."}
        className="text-xs px-2 py-1 rounded border flex-1 outline-none"
        style={{
          backgroundColor: "var(--search-bg)",
          color: "var(--text-primary)",
          borderColor: "var(--search-border)",
        }}
      />
      {resultCount !== undefined && (
        <span className="text-xs" style={{ color: "var(--text-muted)" }}>
          {resultCount} items
        </span>
      )}
    </div>
  );
}

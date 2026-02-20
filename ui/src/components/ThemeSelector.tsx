import type { ThemeName } from "../types";

const THEMES: { id: ThemeName; label: string }[] = [
  { id: "github-light", label: "GitHub Light" },
  { id: "github-dark", label: "GitHub Dark" },
  { id: "vs-code-light", label: "VS Code Light" },
  { id: "vs-code-dark", label: "VS Code Dark" },
  { id: "monokai", label: "Monokai" },
  { id: "tokyo-night", label: "Tokyo Night" },
  { id: "seti-black", label: "Seti Black" },
];

interface Props {
  theme: ThemeName;
  onThemeChange: (theme: ThemeName) => void;
}

export function ThemeSelector({ theme, onThemeChange }: Props) {
  return (
    <select
      value={theme}
      onChange={(e) => onThemeChange(e.target.value as ThemeName)}
      className="text-xs px-2 py-1 rounded border cursor-pointer"
      style={{
        backgroundColor: "var(--bg-tertiary)",
        color: "var(--text-primary)",
        borderColor: "var(--border)",
      }}
    >
      {THEMES.map((t) => (
        <option key={t.id} value={t.id}>
          {t.label}
        </option>
      ))}
    </select>
  );
}

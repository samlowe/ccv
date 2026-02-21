import type { ThemeName } from "../types";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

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
    <Select value={theme} onValueChange={(v) => onThemeChange(v as ThemeName)}>
      <SelectTrigger className="w-[170px]" title="Select markdown theme for code display">
        <SelectValue placeholder="Markdown theme" />
      </SelectTrigger>
      <SelectContent>
        {THEMES.map((t) => (
          <SelectItem key={t.id} value={t.id}>
            {t.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

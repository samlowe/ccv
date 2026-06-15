import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

import type { ProviderId, ProviderInfo } from "../types";

interface Props {
  providers: ProviderInfo[];
  selectedId: ProviderId | null;
  onSelect: (id: ProviderId) => void;
}

function providerLabel(id: ProviderId): string {
  switch (id) {
    case "claude":
      return "Claude Code";
    case "codex":
      return "Codex CLI";
    case "cursor":
      return "Cursor";
    case "gemini":
      return "Gemini CLI";
    case "opencode":
      return "OpenCode";
    case "stratacode":
      return "StrataCode";
    default:
      return id;
  }
}

function displayPath(path: string): string {
  return path ? path.replace(/^\/home\/[^/]+/, "~").replace(/^\/root/, "~") : "";
}

export function ProviderSelector({ providers, selectedId, onSelect }: Props) {
  if (providers.length === 0) {
    return <span className="text-sm text-muted-foreground">No coding assistants detected</span>;
  }

  return (
    <div className="flex items-center gap-1.5">
      <label className="text-sm text-muted-foreground pr-1">Provider</label>
      <Select value={selectedId ?? undefined} onValueChange={(v) => onSelect(v as ProviderId)}>
        <SelectTrigger size="sm" className="min-w-[140px]">
          <SelectValue placeholder="Select provider" />
        </SelectTrigger>
        <SelectContent position="popper" sideOffset={4}>
          {providers.map((p) => (
            <SelectItem key={p.id} value={p.id} title={displayPath(p.home_path)}>
              {providerLabel(p.id)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}

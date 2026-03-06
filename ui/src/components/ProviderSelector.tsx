import { Badge } from "@/components/ui/badge";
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
    case "opencode":
      return "OpenCode";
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
      {providers.map((p) => (
        <button
          key={p.id}
          onClick={() => onSelect(p.id)}
          className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-sm transition-colors ${
            selectedId === p.id
              ? "bg-primary text-primary-foreground"
              : "bg-muted text-muted-foreground hover:bg-accent hover:text-accent-foreground"
          }`}
          title={displayPath(p.home_path)}
        >
          {providerLabel(p.id)}
        </button>
      ))}
    </div>
  );
}

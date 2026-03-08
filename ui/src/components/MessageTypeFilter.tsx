import { Filter } from "lucide-react";
import { useMemo } from "react";

import type { SessionMessage } from "../types";
import { Badge } from "./ui/badge";

/** Derive a human-readable display type from a message's role + message_type. */
export function getMessageDisplayType(msg: SessionMessage): string {
  if (msg.message_type === "tool_use") return "Tool Use";
  if (msg.message_type === "tool_result") return "Tool Result";
  if (msg.role === "user") return "User";
  if (msg.role === "assistant") return "Assistant";
  // Fallback: capitalize the message_type or role
  const raw = msg.message_type || msg.role || "unknown";
  return raw.charAt(0).toUpperCase() + raw.slice(1);
}

interface Props {
  messages: SessionMessage[];
  selectedTypes: Set<string>;
  onSelectionChange: (types: Set<string>) => void;
}

export function MessageTypeFilter({ messages, selectedTypes, onSelectionChange }: Props) {
  const availableTypes = useMemo(() => {
    const types = new Set<string>();
    for (const msg of messages) {
      types.add(getMessageDisplayType(msg));
    }
    // Return sorted for consistent ordering
    return Array.from(types).sort();
  }, [messages]);

  if (availableTypes.length <= 1) return null;

  const allSelected = selectedTypes.size === 0;

  function handleToggle(type: string) {
    const next = new Set(selectedTypes);
    if (next.has(type)) {
      next.delete(type);
    } else {
      next.add(type);
    }
    onSelectionChange(next);
  }

  function handleAllClick() {
    onSelectionChange(new Set());
  }

  return (
    <div className="px-4 py-1.5 border-b flex items-center gap-1.5 shrink-0 flex-wrap">
      <Filter className="h-3 w-3 text-muted-foreground shrink-0" />
      <Badge
        variant={allSelected ? "default" : "outline"}
        className="cursor-pointer select-none text-[11px] px-2 py-0"
        onClick={handleAllClick}
      >
        All
      </Badge>
      {availableTypes.map((type) => {
        const isActive = selectedTypes.has(type);
        return (
          <Badge
            key={type}
            variant={isActive ? "default" : "outline"}
            className="cursor-pointer select-none text-[11px] px-2 py-0"
            onClick={() => handleToggle(type)}
          >
            {type}
          </Badge>
        );
      })}
    </div>
  );
}

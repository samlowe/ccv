import { FileText, FolderOpen } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

import { Button } from "@/components/ui/button";

interface FileActionsProps {
  /** Absolute file path for the content being displayed */
  path: string;
  /** Show the "Open in editor" button (for markdown files like skills/commands) */
  showOpen?: boolean;
}

export function FileActions({ path, showOpen }: FileActionsProps) {
  if (!path) return null;

  return (
    <div className="flex gap-1 ml-auto shrink-0">
      {showOpen && (
        <Button
          variant="ghost"
          size="icon"
          className="h-6 w-6"
          title="Open in editor"
          onClick={() => invoke("open_path", { path })}
        >
          <FileText className="h-3.5 w-3.5" />
        </Button>
      )}
      <Button
        variant="ghost"
        size="icon"
        className="h-6 w-6"
        title="Open containing folder"
        onClick={() => revealItemInDir(path)}
      >
        <FolderOpen className="h-3.5 w-3.5" />
      </Button>
    </div>
  );
}

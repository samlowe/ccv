import { FileText, FolderOpen } from "lucide-react";
import { open } from "@tauri-apps/plugin-shell";

import { Button } from "@/components/ui/button";

interface FileActionsProps {
  /** Absolute file path for the content being displayed */
  path: string;
  /** Show the "Open in editor" button (for markdown files like skills/commands) */
  showOpen?: boolean;
}

function parentDir(filePath: string): string {
  const sep = filePath.includes("\\") ? "\\" : "/";
  const idx = filePath.lastIndexOf(sep);
  return idx > 0 ? filePath.slice(0, idx) : filePath;
}

export function FileActions({ path, showOpen }: FileActionsProps) {
  if (!path) return null;

  return (
    <div className="sticky top-2 float-right mr-2 flex gap-1 z-10">
      {showOpen && (
        <Button
          variant="ghost"
          size="icon"
          className="h-7 w-7 bg-background/80 backdrop-blur-sm border border-border shadow-sm"
          title="Open in editor"
          onClick={() => open(path)}
        >
          <FileText className="h-3.5 w-3.5" />
        </Button>
      )}
      <Button
        variant="ghost"
        size="icon"
        className="h-7 w-7 bg-background/80 backdrop-blur-sm border border-border shadow-sm"
        title="Open containing folder"
        onClick={() => open(parentDir(path))}
      >
        <FolderOpen className="h-3.5 w-3.5" />
      </Button>
    </div>
  );
}

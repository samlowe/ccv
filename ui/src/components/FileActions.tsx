import { FileText, FolderOpen } from "lucide-react";
import { useRef, useState } from "react";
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
  const [openPressed, setOpenPressed] = useState(false);
  const [folderPressed, setFolderPressed] = useState(false);
  const openTimerRef = useRef<ReturnType<typeof setTimeout>>(undefined);
  const folderTimerRef = useRef<ReturnType<typeof setTimeout>>(undefined);

  if (!path) return null;

  function handleOpenClick() {
    invoke("open_path", { path });
    clearTimeout(openTimerRef.current);
    setOpenPressed(true);
    openTimerRef.current = setTimeout(() => setOpenPressed(false), 1000);
  }

  function handleFolderClick() {
    revealItemInDir(path);
    clearTimeout(folderTimerRef.current);
    setFolderPressed(true);
    folderTimerRef.current = setTimeout(() => setFolderPressed(false), 1000);
  }

  return (
    <div className="flex gap-1 ml-auto shrink-0">
      {showOpen && (
        <Button
          variant="ghost"
          size="icon"
          className="h-6 w-6"
          title="Open in editor"
          onClick={handleOpenClick}
        >
          <FileText className={`h-3.5 w-3.5 ${openPressed ? "opacity-40" : ""}`} />
        </Button>
      )}
      <Button
        variant="ghost"
        size="icon"
        className="h-6 w-6"
        title="Open containing folder"
        onClick={handleFolderClick}
      >
        <FolderOpen className={`h-3.5 w-3.5 ${folderPressed ? "opacity-40" : ""}`} />
      </Button>
    </div>
  );
}

import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@/components/ui/button";
import { History } from "lucide-react";

interface Props {
  currentPath: string;
  recentPaths: string[];
  onSelect: (path: string) => void;
}

function displayPath(path: string): string {
  return path ? path.replace(/^\/home\/[^/]+/, "~").replace(/^\/root/, "~") : "No folder selected";
}

export function FolderSelector({ currentPath, recentPaths, onSelect }: Props) {
  const [recentsOpen, setRecentsOpen] = useState(false);
  const dropdownRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!recentsOpen) return;
    function handleClick(e: MouseEvent) {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setRecentsOpen(false);
      }
    }
    document.addEventListener("mousedown", handleClick);
    return () => document.removeEventListener("mousedown", handleClick);
  }, [recentsOpen]);

  async function handleBrowse() {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Select .claude or .codex folder",
        defaultPath: currentPath || undefined,
      });
      if (selected) {
        const path = typeof selected === "string" ? selected : selected;
        onSelect(path);
      }
    } catch {
      // User cancelled or error
    }
  }

  const filteredRecents = recentPaths.filter((p) => p !== currentPath);

  return (
    <div className="flex items-center gap-1">
      <Button
        variant="ghost"
        size="sm"
        onClick={handleBrowse}
        className="text-sm truncate max-w-[260px] text-muted-foreground"
        title={currentPath || "Click to select folder"}
      >
        {displayPath(currentPath)}
      </Button>

      {filteredRecents.length > 0 && (
        <div className="relative" ref={dropdownRef}>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => setRecentsOpen(!recentsOpen)}
            title="Recent folders"
            className="px-1.5"
          >
            <History className="size-4" />
          </Button>

          {recentsOpen && (
            <div className="absolute right-0 top-full mt-1 z-50 min-w-[16rem] max-w-[28rem] rounded-md border bg-popover p-1 text-popover-foreground shadow-md">
              {filteredRecents.map((path) => (
                <button
                  key={path}
                  onClick={() => {
                    onSelect(path);
                    setRecentsOpen(false);
                  }}
                  className="flex w-full cursor-default items-center rounded-sm px-2 py-1.5 text-sm outline-hidden select-none hover:bg-accent hover:text-accent-foreground truncate"
                  title={path}
                >
                  {displayPath(path)}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

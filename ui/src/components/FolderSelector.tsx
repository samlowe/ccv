import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

interface Props {
  currentPath: string;
  onSelect: (path: string) => void;
}

export function FolderSelector({ currentPath, onSelect }: Props) {
  const [showInput, setShowInput] = useState(false);
  const [inputValue, setInputValue] = useState(currentPath);

  async function handleBrowse() {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Select .claude folder or project root",
      });
      if (selected) {
        const path = typeof selected === "string" ? selected : selected;
        onSelect(path);
      }
    } catch {
      // User cancelled or error
    }
  }

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (inputValue.trim()) {
      onSelect(inputValue.trim());
      setShowInput(false);
    }
  }

  if (showInput) {
    return (
      <form onSubmit={handleSubmit} className="flex items-center gap-1">
        <Input
          type="text"
          value={inputValue}
          onChange={(e) => setInputValue(e.target.value)}
          className="h-7 text-sm w-64"
          placeholder="Path to .claude folder..."
          autoFocus
          onBlur={() => setShowInput(false)}
        />
      </form>
    );
  }

  return (
    <div className="flex items-center gap-1">
      <Button
        variant="outline"
        size="sm"
        onClick={handleBrowse}
        title="Browse for folder"
        className="h-7 px-2"
      >
        Browse
      </Button>
      <Button
        variant="ghost"
        size="sm"
        onClick={() => {
          setInputValue(currentPath);
          setShowInput(true);
        }}
        className="h-7 text-sm truncate max-w-[200px]"
        style={{ color: "var(--muted-foreground)" }}
        title={currentPath}
      >
        {currentPath
          ? currentPath.replace(/^\/home\/[^/]+/, "~").replace(/^\/root/, "~")
          : "No folder selected"}
      </Button>
    </div>
  );
}

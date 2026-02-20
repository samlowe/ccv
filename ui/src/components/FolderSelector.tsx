import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";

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
        // If they selected a folder that has .claude in it, use that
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
        <input
          type="text"
          value={inputValue}
          onChange={(e) => setInputValue(e.target.value)}
          className="text-xs px-2 py-1 rounded border w-64"
          style={{
            backgroundColor: "var(--search-bg)",
            color: "var(--text-primary)",
            borderColor: "var(--search-border)",
          }}
          placeholder="Path to .claude folder..."
          autoFocus
          onBlur={() => setShowInput(false)}
        />
      </form>
    );
  }

  return (
    <div className="flex items-center gap-1">
      <button
        onClick={handleBrowse}
        className="text-xs px-2 py-1 rounded cursor-pointer"
        style={{
          backgroundColor: "var(--bg-tertiary)",
          color: "var(--text-secondary)",
          border: "1px solid var(--border)",
        }}
        title="Browse for folder"
      >
        📁
      </button>
      <button
        onClick={() => {
          setInputValue(currentPath);
          setShowInput(true);
        }}
        className="text-xs px-2 py-1 rounded truncate max-w-[200px] cursor-pointer"
        style={{
          backgroundColor: "var(--bg-tertiary)",
          color: "var(--text-muted)",
          border: "1px solid var(--border)",
        }}
        title={currentPath}
      >
        {currentPath
          ? currentPath.replace(/^\/home\/[^/]+/, "~").replace(/^\/root/, "~")
          : "No folder selected"}
      </button>
    </div>
  );
}

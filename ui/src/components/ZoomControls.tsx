interface Props {
  zoom: number;
  onZoomChange: (zoom: number) => void;
}

export function ZoomControls({ zoom, onZoomChange }: Props) {
  return (
    <div className="flex items-center gap-1">
      <button
        onClick={() => onZoomChange(Math.max(50, zoom - 10))}
        className="text-xs px-1.5 py-0.5 rounded cursor-pointer"
        style={{
          backgroundColor: "var(--bg-tertiary)",
          color: "var(--text-secondary)",
          border: "1px solid var(--border)",
        }}
        title="Zoom out"
      >
        −
      </button>
      <span
        className="text-xs tabular-nums min-w-[3em] text-center"
        style={{ color: "var(--text-secondary)" }}
      >
        {zoom}%
      </span>
      <button
        onClick={() => onZoomChange(Math.min(200, zoom + 10))}
        className="text-xs px-1.5 py-0.5 rounded cursor-pointer"
        style={{
          backgroundColor: "var(--bg-tertiary)",
          color: "var(--text-secondary)",
          border: "1px solid var(--border)",
        }}
        title="Zoom in"
      >
        +
      </button>
    </div>
  );
}

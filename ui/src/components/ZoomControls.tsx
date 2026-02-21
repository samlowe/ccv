import { Button } from "@/components/ui/button";

interface Props {
  zoom: number;
  onZoomChange: (zoom: number) => void;
}

export function ZoomControls({ zoom, onZoomChange }: Props) {
  return (
    <div className="flex items-center gap-1">
      <Button
        variant="outline"
        size="icon"
        onClick={() => onZoomChange(Math.max(50, zoom - 10))}
        title="Zoom out"
        className="h-7 w-7"
      >
        −
      </Button>
      <span
        className="text-sm tabular-nums min-w-[3.5em] text-center"
        style={{ color: "var(--muted-foreground)" }}
      >
        {zoom}%
      </span>
      <Button
        variant="outline"
        size="icon"
        onClick={() => onZoomChange(Math.min(200, zoom + 10))}
        title="Zoom in"
        className="h-7 w-7"
      >
        +
      </Button>
    </div>
  );
}

import { AlertTriangle } from "lucide-react";

interface Props {
  message: string;
}

export function ErrorBanner({ message }: Props) {
  return (
    <div className="flex items-center gap-2 px-4 py-3 text-sm text-destructive bg-destructive/10 border-b border-destructive/20">
      <AlertTriangle className="size-4 shrink-0" />
      <span className="truncate" title={message}>
        {message}
      </span>
    </div>
  );
}

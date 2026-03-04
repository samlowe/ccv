import hljs from "highlight.js";
import { useEffect, useMemo, useState } from "react";

import { readConfig } from "../hooks/useTauri";
import type { ProviderId } from "../types";

interface Props {
  providerId: ProviderId;
}

function detectLanguage(providerId: ProviderId): string {
  switch (providerId) {
    case "codex":
      return "toml";
    default:
      return "json";
  }
}

function formatContent(content: string, language: string): string {
  if (language === "json") {
    try {
      return JSON.stringify(JSON.parse(content), null, 2);
    } catch {
      return content;
    }
  }
  return content;
}

export function ConfigTab({ providerId }: Props) {
  const [content, setContent] = useState<string>("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!providerId) return;
    setLoading(true);
    readConfig(providerId)
      .then(setContent)
      .catch(() => setContent(""))
      .finally(() => setLoading(false));
  }, [providerId]);

  const language = detectLanguage(providerId);
  const formatted = formatContent(content, language);

  const highlighted = useMemo(() => {
    if (!formatted) return null;
    try {
      return hljs.highlight(formatted, { language }).value;
    } catch {
      return null;
    }
  }, [formatted, language]);

  if (loading) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        Loading config...
      </div>
    );
  }

  if (!content) {
    return (
      <div className="flex items-center justify-center h-full text-sm text-muted-foreground">
        No configuration found
      </div>
    );
  }

  return (
    <div className="h-full overflow-y-auto p-4">
      <pre
        className="text-xs font-mono p-4 rounded overflow-x-auto"
        style={{ backgroundColor: "var(--md-code-bg)", color: "var(--md-foreground)" }}
      >
        <code className="hljs" dangerouslySetInnerHTML={{ __html: highlighted ?? formatted }} />
      </pre>
    </div>
  );
}

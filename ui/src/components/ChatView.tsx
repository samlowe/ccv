import { Bot, CheckCircle2, User, Wrench } from "lucide-react";
import ReactMarkdown from "react-markdown";
import rehypeHighlight from "rehype-highlight";
import remarkGfm from "remark-gfm";

import type { SessionMessage } from "../types";
import { Badge } from "./ui/badge";

interface Props {
  messages: SessionMessage[];
}

type ContentFormat = "json" | "xml" | "diff" | "grep" | "markdown" | "plain";

export function detectContentFormat(content: string): ContentFormat {
  const trimmed = content.trim();

  // JSON: starts with { or [ and parses successfully
  if (trimmed.startsWith("{") || trimmed.startsWith("[")) {
    try {
      JSON.parse(trimmed);
      return "json";
    } catch {
      // not valid JSON
    }
  }

  // XML/HTML: check before diff since diff output can contain XML-like content
  if (/^\s*<[a-zA-Z][^>]*>/.test(trimmed) && /<\/[a-zA-Z]/.test(trimmed)) {
    return "xml";
  }

  // Standard unified diff (--- +++ @@ headers)
  if (/^(diff --git\s|---\s\S|@@\s)/m.test(trimmed)) {
    return "diff";
  }

  // Grep/ripgrep output: lines like "123-content" or "123:content"
  // require at least 3 such lines making up majority of content
  const lines = trimmed.split("\n").filter((l) => l.trim());
  const grepLines = lines.filter((l) => /^\d+[-:]/.test(l));
  if (grepLines.length >= 3 && grepLines.length / lines.length >= 0.5) {
    return "grep";
  }

  const mdPatterns = [
    /^#{1,6}\s/m,
    /\*\*[^*]+\*\*/,
    /\[.+?\]\(.+?\)/,
    /^```/m,
    /^[-*+]\s/m,
    /^\d+\.\s/m,
    /^>\s/m,
    /\|.+\|.+\|/,
  ];
  const mdScore = mdPatterns.filter((p) => p.test(trimmed)).length;
  if (mdScore >= 2) return "markdown";

  return "plain";
}

function codeFence(content: string, lang: string): string {
  return "````" + lang + "\n" + content + "\n````";
}

const markdownComponents = {
  p: ({ children }: { children?: React.ReactNode }) => (
    <p style={{ color: "var(--md-foreground)" }}>{children}</p>
  ),
  code: ({ className, children }: { className?: string; children?: React.ReactNode }) => {
    const isBlock = className?.includes("language-") || className?.includes("hljs");
    if (isBlock) {
      return (
        <code
          className={`block p-3 rounded-md text-xs font-mono overflow-x-auto ${className || ""}`}
        >
          {children}
        </code>
      );
    }
    return (
      <code
        className="px-1.5 py-0.5 rounded text-xs font-mono"
        style={{
          backgroundColor: "var(--md-code-bg)",
          color: "var(--md-primary)",
        }}
      >
        {children}
      </code>
    );
  },
  pre: ({ children }: { children?: React.ReactNode }) => (
    <pre
      className="my-3 rounded-md overflow-hidden"
      style={{ backgroundColor: "var(--md-code-bg)" }}
    >
      {children}
    </pre>
  ),
  a: ({ href, children }: { href?: string; children?: React.ReactNode }) => (
    <a
      href={href}
      style={{ color: "var(--md-primary)" }}
      className="underline"
      target="_blank"
      rel="noopener noreferrer"
    >
      {children}
    </a>
  ),
  ul: ({ children }: { children?: React.ReactNode }) => (
    <ul className="ml-5 list-disc" style={{ color: "var(--md-foreground)" }}>
      {children}
    </ul>
  ),
  ol: ({ children }: { children?: React.ReactNode }) => (
    <ol className="ml-5 list-decimal" style={{ color: "var(--md-foreground)" }}>
      {children}
    </ol>
  ),
  strong: ({ children }: { children?: React.ReactNode }) => (
    <strong className="font-semibold" style={{ color: "var(--md-foreground)" }}>
      {children}
    </strong>
  ),
  h1: ({ children }: { children?: React.ReactNode }) => (
    <h1
      className="text-lg font-semibold mt-4 mb-2 pb-1 border-b"
      style={{ color: "var(--md-foreground)", borderColor: "var(--md-border)" }}
    >
      {children}
    </h1>
  ),
  h2: ({ children }: { children?: React.ReactNode }) => (
    <h2 className="text-base font-semibold mt-3 mb-1.5" style={{ color: "var(--md-foreground)" }}>
      {children}
    </h2>
  ),
  h3: ({ children }: { children?: React.ReactNode }) => (
    <h3 className="text-sm font-semibold mt-3 mb-1" style={{ color: "var(--md-foreground)" }}>
      {children}
    </h3>
  ),
  blockquote: ({ children }: { children?: React.ReactNode }) => (
    <blockquote
      className="border-l-4 pl-3 my-3 italic"
      style={{ borderColor: "var(--md-border)", color: "var(--md-muted-foreground)" }}
    >
      {children}
    </blockquote>
  ),
  table: ({ children }: { children?: React.ReactNode }) => (
    <div className="overflow-x-auto my-3">
      <table className="text-sm border-collapse w-full" style={{ borderColor: "var(--md-border)" }}>
        {children}
      </table>
    </div>
  ),
  th: ({ children }: { children?: React.ReactNode }) => (
    <th
      className="px-3 py-1.5 text-left font-semibold border text-xs"
      style={{
        backgroundColor: "var(--md-card)",
        borderColor: "var(--md-border)",
        color: "var(--md-foreground)",
      }}
    >
      {children}
    </th>
  ),
  td: ({ children }: { children?: React.ReactNode }) => (
    <td
      className="px-3 py-1.5 border text-xs"
      style={{ borderColor: "var(--md-border)", color: "var(--md-foreground)" }}
    >
      {children}
    </td>
  ),
};

const remarkPlugins = [remarkGfm];
const rehypePlugins = [rehypeHighlight];

export function ChatView({ messages }: Props) {
  if (messages.length === 0) {
    return <div className="p-4 text-sm text-center">No messages in this session</div>;
  }

  return (
    <div className="p-4 space-y-4">
      {messages.map((msg, idx) => (
        <MessageBubble key={idx} message={msg} />
      ))}
    </div>
  );
}

function SmartContent({ content }: { content: string }) {
  const format = detectContentFormat(content);

  if (format === "markdown") {
    return (
      <div className="markdown-chat">
        <ReactMarkdown
          remarkPlugins={remarkPlugins}
          rehypePlugins={rehypePlugins}
          components={markdownComponents}
        >
          {content}
        </ReactMarkdown>
      </div>
    );
  }

  if (format === "json" || format === "xml" || format === "diff" || format === "grep") {
    const lang = format === "grep" ? "text" : format;
    return (
      <ReactMarkdown
        remarkPlugins={remarkPlugins}
        rehypePlugins={rehypePlugins}
        components={markdownComponents}
      >
        {codeFence(content, lang)}
      </ReactMarkdown>
    );
  }

  return (
    <pre
      className="text-xs font-mono p-3 rounded-md overflow-x-auto whitespace-pre-wrap"
      style={{
        backgroundColor: "var(--md-code-bg)",
        color: "var(--md-foreground)",
      }}
    >
      {content}
    </pre>
  );
}

function MessageBubble({ message }: { message: SessionMessage }) {
  const isUser = message.role === "user";
  const isToolUse = message.message_type === "tool_use";
  const isToolResult = message.message_type === "tool_result";
  const isAssistant = message.role === "assistant" && !isToolUse && !isToolResult;

  let bgColor = isUser ? "var(--md-user-bg)" : "var(--md-assistant-bg)";
  if (isToolUse || isToolResult) {
    bgColor = "var(--md-tool-bg)";
  }

  function getTurnBadge(): { label: string; className: string; icon: React.ReactNode } {
    if (isToolUse) {
      return {
        label: `Tool: ${message.tool_use?.name || "unknown"}`,
        className: "bg-amber-600 text-white font-semibold",
        icon: <Wrench />,
      };
    }
    if (isToolResult) {
      return {
        label: "Tool Result",
        className: "bg-emerald-600 text-white font-semibold",
        icon: <CheckCircle2 />,
      };
    }
    if (isUser) {
      return {
        label: "User",
        className: "bg-blue-600 text-white font-semibold",
        icon: <User />,
      };
    }
    if (isAssistant) {
      return {
        label: "Assistant",
        className: "bg-purple-600 text-white font-semibold",
        icon: <Bot />,
      };
    }
    return {
      label: message.role ?? "Unknown",
      className: "bg-foreground text-background font-semibold",
      icon: <Bot />,
    };
  }

  const turnBadge = getTurnBadge();

  function formatTime(ts: string | null): string {
    if (!ts) return "";
    try {
      const d = new Date(ts);
      return d.toLocaleTimeString([], {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      });
    } catch {
      return "";
    }
  }

  return (
    <div
      className="rounded-lg border px-4 py-3 text-sm border-md-border"
      style={{ backgroundColor: bgColor }}
    >
      {/* Header */}
      <div className="flex items-center gap-2 pb-2 mb-2 border-b border-md-border">
        <Badge className={turnBadge.className}>
          {turnBadge.icon}
          {turnBadge.label}
        </Badge>
        {message.timestamp && <span className="text-xs">{formatTime(message.timestamp)}</span>}
      </div>

      {/* Content */}
      {isToolUse && message.tool_use && <SmartContent content={message.tool_use.input_preview} />}

      {isToolResult && message.tool_result && <SmartContent content={message.tool_result} />}

      {!isToolUse &&
        !isToolResult &&
        message.content &&
        (() => {
          const fmt = detectContentFormat(message.content);
          if (fmt === "json" || fmt === "xml" || fmt === "diff" || fmt === "grep") {
            return <SmartContent content={message.content} />;
          }
          return (
            <div className="markdown-chat">
              <ReactMarkdown
                remarkPlugins={remarkPlugins}
                rehypePlugins={rehypePlugins}
                components={markdownComponents}
              >
                {message.content}
              </ReactMarkdown>
            </div>
          );
        })()}
    </div>
  );
}

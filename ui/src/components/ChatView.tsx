import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

import type { SessionMessage } from "../types";

interface Props {
  messages: SessionMessage[];
}

export function ChatView({ messages }: Props) {
  if (messages.length === 0) {
    return (
      <div className="p-4 text-sm text-center">No messages in this session</div>
    );
  }

  return (
    <div className="p-4 space-y-4">
      {messages.map((msg, idx) => (
        <MessageBubble key={idx} message={msg} />
      ))}
    </div>
  );
}

function MessageBubble({ message }: { message: SessionMessage }) {
  const isUser = message.role === "user";
  const isToolUse = message.message_type === "tool_use";
  const isToolResult = message.message_type === "tool_result";

  let bgColor = isUser ? "var(--md-user-bg)" : "var(--md-assistant-bg)";
  if (isToolUse || isToolResult) {
    bgColor = "var(--md-tool-bg)";
  }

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
        <span className="text-xs font-semibold uppercase tracking-wide">
          {isToolUse
            ? `Tool: ${message.tool_use?.name || "unknown"}`
            : isToolResult
              ? "Tool Result"
              : message.role}
        </span>
        {message.timestamp && (
          <span className="text-xs">{formatTime(message.timestamp)}</span>
        )}
      </div>

      {/* Content */}
      {isToolUse && message.tool_use && (
        <pre
          className="text-xs font-mono p-3 rounded-md overflow-x-auto whitespace-pre-wrap"
          style={{
            backgroundColor: "var(--md-code-bg)",
            color: "var(--md-foreground)",
          }}
        >
          {message.tool_use.input_preview}
        </pre>
      )}

      {isToolResult && message.tool_result && (
        <pre
          className="text-xs font-mono p-3 rounded-md overflow-x-auto whitespace-pre-wrap"
          style={{
            backgroundColor: "var(--md-code-bg)",
            color: "var(--md-foreground)",
          }}
        >
          {message.tool_result}
        </pre>
      )}

      {!isToolUse && !isToolResult && message.content && (
        <div className="markdown-chat">
          <ReactMarkdown
            remarkPlugins={[remarkGfm]}
            components={{
              p: ({ children }) => (
                <p style={{ color: "var(--md-foreground)" }}>{children}</p>
              ),
              code: ({ className, children }) => {
                const isBlock = className?.includes("language-");
                if (isBlock) {
                  return (
                    <code className="block p-3 rounded-md text-xs font-mono overflow-x-auto">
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
              pre: ({ children }) => (
                <pre
                  className="my-3 rounded-md overflow-hidden"
                  style={{ backgroundColor: "var(--md-code-bg)" }}
                >
                  {children}
                </pre>
              ),
              a: ({ href, children }) => (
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
              ul: ({ children }) => (
                <ul
                  className="ml-5 list-disc"
                  style={{ color: "var(--md-foreground)" }}
                >
                  {children}
                </ul>
              ),
              ol: ({ children }) => (
                <ol
                  className="ml-5 list-decimal"
                  style={{ color: "var(--md-foreground)" }}
                >
                  {children}
                </ol>
              ),
              strong: ({ children }) => (
                <strong
                  className="font-semibold"
                  style={{ color: "var(--md-foreground)" }}
                >
                  {children}
                </strong>
              ),
              h1: ({ children }) => (
                <h1
                  className="text-lg font-semibold mt-4 mb-2 pb-1 border-b"
                  style={{
                    color: "var(--md-foreground)",
                    borderColor: "var(--md-border)",
                  }}
                >
                  {children}
                </h1>
              ),
              h2: ({ children }) => (
                <h2
                  className="text-base font-semibold mt-3 mb-1.5"
                  style={{ color: "var(--md-foreground)" }}
                >
                  {children}
                </h2>
              ),
              h3: ({ children }) => (
                <h3
                  className="text-sm font-semibold mt-3 mb-1"
                  style={{ color: "var(--md-foreground)" }}
                >
                  {children}
                </h3>
              ),
              blockquote: ({ children }) => (
                <blockquote
                  className="border-l-4 pl-3 my-3 italic"
                  style={{
                    borderColor: "var(--md-border)",
                    color: "var(--md-muted-foreground)",
                  }}
                >
                  {children}
                </blockquote>
              ),
              table: ({ children }) => (
                <div className="overflow-x-auto my-3">
                  <table
                    className="text-sm border-collapse w-full"
                    style={{ borderColor: "var(--md-border)" }}
                  >
                    {children}
                  </table>
                </div>
              ),
              th: ({ children }) => (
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
              td: ({ children }) => (
                <td
                  className="px-3 py-1.5 border text-xs"
                  style={{
                    borderColor: "var(--md-border)",
                    color: "var(--md-foreground)",
                  }}
                >
                  {children}
                </td>
              ),
            }}
          >
            {message.content}
          </ReactMarkdown>
        </div>
      )}
    </div>
  );
}

import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

interface FrontmatterData {
  [key: string]: string;
}

interface Props {
  content: string;
  frontmatter?: FrontmatterData;
}

export function MarkdownViewer({ content, frontmatter }: Props) {
  // Parse frontmatter from content if not provided separately
  let displayContent = content;
  let fm = frontmatter;

  if (!fm && content.startsWith("---")) {
    const rest = content.slice(3);
    const endIdx = rest.indexOf("\n---");
    if (endIdx !== -1) {
      const fmStr = rest.slice(0, endIdx);
      displayContent = rest.slice(endIdx + 4).trimStart();
      fm = {};
      for (const line of fmStr.split("\n")) {
        const trimmed = line.trim();
        const colonIdx = trimmed.indexOf(":");
        if (colonIdx !== -1) {
          const key = trimmed.slice(0, colonIdx).trim();
          const value = trimmed.slice(colonIdx + 1).trim();
          fm[key] = value;
        }
      }
    }
  }

  return (
    <div className="p-4 overflow-auto h-full">
      {/* Frontmatter display */}
      {fm && Object.keys(fm).length > 0 && (
        <div
          className="mb-4 p-3 rounded border-l-4 text-sm"
          style={{
            backgroundColor: "var(--md-frontmatter-bg)",
            borderColor: "var(--md-frontmatter-border)",
          }}
        >
          <div
            className="text-xs font-semibold mb-2 uppercase tracking-wide"
            style={{ color: "var(--md-muted-foreground)" }}
          >
            Frontmatter
          </div>
          <table className="w-full">
            <tbody>
              {Object.entries(fm).map(([key, value]) => (
                <tr key={key}>
                  <td
                    className="pr-3 py-0.5 font-mono font-semibold whitespace-nowrap align-top text-sm"
                    style={{ color: "var(--md-frontmatter-key)" }}
                  >
                    {key}:
                  </td>
                  <td
                    className="py-0.5 text-sm"
                    style={{ color: "var(--md-frontmatter-value)" }}
                  >
                    {value}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {/* Markdown body */}
      <div className="markdown-body">
        <ReactMarkdown
          remarkPlugins={[remarkGfm]}
          components={{
            h1: ({ children }) => (
              <h1
                className="text-2xl font-bold mt-6 mb-3 pb-2 border-b"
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
                className="text-xl font-bold mt-5 mb-2 pb-1 border-b"
                style={{
                  color: "var(--md-foreground)",
                  borderColor: "var(--md-border)",
                }}
              >
                {children}
              </h2>
            ),
            h3: ({ children }) => (
              <h3
                className="text-lg font-bold mt-4 mb-2"
                style={{ color: "var(--md-foreground)" }}
              >
                {children}
              </h3>
            ),
            h4: ({ children }) => (
              <h4
                className="text-base font-bold mt-3 mb-1"
                style={{ color: "var(--md-foreground)" }}
              >
                {children}
              </h4>
            ),
            p: ({ children }) => (
              <p
                className="text-sm"
                style={{ color: "var(--md-foreground)" }}
              >
                {children}
              </p>
            ),
            a: ({ href, children }) => (
              <a
                href={href}
                className="underline"
                style={{ color: "var(--md-primary)" }}
                target="_blank"
                rel="noopener noreferrer"
              >
                {children}
              </a>
            ),
            code: ({ className, children }) => {
              const isBlock = className?.includes("language-");
              if (isBlock) {
                return (
                  <code
                    className="block p-3 rounded text-xs font-mono overflow-x-auto my-2"
                    style={{
                      backgroundColor: "var(--md-code-bg)",
                      color: "var(--md-foreground)",
                    }}
                  >
                    {children}
                  </code>
                );
              }
              return (
                <code
                  className="px-1 py-0.5 rounded text-xs font-mono"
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
                className="my-3 rounded overflow-hidden"
                style={{ backgroundColor: "var(--md-code-bg)" }}
              >
                {children}
              </pre>
            ),
            ul: ({ children }) => (
              <ul
                className="my-2 ml-5 list-disc text-sm"
                style={{ color: "var(--md-foreground)" }}
              >
                {children}
              </ul>
            ),
            ol: ({ children }) => (
              <ol
                className="my-2 ml-5 list-decimal text-sm"
                style={{ color: "var(--md-foreground)" }}
              >
                {children}
              </ol>
            ),
            li: ({ children }) => <li className="my-0.5">{children}</li>,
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
                className="px-3 py-1.5 text-left font-semibold border text-sm"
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
                className="px-3 py-1.5 border text-sm"
                style={{
                  borderColor: "var(--md-border)",
                  color: "var(--md-foreground)",
                }}
              >
                {children}
              </td>
            ),
            hr: () => (
              <hr
                className="my-4"
                style={{ borderColor: "var(--md-border)" }}
              />
            ),
            strong: ({ children }) => (
              <strong style={{ color: "var(--md-foreground)" }}>
                {children}
              </strong>
            ),
            em: ({ children }) => (
              <em style={{ color: "var(--md-muted-foreground)" }}>{children}</em>
            ),
          }}
        >
          {displayContent}
        </ReactMarkdown>
      </div>
    </div>
  );
}

import * as React from "react";
import { cn } from "@/lib/utils";

export interface BadgeProps extends React.HTMLAttributes<HTMLDivElement> {
  variant?: "default" | "secondary" | "outline" | "destructive";
}

const variantStyles: Record<string, React.CSSProperties> = {
  default: {
    backgroundColor: "var(--accent)",
    color: "var(--accent-text)",
    borderColor: "transparent",
  },
  secondary: {
    backgroundColor: "var(--bg-tertiary)",
    color: "var(--text-secondary)",
    borderColor: "transparent",
  },
  outline: {
    backgroundColor: "transparent",
    color: "var(--text-secondary)",
    borderColor: "var(--border)",
  },
  destructive: {
    backgroundColor: "#dc2626",
    color: "#ffffff",
    borderColor: "transparent",
  },
};

function Badge({ className, variant = "default", style, ...props }: BadgeProps) {
  const themeStyle = variantStyles[variant] || {};
  return (
    <div
      className={cn(
        "inline-flex items-center rounded-md border px-2.5 py-0.5 text-xs font-semibold transition-colors",
        className,
      )}
      style={{ ...themeStyle, ...style }}
      {...props}
    />
  );
}

export { Badge };

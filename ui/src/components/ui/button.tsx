import * as React from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-md text-sm font-medium transition-colors focus-visible:outline-none disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0 cursor-pointer",
  {
    variants: {
      variant: {
        default: "shadow hover:opacity-90",
        destructive: "bg-red-600 text-white shadow-sm hover:bg-red-700",
        outline: "shadow-sm",
        secondary: "shadow-sm",
        ghost: "",
        link: "underline-offset-4 hover:underline",
      },
      size: {
        default: "h-9 px-4 py-2",
        sm: "h-8 rounded-md px-3 text-xs",
        lg: "h-10 rounded-md px-8",
        icon: "h-8 w-8",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  },
);

const variantStyles: Record<string, React.CSSProperties> = {
  default: {
    backgroundColor: "var(--accent)",
    color: "var(--accent-text)",
  },
  outline: {
    border: "1px solid var(--border)",
    backgroundColor: "var(--bg-tertiary)",
    color: "var(--text-secondary)",
  },
  secondary: {
    backgroundColor: "var(--bg-tertiary)",
    color: "var(--text-secondary)",
  },
  ghost: {
    color: "var(--text-secondary)",
  },
  link: {
    color: "var(--accent)",
  },
};

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, asChild = false, style, ...props }, ref) => {
    const Comp = asChild ? Slot : "button";
    const themeStyle = variantStyles[variant || "default"] || {};
    return (
      <Comp
        className={cn(buttonVariants({ variant, size, className }))}
        ref={ref}
        style={{ ...themeStyle, ...style }}
        {...props}
      />
    );
  },
);
Button.displayName = "Button";

export { Button, buttonVariants };

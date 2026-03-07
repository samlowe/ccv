import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/react";
import { ErrorBanner } from "../ErrorBanner";

describe("ErrorBanner", () => {
  it("renders the error message", () => {
    render(<ErrorBanner message="Something went wrong" />);
    expect(screen.getByText("Something went wrong")).toBeInTheDocument();
  });

  it("sets the title attribute for truncated messages", () => {
    const longMessage = "A".repeat(200);
    render(<ErrorBanner message={longMessage} />);
    const span = screen.getByText(longMessage);
    expect(span).toHaveAttribute("title", longMessage);
  });
});

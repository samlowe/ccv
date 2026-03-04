import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { InstructionsTab } from "../InstructionsTab";

const mockInvoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

const makeInstruction = (name: string) => ({
  name,
  path: `/path/to/${name}`,
  content: `Content of ${name}`,
  scope: "project",
  description: `Desc for ${name}`,
  frontmatter: {},
});

describe("Tab state resets on provider switch", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("clears selected item when providerId changes", async () => {
    const claudeInstructions = [makeInstruction("CLAUDE.md")];
    const codexInstructions = [makeInstruction("AGENTS.md")];

    mockInvoke.mockImplementation((cmd: string, args: Record<string, unknown>) => {
      if (cmd === "list_instructions") {
        return args.providerId === "claude"
          ? Promise.resolve(claudeInstructions)
          : Promise.resolve(codexInstructions);
      }
      return Promise.resolve([]);
    });

    const { rerender } = render(<InstructionsTab providerId="claude" />);

    // Wait for Claude instructions to load
    await waitFor(() => {
      expect(screen.getByText("CLAUDE.md")).toBeInTheDocument();
    });

    // Select the instruction
    await userEvent.click(screen.getByText("CLAUDE.md"));

    // The detail panel should show the selected instruction
    expect(screen.getByText("Content of CLAUDE.md")).toBeInTheDocument();

    // Switch to codex provider
    rerender(<InstructionsTab providerId="codex" />);

    // Wait for Codex instructions to load
    await waitFor(() => {
      expect(screen.getByText("AGENTS.md")).toBeInTheDocument();
    });

    // The previously selected Claude instruction content should be gone
    expect(screen.queryByText("Content of CLAUDE.md")).not.toBeInTheDocument();

    // The placeholder "Select an instruction" should be shown
    expect(screen.getByText("Select an instruction file to view")).toBeInTheDocument();
  });

  it("clears filter when providerId changes", async () => {
    mockInvoke.mockImplementation((cmd: string, args: Record<string, unknown>) => {
      if (cmd === "list_instructions") {
        return args.providerId === "claude"
          ? Promise.resolve([makeInstruction("CLAUDE.md"), makeInstruction("README.md")])
          : Promise.resolve([makeInstruction("AGENTS.md")]);
      }
      return Promise.resolve([]);
    });

    const { rerender } = render(<InstructionsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("CLAUDE.md")).toBeInTheDocument();
    });

    // Type a filter
    const filterInput = screen.getByPlaceholderText("Filter instructions...");
    await userEvent.type(filterInput, "CLAUDE");

    // Only CLAUDE.md should be visible
    expect(screen.getByText("CLAUDE.md")).toBeInTheDocument();
    expect(screen.queryByText("README.md")).not.toBeInTheDocument();

    // Switch provider
    rerender(<InstructionsTab providerId="codex" />);

    await waitFor(() => {
      expect(screen.getByText("AGENTS.md")).toBeInTheDocument();
    });

    // Filter should be cleared
    const input = screen.getByPlaceholderText("Filter instructions...");
    expect(input).toHaveValue("");
  });
});

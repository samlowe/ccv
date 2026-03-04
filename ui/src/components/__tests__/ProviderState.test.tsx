import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "../../App";

const mockInvoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

const claudeProvider = {
  id: "claude",
  name: "Claude Code",
  home_path: "/home/user/.claude",
  capabilities: {
    has_sessions: true,
    has_instructions: true,
    has_config: true,
    has_skills: true,
    has_plans: true,
    has_hooks: true,
    has_commands: true,
    has_rules: false,
  },
};

const codexProvider = {
  id: "codex",
  name: "Codex CLI",
  home_path: "/home/user/.codex",
  capabilities: {
    has_sessions: true,
    has_instructions: true,
    has_config: true,
    has_skills: false,
    has_plans: false,
    has_hooks: false,
    has_commands: false,
    has_rules: true,
  },
};

describe("Provider state management", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    localStorage.clear();
  });

  it("shows empty state when no providers are discovered", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "discover_providers") return Promise.resolve([]);
      return Promise.resolve([]);
    });

    render(<App />);

    await waitFor(() => {
      // ProviderSelector shows the no-providers message
      expect(screen.getByText("No coding assistants detected")).toBeInTheDocument();
    });

    // scan_provider should never be called
    expect(mockInvoke).not.toHaveBeenCalledWith("scan_provider", expect.anything());
  });

  it("selects first provider automatically on discovery", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "discover_providers") return Promise.resolve([claudeProvider, codexProvider]);
      if (cmd === "scan_provider") return Promise.resolve(claudeProvider);
      if (cmd === "list_sessions") return Promise.resolve([]);
      return Promise.resolve([]);
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("Claude Code")).toBeInTheDocument();
    });

    // Claude Code button should be active (has primary styling)
    const claudeButton = screen.getByText("Claude Code");
    expect(claudeButton.className).toContain("bg-primary");
  });

  it("shows error and clears provider when scan fails", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "discover_providers") return Promise.resolve([claudeProvider]);
      if (cmd === "scan_provider") return Promise.reject("Provider scan failed");
      return Promise.resolve([]);
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText(/Provider scan failed/)).toBeInTheDocument();
    });

    // No tab content should be rendered - list_sessions should not be called
    // because effectiveProviderId is null (activeProvider cleared on error)
    const listSessionsCalls = mockInvoke.mock.calls.filter(
      ([cmd]: [string]) => cmd === "list_sessions"
    );
    expect(listSessionsCalls).toHaveLength(0);
  });

  it("does not pass empty string as providerId to tab components", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "discover_providers") return Promise.resolve([claudeProvider]);
      if (cmd === "scan_provider") return Promise.resolve(claudeProvider);
      if (cmd === "list_sessions") return Promise.resolve([]);
      return Promise.resolve([]);
    });

    render(<App />);

    await waitFor(() => {
      // The sessions tab should be rendered with the actual provider id
      expect(mockInvoke).toHaveBeenCalledWith("list_sessions", {
        providerId: "claude",
      });
    });

    // Verify that list_sessions was never called with empty string
    const listSessionsCalls = mockInvoke.mock.calls.filter(
      ([cmd]: [string]) => cmd === "list_sessions"
    );
    for (const call of listSessionsCalls) {
      expect(call[1].providerId).not.toBe("");
    }
  });
});

import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import App from "../../App";

const mockInvoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

const providerWithoutSessions = {
  id: "codex",
  name: "Codex CLI",
  home_path: "/home/user/.codex",
  capabilities: {
    has_sessions: false,
    has_instructions: true,
    has_config: true,
    has_skills: false,
    has_plans: false,
    has_hooks: false,
    has_commands: false,
    has_rules: true,
    has_memories: false,
    has_session_search: false,
  },
};

describe("Capability checks consistency", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    localStorage.clear();
  });

  it("hides Sessions tab when has_sessions is false", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "discover_providers") return Promise.resolve([providerWithoutSessions]);
      if (cmd === "scan_provider") return Promise.resolve(providerWithoutSessions);
      if (cmd === "list_instructions") return Promise.resolve([]);
      return Promise.resolve([]);
    });

    render(<App />);

    await waitFor(() => {
      // Instructions tab should be visible
      expect(screen.getByRole("tab", { name: /Instructions/ })).toBeInTheDocument();
    });

    // Sessions tab should NOT be visible
    expect(screen.queryByRole("tab", { name: /Sessions/ })).not.toBeInTheDocument();
  });

  it("does not show any capability tabs when no provider is active", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "discover_providers") return Promise.resolve([]);
      return Promise.resolve([]);
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("No coding assistants detected")).toBeInTheDocument();
    });

    // No tabs should be visible at all
    expect(screen.queryByRole("tab", { name: /Sessions/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: /Instructions/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: /Config/ })).not.toBeInTheDocument();
  });
});

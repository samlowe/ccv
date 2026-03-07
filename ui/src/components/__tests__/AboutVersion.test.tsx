import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "../../App";

const mockInvoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

const mockGetVersion = vi.fn();
vi.mock("@tauri-apps/api/app", () => ({
  getVersion: () => mockGetVersion(),
}));

describe("About dialog version", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    mockGetVersion.mockReset();
    localStorage.clear();
  });

  it("displays the version from Tauri API, not a hardcoded value", async () => {
    mockGetVersion.mockResolvedValue("0.2.11");
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "discover_providers") return Promise.resolve([]);
      return Promise.resolve([]);
    });

    render(<App />);

    // Open about dialog
    const aboutButton = screen.getByTitle("About");
    await userEvent.click(aboutButton);

    await waitFor(() => {
      expect(screen.getByText("v0.2.11")).toBeInTheDocument();
    });

    // Should NOT contain the old hardcoded version
    expect(screen.queryByText("v0.3.0")).not.toBeInTheDocument();
  });

  it("shows loading placeholder while version loads", async () => {
    // Never resolve the version
    mockGetVersion.mockReturnValue(new Promise(() => {}));
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "discover_providers") return Promise.resolve([]);
      return Promise.resolve([]);
    });

    render(<App />);

    const aboutButton = screen.getByTitle("About");
    await userEvent.click(aboutButton);

    expect(screen.getByText("v...")).toBeInTheDocument();
  });
});

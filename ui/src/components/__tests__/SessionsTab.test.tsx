import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SessionsTab } from "../SessionsTab";

const mockInvoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

describe("SessionsTab", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("shows error banner when session list fails to load", async () => {
    mockInvoke.mockRejectedValue("Provider not found");

    render(<SessionsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText(/Failed to load sessions/)).toBeInTheDocument();
    });
  });

  it("shows sessions on successful load", async () => {
    mockInvoke.mockResolvedValue([
      {
        id: "session-1",
        path: "/path/to/session",
        project: "my-project",
        timestamp: "2025-01-01T00:00:00Z",
        first_message: "Hello world",
        message_count: 5,
        size_bytes: 1024,
      },
    ]);

    render(<SessionsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("session-1")).toBeInTheDocument();
    });
  });

  it("shows error banner when loading a specific session fails", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_sessions") {
        return Promise.resolve([
          {
            id: "session-1",
            path: "/path/to/session",
            project: "my-project",
            timestamp: null,
            first_message: "Hello",
            message_count: 3,
            size_bytes: 512,
          },
        ]);
      }
      if (cmd === "load_session") {
        return Promise.reject("Corrupt JSONL file");
      }
      return Promise.resolve([]);
    });

    render(<SessionsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("session-1")).toBeInTheDocument();
    });

    const sessionCard = screen.getByText("session-1").closest("[class*=cursor-pointer]");
    expect(sessionCard).toBeTruthy();
    await userEvent.click(sessionCard!);

    await waitFor(() => {
      expect(screen.getByText(/Failed to load session/)).toBeInTheDocument();
    });
  });

  it("clears error when providerId changes and reload succeeds", async () => {
    mockInvoke.mockRejectedValue("Provider not found");

    const { rerender } = render(<SessionsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText(/Failed to load sessions/)).toBeInTheDocument();
    });

    mockInvoke.mockResolvedValue([]);
    rerender(<SessionsTab providerId="codex" />);

    await waitFor(() => {
      expect(screen.queryByText(/Failed to load sessions/)).not.toBeInTheDocument();
    });
  });
});

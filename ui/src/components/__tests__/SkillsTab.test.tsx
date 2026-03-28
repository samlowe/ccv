import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SkillsTab } from "../SkillsTab";

const mockInvoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

const sampleSkill = {
  name: "my-skill",
  path: "/home/user/.claude/skills/my-skill/SKILL.md",
  project: "",
  description: "A test skill",
  content: "---\nname: my-skill\n---\n# My Skill\nContent here",
  frontmatter: { name: "my-skill" },
};

const sampleSkillFiles = [
  {
    name: "SKILL.md",
    path: "/home/user/.claude/skills/my-skill/SKILL.md",
    content: "---\nname: my-skill\n---\n# My Skill\nContent here",
    is_main: true,
  },
  {
    name: "helper.sh",
    path: "/home/user/.claude/skills/my-skill/helper.sh",
    content: "#!/bin/bash\necho hello",
    is_main: false,
  },
  {
    name: "notes.md",
    path: "/home/user/.claude/skills/my-skill/notes.md",
    content: "# Notes\nSome notes",
    is_main: false,
  },
];

describe("SkillsTab", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("shows error banner when skill list fails to load", async () => {
    mockInvoke.mockRejectedValue("Provider not found");

    render(<SkillsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText(/Failed to load skills/)).toBeInTheDocument();
    });
  });

  it("shows skills on successful load", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_skills") return Promise.resolve([sampleSkill]);
      return Promise.resolve([]);
    });

    render(<SkillsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("my-skill")).toBeInTheDocument();
    });
    expect(screen.getByText("A test skill")).toBeInTheDocument();
  });

  it("shows empty state when no skills found", async () => {
    mockInvoke.mockResolvedValue([]);

    render(<SkillsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("No skills found")).toBeInTheDocument();
    });
  });

  it("shows file badges when skill has multiple files", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_skills") return Promise.resolve([sampleSkill]);
      if (cmd === "list_skill_files") return Promise.resolve(sampleSkillFiles);
      return Promise.resolve([]);
    });

    render(<SkillsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("my-skill")).toBeInTheDocument();
    });

    const skillCard = screen.getByText("my-skill").closest("[class*=cursor-pointer]");
    await userEvent.click(skillCard!);

    await waitFor(() => {
      expect(screen.getByText("SKILL.md")).toBeInTheDocument();
      expect(screen.getByText("helper.sh")).toBeInTheDocument();
      expect(screen.getByText("notes.md")).toBeInTheDocument();
    });
  });

  it("switches content when clicking a file badge", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_skills") return Promise.resolve([sampleSkill]);
      if (cmd === "list_skill_files") return Promise.resolve(sampleSkillFiles);
      return Promise.resolve([]);
    });

    render(<SkillsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("my-skill")).toBeInTheDocument();
    });

    const skillCard = screen.getByText("my-skill").closest("[class*=cursor-pointer]");
    await userEvent.click(skillCard!);

    // Wait for file badges to appear
    await waitFor(() => {
      expect(screen.getByText("helper.sh")).toBeInTheDocument();
    });

    // Click the script file badge
    await userEvent.click(screen.getByText("helper.sh"));

    // Should show the script content in a code viewer
    await waitFor(() => {
      expect(screen.getByText(/echo hello/)).toBeInTheDocument();
    });
  });

  it("does not show file badges for single-file skills", async () => {
    const singleFile = [
      {
        name: "SKILL.md",
        path: "/home/user/.claude/skills/solo/SKILL.md",
        content: "# Solo",
        is_main: true,
      },
    ];

    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_skills") return Promise.resolve([sampleSkill]);
      if (cmd === "list_skill_files") return Promise.resolve(singleFile);
      return Promise.resolve([]);
    });

    render(<SkillsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("my-skill")).toBeInTheDocument();
    });

    const skillCard = screen.getByText("my-skill").closest("[class*=cursor-pointer]");
    await userEvent.click(skillCard!);

    // Wait for content to render, then verify no badge row appears
    await waitFor(() => {
      expect(screen.getByText(/My Skill/)).toBeInTheDocument();
    });

    // helper.sh badge should not exist since there's only one file
    expect(screen.queryByText("helper.sh")).not.toBeInTheDocument();
  });

  it("clears selection when provider changes", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_skills") return Promise.resolve([sampleSkill]);
      if (cmd === "list_skill_files") return Promise.resolve(sampleSkillFiles);
      return Promise.resolve([]);
    });

    const { rerender } = render(<SkillsTab providerId="claude" />);

    await waitFor(() => {
      expect(screen.getByText("my-skill")).toBeInTheDocument();
    });

    // Select a skill
    const skillCard = screen.getByText("my-skill").closest("[class*=cursor-pointer]");
    await userEvent.click(skillCard!);

    // Now switch provider
    mockInvoke.mockResolvedValue([]);
    rerender(<SkillsTab providerId="codex" />);

    await waitFor(() => {
      expect(screen.getByText("Select a skill to view")).toBeInTheDocument();
    });
  });
});

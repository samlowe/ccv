# Claude Code Viewer (ccv)

A desktop application to view your local Claude Code assets and history. Built with Rust + Tauri, React, and Tailwind CSS.

## Features

- **Sessions viewer** - Browse and search session history with a chat view display. Copy session IDs for quick access.
- **Skills viewer** - View skill markdown files with frontmatter parsing (YAML frontmatter used by agent skills)
- **Plans viewer** - Browse plan files with markdown rendering
- **Hooks viewer** - Inspect configured hooks and view hook scripts
- **Commands viewer** - Browse custom slash commands

### Markdown Viewer
- Parses YAML frontmatter (name, description, and other fields)
- Renders GitHub Flavored Markdown
- Themed and zoomable (persisted in local storage)

### Themes
- GitHub Light
- GitHub Dark
- VS Code Light
- VS Code Dark
- Monokai
- Tokyo Night
- Seti Black

### Other Features
- Folder selector to switch between `~/.claude` (global) and project-level `.claude` directories
- Search/filter on every tab to quickly find relevant items
- Fast, responsive UI with no animations
- Session ID copy button for quick access

## Development

### Prerequisites

- [Rust](https://rustup.rs/) (stable)
- [Node.js](https://nodejs.org/) (v18+)
- System dependencies for Tauri:
  ```bash
  # Ubuntu/Debian
  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libappindicator3-dev libdbus-1-dev
  ```

### Dev Mode

```bash
cd ui && npm install
cd .. && cargo tauri dev
```

### Build

```bash
cargo tauri build
```

Build outputs:
- **Linux**: `.deb`, `.rpm`, `.AppImage`
- **macOS**: `.dmg`
- **Windows**: `.msi` / NSIS installer

## Claude Code Folder Structure

The app reads from `~/.claude/` (or project-level `.claude/`) which contains:

```
~/.claude/
├── settings.json          # Global settings with hooks
├── projects/              # Session JSONL files per project
│   └── <project-path>/
│       └── <session-id>.jsonl
├── skills/                # Skill definitions
│   └── <skill-name>/
│       └── SKILL.md
├── plans/                 # Plan files
├── commands/              # Custom slash commands (.md)
├── todos/                 # Todo JSON files
├── plugins/               # Plugin configuration
└── hooks/                 # Hook scripts
```

## License

MIT

# Claude Code Viewer (ccv)

A desktop application to view your local AI coding assistant assets and history. Supports Claude Code, Codex CLI, Cursor, Gemini, OpenCode, and StrataCode. Built with Rust + Tauri, React, and Tailwind CSS.

## Features

### Tabs

- **Sessions** — Browse and search session history with a chat view display. Filter messages by type, filter by project, copy session IDs, and reload sessions on demand.
- **Instructions** — View project instruction files (CLAUDE.md, AGENT.md) with markdown rendering.
- **Skills** — Browse skill markdown files with frontmatter parsing. Navigate skill folder contents via a collapsible accordion with recursive file listing.
- **Plans** — Browse plan files with markdown rendering.
- **Hooks** — Inspect configured hooks and view hook scripts.
- **Commands** — Browse custom slash commands.
- **Rules** — Browse rule files with search and markdown rendering.
- **Memories** — Browse agent memory files with project filter and pagination.
- **Config** — View provider settings and configuration files.

### Provider Support

Switch between AI coding assistant providers via the provider selector:

- Claude Code
- Codex CLI
- Cursor
- Gemini
- OpenCode
- StrataCode

Each provider exposes the tabs relevant to its feature set. Tabs unavailable for the selected provider are hidden automatically.

### Source & Project Filtering

- **Source filter** — Switch between home-level (`~/.claude/`) and project-level (`.claude/`) assets.
- **Project filter** — Filter Sessions and Memories by a specific project.

### File Actions

Every tab includes **Open in Editor** and **Open Containing Folder** buttons for quick access to the underlying files.

### Markdown Viewer

- Parses YAML frontmatter (name, description, and other fields)
- Renders GitHub Flavored Markdown
- Themed and zoomable (zoom level persisted in local storage)

### Themes

- GitHub Light
- GitHub Dark
- VS Code Light
- VS Code Dark
- Monokai
- Tokyo Night
- Seti Black

### Other

- Persisted tab, provider, and zoom state across restarts
- Search/filter on every tab
- Virtualized session chat view for performance with large histories
- Animated icon buttons

## Installation

There are no pre-built releases yet — install by building from source (see [Development](#development) below).

Once built, the output files are in `src-tauri/target/release/bundle/`:

### macOS

Open the `.dmg` file and drag **ccv** to your Applications folder.

### Windows

Run the `.msi` or NSIS `.exe` installer. The NSIS installer supports both per-user and system-wide installs.

### Linux — Ubuntu / Debian

```bash
sudo apt install ./ccv_*.deb
```

Or with `dpkg`:

```bash
sudo dpkg -i ccv_*.deb
```

### Linux — Fedora / RHEL / openSUSE

```bash
sudo dnf install ./ccv_*.rpm
```

Or with `rpm`:

```bash
sudo rpm -i ccv_*.rpm
```

### Linux — Arch

No official package is provided. Build and install the package from the included PKGBUILD (see [Arch Linux](#arch-linux) below), or use the AppImage (see below).

### Linux — Other distributions

Use the `.AppImage` file:

```bash
chmod +x ccv_*.AppImage
./ccv_*.AppImage
```

You can optionally integrate it with your desktop environment using a tool like [AppImageLauncher](https://github.com/TheAssassin/AppImageLauncher).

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

### Arch Linux

`packaging/arch/PKGBUILD` installs the app as `claude-code-viewer`. The command and desktop launcher are still named `ccv`.

To build and install from this checkout:

```bash
cd packaging/arch
makepkg -si
```

`makepkg -s` installs missing build and runtime dependencies, and `-i` installs the built package. These steps may require your sudo password. The package installs the app and its launcher entry.

Runtime dependencies: `webkit2gtk-4.1`, `gtk3`, `librsvg`, `libayatana-appindicator`, `dbus`. SQLite is bundled.

Notes:

- The build uses your working tree, so uncommitted changes are included; the PKGBUILD does not pin a source commit.
- The package disables makepkg's GCC LTO because Rust's LLVM linker cannot link GCC LTO objects from bundled SQLite.
- Build output goes to `packaging/arch/src/` and `packaging/arch/pkg/`, and the package file is written to `packaging/arch/`. These generated files are gitignored.
- Update `pkgver` in the PKGBUILD when the app version changes.
- Uninstall with `sudo pacman -R claude-code-viewer`.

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
├── memories/              # Agent memory files
├── todos/                 # Todo JSON files
├── plugins/               # Plugin configuration
└── hooks/                 # Hook scripts
```

## License

MIT

## Note

This project was mostly vibe coded, and hence although it appears to work well, its code has not been reviewed and certainly no assurances about it are made. Use is at the users own risk.

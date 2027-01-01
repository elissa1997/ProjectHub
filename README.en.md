<div align="center">

# ProjectHub

**An offline-first, single-user, zero-account desktop project manager**

Built with **Tauri 2 + Vue 3 + Rust + SQLite**

[中文](README.md) | **English**

[![Release](https://img.shields.io/github/v/release/elissa1997/ProjectHub?style=flat-square)](https://github.com/elissa1997/ProjectHub/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D4?style=flat-square)](https://github.com/elissa1997/ProjectHub/releases/latest)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square)](https://tauri.app/)
[![Vue 3](https://img.shields.io/badge/Vue-3.5-42B883?style=flat-square)](https://vuejs.org/)

</div>

ProjectHub brings **code repositories (Git / SVN)**, **organized project files**, **file notes & tags**, and a **task Kanban board** together in one lightweight desktop app. All metadata lives in a local SQLite database inside your chosen workspace folder (`.projecthub/workspace.db`) — portable across machines with no cloud services or accounts required.

---

## Screenshots

### Code & VCS (Light / Dark)

Automatically scans multiple repositories under `01_code` or manages `01_code` directly as a single-repo root. View Git / SVN status, changed files, and commit history; pull/update, commit, bind Git remotes, push, and launch configured editors (with an admin elevation indicator).

![Code & VCS view (light)](docs/screenshots/code-light.png)

<details>
<summary>View dark theme screenshot</summary>

![Code & VCS view (dark)](docs/screenshots/code-dark.png)

</details>

### File Modules

Real-time filesystem sync, drag-and-drop import, inline notes & color-coded status tags, built-in image preview, and companion file detection for Shapefiles (`.dbf`, `.shx`, `.prj`, etc.).

![File modules view](docs/screenshots/files-light.png)

### Tasks (Kanban / Todo List)

Switch between a Todo list and a 4-column drag-and-drop Kanban board. Link local project files or folders directly to tasks for one-click jump navigation and automatic broken-link detection.

![Tasks Kanban view](docs/screenshots/tasks-light.png)

### Global Settings & External Tools

Manage your workspace directory & backups, theme (Light / Dark / System), default module folder templates, and external tools (auto-detection, path validation, toolbar toggles, and per-tool **Run as administrator** on Windows).

![Global Settings view (dark)](docs/screenshots/settings-dark.png)

---

## Key Features

- **Offline & Portable**: All workspace metadata is stored in a local SQLite database (`.projecthub/workspace.db`). Includes one-click workspace backups and JSON export.
- **Structured Project Layout**: Enable/disable modules per project with customizable folder templates (defaults: `01_code`, `02_reference`, `03_ui_design`, `04_feedback`, `05_delivery`). Filter projects by status (Active / Paused / Archived), tags, or pin favorites.
- **Multi-VCS Code Management (Git / SVN)**:
  - Scan multiple repositories inside `01_code`, or switch between `auto`, single-repo (`root`), and `multi` modes.
  - Inspect changed files and recent commits; run pull/update, commit, bind Git remotes, and push directly from the card.
  - Initialize plain folders with `git init` (optional `.gitignore`) or SVN import/checkout with smart ignore presets.
- **File Modules & Live Sync**:
  - Real-time filesystem watcher (`notify`), drag-and-drop copy/move with conflict prompts, list/grid views, sorting/filtering, and image preview.
  - Attach notes and preset status tags (`定稿` / `待确认` / `已外发` / `重要` / `参考` / `归档`), plus orphan-note cleanup.
  - Date-prefixed batch folder creation for feedback/delivery modules and Shapefile companion prompts on rename/delete.
- **Task Board with File Links**: Dual Todo list / 4-column Kanban views with priority, due dates, filters, and clickable file/folder links.
- **Global Search (`Ctrl+K`)**: Quickly search across projects, tasks, file notes, and local files.
- **External Tool Integration**: Configure editors, VCS GUIs, and general apps globally, pick preferred editors per repository, and elevate specific tools **as administrator on Windows** without elevating ProjectHub itself (preserving drag-and-drop).

---

## Download & Usage

Grab the latest Windows installer from the [Releases page](https://github.com/elissa1997/ProjectHub/releases/latest):

- `ProjectHub_<version>_x64-setup.exe` (NSIS installer, recommended)
- `ProjectHub_<version>_x64_en-US.msi` (MSI package)

On first launch, open **Settings** and select a local folder as your workspace to get started.

---

## Development

### Prerequisites

- [Node.js](https://nodejs.org/) (20+ recommended)
- [Rust](https://www.rust-lang.org/) (latest stable)
- WebView2 & MSVC build tools on Windows

### Commands

```bash
# Install frontend dependencies
npm install

# Run in Tauri dev mode
npm run tauri dev

# Type-check TypeScript
npm run typecheck

# Build release installers (output in src-tauri/target/release/bundle/)
npm run tauri build
```

---

## Tech Stack

- **Desktop & Backend**: Tauri 2, Rust, `rusqlite` (bundled SQLite), `notify`, `trash`
- **Frontend**: Vue 3, TypeScript, Pinia, Tailwind CSS v4, reka-ui, lucide-vue-next, vue-draggable-plus, Vite

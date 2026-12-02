# Status

What Turbine does today (2026-12-01), and what it doesn't yet. The manual
(docs/manual.md, Help > Contents) says how to use each.

## Done

| Area | State |
|---|---|
| Cell surface, wide characters and graphemes, clipping, diff rendering | done |
| Terminal front end (crossterm, kitty keys, SGR mouse, bracketed paste, kitty pictures) | done |
| Desktop app (cxx-qt Qt Quick): QPainter cell grid in the desktop's monospace font or VGA pixels, box characters as shapes, native text, global menu bar, its own title row, pictures drawn in cells (cut off at window edges) | done |
| Looks: themes = colour scheme × control style (Turbo Vision, QBasic / MS-DOS Edit, VB-DOS, ASCII, VS Code Dark/Light/OLED); kept in look.json | done |
| Menu bar (Cursor's menus with Borland's ≡, Run/Compile/Debug, Options, Window), status bar with VS Code's items (branch, problems, tests, remote, bell) | done |
| Windows: move, resize, zoom, tile, cascade; editor groups (split right/down, grids), tabs, breadcrumbs, preview tabs | done |
| Dialogs: layout engine (rows, columns, group boxes, stretch), every control the styles draw | done |
| Shell: side bars (Explorer with Open Editors, Outline and Timeline sections; Search; Source Control; Run and Debug; Testing; Extensions), panel (Problems with a filter, Output, Debug Console, terminals), secondary side bar (AI Chat) | done |
| Editor: selection, multiple cursors, undo (kept between runs), auto-indent from tree-sitter, folding, minimap, Sticky Scroll, bidi, whitespace, word wrap, snippets (VS Code's JSON too), Emmet (HTML, JSX, CSS) | done |
| Find/replace in the editor; Find in Files with replace; command palette; quick open (:line, @symbol, #workspace symbol) | done |
| Encodings: UTF-8/16, DOS code pages, detection, line endings; reopen and save with an encoding | done |
| Vim mode (turbine-vi, from tessh): operators, text objects, registers, marks, dot, ex (:s :g :norm :sort ranges), macros, Ctrl-W windows, :sp/:vs into editor groups | done |
| Keymaps: CUA (DOS), VS Code's (Cursor's), Emacs's and Vim; Keyboard Shortcuts editor (any key, chords of any length, VS Code's keybindings.json) | done |
| tree-sitter highlighting on a worker thread: built-in grammars + Helix's ~250 on demand | done |
| LSP: ~25 languages' servers found (or run through `nix shell`), diagnostics, completion, hover, signature help, go to definition/declaration/type/implementations, references, rename, code actions and quick fixes, formatting, inlay hints, semantic tokens, document/workspace symbols, Code Lens, Peek, Call Hierarchy; incremental sync (only the edits sent, where the server takes them) | done |
| DAP: lldb-dap/codelldb/gdb, debugpy, dlv and more (or `nix shell`); breakpoints with conditions, hit counts and log messages; watches; Evaluate/Modify; Immediate window; nested variables; launch.json (launch and attach); build before run | done (debugpy and dlv tested live) |
| Testing view (Test Explorer): Rust, pytest, Go, Jest, Vitest; run all / file / one / failed / last, debug one; failures as lenses where they failed; Ctrl+; chords | done (all five runners tested live) |
| Source control: status, stage/unstage, commit, branches, diffs, gutter change marks, blame, Timeline, merge conflicts with Accept lenses and a merge editor | done |
| Notebooks (.ipynb): cells, Markdown rendered, outputs (text, errors, pictures), Jupyter kernels or plain Python | done |
| Terminal (libghostty-vt on a PTY): mouse, selection, copy on select, OSC 52, split terminals, scrollback, find in the scrollback, command marks with exit status (OSC 133; bash and zsh integration added) | done |
| Build: tasks (tasks.json, detected per project), problems from compiler output, Run Task | done |
| Multi-root workspaces: several folders searched, listed and tested together; .code-workspace files opened, saved and kept up to date, their settings used while open (yours kept); a session each | done |
| Remote over SSH (VS Code's Remote - SSH): a window's files by SFTP and programs through one shared connection; nothing installed on the host | done (tested over ssh localhost and against macOS) |
| Remote over SSH to Windows hosts (Windows OpenSSH): PowerShell commands with exact arguments, `/C:/` paths, PowerShell terminals, Recycle Bin | done (tested against Windows 11) |
| Dev Containers: Reopen in Container from devcontainer.json (image or Dockerfile, env, mounts, user, post-create/start); files mounted, programs by docker exec; Rebuild, Reopen Locally | done (tested against a real container) |
| File viewers: hex, pictures, Markdown preview, structured files (JSON/YAML/TOML/XML) as trees; other kinds opened in their desktop app | done |
| Notifications centre (bell, Do Not Disturb), Settings editor, sessions (open files, unsaved text, layout per project) | done |
| AI: hearth's AI hub, else Ollama, llama.cpp, LM Studio, cloud keys, your own model servers (AI > Model Servers) and the Claude Code / Codex / Gemini CLIs; Chat (Ctrl+L), inline edit (Ctrl+K), tab completion (fill in the middle), Agent mode working the UI on screen (the CLIs drive it through `turbine mcp`, terminal commands wait for Allow); `turbine mcp` for other agents | done (Gemini CLI untested: not signed in here) |
| Automation tree, JSON-lines socket, paced agent driver; headless mode with scripts and text screenshots | done |
| WebAssembly extensions (wasmtime, wit/turbine.wit): commands, menus, keys, document access; Extensions view | done (views, languages, viewers and AI worlds still drafts) |
| Language guides: ~230 guides from official sites, kept offline as Markdown; F1 for the file's language | done |
| DOS toolchains (Turbo C, Watcom, DJGPP in DOSBox-X) for building and debugging DOS programs | done (Watcom's debugger parked) |
| Web front end: `turbine serve` (Leptos/WebAssembly page drawing the cells on a canvas over a WebSocket; token sign-in) | done (tested in a browser) |

## Not yet

| Area | State |
|---|---|
| Remote: Dev Container features and Docker Compose | planned |
| Archive and PDF viewers inside Turbine (they open in their apps) | planned |
| Vim: vimrc, `"+` through the system clipboard | planned |
| App: row textures instead of a full repaint, smooth scrolling | planned |
| Windows 9x (rust9x) TUI build; DOS / Win 3.1 thin clients | planned |
| hearth's assistant configured to use `turbine mcp` | planned |

# xui

A fast, low-footprint, cross-platform (macOS, Linux, Windows) **Rust** terminal client for **X (Twitter)** that works in **both** modes from a single binary:

- **TUI mode:** Run `xui` with no arguments for an interactive full-screen terminal UI (`ratatui` + `crossterm`).
- **CLI mode:** Run `xui <command>` for fast, scriptable operations directly in the terminal.

Uses the **official X API v2** with **Bring-Your-Own-Keys (BYOK)** stored exclusively in the **OS Keychain** (`keyring` v3). All API calls live behind the `XProvider` trait (`src/provider/`).

Documentation, specs, ADRs, and task packages live in **[`xui-docs`](https://github.com/YasserCherfaoui/xui-docs)**.

## Quick Start

### 1. Authenticate (OS Keychain)

```bash
xui auth login
xui auth status
```

Credentials are stored in your OS Keychain under `xui:<profile>:<key>` — never in plain-text files.

### 2. Launch Interactive TUI

```bash
xui
```

| Key | Action |
| --- | --- |
| `j` / `k` / `↑` / `↓` | Navigate home feed |
| `l` | Like selected post |
| `t` | Repost selected post |
| `r` | Reply popup |
| `q` | Quote popup |
| `n` | New post popup |
| `R` | Refresh feed |
| `?` | Toggle help bar |
| `Esc` | Cancel popup / quit |

### 3. CLI Commands

```bash
xui feed --limit 20
xui feed --limit 10 --json
xui post "Hello from xui!"
xui reply <post-id> "Great post!"
xui like <post-id>
xui repost <post-id>
xui quote <post-id> "Adding my thoughts"
xui completions zsh
```

## License

MIT

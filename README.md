# xui

A fast, low-footprint, cross-platform (macOS, Linux, Windows) **Rust** terminal client for **X (Twitter)** that works in **both** modes from a single binary:

- **TUI mode:** Run `xui` with no arguments for an interactive full-screen terminal UI (`ratatui` + `crossterm`), including inline photo/video thumbnail previews via `ratatui-image` (auto-detects **Kitty / iTerm2** on Warp, with half-block fallback).
- **CLI mode:** Run `xui <command>` for fast, scriptable operations directly in the terminal.

Uses the **official X API v2** with **Bring-Your-Own-Keys (BYOK)** stored exclusively in the **OS Keychain** (`keyring` v3). All API calls live behind the `XProvider` trait (`src/provider/`).

Documentation, specs, ADRs, and task packages live in **[`xui-docs`](https://github.com/YasserCherfaoui/xui-docs)**.

## Quick Start

### 1. Authenticate (OS Keychain)

```bash
# Recommended: interactive OAuth 2.0 PKCE browser login with auto-refresh
xui auth login --oauth
xui auth status

# Or manual token entry
xui auth login --access-token "<TOKEN>" --user-id "<USER_ID>"
```

With `--oauth`, `xui` starts a local callback listener (`http://127.0.0.1:8080/callback` by default), opens your browser to authorize on X, exchanges the code automatically, fetches your numeric user ID via `/2/users/me`, and saves both your access and refresh tokens in the OS Keychain under `xui:<profile>:<key>` (never in plain-text files). Expired access tokens are renewed automatically on subsequent commands.

### 2. Launch Interactive TUI

```bash
xui
```

| Key | Action |
| --- | --- |
| `j` / `k` / `↑` / `↓` | Navigate home feed |
| `o` | Open selected post's first photo/video URL (or post URL) |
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

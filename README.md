# copilot-usage

> [!WARNING]
> This project is vibe-coded! It's a tool I wanted for myself, so I built it quickly without much concern for code quality, error handling, or edge cases. It works well enough for my personal use, but no guarantees beyond that. Use at your own risk!

A Rust CLI tool that monitors your **GitHub Copilot premium interaction quota**. Displays your remaining quota as a full TUI dashboard or as a compact one-liner for statuslines (tmux, Neovim lualine, Starship, etc.).

Authentication is zero-config — it reads your existing OAuth token from `~/.config/github-copilot/apps.json`.

## Features

- **TUI dashboard** — interactive terminal UI with a progress gauge, Copilot logo, quota stats, and countdown to quota reset
- **Statusline output** — compact one-line format with a block bar (`█▓▒░`) and color-coded percentage, suitable for embedding in any shell prompt or editor statusline
- **File-based cache** — avoids hammering the API on every prompt render (configurable TTL)
- **tmux color support** — native `#[fg=...]` formatting for tmux statuslines

## Requirements

- Rust 1.85+ (edition 2024)
- An active GitHub Copilot subscription with the CLI authenticated (`~/.config/github-copilot/apps.json` must exist)
- A [Nerd Font](https://www.nerdfonts.com/) is recommended for the Copilot icon (U+E370) in statusline output

## Installation

```bash
git clone <repo-url>
cd copilot-usage
cargo install --path .
```

Or build without installing:

```bash
cargo build --release
# Binary: ./target/release/copilot-usage
```

## Usage

```
copilot-usage [SUBCOMMAND]
```

### `dashboard` (default)

Launch the full interactive TUI:

```bash
copilot-usage
copilot-usage dashboard
copilot-usage dashboard --refresh 120   # refresh every 2 minutes
```

| Option | Default | Description |
|--------|---------|-------------|
| `--refresh <SECS>` | `600` | API refresh interval in seconds |

### `status`

Print a compact one-line statusline:

```bash
copilot-usage status
copilot-usage status --short          # numbers only: " 103/300 (35%)"
copilot-usage status --no-color       # disable ANSI color codes
copilot-usage status --tmux           # use tmux #[fg=...] color codes
copilot-usage status --cache-ttl 60   # cache TTL = 60 seconds
```

| Option | Default | Description |
|--------|---------|-------------|
| `--short` | — | Numbers only, no block bar |
| `--no-color` | — | Disable all color output |
| `--tmux` | — | Use tmux-format color codes instead of ANSI escapes |
| `--cache-ttl <SECS>` | `300` | Cache TTL in seconds |

#### Cache behavior

1. Cache hit within TTL → return immediately (no API call)
2. Cache miss / expired → fetch from API, write cache, return result
3. API failure + stale cache → serve stale data silently
4. API failure + no cache → output `⚠  --/--`

Cache is stored at `$XDG_CACHE_HOME/copilot-usage/data.json` (fallback: `~/.cache/copilot-usage/data.json`).

## Statusline Integration

### tmux

```
# .tmux.conf
set -g status-right '#(copilot-usage status --tmux)'
set -g status-interval 5
```

### Neovim (lualine)

```lua
require('lualine').setup {
  sections = {
    lualine_x = {
      { function() return vim.fn.system('copilot-usage status --short'):gsub('\n', '') end },
    },
  },
}
```

### Starship

```toml
# starship.toml
[custom.copilot]
command = "copilot-usage status --short --no-color"
when = true
```

## Development

```bash
cargo build           # debug build
cargo build --release # optimized build
cargo test            # run all tests
```

## License

MIT

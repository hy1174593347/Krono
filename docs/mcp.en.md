# Krono Local MCP Server (`krono-mcp` v0.7.2)

Local `stdio` MCP server (JSON-RPC 2.0, protocol `2024-11-05`) built on `krono-core`, with no open network ports and no access to encrypted notes.

## Build

```bash
cargo build --release --locked -p krono-mcp
```

Binary:
- Windows: `target/release/krono-mcp.exe`
- macOS / Linux: `target/release/krono-mcp`

## Run / CLI

```text
krono-mcp [mcp] --vault <path> [--allow-dir <rel_dir>]... [--allow-all] [--allow-write] [-h|--help]
```

- The optional positional `mcp` selects the run mode (default: MCP over `stdio`).
- `--vault <path>` is the required vault root.
- `--allow-dir <rel_dir>` grants one sub-folder of the vault and is repeatable.
- `--allow-all` grants access to all eligible `.md` files in the vault.
- `--allow-write` enables `append` within the permitted folders.
- `-h` / `--help` shows usage.

## Protocol

- `stdio` JSON-RPC 2.0, `protocolVersion: "2024-11-05"`.
- Methods: `initialize`, `ping`, `tools/list`, `tools/call`.
- Notifications (messages without `id`) receive no reply.
- Inbound lines are capped at `4 MiB` (`MAX_STDIN_LINE_BYTES`); exceeding it returns a protocol error.
- `stdout` carries JSON-RPC 2.0 only; all diagnostics go to `stderr`.

## Security Model

- **Access is denied by default.** Without `--allow-dir <rel_dir>` (or `--allow-all`), file access is closed.
- **Read-only by default.** Without `--allow-write`, the server omits `append` from `tools/list` and rejects calls to it. Its schema declares `readOnlyHint: false`.
- **Plain `.md` notes only:** `is_mcp_accessible` hides `.md.enc`, `.krono/`, `.git/`, `.trash/`, hidden path segments, every non-Markdown file (`.board.json`, `.table.json`, `.canvas`, `.storyboard.json`, `.english.json`, assets) and symlink escapes.
- **Scope isolation:** `DirScope` respects path segment boundaries, so allowing `notes` never leaks `notes-secret`.
- **Read-only SQLite:** the index is opened with `SQLITE_OPEN_READ_ONLY`, a `5s` busy timeout, and an `encrypted = 0` boundary.
- **Bounded I/O:** `4 MiB` stdin line cap, `2 MiB` max readable `.md` file (`MAX_READ_FILE_BYTES`); `read` capped at `400`/`2000` lines and `64 KiB` of output (`MAX_READ_RETURN_BYTES`).

## Tools

| Tool | Args | Mode | Description |
| :--- | :--- | :--- | :--- |
| `list_files` | `folder?` | Read-only | Compact list of `.md` files inside the permitted folders. |
| `search` | `query`, `limit?` (15 / max 50), `folder?` | Read-only | Search (`tag:`, `status:`, `path:`, full text) through the read-only `.krono/index.db` (FTS5), honoring `DirScope` with a disk-scan fallback (`5s` cache) to include recent changes. |
| `read` | `path`, `max_lines?` (400 / max 2000) | Read-only | Read a `.md` file: `2 MiB` content cap, `64 KiB` response cap. |
| `append` | `path`, `content`, `heading?` | Requires `--allow-write` | Atomically append text at the end of a file or under a `## ...` heading (retries `MoveFileExW` up to 12 times on Windows). |

## Client Configs

All examples restrict access to the `notes` folder. Claude Desktop and Antigravity have read-only access; the Cursor example enables `append`. Remove `"--allow-write"` from `"args"` for read-only access.

### Claude Desktop (`claude_desktop_config.json`)

```json
{
  "mcpServers": {
    "krono": {
      "command": "C:/path/to/krono-mcp.exe",
      "args": [
        "--vault",
        "C:/path/to/krono_vault",
        "--allow-dir",
        "notes"
      ]
    }
  }
}
```

### Cursor (`.cursor/mcp.json`)

```json
{
  "mcpServers": {
    "krono": {
      "command": "C:/path/to/krono-mcp.exe",
      "args": [
        "--vault",
        "C:/path/to/krono_vault",
        "--allow-dir",
        "notes",
        "--allow-write"
      ]
    }
  }
}
```

### Antigravity (`mcp_config.json`)

```json
{
  "mcpServers": {
    "krono": {
      "command": "C:/path/to/krono-mcp.exe",
      "args": [
        "--vault",
        "C:/path/to/krono_vault",
        "--allow-dir",
        "notes"
      ]
    }
  }
}
```

# Krono 本地 MCP 服务器（`krono-mcp` v0.7.1）

基于 `krono-core` 构建的本地 `stdio` MCP 服务器（JSON-RPC 2.0，协议 `2024-11-05`），不开网络端口，也无法访问加密笔记。

## 构建

```bash
cargo build --release --locked -p krono-mcp
```

二进制文件：
- Windows：`target/release/krono-mcp.exe`
- macOS / Linux：`target/release/krono-mcp`

## 运行 / 命令行

```text
krono-mcp [mcp] --vault <path> [--allow-dir <rel_dir>]... [--allow-all] [--allow-write] [-h|--help]
```

- 位置参数 `mcp` 可选（默认运行模式即 MCP over `stdio`）。
- `--vault <path>` —— 必填，知识库根目录。
- `--allow-dir <rel_dir>` —— 授权知识库中的一个子文件夹，可重复使用。
- `--allow-all` —— 授权访问知识库中所有符合条件的 `.md` 文件。
- `--allow-write` —— 在已授权的文件夹中启用 `append`。
- `-h` / `--help` —— 显示帮助。

## 协议

- `stdio` JSON-RPC 2.0，`protocolVersion: "2024-11-05"`。
- 方法：`initialize`、`ping`、`tools/list`、`tools/call`。
- 通知（无 `id` 的消息）不返回响应。
- 输入行上限 `4 MiB`（`MAX_STDIN_LINE_BYTES`），超出时服务器返回协议错误。
- `stdout` 仅承载 JSON-RPC 2.0 消息，所有诊断信息写入 `stderr`。

## 安全模型

- **默认拒绝访问：** 未指定 `--allow-dir <rel_dir>`（或 `--allow-all`）时，文件访问全部关闭。
- **默认只读：** 未传 `--allow-write` 时，`append` 工具从 `tools/list` 中隐藏且调用被拒绝。MCP schema 中 `append` 标记为 `readOnlyHint: false`。
- **仅限普通 `.md`：** `is_mcp_accessible` 会隐藏 `.md.enc`、`.krono/`、`.git/`、`.trash/`、隐藏路径段、所有非 Markdown 文件（`.board.json`、`.table.json`、`.canvas`、`.storyboard.json`、`.english.json`、附件）以及指向授权目录之外的符号链接。
- **目录隔离：** `DirScope` 按路径段边界匹配，授权 `notes` 不会泄漏 `notes-secret`。
- **只读索引：** SQLite 以 `SQLITE_OPEN_READ_ONLY` 打开，忙等待超时 `5s`，并以 `encrypted = 0` 限定未加密记录。
- **有界 I/O：** stdin 单行 ≤ `4 MiB`，可读 `.md` 文件上限 `2 MiB`（`MAX_READ_FILE_BYTES`）；`read` 默认 400 行 / 最多 2000 行 / 输出 `64 KiB`（`MAX_READ_RETURN_BYTES`）。

## 工具

| 工具 | 参数 | 模式 | 说明 |
| :--- | :--- | :--- | :--- |
| `list_files` | `folder?` | 只读 | 列出授权文件夹内的 `.md` 文件（紧凑格式）。 |
| `search` | `query`、`limit?`（15 / 最大 50）、`folder?` | 只读 | 通过只读 `.krono/index.db`（FTS5）检索（支持 `tag:`、`status:`、`path:` 与全文），结合 `DirScope` 与磁盘扫描兜底（`5s` 缓存），确保能找到刚修改的笔记。 |
| `read` | `path`、`max_lines?`（400 / 最大 2000） | 只读 | 读取 `.md` 文件（限内容 `2 MiB`、返回 `64 KiB`）。 |
| `append` | `path`、`content`、`heading?` | 需 `--allow-write` | 原子化追加到文件末尾或 `## ...` 标题下（Windows 上 `MoveFileExW` 重试 12 次）。 |

## 客户端配置

以下示例均将访问限制在 `notes` 文件夹。Claude Desktop 与 Antigravity 为只读访问；Cursor 示例启用了 `append`。删除 `"args"` 中的 `"--allow-write"` 即可恢复只读。

### Claude Desktop（`claude_desktop_config.json`）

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

### Cursor（`.cursor/mcp.json`）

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

### Antigravity（`mcp_config.json`）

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

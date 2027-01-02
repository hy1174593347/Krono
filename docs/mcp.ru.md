# Krono — локальный MCP-сервер (`krono-mcp` v0.7.1)

Локальный `stdio` MCP-сервер (JSON-RPC 2.0, протокол `2024-11-05`) на базе `krono-core`: без открытых сетевых портов и без доступа к зашифрованным заметкам.

## Сборка

```bash
cargo build --release --locked -p krono-mcp
```

Бинарник:
- Windows: `target/release/krono-mcp.exe`
- macOS / Linux: `target/release/krono-mcp`

## Запуск / CLI

```text
krono-mcp [mcp] --vault <path> [--allow-dir <rel_dir>]... [--allow-all] [--allow-write] [-h|--help]
```

- Позиционный аргумент `mcp` опционален (режим по умолчанию — MCP поверх `stdio`).
- `--vault <path>` — обязательный корень хранилища.
- `--allow-dir <rel_dir>` — разрешает одну подпапку хранилища; флаг можно повторять.
- `--allow-all` — распространяет доступ на все допустимые `.md` в хранилище.
- `--allow-write` — включает `append` в разрешённых папках.
- `-h` / `--help` — выводит справку.

## Протокол

- `stdio` JSON-RPC 2.0, `protocolVersion: "2024-11-05"`.
- Методы: `initialize`, `ping`, `tools/list`, `tools/call`.
- Уведомления (сообщения без `id`) не получают ответа.
- Входящая строка ограничена `4 MiB` (`MAX_STDIN_LINE_BYTES`); при превышении возвращается ошибка протокола.
- `stdout` используется строго для сообщений JSON-RPC 2.0; вся диагностика пишется в `stderr`.

## Модель безопасности

- **По умолчанию доступ закрыт:** без `--allow-dir <rel_dir>` (или явного `--allow-all`) доступ к файлам закрыт.
- **По умолчанию read-only:** без `--allow-write` инструмент `append` скрыт из `tools/list` и отклоняется. В MCP-схеме `append` помечен `readOnlyHint: false`.
- **Только обычные `.md`:** `is_mcp_accessible` скрывает `.md.enc`, `.krono/`, `.git/`, `.trash/`, скрытые сегменты пути, любые не-Markdown файлы (`.board.json`, `.table.json`, `.canvas`, `.storyboard.json`, `.english.json`, вложения) и симлинки за пределы разрешённых директорий.
- **Изоляция областей:** `DirScope` учитывает границы сегментов пути, поэтому разрешение `notes` никогда не открывает `notes-secret`.
- **Read-only индекс:** SQLite открывается с `SQLITE_OPEN_READ_ONLY`, таймаутом занятости `5s` и условием `encrypted = 0`.
- **Ограниченный I/O:** строка `stdin` ≤ `4 MiB`, читаемый `.md` ≤ `2 MiB` (`MAX_READ_FILE_BYTES`); `read` — 400 строк по умолчанию / 2000 максимум / `64 KiB` вывода (`MAX_READ_RETURN_BYTES`).

## Инструменты

| Инструмент | Аргументы | Режим | Описание |
| :--- | :--- | :--- | :--- |
| `list_files` | `folder?` | Только чтение | Компактный список `.md`-файлов внутри разрешённых папок. |
| `search` | `query`, `limit?` (15 / макс 50), `folder?` | Только чтение | Поиск (`tag:`, `status:`, `path:`, текст) через read-only `.krono/index.db` (FTS5) с учётом `DirScope` и fallback-обходом диска (`5s` TTL). |
| `read` | `path`, `max_lines?` (400 / макс 2000) | Только чтение | Чтение `.md`-файла: лимит файла `2 MiB`, лимит ответа `64 KiB`. |
| `append` | `path`, `content`, `heading?` | Требуется `--allow-write` | Атомарная дозапись в конец файла или под заголовок `## ...` (на Windows — 12 повторов `MoveFileExW`). |

## Конфигурация клиентов

Все примеры ограничивают доступ папкой `notes`. Claude Desktop и Antigravity получают только чтение; в примере Cursor включён `append`. Удалите `"--allow-write"` из `"args"`, чтобы оставить только чтение.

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

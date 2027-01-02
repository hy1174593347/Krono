// krono_mcp 的 main 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-mcp/src/main.rs (mod tests)

use super::*;

#[test]
fn read_bounded_line_reads_normal_and_rejects_oversized() {
    let input = b"hello\r\n0123456789abcdef\nnext\n";
    let mut cursor = io::Cursor::new(&input[..]);

    assert_eq!(
        read_bounded_line(&mut cursor, 10).unwrap().as_deref(),
        Some("hello")
    );
    let err = read_bounded_line(&mut cursor, 10).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert_eq!(
        read_bounded_line(&mut cursor, 10).unwrap().as_deref(),
        Some("next")
    );
    assert_eq!(read_bounded_line(&mut cursor, 10).unwrap(), None);
}

#[test]
fn parse_args_accepts_minimal_and_full_flags() {
    let min = parse_args_from(["--vault", "/tmp/vault"]).unwrap();
    assert_eq!(min.vault, PathBuf::from("/tmp/vault"));
    assert!(min.allow_dirs.is_empty());
    assert!(!min.allow_all);
    assert!(!min.allow_write);

    let full = parse_args_from([
        "mcp",
        "--vault",
        "/v",
        "--allow-dir",
        "notes",
        "--allow-dir",
        "daily",
        "--allow-all",
        "--allow-write",
    ])
    .unwrap();
    assert_eq!(full.vault, PathBuf::from("/v"));
    assert_eq!(full.allow_dirs, vec!["notes", "daily"]);
    assert!(full.allow_all);
    assert!(full.allow_write);
}

#[test]
fn parse_args_handles_help_and_errors() {
    assert_eq!(parse_args_from(["-h"]).err(), Some(0));
    assert_eq!(parse_args_from(["--help"]).err(), Some(0));
    assert_eq!(parse_args_from(Vec::<&str>::new()).err(), Some(2));
    assert_eq!(parse_args_from(["--vault"]).err(), Some(2));
    assert_eq!(
        parse_args_from(["--vault", "/v", "--allow-dir"]).err(),
        Some(2)
    );
    assert_eq!(
        parse_args_from(["--vault", "/v", "--unknown"]).err(),
        Some(2)
    );
}

#[test]
fn read_bounded_line_edge_cases() {
    let mut empty = io::Cursor::new(b"");
    assert_eq!(read_bounded_line(&mut empty, 16).unwrap(), None);

    let mut no_nl = io::Cursor::new(b"abc");
    assert_eq!(
        read_bounded_line(&mut no_nl, 3).unwrap().as_deref(),
        Some("abc")
    );
    assert_eq!(read_bounded_line(&mut no_nl, 3).unwrap(), None);

    let mut exact_and_over = io::Cursor::new(b"1234\n12345\n");
    assert_eq!(
        read_bounded_line(&mut exact_and_over, 4)
            .unwrap()
            .as_deref(),
        Some("1234")
    );
    let err = read_bounded_line(&mut exact_and_over, 4).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert_eq!(read_bounded_line(&mut exact_and_over, 4).unwrap(), None);

    let mut over_eof = io::Cursor::new(b"12345");
    assert_eq!(
        read_bounded_line(&mut over_eof, 4).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );

    let mut bad_utf8 = io::Cursor::new(&[0xff, 0xfe, b'\n']);
    assert_eq!(
        read_bounded_line(&mut bad_utf8, 16).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
}

#[test]
fn run_stdio_loop_processes_requests_skips_blanks_and_recovers_from_oversized_line() {
    let unique = format!(
        "krono_mcp_main_test_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = std::env::temp_dir().join(unique);
    std::fs::create_dir_all(&dir).unwrap();

    let policy = McpPolicy::new(&[], true, false).unwrap();
    let sandbox = VaultSandbox::new(dir.clone(), policy).unwrap();

    let oversized = "x".repeat(200);
    let input = format!(
        "\n\
             {{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}}\n\
             {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}}\n\
             {oversized}\n\
             {{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"initialize\"}}\n\
             not json\n"
    );

    let mut reader = io::Cursor::new(input.into_bytes());
    let mut out = Vec::new();
    run_stdio_loop(&mut reader, &mut out, &sandbox, 128);

    let _ = std::fs::remove_dir_all(&dir);

    let out_str = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = out_str.lines().collect();
    assert_eq!(lines.len(), 3, "unexpected output: {out_str}");

    let r1: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(r1["id"], 1);
    assert!(r1.get("result").is_some());

    let r2: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(r2["id"], 2);
    assert!(r2["result"].get("protocolVersion").is_some());

    let r3: serde_json::Value = serde_json::from_str(lines[2]).unwrap();
    assert_eq!(r3["error"]["code"], -32700);
}

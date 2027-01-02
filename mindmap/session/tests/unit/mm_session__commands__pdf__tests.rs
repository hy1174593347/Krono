// mm_session 的 commands 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/commands/pdf.rs (mod tests)

use super::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mm-pdf-race-{tag}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    fs::create_dir_all(&dir).expect("创建临时目录");
    dir
}

#[test]
fn export_pdf_refuses_concurrently_created_target_without_overwrite() {
    let dir = temp_dir("toctou");
    let path = dir.join("out.pdf");
    let marker = b"KEEP-EXISTING-MARKER";
    let mut session = Session::blank_seeded(1);
    let mut args = Args::new();
    args.insert("path".into(), json!(path.to_str().expect("utf8 path")));

    let err = export_pdf_with(&mut session, &args, || {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("受控同步点独占创建标记文件");
        f.write_all(marker).expect("写入标记内容");
    })
    .expect_err("未授权覆盖时，落盘前并发创建的目标必须被拒绝");

    assert!(
        matches!(err, CommandError::BadArgs(_)),
        "预期 BadArgs，实际：{err:?}"
    );
    assert_eq!(
        fs::read(&path).expect("读取标记文件"),
        marker,
        "标记文件内容必须保持不变"
    );
    let _ = fs::remove_dir_all(&dir);
}

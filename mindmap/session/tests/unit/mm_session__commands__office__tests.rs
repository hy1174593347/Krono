// mm_session 的 commands 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/commands/office.rs (mod tests)

use super::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mm-office-race-{tag}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    fs::create_dir_all(&dir).expect("创建临时目录");
    dir
}

type ExportWithHook = fn(&mut Session, &Args, Box<dyn FnOnce()>) -> Result<Value, CommandError>;

fn assert_refuses_concurrent_target(tag: &str, filename: &str, run: ExportWithHook) {
    let dir = temp_dir(tag);
    let path = dir.join(filename);
    let marker = b"KEEP-EXISTING-OFFICE-MARKER";
    let mut session = Session::blank_seeded(1);
    let mut args = Args::new();
    args.insert("path".into(), json!(path.to_str().expect("utf8 path")));

    let path_clone = path.clone();
    let err = run(
        &mut session,
        &args,
        Box::new(move || {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path_clone)
                .expect("受控同步点独占创建标记文件");
            f.write_all(marker).expect("写入标记内容");
        }),
    )
    .expect_err("未授权覆盖时，落盘前并发创建的目标必须被拒绝");

    assert!(
        matches!(err, CommandError::BadArgs(_)),
        "{tag} 预期 BadArgs，实际：{err:?}"
    );
    assert_eq!(
        fs::read(&path).expect("读取标记文件"),
        marker,
        "{tag} 标记文件内容必须保持不变"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn export_office_refuses_concurrently_created_target_without_overwrite() {
    assert_refuses_concurrent_target("word", "out.docx", export_word_with);
    assert_refuses_concurrent_target("excel", "out.xlsx", export_excel_with);
    assert_refuses_concurrent_target("pptx", "out.pptx", export_powerpoint_with);
    assert_refuses_concurrent_target("task-excel", "tasks.xlsx", export_task_excel_with);
    assert_refuses_concurrent_target("task-ics", "tasks.ics", export_task_calendar_with);
}

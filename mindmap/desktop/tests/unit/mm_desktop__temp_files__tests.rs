// Auto-moved from mindmap/desktop/src/temp_files.rs (mod tests)

use super::*;

#[test]
fn copies_are_removed_unless_the_user_changed_them() {
    let base = std::env::temp_dir().join(format!("ramo-temp-test-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    let mut files = TempFiles::new(base.clone());
    let kept = files.put("报告.docx", b"old").unwrap();
    let gone = files.put("报告.docx", b"old").unwrap();
    assert_ne!(kept, gone);
    // 刚交出去的先不删。
    files.clean();
    assert!(gone.exists());

    let set = |path: &Path, ago: u64| {
        let time = SystemTime::now() - Duration::from_secs(ago);
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(time).unwrap();
    };
    for path in [&kept, &gone] {
        set(path, 100);
        set(&path.with_file_name(MARK), 100);
    }
    set(&kept, 50);
    files.clean();
    assert!(!gone.parent().unwrap().exists());
    assert!(kept.exists(), "用户改过的副本要留着");

    // 崩溃留下的：放够一天才清。
    let left = files.put("录音.m4a", b"x").unwrap();
    let days = |path: &Path| {
        set(path, 200_000);
        set(&path.with_file_name(MARK), 200_000);
    };
    TempFiles::new(base.clone()).sweep();
    assert!(left.exists());
    days(&left);
    TempFiles::new(base.clone()).sweep();
    assert!(!left.exists() && kept.exists());
    std::fs::remove_dir_all(&base).unwrap();
}

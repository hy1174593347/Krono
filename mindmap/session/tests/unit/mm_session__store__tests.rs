// mm_session 的 store 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/store.rs (mod tests)

use super::*;
use std::sync::{Arc, Barrier};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mm-store-{tag}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    fs::create_dir_all(&dir).expect("建临时目录");
    dir
}

#[test]
fn write_new_writes_a_fresh_path() {
    let dir = temp_dir("fresh");
    let path = dir.join("a.bin");
    write_new(&path, b"hello").expect("新路径应写入成功");
    assert_eq!(fs::read(&path).expect("读"), b"hello");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn write_new_refuses_existing_path_and_keeps_content() {
    let dir = temp_dir("exists");
    let path = dir.join("a.bin");
    fs::write(&path, b"old").expect("写旧文件");
    let err = write_new(&path, b"new").expect_err("已存在必须失败");
    assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&path).expect("读"), b"old");
    let _ = fs::remove_dir_all(&dir);
}

fn no_links(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

/// exFAT、FAT32 等文件系统没有硬链接：新文件仍要能写成，也仍然不覆盖已有文件。
#[test]
fn write_new_works_without_hard_links_and_still_never_overwrites() {
    let dir = temp_dir("nolink");
    let path = dir.join("a.bin");
    write_new_with(&path, b"hello", no_links).expect("没有硬链接也应写入成功");
    assert_eq!(fs::read(&path).expect("读"), b"hello");
    let err = write_new_with(&path, b"new", no_links).expect_err("已存在必须失败");
    assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&path).expect("读"), b"hello");
    assert_eq!(
        fs::read_dir(&dir).expect("列目录").count(),
        1,
        "不留临时文件"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// F缺21：网络盘不许改权限时照样能存；会让内容变得更开放时才拒绝。
#[cfg(unix)]
#[test]
fn a_share_that_refuses_permission_changes_can_still_be_saved_to() {
    use std::os::unix::fs::PermissionsExt;
    fn refuse(_: &Path, _: fs::Permissions) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
    let dir = temp_dir("share");
    let (old, temp) = (dir.join("a"), dir.join("b"));
    let make = |path: &Path, mode| {
        fs::write(path, b"x").expect("写");
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("设权限");
    };
    make(&old, 0o644);
    make(&temp, 0o644);
    let meta = fs::metadata(&old).expect("读信息");
    keep_permissions(&meta, &temp, refuse).expect("权限一样，应当放行");
    make(&old, 0o600);
    let meta = fs::metadata(&old).expect("读信息");
    assert!(keep_permissions(&meta, &temp, refuse).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn only_missing_flush_support_is_forgiven() {
    let code = io::Error::from_raw_os_error;
    #[cfg(target_os = "linux")]
    {
        assert!(sync_unsupported(&code(95)));
        // 102 是网络连接断开，45 是别的错误：照样报错。
        assert!(!sync_unsupported(&code(102)));
        assert!(!sync_unsupported(&code(45)));
    }
    #[cfg(target_os = "macos")]
    {
        assert!(sync_unsupported(&code(45)) && sync_unsupported(&code(102)));
        assert!(!sync_unsupported(&code(95)));
    }
    // 5 在两个系统上都是读写失败，在 Windows 上是拒绝访问。
    assert!(!sync_unsupported(&code(5)));
    assert!(!sync_unsupported(&io::Error::from(
        io::ErrorKind::StorageFull
    )));
    assert!(!sync_unsupported(&io::Error::from(
        io::ErrorKind::PermissionDenied
    )));
}

/// 多个线程同时往同一个新路径 write_new：只能有一个成功，其余 AlreadyExists，
/// 且落盘内容正是成功者的字节。证明「不覆盖」是写入本身原子保证的。
#[test]
fn write_new_lets_exactly_one_concurrent_writer_win() {
    let dir = temp_dir("race");
    let path = Arc::new(dir.join("a.bin"));
    let n = 8;
    let barrier = Arc::new(Barrier::new(n));
    let mut handles = Vec::new();
    for i in 0..n {
        let path = Arc::clone(&path);
        let barrier = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            let bytes = vec![b'a' + i as u8; 64];
            barrier.wait();
            (write_new(&path, &bytes), bytes)
        }));
    }
    let mut winners = 0;
    let mut winning = Vec::new();
    for h in handles {
        let (res, bytes) = h.join().expect("线程");
        match res {
            Ok(()) => {
                winners += 1;
                winning = bytes;
            }
            Err(e) => assert_eq!(e.kind(), io::ErrorKind::AlreadyExists),
        }
    }
    assert_eq!(winners, 1, "只能有一个线程成功");
    assert_eq!(fs::read(&*path).expect("读"), winning);
    let _ = fs::remove_dir_all(&dir);
}

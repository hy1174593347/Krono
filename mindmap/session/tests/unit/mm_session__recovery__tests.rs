// Auto-moved from mindmap/session/src/recovery.rs (mod tests)

use super::*;

/// 打开链接、播放声音会启动别的程序，那一瞬间子进程带着锁文件的副本。
/// 窗口关闭后锁必须立刻放开，否则下一个窗口接不到草稿。
#[test]
fn closing_releases_the_lock_even_if_a_copy_of_it_is_still_held() {
    let dir = std::env::temp_dir().join(format!("ramo-lock-{}", std::process::id()));
    let first = Recovery::open(dir.clone()).unwrap();
    let held = first.lock.try_clone().unwrap();
    drop(first);
    let again = Recovery::open(dir.clone());
    drop(held);
    assert!(again.is_ok());
    drop(again);
    fs::remove_dir_all(dir).unwrap();
}

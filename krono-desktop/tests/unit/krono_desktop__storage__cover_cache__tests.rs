// krono_desktop 的 storage__cover_cache 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/storage/cover_cache.rs (mod tests)

use super::*;

#[test]
fn resolves_tmdb_w342_urls_and_local_paths() {
    assert_eq!(
        resolve_poster_source("/gEU2QniE6E77NI6lCU6MxlNBvIx.jpg"),
        Some(ResolvedSource::Http(
            "https://image.tmdb.org/t/p/w342/gEU2QniE6E77NI6lCU6MxlNBvIx.jpg".into()
        ))
    );
    assert_eq!(
        resolve_poster_source("https://example.com/poster.png"),
        Some(ResolvedSource::Http(
            "https://example.com/poster.png".into()
        ))
    );
    assert_eq!(
        resolve_poster_source("assets/cover.jpg"),
        Some(ResolvedSource::VaultRelative("assets/cover.jpg".into()))
    );
}

#[test]
fn builds_deterministic_cache_path_inside_dot_krono() {
    let vault = Path::new("/tmp/vault");
    let p1 = cache_file_path(vault, "https://image.tmdb.org/t/p/w342/a.jpg");
    let p2 = cache_file_path(vault, "https://image.tmdb.org/t/p/w342/a.jpg");
    let p3 = cache_file_path(vault, "https://image.tmdb.org/t/p/w342/b.jpg");
    assert_eq!(p1, p2);
    assert_ne!(p1, p3);
    let norm = p1.to_string_lossy().replace('\\', "/");
    assert!(norm.contains("/.krono/cache/covers/"));
}

#[test]
fn rejects_plaintext_http_poster_urls() {
    assert_eq!(resolve_poster_source("http://example.com/poster.png"), None);
    assert!(matches!(
        resolve_poster_source("https://example.com/poster.png"),
        Some(ResolvedSource::Http(_))
    ));
}

#[test]
fn prune_disk_cache_evicts_oldest_files_to_limits() {
    let dir = std::env::temp_dir().join("krono_cover_prune_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    for i in 0..5 {
        let p = dir.join(format!("c{i}.img"));
        fs::write(&p, vec![b'x'; 100]).unwrap();
        if i == 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    prune_disk_cache(&dir, 3, 1024);
    let remaining = fs::read_dir(&dir).unwrap().count();
    assert_eq!(remaining, 3);
    let _ = fs::remove_dir_all(&dir);
}

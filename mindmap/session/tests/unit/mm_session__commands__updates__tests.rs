// mm_session 的 commands 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/commands/updates.rs (mod tests)

use super::*;
use std::io::Write;
use std::net::TcpListener;

fn sample_release(tag: &str, body: &str) -> Value {
    let base = format!("https://github.com/wang5333/ramo/releases/download/{tag}");
    json!({
        "tag_name": tag,
        "html_url": format!("https://github.com/wang5333/ramo/releases/tag/{tag}"),
        "body": body,
        "assets": [
            {"name": "SHA256SUMS.txt", "size": 256, "browser_download_url": format!("{base}/SHA256SUMS.txt")},
            {"name": format!("Ramo-{tag}-macos-universal.zip"), "size": 1000, "browser_download_url": format!("{base}/Ramo-{tag}-macos-universal.zip")},
            {"name": format!("Ramo-{tag}-windows-x64-setup.exe"), "size": 2000, "browser_download_url": format!("{base}/Ramo-{tag}-windows-x64-setup.exe")},
            {"name": format!("Ramo-{tag}-windows-x64.exe"), "size": 3000, "browser_download_url": format!("{base}/Ramo-{tag}-windows-x64.exe")},
            {"name": format!("Ramo-{tag}-linux-amd64.deb"), "size": 4000, "browser_download_url": format!("{base}/Ramo-{tag}-linux-amd64.deb")},
            {"name": format!("Ramo-{tag}-linux-amd64.tar.gz"), "size": 5000, "browser_download_url": format!("{base}/Ramo-{tag}-linux-amd64.tar.gz")},
        ]
    })
}

#[test]
fn versions_compare_by_number_and_links_stay_on_the_release_page() {
    let ask = |mine: &str, tag: &str, url: &str| {
        compare_for(
            mine,
            &json!({"tag_name": tag, "html_url": url}),
            "macos",
            "aarch64",
            InstallMode::MacApp,
        )
    };
    let new = ask(
        "0.16.0",
        "v0.17",
        "https://github.com/wang5333/ramo/releases/tag/0.17",
    )
    .unwrap();
    assert_eq!(new["newer"], true);
    assert_eq!(new["latest"], "0.17");
    assert!(new["url"].as_str().unwrap().ends_with("/tag/0.17"));
    assert_eq!(ask("0.16.0", "0.16", "").unwrap()["newer"], false);
    assert_eq!(ask("0.9.0", "0.10", "").unwrap()["newer"], true);
    assert_eq!(ask("0.17.0", "0.16.9", "").unwrap()["newer"], false);
    for fake in [
        "https://example.com/x",
        "https://github.com/wang5333/ramo/releases.evil",
    ] {
        assert_eq!(ask("0.16.0", "0.17", fake).unwrap()["url"], PAGE);
    }
    assert!(ask("0.16.0", "最新", "").is_err());
}

#[test]
fn selects_matching_official_asset_per_platform_and_rejects_untrusted_urls() {
    let release = sample_release("0.20", "## Ramo 0.20\r\n- 在线升级");
    let mac = compare_for("0.19.0", &release, "macos", "aarch64", InstallMode::MacApp).unwrap();
    assert_eq!(mac["download"]["kind"], "macos-zip");
    assert_eq!(mac["download"]["canAutoInstall"], true);
    assert_eq!(mac["notes"], "## Ramo 0.20\n- 在线升级");

    let win_setup = compare_for(
        "0.19.0",
        &release,
        "windows",
        "x86_64",
        InstallMode::WindowsSetup,
    )
    .unwrap();
    assert_eq!(win_setup["download"]["kind"], "windows-setup");

    let win_portable = compare_for(
        "0.19.0",
        &release,
        "windows",
        "x86_64",
        InstallMode::WindowsPortable,
    )
    .unwrap();
    assert_eq!(win_portable["download"]["kind"], "windows-portable");

    let linux_deb =
        compare_for("0.19.0", &release, "linux", "x86_64", InstallMode::LinuxDeb).unwrap();
    assert_eq!(linux_deb["download"]["kind"], "linux-deb");
    assert_eq!(linux_deb["download"]["canAutoInstall"], false);

    let linux_tar = compare_for(
        "0.19.0",
        &release,
        "linux",
        "x86_64",
        InstallMode::LinuxPortable,
    )
    .unwrap();
    assert_eq!(linux_tar["download"]["kind"], "linux-tar");
    assert_eq!(linux_tar["download"]["canAutoInstall"], true);

    let evil = json!({
        "tag_name": "0.20",
        "html_url": "https://github.com/wang5333/ramo/releases/tag/0.20",
        "assets": [
            {"name": "SHA256SUMS.txt", "size": 100, "browser_download_url": "https://evil.example/SHA256SUMS.txt"},
            {"name": "Ramo-0.20-macos-universal.zip", "size": 100, "browser_download_url": "https://evil.example/Ramo-0.20-macos-universal.zip"},
        ]
    });
    let rejected = compare_for("0.19.0", &evil, "macos", "aarch64", InstallMode::MacApp).unwrap();
    assert!(rejected["download"].is_null());
}

#[test]
fn sha256sums_parser_and_local_http_download_verify_and_reject_tampering() {
    let payload = b"verified ramo package bytes";
    let mut hasher = Sha256::new();
    hasher.update(payload);
    let expected_hex: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let sums = format!(
        "\u{feff}{expected_hex}  Ramo-0.20-macos-universal.zip\n\
             0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef *other.bin\n"
    );
    assert_eq!(
        parse_sha256sums(&sums, "Ramo-0.20-macos-universal.zip").unwrap(),
        expected_hex
    );
    assert!(parse_sha256sums(&sums, "missing.zip").is_err());

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let sums_copy = sums.clone();
    let server = std::thread::spawn(move || {
        for _ in 0..4 {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut req = [0u8; 1024];
            let n = stream.read(&mut req).unwrap_or(0);
            let line = String::from_utf8_lossy(&req[..n]);
            let body: &[u8] = if line.contains("/SHA256SUMS.txt") {
                sums_copy.as_bytes()
            } else if line.contains("/tampered.zip") {
                b"tampered ramo package bytes"
            } else {
                payload
            };
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(body);
        }
    });

    let stage = make_stage_dir("0.20-test").unwrap();
    let good = UpdateAsset {
        version: "0.20".into(),
        name: "Ramo-0.20-macos-universal.zip".into(),
        url: format!("http://{addr}/Ramo-0.20-macos-universal.zip"),
        size: payload.len() as u64,
        kind: "macos-zip".into(),
        checksums_url: format!("http://{addr}/SHA256SUMS.txt"),
        can_auto_install: true,
    };
    let verified = download_and_verify(&good, &stage, false).unwrap();
    assert_eq!(verified.sha256, expected_hex);
    assert!(verified.file.is_file());

    let bad = UpdateAsset {
        url: format!("http://{addr}/tampered.zip"),
        ..good
    };
    let err = download_and_verify(&bad, &stage, false).unwrap_err();
    assert!(err.to_string().contains("SHA-256"), "{err}");
    let _ = fs::remove_dir_all(&stage);
    let _ = server.join();
}

#[test]
fn falls_back_to_release_page_redirect_and_sha256sums_when_api_is_rate_limited() {
    let payload = b"ramo 0.20.1 universal zip payload";
    let mut hasher = Sha256::new();
    hasher.update(payload);
    let expected_hex: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let sums = format!(
        "{expected_hex}  Ramo-0.20.1-macos-universal.zip\n\
             aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  Ramo-0.20.1-windows-x64-setup.exe\n\
             bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  Ramo-0.20.1-linux-amd64.deb\n"
    );

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let sums_copy = sums.clone();
    let server = std::thread::spawn(move || {
        for _ in 0..9 {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut req = [0u8; 1024];
            let n = stream.read(&mut req).unwrap_or(0);
            let first_line = String::from_utf8_lossy(&req[..n])
                .lines()
                .next()
                .unwrap_or("")
                .to_owned();
            if first_line.contains("/api/releases/latest") {
                let body = br#"{"message":"API rate limit exceeded"}"#;
                let resp = format!(
                    "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.write_all(body);
            } else if first_line.contains("/wang5333/ramo/releases/latest-evil") {
                let resp = "HTTP/1.1 302 Found\r\nLocation: https://evil.example/releases/tag/9.9.9\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
            } else if first_line.contains("/wang5333/ramo/releases/latest") {
                let resp = "HTTP/1.1 302 Found\r\nLocation: /wang5333/ramo/releases/tag/0.20.1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
            } else if first_line.contains("/SHA256SUMS.txt") {
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    sums_copy.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.write_all(sums_copy.as_bytes());
            } else {
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.write_all(payload);
            }
        }
    });

    let api_latest = format!("http://{addr}/api/releases/latest");
    let page_latest = format!("http://{addr}/wang5333/ramo/releases/latest");
    let page_latest_evil = format!("http://{addr}/wang5333/ramo/releases/latest-evil");
    let page_base = format!("http://{addr}/wang5333/ramo/releases");
    let tag_prefix = format!("http://{addr}/wang5333/ramo/releases/tag/");
    let download_prefix = format!("http://{addr}/wang5333/ramo/releases/download/");

    let endpoints = ReleaseEndpoints {
        api_latest: &api_latest,
        page_latest: &page_latest,
        page_base: &page_base,
        tag_prefix: &tag_prefix,
        download_prefix: &download_prefix,
    };

    // 1. API 403 限流 -> 自动回退到发布页 302 + SHA256SUMS.txt，且能直接下载校验。
    let found = latest_release_with(
        "0.20.0",
        "macos",
        "aarch64",
        InstallMode::MacApp,
        &endpoints,
    )
    .unwrap();
    assert_eq!(found["newer"], true);
    assert_eq!(found["latest"], "0.20.1");
    assert_eq!(
        found["url"],
        format!("http://{addr}/wang5333/ramo/releases/tag/0.20.1")
    );
    assert_eq!(found["download"]["kind"], "macos-zip");
    assert_eq!(found["download"]["name"], "Ramo-0.20.1-macos-universal.zip");
    assert_eq!(found["download"]["canAutoInstall"], true);
    assert_eq!(found["download"]["size"], 0);

    let stage = make_stage_dir("0.20.1-fallback-test").unwrap();
    let asset = UpdateAsset {
        version: found["latest"].as_str().unwrap().to_owned(),
        name: found["download"]["name"].as_str().unwrap().to_owned(),
        url: found["download"]["url"].as_str().unwrap().to_owned(),
        size: found["download"]["size"].as_u64().unwrap(),
        kind: found["download"]["kind"].as_str().unwrap().to_owned(),
        checksums_url: found["download"]["checksumsUrl"]
            .as_str()
            .unwrap()
            .to_owned(),
        can_auto_install: found["download"]["canAutoInstall"].as_bool().unwrap(),
    };
    let verified = download_and_verify(&asset, &stage, false).unwrap();
    assert_eq!(verified.sha256, expected_hex);
    let _ = fs::remove_dir_all(&stage);

    // 2. 已是最新版本时，回退命中 302 后直接返回 up-to-date，无需再拉 SHA256SUMS.txt。
    let same = latest_release_with(
        "0.20.1",
        "macos",
        "aarch64",
        InstallMode::MacApp,
        &endpoints,
    )
    .unwrap();
    assert_eq!(same["newer"], false);
    assert_eq!(same["latest"], "0.20.1");
    assert!(same["download"].is_null());

    // 3. 恶意重定向到非官方域名必须拒绝。
    let evil_endpoints = ReleaseEndpoints {
        page_latest: &page_latest_evil,
        ..endpoints
    };
    let err = latest_release_with(
        "0.20.0",
        "macos",
        "aarch64",
        InstallMode::MacApp,
        &evil_endpoints,
    )
    .unwrap_err();
    assert!(err.to_string().contains("非官方"), "{err}");

    let _ = server.join();
}

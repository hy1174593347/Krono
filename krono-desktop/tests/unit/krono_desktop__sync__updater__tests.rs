// krono_desktop 的 sync__updater 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/updater.rs (mod tests)

use super::*;

#[test]
fn update_transport_errors_use_localized_messages() {
    for (lang, expected) in [
        (Lang::En, "Connection error"),
        (Lang::Ru, "Ошибка подключения"),
    ] {
        let err = ureq::get("unsupported://example.invalid/?token=secret")
            .call()
            .unwrap_err();
        assert!(matches!(err, ureq::Error::Transport(_)));
        assert_eq!(format_update_request_error(err, lang), expected);
    }

    let err = std::io::Error::new(std::io::ErrorKind::TimedOut, "os error 10060");
    assert_eq!(
        network_error_message(err.kind(), Lang::En),
        "Request timed out"
    );
    assert_eq!(
        network_error_message(err.kind(), Lang::Ru),
        "Время ожидания ответа истекло"
    );
}

#[test]
fn compares_semver_and_prereleases_correctly() {
    let b1 = SemVer::parse("v0.2.0-beta.1").unwrap();
    let b2 = SemVer::parse("v0.2.0-beta.2").unwrap();
    let b10 = SemVer::parse("0.2.0-beta.10").unwrap();
    let stable = SemVer::parse("v0.2.0").unwrap();
    let next = SemVer::parse("v0.2.1").unwrap();

    assert!(b2 > b1);
    assert!(b10 > b2);
    assert!(stable > b10);
    assert!(next > stable);
}

#[test]
fn computes_fips_sha256_accurately() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn picks_preferred_installer_assets_per_platform() {
    let assets = vec![
        GhAsset {
            name: "krono-v0.2.0-beta.1-windows-x86_64.zip".into(),
            browser_download_url: "https://example.com/win.zip".into(),
            size: 10,
            digest: None,
        },
        GhAsset {
            name: "krono-v0.2.0-beta.1-windows-x86_64-setup.exe".into(),
            browser_download_url: "https://example.com/setup.exe".into(),
            size: 20,
            digest: None,
        },
        GhAsset {
            name: "krono-v0.2.0-beta.1-linux-x86_64.tar.gz".into(),
            browser_download_url: "https://example.com/lin.tar.gz".into(),
            size: 30,
            digest: None,
        },
        GhAsset {
            name: "krono-v0.2.0-beta.1-linux-x86_64.AppImage".into(),
            browser_download_url: "https://example.com/lin.AppImage".into(),
            size: 40,
            digest: None,
        },
        GhAsset {
            name: "krono-v0.2.0-beta.1-macos-arm64.dmg".into(),
            browser_download_url: "https://example.com/arm.dmg".into(),
            size: 50,
            digest: None,
        },
        GhAsset {
            name: "krono-v0.2.0-beta.1-macos-x86_64.dmg".into(),
            browser_download_url: "https://example.com/intel.dmg".into(),
            size: 60,
            digest: None,
        },
    ];

    assert_eq!(
        pick_platform_asset(&assets, "windows", "x86_64")
            .unwrap()
            .name,
        "krono-v0.2.0-beta.1-windows-x86_64-setup.exe"
    );
    assert_eq!(
        pick_platform_asset(&assets, "linux", "x86_64")
            .unwrap()
            .name,
        "krono-v0.2.0-beta.1-linux-x86_64.AppImage"
    );
    assert_eq!(
        pick_platform_asset(&assets, "macos", "aarch64")
            .unwrap()
            .name,
        "krono-v0.2.0-beta.1-macos-arm64.dmg"
    );
    assert_eq!(
        pick_platform_asset(&assets, "macos", "x86_64")
            .unwrap()
            .name,
        "krono-v0.2.0-beta.1-macos-x86_64.dmg"
    );
}

#[test]
fn current_app_version_is_valid_semver() {
    assert!(SemVer::parse(CURRENT_APP_VERSION).is_some());
}

#[test]
fn rejects_update_when_sha256_digest_missing() {
    let data = b"krono-binary-payload";
    let err = verify_downloaded_asset(data, data.len() as u64, None, Lang::En).unwrap_err();
    assert!(err.contains("SHA-256"));
}

#[test]
fn rejects_update_when_downloaded_size_differs() {
    let data = b"abc";
    let sha = sha256_hex(data);
    let err =
        verify_downloaded_asset(data, (data.len() + 10) as u64, Some(&sha), Lang::En).unwrap_err();
    assert!(err.contains("size mismatch"));
}

#[test]
fn rejects_update_when_sha256_mismatches() {
    let data = b"abc";
    let wrong_sha = "0".repeat(64);
    let err =
        verify_downloaded_asset(data, data.len() as u64, Some(&wrong_sha), Lang::En).unwrap_err();
    assert!(err.contains("mismatch"));
}

#[test]
fn accepts_update_with_matching_size_and_sha256() {
    let data = b"abc";
    let sha = sha256_hex(data);
    verify_downloaded_asset(data, data.len() as u64, Some(&sha), Lang::Ru).unwrap();
}

#[test]
fn verifies_ed25519_signed_sha256sums_and_rejects_tampering() {
    use ed25519_dalek::{Signer, SigningKey};

    let sk = SigningKey::from_bytes(&[7u8; 32]);
    let pk_hex: String = sk
        .verifying_key()
        .to_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    let payload = b"krono-release-binary";
    let sha = sha256_hex(payload);
    let asset_name = "krono-v0.4.2-windows-x86_64-setup.exe";
    let sums = format!("{sha}  {asset_name}\n");
    let sig = sk.sign(sums.as_bytes());
    let raw_sig = sig.to_bytes();
    let hex_sig: String = raw_sig.iter().map(|b| format!("{b:02x}")).collect();
    let b64_sig = BASE64.encode(raw_sig);

    // Raw 64-byte, hex, and base64 signatures all verify cleanly.
    for sig_buf in [raw_sig.as_slice(), hex_sig.as_bytes(), b64_sig.as_bytes()] {
        verify_release_provenance(
            payload,
            asset_name,
            payload.len() as u64,
            Some(&sha),
            Some(sums.as_bytes()),
            Some(sig_buf),
            Some(&pk_hex),
            true,
            Lang::En,
        )
        .unwrap();
    }

    // Tampered SHA256SUMS fails verification.
    let tampered_sums = format!("{}  {asset_name}\n", "f".repeat(64));
    assert!(verify_release_provenance(
        payload,
        asset_name,
        payload.len() as u64,
        Some(&sha),
        Some(tampered_sums.as_bytes()),
        Some(&raw_sig),
        Some(&pk_hex),
        true,
        Lang::En,
    )
    .is_err());

    // Missing signature when pubkey is configured fails closed.
    assert!(verify_release_provenance(
        payload,
        asset_name,
        payload.len() as u64,
        Some(&sha),
        Some(sums.as_bytes()),
        None,
        Some(&pk_hex),
        true,
        Lang::En,
    )
    .is_err());

    // Missing pubkey when signature is required fails closed.
    assert!(verify_release_provenance(
        payload,
        asset_name,
        payload.len() as u64,
        Some(&sha),
        Some(sums.as_bytes()),
        Some(&raw_sig),
        None,
        true,
        Lang::En,
    )
    .is_err());

    // Wrong signing key fails verification.
    let other_sk = SigningKey::from_bytes(&[9u8; 32]);
    let other_sig = other_sk.sign(sums.as_bytes()).to_bytes();
    assert!(verify_release_provenance(
        payload,
        asset_name,
        payload.len() as u64,
        Some(&sha),
        Some(sums.as_bytes()),
        Some(&other_sig),
        Some(&pk_hex),
        true,
        Lang::En,
    )
    .is_err());
}

#[test]
fn sanitize_asset_filename_rejects_dots_and_empty() {
    assert_eq!(sanitize_asset_filename(""), "krono_update.bin");
    assert_eq!(sanitize_asset_filename("."), "krono_update.bin");
    assert_eq!(sanitize_asset_filename(".."), "krono_update.bin");
    assert_eq!(sanitize_asset_filename("..."), "krono_update.bin");
    assert_eq!(sanitize_asset_filename(".hidden"), "krono_update.bin");
    assert_eq!(sanitize_asset_filename("../evil.exe"), "krono_update.bin");
    assert_eq!(
        sanitize_asset_filename("krono-v0.4.1-setup.exe"),
        "krono-v0.4.1-setup.exe"
    );
}

#[test]
fn sha256_hex_matches_known_vectors_across_block_boundaries() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    // 56 bytes triggers the two-block padding path in SHA-256.
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

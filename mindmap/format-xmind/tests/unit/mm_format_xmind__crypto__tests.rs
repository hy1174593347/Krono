// mm_format_xmind 的 crypto 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/format-xmind/src/crypto.rs (mod tests)

use super::*;

#[test]
fn fips_197_aes_128_and_256_vectors() {
    // FIPS-197 Appendix B: AES-128
    let key128 = [
        0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f,
        0x3c,
    ];
    let pt = [
        0x32, 0x43, 0xf6, 0xa8, 0x88, 0x5a, 0x30, 0x8d, 0x31, 0x31, 0x98, 0xa2, 0xe0, 0x37, 0x07,
        0x34,
    ];
    let expected = [
        0x39, 0x25, 0x84, 0x1d, 0x02, 0xdc, 0x09, 0xfb, 0xdc, 0x11, 0x85, 0x97, 0x19, 0x6a, 0x0b,
        0x32,
    ];
    let aes = AesKey::new(&key128).ok();
    assert!(aes.is_some());
    if let Some(aes) = aes {
        let ct = aes.encrypt_block(&pt);
        assert_eq!(ct, expected);
        assert_eq!(aes.decrypt_block(&ct), pt);
    }

    // FIPS-197 Appendix C.3: AES-256
    let key256: [u8; 32] = std::array::from_fn(|i| i as u8);
    let pt256: [u8; 16] = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ];
    let expected256: [u8; 16] = [
        0x8e, 0xa2, 0xb7, 0xca, 0x51, 0x67, 0x45, 0xbf, 0xea, 0xfc, 0x49, 0x90, 0x4b, 0x49, 0x60,
        0x89,
    ];
    if let Ok(aes256) = AesKey::new(&key256) {
        let ct = aes256.encrypt_block(&pt256);
        assert_eq!(ct, expected256);
        assert_eq!(aes256.decrypt_block(&ct), pt256);
    } else {
        unreachable!();
    }
}

#[test]
fn rfc_4231_hmac_sha512_and_entry_roundtrip() {
    // RFC 4231 Test Case 2: key = "Jefe", data = "what do ya want for nothing?"
    let mac = hmac_sha512(b"Jefe", b"what do ya want for nothing?");
    assert_eq!(&mac[..8], &[0x16, 0x4b, 0x7a, 0x7b, 0xfc, 0xf8, 0x19, 0xe2]);

    let plaintext = br#"[{"id":"s1","rootTopic":{"id":"r1","title":"top secret"}}]"#;
    let enc = encrypt_entry(plaintext, "correct-horse-battery-staple");
    assert!(enc.is_ok());
    if let Ok((ct, meta)) = enc {
        assert_ne!(ct, plaintext);
        assert!(!String::from_utf8_lossy(&ct).contains("top secret"));
        let dec = decrypt_entry(&ct, &meta, "correct-horse-battery-staple");
        assert_eq!(dec.ok().as_deref(), Some(plaintext.as_slice()));
        assert!(decrypt_entry(&ct, &meta, "wrong-password").is_err());
    }
}

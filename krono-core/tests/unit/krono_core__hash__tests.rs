// Auto-moved from krono-core/src/hash.rs (mod tests)

use super::*;

#[test]
fn matches_git_hash_object() {
    assert_eq!(
        git_blob_sha1(b"hello\n"),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
    assert_eq!(
        git_blob_sha1(b""),
        "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
    );
}

#[test]
fn normalizes_crlf_and_lf_to_identical_sha1() {
    let crlf = normalize_lf_bytes(b"hello\r\nworld\r");
    let lf = normalize_lf_bytes(b"hello\nworld\n");
    assert_eq!(crlf, lf);
    assert_eq!(git_blob_sha1(&crlf), git_blob_sha1(&lf));
}

//! 跨模块共享的小工具函数与常量。（AI 补充的中文注释）

/// FNV-1a 64 位哈希：用于缓存文件名与内容指纹比较。
pub(crate) fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// 按字符截断 `s`，超长时追加省略号。
pub(crate) fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", head.trim_end())
    } else {
        head
    }
}

/// 常用图片扩展名白名单（不含点号）；与 krono_core::path::IMAGE_EXTENSIONS 对齐。
pub(crate) const IMAGE_FILE_EXTS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

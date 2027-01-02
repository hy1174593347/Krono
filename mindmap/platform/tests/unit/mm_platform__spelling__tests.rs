// mm_platform 的 spelling 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/platform/src/spelling.rs (mod tests)
// Tests live under tests/ now; this crate denies unwrap/expect in production
// code, but a panicking test is exactly what we want here.
        // This crate denies unwrap/expect/panic in production code (see
        // Cargo.toml [lints.clippy]); a panicking test is exactly what we
        // want, so allow it per-item. NOTE: outer attribute because this
        // file is compiled via `mod tests { include!(...) }`, where inner
        // attributes at file top are not the module root.
        #[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
        #[test]
        fn ispell_answers_line_up_with_the_words() {
            let text = "@(#) International Ispell Version 3.2.06\n*\n\n\
                        & teh 3 1: the, tea, ten\n\n+ RUN\n\n# qzxv 1\n\n";
            let found = super::parse(text, 4).unwrap();
            assert_eq!(found[0], None);
            assert_eq!(found[1].as_deref().unwrap(), ["the", "tea", "ten"]);
            assert_eq!(found[2], None);
            assert_eq!(found[3].as_deref().unwrap(), [""; 0]);
            assert!(super::parse(text, 3).is_none(), "对不上就不用");
        }
    

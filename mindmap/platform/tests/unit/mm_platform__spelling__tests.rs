// Auto-moved from mindmap/platform/src/spelling.rs (mod tests)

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
    

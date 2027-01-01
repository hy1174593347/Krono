// Auto-moved from mindmap/desktop/src/style_window.rs (mod tests)

use super::*;

/// 画不出样图时不能每帧重来，等下一次改动才再试。
#[test]
fn a_failed_sample_waits_for_the_next_change() {
    let (mut sample, mut tries) = (Sample::Stale, 0);
    for _ in 0..5 {
        sample.refresh(|| {
            tries += 1;
            false
        });
    }
    assert_eq!((sample, tries), (Sample::Failed, 1));
    sample = Sample::Stale;
    sample.refresh(|| true);
    assert_eq!(sample, Sample::Fresh);
}

#[test]
fn sample_pictures_survive_the_text_encoding() {
    let cases = [("", vec![]), ("YQ==", vec![97]), ("YWI=", vec![97, 98])];
    for (text, bytes) in cases {
        assert_eq!(unbase64(text), bytes);
    }
    assert_eq!(unbase64("AP8+P4A="), [0, 255, 62, 63, 128]);
}

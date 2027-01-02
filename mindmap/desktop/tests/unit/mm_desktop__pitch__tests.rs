// mm_desktop 的 pitch 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/pitch.rs (mod tests)

use super::fade_frame;
#[test]
fn first_frame_is_visible() {
    let ((idx, start), opacity) = fade_frame(None, 0, true, 1.0);
    assert_eq!(idx, 0);
    assert!(start.is_infinite() && start < 0.0);
    assert!((opacity - 1.0).abs() < f32::EPSILON);
}

#[test]
fn page_change_starts_fade() {
    let prev = Some((0, 0.0_f64));
    let ((idx, start), opacity) = fade_frame(prev, 1, true, 5.0);
    assert_eq!(idx, 1);
    assert!((start - 5.0).abs() < f64::EPSILON);
    assert!(opacity.abs() < f32::EPSILON);
}

#[test]
fn halfway_opacity() {
    let prev = Some((1, 0.0_f64));
    let ((idx, start), opacity) = fade_frame(prev, 1, true, 0.09);
    assert_eq!(idx, 1);
    assert!((start - 0.0).abs() < f64::EPSILON);
    assert!((opacity - 0.5).abs() < 0.01);
}

#[test]
fn finished_opacity() {
    let prev = Some((1, 0.0_f64));
    let ((idx, start), opacity) = fade_frame(prev, 1, true, 0.18);
    assert_eq!(idx, 1);
    assert!((start - 0.0).abs() < f64::EPSILON);
    assert!((opacity - 1.0).abs() < f32::EPSILON);
}

#[test]
fn disable_during_fade() {
    // 先开启并换页，产生 prev
    let prev = Some((1, 0.0_f64));
    let ((idx, start), opacity) = fade_frame(prev, 1, true, 0.05);
    assert_eq!(idx, 1);
    assert!(opacity > 0.0 && opacity < 1.0);

    // 关闭动效：返回完全可见，不闪
    let ((idx2, start2), opacity2) = fade_frame(Some((1, start)), 1, false, 0.06);
    assert_eq!(idx2, 1);
    assert!(start2.is_infinite() && start2 < 0.0);
    assert!((opacity2 - 1.0).abs() < f32::EPSILON);

    // 再开启：prev 的 start 为 NEG_INFINITY，elapsed 极大，opacity 钳位到 1.0，不闪
    let ((idx3, start3), opacity3) = fade_frame(Some((1, start2)), 1, true, 0.07);
    assert_eq!(idx3, 1);
    assert!(start3.is_infinite() && start3 < 0.0);
    assert!((opacity3 - 1.0).abs() < f32::EPSILON);
}

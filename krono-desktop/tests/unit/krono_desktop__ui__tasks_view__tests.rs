// Auto-moved from krono-desktop/src/ui/tasks_view.rs (mod tests)

use super::*;

#[test]
fn compute_visible_task_slice_handles_variable_row_heights() {
    let heights = vec![44.0, 90.0, 50.0, 80.0, 44.0];
    let (first, last, before_h, after_h) = compute_visible_task_slice(&heights, 50.0, 180.0);
    assert_eq!(first, 1);
    assert_eq!(last, 3);
    assert_eq!(before_h, 44.0);
    assert_eq!(after_h, 124.0);
}

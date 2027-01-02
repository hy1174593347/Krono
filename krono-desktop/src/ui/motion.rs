//! 动效：缓动函数与颜色插值。（AI 补充的中文注释）
use eframe::egui::{self, Color32};
use std::time::Instant;

#[inline]
/// ease out cubic。
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

#[inline]
/// ease in out cubic。
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
    }
}

/// Subtle overshoot (~5%) for checkboxes, badges, and toggle check indicators.
#[inline]
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.35_f32;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

#[inline]
/// 插值 f32。
pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
/// 插值颜色。
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(
        lerp_f32(ar as f32, br as f32, t).round() as u8,
        lerp_f32(ag as f32, bg as f32, t).round() as u8,
        lerp_f32(ab as f32, bb as f32, t).round() as u8,
        lerp_f32(aa as f32, ba as f32, t).round() as u8,
    )
}

#[inline]
/// with alpha。
pub fn with_alpha(c: Color32, factor: f32) -> Color32 {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    let na = ((a as f32) * factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(r, g, b, na)
}

/// anim bool eased。
pub fn anim_bool_eased(ctx: &egui::Context, id: egui::Id, target: bool, duration_secs: f32) -> f32 {
    let raw = ctx.animate_bool_with_time(id, target, duration_secs);
    if raw > 0.001 && raw < 0.999 {
        ctx.request_repaint();
    }
    let s = raw.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// anim 值 smooth。
pub fn anim_value_smooth(
    ctx: &egui::Context,
    id: egui::Id,
    target: f32,
    duration_secs: f32,
) -> f32 {
    let val = ctx.animate_value_with_time(id, target, duration_secs);
    if (val - target).abs() > 0.25 {
        ctx.request_repaint();
    }
    val
}

/// Time-based entrance progress in `0.0..=1.0`, returning `1.0` once settled (0% CPU at idle).
pub fn anim_since(ctx: &egui::Context, started_at: Option<Instant>, duration_secs: f32) -> f32 {
    let Some(at) = started_at else {
        return 1.0;
    };
    let dur = duration_secs.max(0.01);
    let raw = (at.elapsed().as_secs_f32() / dur).clamp(0.0, 1.0);
    if raw < 0.999 {
        ctx.request_repaint();
        ease_out_cubic(raw)
    } else {
        1.0
    }
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__ui__motion__tests.rs"]
mod tests;

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Stroke};

/// Hard visual speed cap (2.7 rev/s) — brisk yet safely below the 3.0 rev/s
/// 5-blade stroboscopic aliasing limit at 30 fps.
pub const MAX_VISUAL_REV_PER_SEC: f32 = 2.7;
pub const MAX_STEP_DT_SECS: f32 = 0.1;

#[derive(Debug, Clone, Copy, Default)]
pub struct FanAnimState {
    pub angle_rad: f32,
    pub angular_vel_rad: f32,
}

impl FanAnimState {
    pub fn is_moving(&self) -> bool {
        self.angular_vel_rad.abs() > 0.01
    }
}

/// Computes normalized fan speed in `[0.0, 1.0]` using the session's observed
/// `[min_observed_rpm .. max_observed_rpm]` range (with optional user-configured max).
/// Returns `0.0` when `rpm <= 0.0`.
pub fn compute_fan_target_ratio(
    rpm: f64,
    min_observed_rpm: Option<f64>,
    max_observed_rpm: f64,
    configured_max_rpm: Option<f64>,
) -> f32 {
    if rpm <= 0.0 {
        return 0.0;
    }
    let max_ref = configured_max_rpm
        .filter(|&v| v > 0.0)
        .unwrap_or(max_observed_rpm)
        .max(rpm);
    let min_ref = min_observed_rpm
        .filter(|&v| v > 0.0)
        .unwrap_or(rpm)
        .min(rpm);

    let span = max_ref - min_ref;
    if span < 1.0 {
        // Steady RPM so far: spin briskly instead of sitting at the minimum floor.
        return 0.75;
    }
    ((rpm - min_ref) / span).clamp(0.0, 1.0) as f32
}

/// Pure animation step with cadenced inertia (~2.5 s coast-down) and strict visual speed cap.
/// Combines exponential smoothing with a hard angular-acceleration limit so abrupt RPM drops
/// (e.g., 1800 -> 100 RPM) decelerate smoothly rather than snapping.
pub fn step_fan_animation(state: FanAnimState, target_ratio: f32, dt_secs: f32) -> FanAnimState {
    let dt = dt_secs.clamp(0.0, MAX_STEP_DT_SECS);
    let ratio = target_ratio.clamp(0.0, 1.0);

    let max_vel = MAX_VISUAL_REV_PER_SEC * TAU;
    let target_vel = if ratio <= 0.0 {
        0.0
    } else {
        ((0.30 + 0.70 * ratio) * max_vel).min(max_vel)
    };

    // Gentle exponential pull + hard slew-rate cap (~2.3 s full 100% -> 0% coast).
    let alpha = 1.0 - (-dt * 1.6).exp();
    let desired_delta = (target_vel - state.angular_vel_rad) * alpha;
    let max_delta = (max_vel / 2.3) * dt;
    let mut vel = state.angular_vel_rad + desired_delta.clamp(-max_delta, max_delta);

    if target_vel == 0.0 && vel.abs() < 0.08 {
        vel = 0.0;
    }
    vel = vel.clamp(0.0, max_vel);

    let angle = (state.angle_rad + vel * dt).rem_euclid(TAU);
    FanAnimState {
        angle_rad: angle,
        angular_vel_rad: vel,
    }
}

/// Draws a 5-blade fan icon using egui's `Painter`, scaling cleanly from 16 px to 80 px.
pub fn draw_fan_icon(ui: &mut egui::Ui, size: f32, angle_rad: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let center = rect.center();
    let r = size * 0.45;
    let painter = ui.painter();
    let ring_stroke = (size * 0.035).clamp(1.2, 2.5);

    painter.circle_filled(
        center,
        r,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 14),
    );
    painter.circle_stroke(
        center,
        r,
        Stroke::new(
            ring_stroke,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 95),
        ),
    );

    let blades = 5;
    let hub_r = r * 0.24;
    let blade_len = r * 0.84;
    let blade_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 215);
    for i in 0..blades {
        let a = angle_rad + (i as f32) * (TAU / blades as f32);
        let a_mid = a + 0.24;
        let a_lead = a + 0.56;
        let p0 = center + egui::vec2(hub_r * a.cos(), hub_r * a.sin());
        let p1 = center
            + egui::vec2(
                blade_len * 0.92 * a_mid.cos(),
                blade_len * 0.92 * a_mid.sin(),
            );
        let p2 = center + egui::vec2(blade_len * a_lead.cos(), blade_len * a_lead.sin());
        let p3 = center
            + egui::vec2(
                blade_len * 0.52 * (a_lead + 0.14).cos(),
                blade_len * 0.52 * (a_lead + 0.14).sin(),
            );
        painter.add(egui::Shape::convex_polygon(
            vec![p0, p1, p2, p3],
            blade_fill,
            Stroke::NONE,
        ));
    }

    painter.circle_filled(center, hub_r, color);
    painter.circle_filled(
        center,
        hub_r * 0.42,
        Color32::from_rgba_unmultiplied(18, 20, 28, 220),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_fan_target_ratio_uses_session_min_max() {
        assert_eq!(
            compute_fan_target_ratio(0.0, Some(800.0), 1800.0, None),
            0.0
        );
        // Steady RPM (min == max) -> 0.75
        assert!((compute_fan_target_ratio(1500.0, Some(1500.0), 1500.0, None) - 0.75).abs() < 1e-5);
        // Midpoint of [800 .. 1800] -> 0.5
        assert!((compute_fan_target_ratio(1300.0, Some(800.0), 1800.0, None) - 0.5).abs() < 1e-5);
        // At session max -> 1.0
        assert!((compute_fan_target_ratio(1800.0, Some(800.0), 1800.0, None) - 1.0).abs() < 1e-5);
        // User-configured max overrides session max
        assert!(
            (compute_fan_target_ratio(1300.0, Some(800.0), 1800.0, Some(2800.0)) - 0.25).abs()
                < 1e-5
        );
    }

    #[test]
    fn test_fan_animation_zero_rpm_stops() {
        let mut s = FanAnimState {
            angle_rad: 1.0,
            angular_vel_rad: MAX_VISUAL_REV_PER_SEC * TAU,
        };
        for _ in 0..150 {
            s = step_fan_animation(s, 0.0, 0.033);
        }
        assert_eq!(s.angular_vel_rad, 0.0);
        assert!(!s.is_moving());
    }

    #[test]
    fn test_fan_animation_cadenced_deceleration_no_abrupt_jump() {
        let max_vel = MAX_VISUAL_REV_PER_SEC * TAU;
        let mut s = FanAnimState {
            angle_rad: 0.0,
            angular_vel_rad: max_vel,
        };
        // After 10 frames (~0.33s) of sudden drop to 0, it should still be coasting above 50% speed.
        for _ in 0..10 {
            s = step_fan_animation(s, 0.0, 0.033);
        }
        assert!(s.angular_vel_rad > max_vel * 0.5);
        assert!(s.angular_vel_rad < max_vel * 0.95);
    }

    #[test]
    fn test_fan_animation_startup_ramps_and_caps_speed() {
        let mut s = FanAnimState::default();
        let max_vel = MAX_VISUAL_REV_PER_SEC * TAU;
        for _ in 0..200 {
            s = step_fan_animation(s, 5.0, 0.033);
        }
        assert!(s.angular_vel_rad > 0.0);
        assert!(s.angular_vel_rad <= max_vel + 1e-4);
    }

    #[test]
    fn test_fan_animation_clamps_large_dt() {
        let s0 = FanAnimState {
            angle_rad: 0.0,
            angular_vel_rad: MAX_VISUAL_REV_PER_SEC * TAU,
        };
        let s1 = step_fan_animation(s0, 1.0, 10.0);
        let max_delta = MAX_VISUAL_REV_PER_SEC * TAU * MAX_STEP_DT_SECS + 1e-3;
        assert!(s1.angle_rad <= max_delta);
    }
}

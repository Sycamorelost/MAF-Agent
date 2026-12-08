//! 状态岛窗口单测:停靠判定、横条尺寸、越界收敛。

use super::*;

/// 横条在屏幕左/右边缘 28px 内判为竖排,其它位置保持横排。
#[test]
fn dock_detects_vertical_only_near_edges() {
    let work = (0, 0, 1920, 1040);
    let bar = PhysicalSize::new(920, 44);
    assert!(docked_vertical(PhysicalPosition::new(0, 120), bar, work));
    assert!(docked_vertical(PhysicalPosition::new(1000, 120), bar, work));
    assert!(!docked_vertical(PhysicalPosition::new(500, 120), bar, work));
}

/// 两种形态的原生窗口尺寸包含四边透明余量。
#[test]
fn bar_sizes_follow_orientation() {
    assert_eq!(bar_size(false, 920.0), (924.0, 48.0));
    assert_eq!(bar_size(true, 920.0), (48.0, 304.0));
}

/// 自定义宽度被限制在安全范围内,异常值回退默认宽度。
#[test]
fn custom_width_is_normalized() {
    assert_eq!(bar_size(false, 760.0).0, 764.0);
    assert_eq!(bar_size(false, 100.0).0, BAR_MIN_W + 4.0);
    assert_eq!(bar_size(false, f64::NAN).0, BAR_W + 4.0);
}

/// 越界收敛:窗口大于工作区时贴左上角,不产生负坐标。
#[test]
fn clamp_keeps_window_inside_work_area() {
    assert_eq!(clamp(-30, 0, 900), 0);
    assert_eq!(clamp(1200, 0, 900), 900);
    assert_eq!(clamp(40, 0, 900), 40);
    assert_eq!(clamp(10, 0, -10), 0);
}

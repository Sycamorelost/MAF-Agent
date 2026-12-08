//! 状态岛浮窗定位单测:横排下/上、竖排左/右、越界收敛。

use super::place;

/// 模拟 1920×1040 工作区(物理像素)。
const WORK: (i32, i32, i32, i32) = (0, 0, 1920, 1040);
/// 横条与浮窗的间距。
const GAP: i32 = 8;

/// 横排、下方有空间:窗口与横条同宽并左对齐,可见区间距由调用方扣除透明余量。
#[test]
fn opens_below_when_room() {
    let (x, y, side) = place((500, 0, 920, 44), WORK, false, (920, 380), GAP);
    assert_eq!(side, "below");
    assert_eq!((x, y), (500, 52));
}

/// 横条贴屏幕底部:改到上方,底边仍与横条保持间距。
#[test]
fn flips_above_near_bottom() {
    let (_, y, side) = place((500, 900, 920, 44), WORK, false, (520, 380), GAP);
    assert_eq!(side, "above");
    assert_eq!(y, 900 - GAP - 380);
}

/// 侧边栏贴左屏边:浮窗在横条右侧。
#[test]
fn vertical_left_dock_opens_right() {
    let (x, y, side) = place((0, 300, 44, 300), WORK, true, (340, 300), GAP);
    assert_eq!(side, "right");
    assert_eq!((x, y), (52, 300));
}

/// 侧边栏贴右屏边:浮窗在横条左侧。
#[test]
fn vertical_right_dock_opens_left() {
    let (x, _, side) = place((1876, 300, 44, 300), WORK, true, (340, 300), GAP);
    assert_eq!(side, "left");
    assert_eq!(x, 1876 - GAP - 340);
}

/// 横条太靠右下时浮窗整体收回工作区,不越界。
#[test]
fn clamps_into_work_area() {
    let (x, y, _) = place((1500, 1000, 920, 44), WORK, false, (520, 380), GAP);
    assert!(x <= 1920 - 520);
    assert!(y <= 1040 - 380);
}

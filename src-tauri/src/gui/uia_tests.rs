use super::*;

#[test]
fn control_type_names_cover_common_controls() {
    assert_eq!(control_type_name(50000), "button");
    assert_eq!(control_type_name(50004), "edit");
    assert_eq!(control_type_name(50033), "pane");
    assert_eq!(control_type_name(59999), "control_59999");
}

#[test]
fn rect_close_tolerates_small_drift() {
    assert!(rect_close([10, 10, 110, 40], [12, 9, 108, 43]));
    assert!(!rect_close([10, 10, 110, 40], [0, 0, 110, 40]));
    assert!(
        rect_close([1, 2, 3, 4], [0, 0, 0, 0]),
        "目标矩形缺失时不做校验"
    );
}

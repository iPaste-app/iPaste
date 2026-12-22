use super::*;

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn negative_origins_and_gaps_preserve_front_to_back_order() {
    let left = rect(-1920, -200, 1920, 1080);
    let main = rect(0, 0, 2560, 1440);
    let front = rect(-100, 100, 400, 300);
    let back = rect(-2000, -300, 1000, 900);
    let gap = rect(100, -200, 800, 200);
    let offscreen = rect(2560, 20, 640, 480);
    let desktop = Desktop::from_parts(
        vec![left, main],
        vec![front, gap, offscreen, back],
        (-10, -15),
    )
    .unwrap();
    assert_eq!(desktop.bounds, rect(-1920, -200, 4480, 1640));
    assert_eq!(desktop.monitors, [left, main]);
    assert_eq!(desktop.windows, [front, rect(-1920, -200, 920, 800)]);
    assert_eq!(desktop.cursor, (-10, -15));
}

#[test]
fn shared_edges_are_not_double_counted() {
    let left = rect(-640, 0, 640, 480);
    let right = rect(0, 0, 640, 480);
    let region = rect(-1, 7, 3, 1);
    assert_eq!(left.intersection(right), None);
    assert_eq!(region.intersection(left), Some(rect(-1, 7, 1, 1)));
    assert_eq!(region.intersection(right), Some(rect(0, 7, 2, 1)));
}

#[test]
fn invalid_geometry_is_rejected_before_native_calls() {
    assert!(Desktop::from_parts(Vec::new(), Vec::new(), (0, 0)).is_err());
    for area in [
        rect(0, 0, 0, 1),
        rect(0, 0, 1, 0),
        rect(i32::MAX, 0, 1, 1),
        rect(0, i32::MAX - 1, 1, 2),
        rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX),
        rect(0, 0, 1_000_000, 1_000_000),
    ] {
        assert!(area.validate().is_err());
    }
    assert!(rect(-4096, -100, 8192, 4320).validate().is_ok());
}

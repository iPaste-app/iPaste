use super::*;

const SIZE: Point = (3839.0, 2159.0);
const CENTRE: Point = (SIZE.0 * 0.5, SIZE.1 * 0.5);

fn sample(camera: &mut Framing, ms: u64, mouse: Point, press: bool) -> View {
    camera
        .sample(
            SIZE,
            Some(mouse),
            press.then_some(mouse),
            Duration::from_millis(ms),
        )
        .unwrap_or_default()
}

#[test]
fn the_lens_tracks_elapsed_time_even_across_a_missed_release_deadline() {
    let mut dense = Framing::default();
    let mut sparse = Framing::default();
    sample(&mut sparse, 0, CENTRE, true);
    for ms in (0..=4000).step_by(10) {
        let view = sample(&mut dense, ms, CENTRE, ms == 0);
        if ms == 300 {
            assert!((1.30..1.42).contains(&view.scale()));
        }
        if ms == 1200 {
            assert!((1.59..=1.601).contains(&view.scale()));
        }
        if matches!(ms, 300 | 1200 | 2170 | 2800 | 4000) {
            let skipped = sample(&mut sparse, ms, CENTRE, false);
            assert!((view.scale() - skipped.scale()).abs() < 0.0001);
        }
    }
    assert!(dense.0.is_none() && sparse.0.is_none());
}

#[test]
fn small_moves_are_still_and_double_clicks_extend_the_same_shot() {
    let mut camera = Framing::default();
    sample(&mut camera, 0, CENTRE, true);
    let near = (CENTRE.0 + 84.0, CENTRE.1 - 21.0);
    let before = sample(&mut camera, 1430, near, false);
    let after = sample(&mut camera, 1430, near, true);
    assert_eq!(before.pivot, CENTRE);
    assert_eq!(before.crop, after.crop);
    assert_eq!(before.pivot, after.pivot);
    assert!(sample(&mut camera, 2600, near, false).scale() > 1.59);
}

#[test]
fn a_press_during_pullback_preserves_position_and_momentum() {
    let mut camera = Framing::default();
    sample(&mut camera, 0, CENTRE, true);
    let before = sample(&mut camera, 2020, CENTRE, false);
    let speed = camera.0.as_ref().unwrap().lens.velocity;
    assert!(speed < 0.0);
    let after = sample(&mut camera, 2020, (3550., 100.), true);
    assert_eq!(before.crop, after.crop);
    assert_eq!(before.pivot, after.pivot);
    assert_eq!(camera.0.as_ref().unwrap().lens.velocity, speed);
    assert!(sample(&mut camera, 3020, (3550., 100.), false).scale() > 1.59);
}

#[test]
fn a_sweep_pans_without_pulling_back_or_exposing_empty_pixels() {
    let mut camera = Framing::default();
    sample(&mut camera, 0, CENTRE, true);
    let mut previous = sample(&mut camera, 1000, CENTRE, false);
    for step in 1..=60 {
        let x = CENTRE.0 + step as f32 * 31.0;
        let view = sample(&mut camera, 1000 + step * 16, (x, CENTRE.1), false);
        assert!(view.scale() > 1.59);
        assert!((0.0..=SIZE.0).contains(&view.pivot.0));
        assert!((view.pivot.0 - previous.pivot.0).abs() < SIZE.0 * 0.08);
        let projected = view.project((x, CENTRE.1));
        assert!((0.0..=SIZE.0).contains(&projected.0));
        assert!((projected.0 * (1.0 - view.crop) + view.pivot.0 * view.crop - x).abs() < 0.001);
        previous = view;
    }
    assert!(previous.pivot.0 > SIZE.0 * 0.9);
}

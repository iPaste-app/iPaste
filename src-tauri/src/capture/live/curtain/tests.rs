//! Only synthetic coordinates and ownership probes. No HWNDs, desktop access or
//! capture calls are needed to check which pixels the OS will be asked to cover.
use super::{
    geometry::{plan, Tone},
    Action, Rect, Step,
};
use std::{collections::BTreeMap, rc::Rc};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

// Independent pixel oracle for small synthetic desktops (including the gaps).
// Distances are to the last selected pixel, not to an inclusive right/bottom.
fn check_pixels(area: Rect, screens: &[Rect], scales: &[f64], strokes: &[i32]) {
    let panes = plan(area, screens, scales).unwrap();
    let mut painted = BTreeMap::new();
    for (r, tone) in panes {
        assert!(r.left < r.right && r.top < r.bottom);
        for y in r.top..r.bottom {
            for x in r.left..r.right {
                assert!(
                    painted.insert((x, y), tone).is_none(),
                    "double tint at {x},{y}"
                );
            }
        }
    }
    let right = area.x + area.width as i32 - 1;
    let bottom = area.y + area.height as i32 - 1;
    for (s, &stroke) in screens.iter().zip(strokes) {
        for y in s.y..s.y + s.height as i32 {
            for x in s.x..s.x + s.width as i32 {
                let dx = (x - x.clamp(area.x, right)).abs();
                let dy = (y - y.clamp(area.y, bottom)).abs();
                let expected = match dx.max(dy) {
                    0 => None,
                    d if d <= stroke => Some(Tone::Blue),
                    d if d == stroke + 1 => Some(Tone::Keyline),
                    _ => Some(Tone::Shade),
                };
                assert_eq!(painted.remove(&(x, y)), expected, "{area:?} at {x},{y}");
            }
        }
    }
    assert!(painted.is_empty(), "paint outside a physical monitor");
}

#[test]
fn mixed_dpi_has_no_inner_border_or_seam_on_a_negative_origin_desktop() {
    let screens = [
        rect(-28, -6, 28, 24),
        rect(0, 0, 32, 24),
        rect(7, -16, 18, 14),
    ];
    for area in [rect(-16, 5, 33, 9), rect(-3, -8, 17, 11), screens[0]] {
        check_pixels(area, &screens, &[1.25, 2.0, 1.0], &[3, 4, 2]);
    }
}

#[test]
fn every_edge_and_one_pixel_selection_clips_outward_only() {
    let screen = rect(-4, -3, 9, 7);
    for x in -4..5 {
        for y in -3..4 {
            for width in [1, (5 - x) as u32] {
                for height in [1, (4 - y) as u32] {
                    check_pixels(rect(x, y, width, height), &[screen], &[1.5], &[3]);
                }
            }
        }
    }
}

#[test]
fn fullscreen_and_cloned_outputs_do_not_allocate_redundant_panes() {
    let primary = rect(0, 0, 3840, 2160);
    let far = rect(-2200, -120, 1920, 1080);
    assert!(plan(primary, &[primary], &[1.5]).unwrap().is_empty());
    let panes = plan(primary, &[primary, far, far], &[1.5, 1.0, 1.0]).unwrap();
    assert_eq!(panes.len(), 1);
    assert_eq!(panes[0].1, Tone::Shade);
    assert!(
        plan(rect(-2200, -120, 6040, 2280), &[primary, far], &[1.5, 1.0])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn outward_expansion_saturates_but_invalid_physical_extents_fail() {
    let screen = rect(i32::MIN, i32::MAX - 32, 32, 32);
    assert!(plan(screen, &[screen], &[2.0]).unwrap().is_empty());
    assert!(plan(screen, &[screen], &[]).is_err());
    assert!(plan(screen, &[], &[]).is_err());
    let invalid = [
        rect(0, 0, 0, 5),
        rect(i32::MAX - 1, 0, 2, 1),
        rect(-1, 0, u32::MAX, 1),
    ];
    for bad in invalid {
        assert!(plan(bad, &[screen], &[1.0]).is_err());
        assert!(plan(screen, &[bad], &[1.0]).is_err());
    }
}

#[test]
fn pause_undo_resume_reuse_one_guard_until_session_teardown() {
    let guard = Rc::new(());
    let lifetime = Rc::downgrade(&guard);
    let mut slot = Some(guard);
    for action in [
        Action::Sample,
        Action::Pause,
        Action::Undo,
        Action::Resume,
        Action::Sample,
    ] {
        let step = Step::begin(&mut slot, &action, false, || {
            panic!("unexpected recreation")
        })
        .unwrap();
        assert!(slot.is_none());
        step.finish(&mut slot, false);
        assert_eq!(lifetime.strong_count(), 1);
    }
    drop(slot); // cancellation or the window's resource table being cleared
    assert!(lifetime.upgrade().is_none());
}

#[test]
fn stop_and_automatic_finish_release_only_after_the_last_sample() {
    for (action, finished) in [(Action::Stop, false), (Action::Sample, true)] {
        let guard = Rc::new(());
        let lifetime = Rc::downgrade(&guard);
        let mut slot = Some(guard);
        let last = Step::begin(&mut slot, &action, false, || unreachable!()).unwrap();
        assert_eq!(lifetime.strong_count(), 1);
        last.finish(&mut slot, finished);
        assert!(slot.is_none() && lifetime.upgrade().is_none());
        let done = Step::begin(&mut slot, &Action::Sample, true, || unreachable!()).unwrap();
        done.finish(&mut slot, true);
        assert!(slot.is_none());
    }
}

#[test]
fn failure_drops_immediately_and_only_a_retry_reopens() {
    let guard = Rc::new(());
    let lifetime = Rc::downgrade(&guard);
    let mut slot = Some(guard);
    let failed = Step::begin(&mut slot, &Action::Sample, false, || unreachable!()).unwrap();
    drop(failed); // early return before the status or preview was produced
    assert!(slot.is_none() && lifetime.upgrade().is_none());
    let pause = Step::begin(&mut slot, &Action::Pause, false, || unreachable!()).unwrap();
    pause.finish(&mut slot, false);
    assert!(slot.is_none());
    assert!(Step::begin(&mut slot, &Action::Resume, false, || Err("display".into())).is_err());
    let retry = Step::begin(&mut slot, &Action::Resume, false, || Ok(Rc::new(()))).unwrap();
    retry.finish(&mut slot, false);
    assert!(slot.is_some());
}

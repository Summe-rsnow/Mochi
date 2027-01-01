//! Pure gesture, wheel-turn, overscroll, and swipe math helpers shared between
//! `manga_reader` and `novel_reader`.

use std::time::{Duration, Instant};

/// Minimum time between discrete wheel-triggered page turns.
pub const WHEEL_TURN_DEBOUNCE: Duration = Duration::from_millis(250);
/// Idle gap after which accumulated wheel overscroll resets to zero.
pub const WHEEL_OVERSCROLL_EXPIRY: Duration = Duration::from_millis(650);
/// Delay before snapping an incomplete wheel overscroll pull back to rest.
pub const WHEEL_OVERSCROLL_SNAP_DELAY: Duration = Duration::from_millis(320);
/// Maximum single wheel event delta absorbed into overscroll accumulation.
pub const WHEEL_OVERSCROLL_MAX_STEP: f32 = 90.0;
/// Overscroll magnitude at which the chapter-switch indicator becomes "ready".
pub const WHEEL_OVERSCROLL_READY: f32 = 140.0;
/// Overscroll magnitude that triggers a chapter switch.
pub const WHEEL_OVERSCROLL_TRIGGER: f32 = 220.0;
/// Visual pull multiplier applied to accumulated wheel overscroll.
pub const WHEEL_OVERSCROLL_PULL_SCALE: f32 = 1.1;
/// Maximum visual pull distance (pt) from wheel overscroll.
pub const WHEEL_OVERSCROLL_PULL_MAX: f32 = 240.0;

/// Minimum horizontal travel (pt) to claim a horizontal touch swipe.
pub const TOUCH_CLAIM_DX: f32 = 10.0;
/// Horizontal dominance ratio required for touch claim and swipe release.
pub const TOUCH_SWIPE_RATIO: f32 = 1.1;
/// Distance threshold (pt) to flip a page on touch release.
pub const TOUCH_SWIPE_DX: f32 = 36.0;
/// Velocity threshold (pt/s) to flip a page on touch release.
pub const TOUCH_SWIPE_VX: f32 = 350.0;
/// Minimum interval between consecutive touch-swipe page turns.
pub const TOUCH_SWIPE_DEBOUNCE: Duration = Duration::from_millis(180);

/// Distance threshold (pt) to flip a page on mouse drag release.
pub const MOUSE_SWIPE_DX: f32 = 48.0;
/// Horizontal dominance ratio required for mouse drag page flips.
pub const MOUSE_SWIPE_RATIO: f32 = 1.2;

/// Debouncer preventing rapid trackpad/wheel inertia bursts from flipping many pages at once.
#[derive(Debug, Default)]
pub struct WheelTurnThrottle {
    last_turn: Option<Instant>,
}

impl WheelTurnThrottle {
    /// Creates an empty throttle ready to accept the first wheel turn.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `Some(1)` (forward) or `Some(-1)` (backward) if `delta` is non-zero and the
    /// debounce window has elapsed since the previous accepted turn.
    pub fn evaluate(&mut self, delta: f32, now: Instant) -> Option<i32> {
        if delta.abs() <= 0.001 {
            return None;
        }
        let allow = self
            .last_turn
            .is_none_or(|prev| now.duration_since(prev) >= WHEEL_TURN_DEBOUNCE);
        if !allow {
            return None;
        }
        self.last_turn = Some(now);
        Some(if delta > 0.0 { 1 } else { -1 })
    }
}

/// Outcome of feeding a wheel event into [`WheelOverscrollState`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WheelOverscrollUpdate {
    /// Signed pull offset (pt): negative pulls upward (next chapter), positive pulls downward (prev chapter).
    pub pull_y: f32,
    /// True when accumulated downward pull at bottom is ready to switch to the next chapter.
    pub next_ready: bool,
    /// True when accumulated upward pull at top is ready to switch to the previous chapter.
    pub prev_ready: bool,
    /// `Some(1)` when next-chapter threshold is crossed, `Some(-1)` when prev-chapter is crossed.
    pub triggered: Option<i32>,
    /// Monotonic generation token for scheduling an idle snap-back timer when `triggered.is_none()`.
    pub reset_gen: u64,
}

/// Signed wheel overscroll accumulator for continuous-scroll chapter transitions.
///
/// Positive values accumulate downward scrolling at the bottom edge (next chapter);
/// negative values accumulate upward scrolling at the top edge (previous chapter).
#[derive(Debug, Default)]
pub struct WheelOverscrollState {
    accum: f32,
    last_event: Option<Instant>,
    reset_gen: u64,
}

impl WheelOverscrollState {
    /// Creates a zeroed overscroll state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds a signed scroll delta (`dy > 0` = down at bottom, `dy < 0` = up at top).
    pub fn push(&mut self, dy: f32, now: Instant) -> WheelOverscrollUpdate {
        let dir = if dy > 0.0 { 1 } else { -1 };
        let expired = self
            .last_event
            .is_none_or(|prev| now.duration_since(prev) > WHEEL_OVERSCROLL_EXPIRY);
        let prev_mag = if expired || (dir > 0 && self.accum < 0.0) || (dir < 0 && self.accum > 0.0)
        {
            0.0
        } else {
            self.accum.abs()
        };
        let mag = prev_mag + dy.abs().min(WHEEL_OVERSCROLL_MAX_STEP);
        self.last_event = Some(now);
        self.reset_gen = self.reset_gen.wrapping_add(1);
        let reset_gen = self.reset_gen;

        if mag >= WHEEL_OVERSCROLL_TRIGGER {
            self.accum = 0.0;
            return WheelOverscrollUpdate {
                pull_y: 0.0,
                next_ready: false,
                prev_ready: false,
                triggered: Some(dir),
                reset_gen,
            };
        }

        self.accum = if dir > 0 { mag } else { -mag };
        let pull_mag = (mag * WHEEL_OVERSCROLL_PULL_SCALE).min(WHEEL_OVERSCROLL_PULL_MAX);
        let pull_y = if dir > 0 { -pull_mag } else { pull_mag };
        let ready = mag >= WHEEL_OVERSCROLL_READY;
        WheelOverscrollUpdate {
            pull_y,
            next_ready: dir > 0 && ready,
            prev_ready: dir < 0 && ready,
            triggered: None,
            reset_gen,
        }
    }

    /// Returns `true` when an opposite-direction wheel event should cancel the active pull.
    pub fn should_cancel(&self, dy: f32) -> bool {
        (dy < 0.0 && self.accum > 0.0) || (dy > 0.0 && self.accum < 0.0)
    }

    /// Clears the accumulated pull immediately.
    pub fn reset(&mut self) {
        self.accum = 0.0;
    }

    /// Clears accumulated pull only if `generation` still matches the most recent push.
    pub fn reset_if_gen(&mut self, generation: u64) -> bool {
        if self.reset_gen == generation {
            self.accum = 0.0;
            true
        } else {
            false
        }
    }
}

/// Returns `true` if a touch move delta should be claimed as a horizontal swipe gesture.
pub fn should_claim_horizontal_touch(dx: f32, dy: f32) -> bool {
    let adx = dx.abs();
    let ady = dy.abs();
    adx > TOUCH_CLAIM_DX && adx > ady * TOUCH_SWIPE_RATIO
}

/// Evaluates a horizontal touch release against distance/velocity thresholds.
///
/// Returns `Some(1)` when dragging left (visual right / next in LTR), `Some(-1)` when dragging
/// right (visual left / prev in LTR), or `None` if below threshold.
pub fn evaluate_touch_swipe(dx: f32, dy: f32, vx: f32) -> Option<i32> {
    let adx = dx.abs();
    let ady = dy.abs();
    let turned =
        (adx >= TOUCH_SWIPE_DX || vx.abs() >= TOUCH_SWIPE_VX) && adx > ady * TOUCH_SWIPE_RATIO;
    if !turned {
        return None;
    }
    let delta = if adx >= TOUCH_SWIPE_DX { dx } else { vx };
    Some(if delta < 0.0 { 1 } else { -1 })
}

/// Evaluates a horizontal mouse drag release against the desktop swipe threshold.
///
/// Returns `Some(1)` when dragging left, `Some(-1)` when dragging right, or `None`.
pub fn evaluate_mouse_swipe(dx: f32, dy: f32) -> Option<i32> {
    if dx.abs() >= MOUSE_SWIPE_DX && dx.abs() > dy.abs() * MOUSE_SWIPE_RATIO {
        Some(if dx < 0.0 { 1 } else { -1 })
    } else {
        None
    }
}

/// Applies rubber-band damping when dragging past the first/last page edge, or clamps normal drag.
pub fn damped_edge_drag(
    raw_dx: f32,
    pushing_edge: bool,
    edge_factor: f32,
    edge_clamp: f32,
    free_clamp: f32,
) -> f32 {
    if pushing_edge {
        (raw_dx * edge_factor).clamp(-edge_clamp, edge_clamp)
    } else {
        raw_dx.clamp(-free_clamp, free_clamp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_turn_throttle_debounces_and_ignores_tiny_deltas() {
        let mut throttle = WheelTurnThrottle::new();
        let t0 = Instant::now();
        assert_eq!(throttle.evaluate(0.0, t0), None);
        assert_eq!(throttle.evaluate(12.0, t0), Some(1));
        assert_eq!(
            throttle.evaluate(12.0, t0 + Duration::from_millis(100)),
            None
        );
        assert_eq!(throttle.evaluate(-10.0, t0 + WHEEL_TURN_DEBOUNCE), Some(-1));
    }

    #[test]
    fn wheel_overscroll_accumulates_triggers_reverses_and_expires() {
        let mut state = WheelOverscrollState::new();
        let t0 = Instant::now();

        let u1 = state.push(150.0, t0); // clamped to 90.0
        assert!(u1.pull_y < 0.0);
        assert!(!u1.next_ready);
        assert_eq!(u1.triggered, None);

        let u2 = state.push(80.0, t0 + Duration::from_millis(100)); // total 170.0
        assert!(u2.next_ready);
        assert!(!u2.prev_ready);
        assert_eq!(u2.triggered, None);
        assert!(state.should_cancel(-10.0));
        assert!(!state.should_cancel(10.0));

        let u3 = state.push(60.0, t0 + Duration::from_millis(200)); // total 230.0 >= 220
        assert_eq!(u3.triggered, Some(1));
        assert_eq!(u3.pull_y, 0.0);

        // Opposite direction accumulates negative / previous chapter.
        let p1 = state.push(-90.0, t0 + Duration::from_millis(250));
        assert!(p1.pull_y > 0.0);
        let p2 = state.push(-90.0, t0 + Duration::from_millis(300));
        assert!(p2.prev_ready);
        let p3 = state.push(-50.0, t0 + Duration::from_millis(350));
        assert_eq!(p3.triggered, Some(-1));

        // Expiry resets stale accumulation.
        let _ = state.push(90.0, t0 + Duration::from_secs(2));
        let fresh = state.push(60.0, t0 + Duration::from_secs(4));
        assert!(!fresh.next_ready);
        assert!(state.reset_if_gen(fresh.reset_gen));
        assert!(!state.reset_if_gen(fresh.reset_gen.wrapping_sub(1)));
    }

    #[test]
    fn swipe_and_edge_drag_helpers_match_expected_thresholds() {
        assert!(should_claim_horizontal_touch(12.0, 4.0));
        assert!(!should_claim_horizontal_touch(8.0, 0.0));
        assert!(!should_claim_horizontal_touch(12.0, 12.0));

        assert_eq!(evaluate_touch_swipe(-40.0, 5.0, 0.0), Some(1));
        assert_eq!(evaluate_touch_swipe(40.0, 5.0, 0.0), Some(-1));
        assert_eq!(evaluate_touch_swipe(-20.0, 5.0, -400.0), Some(1));
        assert_eq!(evaluate_touch_swipe(20.0, 5.0, 400.0), Some(-1));
        assert_eq!(evaluate_touch_swipe(-20.0, 5.0, -100.0), None);
        assert_eq!(evaluate_touch_swipe(-40.0, 40.0, 0.0), None);

        assert_eq!(evaluate_mouse_swipe(-50.0, 10.0), Some(1));
        assert_eq!(evaluate_mouse_swipe(50.0, 10.0), Some(-1));
        assert_eq!(evaluate_mouse_swipe(-40.0, 0.0), None);
        assert_eq!(evaluate_mouse_swipe(-60.0, 55.0), None);

        assert_eq!(damped_edge_drag(100.0, true, 0.25, 60.0, 180.0), 25.0);
        assert_eq!(damped_edge_drag(400.0, true, 0.25, 60.0, 180.0), 60.0);
        assert_eq!(damped_edge_drag(-300.0, false, 0.25, 60.0, 180.0), -180.0);
    }
}

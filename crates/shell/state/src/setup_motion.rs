//! First-run setup's motion (ADR 0045): its steps lie side by side on a track that slides from
//! one to the next (ANIM-31), and when setup ends it fades out, growing to
//! [`SETUP_LEAVE_SCALE`], while the home views come back as they do from an app (ANIM-32,
//! ANIM-09).
//!
//! The step shown is decided elsewhere, at once; this only says where the track is drawn
//! meanwhile, in places along setup's path, so a step that turns back part-way slides back from
//! where it is drawn. Setup that appears shows its step at once, with nothing sliding in. Like
//! the other motions it is pure, its clock starts at the first frame after a change, and with
//! animations removed it is instant (ANIM-05).

use std::time::Duration;

use meegone_core_state::motion::{SETUP_LEAVE, SETUP_LEAVE_SCALE, SETUP_STEP};

use crate::timed::Timed;

/// Setup as it is drawn now: an immutable snapshot inside `ShellState`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetupMotionState {
    /// Where the track is drawn, in places along the path: 0 at its first step, 1.5 halfway
    /// from the second to the third.
    pub track: f64,
    /// Whether setup is leaving: drawn over the home views, fading, while it takes no touch.
    pub leaving: bool,
    /// Its opacity, from 1 to 0, and its scale, from 1 to [`SETUP_LEAVE_SCALE`], as it leaves.
    pub alpha: f64,
    pub scale: f64,
    /// It is still moving, so the host should draw another frame.
    pub animating: bool,
}

impl Default for SetupMotionState {
    fn default() -> Self {
        Self {
            track: 0.0,
            leaving: false,
            alpha: 1.0,
            scale: 1.0,
            animating: false,
        }
    }
}

/// Runs setup's motion. `HomeShell` owns it and publishes its [`SetupMotionState`].
#[derive(Debug, Default)]
pub(crate) struct SetupMotion {
    /// Whether setup shows.
    shown: bool,
    /// Where the track was drawn when it last turned, and the place it heads for.
    from: f64,
    to: f64,
    slide: Timed,
    leave: Timed,
}

impl SetupMotion {
    /// Setup shows its step at `place` on its path, or `None` once it has ended.
    pub fn follow(&mut self, place: Option<usize>, animation_scale: f64) {
        match place {
            Some(place) => {
                let place = place as f64;
                if !self.shown {
                    // It appears where it is, as on a fresh install or when run again.
                    self.shown = true;
                    self.leave.finish();
                    self.slide.finish();
                    self.from = place;
                    self.to = place;
                } else if place != self.to {
                    self.from = self.track();
                    self.to = place;
                    self.slide.start(SETUP_STEP, animation_scale);
                }
            }
            None if self.shown => {
                // It leaves from where it is drawn, the track at rest.
                self.shown = false;
                self.slide.finish();
                self.from = self.to;
                self.leave.start(SETUP_LEAVE, animation_scale);
            }
            None => {}
        }
    }

    /// Advances the motion to the display's frame time (ANIM-04).
    pub fn frame(&mut self, at: Duration) {
        self.slide.frame(at);
        self.leave.frame(at);
    }

    /// Ends the motion at once, where it was going (ANIM-05).
    pub fn finish(&mut self) {
        self.slide.finish();
        self.leave.finish();
        self.from = self.to;
    }

    fn track(&self) -> f64 {
        self.slide
            .eased()
            .map_or(self.to, |eased| self.from + (self.to - self.from) * eased)
    }

    pub fn state(&self) -> SetupMotionState {
        let left = self.leave.eased();
        let eased = left.unwrap_or(0.0);
        SetupMotionState {
            track: self.track(),
            leaving: !self.shown && left.is_some(),
            alpha: 1.0 - eased,
            scale: 1.0 + (SETUP_LEAVE_SCALE - 1.0) * eased,
            animating: self.slide.moving() || self.leave.moving(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// Draws frames 16 ms apart from `from` to `to`, as a display does.
    fn frames(motion: &mut SetupMotion, from: Duration, to: Duration) {
        let mut at = from;
        while at <= to {
            motion.frame(at);
            at += 16 * MS;
        }
    }

    #[test]
    fn setup_appears_at_its_step_at_once() {
        let mut motion = SetupMotion::default();
        motion.follow(Some(2), 1.0);
        let state = motion.state();
        assert_eq!(state.track, 2.0);
        assert!(!state.animating);
        assert!(!state.leaving);
    }

    #[test]
    fn the_track_slides_to_the_next_step_and_back_from_where_it_is_drawn() {
        // ANIM-31, ANIM-03
        let mut motion = SetupMotion::default();
        motion.follow(Some(0), 1.0);
        motion.follow(Some(1), 1.0);
        motion.frame(Duration::ZERO);
        assert_eq!(motion.state().track, 0.0, "it starts at the next frame");
        frames(&mut motion, 16 * MS, 96 * MS);
        let part_way = motion.state().track;
        assert!(part_way > 0.0 && part_way < 1.0);

        motion.follow(Some(0), 1.0);
        motion.frame(96 * MS);
        assert!((motion.state().track - part_way).abs() < 1e-9, "no jump");
        frames(&mut motion, 112 * MS, 600 * MS);
        assert_eq!(motion.state().track, 0.0);
        assert!(!motion.state().animating);
    }

    #[test]
    fn setup_leaves_fading_and_growing_then_is_gone() {
        // ANIM-32
        let mut motion = SetupMotion::default();
        motion.follow(Some(3), 1.0);
        motion.follow(None, 1.0);
        motion.frame(Duration::ZERO);
        let state = motion.state();
        assert!(state.leaving && state.animating);
        assert_eq!((state.alpha, state.scale, state.track), (1.0, 1.0, 3.0));

        frames(&mut motion, 16 * MS, 144 * MS);
        let state = motion.state();
        assert!(state.alpha < 1.0 && state.alpha > 0.0);
        assert!(state.scale > 1.0 && state.scale < SETUP_LEAVE_SCALE);

        frames(&mut motion, 160 * MS, 500 * MS);
        let state = motion.state();
        assert!(!state.leaving && !state.animating);
    }

    #[test]
    fn without_animations_it_is_instant() {
        // ANIM-05
        let mut motion = SetupMotion::default();
        motion.follow(Some(0), 0.0);
        motion.follow(Some(1), 0.0);
        assert_eq!(motion.state().track, 1.0);
        motion.follow(None, 0.0);
        assert!(!motion.state().leaving);
        assert!(!motion.state().animating);
    }
}

//! Something that comes and goes over the home views (ADR 0045): a menu (ANIM-25), a screen
//! sliding over them (ANIM-26), a dialog (ANIM-27), a brief message (ANIM-28), a pill at their
//! foot (ANIM-29) or the home-app banner (ANIM-30), each on its
//! [`ComeAndGo`](meegone_core_state::motion::ComeAndGo).
//!
//! What it shows is decided elsewhere, at once: a menu closes the moment it is told to, and a
//! touch goes to what is under it while it is still leaving (ANIM-03). A presence only says how
//! it is drawn meanwhile, as `progress` from 0, gone, to 1, shown, eased. Turning back part-way
//! starts from where it is drawn, as CSS transitions do, so it never jumps.
//!
//! Like the other motions it is pure, its clock starts at the first frame after a change, a late
//! frame advances it by at most
//! [`MAX_FRAME_STEP`](meegone_core_state::motion::MAX_FRAME_STEP), and with animations removed
//! it is instant (ANIM-05).

use std::time::Duration;

use meegone_core_state::motion::{ComeAndGo, Tween, frame_step};

/// A presence as it is drawn now: an immutable snapshot inside `ShellState`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresenceState {
    /// It is shown, or coming: what is under it only gets touches once this is false.
    pub shown: bool,
    /// How far it has come in, eased: 0 gone, 1 all the way in. An easing that overshoots
    /// takes it a little past 1, and back.
    pub progress: f64,
    /// It is still moving, so the host should draw another frame.
    pub animating: bool,
}

impl PresenceState {
    pub const GONE: Self = Self {
        shown: false,
        progress: 0.0,
        animating: false,
    };

    /// The host draws it: it is shown, or still leaving.
    pub fn drawn(&self) -> bool {
        self.shown || self.progress > 0.0
    }
}

impl Default for PresenceState {
    fn default() -> Self {
        Self::GONE
    }
}

/// Runs one presence's motion. `HomeShell` owns it and publishes its [`PresenceState`].
#[derive(Debug)]
pub(crate) struct Presence {
    spec: ComeAndGo,
    shown: bool,
    /// Where it was drawn when it last turned, and where it is drawn now.
    from: f64,
    now: f64,
    /// How much of the current way it has played, at normal speed.
    played: Duration,
    /// The last frame's time, or `None` until the first frame after a change.
    last: Option<Duration>,
    animation_scale: f64,
}

impl Presence {
    pub fn new(spec: ComeAndGo) -> Self {
        Self {
            spec,
            shown: false,
            from: 0.0,
            now: 0.0,
            played: Duration::ZERO,
            last: None,
            animation_scale: 1.0,
        }
    }

    /// Whether it should show now: it heads that way from where it is drawn.
    pub fn set(&mut self, shown: bool, animation_scale: f64) {
        if shown == self.shown {
            return;
        }
        self.shown = shown;
        self.from = self.now;
        self.played = Duration::ZERO;
        self.last = None;
        self.animation_scale = animation_scale;
        if self.way().length_at(animation_scale).is_zero() {
            self.finish();
        }
    }

    /// Advances to the display's frame time (ANIM-04).
    pub fn frame(&mut self, at: Duration) {
        if !self.moving() {
            return;
        }
        let last = *self.last.get_or_insert(at);
        self.last = Some(at.max(last));
        self.played += frame_step(at.saturating_sub(last), self.animation_scale);
        let way = self.way();
        let target = self.target();
        if way.progress(self.played) >= 1.0 {
            self.finish();
        } else {
            self.now = self.from + (target - self.from) * way.eased(self.played);
        }
    }

    /// Puts it where it is heading at once, as removing animations does while it moves
    /// (ANIM-05), and coming back from an app does: nothing slides out then.
    pub fn finish(&mut self) {
        self.now = self.target();
        self.from = self.now;
        self.last = None;
    }

    pub fn state(&self) -> PresenceState {
        PresenceState {
            shown: self.shown,
            progress: self.now,
            animating: self.moving(),
        }
    }

    fn moving(&self) -> bool {
        self.now != self.target()
    }

    fn target(&self) -> f64 {
        if self.shown { 1.0 } else { 0.0 }
    }

    fn way(&self) -> Tween {
        if self.shown {
            self.spec.enter
        } else {
            self.spec.leave
        }
    }
}

/// Everything that comes and goes over the home views, as drawn now (ADR 0045).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Presences {
    /// The home menu, an app's or folder's, or a notification's (ANIM-25).
    pub menu: PresenceState,
    /// Settings, the image details and the past week, sliding over the views (ANIM-26).
    pub settings: PresenceState,
    pub details: PresenceState,
    pub past: PresenceState,
    /// A dialog's card and its scrim (ANIM-27).
    pub dialog: PresenceState,
    pub dialog_scrim: PresenceState,
    /// A brief message (ANIM-28).
    pub toast: PresenceState,
    /// The pills at the foot of the views: edit mode's and close mode's (ANIM-29).
    pub edit_pills: PresenceState,
    pub close_pills: PresenceState,
    /// The home-app banner (ANIM-30).
    pub banner: PresenceState,
}

impl Presences {
    /// Whether any of them still moves, so the host should draw another frame.
    pub fn animating(&self) -> bool {
        [
            self.menu,
            self.settings,
            self.details,
            self.past,
            self.dialog,
            self.dialog_scrim,
            self.toast,
            self.edit_pills,
            self.close_pills,
            self.banner,
        ]
        .iter()
        .any(|presence| presence.animating)
    }
}

/// What each presence follows, as of one intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Shown {
    pub menu: bool,
    pub settings: bool,
    pub details: bool,
    pub past: bool,
    pub dialog: bool,
    pub toast: bool,
    pub edit_pills: bool,
    pub close_pills: bool,
    pub banner: bool,
}

/// Runs every presence. `HomeShell` owns it and publishes its [`Presences`].
#[derive(Debug)]
pub(crate) struct PresenceMotions {
    menu: Presence,
    settings: Presence,
    details: Presence,
    past: Presence,
    dialog: Presence,
    dialog_scrim: Presence,
    toast: Presence,
    edit_pills: Presence,
    close_pills: Presence,
    banner: Presence,
}

impl Default for PresenceMotions {
    fn default() -> Self {
        use meegone_core_state::motion::{BANNER, DIALOG, DIALOG_SCRIM, MENU, PILL, SHEET, TOAST};
        Self {
            menu: Presence::new(MENU),
            settings: Presence::new(SHEET),
            details: Presence::new(SHEET),
            past: Presence::new(SHEET),
            dialog: Presence::new(DIALOG),
            dialog_scrim: Presence::new(DIALOG_SCRIM),
            toast: Presence::new(TOAST),
            edit_pills: Presence::new(PILL),
            close_pills: Presence::new(PILL),
            banner: Presence::new(BANNER),
        }
    }
}

impl PresenceMotions {
    fn all(&mut self) -> [&mut Presence; 10] {
        [
            &mut self.menu,
            &mut self.settings,
            &mut self.details,
            &mut self.past,
            &mut self.dialog,
            &mut self.dialog_scrim,
            &mut self.toast,
            &mut self.edit_pills,
            &mut self.close_pills,
            &mut self.banner,
        ]
    }

    pub fn set(&mut self, shown: Shown, animation_scale: f64) {
        self.menu.set(shown.menu, animation_scale);
        self.settings.set(shown.settings, animation_scale);
        self.details.set(shown.details, animation_scale);
        self.past.set(shown.past, animation_scale);
        self.dialog.set(shown.dialog, animation_scale);
        self.dialog_scrim.set(shown.dialog, animation_scale);
        self.toast.set(shown.toast, animation_scale);
        self.edit_pills.set(shown.edit_pills, animation_scale);
        self.close_pills.set(shown.close_pills, animation_scale);
        self.banner.set(shown.banner, animation_scale);
    }

    pub fn frame(&mut self, at: Duration) {
        for presence in self.all() {
            presence.frame(at);
        }
    }

    pub fn finish(&mut self) {
        for presence in self.all() {
            presence.finish();
        }
    }

    pub fn state(&self) -> Presences {
        Presences {
            menu: self.menu.state(),
            settings: self.settings.state(),
            details: self.details.state(),
            past: self.past.state(),
            dialog: self.dialog.state(),
            dialog_scrim: self.dialog_scrim.state(),
            toast: self.toast.state(),
            edit_pills: self.edit_pills.state(),
            close_pills: self.close_pills.state(),
            banner: self.banner.state(),
        }
    }
}

#[cfg(test)]
mod tests {
    use meegone_core_state::motion::{MENU, SHEET};

    use super::*;

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// Frames every 16 ms from `from`, until `until`.
    fn play(presence: &mut Presence, from: u64, until: u64) {
        let mut at = from;
        while at <= until {
            presence.frame(ms(at));
            at += 16;
        }
    }

    #[test]
    fn it_comes_in_and_leaves_on_its_spec() {
        // ANIM-26
        let mut sheet = Presence::new(SHEET);
        assert_eq!(sheet.state(), PresenceState::GONE);
        sheet.set(true, 1.0);
        assert!(sheet.state().shown && sheet.state().animating);
        assert!(sheet.state().drawn());
        play(&mut sheet, 0, 100);
        let part = sheet.state().progress;
        assert!(part > 0.0 && part < 1.0, "{part}");
        play(&mut sheet, 116, 400);
        assert_eq!(sheet.state().progress, 1.0);
        assert!(!sheet.state().animating);

        sheet.set(false, 1.0);
        let leaving = sheet.state();
        assert!(!leaving.shown && leaving.drawn() && leaving.animating);
        play(&mut sheet, 1000, 1400);
        assert_eq!(sheet.state(), PresenceState::GONE);
    }

    #[test]
    fn turning_back_part_way_starts_from_where_it_is_drawn() {
        // ANIM-03
        let mut menu = Presence::new(MENU);
        menu.set(true, 1.0);
        play(&mut menu, 0, 64);
        let before = menu.state().progress;
        menu.set(false, 1.0);
        assert_eq!(menu.state().progress, before);
        menu.frame(ms(80));
        menu.frame(ms(96));
        let after = menu.state().progress;
        assert!(
            after <= before && before - after < 0.2,
            "{before} to {after}"
        );
    }

    #[test]
    fn with_animations_removed_it_is_instant() {
        // ANIM-05
        let mut menu = Presence::new(MENU);
        menu.set(true, 0.0);
        assert_eq!(menu.state().progress, 1.0);
        assert!(!menu.state().animating);
        menu.set(false, 0.0);
        assert_eq!(menu.state(), PresenceState::GONE);
    }

    #[test]
    fn a_late_frame_moves_it_no_further_than_two_frames() {
        // ANIM-04
        let mut sheet = Presence::new(SHEET);
        sheet.set(true, 1.0);
        sheet.frame(ms(0));
        sheet.frame(ms(500));
        assert!(sheet.state().progress < 1.0);
    }

    #[test]
    fn finishing_puts_it_where_it_heads() {
        let mut sheet = Presence::new(SHEET);
        sheet.set(true, 1.0);
        play(&mut sheet, 0, 48);
        sheet.finish();
        assert_eq!(sheet.state().progress, 1.0);
        sheet.set(false, 1.0);
        sheet.finish();
        assert_eq!(sheet.state(), PresenceState::GONE);
    }
}

//! Lock-screen image UI (SRS 4.5).
//!
//! This feature shows its content inside other features' views: the card in Events (EVT-12),
//! a section in Settings (SET-02) and a step of first-run setup (ONB-01). Each is a [`Slot`]
//! that the shell puts in place, so neither Events nor Settings depends on this feature
//! (ARCH-03, ADR 0002, ADR 0036). Its own screens,
//! the image details (WALL-15) and the past week's images (WALL-17), cover the home views, so
//! the shell opens them and keeps a handle on them for the host (ADR 0031, ADR 0032).

use std::cell::RefCell;
use std::rc::Rc;

use meegone_core_ui::{Dispatch, Latest, Slot, Tokens};
use meegone_lockimage_state::{ImageStatus, LockImageIntent, LockImageState, Problem};

pub use meegone_lockimage_state::{CheckStatus, Preview, TodayEntry};

#[cfg(test)]
mod tests;

/// What the image-of-the-day card shows (EVT-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardContent {
    pub title: String,
    /// Shown as the source provides it (LEGAL-03).
    pub attribution: String,
    /// The file that holds the image, relative to the storage root, which the host decodes the
    /// thumbnail from (ADR 0022).
    pub image_path: &'static str,
    /// Tells images apart: it changes only when the image does, so the host decodes the
    /// thumbnail again, and cross-fades to it, only then (ANIM-22).
    pub image_key: String,
}

/// What the host was last told, and its revision, which changes only when that does, so the
/// host reads it again only then (ADR 0017, ADR 0022).
struct Told<T> {
    content: Option<T>,
    revision: u32,
}

impl<T> Default for Told<T> {
    fn default() -> Self {
        Self {
            content: None,
            revision: 0,
        }
    }
}

impl<T: PartialEq> Told<T> {
    /// Takes `now`, counting a new revision if it differs. With nothing to show, it keeps what
    /// it last had, so a host that still draws it draws that.
    fn take(&mut self, now: Option<T>) -> u32 {
        if let Some(now) = now {
            if self.content.as_ref() != Some(&now) {
                self.content = Some(now);
                self.revision = self.revision.wrapping_add(1);
            }
        }
        self.revision
    }
}

/// The image-of-the-day card shown in Events, below the notifications (EVT-12; ADR 0022).
///
/// The host draws it as it draws Events' rows (ADR 0020): [`ImageCard::revision`] changes
/// whenever what the card shows does, and the host then reads [`ImageCard::content`]. A tap on
/// a card that changed meanwhile does nothing.
///
/// Clones share what the host was last told, so the shell can keep one for the host while
/// Events holds another.
#[derive(Clone)]
pub struct ImageCard {
    latest: Latest<LockImageState>,
    dispatch: Dispatch<LockImageIntent>,
    told: Rc<RefCell<Told<CardContent>>>,
}

impl ImageCard {
    pub fn new(latest: Latest<LockImageState>, dispatch: Dispatch<LockImageIntent>) -> Self {
        Self {
            latest,
            dispatch,
            told: Rc::default(),
        }
    }

    /// Shown while the daily image is on, there is an image and the card isn't hidden (EVT-12).
    pub fn is_visible(&self) -> bool {
        Self::shown(&self.latest.get()).is_some()
    }

    /// The card's revision, which changes whenever what it shows does, so the host reads
    /// [`ImageCard::content`] again. While the card is hidden it keeps what it last showed.
    pub fn revision(&self) -> u32 {
        self.told.borrow_mut().take(Self::shown(&self.latest.get()))
    }

    /// What the card shows, as of the last [`ImageCard::revision`].
    pub fn content(&self) -> Option<CardContent> {
        self.told.borrow().content.clone()
    }

    /// The card at `revision` was tapped: the image details screen opens (EVT-12, WALL-15).
    /// Returns whether that was asked; a card that changed or was hidden meanwhile asks
    /// nothing.
    pub fn tapped(&self, revision: u32) -> bool {
        let current = {
            let told = self.told.borrow();
            told.revision == revision && told.content.is_some()
        };
        if !current || !self.is_visible() {
            return false;
        }
        self.dispatch.send(LockImageIntent::OpenDetails);
        true
    }

    fn shown(state: &LockImageState) -> Option<CardContent> {
        if state.status != ImageStatus::On || !state.show_card {
            return None;
        }
        let record = state.current.as_ref()?;
        let file = record.image?;
        Some(CardContent {
            title: record.title.clone(),
            attribution: record.attribution.clone(),
            image_path: file.path(),
            image_key: format!("{} {} {}", record.date, record.region, file.path()),
        })
    }
}

impl Slot for ImageCard {
    fn render(&mut self, _tokens: &Tokens) {
        // The host draws the card from `revision` and `content` (ADR 0006, ADR 0022).
    }
}

/// What the image details screen shows (WALL-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailsContent {
    /// Plain text, as the source gives it (SEC-02).
    pub title: String,
    /// Shown as the source provides it, as plain text (LEGAL-03, SEC-02).
    pub attribution: String,
    /// The image's date in the device's language, or empty to leave it out (L10N-03).
    pub date: String,
    /// The feed region the image is from, as a BCP 47 tag such as `en-GB`, which the host names
    /// in the device's language.
    pub region: String,
    /// The file that holds the image, relative to the storage root (ADR 0022).
    pub image_path: &'static str,
    /// Changes only when the image does, so the host decodes it again only then.
    pub image_key: String,
    /// Whether More info is offered: the image has a link and a browser can open it (WALL-15,
    /// SRS 8.1).
    pub more_info: bool,
    /// Whether the image is pinned, so daily updates wait until it is unpinned (WALL-17).
    pub pinned: bool,
}

/// The image details screen (WALL-15; ADR 0031): the current image, its title, attribution,
/// date and region, with More info, Update now and Settings, and the update status that
/// Settings shows too (WALL-16).
///
/// It covers the home views, so the shell opens and closes it; it is offered only while the
/// daily image is on and has an image to show. The host draws it from
/// [`ImageDetailsScreen::revision`] and [`ImageDetailsScreen::content`], as it draws the card,
/// and its Update now and status from the [`ImageSettingsSection`].
///
/// Clones share what the host was last told.
#[derive(Clone)]
pub struct ImageDetailsScreen {
    latest: Latest<LockImageState>,
    dispatch: Dispatch<LockImageIntent>,
    told: Rc<RefCell<Told<DetailsContent>>>,
}

impl ImageDetailsScreen {
    pub fn new(latest: Latest<LockImageState>, dispatch: Dispatch<LockImageIntent>) -> Self {
        Self {
            latest,
            dispatch,
            told: Rc::default(),
        }
    }

    /// Whether there is anything to show: the daily image is on and has an image (WALL-15).
    pub fn is_offered(&self) -> bool {
        self.latest.get().has_details()
    }

    /// The screen's revision, which changes whenever what it shows does, so the host reads
    /// [`ImageDetailsScreen::content`] again.
    pub fn revision(&self) -> u32 {
        self.told.borrow_mut().take(Self::shown(&self.latest.get()))
    }

    /// What the screen shows, as of the last [`ImageDetailsScreen::revision`].
    pub fn content(&self) -> Option<DetailsContent> {
        self.told.borrow().content.clone()
    }

    /// More info was tapped: the image's link opens in the browser (WALL-15, SEC-02). Returns
    /// whether that was asked; it isn't while More info isn't offered.
    pub fn more_info(&self) -> bool {
        let offered = Self::shown(&self.latest.get()).is_some_and(|shown| shown.more_info);
        if offered {
            self.dispatch.send(LockImageIntent::OpenInfoLink);
        }
        offered
    }

    /// Settings was tapped: Settings opens at its Lock-screen image group, over this screen
    /// (WALL-15). Returns whether that was asked.
    pub fn open_settings(&self) -> bool {
        let offered = self.is_offered();
        if offered {
            self.dispatch.send(LockImageIntent::OpenSettings);
        }
        offered
    }

    /// "Past week" was tapped: the past week's images open over this screen (WALL-17).
    /// Returns whether that was asked.
    pub fn past_images(&self) -> bool {
        let offered = self.is_offered();
        if offered {
            self.dispatch.send(LockImageIntent::OpenPastImages);
        }
        offered
    }

    fn shown(state: &LockImageState) -> Option<DetailsContent> {
        if !state.has_details() {
            return None;
        }
        let record = state.current.as_ref()?;
        let file = record.image?;
        Some(DetailsContent {
            title: record.title.clone(),
            attribution: record.attribution.clone(),
            date: state.date.clone(),
            region: record.region.clone(),
            image_path: file.path(),
            image_key: format!("{} {} {}", record.date, record.region, file.path()),
            more_info: state.has_browser
                && record
                    .info_link
                    .as_deref()
                    .is_some_and(|link| link.starts_with("https://")),
            pinned: state.pinned,
        })
    }
}

/// What one of the past week's images offers (WALL-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PastAction {
    /// Pin, which makes it the lock-screen wallpaper until unpinned.
    Pin,
    /// Pin, but not now: another image is being pinned, or the current one unpinned.
    PinLater,
    /// "Pinning…": on its way.
    Pinning,
    /// It is pinned: Unpin, which brings today's image back (WALL-11).
    Unpin,
    /// "Unpinning…": on its way.
    Unpinning,
    /// The source doesn't offer it as a wallpaper, so it can't be pinned (LEGAL-04).
    NotOffered,
}

/// One of the past week's images, as the screen shows it (WALL-17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastImageContent {
    /// The feed's id. The host keeps a decoded preview by it while the screen shows.
    pub id: String,
    /// Plain text, as the source gives it (SEC-02).
    pub title: String,
    /// Shown as the source provides it, as plain text (LEGAL-03, SEC-02).
    pub attribution: String,
    /// Its date in the device's language, or empty to leave it out (L10N-03).
    pub date: String,
    /// Whether it is the image the lock screen has now.
    pub current: bool,
    pub action: PastAction,
    /// Its preview, a checked JPEG the host decodes, when it has one (SEC-02).
    pub preview: Option<Preview>,
}

/// What the past week's screen shows (WALL-17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastContent {
    /// Today's first.
    pub images: Vec<PastImageContent>,
    /// Whether the week is being read.
    pub loading: bool,
    /// The last problem browsing or pinning had, with Try again.
    pub problem: Option<Problem>,
}

/// The past week's images (WALL-17; ADR 0032): today's and the six before, each with its
/// preview, title, attribution and date, and Pin, or Unpin for the pinned one.
///
/// It covers the home views, so the shell opens and closes it; it is offered while the daily
/// image is on. The host draws it from [`PastImagesScreen::revision`] and
/// [`PastImagesScreen::content`], as it draws the details screen.
///
/// Clones share what the host was last told.
#[derive(Clone)]
pub struct PastImagesScreen {
    latest: Latest<LockImageState>,
    dispatch: Dispatch<LockImageIntent>,
    told: Rc<RefCell<Told<PastContent>>>,
}

impl PastImagesScreen {
    pub fn new(latest: Latest<LockImageState>, dispatch: Dispatch<LockImageIntent>) -> Self {
        Self {
            latest,
            dispatch,
            told: Rc::default(),
        }
    }

    /// Whether the past week can be browsed: the daily image is on (WALL-17).
    pub fn is_offered(&self) -> bool {
        self.latest.get().past_offered()
    }

    /// The screen's revision, which changes whenever what it shows does, so the host reads
    /// [`PastImagesScreen::content`] again.
    pub fn revision(&self) -> u32 {
        self.told.borrow_mut().take(Self::shown(&self.latest.get()))
    }

    /// What the screen shows, as of the last [`PastImagesScreen::revision`].
    pub fn content(&self) -> Option<PastContent> {
        self.told.borrow().content.clone()
    }

    /// The image at `index` of what the screen showed at `revision`, if that is still current.
    fn told_image(&self, revision: u32, index: usize) -> Option<PastImageContent> {
        let told = self.told.borrow();
        if told.revision != revision {
            return None;
        }
        told.content.as_ref()?.images.get(index).cloned()
    }

    /// The preview of the image at `index`, as shown at `revision` (WALL-17).
    pub fn preview(&self, revision: u32, index: usize) -> Option<Preview> {
        self.told_image(revision, index)?.preview
    }

    /// Pin was tapped on the image at `index`, as shown at `revision` (WALL-17). Returns whether
    /// that was asked; nothing is while the screen changed meanwhile, or the image may not be
    /// pinned now.
    pub fn pin(&self, revision: u32, index: usize) -> bool {
        let Some(image) = self.told_image(revision, index) else {
            return false;
        };
        let offered = self.latest.get().may_pin(&image.id);
        if offered {
            self.dispatch.send(LockImageIntent::Pin(image.id));
        }
        offered
    }

    /// Unpin was tapped: today's image comes back, and daily updates resume. It is "Update
    /// now" (WALL-11, WALL-17). Returns whether that was asked.
    pub fn unpin(&self) -> bool {
        let state = self.latest.get();
        let offered = state.past_offered() && state.pinned && !state.updating;
        if offered {
            self.dispatch.send(LockImageIntent::UpdateNow);
        }
        offered
    }

    /// Try again was tapped, after a problem: the week is read again. Returns whether that
    /// was asked.
    pub fn try_again(&self) -> bool {
        let state = self.latest.get();
        let offered = state.past_offered() && !state.browsing;
        if offered {
            self.dispatch.send(LockImageIntent::Browse);
        }
        offered
    }

    fn shown(state: &LockImageState) -> Option<PastContent> {
        if !state.past_offered() {
            return None;
        }
        let action = |entry: &meegone_lockimage_state::PastEntry| {
            let pinned = entry.current && state.pinned;
            if !entry.offered {
                PastAction::NotOffered
            } else if state.pinning.as_deref() == Some(entry.id.as_str()) {
                PastAction::Pinning
            } else if pinned && state.updating {
                PastAction::Unpinning
            } else if pinned {
                PastAction::Unpin
            } else if state.may_pin(&entry.id) && !state.updating {
                PastAction::Pin
            } else {
                PastAction::PinLater
            }
        };
        Some(PastContent {
            images: state
                .past
                .iter()
                .map(|entry| PastImageContent {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    attribution: entry.attribution.clone(),
                    date: entry.date.clone(),
                    current: entry.current,
                    action: action(entry),
                    preview: entry.preview.clone(),
                })
                .collect(),
            loading: state.browsing,
            problem: state.past_problem,
        })
    }
}

/// When the daily image last updated, and how its checks are going: the status line in
/// Settings and on the image details screen (WALL-16, SRS 7.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateStatus {
    /// When MeeGone last set an image on the lock screen, in the device's language; `None`
    /// before the first.
    pub updated: Option<String>,
    /// The last problem, in plain words, while the checks retry or after 3 days of failures.
    pub checks: CheckStatus,
    /// Whether the image is pinned, so daily updates wait: the line says so in place of the
    /// checks (WALL-17).
    pub pinned: bool,
}

/// The "Daily lock-screen image" switch (SET-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyImage {
    Off,
    On,
    /// The device can't set the lock-screen wallpaper: the switch is disabled, with the reason
    /// (WALL-13).
    Unavailable,
}

/// The "Lock-screen image" section of Settings (SET-02).
///
/// Clones share their state, so the shell can keep one for the host while Settings holds
/// another.
#[derive(Clone)]
pub struct ImageSettingsSection {
    latest: Latest<LockImageState>,
    dispatch: Dispatch<LockImageIntent>,
    status: Rc<RefCell<Told<UpdateStatus>>>,
}

impl ImageSettingsSection {
    pub fn new(latest: Latest<LockImageState>, dispatch: Dispatch<LockImageIntent>) -> Self {
        Self {
            latest,
            dispatch,
            status: Rc::default(),
        }
    }

    /// The switch is disabled when the device can't set the lock-screen wallpaper (WALL-13).
    pub fn is_switch_enabled(&self) -> bool {
        !matches!(self.latest.get().status, ImageStatus::Unavailable(_))
    }

    /// Whether the daily image is on, off or can't be used on this device (WALL-02, WALL-13).
    pub fn daily_image(&self) -> DailyImage {
        match self.latest.get().status {
            ImageStatus::Off => DailyImage::Off,
            ImageStatus::On => DailyImage::On,
            ImageStatus::Unavailable(_) => DailyImage::Unavailable,
        }
    }

    /// Why the device can't set the lock-screen wallpaper, while it can't (WALL-13).
    pub fn unavailable_reason(&self) -> Option<Problem> {
        match self.latest.get().status {
            ImageStatus::Unavailable(reason) => Some(reason),
            _ => None,
        }
    }

    /// The switch is the user's confirmation: nothing changes on the lock screen before it is
    /// on (WALL-02, WALL-12).
    pub fn daily_image_toggled(&self, on: bool) {
        self.dispatch.send(LockImageIntent::SetEnabled(on));
    }

    /// "Update now" is offered while the daily image is on (WALL-11).
    pub fn update_now_offered(&self) -> bool {
        self.latest.get().status == ImageStatus::On
    }

    /// Whether "Update now" is on its way: it shows as "Updating…" and takes no tap (WALL-11).
    pub fn updating(&self) -> bool {
        self.latest.get().updating
    }

    /// "Update now", or Resume while paused, or Unpin while pinned, was tapped (WALL-11,
    /// WALL-14, WALL-17).
    pub fn update_now(&self) {
        self.dispatch.send(LockImageIntent::UpdateNow);
    }

    /// Whether the section says the image is pinned, so daily updates wait, with Unpin
    /// (WALL-17).
    pub fn pinned(&self) -> bool {
        let state = self.latest.get();
        state.status == ImageStatus::On && state.pinned
    }

    /// "Choose from the past week" is offered while the daily image is on, with an image yet
    /// or not (WALL-17).
    pub fn past_images_offered(&self) -> bool {
        self.latest.get().past_offered()
    }

    /// "Choose from the past week" was tapped: the past week's images open over Settings
    /// (WALL-17). Returns whether that was asked.
    pub fn past_images(&self) -> bool {
        let offered = self.past_images_offered();
        if offered {
            self.dispatch.send(LockImageIntent::OpenPastImages);
        }
        offered
    }

    /// Whether the section says someone else changed the lock screen, so daily updates are
    /// paused, with Resume (WALL-14).
    pub fn paused(&self) -> bool {
        let state = self.latest.get();
        state.status == ImageStatus::On && state.paused
    }

    /// Whether the section says the image may not appear on this device's lock screen (SRS C5,
    /// ADR 0030).
    pub fn may_not_show(&self) -> bool {
        let state = self.latest.get();
        state.status == ImageStatus::On && state.may_not_show
    }

    /// "Reset lock screen to home wallpaper" and the shortcut to the system's wallpaper
    /// settings are offered once the daily image is off (WALL-12).
    pub fn off_actions_offered(&self) -> bool {
        self.latest.get().status == ImageStatus::Off
    }

    /// "Reset lock screen to home wallpaper" was tapped (WALL-12).
    pub fn reset_lock_screen(&self) {
        self.dispatch.send(LockImageIntent::ResetLockScreen);
    }

    /// The shortcut to the system's wallpaper settings was tapped (WALL-12).
    pub fn open_wallpaper_settings(&self) {
        self.dispatch.send(LockImageIntent::OpenWallpaperSettings);
    }

    /// Whether "Show card in Events" is on (EVT-12).
    pub fn show_card(&self) -> bool {
        self.latest.get().show_card
    }

    /// "Show card in Events" was switched (EVT-12, SET-03).
    pub fn show_card_toggled(&self, on: bool) {
        self.dispatch.send(LockImageIntent::SetShowCard(on));
    }

    /// The regions offered besides Automatic, as BCP 47 tags such as `en-GB` (WALL-05).
    pub fn regions(&self) -> Vec<String> {
        self.latest.get().regions.clone()
    }

    /// The region chosen, or `None` for Automatic (WALL-05).
    pub fn region(&self) -> Option<String> {
        self.latest.get().region.clone()
    }

    /// The region Automatic stands for on this device, to show with it (WALL-05).
    pub fn automatic_region(&self) -> String {
        self.latest.get().automatic_region.clone()
    }

    /// The region chosen as a place in the list Settings offers: 0 for Automatic, otherwise 1 +
    /// its place in [`Self::regions`] (WALL-05).
    pub fn region_choice(&self) -> usize {
        let state = self.latest.get();
        state
            .region
            .as_ref()
            .and_then(|chosen| state.regions.iter().position(|region| region == chosen))
            .map_or(0, |place| place + 1)
    }

    /// A region was chosen, or Automatic with `None` (WALL-05, SET-03).
    pub fn region_chosen(&self, region: Option<String>) {
        self.dispatch.send(LockImageIntent::SetRegion(region));
    }

    /// Whether "Use mobile data" is on (WALL-04).
    pub fn use_mobile_data(&self) -> bool {
        self.latest.get().use_mobile_data
    }

    /// "Use mobile data" was switched (WALL-04, SET-03).
    pub fn use_mobile_data_toggled(&self, on: bool) {
        self.dispatch.send(LockImageIntent::SetUseMobileData(on));
    }

    /// How the daily checks are going: the last problem while they retry (WALL-16, SRS 7.6).
    pub fn checks(&self) -> CheckStatus {
        self.latest.get().checks.clone()
    }

    /// The status line, shown while the daily image is on: when the image last updated and,
    /// in plain words, the last problem (WALL-16). The host words it: "Last updated …", and
    /// "No connection. Will try again later." while the checks retry.
    pub fn update_status(&self) -> Option<UpdateStatus> {
        let state = self.latest.get();
        (state.status == ImageStatus::On).then(|| UpdateStatus {
            updated: state.updated.clone(),
            checks: state.checks.clone(),
            pinned: state.pinned,
        })
    }

    /// The status line's revision, which changes whenever it does, so the host reads
    /// [`ImageSettingsSection::update_status`] again only then.
    pub fn status_revision(&self) -> u32 {
        self.status.borrow_mut().take(self.update_status())
    }

    /// Whether the section says "Daily image unavailable", with Try again: the daily image is
    /// on, its checks have failed for 3 days, and nothing is pinned, which would make them wait
    /// anyway (SRS 7.6, WALL-17).
    pub fn daily_image_unavailable(&self) -> bool {
        let state = self.latest.get();
        state.status == ImageStatus::On
            && !state.pinned
            && matches!(state.checks, CheckStatus::Unavailable(_))
    }

    /// Try again was tapped (SRS 7.6).
    pub fn try_again(&self) {
        self.dispatch.send(LockImageIntent::TryAgain);
    }
}

/// What setup's lock-screen image step shows besides its switch and Region (ONB-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupImageContent {
    /// Today's image, with its title, attribution (LEGAL-03) and preview, once read; never
    /// while offline.
    pub today: Option<TodayEntry>,
    /// Whether today's image is being read.
    pub loading: bool,
    /// The time over the preview, as on a lock screen (ADR 0045).
    pub clock: String,
}

/// Setup's lock-screen image step (ONB-01, ADR 0036): today's image, the switch, on until the
/// user turns it off, and Region; Continue applies the switch (WALL-02). Settings' setup shows
/// it as its third step, and the shell puts it in place (ADR 0002).
///
/// The host draws it as it draws the past week (ADR 0032): [`ImageSetupStep::revision`]
/// changes whenever today's image does, and the host then reads [`ImageSetupStep::content`]
/// and, by that revision, [`ImageSetupStep::preview`]. Region is the Settings section's.
///
/// Clones share what the host was last told.
#[derive(Clone)]
pub struct ImageSetupStep {
    latest: Latest<LockImageState>,
    dispatch: Dispatch<LockImageIntent>,
    told: Rc<RefCell<Told<SetupImageContent>>>,
}

impl ImageSetupStep {
    pub fn new(latest: Latest<LockImageState>, dispatch: Dispatch<LockImageIntent>) -> Self {
        Self {
            latest,
            dispatch,
            told: Rc::default(),
        }
    }

    /// The step's switch, while setup is at the step: its own, saved by nothing until
    /// Continue, or unavailable, disabled with Settings' reason (WALL-02, WALL-13).
    pub fn switch(&self) -> Option<DailyImage> {
        let state = self.latest.get();
        let setup = state.setup.as_ref()?;
        Some(match state.status {
            ImageStatus::Unavailable(_) => DailyImage::Unavailable,
            _ if setup.on => DailyImage::On,
            _ => DailyImage::Off,
        })
    }

    /// The switch was tapped. Returns whether that was taken: not while the device can't set
    /// the lock screen (WALL-13).
    pub fn switched(&self, on: bool) -> bool {
        let offered = matches!(self.switch(), Some(DailyImage::On | DailyImage::Off));
        if offered {
            self.dispatch.send(LockImageIntent::SetupSwitched(on));
        }
        offered
    }

    /// The step's revision, which changes whenever today's image does, so the host reads
    /// [`ImageSetupStep::content`] again.
    pub fn revision(&self) -> u32 {
        self.told.borrow_mut().take(Self::shown(&self.latest.get()))
    }

    /// What the step shows, as of the last [`ImageSetupStep::revision`].
    pub fn content(&self) -> Option<SetupImageContent> {
        self.told.borrow().content.clone()
    }

    /// Today's preview, as shown at `revision`, if that is still current.
    pub fn preview(&self, revision: u32) -> Option<Preview> {
        let told = self.told.borrow();
        if told.revision != revision {
            return None;
        }
        told.content.as_ref()?.today.as_ref()?.preview.clone()
    }

    fn shown(state: &LockImageState) -> Option<SetupImageContent> {
        state.setup.as_ref().map(|setup| SetupImageContent {
            today: setup.today.clone(),
            loading: setup.loading,
            clock: setup.clock.clone(),
        })
    }
}

impl Slot for ImageSetupStep {
    fn render(&mut self, _tokens: &Tokens) {
        // The host draws the step from `switch`, `revision` and `content`, and Region from the
        // Settings section (ADR 0006, ADR 0036).
    }
}

impl Slot for PastImagesScreen {
    fn render(&mut self, _tokens: &Tokens) {
        // The host draws the screen from `revision` and `content` (ADR 0006, ADR 0032).
    }
}

impl Slot for ImageSettingsSection {
    fn render(&mut self, _tokens: &Tokens) {
        // The host draws the daily image's switch, the status line, the pause, the pin, "Daily
        // image unavailable", Region, "Use mobile data", "Show card in Events", "Choose from the
        // past week", Update now and, once the image is off, the reset and the wallpaper
        // settings, in Settings' Lock-screen image group (ADR 0006, ADR 0022, ADR 0027, ADR 0029
        // to ADR 0032, ADR 0035).
    }
}

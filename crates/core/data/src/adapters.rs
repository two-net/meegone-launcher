//! Platform adapters (ARCH-04): the only way any crate reaches the operating system.
//!
//! There are seven narrow traits, one per group of capabilities in SRS 8.1, plus
//! [`StorageAdapter`] for MeeGone's own files (ADR 0004). Tests replace each one with a fake
//! (MAINT-01). The table in ARCHITECTURE.md maps every capability to its adapter. The Android
//! implementations are in the `android` module (ADR 0005); those not built yet answer with
//! their "if unavailable" value. Storage has `FileStorage`.
//!
//! Adapters only answer questions and carry out requests; they never call back. Changes the
//! system reports, such as an app being installed, reach MeeGone as a `ShellIntent` that the
//! platform's entry point passes to `Launcher::dispatch` (ADR 0003).
//!
//! When the system has no screen or service for a request, the method returns
//! [`DataError::Unsupported`], and the feature shows written instructions or hides the item
//! (SRS 8.1, "If unavailable").

use std::sync::Arc;

use crate::model::{
    Access, App, AppId, DataError, ImageCrop, ImageJob, MediaControl, NetworkState, Notification,
    Profile, ProfileId, RecentUse, Rect, Screen, Shortcut, TimeStyle, WallpaperMarker,
};
use crate::storage::StorageAdapter;

/// The app catalogue: installed apps, profiles, shortcuts and uninstall requests (SRS 8.1).
pub trait AppsAdapter: Send + Sync {
    /// Every launchable app in every available profile (APPS-01).
    fn launchable_apps(&self) -> Result<Vec<App>, DataError>;
    /// Every profile that holds apps, such as personal and work (APPS-09, APPS-20).
    fn profiles(&self) -> Result<Vec<Profile>, DataError>;
    /// The packages of the default phone, messaging, browser and camera apps, in that order,
    /// leaving out any the system doesn't identify (APPS-05).
    fn default_apps(&self) -> Vec<String>;
    /// `text` folded for search exactly as the catalogue folds each label into
    /// [`App::search_key`]: accents removed, case folded, spaces collapsed (SRCH-02, L10N-04).
    fn search_key(&self, text: &str) -> String;
    /// Starts or resumes an app (APPS-10, REC-06). Its window grows from `from`, the tapped icon
    /// or card, with the platform's launch-from-bounds transition (ANIM-08).
    ///
    /// An unavailable app is launched too, so the system explains why it can't open (APPS-09).
    /// Fails with a short message for a status line when the system can't start it.
    fn launch(&self, app: &AppId, from: Option<Rect>) -> Result<(), DataError>;
    /// The app's shortcuts. The system offers them only while MeeGone is the default home app;
    /// otherwise this is `Unsupported` and menus show no shortcuts (APPS-11).
    fn shortcuts(&self, app: &AppId) -> Result<Vec<Shortcut>, DataError>;
    fn launch_shortcut(&self, shortcut: &Shortcut) -> Result<(), DataError>;
    /// Opens the system's uninstall confirmation. MeeGone never uninstalls anything itself
    /// (APPS-13).
    fn request_uninstall(&self, app: &AppId) -> Result<(), DataError>;
    /// Opens the system's App info screen (APPS-11).
    fn open_app_info(&self, app: &AppId) -> Result<(), DataError>;
}

/// Active notifications, read through notification access (EVT-03 to EVT-08). Their content
/// stays in memory and is never stored, logged or transmitted (EVT-13).
pub trait NotificationsAdapter: Send + Sync {
    fn access(&self) -> Access;
    /// Other apps' active notifications, in any order; never MeeGone's own (EVT-05). Ongoing
    /// ones are included and marked, for Events to leave out.
    fn active(&self) -> Result<Vec<Notification>, DataError>;
    /// Opens the notification's content, or its app if it has none (EVT-06). Its window grows
    /// from `from`, the tapped row, with the platform's launch-from-bounds transition (ANIM-08).
    ///
    /// It never removes the notification: Events dismisses one that is meant to disappear when
    /// opened. A notification that is already gone opens nothing and is no error. Fails with a
    /// short message for a status line when nothing could open.
    fn open(&self, key: &str, from: Option<Rect>) -> Result<(), DataError>;
    /// Removes these notifications, in one request; the system keeps any that aren't clearable
    /// (EVT-07, EVT-08). They go when the system reports it, as `NotificationsChanged`.
    fn dismiss(&self, keys: &[String]) -> Result<(), DataError>;
    /// Opens the system's notification-access screen (EVT-03).
    fn open_access_settings(&self) -> Result<(), DataError>;
    /// Opens the system's notification settings for one app, in its own profile (EVT-08,
    /// APPS-20).
    fn open_app_settings(&self, profile: ProfileId, package: &str) -> Result<(), DataError>;
    /// Performs the notification's action at `action` in its
    /// [`actions`](crate::Notification::actions), as its pill was tapped at `from` (EVT-14,
    /// ANIM-08). It never removes the notification: the app decides. A notification or action
    /// that is already gone does nothing and is no error. Fails with a short message for a
    /// status line when the app's action couldn't run.
    fn perform_action(&self, key: &str, action: usize, from: Option<Rect>)
    -> Result<(), DataError>;
    /// Sends `control` to the media session of the player whose notification is `key`, as a
    /// button of the Now playing card was tapped (EVT-15, ADR 0051). The player changes its own
    /// state, and its notification says so, as `NotificationsChanged`. A player that is already
    /// gone does nothing and is no error. Fails with a short message for a status line when the
    /// session couldn't take it.
    fn control_media(&self, key: &str, control: MediaControl) -> Result<(), DataError>;
}

/// App-usage history, read through usage access (REC-02, REC-03).
pub trait UsageAdapter: Send + Sync {
    fn access(&self) -> Access;
    /// The last use of each app at or after `since_ms`.
    fn used_since(&self, since_ms: u64) -> Result<Vec<RecentUse>, DataError>;
    /// Opens the system's usage-access screen (REC-02).
    fn open_access_settings(&self) -> Result<(), DataError>;
}

/// The system wallpaper service (WALL-01, WALL-12, WALL-13).
pub trait WallpaperAdapter: Send + Sync {
    /// `Ok` if the lock-screen wallpaper can be set; otherwise the reason it can't (WALL-13).
    fn lock_screen_support(&self) -> Result<(), DataError>;
    /// The screen the lock screen shows on, which the lock-screen image is cropped for
    /// (WALL-06, ADR 0028). Its size is empty if the system can't say.
    fn screen(&self) -> Screen;
    /// Whether the device folds, so the lock screen can show on screens of other shapes
    /// (ADR 0030).
    fn folds(&self) -> bool;
    /// Cuts `crop`'s region out of a JPEG image, scales it to `crop.size` and encodes it as a
    /// JPEG, without the original's metadata (WALL-06). Decoding is bounded: only the region is
    /// decoded, at 1/`crop.sample` of its size (SEC-02). It blocks: on Android, call it from a
    /// JVM thread other than the main one (ADR 0028).
    ///
    /// Fails with [`DataError::Invalid`] if the image doesn't decode, or not at
    /// `crop.image`'s size, so nothing undecodable is ever handed on (WALL-07).
    fn crop_image(&self, jpeg: &[u8], crop: &ImageCrop) -> Result<Vec<u8>, DataError>;
    /// Sets a JPEG image as the lock-screen wallpaper only; the home wallpaper and the system
    /// lock screen itself are untouched (WALL-01, SEC-05). It blocks: on Android, call it from
    /// a JVM thread other than the main one.
    ///
    /// Returns the marker the system gave the new wallpaper, or `None` if the platform can't
    /// tell wallpapers apart (WALL-14, ADR 0030).
    fn set_lock_screen(&self, image: &[u8]) -> Result<Option<WallpaperMarker>, DataError>;
    /// The marker of the wallpaper the lock screen has now, whoever set it; `None` if the
    /// platform can't tell (WALL-14, ADR 0030).
    fn lock_screen_marker(&self) -> Option<WallpaperMarker>;
    /// Makes the lock screen show the home wallpaper again (WALL-12).
    fn reset_lock_screen(&self) -> Result<(), DataError>;
    /// Opens the system's wallpaper settings (WALL-12).
    fn open_wallpaper_settings(&self) -> Result<(), DataError>;
}

/// HTTPS downloads and network state (SEC-01, WALL-04, WALL-11).
pub trait NetworkAdapter: Send + Sync {
    fn state(&self) -> NetworkState;
    /// Whether the system's Data Saver keeps MeeGone's background work off metered networks.
    /// Automatic downloads then wait for an unmetered one, even with "Use mobile data" on
    /// (PWR-04, ADR 0029).
    fn saves_data(&self) -> bool;
    /// Fetches an `https://` URL with the platform's certificate validation, following only
    /// `https://` redirects on the URL's own origin. The request carries the URL and nothing
    /// that tells the device or the user apart (PRIV-02). It blocks: on Android, call it from a
    /// JVM thread other than the main one (ADR 0027, ADR 0042).
    ///
    /// Fails with [`DataError::Offline`] without a connection, with [`DataError::Invalid`] for
    /// a URL or redirect that isn't HTTPS, or a body larger than `max_bytes` (SEC-01, SEC-02,
    /// WALL-06), and with [`DataError::Failed`] for a redirect to another origin (PRIV-02).
    fn get(&self, https_url: &str, max_bytes: usize) -> Result<Vec<u8>, DataError>;
}

/// The one scheduled background job, the daily image (ARCH-07, ADR 0029).
pub trait SchedulerAdapter: Send + Sync {
    /// Schedules the image job, replacing any job already scheduled. The system runs it no
    /// earlier than `job.not_before_ms`, once `job.network` is available and the battery isn't
    /// low (WALL-04). The job asks `ImageUpdater::check` what to do, and that schedules the next
    /// run.
    ///
    /// `Unsupported` if background scheduling isn't available; the image is then checked at
    /// the next MeeGone start (SRS 8.1).
    fn schedule_image_job(&self, job: ImageJob) -> Result<(), DataError>;
    fn cancel_image_job(&self) -> Result<(), DataError>;
    /// Runs the work the user asked of the daily image at once, on the job's own thread: the
    /// lock-screen image's queue of tasks, such as "Update now" (`ImageUpdater::update_now`,
    /// WALL-11, ADR 0030), browsing the past week and pinning one of its images (WALL-17,
    /// ADR 0032). It doesn't wait for them; the home hears afterwards, as after a check.
    fn run_image_tasks(&self) -> Result<(), DataError>;
}

/// Device configuration, the clock, and device-wide services: the home-app role, the next
/// alarm, haptics, the web browser and locking the screen (SRS 8.1).
pub trait SystemConfigAdapter: Send + Sync {
    /// The device's dark-theme setting (THEME-02).
    fn is_dark(&self) -> bool;
    /// The system animation speed: 1.0 is normal and 0.0 means animations are removed
    /// (ANIM-05).
    fn animation_scale(&self) -> f64;
    /// Whether the system animates the home's return from an app itself, so MeeGone's own
    /// return motion would double up (ANIM-09).
    fn animates_return_home(&self) -> bool;
    /// Wall-clock time in milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
    /// When this copy of MeeGone was first installed, in milliseconds since the Unix epoch, or 0
    /// if the system can't say. A layout saved by another copy came from a backup (APPS-21).
    fn installed_ms(&self) -> u64;
    /// The local time zone's offset from UTC at `at_ms`, for local midnight, such as the daily
    /// image's check (WALL-03) and the home-app banner's day (ONB-04). Text for people comes
    /// from [`SystemConfigAdapter::format_time`].
    fn utc_offset_ms(&self, at_ms: u64) -> i64;
    /// The device's language and region as a BCP 47 tag, such as `en-US` (WALL-05, L10N).
    fn locale(&self) -> String;
    /// How many more bytes MeeGone can store before the device runs low on storage, or `None`
    /// if the system can't say. The daily image skips its download when this is short
    /// (SRS 7.6, ADR 0028). It may take a moment, so ask it off the main thread, as the daily
    /// image does.
    fn free_storage_bytes(&self) -> Option<u64>;
    /// Whether battery saver is on or the battery is low, when automatic downloads wait
    /// (WALL-04, PWR-04, ADR 0029).
    fn saves_battery(&self) -> bool;
    /// `at_ms` written in `style`, in the device's language, time zone and 12- or 24-hour
    /// setting (L10N-03), for the Events header (EVT-01, EVT-02). Empty if the platform can't
    /// write it.
    fn format_time(&self, at_ms: u64, style: TimeStyle) -> String;
    /// Whether MeeGone is the default home app (ONB-04).
    fn is_default_home(&self) -> bool;
    /// Opens the system dialog for choosing the default home app, or the default-apps screen
    /// (ONB-01, ONB-04).
    fn request_default_home(&self) -> Result<(), DataError>;
    /// When the next alarm rings, if one is set and the system says when (EVT-02).
    fn next_alarm_ms(&self) -> Option<u64>;
    /// Opens the app that set the next alarm, or the clock app's alarms (EVT-02).
    fn open_next_alarm(&self) -> Result<(), DataError>;
    /// A light haptic tick. Follows the system haptics setting and does nothing without a
    /// vibrator (ANIM-24).
    fn haptic_tick(&self);
    /// Whether a web browser is installed; links are hidden without one.
    fn has_browser(&self) -> bool;
    /// Opens an `https://` link in the external browser (SEC-02, WALL-15).
    fn open_in_browser(&self, https_url: &str) -> Result<(), DataError>;
    /// Searches the web with the device's default search handler (SRCH-05).
    fn web_search(&self, query: &str) -> Result<(), DataError>;
    /// Whether the user has turned on MeeGone's accessibility service, which Double-tap to lock
    /// needs and which does nothing else (HOME-15, SEC-03, ADR 0052).
    fn lock_access(&self) -> Access;
    /// Opens the system's accessibility settings, where the user turns the service on (HOME-15).
    fn open_lock_access_settings(&self) -> Result<(), DataError>;
    /// Has the service turn itself off, as Double-tap to lock is switched off (HOME-15, SET-03).
    /// Nothing happens, and it is no error, while it is off already.
    fn turn_off_lock_access(&self) -> Result<(), DataError>;
    /// Locks the screen now, as the power button does: the lock screen asks for what it always
    /// asks, fingerprint and face included (HOME-15, SEC-05). [`DataError::AccessDenied`] while
    /// the service is off.
    fn lock_now(&self) -> Result<(), DataError>;
}

/// Every platform adapter, handed to the Home shell once at start.
#[derive(Clone)]
pub struct Platform {
    pub apps: Arc<dyn AppsAdapter>,
    pub notifications: Arc<dyn NotificationsAdapter>,
    pub usage: Arc<dyn UsageAdapter>,
    pub wallpaper: Arc<dyn WallpaperAdapter>,
    pub network: Arc<dyn NetworkAdapter>,
    pub scheduler: Arc<dyn SchedulerAdapter>,
    pub system: Arc<dyn SystemConfigAdapter>,
    /// Where the layout, settings and image cache are kept (REL-03).
    pub storage: Arc<dyn StorageAdapter>,
}

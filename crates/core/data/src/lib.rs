//! Data layer shared by every feature (SRS 7.3).
//!
//! - [`model`]: data that several features read, such as [`App`], and colour maths on [`Rgb`]
//!   (WCAG contrast, THEME-07).
//! - [`problem`]: what went wrong, as a code the host words (L10N-01).
//! - [`accent`]: an app's accent colour, derived from its icon (APPS-17).
//! - [`adapters`]: narrow traits for everything MeeGone asks of the operating system (ARCH-04),
//!   bundled in [`Platform`].
//! - [`storage`]: MeeGone's own files and the versioned format its stores save in (REL-03,
//!   MAINT-04).
//! - [`settings`]: the settings store, which several features share (ADR 0002).
//! - `android` (Android builds only): the adapters' Android implementations (ADR 0005).
//!
//! Nothing here knows about state holders or the UI (ARCH-02).

pub mod accent;
pub mod adapters;
#[cfg(target_os = "android")]
pub mod android;
#[cfg(any(test, target_os = "android"))]
mod catalogue;
mod colour;
#[cfg(any(test, feature = "fakes"))]
pub mod fakes;
#[cfg(any(test, target_os = "android"))]
mod https;
pub mod model;
#[cfg(any(test, target_os = "android"))]
mod notification_records;
pub mod problem;
pub mod settings;
pub mod storage;
#[cfg(any(test, target_os = "android"))]
mod usage_records;

pub use adapters::{
    AppsAdapter, NetworkAdapter, NotificationsAdapter, Platform, SchedulerAdapter,
    SystemConfigAdapter, UsageAdapter, WallpaperAdapter,
};
pub use model::{
    Access, App, AppCategory, AppId, DataError, ImageCrop, ImageJob, JobNetwork, MediaControl,
    MediaPlayback, NOTIFICATION_ACTIONS, NetworkState, Notification, Profile, ProfileId, RecentUse,
    Rect, Rgb, Screen, Shortcut, Size, TimeStyle, WallpaperMarker,
};
pub use problem::Problem;
pub use settings::{
    HomeTarget, ImageOptions, PersistentSettingsStore, RecentDensity, RecentWindow,
    SETTINGS_VERSION, Settings, SettingsStore, ThemeChoice, setup_done,
};
pub use storage::{FileStorage, MAX_STORED_BYTES, StorageAdapter, StoredFile};

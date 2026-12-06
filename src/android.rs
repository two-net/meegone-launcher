//! The native methods of `HomeActivity` (ADR 0005, ADR 0007) and `HomeViews` (ADR 0006,
//! ADR 0008), called by Android on the main thread. The exceptions run on threads of their own:
//! `AppAccents`' `nativeAccent`, which is pure (ADR 0011), and `ImageJobService`'s
//! `nativeCheckImage`, the daily image's check (ADR 0029).
//!
//! The process has one [`Launcher`], kept on the main thread. Every `HomeActivity` shares it:
//! the one opened from the app drawer and the one Home starts can be alive at once, and two
//! launchers would both write MeeGone's files. It shares its stores with the daily image's job
//! through the process's one [`Shared`], which the job may build first, without the home.
//!
//! `HomeViews` draws the home views with Android's own views. It passes touches, frame times
//! and its layout in, then reads what to draw with `nativeRead`, whose slots are listed in
//! [`frame_slots`] and mirrored in `HomeViews.java`. Its Applications grid, `AppsGrid`, reads
//! its cells with `nativeAppsCells` whenever their revision changes, in the fields of
//! [`cell_fields`] (ADR 0010). An app's long-press menu is read the same way, with
//! `nativeAppMenu`, in the fields of [`menu_item_fields`] (ADR 0013). In edit mode, the grid
//! names a cell by revision and place when its ✕ is tapped or a screen reader moves it
//! (ADR 0014). Search's field sends each change of its text, and its results are a third grid
//! (ADR 0016). Events' rows are read the same way, with `nativeEventsList`, and named by
//! revision and place when tapped or long-pressed (ADR 0020, ADR 0021). So are Recent's cards,
//! with `nativeRecentCards`, named by revision and place when tapped (ADR 0023). Two fingers on
//! the home views reach the shell through `nativePinch`, which may pinch Recent's cards (ADR
//! 0024). First-run setup covers the home views as the frame's slot 150 says, and its
//! lock-screen image step is read with `nativeSetupImage` (ADR 0036).
//!
//! A bug in MeeGone becomes a Java `RuntimeException` instead of an abort, so its message
//! reaches logcat. Containing it keeps `panic = "unwind"`, as ARCH-09 already requires. A
//! panic's message says only where it happened, never the data it was handling (PRIV-03,
//! ADR 0042).

#![allow(non_snake_case)] // JNI names native methods `Java_<class>_<method>`.

use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::OnceLock;
use std::time::Duration;

use meegone_core_data::android::{self, Env, JObject, LocalRef, RawEnv};
use meegone_core_data::{
    App, HomeTarget, Problem, RecentDensity, RecentWindow, Rect, Rgb, ThemeChoice, accent,
};

use crate::{
    AccessItem, Age, AppMenuItem, AppsNotice, BADGE_ROWS, Bounds, Cell, CellKey, CheckStatus,
    DailyImage, Direction, EventsListMode, EventsRow, FOLDER_COLUMNS, Feature, FolderId,
    GridLayout, HomeFrame, HomeView, Launcher, Layout, MediaControl, MenuItem,
    NotificationMenuItem, NowPlayingCard, PREVIEW_APPS, PastAction, PinchEvent, PinchKind,
    PointerEvent, PointerKind, RECENT_ROWS, RecentMode, RowTarget, SavedHome, SettingsGroup,
    SetupStep, Shared, ShellIntent, ShownCard, Surface, TOAST_HOLD, UNDO_HOLD,
};

/// JNI's `jboolean`.
type JBoolean = u8;

thread_local! {
    static LAUNCHER: RefCell<Option<Launcher>> = const { RefCell::new(None) };
}

/// What the home and the daily image's job share, built by whichever starts first (ADR 0029).
static SHARED: OnceLock<Shared> = OnceLock::new();

/// The process's [`Shared`], built from `bridge` and `files_dir` (a `String`) the first time.
fn shared(env: Env, bridge: &LocalRef, files_dir: &LocalRef) -> Result<&'static Shared, String> {
    if let Some(shared) = SHARED.get() {
        return Ok(shared);
    }
    let platform = android::platform(env, bridge, files_dir)
        .map_err(|error| format!("MeeGone couldn't start: {error}"))?;
    // If another thread built one meanwhile, that one is kept.
    Ok(SHARED.get_or_init(|| Shared::new(platform)))
}

/// `boolean nativeStart(Bridge bridge, String filesDir, int savedView, int savedAppsScrollPx)`:
/// starts MeeGone, once per process. Returns whether this call started it.
///
/// `savedView` is the view kept in the activity's saved state, or -1 if there is none. When
/// this call starts MeeGone with one, the system had ended the process, and the home comes
/// back as it was (REL-05). A launcher that is already running keeps its own state.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeStart(
    env: RawEnv,
    _activity: JObject,
    bridge: JObject,
    files_dir: JObject,
    saved_view: i32,
    saved_apps_scroll_px: i32,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment and live local references, which are
    // used only during this call.
    let (env, bridge, files_dir) = unsafe {
        (
            Env::from_raw(env),
            LocalRef::from_raw(bridge),
            LocalRef::from_raw(files_dir),
        )
    };
    let mut started = false;
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            if launcher.is_none() {
                let mut new = Launcher::start_shared(shared(env, &bridge, &files_dir)?);
                if let Some(view) = usize::try_from(saved_view)
                    .ok()
                    .and_then(HomeView::from_index)
                {
                    new.dispatch(ShellIntent::Restore(SavedHome {
                        view,
                        apps_scroll_px: f64::from(saved_apps_scroll_px),
                    }));
                }
                *launcher = Some(new);
                started = true;
            }
            Ok(())
        })
    });
    JBoolean::from(started)
}

/// `void nativeResumed(boolean returning, boolean byHome)`: MeeGone came to the foreground
/// (HOME-01, ONB-04). `returning` is true when an app or a system screen had covered the home,
/// and `byHome` when the system Home action brought it back meanwhile (HOME-06, ADR 0007).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeResumed(
    env: RawEnv,
    _activity: JObject,
    returning: JBoolean,
    by_home: JBoolean,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Resumed);
        if returning != 0 {
            launcher.dispatch(ShellIntent::Returned { home: by_home != 0 });
        }
        launcher.frame();
    });
}

/// `void nativeHome()`: the system Home action while the home is on screen (HOME-07).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeHome(
    env: RawEnv,
    _activity: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Home);
        launcher.frame();
    });
}

/// `void nativeOpenSettings()`: the system's settings entry for the home app, such as the gear
/// beside MeeGone in the system's Default apps → Home app, opened MeeGone's Settings at its top
/// (SET-01, ADR 0035).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeOpenSettings(
    env: RawEnv,
    _activity: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::OpenSettings);
        launcher.frame();
    });
}

/// `void nativeBack()`: the system Back action on the home (HOME-08).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeBack(
    env: RawEnv,
    _activity: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Back);
        launcher.frame();
    });
}

/// `void nativeSave(int[] saved)`: fills `saved` with what the activity keeps in case the system
/// ends the process (REL-05): the current view, 0 to 2, then how far Applications is scrolled,
/// in whole pixels.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeSave(
    env: RawEnv,
    _activity: JObject,
    saved: JObject,
) {
    // SAFETY: the JVM passes this thread's environment and a live local reference to an
    // `int[]`, used only during this call.
    let (env, saved) = unsafe { (Env::from_raw(env), LocalRef::from_raw(saved)) };
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            let home = launcher.shell().saved();
            let slots = [home.view.index() as i32, home.apps_scroll_px.round() as i32];
            env.set_int_array(&saved, &slots)
                .map_err(|error| format!("Couldn't save the home: {error}"))
        })
    });
}

/// `static void nativeAppsChanged()`: the system reported that an app was installed, updated,
/// removed, suspended or unsuspended, or that a profile was added, removed, paused or resumed
/// (APPS-09, ADR 0010). `Bridge` coalesces a burst of them into one call.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeAppsChanged(
    env: RawEnv,
    _class: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::AppsChanged);
        launcher.frame();
    });
}

/// `static void nativeClockChanged()`: the date, the time, the time zone, the 12- or 24-hour
/// setting or the next alarm changed (EVT-01, EVT-02, L10N-03, ADR 0019). `Bridge` coalesces a
/// burst of them into one call.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeClockChanged(
    env: RawEnv,
    _class: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::ClockChanged);
        launcher.frame();
    });
}

/// `static void nativeSystemThemeChanged()`: the device's dark theme turned on or off, by the
/// user or on its schedule (THEME-02, ADR 0033). With the System theme, MeeGone follows it,
/// cross-fading to the new theme (ANIM-19).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeSystemThemeChanged(
    env: RawEnv,
    _class: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::SystemThemeChanged);
        launcher.frame();
    });
}

/// `static boolean nativeCheckImage(Bridge bridge, String filesDir)`: runs the daily image's
/// check if one is due, and schedules the job for the next one (WALL-03, ADR 0029). Called by
/// `ImageJobService` on its own thread, never the main one, when the system starts the job and
/// once at each start of MeeGone. Returns whether it reached the feed, so the home reads the
/// image again (`nativeImageChecked`).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_ImageJobService_nativeCheckImage(
    env: RawEnv,
    _class: JObject,
    bridge: JObject,
    files_dir: JObject,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment and live local references, which are
    // used only during this call.
    let (env, bridge, files_dir) = unsafe {
        (
            Env::from_raw(env),
            LocalRef::from_raw(bridge),
            LocalRef::from_raw(files_dir),
        )
    };
    let mut attempted = false;
    guarded(env, || {
        attempted = shared(env, &bridge, &files_dir)?.check_image();
        Ok(())
    });
    JBoolean::from(attempted)
}

/// `static void nativeRunImageTasks(Bridge bridge, String filesDir)`: what the user asked of
/// the daily image, on the job's thread, one task after another: "Update now", Resume and
/// Unpin (WALL-11, WALL-14, WALL-17, ADR 0030), browsing the past week and pinning one of its
/// images (WALL-17, ADR 0032). The host then always tells the home (`nativeImageChecked`), so
/// what has run no longer shows as on its way.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_ImageJobService_nativeRunImageTasks(
    env: RawEnv,
    _class: JObject,
    bridge: JObject,
    files_dir: JObject,
) {
    // SAFETY: the JVM passes this thread's environment and live local references, which are
    // used only during this call.
    let (env, bridge, files_dir) = unsafe {
        (
            Env::from_raw(env),
            LocalRef::from_raw(bridge),
            LocalRef::from_raw(files_dir),
        )
    };
    guarded(env, || {
        shared(env, &bridge, &files_dir)?.run_image_tasks();
        Ok(())
    });
}

/// `static void nativeAnimationScaleChanged()`: the system animation speed changed, such as
/// animations being removed while the home shows (ANIM-05, A11Y-07, ADR 0034). Every motion
/// takes it on, and with animations removed, whatever moves is where it was going at once. Does
/// nothing before the home has started.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeAnimationScaleChanged(
    env: RawEnv,
    _class: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            if let Some(launcher) = launcher {
                launcher.dispatch(ShellIntent::AnimationScaleChanged);
                launcher.frame();
            }
        });
        Ok(())
    });
}

/// `static void nativeImageChecked()`: the daily image's check reached the feed, so the image
/// and how the checks are going are read again (ADR 0029). Does nothing before the home has
/// started, as the job may run without it.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeImageChecked(
    env: RawEnv,
    _class: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            if let Some(launcher) = launcher {
                launcher.dispatch(ShellIntent::ImageChecked);
                launcher.frame();
            }
        });
        Ok(())
    });
}

/// `static void nativeNotificationsChanged()`: a notification was posted or removed, or
/// MeeGone's listener was connected or disconnected, as when notification access is granted or
/// revoked (EVT-10, ADR 0020). `Bridge` coalesces a burst of them into one call, and makes none
/// before the home has started.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeNotificationsChanged(
    env: RawEnv,
    _class: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::NotificationsChanged);
        launcher.frame();
    });
}

/// `static void nativeUsageAccessChanged()`: usage access was granted or revoked, even while
/// Recent shows (REC-02, ADR 0023). `Bridge` coalesces a burst of them into one call, and makes
/// none before the home has started.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeUsageAccessChanged(
    env: RawEnv,
    _class: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::UsageAccessChanged);
        launcher.frame();
    });
}

/// `static void nativeLockAccessChanged()`: MeeGone's accessibility service was turned on or
/// off, as Double-tap to lock is in the system's settings, even while Settings shows (HOME-15,
/// ADR 0052). `Bridge` coalesces a burst of them into one call, and makes none before the home
/// has started.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeActivity_nativeLockAccessChanged(
    env: RawEnv,
    _class: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::LockAccessChanged);
        launcher.frame();
    });
}

/// `static int nativeAccent(int[] argb)`: the accent colour of an app's icon, drawn in
/// MeeGone's shape, from its pixels as `0xAARRGGBB`. Returns `0xRRGGBB` (APPS-17, ADR 0011).
///
/// Unlike every other native method, `AppAccents` calls it on its own background thread, once
/// per icon. It is pure: it reads only its argument and never touches the [`Launcher`], which
/// belongs to the main thread.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppAccents_nativeAccent(
    env: RawEnv,
    _class: JObject,
    icon: JObject,
) -> i32 {
    // SAFETY: the JVM passes this thread's environment and a live local reference to an
    // `int[]`, used only during this call.
    let (env, icon) = unsafe { (Env::from_raw(env), LocalRef::from_raw(icon)) };
    let mut rgb = 0;
    guarded(env, || {
        let pixels = env
            .int_array(&icon)
            .map_err(|error| format!("Couldn't read the icon: {error}"))?;
        // Android's `int` pixels are `0xAARRGGBB` bit for bit.
        let pixels: Vec<u32> = pixels.into_iter().map(|pixel| pixel as u32).collect();
        rgb = argb(accent::derive(&pixels)) & 0x00FF_FFFF;
        Ok(())
    });
    rgb
}

/// `void nativeLayout(int widthPx, float density, int touchSlopPx, boolean rtl)`: the home
/// views were laid out, at start or after a size or direction change (L10N-02).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeLayout(
    env: RawEnv,
    _views: JObject,
    width_px: i32,
    density: f32,
    touch_slop_px: i32,
    rtl: JBoolean,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Layout(Layout {
            width_px: f64::from(width_px),
            density: f64::from(density),
            touch_slop_px: f64::from(touch_slop_px),
            rtl: rtl != 0,
        }));
        launcher.frame();
    });
}

/// `boolean nativePointer(int action, float x, float y, long timeNanos)`: the first finger on
/// the home views, with `MotionEvent`'s action. Returns whether the carousel, a long-press, the
/// search field's pull or a pinch has taken the gesture, so the content below gets no more of it
/// (HOME-03, HOME-10, SRCH-01, ANIM-17).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativePointer(
    env: RawEnv,
    _views: JObject,
    action: i32,
    x: f32,
    y: f32,
    time_nanos: i64,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    // `MotionEvent.ACTION_DOWN`, `ACTION_UP`, `ACTION_MOVE` and `ACTION_CANCEL`.
    let kind = match action {
        0 => PointerKind::Down,
        1 => PointerKind::Up,
        2 => PointerKind::Move,
        3 => PointerKind::Cancel,
        _ => return 0,
    };
    let mut taken = false;
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Pointer(PointerEvent {
            kind,
            x: f64::from(x),
            y: f64::from(y),
            at: uptime(time_nanos),
        }));
        launcher.frame();
        let state = launcher.shell().state();
        taken = state.carousel.dragging
            || state.carousel.held
            || state.search.pulling
            || state.pinch.holding;
    });
    JBoolean::from(taken)
}

/// `boolean nativePinch(int action, float span, float x, float y, long timeNanos)`: two fingers
/// on the home views (ANIM-17, ADR 0024). `action` is 0 when the second finger goes down, 1 as
/// either moves, 2 when one of them lifts and 3 when the system takes the gesture; `span` is how
/// far apart they are and (`x`, `y`) the point halfway between them, in px. Returns whether a
/// pinch holds the gesture, so the carousel and the content below get no more of it.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativePinch(
    env: RawEnv,
    _views: JObject,
    action: i32,
    span: f32,
    x: f32,
    y: f32,
    time_nanos: i64,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let kind = match action {
        0 => PinchKind::Start,
        1 => PinchKind::Move,
        2 => PinchKind::End,
        3 => PinchKind::Cancel,
        _ => return 0,
    };
    let mut holding = false;
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Pinch(PinchEvent {
            kind,
            span_px: f64::from(span),
            x: f64::from(x),
            y: f64::from(y),
            at: uptime(time_nanos),
        }));
        launcher.frame();
        holding = launcher.shell().state().pinch.holding;
    });
    JBoolean::from(holding)
}

/// `boolean nativeLongPress()`: the finger that is down has stayed on empty space for the
/// platform's long-press time (HOME-10). Returns whether the long-press was taken, so the
/// content below gets no more of the gesture.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeLongPress(
    env: RawEnv,
    _views: JObject,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut taken = false;
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::LongPress);
        launcher.frame();
        taken = launcher.shell().state().carousel.held;
    });
    JBoolean::from(taken)
}

/// `void nativeDoubleTap()`: two taps landed on empty space of the current view, the second
/// within the platform's double-tap time and distance of the first (HOME-15). While Double-tap
/// to lock is on and nothing is open over the views, the screen locks, as the power button does
/// (ADR 0052).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeDoubleTap(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::DoubleTap);
        launcher.frame();
    });
}

/// `boolean nativeOpenMenu()`: opens the home menu without a gesture, for screen readers
/// (A11Y-05). Returns false if the current view has none.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeOpenMenu(
    env: RawEnv,
    _views: JObject,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut opened = false;
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::OpenMenu);
        launcher.frame();
        opened = launcher.shell().state().menu.is_some();
    });
    JBoolean::from(opened)
}

/// `void nativeMenu(int item)`: an item of the home menu was chosen, 0 to 2 in [`MenuItem::ALL`]
/// order, or -1 for a touch outside it, which closes it (HOME-10).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeMenu(
    env: RawEnv,
    _views: JObject,
    item: i32,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let intent = match usize::try_from(item).ok().and_then(MenuItem::from_index) {
        Some(item) => ShellIntent::ChooseMenuItem(item),
        None => ShellIntent::CloseMenu,
    };
    with_launcher(env, |launcher| {
        launcher.dispatch(intent);
        launcher.frame();
    });
}

/// `String[] nativeAppMenu()`: the items of the app menu as of the last frame, in order, each in
/// the fields of [`menu_item_fields`] (APPS-11). Empty while it is closed.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAppMenu(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut items = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let fields: Vec<String> = launcher
                .view()
                .apps()
                .menu_items()
                .iter()
                .flat_map(menu_item_fields)
                .collect();
            let array = env
                .new_string_array(fields.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass the menu: {error}"))?;
            items = array.into_raw();
            Ok(())
        })
    });
    items
}

/// The fields of one item of a cell's menu in `nativeAppMenu`, mirrored in `HomeViews.java`:
/// - its kind: 0 App info, 1 Uninstall, 2 Edit applications, 3 a shortcut, 4 Rename folder,
///   5 Hide (APPS-19), and in edit mode 6 Move to start, 7 Move earlier, 8 Move later, 9 Move
///   to end, 10 Make folder with an app, 11 Move into a folder and 12 Move out of folder
///   (A11Y-05, ADR 0039);
/// - a name: the shortcut's label, the app's or the folder's to group with, or nothing for the
///   others, whose text is in Android's string resources (L10N-01);
/// - `1` when that app is a work app, so its name says so (A11Y-01), or `0`;
/// - the folder's apps' shared category in Android's numbers, which names a folder the user
///   hasn't (FOLD-07), or -1.
fn menu_item_fields(item: &AppMenuItem) -> [String; 4] {
    let category = match item {
        AppMenuItem::MoveInto { category, .. } => category.android(),
        _ => -1,
    };
    let (kind, label, work) = match item {
        AppMenuItem::AppInfo => (0, "", false),
        AppMenuItem::Uninstall => (1, "", false),
        AppMenuItem::EditApplications => (2, "", false),
        AppMenuItem::Shortcut(shortcut) => (3, shortcut.label.as_str(), false),
        AppMenuItem::RenameFolder => (4, "", false),
        AppMenuItem::Hide => (5, "", false),
        AppMenuItem::MoveToStart => (6, "", false),
        AppMenuItem::MoveEarlier => (7, "", false),
        AppMenuItem::MoveLater => (8, "", false),
        AppMenuItem::MoveToEnd => (9, "", false),
        AppMenuItem::MakeFolderWith { name, work, .. } => (10, name.as_str(), *work),
        AppMenuItem::MoveInto { name, .. } => (11, name.as_str(), false),
        AppMenuItem::MoveOutOfFolder => (12, "", false),
    };
    [
        kind.to_string(),
        label.to_owned(),
        u8::from(work).to_string(),
        category.to_string(),
    ]
}

/// `String nativeAppMenuChosen(int revision, int item)`: item `item` of the app menu at
/// `revision` was chosen (APPS-11). Returns `null`, or a short message to show when the system
/// refused, such as an App info screen that couldn't open.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAppMenuChosen(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    item: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let Ok(item) = usize::try_from(item) else {
        return std::ptr::null_mut();
    };
    let mut message = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            // The revision travels as Java's `int`.
            if !launcher
                .view()
                .apps()
                .menu_item_chosen(revision as u32, item)
            {
                return Ok(());
            }
            launcher.frame();
            message = problem(env, launcher)?;
            Ok(())
        })
    });
    message
}

/// `String[] nativeHiddenApps()`: Settings → Applications → Hidden apps as of the last frame,
/// in order, each in the fields of [`hidden_app_fields`] (APPS-19). Empty while Applications
/// isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeHiddenApps(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut apps = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let fields: Vec<String> = if launcher.shell().apps_ready() {
                let hidden = launcher.view().hidden_apps().apps();
                hidden.iter().flat_map(hidden_app_fields).collect()
            } else {
                Vec::new()
            };
            let array = env
                .new_string_array(fields.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass the hidden apps: {error}"))?;
            apps = array.into_raw();
            Ok(())
        })
    });
    apps
}

/// The fields of one hidden app in `nativeHiddenApps`, mirrored in `HiddenAppsList.java`:
/// 1. its label;
/// 2. to 4. its package, activity and profile serial number, which its icon is loaded by;
/// 5. its flags: 1 in a work profile (APPS-20), 2 available (APPS-09).
fn hidden_app_fields(app: &App) -> [String; 5] {
    let flags = u8::from(app.work) | u8::from(app.available) << 1;
    [
        app.label.clone(),
        app.id.package.clone(),
        app.id.activity.clone(),
        app.id.profile.0.to_string(),
        flags.to_string(),
    ]
}

/// `String nativeUnhide(int revision, int index)`: Unhide was tapped on app `index` of the
/// hidden apps at `revision` (APPS-19). It shows in the grid again, in its old place. Returns
/// `null`, or a short message to show when it couldn't be saved. A list that changed
/// meanwhile does nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeUnhide(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let Ok(index) = usize::try_from(index) else {
        return std::ptr::null_mut();
    };
    let mut message = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            // A failed Applications drops the intent, and its old problem means nothing now
            // (ARCH-09). The revision travels as Java's `int`.
            if !launcher.shell().apps_ready()
                || !launcher
                    .view()
                    .hidden_apps()
                    .unhide_tapped(revision as u32, index)
            {
                return Ok(());
            }
            launcher.frame();
            message = problem(env, launcher)?;
            Ok(())
        })
    });
    message
}

/// Applications' problem as a Java string, or `null` if there is none. Once Applications has
/// failed, why the last app tapped in its last grid didn't open (ADR 0043).
fn problem(env: Env, launcher: &Launcher) -> Result<JObject, String> {
    let shell = launcher.shell();
    if shell.apps_ready() {
        message(env, shell.apps().state().problem)
    } else {
        message(env, shell.state().launch_problem)
    }
}

/// A problem for the host to show, as its code in a Java string, or `null` for none. The host
/// words it with `Problems.text` (L10N-01, ADR 0040).
fn message(env: Env, problem: Option<Problem>) -> Result<JObject, String> {
    match problem {
        Some(problem) => env
            .new_string(problem.code())
            .map(|code| code.into_raw())
            .map_err(|error| format!("Couldn't pass the problem: {error}")),
        None => Ok(std::ptr::null_mut()),
    }
}

/// `String[] nativeEventsHeader()`: the Events header as of the last frame (EVT-01, EVT-02),
/// mirrored in `EventsHeader.java`:
/// 1. today's weekday;
/// 2. today's day and month;
/// 3. when the next alarm rings, or empty to hide the alarm row.
///
/// Empty while Events isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeEventsHeader(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut fields = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let texts: Vec<String> = contained(launcher, Feature::Events, || {
                let header = launcher.view().events().header();
                vec![
                    header.weekday.clone(),
                    header.date.clone(),
                    header.alarm.clone().unwrap_or_default(),
                ]
            });
            let array = env
                .new_string_array(texts.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass the Events header: {error}"))?;
            fields = array.into_raw();
            Ok(())
        })
    });
    fields
}

/// `String nativeOpenAlarm()`: the alarm row of the Events header was tapped, so the app that
/// set the alarm opens (EVT-02). Returns `null`, or a short message to show when it couldn't.
/// Does nothing while Events isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeOpenAlarm(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_events_message(env, |launcher| {
        launcher.view().events().alarm_tapped();
        true
    })
}

/// `String[] nativeEventsList()`: the app groups below the Events header as of the last frame,
/// newest first, each in the fields of [`events_row_fields`] (EVT-04). Empty unless the frame's
/// slot 82 says the list shows. The fields hold what each newest notification says, so they
/// stay in memory, and no error message carries them (EVT-13).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeEventsList(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut rows = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let fields: Vec<String> = contained(launcher, Feature::Events, || {
                let rows = launcher.view().events().rows();
                rows.iter().flat_map(events_row_fields).collect()
            });
            let array = env
                .new_string_array(fields.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass the Events list: {error}"))?;
            rows = array.into_raw();
            Ok(())
        })
    });
    rows
}

/// The fields of one row in `nativeEventsList`, mirrored in `EventsList.java`:
/// 1. where it was in the rows last read, which keeps its view, or -1 for a row that comes in
///    (ANIM-20);
/// 2. the app's name;
/// 3. its flags: 1 in a work profile (APPS-20); 2 one notification of the expanded group, below
///    its group's row; 4 a group's row while it is expanded (EVT-06);
/// 4. to 6. its package, launcher activity and profile serial number, which its icon is loaded
///    by; the activity is empty for an app with no icon in the grid, whose icon the system gives;
/// 7. the marker's colour, as opaque ARGB in decimal (EVT-09);
/// 8. how many notifications its group holds, or 1 for a notification's row;
/// 9. and 10. what it says: a group's newest notification's title and text, empty while the
///    group is expanded, or the notification's own;
/// 11. and 12. how long ago its newest notification, or the notification, was posted, as
///     [`age_fields`] (EVT-04);
/// 13. the app's name's colour on the card, as opaque ARGB in decimal (A11Y-03, ADR 0045);
/// 14. the count's colour on the marker, the same way;
/// 15. and 16. the titles of the actions it offers, first and second, each empty when there is
///     none (EVT-14, ADR 0046).
fn events_row_fields(row: &EventsRow) -> [String; 16] {
    let flags = u8::from(row.work) | u8::from(row.notification) << 1 | u8::from(row.expanded) << 2;
    let (unit, count) = age_fields(row.age);
    let action = |at: usize| row.actions.get(at).cloned().unwrap_or_default();
    [
        row.from
            .and_then(|at| i32::try_from(at).ok())
            .unwrap_or(-1)
            .to_string(),
        row.label.clone(),
        flags.to_string(),
        row.package.clone(),
        row.activity.clone().unwrap_or_default(),
        row.profile.0.to_string(),
        argb(row.accent).to_string(),
        row.count.to_string(),
        row.title.clone(),
        row.text.clone(),
        unit.to_string(),
        count.to_string(),
        argb(row.label_colour).to_string(),
        argb(row.count_ink).to_string(),
        action(0),
        action(1),
    ]
}

/// How long ago, as the host's `Ages` reads it: the unit, 0 just now, 1 minutes, 2 hours or 3
/// days, and how many of it (REC-04, EVT-04).
fn age_fields(age: Age) -> (u8, u64) {
    match age {
        Age::JustNow => (0, 0),
        Age::Minutes(count) => (1, u64::from(count)),
        Age::Hours(count) => (2, u64::from(count)),
        Age::Days(count) => (3, u64::from(count)),
    }
}

/// What row `index` of Events' rows at `revision` stands for, if they are still the rows the
/// host last read and Events works (ARCH-09).
fn row_at(launcher: &Launcher, revision: i32, index: i32) -> Option<RowTarget> {
    let index = usize::try_from(index).ok()?;
    // The revision travels as Java's `int`.
    contained(launcher, Feature::Events, || {
        launcher.view().events().row_target(revision as u32, index)
    })
}

/// Asks something of Events with `step`, applies it, and returns Events' `problem` as a message
/// for the host to show, or `null`. Does nothing while Events isn't working (ARCH-09). The
/// message never carries what a notification says (EVT-13).
fn with_events_message(env: Env, step: impl FnOnce(&Launcher) -> bool) -> JObject {
    with_feature_message(env, Feature::Events, step, |launcher| {
        launcher.shell().events().state().problem
    })
}

/// Asks something of `feature` with `step`, applies it, and returns the `problem` it then has
/// as a message for the host to show, or `null`. Does nothing while the feature isn't working,
/// and a bug in `step` stops that feature alone (ARCH-09, ADR 0043).
fn with_feature_message(
    env: Env,
    feature: Feature,
    step: impl FnOnce(&Launcher) -> bool,
    problem: impl FnOnce(&Launcher) -> Option<Problem>,
) -> JObject {
    let mut shown = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            if !contained(launcher, feature, || step(launcher)) {
                return Ok(());
            }
            launcher.frame();
            shown = message(env, problem(launcher))?;
            Ok(())
        })
    });
    shown
}

/// Runs `read`, some of `feature`'s code the host asked for, so a bug in it stops that feature
/// alone, and the host gets nothing and draws it as failed (ARCH-09, ADR 0043). Nothing once
/// the feature has failed. The debug build's fault check can make it panic, as
/// `<Feature>Reader`.
fn contained<R: Default>(launcher: &Launcher, feature: Feature, read: impl FnOnce() -> R) -> R {
    launcher
        .shell()
        .contain(feature, || {
            #[cfg(feature = "faults")]
            meegone_core_state::faults::fire(&format!("{feature:?}Reader"));
            read()
        })
        .unwrap_or_default()
}

/// `String nativeEventsRowTapped(int revision, int index, int left, int top, int right, int
/// bottom)`: row `index` of Events' rows at `revision` was tapped, and is at that rect on the
/// screen (EVT-06). A notification opens, its window growing from the row (ANIM-08), and a group
/// of several expands or collapses. Returns `null`, or a short message to show when nothing
/// could open. Rows that changed since the host drew them do nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)] // The JNI calling convention.
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeEventsRowTapped(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let from = Rect {
        left,
        top,
        right,
        bottom,
    };
    with_events_message(env, |launcher| {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        // The revision travels as Java's `int`.
        launcher
            .view()
            .events()
            .row_tapped(revision as u32, index, from)
    })
}

/// `String nativeEventsActionTapped(int revision, int index, int action, int left, int top, int
/// right, int bottom)`: the pill of action `action` under row `index` of Events' rows at
/// `revision` was tapped, and is at that rect on the screen (EVT-14). The action runs as its app
/// gave it, any window it opens growing from the pill (ANIM-08). Returns `null`, or a short
/// message to show when it couldn't run. Rows that changed since the host drew them do nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)] // The JNI calling convention.
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeEventsActionTapped(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
    action: i32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let from = Rect {
        left,
        top,
        right,
        bottom,
    };
    with_events_message(env, |launcher| {
        let (Ok(index), Ok(action)) = (usize::try_from(index), usize::try_from(action)) else {
            return false;
        };
        // The revision travels as Java's `int`.
        launcher
            .view()
            .events()
            .action_tapped(revision as u32, index, action, from)
    })
}

/// `boolean nativeEventsRowLongPressed(int revision, int index)`: the finger that is down has
/// stayed on row `index` of Events' rows at `revision` for the platform's long-press time
/// (EVT-08). Returns whether the long-press was taken: the row's menu opened, and the rest of
/// the gesture is the shell's, so lifting the finger taps nothing. Rows that changed since the
/// host drew them take nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeEventsRowLongPressed(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut taken = false;
    with_launcher(env, |launcher| {
        if let Some(target) = row_at(launcher, revision, index) {
            launcher.dispatch(ShellIntent::LongPressNotification(target));
            launcher.frame();
            let state = launcher.shell().state();
            taken = state.events_menu_open && state.carousel.held;
        }
    });
    JBoolean::from(taken)
}

/// `boolean nativeEventsMenuRequested(int revision, int index)`: opens the menu of row `index`
/// of Events' rows at `revision` without a gesture, for screen readers (A11Y-05). Returns
/// whether it opened.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeEventsMenuRequested(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut opened = false;
    with_launcher(env, |launcher| {
        if let Some(target) = row_at(launcher, revision, index) {
            launcher.dispatch(ShellIntent::OpenNotificationMenu(target));
            launcher.frame();
            opened = launcher.shell().state().events_menu_open;
        }
    });
    JBoolean::from(opened)
}

/// `String nativeEventsMenuChosen(int item)`: an item of the open notification menu was chosen,
/// by its code in [`notification_menu_bit`]: 0 Dismiss, 1 Notification settings (EVT-08).
/// Returns `null`, or a short message to show when the system refused.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeEventsMenuChosen(
    env: RawEnv,
    _views: JObject,
    item: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let item = match item {
        0 => NotificationMenuItem::Dismiss,
        1 => NotificationMenuItem::NotificationSettings,
        _ => return std::ptr::null_mut(),
    };
    with_events_message(env, |launcher| {
        launcher.view().events().menu_item_chosen(item);
        true
    })
}

/// `String nativeClearNotifications()`: Clear was tapped on Events' section header, so every
/// clearable notification goes (EVT-07). Returns `null`, or a short message to show when the
/// system refused.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeClearNotifications(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_events_message(env, |launcher| {
        launcher.view().events().clear_tapped();
        true
    })
}

/// `String nativeAllowNotifications()`: Allow was tapped on the Events explainer card, so the
/// system's notification-access screen opens (EVT-03). Returns `null`, or a short message to
/// show when it couldn't. Does nothing while Events isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAllowNotifications(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_events_message(env, |launcher| {
        launcher.view().events().allow_access_tapped();
        true
    })
}

/// `String[] nativeRecentCards()`: Recent's cards as of the last frame, newest first, each in the
/// fields of [`recent_card_fields`] (REC-03, REC-04). Empty unless the frame's slot 94 says the
/// cards show.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentCards(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut cards = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let fields: Vec<String> = contained(launcher, Feature::Recent, || {
                let cards = launcher.view().recent().cards();
                cards.iter().flat_map(recent_card_fields).collect()
            });
            let array = env
                .new_string_array(fields.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass Recent's cards: {error}"))?;
            cards = array.into_raw();
            Ok(())
        })
    });
    cards
}

/// The fields of one card in `nativeRecentCards`, mirrored in `RecentList.java`:
/// 1. the app's label;
/// 2. its flags: 1 in a work profile (APPS-20); 2 unavailable, so it is drawn greyed (APPS-09);
/// 3. to 5. its package, launcher activity and profile serial number, which its icon is loaded
///    by;
/// 6. the card's fill, the app's accent as opaque ARGB in decimal (REC-04);
/// 7. and 8. how long ago the app was used: the unit, 0 just now, 1 minutes, 2 hours or 3 days,
///    and how many of it (REC-04);
/// 9. where the card was in the cards last read, or -1 for a card that comes in: a card the
///    host had that no card keeps has gone, and shrinks away where it was (ANIM-18).
fn recent_card_fields(card: &ShownCard) -> [String; 9] {
    let flags = u8::from(card.work) | u8::from(!card.available) << 1;
    let (unit, count) = age_fields(card.age);
    [
        card.label.clone(),
        flags.to_string(),
        card.app.package.clone(),
        card.app.activity.clone(),
        card.app.profile.0.to_string(),
        argb(card.fill).to_string(),
        unit.to_string(),
        count.to_string(),
        card.from.map_or(-1, |from| from as i64).to_string(),
    ]
}

/// Asks something of Recent with `step`, applies it, and returns Recent's `problem` as a message
/// for the host to show, or `null`. Does nothing while Recent isn't working (ARCH-09).
fn with_recent_message(env: Env, step: impl FnOnce(&Launcher) -> bool) -> JObject {
    with_feature_message(env, Feature::Recent, step, |launcher| {
        launcher.shell().recent().state().problem
    })
}

/// Asks something of Settings with `step`, applies it, and returns Settings' `problem` as a
/// message for the host to show, or `null`. Does nothing while Settings isn't working
/// (ARCH-09).
fn with_settings_message(env: Env, step: impl FnOnce(&Launcher) -> bool) -> JObject {
    with_feature_message(env, Feature::Settings, step, |launcher| {
        launcher.shell().settings().state().problem
    })
}

/// `String nativeRecentCardTapped(int revision, int index, int left, int top, int right, int
/// bottom)`: card `index` of Recent's cards at `revision` was tapped, and is at that rect on the
/// screen. Its app comes to the front, resumed if the system kept it, its window growing from
/// the card (REC-06, ANIM-08). Returns `null`, or a short message to show when it couldn't
/// open. Cards that changed since the host drew them do nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)] // The JNI calling convention.
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentCardTapped(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let from = Rect {
        left,
        top,
        right,
        bottom,
    };
    with_recent_message(env, |launcher| {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        // The revision travels as Java's `int`.
        launcher
            .view()
            .recent()
            .card_tapped(revision as u32, index, from)
    })
}

/// `void nativeRecentLayout(int widthPx)`: Recent's cards were laid out `widthPx` wide, inside
/// their margins, so it picks their columns (REC-05).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentLayout(
    env: RawEnv,
    _views: JObject,
    width_px: i32,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        let density = launcher.shell().state().carousel.layout.density;
        launcher
            .view()
            .recent()
            .laid_out(f64::from(width_px), density);
        launcher.frame();
    });
}

/// `String nativeRecentWindow(int hours)`: Settings → Recent → Time window was set to 12, 24 or
/// 72 hours (REC-11). The choice is saved and Recent's cards follow it at once (SET-03). Returns
/// `null`, or a short message to show when it couldn't be saved. Other hours do nothing, and so
/// does a Recent that isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentWindow(
    env: RawEnv,
    _views: JObject,
    hours: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_recent_message(env, |launcher| {
        let Some(window) = u32::try_from(hours).ok().and_then(RecentWindow::of_hours) else {
            return false;
        };
        launcher.view().recent_settings().window_chosen(window);
        true
    })
}

/// `String nativeTheme(int theme)`: Settings → Appearance → Theme was set to System, Light or
/// Dark, numbered by [`theme_code`] (THEME-01). The choice is saved and the whole screen
/// cross-fades to it at once (SET-03, ANIM-19). Returns `null`, or a short message to show when
/// it couldn't be saved. Other numbers do nothing, and so does a Settings that isn't working
/// (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeTheme(
    env: RawEnv,
    _views: JObject,
    theme: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        let Some(choice) = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark]
            .into_iter()
            .find(|choice| theme_code(*choice) == theme)
        else {
            return false;
        };
        launcher.view().settings().theme_chosen(choice);
        true
    })
}

/// The number the host knows each theme choice by, in the frame's slot 140 and in
/// `nativeTheme`; `HomeViews.java` mirrors them.
fn theme_code(choice: ThemeChoice) -> i32 {
    match choice {
        ThemeChoice::System => 0,
        ThemeChoice::Light => 1,
        ThemeChoice::Dark => 2,
    }
}

/// `String nativeHomeTarget(int target)`: Settings → Home → "Home button opens" was set to the
/// last view, 0, or Applications, 1, as [`home_target_code`] numbers them (HOME-06). The choice
/// is saved and the next Home follows it (SET-03). Returns `null`, or a short message to show
/// when it couldn't be saved. Other numbers do nothing, and so does a Settings that isn't
/// working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeHomeTarget(
    env: RawEnv,
    _views: JObject,
    target: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        let Some(choice) = [HomeTarget::LastView, HomeTarget::Applications]
            .into_iter()
            .find(|choice| home_target_code(*choice) == target)
        else {
            return false;
        };
        launcher.view().settings().home_target_chosen(choice);
        true
    })
}

/// The number the host knows each Home target by, in the frame's slot 142 and in
/// `nativeHomeTarget`; `HomeViews.java` mirrors them.
fn home_target_code(target: HomeTarget) -> i32 {
    match target {
        HomeTarget::LastView => 0,
        HomeTarget::Applications => 1,
    }
}

/// `String nativeWrapAround(boolean on)`: Settings → Home → Wrap-around was switched (HOME-04).
/// The carousel follows it at once (SET-03). Returns `null`, or a short message to show when
/// it couldn't be saved. Does nothing while Settings isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeWrapAround(
    env: RawEnv,
    _views: JObject,
    on: JBoolean,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        launcher.view().settings().wrap_around_toggled(on != 0);
        true
    })
}

/// `String nativeLockAccessSettings()`: Settings → Home → Double-tap to lock was switched on,
/// and the user chose to go on after reading what its accessibility service does: the system's
/// accessibility settings open, where only the user can turn it on (HOME-15, ONB-02). Where
/// there are none, the switch shows written instructions below it, read with
/// `nativeAccessInstructions` (SRS 8.1). Returns as `nativeDefaultHome` does.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeLockAccessSettings(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        launcher.view().settings().lock_access_tapped();
        true
    })
}

/// `String nativeLockOff()`: Settings → Home → Double-tap to lock was switched off: its
/// accessibility service turns itself off at once (HOME-15, SET-03). Returns `null`, or a short
/// message to show when it couldn't. Does nothing while Settings isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeLockOff(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        launcher.view().settings().lock_turned_off();
        true
    })
}

/// `String nativeDefaultHome()`: Settings → Access → "Default home app" was tapped: the system
/// dialog for choosing the default home app opens, or its home-app settings (HOME-01). Where
/// neither exists, the item shows written instructions instead, read with
/// `nativeAccessInstructions` (SRS 8.1). Returns `null`, or a short message to show when
/// something else went wrong. Does nothing while Settings isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeDefaultHome(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        launcher.view().settings().default_home_tapped();
        true
    })
}

/// `String nativeNotificationAccessSettings()`: Settings → Access → "Notification access" was
/// tapped: MeeGone's page of the system's notification-access screen opens (EVT-03), or the
/// item shows written instructions (SRS 8.1). Returns as `nativeDefaultHome` does.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeNotificationAccessSettings(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        launcher.view().settings().notification_access_tapped();
        true
    })
}

/// `String nativeUsageAccessSettings()`: Settings → Access → "Usage access" was tapped:
/// MeeGone's page of the system's usage-access screen opens (REC-02), or the item shows
/// written instructions (SRS 8.1). Returns as `nativeDefaultHome` does.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeUsageAccessSettings(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        launcher.view().settings().usage_access_tapped();
        true
    })
}

/// The number the host knows each Access item by, in the frame's slot 147; `HomeViews.java`
/// mirrors them. Double-tap to lock's service is shown in Settings → Home, not Access
/// (ADR 0052).
fn access_item_code(item: AccessItem) -> i32 {
    match item {
        AccessItem::DefaultHome => 0,
        AccessItem::Notifications => 1,
        AccessItem::Usage => 2,
        AccessItem::Lock => 3,
    }
}

/// The Access item with `code`, as [`access_item_code`] gives it.
fn access_item_of(code: i32) -> Option<AccessItem> {
    match code {
        0 => Some(AccessItem::DefaultHome),
        1 => Some(AccessItem::Notifications),
        2 => Some(AccessItem::Usage),
        3 => Some(AccessItem::Lock),
        _ => None,
    }
}

/// A step of first-run setup as the frame's slot 150 gives it, mirrored in `SetupTrack.java`
/// (ONB-01).
fn setup_step_code(step: SetupStep) -> i32 {
    match step {
        SetupStep::Welcome => 0,
        SetupStep::DefaultHome => 1,
        SetupStep::LockScreenImage => 2,
        SetupStep::Access => 3,
    }
}

/// `String nativeSetupContinue()`: Continue was tapped in setup, on Welcome or the lock-screen
/// image step, whose switch it applies (ONB-01, WALL-02). Returns `null`, or a short message to
/// show: on the image step the lock-screen image's problem first, such as a job that couldn't
/// be scheduled, otherwise Settings'. Does nothing while Settings isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSetupContinue(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut shown = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            let Some(setup) = launcher.frame().setup else {
                return Ok(());
            };
            contained(launcher, Feature::Settings, || {
                launcher.view().setup().continue_tapped();
            });
            launcher.frame();
            let shell = launcher.shell();
            let image_problem = (setup.step == SetupStep::LockScreenImage
                && shell.lockimage_ready())
            .then(|| shell.lockimage().state().problem)
            .flatten();
            let problem = image_problem.or_else(|| shell.settings().state().problem);
            shown = message(env, problem)?;
            Ok(())
        })
    });
    shown
}

/// `String nativeSetupNotNow(int item)`: "Not now" was tapped in setup on the item with that
/// code, as [`access_item_code`] gives it: the default home app, notification access or usage
/// access. Declining never blocks setup (ONB-02). Returns `null`, or a short message to show.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSetupNotNow(
    env: RawEnv,
    _views: JObject,
    item: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        let Some(item) = access_item_of(item) else {
            return false;
        };
        launcher.view().setup().not_now_tapped(item);
        true
    })
}

/// `String nativeHomeBannerMakeDefault()`: the banner's "Make default" was tapped: the system's
/// dialog for the default home app opens, which also answers the banner for today (ONB-04,
/// HOME-01). Returns as `nativeDefaultHome` does. Does nothing while the banner isn't shown.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeHomeBannerMakeDefault(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        let shown = launcher.shell().banner_shown();
        if shown {
            launcher.view().home_banner().make_default_tapped();
        }
        shown
    })
}

/// `String nativeHomeBannerDismissed()`: the banner was dismissed, so it stays away until
/// tomorrow (ONB-04). Returns `null`, or a short message to show when that couldn't be saved.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeHomeBannerDismissed(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_settings_message(env, |launcher| {
        let shown = launcher.shell().banner_shown();
        if shown {
            launcher.view().home_banner().dismissed();
        }
        shown
    })
}

/// `String nativeAccessInstructions()`: the written instructions shown below the Access item
/// in the frame's slot 147, or `null` while there are none (SRS 8.1).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAccessInstructions(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut instructions = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let Some(launcher) = launcher.as_ref().filter(|l| l.shell().settings_ready()) else {
                return Ok(());
            };
            let state = launcher.shell().settings().state();
            let problem = state.instructions.map(|(_, problem)| problem);
            instructions = message(env, problem)?;
            Ok(())
        })
    });
    instructions
}

/// `String[] nativeRegions()`: the regions Settings → Lock-screen image → Region offers, as
/// BCP 47 tags: first the one Automatic stands for on this device, then the feed's, in the
/// order the frame's slot 148 counts them (WALL-05). Empty while the lock-screen image isn't
/// working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRegions(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut regions = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let tags: Vec<String> = contained(launcher, Feature::LockScreenImage, || {
                let section = launcher.view().image_settings();
                std::iter::once(section.automatic_region())
                    .chain(section.regions())
                    .collect()
            });
            let array = env
                .new_string_array(tags.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass the regions: {error}"))?;
            regions = array.into_raw();
            Ok(())
        })
    });
    regions
}

/// `String nativeRegion(int choice)`: Settings → Lock-screen image → Region was set to
/// Automatic, 0, or to the feed's region at `choice` in `nativeRegions` (WALL-05). The choice
/// is saved and takes effect with the next image (SET-03). Returns `null`, or a short message
/// to show when it couldn't be saved. Other numbers do nothing, and so does a lock-screen image
/// that isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRegion(
    env: RawEnv,
    _views: JObject,
    choice: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        let section = launcher.view().image_settings();
        let region = match usize::try_from(choice) {
            Ok(0) => None,
            Ok(place) => match section.regions().into_iter().nth(place - 1) {
                Some(region) => Some(region),
                None => return false,
            },
            Err(_) => return false,
        };
        section.region_chosen(region);
        true
    })
}

/// `String nativeResetLauncher()`: Settings → About → Reset launcher, once the user confirmed
/// it (SET-06). The layout and every setting go back to their defaults, Settings closes and
/// Applications shows at its top. Returns `null`, or a short message to show when part of it
/// couldn't be saved. Does nothing unless the frame offers it (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeResetLauncher(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut shown = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            if !launcher.shell().reset_offered() {
                return Ok(());
            }
            contained(launcher, Feature::Settings, || {
                launcher.view().settings().reset_launcher_confirmed();
            });
            launcher.frame();
            let shell = launcher.shell();
            let problem = shell
                .apps()
                .state()
                .problem
                .or_else(|| shell.recent().state().problem)
                .or_else(|| shell.lockimage().state().problem)
                .or_else(|| shell.settings().state().problem);
            shown = message(env, problem)?;
            Ok(())
        })
    });
    shown
}

/// `void nativeRunSetupAgain()`: Settings → About → "Run setup again" (ADR 0047). Everything
/// closes and setup covers the home views from Welcome. Does nothing unless the frame offers it.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRunSetupAgain(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        if !launcher.shell().setup_again_offered() {
            return;
        }
        contained(launcher, Feature::Settings, || {
            launcher.view().settings().run_setup_again();
        });
        launcher.frame();
    });
}

/// `String nativeRecentDensity(int rows)`: a screen reader chose bigger cards, 2, or more cards,
/// 3, without a pinch (A11Y-05). The choice is saved, and the cards reflow (ANIM-17). Returns
/// `null`, or a short message to show when it couldn't be saved. Does nothing unless the cards
/// show with nothing covering them.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentDensity(
    env: RawEnv,
    _views: JObject,
    rows: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_recent_message(env, |launcher| {
        let density = match rows {
            2 => RecentDensity::TwoColumns,
            3 => RecentDensity::ThreeColumns,
            _ => return false,
        };
        if !launcher.shell().state().density_offered {
            return false;
        }
        launcher.view().recent().density_chosen(density);
        true
    })
}

/// `String nativeRecentBadgeTapped(int revision, int index)`: in close mode, the ✕ of card
/// `index` of Recent's cards at `revision` was tapped, or a screen reader chose "Remove ‹app›
/// from Recent". The card goes from Recent; its app keeps running (REC-08). Returns `null`, or a
/// short message to show when it couldn't be saved. The frame's slot 108 says when it went.
/// Cards that changed since the host drew them do nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentBadgeTapped(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_recent_message(env, |launcher| {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        if !launcher.shell().state().close.on {
            return false;
        }
        // The revision travels as Java's `int`.
        launcher
            .view()
            .recent()
            .badge_tapped(revision as u32, index)
    })
}

/// `String nativeRecentClearAll()`: in close mode, Clear all was tapped. Every card goes from
/// Recent, in one save; no app is stopped (REC-08, AC-14). Returns `null`, or a short message
/// to show when it couldn't be saved. The frame's slot 108 says when they went.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentClearAll(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_recent_message(env, |launcher| {
        if !launcher.shell().state().close.on {
            return false;
        }
        launcher.view().recent().clear_all_tapped();
        true
    })
}

/// `void nativeSearchCancelled()`: search's Cancel closes search (SRCH-04).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSearchCancelled(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.view().apps().search_cancelled();
        launcher.frame();
    });
}

/// `void nativeAppsEmptyTapped()`: in edit mode, a tap on Applications landed where nothing
/// takes taps. It leaves edit mode, unless a folder, search or a menu is open (APPS-12,
/// ADR 0047).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAppsEmptyTapped(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.view().apps().empty_tapped();
        launcher.frame();
    });
}

/// `void nativeRecentEmptyTapped()`: in close mode, a tap on Recent landed where nothing takes
/// taps. It leaves close mode (REC-07).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentEmptyTapped(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        if launcher.shell().state().close.on
            && contained(launcher, Feature::Recent, || {
                launcher.view().recent().empty_tapped();
                true
            })
        {
            launcher.frame();
        }
    });
}

/// `void nativeRecentEditRequested()`: a screen reader chose "Edit Recent", which enters close
/// mode as a long-press on the cards does, without the tick (REC-07, A11Y-05). Does nothing
/// unless the frame's slot 107 offers it.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRecentEditRequested(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        if launcher.shell().state().close_offered
            && contained(launcher, Feature::Recent, || {
                launcher.view().recent().close_mode_requested();
                true
            })
        {
            launcher.frame();
        }
    });
}

/// `String nativeAllowUsage()`: the user tapped Allow on Recent's usage-access card, which
/// opens the system's usage-access screen (REC-02). Returns `null`, or a short message to show
/// when no screen could open.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAllowUsage(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_recent_message(env, |launcher| {
        launcher.view().recent().allow_access_tapped();
        true
    })
}

/// `String[] nativeImageCard()`: the image-of-the-day card as of the last frame (EVT-12, ADR
/// 0022), mirrored in `ImageCard.java`:
/// 1. the image's title;
/// 2. its attribution, as the source provides it (LEGAL-03);
/// 3. the file that holds the image, relative to the folder `nativeStart` was given;
/// 4. the image's key, which changes only when the image does (ANIM-22).
///
/// Empty unless the frame's slot 89 says the card shows.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageCard(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut fields = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let content = contained(launcher, Feature::LockScreenImage, || {
                let card = launcher.view().image_card();
                card.is_visible().then(|| card.content()).flatten()
            });
            let texts: Vec<&str> = content.as_ref().map_or_else(Vec::new, |content| {
                vec![
                    content.title.as_str(),
                    content.attribution.as_str(),
                    content.image_path,
                    content.image_key.as_str(),
                ]
            });
            let array = env
                .new_string_array(texts.into_iter())
                .map_err(|error| format!("Couldn't pass the image card: {error}"))?;
            fields = array.into_raw();
            Ok(())
        })
    });
    fields
}

/// `String[] nativeNowPlaying()`: the Now playing card as of the last frame (EVT-15, ADR 0051),
/// in the fields of [`now_playing_fields`]. Empty unless the frame's slot 193 says the card
/// shows. The fields hold the track and its artist, so they stay in memory, and no error message
/// carries them (EVT-13).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeNowPlaying(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut fields = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let texts: Vec<String> = contained(launcher, Feature::Events, || {
                let view = launcher.view();
                let card = view.events().now_playing();
                card.map(|card| now_playing_fields(card).to_vec())
                    .unwrap_or_default()
            });
            let array = env
                .new_string_array(texts.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass the Now playing card: {error}"))?;
            fields = array.into_raw();
            Ok(())
        })
    });
    fields
}

/// The fields of `nativeNowPlaying`, mirrored in `NowPlayingCard.java`:
/// 1. the player's notification key, by which the bridge finds the track's art;
/// 2. the app's name;
/// 3. its flags: 1 in a work profile (APPS-20); 2 playing, so the card offers Pause rather than
///    Play; 4 it offers Previous; 8 it offers Next;
/// 4. to 6. its package, launcher activity and profile serial number, which its icon is loaded
///    by when the track has no art; the activity is empty for an app with no icon in the grid;
/// 7. the marker's colour, as opaque ARGB in decimal (EVT-09);
/// 8. and 9. the track and its artist, which may be empty.
fn now_playing_fields(card: &NowPlayingCard) -> [String; 9] {
    let flags = u8::from(card.work)
        | u8::from(card.playing) << 1
        | u8::from(card.previous) << 2
        | u8::from(card.next) << 3;
    [
        card.key.clone(),
        card.label.clone(),
        flags.to_string(),
        card.package.clone(),
        card.activity.clone().unwrap_or_default(),
        card.profile.0.to_string(),
        argb(card.accent).to_string(),
        card.title.clone(),
        card.artist.clone(),
    ]
}

/// `String nativeNowPlayingTapped(int revision, int left, int top, int right, int bottom)`: the
/// Now playing card at `revision` was tapped, and is at that rect on the screen (EVT-15). Its
/// player opens, growing from the card (ANIM-08). Returns `null`, or a short message to show
/// when nothing could open. A card that shows another player since does nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)] // The JNI calling convention.
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeNowPlayingTapped(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let from = Rect {
        left,
        top,
        right,
        bottom,
    };
    with_events_message(env, |launcher| {
        // The revision travels as Java's `int`.
        launcher
            .view()
            .events()
            .now_playing_tapped(revision as u32, from)
    })
}

/// `String nativeMediaTapped(int revision, int control)`: the Now playing card's button for
/// `control` at `revision` was tapped (EVT-15): 0 Play, 1 Pause, 2 Previous, 3 Next, as
/// `NowPlayingCard.java` says. The player's session takes it. Returns `null`, or a short message
/// to show when it couldn't. A card that shows another player since does nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeMediaTapped(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    control: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let control = match control {
        0 => MediaControl::Play,
        1 => MediaControl::Pause,
        2 => MediaControl::Previous,
        3 => MediaControl::Next,
        _ => return std::ptr::null_mut(),
    };
    with_events_message(env, |launcher| {
        // The revision travels as Java's `int`.
        launcher
            .view()
            .events()
            .media_tapped(revision as u32, control)
    })
}

/// `String nativeImageCardTapped(int revision)`: the image-of-the-day card at `revision` was
/// tapped, so the image details screen opens (EVT-12, WALL-15). Returns `null`, or a short
/// message to show. A card that changed since the host drew it does nothing, as does a
/// lock-screen image that isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageCardTapped(
    env: RawEnv,
    _views: JObject,
    revision: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    // The revision travels as Java's `int`.
    with_image_message(env, |launcher| {
        launcher.view().image_card().tapped(revision as u32)
    })
}

/// `void nativeTick()`: the time slot 181 gave has come: the ages shown are counted again
/// (EVT-04, REC-04, ADR 0046).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeTick(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Tick);
        launcher.frame();
    });
}

/// `void nativeDialogShown(boolean shown)`: the host shows one of its dialogs, or it went, so
/// its card and scrim come in or leave (ANIM-27, ADR 0045).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeDialogShown(
    env: RawEnv,
    _views: JObject,
    shown: JBoolean,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::DialogShown(shown != 0));
        launcher.frame();
    });
}

/// `void nativeToastShown(boolean shown)`: the host shows a brief message, or its time is up,
/// so it rises in or sinks away (ANIM-28, ADR 0045).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeToastShown(
    env: RawEnv,
    _views: JObject,
    shown: JBoolean,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::ToastShown(shown != 0));
        launcher.frame();
    });
}

/// `long nativeHold(boolean undo)`: how long a brief message stays at least, in ms, or one that
/// offers Undo; the host lengthens it to what the accessibility settings ask (ANIM-28,
/// APPS-14).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeHold(
    _env: RawEnv,
    _views: JObject,
    undo: JBoolean,
) -> i64 {
    let hold = if undo != 0 { UNDO_HOLD } else { TOAST_HOLD };
    i64::try_from(hold.as_millis()).unwrap_or(i64::MAX)
}

/// `void nativeNewImageShown()`: the host decoded the image-of-the-day card's new thumbnail and
/// is about to draw it over the one it showed, so the cross-fade starts (ANIM-22, ADR 0022).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeNewImageShown(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::NewImageShown);
        launcher.frame();
    });
}

/// `String nativeShowImageCard(boolean on)`: Settings → Lock-screen image → "Show card in
/// Events" was switched (EVT-12, SET-03). Returns `null`, or a short message to show when the
/// choice couldn't be saved. Does nothing while the lock-screen image isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeShowImageCard(
    env: RawEnv,
    _views: JObject,
    on: JBoolean,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        launcher.view().image_settings().show_card_toggled(on != 0);
        true
    })
}

/// `String nativeUseMobileData(boolean on)`: Settings → Lock-screen image → "Use mobile data"
/// was switched (WALL-04, SET-03). Returns `null`, or a short message to show when the choice
/// couldn't be saved. Does nothing while the lock-screen image isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeUseMobileData(
    env: RawEnv,
    _views: JObject,
    on: JBoolean,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        launcher
            .view()
            .image_settings()
            .use_mobile_data_toggled(on != 0);
        true
    })
}

/// `String nativeImageTryAgain()`: Try again was tapped below "Daily image unavailable"
/// (SRS 7.6). Returns `null`, or a short message to show when it couldn't be done. Does nothing
/// unless Settings says the daily image is unavailable.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageTryAgain(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        let section = launcher.view().image_settings();
        let offered = section.daily_image_unavailable();
        if offered {
            section.try_again();
        }
        offered
    })
}

/// `String nativeDailyImage(boolean on)`: Settings → Lock-screen image → "Daily lock-screen
/// image" was switched: the user's confirmation, before which the lock screen never changes
/// (WALL-02, WALL-12). Returns `null`, or a short message to show when it couldn't be done.
/// Does nothing while the device can't set the wallpaper (WALL-13).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeDailyImage(
    env: RawEnv,
    _views: JObject,
    on: JBoolean,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        let section = launcher.view().image_settings();
        let offered = section.daily_image() != DailyImage::Unavailable;
        if offered {
            section.daily_image_toggled(on != 0);
        }
        offered
    })
}

/// `String nativeImageUpdateNow()`: "Update now", or Resume while daily updates are paused,
/// was tapped (WALL-11, WALL-14). The update runs on the job's thread. Returns `null`, or a
/// short message to show when it couldn't start. Does nothing unless it is offered and not on
/// its way already.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageUpdateNow(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        let section = launcher.view().image_settings();
        let offered = section.update_now_offered() && !section.updating();
        if offered {
            section.update_now();
        }
        offered
    })
}

/// `String nativeResetLockScreen()`: "Reset lock screen to home wallpaper" was tapped
/// (WALL-12). Returns `null` once the lock screen shows the home wallpaper, or a short message
/// saying why it doesn't. Does nothing unless the daily image is off.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeResetLockScreen(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        let section = launcher.view().image_settings();
        let offered = section.off_actions_offered();
        if offered {
            section.reset_lock_screen();
        }
        offered
    })
}

/// `String nativeOpenWallpaperSettings()`: the shortcut to the system's wallpaper settings was
/// tapped (WALL-12). Returns `null`, or a short message saying how to get there when the
/// system has no such screen. Does nothing unless the daily image is off.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeOpenWallpaperSettings(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        let section = launcher.view().image_settings();
        let offered = section.off_actions_offered();
        if offered {
            section.open_wallpaper_settings();
        }
        offered
    })
}

/// `String nativeImageUnavailableReason()`: why the device can't set the lock-screen
/// wallpaper, shown below the disabled switch, or `null` while it can (WALL-13).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageUnavailableReason(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut reason = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let problem = contained(launcher, Feature::LockScreenImage, || {
                launcher.view().image_settings().unavailable_reason()
            });
            reason = message(env, problem)?;
            Ok(())
        })
    });
    reason
}

/// `String[] nativeImageDetails()`: what the image details screen shows, as of the last frame
/// (WALL-15, ADR 0031), mirrored in `ImageDetails.java`:
/// 1. the image's title, as plain text (SEC-02);
/// 2. its attribution, as the source provides it (LEGAL-03);
/// 3. its date in the device's language, or empty to leave it out (L10N-03);
/// 4. the feed region it is from, a BCP 47 tag such as `en-GB`, which the host names;
/// 5. the file that holds the image, relative to the folder `nativeStart` was given;
/// 6. the image's key, which changes only when the image does;
/// 7. "1" while More info is offered: the image has a link and a browser can open it;
/// 8. "1" while the image is pinned, so the screen offers Unpin (WALL-17).
///
/// Empty unless the frame's slot 135 says the screen shows.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageDetails(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut fields = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let content = contained(launcher, Feature::LockScreenImage, || {
                launcher
                    .shell()
                    .image_details_offered()
                    .then(|| launcher.view().image_details().content())
                    .flatten()
            });
            let texts: Vec<&str> = content.as_ref().map_or_else(Vec::new, |content| {
                vec![
                    content.title.as_str(),
                    content.attribution.as_str(),
                    content.date.as_str(),
                    content.region.as_str(),
                    content.image_path,
                    content.image_key.as_str(),
                    flag(content.more_info),
                    flag(content.pinned),
                ]
            });
            let array = env
                .new_string_array(texts.into_iter())
                .map_err(|error| format!("Couldn't pass the image details: {error}"))?;
            fields = array.into_raw();
            Ok(())
        })
    });
    fields
}

/// `String[] nativeImageStatus()`: the daily image's status line, in Settings and on the
/// details screen, as of the last frame (WALL-16, ADR 0031), mirrored in `ImageSettings.java`:
/// 1. when MeeGone last set an image on the lock screen, in the device's language, or empty
///    before the first;
/// 2. the last problem, as its code for `Problems.text`, or empty while nothing fails;
/// 3. how the checks are going: "retrying", "unavailable" after 3 days of failures (SRS 7.6),
///    or empty;
/// 4. "1" while the image is pinned, so daily updates wait: the line says so in place of the
///    checks, with Unpin (WALL-17).
///
/// Empty unless the frame's slot 136 says the status shows.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageStatus(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut fields = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let status = contained(launcher, Feature::LockScreenImage, || {
                launcher.view().image_settings().update_status()
            });
            let texts: Vec<&str> = status.as_ref().map_or_else(Vec::new, |status| {
                let (problem, kind) = match &status.checks {
                    CheckStatus::Fine => ("", ""),
                    CheckStatus::Retrying(problem) => (problem.code(), "retrying"),
                    CheckStatus::Unavailable(problem) => (problem.code(), "unavailable"),
                };
                vec![
                    status.updated.as_deref().unwrap_or(""),
                    problem,
                    kind,
                    flag(status.pinned),
                ]
            });
            let array = env
                .new_string_array(texts.into_iter())
                .map_err(|error| format!("Couldn't pass the image's status: {error}"))?;
            fields = array.into_raw();
            Ok(())
        })
    });
    fields
}

/// `String nativeImageMoreInfo()`: More info on the image details screen was tapped, so the
/// image's link opens in the browser (WALL-15, SEC-02). Returns `null`, or a short message to
/// show when it couldn't open. Does nothing while More info isn't offered, or while the
/// lock-screen image isn't working (ARCH-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageMoreInfo(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        launcher.shell().image_details_offered() && launcher.view().image_details().more_info()
    })
}

/// `void nativeImageDetailsSettings()`: Settings on the image details screen was tapped, so
/// Settings opens over it at its Lock-screen image group (WALL-15, ADR 0031).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeImageDetailsSettings(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        if launcher.shell().image_details_offered()
            && contained(launcher, Feature::LockScreenImage, || {
                launcher.view().image_details().open_settings()
            })
        {
            launcher.frame();
        }
    });
}

/// `String[] nativePastImages()`: what the past week's screen shows, as of the last frame
/// (WALL-17, ADR 0032), mirrored in `PastImages.java`. Two fields, then seven for each image,
/// today's first:
/// 1. "1" while the week is being read;
/// 2. the last problem browsing or pinning had, as its code for `Problems.text`, or empty;
///
/// and for each image:
/// 1. the feed's id, by which the host keeps its decoded preview;
/// 2. its title, as plain text (SEC-02);
/// 3. its attribution, as the source provides it (LEGAL-03);
/// 4. its date in the device's language, or empty to leave it out (L10N-03);
/// 5. "1" while it is the image the lock screen has;
/// 6. what it offers: "pin", "later" (Pin, not now), "pinning", "unpin", "unpinning" or
///    "not-offered" (LEGAL-04);
/// 7. "1" while it has a preview, which `nativePastImagePreview` gives.
///
/// Empty unless the frame's slot 138 says the screen shows.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativePastImages(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut fields = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let content = contained(launcher, Feature::LockScreenImage, || {
                launcher
                    .shell()
                    .past_images_offered()
                    .then(|| launcher.view().past_images().content())
                    .flatten()
            });
            let texts: Vec<&str> = content.as_ref().map_or_else(Vec::new, |content| {
                let mut texts = vec![
                    flag(content.loading),
                    content.problem.map_or("", Problem::code),
                ];
                for image in &content.images {
                    texts.extend([
                        image.id.as_str(),
                        image.title.as_str(),
                        image.attribution.as_str(),
                        image.date.as_str(),
                        flag(image.current),
                        match image.action {
                            PastAction::Pin => "pin",
                            PastAction::PinLater => "later",
                            PastAction::Pinning => "pinning",
                            PastAction::Unpin => "unpin",
                            PastAction::Unpinning => "unpinning",
                            PastAction::NotOffered => "not-offered",
                        },
                        flag(image.preview.is_some()),
                    ]);
                }
                texts
            });
            let array = env
                .new_string_array(texts.into_iter())
                .map_err(|error| format!("Couldn't pass the past week: {error}"))?;
            fields = array.into_raw();
            Ok(())
        })
    });
    fields
}

/// `byte[] nativePastImagePreview(int revision, int index)`: the preview of the image at
/// `index` of the past week's screen as read at `revision`, a JPEG checked to decode within
/// bounds (SEC-02, WALL-17), or `null` if it has none or the screen changed since.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativePastImagePreview(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut bytes = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let Ok(index) = usize::try_from(index) else {
                return Ok(());
            };
            // The revision travels as Java's `int`.
            let preview = contained(launcher, Feature::LockScreenImage, || {
                launcher
                    .shell()
                    .past_images_offered()
                    .then(|| {
                        launcher
                            .view()
                            .past_images()
                            .preview(revision as u32, index)
                    })
                    .flatten()
            });
            if let Some(preview) = preview {
                bytes = env
                    .new_bytes(preview.bytes())
                    .map_err(|error| format!("Couldn't pass the preview: {error}"))?
                    .into_raw();
            }
            Ok(())
        })
    });
    bytes
}

/// `String nativeSetupImageSwitch(boolean on)`: the switch of setup's lock-screen image step
/// was tapped. Nothing is saved, and nothing reaches the lock screen, until Continue (WALL-02).
/// Returns `null`, or a short message to show. Does nothing while the device can't set the
/// wallpaper (WALL-13).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSetupImageSwitch(
    env: RawEnv,
    _views: JObject,
    on: JBoolean,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        launcher.view().image_setup().switched(on != 0)
    })
}

/// `String[] nativeSetupImage()`: what setup's lock-screen image step shows besides its switch
/// and Region, as of the last frame (ONB-01), mirrored in `SetupTrack.java`:
/// 1. today's title, or empty before it is read or while offline;
/// 2. its attribution, as the source gives it (LEGAL-03);
/// 3. "1" while it has a preview, read with `nativeSetupImagePreview`;
/// 4. "1" while today's image is being read;
/// 5. the time over the preview, as on a lock screen, which moves on each minute (ADR 0045).
///
/// Empty unless the frame's slot 153 says the step shows.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSetupImage(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut fields = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let content = contained(launcher, Feature::LockScreenImage, || {
                launcher.view().image_setup().content()
            });
            let texts: Vec<&str> = content.as_ref().map_or_else(Vec::new, |content| {
                let today = content.today.as_ref();
                vec![
                    today.map_or("", |today| today.title.as_str()),
                    today.map_or("", |today| today.attribution.as_str()),
                    flag(today.is_some_and(|today| today.preview.is_some())),
                    flag(content.loading),
                    content.clock.as_str(),
                ]
            });
            let array = env
                .new_string_array(texts.into_iter())
                .map_err(|error| format!("Couldn't pass setup's image: {error}"))?;
            fields = array.into_raw();
            Ok(())
        })
    });
    fields
}

/// `byte[] nativeSetupImagePreview(int revision)`: the preview of today's image on setup's
/// lock-screen image step as read at `revision`, a JPEG checked to decode within bounds
/// (SEC-02, ONB-01), or `null` if it has none or the step changed since.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSetupImagePreview(
    env: RawEnv,
    _views: JObject,
    revision: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut bytes = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            // The revision travels as Java's `int`.
            let preview = contained(launcher, Feature::LockScreenImage, || {
                launcher.view().image_setup().preview(revision as u32)
            });
            if let Some(preview) = preview {
                bytes = env
                    .new_bytes(preview.bytes())
                    .map_err(|error| format!("Couldn't pass the preview: {error}"))?
                    .into_raw();
            }
            Ok(())
        })
    });
    bytes
}

/// `String nativePinImage(int revision, int index)`: Pin was tapped on the image at `index` of
/// the past week's screen as read at `revision`, so it is pinned on the job's thread (WALL-17).
/// Returns `null`, or a short message to show. Does nothing if the screen changed since, or
/// the image may not be pinned now.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativePinImage(
    env: RawEnv,
    _views: JObject,
    revision: i32,
    index: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        launcher.shell().past_images_offered()
            && launcher.view().past_images().pin(revision as u32, index)
    })
}

/// `String nativeUnpinImage()`: Unpin was tapped, on the past week's screen, the details
/// screen or in Settings: today's image comes back and daily updates resume. It is "Update
/// now" (WALL-11, WALL-17). Returns `null`, or a short message to show.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeUnpinImage(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| launcher.view().past_images().unpin())
}

/// `String nativePastImagesTryAgain()`: Try again was tapped on the past week's screen, after a
/// problem, so the week is read again (WALL-17). Returns `null`, or a short message to show.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativePastImagesTryAgain(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_image_message(env, |launcher| launcher.view().past_images().try_again())
}

/// `void nativeOpenPastImages()`: "Past week" on the details screen, or "Choose from the past
/// week" in Settings, was tapped, so the past week's images open over it (WALL-17).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeOpenPastImages(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        if contained(launcher, Feature::LockScreenImage, || {
            launcher.view().image_settings().past_images()
        }) {
            launcher.frame();
        }
    });
}

/// "1" for a flag that is set, or empty, as the host reads flags among text fields.
fn flag(on: bool) -> &'static str {
    if on { "1" } else { "" }
}

/// Asks something of the lock-screen image with `step`, applies it, and returns its `problem`
/// as a message for the host to show, or `null`. Does nothing while it isn't working (ARCH-09).
fn with_image_message(env: Env, step: impl FnOnce(&Launcher) -> bool) -> JObject {
    with_feature_message(env, Feature::LockScreenImage, step, |launcher| {
        launcher.shell().lockimage().state().problem
    })
}

/// `void nativeFrame(long frameTimeNanos)`: the display is about to draw a frame (ANIM-04).
/// It only advances the motion: `HomeViews.apply` reads the frame straight after, with
/// `nativeRead`, which builds it, so each vsync builds the frame once (PERF-03, ADR 0034).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeFrame(
    env: RawEnv,
    _views: JObject,
    frame_time_nanos: i64,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Frame(uptime(frame_time_nanos)));
    });
}

/// `boolean nativeIdle()`: nothing moves on the home views and the main thread has nothing else
/// to do. The view that came into sight is read again now, as reading it while the row moved
/// would cost a frame its deadline (PERF-03, ADR 0041). Returns whether it was read, or a
/// feature failed in one of the host's readers since the last frame, so it is drawn as failed
/// (ADR 0043).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeIdle(
    env: RawEnv,
    _views: JObject,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut read = false;
    with_launcher(env, |launcher| {
        if launcher.shell().rereads() {
            launcher.dispatch(ShellIntent::Idle);
            read = !launcher.shell().rereads();
            launcher.frame();
        }
        read |= launcher.needs_redraw();
    });
    JBoolean::from(read)
}

/// `void nativeFeatureFailed(int feature)`: the host caught a bug in the feature at
/// `feature`'s index, 0 Applications, 1 Events, 2 Recent, 3 the lock-screen image, 4 Settings,
/// and stopped drawing its views. The feature stops as if its own code had panicked, and what
/// it covered closes (ARCH-09, ADR 0043). Other numbers do nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeFeatureFailed(
    env: RawEnv,
    _views: JObject,
    feature: i32,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let Some(feature) = usize::try_from(feature).ok().and_then(Feature::from_index) else {
        return;
    };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Failed(feature));
        launcher.frame();
    });
}

/// `void DebugHooks.nativeArmFault(String fault)`: makes a part of MeeGone fail once, as a bug
/// would, for `tools/fault-check.sh` (ADR 0043). `applications-rust`, `events-rust`,
/// `recent-rust`, `image-rust` and `settings-rust` fail the part's next step in Rust, and
/// `events-reader` and the like the next thing the host reads of it. Other names do nothing.
/// Only in the debug build, whose Rust app has the `faults` feature; the release build has no
/// such method (SEC-06).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[cfg(feature = "faults")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_DebugHooks_nativeArmFault(
    env: RawEnv,
    _class: JObject,
    fault: JObject,
) {
    // SAFETY: the JVM passes this thread's environment and a live local reference to a
    // `String`, used only during this call.
    let (env, fault) = unsafe { (Env::from_raw(env), LocalRef::from_raw(fault)) };
    guarded(env, || {
        let fault = env
            .string(&fault)
            .map_err(|error| format!("Couldn't read the fault: {error}"))?;
        let (part, place) = fault.split_once('-').unwrap_or_default();
        let feature = match part {
            "applications" => Feature::Applications,
            "events" => Feature::Events,
            "recent" => Feature::Recent,
            "image" => Feature::LockScreenImage,
            "settings" => Feature::Settings,
            _ => return Ok(()),
        };
        // The holder's type, which `Store` fails, or the host's reader, which `contained` does.
        let holder = match feature {
            Feature::Applications => "AppsHolder",
            Feature::Events => "EventsHolder",
            Feature::Recent => "RecentHolder",
            Feature::LockScreenImage => "LockImageHolder",
            Feature::Settings => "SettingsHolder",
        };
        match place {
            "rust" => meegone_core_state::faults::arm(holder),
            "reader" => meegone_core_state::faults::arm(&format!("{feature:?}Reader")),
            _ => {}
        }
        Ok(())
    });
}

/// `boolean nativeShow(boolean next)`: shows the next or previous view without a gesture, for
/// screen readers (A11Y-05). Returns false if there is none, past an end with wrap-around off.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeShow(
    env: RawEnv,
    _views: JObject,
    next: JBoolean,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let direction = if next != 0 {
        Direction::Next
    } else {
        Direction::Previous
    };
    let mut moved = false;
    with_launcher(env, |launcher| {
        let before = launcher.shell().state().current;
        launcher.dispatch(ShellIntent::Swipe(direction));
        launcher.frame();
        moved = launcher.shell().state().current != before;
    });
    JBoolean::from(moved)
}

/// The surface a grid native names: 0 the Applications grid, 1 the open folder's panel
/// (ADR 0015).
fn surface(code: i32) -> Option<Surface> {
    match code {
        0 => Some(Surface::Grid),
        1 => Some(Surface::Folder),
        2 => Some(Surface::Search),
        _ => None,
    }
}

/// `String[] nativeAppsCells(int surface)`: the cells of the Applications grid or the open
/// folder, in order, as of the last frame, each in the fields of [`cell_fields`] (APPS-01,
/// FOLD-04).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppsCells(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let Some(surface) = surface(surface_code) else {
        return std::ptr::null_mut();
    };
    let mut cells = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let fields: Vec<String> = launcher
                .view()
                .apps()
                .cells(surface)
                .flat_map(cell_fields)
                .collect();
            let array = env
                .new_string_array(fields.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass the apps: {error}"))?;
            cells = array.into_raw();
            Ok(())
        })
    });
    cells
}

/// The fields of one cell in `nativeAppsCells`, mirrored in `AppsGrid.java`:
/// 1. its label, or a folder's name, `""` until the user names it (FOLD-03);
/// 2. to 4. the package, activity and profile serial number of the app it launches, empty for
///    a folder;
/// 5. its flags: 1 an app, 2 available (APPS-09), 4 in a work profile (APPS-20), 8 new
///    (APPS-07), 16 the user can uninstall it, so it has a ✕ in edit mode (APPS-12), 32 a
///    folder;
/// 6. its place in the cells the grid last read, or -1 if it joined since (ANIM-21);
/// 7. how many apps a folder holds, or 0;
/// 8. a folder's first apps, which its icon previews (FOLD-02): each as profile, package and
///    activity separated by `/`, the apps separated by line breaks;
/// 9. a folder's apps' shared category, or an app's, in Android's numbers, -1 for none: a folder
///    the user hasn't named is named after it (FOLD-07).
fn cell_fields(cell: Cell<'_>) -> [String; 9] {
    let folder = cell.app.is_none();
    let flags = u8::from(cell.app.is_some())
        | u8::from(cell.available) << 1
        | u8::from(cell.work) << 2
        | u8::from(cell.new) << 3
        | u8::from(cell.uninstallable) << 4
        | u8::from(folder) << 5;
    let from = cell
        .from
        .and_then(|from| i32::try_from(from).ok())
        .unwrap_or(-1);
    let (package, activity, profile) = match cell.app {
        Some(app) => (
            app.package.clone(),
            app.activity.clone(),
            app.profile.0.to_string(),
        ),
        None => Default::default(),
    };
    let preview: Vec<String> = cell
        .apps
        .iter()
        .take(PREVIEW_APPS)
        .map(|app| {
            format!(
                "{}/{}/{}",
                app.id.profile.0, app.id.package, app.id.activity
            )
        })
        .collect();
    [
        cell.label.to_owned(),
        package,
        activity,
        profile,
        flags.to_string(),
        from.to_string(),
        cell.apps.len().to_string(),
        preview.join("\n"),
        cell.category.android().to_string(),
    ]
}

/// `void nativeAppsLayout(int surface, float density, int[] layout, int[] grid)`: the
/// Applications grid, the open folder's or search's results were laid out (APPS-02, APPS-16,
/// ADR 0014 to ADR 0016). `layout` holds, in px:
/// 0. the cells' width inside the margins;
/// 1. the row height;
/// 2. and 3. the room above and below the cells, inside the grid: the safe area;
/// 4. the grid's height on screen;
/// 5. where the cells start, from the home views' left;
/// 6. where the grid's top is, from the home views' top;
/// 7. and 8. each icon's size, and how far below its cell's top it starts;
/// 9. to 12. for a folder, its panel's left, top, right and bottom on screen; for the results,
///    the search field's band's (ANIM-16).
///
/// Fills `grid` with the columns and rows the grid now has, so it lays them out in the same
/// pass.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppsLayout(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
    density: f32,
    layout: JObject,
    grid: JObject,
) {
    // SAFETY: the JVM passes this thread's environment and live local references to two
    // `int[]`s, used only during this call.
    let (env, layout, grid) = unsafe {
        (
            Env::from_raw(env),
            LocalRef::from_raw(layout),
            LocalRef::from_raw(grid),
        )
    };
    let Some(surface) = surface(surface_code) else {
        return;
    };
    guarded(env, || {
        let values = env
            .int_array(&layout)
            .map_err(|error| format!("Couldn't read the layout: {error}"))?;
        let value = |slot: usize| values.get(slot).map_or(0.0, |&value| f64::from(value));
        let laid_out = GridLayout {
            width_px: value(0),
            row_height_px: value(1),
            density: f64::from(density),
            top_px: value(2),
            bottom_px: value(3),
            height_px: value(4),
            left_px: value(5),
            view_top_px: value(6),
            icon_px: value(7),
            icon_top_px: value(8),
        };
        let panel = Bounds {
            left: value(9),
            top: value(10),
            right: value(11),
            bottom: value(12),
        };
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            let apps = launcher.view().apps();
            match surface {
                Surface::Grid => apps.grid_laid_out(laid_out),
                Surface::Folder => apps.folder_laid_out(laid_out, panel),
                Surface::Search => apps.search_laid_out(laid_out, panel),
            }
            let apps = launcher.frame().apps;
            let (columns, rows) = match surface {
                Surface::Grid => (i32::from(apps.columns), i32::from(apps.rows)),
                Surface::Folder => (FOLDER_COLUMNS as i32, i32::from(apps.folder.rows)),
                Surface::Search => (laid_out.columns() as i32, i32::from(apps.results.rows)),
            };
            env.set_int_array(&grid, &[columns, rows])
                .map_err(|error| format!("Couldn't pass the grid: {error}"))
        })
    });
}

/// `void nativeAppsScrolled(int surface, int px)`: the user scrolled the Applications grid, or
/// the open folder's, this far from its top (HOME-07, REL-05).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppsScrolled(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
    px: i32,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let Some(surface) = surface(surface_code) else {
        return;
    };
    with_launcher(env, |launcher| {
        launcher.view().apps().scrolled(surface, f64::from(px));
        launcher.frame();
    });
}

/// `void nativeAppPressed(int surface, int index, long timeNanos)`: a finger went down on cell
/// `index` of the grid or the open folder, so its icon shrinks (ANIM-10).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppPressed(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
    index: i32,
    time_nanos: i64,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let (Some(surface), Ok(item)) = (surface(surface_code), usize::try_from(index)) else {
        return;
    };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Press {
            surface,
            item,
            at: uptime(time_nanos),
        });
        launcher.frame();
    });
}

/// `void nativeAppReleased(long timeNanos)`: the finger lifted or left the pressed cell, which
/// springs back (ANIM-10).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppReleased(
    env: RawEnv,
    _grid: JObject,
    time_nanos: i64,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.dispatch(ShellIntent::Release(uptime(time_nanos)));
        launcher.frame();
    });
}

/// `boolean nativeAppLongPressed(int surface, int revision, int index)`: the finger that is down
/// has stayed on cell `index` of the cells at `revision`, in the grid or the open folder, for the
/// platform's long-press time (APPS-11, ADR 0015). Returns whether the long-press was taken: the
/// app's or folder's menu opened, and the rest of the gesture is the shell's, so lifting the
/// finger taps nothing. Cells that changed since the host drew them take nothing.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppLongPressed(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
    revision: i32,
    index: i32,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut taken = false;
    with_launcher(env, |launcher| {
        if let Some((surface, key)) = key_at(launcher, surface_code, revision, index) {
            launcher.dispatch(ShellIntent::LongPressCell { surface, key });
            launcher.frame();
            taken = launcher.shell().state().carousel.held;
        }
    });
    JBoolean::from(taken)
}

/// `boolean nativeAppMenuRequested(int surface, int revision, int index)`: opens the menu of
/// cell `index` of the cells at `revision` without a gesture, for screen readers (A11Y-05).
/// Returns whether it opened.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppMenuRequested(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
    revision: i32,
    index: i32,
) -> JBoolean {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut opened = false;
    with_launcher(env, |launcher| {
        if let Some((_, key)) = key_at(launcher, surface_code, revision, index) {
            launcher.dispatch(ShellIntent::OpenCellMenu(key));
            launcher.frame();
            opened = launcher.shell().state().app_menu_open;
        }
    });
    JBoolean::from(opened)
}

/// `String nativeAppBadgeTapped(int surface, int revision, int index)`: the ✕ of cell `index`
/// of the cells at `revision` was tapped, in edit mode (APPS-13). The system asks the user to
/// confirm the uninstall; MeeGone never uninstalls anything itself. Returns `null`, or a short
/// message to show when the system refused.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppBadgeTapped(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
    revision: i32,
    index: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let (Some(surface), Ok(index)) = (surface(surface_code), usize::try_from(index)) else {
        return std::ptr::null_mut();
    };
    let mut message = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            // The revision travels as Java's `int`.
            let apps = launcher.view().apps();
            if !apps.badge_tapped(surface, revision as u32, index) {
                return Ok(());
            }
            launcher.frame();
            message = problem(env, launcher)?;
            Ok(())
        })
    });
    message
}

/// `int nativeAppMoved(int surface, int revision, int index, int to)`: a screen reader moved
/// cell `index` of the cells at `revision` to place `to`, in the grid or within the open
/// folder, in edit mode (A11Y-05). Returns the place its cell is at now, or -1 if nothing moved.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppMoved(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
    revision: i32,
    index: i32,
    to: i32,
) -> i32 {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let (Ok(cell), Ok(to)) = (usize::try_from(index), usize::try_from(to)) else {
        return -1;
    };
    let mut place = -1;
    with_launcher(env, |launcher| {
        let Some((surface, key)) = key_at(launcher, surface_code, revision, index) else {
            return;
        };
        // The revision travels as Java's `int`.
        if launcher
            .view()
            .apps()
            .moved(surface, revision as u32, cell, to)
        {
            launcher.frame();
            place = place_now(launcher, surface, &key);
        }
    });
    place
}

/// `int nativeAppGrouped(int revision, int index)`: a screen reader put the app of grid cell
/// `index` of the cells at `revision` into a folder with the cell after it, in edit mode: "Make
/// folder with…" or "Move into…" (A11Y-05). Returns the place in the grid of the folder it is in
/// now, or -1 if nothing happened.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppGrouped(
    env: RawEnv,
    _grid: JObject,
    revision: i32,
    index: i32,
) -> i32 {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let Ok(cell) = usize::try_from(index) else {
        return -1;
    };
    let mut place = -1;
    with_launcher(env, |launcher| {
        let Some((_, CellKey::App(app))) = key_at(launcher, 0, revision, index) else {
            return;
        };
        // The revision travels as Java's `int`.
        if launcher.view().apps().grouped(revision as u32, cell) {
            launcher.frame();
            let apps = launcher.shell().apps().state();
            place = apps
                .items
                .iter()
                .position(|item| match item {
                    meegone_shell_state::GridItem::Folder { apps, .. } => {
                        apps.iter().any(|shown| shown.id == app)
                    }
                    meegone_shell_state::GridItem::App { .. } => false,
                })
                .and_then(|place| i32::try_from(place).ok())
                .unwrap_or(-1);
        }
    });
    place
}

/// `int nativeAppMovedOut(int revision, int index)`: a screen reader took the app of the open
/// folder's cell `index` of the cells at `revision` out of the folder, in edit mode: "Move out
/// of folder" (A11Y-05). Returns its place in the grid now, or -1 if nothing moved.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppMovedOut(
    env: RawEnv,
    _grid: JObject,
    revision: i32,
    index: i32,
) -> i32 {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let Ok(cell) = usize::try_from(index) else {
        return -1;
    };
    let mut place = -1;
    with_launcher(env, |launcher| {
        let Some((_, key)) = key_at(launcher, 1, revision, index) else {
            return;
        };
        // The revision travels as Java's `int`.
        if launcher.view().apps().moved_out(revision as u32, cell) {
            launcher.frame();
            place = place_now(launcher, Surface::Grid, &key);
        }
    });
    place
}

/// `void nativeEditDone()`: Done was tapped, so edit mode ends (APPS-12).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeEditDone(
    env: RawEnv,
    _grid: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.view().apps().done();
        launcher.frame();
    });
}

/// `void nativeCloseFolder()`: a tap outside the open folder closes it (FOLD-04).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeCloseFolder(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.view().apps().close_folder();
        launcher.frame();
    });
}

/// `void nativeRenameRequested(int folder)`: the user tapped the open folder's name, so the host
/// asks for a new one (FOLD-03).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRenameRequested(
    env: RawEnv,
    _views: JObject,
    folder: i32,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        // The id travels as Java's `int`.
        launcher
            .view()
            .apps()
            .rename_requested(FolderId(folder as u32));
        launcher.frame();
    });
}

/// `void nativeFolderRenamed(int folder, String name)`: the user named `folder` `name`
/// (FOLD-03).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeFolderRenamed(
    env: RawEnv,
    _views: JObject,
    folder: i32,
    name: JObject,
) {
    // SAFETY: the JVM passes this thread's environment and a live local reference to a
    // `String`, used only during this call.
    let (env, name) = unsafe { (Env::from_raw(env), LocalRef::from_raw(name)) };
    guarded(env, || {
        let name = env
            .string(&name)
            .map_err(|error| format!("Couldn't read the name: {error}"))?;
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            // The id travels as Java's `int`.
            launcher
                .view()
                .apps()
                .folder_renamed(FolderId(folder as u32), name);
            launcher.frame();
            Ok(())
        })
    });
}

/// `void nativeAppsSort()`: the user confirmed edit mode's Sort A–Z (APPS-14).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAppsSort(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.view().apps().sort();
        launcher.frame();
    });
}

/// `void nativeAppsUndoSort()`: Undo, on the message after Sort A–Z (APPS-14).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAppsUndoSort(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.view().apps().undo_sort();
        launcher.frame();
    });
}

/// `void nativeAppsSortUndoGone()`: the message offering Undo went, so the sort stays
/// (APPS-14).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAppsSortUndoGone(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.view().apps().sort_undo_gone();
        launcher.frame();
    });
}

/// `String[] nativeAppsNotice()`: Applications' last brief message as of the last frame, in the
/// fields of [`notice_fields`], or empty for none (ADR 0047).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeAppsNotice(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut notice = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            let fields = launcher
                .view()
                .apps()
                .notice()
                .map(notice_fields)
                .unwrap_or_default();
            let array = env
                .new_string_array(fields.iter().map(String::as_str))
                .map_err(|error| format!("Couldn't pass the message: {error}"))?;
            notice = array.into_raw();
            Ok(())
        })
    });
    notice
}

/// The fields of Applications' brief message in `nativeAppsNotice`, mirrored in
/// `HomeViews.java`: its kind, 0 sorted A–Z with Undo (APPS-14), 1 in A–Z order already, 2 an
/// app moved to the grid's end (ADR 0047); then the app's label for the last, or nothing. The
/// words are in Android's string resources (L10N-01).
fn notice_fields(notice: &AppsNotice) -> Vec<String> {
    let (kind, label) = match notice {
        AppsNotice::Sorted => (0, ""),
        AppsNotice::AlreadySorted => (1, ""),
        AppsNotice::MovedToEnd { label } => (2, label.as_str()),
    };
    vec![kind.to_string(), label.to_owned()]
}

/// `void nativeOpenSearch()`: a screen reader's "Search apps" opens search without a pull
/// (SRCH-01, A11Y-05).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeOpenSearch(
    env: RawEnv,
    _views: JObject,
) {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_launcher(env, |launcher| {
        launcher.view().apps().open_search();
        launcher.frame();
    });
}

/// `void nativeSearchChanged(String query)`: the user typed, and the field now says `query`
/// (SRCH-02).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSearchChanged(
    env: RawEnv,
    _views: JObject,
    query: JObject,
) {
    // SAFETY: the JVM passes this thread's environment and a live local reference to a
    // `String`, used only during this call.
    let (env, query) = unsafe { (Env::from_raw(env), LocalRef::from_raw(query)) };
    guarded(env, || {
        let query = env
            .string(&query)
            .map_err(|error| format!("Couldn't read the query: {error}"))?;
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            launcher.view().apps().search_changed(query);
            launcher.frame();
            Ok(())
        })
    });
}

/// `String nativeSearchSubmitted(int left, int top, int right, int bottom)`: the keyboard's
/// action key. The first result launches at once, its window growing from its icon at that
/// rect on the screen, or empty for none (SRCH-03, ANIM-08, PERF-06); with no results, the web
/// is searched if that is offered (SRCH-05). Returns `null`, or a short message to show when
/// the system couldn't do it.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSearchSubmitted(
    env: RawEnv,
    _views: JObject,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let from = Rect {
        left,
        top,
        right,
        bottom,
    };
    with_message(env, |launcher| {
        launcher
            .view()
            .apps()
            .search_submitted(Some(from).filter(|from| !from.is_empty()));
    })
}

/// `String nativeSearchWeb()`: "Search the web for '…'" (SRCH-05). Returns `null`, or a short
/// message to show when nothing could search.
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSearchWeb(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    with_message(env, |launcher| launcher.view().apps().search_web())
}

/// `String nativeSearchQuery()`: what the search field says while search is open, or `null`.
/// The host asks only when it shows the field again, such as after a new density or language
/// recreated it. A theme change keeps the field as it is (THEME-06, ADR 0033).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeSearchQuery(
    env: RawEnv,
    _views: JObject,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let mut query = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow(|launcher| {
            let launcher = launcher.as_ref().ok_or("MeeGone hasn't started")?;
            if let Some(text) = launcher.view().apps().query() {
                query = env
                    .new_string(text)
                    .map(|text| text.into_raw())
                    .map_err(|error| format!("Couldn't pass the query: {error}"))?;
            }
            Ok(())
        })
    });
    query
}

/// Asks something of the views with `step`, applies it, and returns Applications' `problem`
/// as a message for the host to show, or `null`.
fn with_message(env: Env, step: impl FnOnce(&Launcher)) -> JObject {
    let mut message = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            step(launcher);
            launcher.frame();
            message = problem(env, launcher)?;
            Ok(())
        })
    });
    message
}

/// What cell `index` of the cells at `revision`, on the surface `surface_code` names, shows, if
/// it is still that cell's.
fn key_at(
    launcher: &Launcher,
    surface_code: i32,
    revision: i32,
    index: i32,
) -> Option<(Surface, CellKey)> {
    let surface = surface(surface_code)?;
    let index = usize::try_from(index).ok()?;
    // The revision travels as Java's `int`.
    let key = launcher
        .view()
        .apps()
        .key_at(surface, revision as u32, index)?;
    Some((surface, key))
}

/// Where `key`'s cell is on `surface` now, or -1.
fn place_now(launcher: &Launcher, surface: Surface, key: &CellKey) -> i32 {
    launcher
        .shell()
        .apps()
        .state()
        .place_of(surface, key)
        .and_then(|place| i32::try_from(place).ok())
        .unwrap_or(-1)
}

/// `String nativeAppTapped(int surface, int revision, int index, int left, int top, int right,
/// int bottom)`: cell `index` of the cells at `revision`, in the grid or the open folder, was
/// tapped, and its icon is at that rect on the screen. An app launches at once (APPS-10,
/// ANIM-08, PERF-06); a folder opens (FOLD-04). Returns `null`, or a short message to show when
/// the system couldn't start the app and gave no explanation of its own (APPS-09).
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)] // The JNI calling convention.
pub unsafe extern "system" fn Java_io_github_twonet_meegone_AppsGrid_nativeAppTapped(
    env: RawEnv,
    _grid: JObject,
    surface_code: i32,
    revision: i32,
    index: i32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> JObject {
    // SAFETY: the JVM passes this thread's environment.
    let env = unsafe { Env::from_raw(env) };
    let (Some(surface), Ok(index)) = (surface(surface_code), usize::try_from(index)) else {
        return std::ptr::null_mut();
    };
    let from = Rect {
        left,
        top,
        right,
        bottom,
    };
    let mut message = std::ptr::null_mut();
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            // The revision travels as Java's `int`.
            let apps = launcher.view().apps();
            if !apps.cell_tapped(surface, revision as u32, index, from) {
                return Ok(());
            }
            launcher.frame();
            message = problem(env, launcher)?;
            Ok(())
        })
    });
    message
}

/// `void nativeRead(int[] frame)`: fills `frame` with what to draw now, in the slots of
/// [`frame_slots`].
///
/// # Safety
///
/// Called only by the JVM, with the arguments of that native method.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_twonet_meegone_HomeViews_nativeRead(
    env: RawEnv,
    _views: JObject,
    frame: JObject,
) {
    // SAFETY: the JVM passes this thread's environment and a live local reference to an
    // `int[]`, used only during this call.
    let (env, frame) = unsafe { (Env::from_raw(env), LocalRef::from_raw(frame)) };
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| {
            let launcher = launcher.as_mut().ok_or("MeeGone hasn't started")?;
            env.set_int_array(&frame, &frame_slots(&launcher.frame()))
                .map_err(|error| format!("Couldn't pass the frame: {error}"))
        })
    });
}

/// How many slots the frame has.
const FRAME_SLOTS: usize = 196;
/// The first of the slots ADR 0045 adds: its colours, the indicator's bars and what comes and
/// goes over the home views.
const PALETTE_SLOTS: usize = 157;
/// The first of Recent's close-mode slots.
const CLOSE_SLOTS: usize = 104;

/// A `HomeFrame` as the `int[]` that `HomeViews.java` reads, slot by slot:
///
/// | Slot | Holds |
/// |---|---|
/// | 0–2 | Events', Applications' and Recent's offset from where it fills the screen, in px |
/// | 3 | The view indicator's opacity, 0 to 255 |
/// | 4 | The indicator's highlighted segment, 0 to 2 |
/// | 5 | The current view, 0 to 2 |
/// | 6 | 1 while something moves, so another frame is needed; otherwise 0 |
/// | 7–9 | The background, foreground and dim colours, as opaque ARGB |
/// | 10 | The home content's scale in ten-thousandths, 10 000 at rest (ANIM-09) |
/// | 11 | The home content's opacity, 0 to 255 (ANIM-09) |
/// | 12 | The home menu's items, as bits 1 << [`MenuItem::index`]; 0 while it is closed (HOME-10) |
/// | 13 | 1 when the current view offers the home menu and nothing covers it (A11Y-05) |
/// | 14–15 | Where the home menu opens, in px from the top left, or -1 to centre it |
/// | 16 | The surface colour of menus, folders and Settings, as opaque ARGB |
/// | 17 | Settings: 0 closed, 1 open, 2 open at its Lock-screen image group |
/// | 18 | Applications' cells revision: when it changes, `AppsGrid` reads its cells again |
/// | 19 | How far Applications is scrolled, in px (HOME-07, REL-05) |
/// | 20 | Applications' columns (APPS-02) |
/// | 21 | Applications' rows, the last one empty (HOME-14) |
/// | 22 | The pressed cell, on slot 55's surface, or -1 (ANIM-10) |
/// | 23 | The pressed cell's icon scale in ten-thousandths, 10 000 at rest (ANIM-10) |
/// | 24–25 | The scale and opacity of cells that just joined, in ten-thousandths (ANIM-21) |
/// | 26–27 | The scale and opacity of cells that left, in ten-thousandths (ANIM-21) |
/// | 28 | How far the other cells have come from where they were drawn, in ten-thousandths |
/// | 29 | The accent colour, as opaque ARGB: the new-app dot (APPS-07) and Done |
/// | 30 | The cell a menu is open at, on slot 71's surface, or -1: centred, or -2 while it is closed (APPS-11) |
/// | 31 | The menu's revision: when it changes, `HomeViews` reads its items again |
/// | 32 | The dragged icon's cell, on slot 52's surface, which is a gap, or -1 |
/// | 33–34 | Where the dragged icon's centre is on screen, in px |
/// | 35 | The dragged icon's scale in ten-thousandths of an icon (ANIM-13, ANIM-14) |
/// | 36 | 1 while edit mode is on (APPS-12); otherwise 0 |
/// | 37 | Every cell's scale in ten-thousandths: 10 000, or 9 200 in edit mode (ANIM-12) |
/// | 38 | How far into edit mode the cells are, 0 to 10 000: Done's opacity |
/// | 39 | The grid's first visible row, which slot 40 is for |
/// | 40–51 | The ✕ scale of each visible row from slot 39's, in ten-thousandths; rows further down take slot 51's (ANIM-12) |
/// | 52 | The dragged icon's surface: 0 the grid, 1 the open folder |
/// | 53 | The dragged icon's opacity, 0 to 255 |
/// | 54 | 1 while an icon is dragged, settling or going into a folder, so the host draws it; otherwise 0 |
/// | 55 | The pressed cell's surface: 0 the grid, 1 the open folder, 2 search's results |
/// | 56 | The grid cell a dragged app is held over, or -1 (ANIM-14) |
/// | 57 | Its icon's scale in ten-thousandths |
/// | 58 | The grid cell of a folder taking in a dropped app, or -1 (ANIM-14) |
/// | 59 | The preview slot the app goes into, which stays empty until it lands, or -1 |
/// | 60 | 1 if the folder was just made, so its first app shrinks into slot 0 too |
/// | 61 | How far the app has gone into the folder, 0 to 10 000 |
/// | 62 | The open or closing folder's id, or -1 (FOLD-04) |
/// | 63 | 1 while it is open, 0 while it closes: only then does its panel take touches |
/// | 64 | Its grid cell, which the panel grows from and shrinks into, or -1 (ANIM-15) |
/// | 65 | How far the panel has grown from it, 0 to 10 000 |
/// | 66 | The open folder's cells revision: when it changes, its grid reads its cells again |
/// | 67 | How far the open folder's grid is scrolled, in px |
/// | 68 | The open folder's rows |
/// | 69 | The folder being renamed, or -1 (FOLD-03) |
/// | 70 | Its grid cell, whose name the dialog starts with, or -1 |
/// | 71 | The menu's surface: 0 the grid, 1 the open folder |
/// | 72 | The opacity of the black scrim behind an open folder, 0 to 255 |
/// | 73 | Search, as bits: 1 open, so the field has the keyboard (SRCH-01); 2 its results show instead of the grid (SRCH-02); 4 nothing matches; 8 a web search is offered (SRCH-05); 16 a finger pulls the field; 32 Applications offers search to screen readers (A11Y-05) |
/// | 74 | How much of the search field's band shows, in px (ANIM-16) |
/// | 75 | Search's results revision: when it changes, the results grid reads its cells again |
/// | 76 | How far the results grid is scrolled, in px |
/// | 77 | The results grid's rows |
/// | 78 | 1 while Settings offers Hidden apps, which Applications must be working for (APPS-19, ARCH-09); otherwise 0 |
/// | 79 | Hidden apps' revision: when it changes, Settings reads the list again with `nativeHiddenApps` |
/// | 80 | 1 while Events works, so its header is drawn (EVT-01, ARCH-09); otherwise 0 |
/// | 81 | The Events header's revision: when it changes, the header is read again with `nativeEventsHeader` |
/// | 82 | What shows below the Events header: 0 nothing, while Events isn't working (ARCH-09); 1 the notification-access card (EVT-03); 2 "No new events" (EVT-11); 3 the app groups (EVT-04) |
/// | 83 | The Events list's revision: when it changes, the groups are read again with `nativeEventsList` |
/// | 84 | How far the Events list has come in showing groups that came and went, 0 to 10 000 (ANIM-20) |
/// | 85 | The divider colour of hairlines, as opaque ARGB |
/// | 86 | 1 while the Events section header offers Clear (EVT-07); otherwise 0 |
/// | 87 | The notification menu's items, as bits 1 << [`notification_menu_bit`]: 1 Dismiss, 2 Notification settings; 0 while it is closed (EVT-08) |
/// | 88 | The Events row it opens at, in the rows last read, or -1 to centre it |
/// | 89 | 1 while the image-of-the-day card shows below the notifications (EVT-12); otherwise 0: the daily image is off or has no image yet, the card is hidden, or the lock-screen image isn't working (ARCH-09) |
/// | 90 | The card's revision: when it changes, the card is read again with `nativeImageCard` |
/// | 91 | How far the card's new thumbnail has faded in, 0 to 10 000 (ANIM-22) |
/// | 92 | 1 while the image details screen covers the home views (WALL-15); otherwise 0 |
/// | 93 | Settings → "Show card in Events": 1 on, 0 off, or -1 while the lock-screen image isn't working, so it isn't offered (EVT-12, ARCH-09) |
/// | 94 | What Recent shows below its title: 0 nothing, while Recent isn't working (ARCH-09); 1 the usage-access card (REC-02); 2 "No recent apps" (REC-10); 3 the cards (REC-03) |
/// | 95 | Recent's revision: when it changes, the cards are read again with `nativeRecentCards` |
/// | 96 | How many cards each of Recent's rows holds (REC-05) |
/// | 97 | Recent's cards' scale in ten-thousandths while two fingers pinch them; 10 000 otherwise (ANIM-17) |
/// | 98–99 | Where the fingers first met, in px from the home views' top left: the cards scale about it |
/// | 100 | Changes each time Recent's cards start to reflow from where they are drawn to their places (ANIM-17) |
/// | 101 | How far that reflow has come, 0 to 10 000 |
/// | 102 | How many rows of cards one phone screen shows: 3, or 2 for bigger cards (REC-05) |
/// | 103 | 1 while screen readers can switch between more and bigger cards (A11Y-05); otherwise 0 |
/// | 104 | 1 while Recent's close mode is on (REC-07); otherwise 0 |
/// | 105 | Every card's scale in ten-thousandths: 10 000, or 9 200 in close mode (ANIM-12) |
/// | 106 | How far into close mode the cards are, 0 to 10 000: Clear all's opacity |
/// | 107 | 1 while screen readers can enter close mode with "Edit Recent" (A11Y-05); otherwise 0 |
/// | 108 | Changes each time apps are removed from Recent, so the host confirms it (REC-08, A11Y-08) |
/// | 109–117 | The ✕ scale of each row of cards, in ten-thousandths (ANIM-12) |
/// | 118–126 | How far the cards that left each row of the cards last read have gone, 0 to 10 000: they shrink and fade (ANIM-18) |
/// | 127 | Settings → Recent → Time window: 12, 24 or 72 hours, or -1 while Recent isn't working, so Settings doesn't offer it (REC-11) |
/// | 128 | Settings → "Use mobile data": 1 on, 0 off, or -1 while the lock-screen image isn't working, so it isn't offered (WALL-04, ARCH-09) |
/// | 129 | 1 while Settings shows "Daily image unavailable", with Try again (SRS 7.6); otherwise 0 |
/// | 130 | Settings → "Daily lock-screen image": 1 on, 0 off, 2 unavailable, with its reason from `nativeImageUnavailableReason`, or -1 while the lock-screen image isn't working (WALL-02, WALL-13) |
/// | 131 | Settings → "Update now": 0 offered, 1 on its way, or -1 not offered (WALL-11) |
/// | 132 | 1 while Settings says someone else changed the lock screen, with Resume (WALL-14); otherwise 0 |
/// | 133 | 1 while Settings says the image may not appear on this device's lock screen (SRS C5); otherwise 0 |
/// | 134 | 1 while Settings offers "Reset lock screen to home wallpaper" and the wallpaper settings (WALL-12); otherwise 0 |
/// | 135 | The image details screen's revision while it is open: when it changes, the screen is read again with `nativeImageDetails`; -1 while it is closed (WALL-15) |
/// | 136 | The daily image's status line's revision, in Settings and on the details screen: when it changes, it is read again with `nativeImageStatus`; -1 while the daily image is off or the lock-screen image isn't working (WALL-16, ARCH-09) |
/// | 137 | 1 while the past week's images cover the home views, over the details screen or Settings (WALL-17); otherwise 0 |
/// | 138 | The past week's screen's revision while it is open: when it changes, the screen is read again with `nativePastImages`; -1 while it is closed (WALL-17) |
/// | 139 | How far the whole screen has faded from the theme it was drawn in to the colours of this frame, 0 to 10 000: below 10 000, the host fades a picture of the old screen out over the new one (THEME-06, ANIM-19) |
/// | 140 | Settings → Appearance → Theme: 0 System, 1 Light, 2 Dark, as [`theme_code`] says, or -1 while Settings isn't working, so it isn't offered (THEME-01, ARCH-09) |
/// | 141 | The scale a card leaving Recent shrinks to by the time it has gone, in ten-thousandths, from `motion::CARD_REMOVE_SCALE` (ANIM-18) |
/// | 142 | Settings → Home → "Home button opens": 0 the last view, 1 Applications, as [`home_target_code`] says, or -1 while Settings isn't working, so it isn't offered (HOME-06, ARCH-09) |
/// | 143 | Settings → Home → Wrap-around: 1 on, 0 off, or -1 while Settings isn't working (HOME-04) |
/// | 144 | Settings → Access → "Default home app": 1 MeeGone is, 0 it isn't, or -1 while Settings isn't working, so Access isn't offered (SET-02, HOME-01) |
/// | 145 | Settings → Access → "Notification access": 1 granted, 0 not, or -1 while Settings isn't working (EVT-03) |
/// | 146 | Settings → Access → "Usage access": 1 granted, 0 not, or -1 while Settings isn't working (REC-02) |
/// | 147 | The Access item showing written instructions, read with `nativeAccessInstructions`: 0 default home app, 1 notification access, 2 usage access, 3 Settings → Home → Double-tap to lock, as [`access_item_code`] says, or -1 for none (SRS 8.1) |
/// | 148 | Settings → Lock-screen image → Region: 0 Automatic, otherwise the region's place in `nativeRegions`, or -1 while the lock-screen image isn't working, so it isn't offered (WALL-05) |
/// | 149 | 1 while Settings → About offers Reset launcher: every feature it resets works (SET-06, ARCH-09); otherwise 0 |
/// | 150 | First-run setup's step while it covers the home views: 0 Welcome, 1 the default home app, 2 the lock-screen image, 3 access, as [`setup_step_code`] says, or -1 while setup doesn't show (ONB-01) |
/// | 151 | The accesses setup's "Not now" put off, as bits: 1 notification access, 2 usage access. Whether each is granted is in slots 145 and 146, and the item showing instructions in slot 147 (ONB-02) |
/// | 152 | The switch of setup's lock-screen image step: 1 on, 0 off, 2 unavailable, with its reason from `nativeImageUnavailableReason`, or -1 while the step doesn't show or the lock-screen image isn't working, so the step offers Continue alone (WALL-02, WALL-13, ARCH-09) |
/// | 153 | The revision of what setup's lock-screen image step shows: when it changes, it is read again with `nativeSetupImage`; -1 under slot 152's -1 (ONB-01) |
/// | 154 | 1 while the banner that offers to make MeeGone the default home app is drawn over the home views: it shows (ONB-04), or is still sliding away (ANIM-30); otherwise 0 |
/// | 155 | The features that have stopped working, which the host draws no more, as bits at their `Feature` index: 1 Applications, 2 Events, 4 Recent, 8 the lock-screen image, 16 Settings (ARCH-09, ADR 0043) |
/// | 156 | Where a card says a feature stopped working, with Restart MeeGone, as bits: 1 Applications, at the bottom of the home views; 2 Events' page; 4 Recent's page; 8 the lock-screen image in Events, where its card was; 16 the lock-screen image in Settings; 32 Settings' own groups (ARCH-09, ADR 0043) |
/// | 157–161 | ARGB colours ADR 0045 adds to SRS 5.3's: the second surface, text on the accent, danger, the ✕ on danger, and a switch's track when off |
/// | 162 | ARGB with its alpha: the shadow under what floats over the page (ADR 0045) |
/// | 163 | ARGB with its alpha: the ring around an icon on its Recent card (REC-04) |
/// | 164–166 | The opacity of Events', Applications' and Recent's bar of the view indicator, 0 to 255: the nearer the view, the brighter (HOME-09) |
/// | 167–176 | How far each thing that comes and goes over the home views has come in, in ten-thousandths, a little past 10 000 where it overshoots: the menu, Settings, the image details, the past week, a dialog's card and its scrim, a brief message, edit mode's pills, close mode's pills and the home-app banner (ANIM-25 to ANIM-30, ADR 0045) |
/// | 177 | Which of slots 167–176 show or are coming, rather than leaving, as bits from 1 for the menu: what is leaving takes no touches (ANIM-03) |
/// | 178–179 | The menu's and the dialog card's scale, in ten-thousandths (ANIM-25, ANIM-27) |
/// | 180 | How far below its place a pill or a brief message starts and ends, in hundredths of a dp (ANIM-28, ANIM-29) |
/// | 181 | In how many ms an age shown in Events or Recent says something else, when the host calls `nativeTick`; -1 while none shows (ADR 0046) |
/// | 182 | How many brief messages Applications has had: when it changes, the host reads `nativeAppsNotice` and shows it (APPS-14, ADR 0047) |
/// | 183 | 1 when the last removal from Recent was Clear all, so its message says Recent was cleared and no app was stopped (REC-01, REC-08) |
/// | 184 | 1 while Settings → About offers Run setup again (ADR 0047) |
/// | 185 | The steps on setup's path, one bit each by `SetupStep::index`, or 0 while it doesn't show (ADR 0045) |
/// | 186 | Where setup's track of steps is drawn, in thousandths of a place along its path (ANIM-31) |
/// | 187 | Setup's opacity while it leaves, in thousandths, or -1 while it isn't leaving (ANIM-32) |
/// | 188 | Setup's scale while it leaves, in thousandths (ANIM-32) |
/// | 189 | How many times setup has finished since MeeGone started: when it changes, the host says where the other views are (ONB-01) |
/// | 190–192 | The stops of the wordmark's gradient on Welcome, as ARGB (ADR 0045) |
/// | 193 | 1 while the Now playing card shows between the Events header and the list (EVT-15, ADR 0051) |
/// | 194 | The card's revision: when it changes, the card is read again with `nativeNowPlaying` |
/// | 195 | Settings → Home → Double-tap to lock: 1 on, while MeeGone's accessibility service is, 0 off, or -1 while Settings isn't working, so it isn't offered (HOME-15, ADR 0052) |
fn frame_slots(frame: &HomeFrame) -> [i32; FRAME_SLOTS] {
    let [events, applications, recent] = frame.pages;
    let menu_items = frame.menu.map_or(0, |menu| {
        menu.items
            .iter()
            .fold(0, |bits, item| bits | 1 << item.index())
    });
    let (menu_x, menu_y) = frame.menu.and_then(|menu| menu.anchor).unwrap_or((-1, -1));
    let settings = match (frame.settings_open, frame.settings_group) {
        (false, _) => 0,
        (true, None) => 1,
        (true, Some(SettingsGroup::LockScreenImage)) => 2,
    };
    let place = |cell: usize| i32::try_from(cell).unwrap_or(-1);
    let maybe = |cell: Option<usize>| cell.map_or(-1, place);
    let code = |surface: Surface| match surface {
        Surface::Grid => 0,
        Surface::Folder => 1,
        Surface::Search => 2,
    };
    // Ids and revisions travel as Java's `int`; the host only compares them.
    let id = |folder: FolderId| folder.0 as i32;
    let (app_menu, app_menu_revision, app_menu_surface) =
        frame.apps.menu.map_or((-2, 0, 0), |menu| {
            (maybe(menu.cell), menu.revision as i32, code(menu.surface))
        });
    let lift = frame.lifted;
    let edit = frame.edit;
    let hover = frame.hover;
    let merge = frame.merge;
    let folder = frame.folder;
    let renaming = frame.renaming;
    let search = frame.search;
    let search_bits = [
        search.open,
        search.results_shown,
        search.nothing_found,
        search.web_offered,
        search.pulling,
        search.offered,
    ]
    .iter()
    .enumerate()
    .fold(0, |bits, (bit, on)| bits | i32::from(*on) << bit);
    let mut slots = [0; FRAME_SLOTS];
    let fixed = [
        events,
        applications,
        recent,
        i32::from(frame.indicator_alpha),
        frame.indicator_selected.index() as i32,
        frame.current.index() as i32,
        i32::from(frame.animating),
        argb(frame.background),
        argb(frame.foreground),
        argb(frame.dim),
        i32::from(frame.content_scale),
        i32::from(frame.content_alpha),
        menu_items,
        i32::from(frame.menu_offered),
        menu_x,
        menu_y,
        argb(frame.surface),
        settings,
        frame.apps.revision as i32,
        frame.apps.scroll_px,
        i32::from(frame.apps.columns),
        i32::from(frame.apps.rows),
        maybe(frame.pressed),
        i32::from(frame.press_scale),
        i32::from(frame.grid_change.appear_scale),
        i32::from(frame.grid_change.appear_alpha),
        i32::from(frame.grid_change.leave_scale),
        i32::from(frame.grid_change.leave_alpha),
        i32::from(frame.grid_change.shift),
        argb(frame.accent),
        app_menu,
        app_menu_revision,
        lift.map_or(-1, |lift| maybe(lift.cell)),
        lift.map_or(0, |lift| lift.x),
        lift.map_or(0, |lift| lift.y),
        lift.map_or(10_000, |lift| i32::from(lift.scale)),
        i32::from(edit.on),
        i32::from(edit.scale),
        i32::from(edit.progress),
        i32::from(edit.first_row),
    ];
    slots[..40].copy_from_slice(&fixed);
    for (slot, badge) in slots[40..40 + BADGE_ROWS].iter_mut().zip(edit.badges) {
        *slot = i32::from(badge);
    }
    let rest = [
        lift.map_or(0, |lift| code(lift.surface)),
        lift.map_or(255, |lift| i32::from(lift.alpha)),
        i32::from(lift.is_some()),
        code(frame.pressed_surface),
        hover.map_or(-1, |hover| place(hover.cell)),
        hover.map_or(10_000, |hover| i32::from(hover.scale)),
        merge.map_or(-1, |merge| place(merge.cell)),
        merge.map_or(-1, |merge| maybe(merge.slot)),
        merge.map_or(0, |merge| i32::from(merge.formed)),
        merge.map_or(0, |merge| i32::from(merge.progress)),
        folder.map_or(-1, |folder| id(folder.folder)),
        folder.map_or(0, |folder| i32::from(folder.open)),
        folder.map_or(-1, |folder| maybe(folder.cell)),
        folder.map_or(0, |folder| i32::from(folder.progress)),
        frame.apps.folder.revision as i32,
        frame.apps.folder.scroll_px,
        i32::from(frame.apps.folder.rows),
        renaming.map_or(-1, |renaming| id(renaming.folder)),
        renaming.map_or(-1, |renaming| maybe(renaming.cell)),
        app_menu_surface,
        i32::from(frame.scrim),
        search_bits,
        search.reveal_px,
        frame.apps.results.revision as i32,
        frame.apps.results.scroll_px,
        i32::from(frame.apps.results.rows),
        i32::from(frame.hidden_apps.is_some()),
        // The revision travels as Java's `int`.
        frame.hidden_apps.map_or(0, |revision| revision as i32),
        i32::from(frame.events_header.is_some()),
        frame.events_header.map_or(0, |revision| revision as i32),
        frame.events_list.map_or(0, |list| match list.mode {
            EventsListMode::Explainer => 1,
            EventsListMode::Empty => 2,
            EventsListMode::List => 3,
        }),
        frame.events_list.map_or(0, |list| list.revision as i32),
        i32::from(frame.events_change),
        argb(frame.divider),
        i32::from(frame.events_list.is_some_and(|list| list.clearable)),
        frame.events_menu.map_or(0, |menu| {
            let mut items = 1 << notification_menu_bit(NotificationMenuItem::NotificationSettings);
            if menu.dismiss {
                items |= 1 << notification_menu_bit(NotificationMenuItem::Dismiss);
            }
            items
        }),
        frame
            .events_menu
            .and_then(|menu| menu.row)
            .and_then(|row| i32::try_from(row).ok())
            .unwrap_or(-1),
        i32::from(frame.image_card.is_some()),
        frame.image_card.map_or(0, |revision| revision as i32),
        i32::from(frame.image_change),
        i32::from(frame.image_details_open),
        frame.show_image_card.map_or(-1, i32::from),
        frame.recent.map_or(0, |recent| match recent.mode {
            RecentMode::Explainer => 1,
            RecentMode::Empty => 2,
            RecentMode::Cards => 3,
        }),
        frame.recent.map_or(0, |recent| recent.revision as i32),
        frame.recent.map_or(0, |recent| i32::from(recent.columns)),
        frame
            .recent
            .map_or(10_000, |recent| i32::from(recent.scale)),
        frame.recent.map_or(0, |recent| recent.pivot.0),
        frame.recent.map_or(0, |recent| recent.pivot.1),
        frame.recent.map_or(0, |recent| recent.reflow as i32),
        frame
            .recent
            .map_or(10_000, |recent| i32::from(recent.reflow_progress)),
        frame
            .recent
            .map_or(3, |recent| i32::from(recent.rows_per_screen)),
        frame
            .recent
            .map_or(0, |recent| i32::from(recent.density_offered)),
    ];
    slots[40 + BADGE_ROWS..CLOSE_SLOTS].copy_from_slice(&rest);
    let recent = frame.recent;
    let close = recent.map(|recent| recent.close);
    let fixed = [
        close.map_or(0, |close| i32::from(close.on)),
        close.map_or(10_000, |close| i32::from(close.scale)),
        close.map_or(0, |close| i32::from(close.progress)),
        recent.map_or(0, |recent| i32::from(recent.close_offered)),
        // A counter, which travels as Java's `int`; the host only compares it.
        recent.map_or(0, |recent| recent.removals as i32),
    ];
    let badges = CLOSE_SLOTS + fixed.len();
    let leave = badges + RECENT_ROWS;
    slots[CLOSE_SLOTS..badges].copy_from_slice(&fixed);
    for (row, slot) in slots[badges..leave].iter_mut().enumerate() {
        *slot = close.map_or(0, |close| i32::from(close.badges[row]));
    }
    let window = leave + RECENT_ROWS;
    for (row, slot) in slots[leave..window].iter_mut().enumerate() {
        *slot = recent.map_or(10_000, |recent| i32::from(recent.leave[row]));
    }
    slots[window] = frame
        .recent_window
        .map_or(-1, |window| window.hours() as i32);
    slots[window + 1] = frame.use_mobile_data.map_or(-1, i32::from);
    slots[window + 2] = i32::from(frame.image_unavailable);
    slots[window + 3] = frame.daily_image.map_or(-1, |daily| match daily {
        DailyImage::Off => 0,
        DailyImage::On => 1,
        DailyImage::Unavailable => 2,
    });
    slots[window + 4] = frame.update_now.map_or(-1, i32::from);
    slots[window + 5] = i32::from(frame.image_paused);
    slots[window + 6] = i32::from(frame.image_may_not_show);
    slots[window + 7] = i32::from(frame.image_off_actions);
    // Revisions travel as Java's `int`, as non-negative values below 2³¹; -1 means none.
    let revision = |revision: Option<u32>| revision.map_or(-1, |r| (r & 0x7FFF_FFFF) as i32);
    slots[window + 8] = revision(frame.image_details);
    slots[window + 9] = revision(frame.image_status);
    slots[window + 10] = i32::from(frame.past_images_open);
    slots[window + 11] = revision(frame.past_images);
    slots[window + 12] = i32::from(frame.theme_change);
    slots[window + 13] = frame.theme_choice.map_or(-1, theme_code);
    slots[window + 14] = recent.map_or(10_000, |recent| i32::from(recent.leave_scale));
    slots[window + 15] = frame.home_target.map_or(-1, home_target_code);
    slots[window + 16] = frame.wrap_around.map_or(-1, i32::from);
    slots[window + 17] = frame
        .access
        .map_or(-1, |access| i32::from(access.default_home));
    slots[window + 18] = frame
        .access
        .map_or(-1, |access| i32::from(access.notifications));
    slots[window + 19] = frame.access.map_or(-1, |access| i32::from(access.usage));
    slots[window + 20] = frame
        .access
        .and_then(|access| access.instructions)
        .map_or(-1, access_item_code);
    slots[window + 21] = frame
        .region
        .map_or(-1, |choice| i32::try_from(choice).unwrap_or(-1));
    slots[window + 22] = i32::from(frame.reset_offered);
    slots[window + 23] = frame.setup.map_or(-1, |setup| setup_step_code(setup.step));
    slots[window + 24] = frame.setup.map_or(0, |setup| {
        i32::from(setup.notifications_put_off) | i32::from(setup.usage_put_off) << 1
    });
    slots[window + 25] = frame.setup_image_switch.map_or(-1, |switch| match switch {
        DailyImage::Off => 0,
        DailyImage::On => 1,
        DailyImage::Unavailable => 2,
    });
    slots[window + 26] = revision(frame.setup_image);
    slots[window + 27] = i32::from(frame.banner_drawn);
    slots[window + 28] = i32::from(frame.failed.bits());
    slots[window + 29] = i32::from(frame.stopped.bits());
    let palette = &frame.palette;
    let presences = &frame.presences;
    let added = [
        argb(palette.surface_2),
        argb(palette.on_accent),
        argb(palette.danger),
        argb(palette.on_danger),
        argb(palette.switch_off),
        tinted(palette.shadow),
        tinted(palette.icon_ring),
        i32::from(frame.indicator_bars[0]),
        i32::from(frame.indicator_bars[1]),
        i32::from(frame.indicator_bars[2]),
        i32::from(presences.menu),
        i32::from(presences.settings),
        i32::from(presences.details),
        i32::from(presences.past),
        i32::from(presences.dialog),
        i32::from(presences.dialog_scrim),
        i32::from(presences.toast),
        i32::from(presences.edit_pills),
        i32::from(presences.close_pills),
        i32::from(presences.banner),
        i32::from(presences.shown),
        i32::from(presences.menu_scale),
        i32::from(presences.dialog_scale),
        i32::from(presences.rise_centi_dp),
        frame
            .tick_in_ms
            .map_or(-1, |ms| i32::try_from(ms).unwrap_or(i32::MAX)),
        // Unsigned in Rust; the host only compares it.
        frame.apps.notices as i32,
        frame
            .recent
            .map_or(0, |recent| i32::from(recent.removed_all)),
        i32::from(frame.setup_again_offered),
        frame.setup.map_or(0, |setup| i32::from(setup.path.bits())),
        frame.setup_motion.track,
        frame.setup_motion.leaving.map_or(-1, i32::from),
        i32::from(frame.setup_motion.scale),
        i32::from(frame.setup_finishes),
        argb(palette.wordmark[0]),
        argb(palette.wordmark[1]),
        argb(palette.wordmark[2]),
        i32::from(frame.now_playing.is_some()),
        frame.now_playing.map_or(0, |revision| revision as i32),
        frame.access.map_or(-1, |access| i32::from(access.lock)),
    ];
    slots[PALETTE_SLOTS..PALETTE_SLOTS + added.len()].copy_from_slice(&added);
    slots
}

/// A colour with its alpha, from 0 to 255, as Android's `int` ARGB.
fn tinted((colour, alpha): (Rgb, u8)) -> i32 {
    (argb(colour) & 0x00FF_FFFF) | i32::from(alpha) << 24
}

/// A notification menu item's code, mirrored in `HomeViews.java`: its bit in the frame's slot
/// 87, and what `nativeEventsMenuChosen` takes.
fn notification_menu_bit(item: NotificationMenuItem) -> u32 {
    match item {
        NotificationMenuItem::Dismiss => 0,
        NotificationMenuItem::NotificationSettings => 1,
    }
}

/// An opaque colour as Android's `int` ARGB.
fn argb(colour: Rgb) -> i32 {
    let rgb = u32::from(colour.r) << 16 | u32::from(colour.g) << 8 | u32::from(colour.b);
    (0xFF00_0000 | rgb) as i32
}

/// A time on the host's monotonic clock, from `System.nanoTime()` or a `MotionEvent`.
fn uptime(nanos: i64) -> Duration {
    Duration::from_nanos(u64::try_from(nanos).unwrap_or(0))
}

fn with_launcher(env: Env, step: impl FnOnce(&mut Launcher)) {
    guarded(env, || {
        LAUNCHER.with_borrow_mut(|launcher| match launcher {
            Some(launcher) => {
                step(launcher);
                Ok(())
            }
            None => Err("MeeGone hasn't started".into()),
        })
    });
}

/// Writes `text` to logcat at warn level, under MeeGone's tag. Only for where a panic
/// happened, never what it was about (PRIV-03, ADR 0043).
pub(crate) fn log_warning(text: &str) {
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(
            priority: std::ffi::c_int,
            tag: *const std::ffi::c_char,
            text: *const std::ffi::c_char,
        ) -> std::ffi::c_int;
    }
    /// `ANDROID_LOG_WARN`.
    const WARN: std::ffi::c_int = 5;
    let Ok(text) = std::ffi::CString::new(text) else {
        return;
    };
    // SAFETY: both are NUL-terminated strings that outlive the call, which only reads them.
    unsafe {
        __android_log_write(WARN, c"MeeGone".as_ptr(), text.as_ptr());
    }
}

/// Runs `body`, turning an error or a panic into a Java exception. An error's message is a
/// Problem's code or fixed text; a panic's says only where it happened (PRIV-03).
fn guarded(env: Env, body: impl FnOnce() -> Result<(), String>) {
    crate::panics::hide_messages();
    let message = match panic::catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(())) => return,
        Ok(Err(message)) => message,
        Err(_) => crate::panics::message(),
    };
    env.throw_runtime_exception(&message);
}

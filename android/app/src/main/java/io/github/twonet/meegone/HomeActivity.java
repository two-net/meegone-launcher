package io.github.twonet.meegone;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.graphics.Point;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.KeyboardShortcutGroup;
import android.view.KeyboardShortcutInfo;
import android.view.Menu;
import android.view.View;
import android.window.OnBackInvokedDispatcher;
import java.util.Arrays;
import java.util.List;

/**
 * MeeGone's one activity: the home screen (HOME-01), which also opens from the app drawer as a
 * normal app. It hands Android's lifecycle to the Rust app (ADR 0005), which shares one
 * launcher between every instance of this activity, and shows the home views (ADR 0006).
 *
 * <p>It tells the Rust app about Home, Back and coming back to the home (ADR 0007). Whether the
 * home was out of sight is tracked here, per instance; what each case does is decided in Rust.
 * The system's settings entry for MeeGone, such as the gear beside it in Default apps → Home
 * app, opens it too, with Settings showing (SET-01, ADR 0035).
 *
 * <p>It draws edge to edge on every Android version, stays in portrait on phones and turns with
 * the device on large screens (HOME-11, HOME-12, ADR 0009). Size and orientation changes are
 * handled in place, and so is the device's dark theme turning on or off, which MeeGone's System
 * theme follows with a cross-fade, keeping everything open (THEME-02, THEME-06, ADR 0033). Any
 * other configuration change, such as a new density when a foldable changes screens, recreates
 * it. Either way the shared launcher keeps everything (COMP-03).
 */
public final class HomeActivity extends Activity {
    static {
        System.loadLibrary("meegone_launcher");
    }

    // What the saved state holds, in case the system ends the process (REL-05).
    private static final String SAVED_VIEW = "io.github.twonet.meegone.view";
    private static final String SAVED_APPS_SCROLL = "io.github.twonet.meegone.appsScroll";
    private static final int NONE = -1;
    /** From this smallest screen width, in dp, the home turns with the device (HOME-12). */
    private static final int LARGE_SCREEN_DP = 600;

    private final int[] saved = new int[2];
    private Bridge bridge;
    private HomeViews views;
    /**
     * An app or a system screen covers the home: from {@code onStop} until the next {@code
     * onResume}. An instance that comes back after the system ended the process starts out of
     * sight too.
     */
    private boolean away;
    /** The system Home action arrived while the home was out of sight. */
    private boolean homeWhileAway;
    /** The device's dark-theme bits as this instance last saw them (THEME-02). */
    private int night;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        bridge = Bridge.get(this);
        night = nightOf(getResources().getConfiguration());
        int savedView = NONE;
        int savedAppsScroll = 0;
        if (savedInstanceState != null) {
            savedView = savedInstanceState.getInt(SAVED_VIEW, NONE);
            savedAppsScroll = savedInstanceState.getInt(SAVED_APPS_SCROLL, 0);
        }
        // Before MeeGone starts, so no icon or accent is drawn without it, and the catalogue is
        // read with the benchmark's apps (ADR 0041).
        DebugHooks.readIconExtras(getIntent());
        DebugHooks.readPerfExtras(this, getIntent());
        boolean started = nativeStart(bridge, getFilesDir().getPath(), savedView, savedAppsScroll);
        if (started) {
            // Checks the daily image if a check is due, and schedules its job again, which a
            // restart or a force stop drops (SRS 8.1, ADR 0029).
            ImageJobService.checkAtStart(this);
        }
        // Applications follows the system's app and profile changes (ADR 0010).
        bridge.watchApps();
        // Events' header follows the date, the clock and the next alarm (ADR 0019).
        bridge.watchClock();
        // Events' list follows the notifications and notification access (ADR 0020).
        bridge.watchNotifications();
        // Recent follows usage access, even while it shows (ADR 0023).
        bridge.watchUsageAccess();
        // Every motion follows the system animation speed, even while the home shows (ADR 0034).
        bridge.watchAnimationScale();
        // Double-tap to lock follows its accessibility service, even while Settings shows
        // (ADR 0052).
        bridge.watchLockAccess();
        // Saved state with a launcher this call started: the system had ended the process while
        // the user was elsewhere. A recreation after a configuration change finds it running.
        away = started && savedInstanceState != null;
        drawEdgeToEdge();
        followScreenSize();
        views = new HomeViews(this);
        views.setBack(this::back);
        setContentView(views);
        listenForBack();
        if (opensSettings(getIntent())) {
            nativeOpenSettings();
        }
        DebugHooks.readAuditExtras(this, views, getIntent());
        DebugHooks.readFaultExtras(getIntent());
        DebugHooks.readCompatExtras(this, views, getIntent());
        DebugHooks.created(views, started);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        // The benchmark's settings take full effect from the next start (ADR 0041).
        DebugHooks.readPerfExtras(this, intent);
        if (isHome(intent)) {
            DebugHooks.home(views);
            if (away) {
                homeWhileAway = true; // Handled when the home is back on screen, in onResume.
            } else {
                nativeHome();
                views.refresh();
            }
        }
        if (opensSettings(intent)) {
            // Settings shows as the home comes back; Back closes it to the home views.
            nativeOpenSettings();
            views.refresh();
        }
        DebugHooks.readAuditExtras(this, views, intent);
        DebugHooks.readFaultExtras(intent);
        DebugHooks.readCompatExtras(this, views, intent);
    }

    @Override
    protected void onResume() {
        super.onResume();
        bridge.setActivity(this);
        nativeResumed(away, homeWhileAway);
        away = false;
        homeWhileAway = false;
        views.onResumed();
    }

    @Override
    protected void onPause() {
        bridge.clearActivity(this);
        views.onPaused();
        super.onPause();
    }

    @Override
    protected void onStop() {
        away = true;
        super.onStop();
    }

    /**
     * The system asks for memory back: the home views let go of what they can rebuild (PERF-07,
     * ADR 0041).
     */
    @Override
    public void onTrimMemory(int level) {
        super.onTrimMemory(level);
        views.trimMemory(level);
        DebugHooks.trimmed(views, level);
    }

    @Override
    protected void onSaveInstanceState(Bundle outState) {
        super.onSaveInstanceState(outState);
        nativeSave(saved);
        outState.putInt(SAVED_VIEW, saved[0]);
        outState.putInt(SAVED_APPS_SCROLL, saved[1]);
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        // Folding or unfolding can move the home to a screen of another size (HOME-12).
        // HomeViews follows its own new size.
        followScreenSize();
        // The device's dark theme turned on or off, by the user or on its schedule. A home out
        // of sight hears of it when it shows again, and Resumed checks too (THEME-02).
        int nowNight = nightOf(newConfig);
        if (nowNight != night) {
            night = nowNight;
            nativeSystemThemeChanged();
            views.refresh();
        }
    }

    private static int nightOf(Configuration config) {
        return config.uiMode & Configuration.UI_MODE_NIGHT_MASK;
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        bridge.onActivityResult(this, requestCode, resultCode);
    }

    /**
     * Back always reaches the Rust app, which closes the topmost open element or does nothing
     * (HOME-08). From Android 13 that takes a callback; Android 16 no longer calls {@link
     * #onBackPressed} for apps that target it.
     */
    private void listenForBack() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::back);
        }
    }

    @Override
    @SuppressWarnings("deprecation") // Only Android 10 to 12 call it; see listenForBack.
    public void onBackPressed() {
        back(); // Never finishes the home.
    }

    private void back() {
        nativeBack();
        views.refresh();
        DebugHooks.back(views);
    }

    /**
     * Esc is Back, as on a desktop: it closes the topmost open element (HOME-08, A11Y-06). The
     * home views take it while they have the focus; this, while nothing does. Android's own
     * fallback from Esc to Back isn't on every keyboard.
     */
    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_ESCAPE && event.hasNoModifiers()) {
            if (event.getRepeatCount() == 0) {
                back();
            }
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }

    /**
     * The home views' keys, beyond Tab, the arrows, Enter and Esc for Back, in Android's list of
     * keyboard shortcuts, Meta+/ (A11Y-06, ADR 0039). The arrows that go to the next view are
     * mirrored right to left, as the views are.
     */
    @Override
    public void onProvideKeyboardShortcuts(List<KeyboardShortcutGroup> data, Menu menu,
            int deviceId) {
        super.onProvideKeyboardShortcuts(data, menu, deviceId);
        boolean rtl = getResources().getConfiguration().getLayoutDirection()
                == View.LAYOUT_DIRECTION_RTL;
        int forward = rtl ? KeyEvent.KEYCODE_DPAD_LEFT : KeyEvent.KEYCODE_DPAD_RIGHT;
        int back = rtl ? KeyEvent.KEYCODE_DPAD_RIGHT : KeyEvent.KEYCODE_DPAD_LEFT;
        int ctrl = KeyEvent.META_CTRL_ON;
        data.add(new KeyboardShortcutGroup(getString(R.string.shortcuts_home), Arrays.asList(
                shortcut(R.string.shortcut_menu, KeyEvent.KEYCODE_MENU, 0),
                shortcut(R.string.shortcut_menu, KeyEvent.KEYCODE_F10, KeyEvent.META_SHIFT_ON),
                shortcut(R.string.shortcut_next_view, forward, 0),
                shortcut(R.string.shortcut_previous_view, back, 0),
                shortcut(R.string.shortcut_search, KeyEvent.KEYCODE_F, ctrl),
                shortcut(R.string.shortcut_bigger_cards, KeyEvent.KEYCODE_EQUALS, ctrl),
                shortcut(R.string.shortcut_more_cards, KeyEvent.KEYCODE_MINUS, ctrl),
                shortcut(R.string.shortcut_remove, KeyEvent.KEYCODE_DEL, 0),
                shortcut(R.string.shortcut_move_earlier, back, ctrl),
                shortcut(R.string.shortcut_move_later, forward, ctrl),
                shortcut(R.string.shortcut_move_up, KeyEvent.KEYCODE_DPAD_UP, ctrl),
                shortcut(R.string.shortcut_move_down, KeyEvent.KEYCODE_DPAD_DOWN, ctrl),
                shortcut(R.string.shortcut_move_first, KeyEvent.KEYCODE_MOVE_HOME, ctrl),
                shortcut(R.string.shortcut_move_last, KeyEvent.KEYCODE_MOVE_END, ctrl))));
    }

    private KeyboardShortcutInfo shortcut(int label, int key, int modifiers) {
        return new KeyboardShortcutInfo(getString(label), key, modifiers);
    }

    /**
     * Lays the home out behind the system bars, as Android 15 and later always do (HOME-11). Only
     * the layout changes: the bars stay visible, the status bar on every view. {@link HomeViews}
     * keeps content clear of them.
     */
    @SuppressWarnings("deprecation") // The flags are the only way on Android 10.
    private void drawEdgeToEdge() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            getWindow().setDecorFitsSystemWindows(false);
        } else {
            // Android combines every view's flags, so HomeViews' bar colours still apply.
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    /**
     * Portrait on phones; every orientation on large screens (HOME-12). The screen decides, not
     * the window: a split screen on a tablet is still a large screen. Android 16 also ignores
     * orientation requests on large screens.
     */
    private void followScreenSize() {
        int wanted = isLargeScreen()
                ? ActivityInfo.SCREEN_ORIENTATION_FULL_USER
                : ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
        if (getRequestedOrientation() != wanted) {
            setRequestedOrientation(wanted);
        }
    }

    /** Whether the screen's smallest width is 600 dp or more: a tablet or an unfolded foldable. */
    @SuppressWarnings("deprecation") // getRealSize is the only way on Android 10.
    private boolean isLargeScreen() {
        int width;
        int height;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Rect screen = getWindowManager().getMaximumWindowMetrics().getBounds();
            width = screen.width();
            height = screen.height();
        } else {
            Point screen = new Point();
            getWindowManager().getDefaultDisplay().getRealSize(screen);
            width = screen.x;
            height = screen.y;
        }
        float density = getResources().getDisplayMetrics().density;
        return Math.min(width, height) >= LARGE_SCREEN_DP * density;
    }

    /**
     * The system changed the apps or the profiles (APPS-09, ADR 0010). The shared launcher
     * reloads the app list, and {@code resumed}, if it is a home, redraws. Called by {@link
     * Bridge} on the main thread.
     */
    static void appsChanged(Activity resumed) {
        nativeAppsChanged();
        if (resumed instanceof HomeActivity) {
            ((HomeActivity) resumed).views.refresh();
        }
    }

    /**
     * The date, the time, the time zone, the 12- or 24-hour setting or the next alarm changed
     * (EVT-01, EVT-02, ADR 0019). The shared launcher writes the Events header again, and {@code
     * resumed}, if it is a home, redraws. Called by {@link Bridge} on the main thread.
     */
    static void clockChanged(Activity resumed) {
        nativeClockChanged();
        if (resumed instanceof HomeActivity) {
            ((HomeActivity) resumed).views.refresh();
        }
    }

    /**
     * A notification was posted or removed, or notification access was granted or revoked
     * (EVT-10, ADR 0020). The shared launcher reads the notifications again, and {@code
     * resumed}, if it is a home, redraws. Called by {@link Bridge} on the main thread.
     */
    static void notificationsChanged(Activity resumed) {
        nativeNotificationsChanged();
        if (resumed instanceof HomeActivity) {
            ((HomeActivity) resumed).views.refresh();
        }
    }

    /**
     * Usage access was granted or revoked (REC-02, ADR 0023). The shared launcher reads the
     * recent apps again, and {@code resumed}, if it is a home, redraws. Called by {@link Bridge}
     * on the main thread.
     */
    static void usageAccessChanged(Activity resumed) {
        nativeUsageAccessChanged();
        if (resumed instanceof HomeActivity) {
            ((HomeActivity) resumed).views.refresh();
        }
    }

    /**
     * MeeGone's accessibility service went on or off, as when the user turns Double-tap to lock
     * on or off in the system's settings (HOME-15, ADR 0052). The shared launcher asks again
     * whether it is on, and {@code resumed}, if it is a home, redraws. Called by {@link Bridge}
     * on the main thread.
     */
    static void lockAccessChanged(Activity resumed) {
        nativeLockAccessChanged();
        if (resumed instanceof HomeActivity) {
            ((HomeActivity) resumed).views.refresh();
        }
    }

    /**
     * The system animation speed changed (ANIM-05, A11Y-07, ADR 0034). The shared launcher takes
     * it on, ending every motion at once if animations were removed, and {@code resumed}, if it
     * is a home, redraws. Called by {@link Bridge} on the main thread.
     */
    static void animationScaleChanged(Activity resumed) {
        nativeAnimationScaleChanged();
        if (resumed instanceof HomeActivity) {
            ((HomeActivity) resumed).views.refresh();
        }
    }

    /**
     * The daily image's check reached the feed (ADR 0029). The shared launcher, if it has
     * started, reads the image and how the checks are going again, and {@code resumed}, if it is
     * a home, redraws. Called by {@link Bridge} on the main thread.
     */
    static void imageChecked(Activity resumed) {
        nativeImageChecked();
        if (resumed instanceof HomeActivity) {
            ((HomeActivity) resumed).views.refresh();
        }
    }

    private static boolean isHome(Intent intent) {
        return Intent.ACTION_MAIN.equals(intent.getAction())
                && intent.hasCategory(Intent.CATEGORY_HOME);
    }

    /** The system's settings entry for MeeGone opened it (SET-01). */
    private static boolean opensSettings(Intent intent) {
        return Intent.ACTION_APPLICATION_PREFERENCES.equals(intent.getAction());
    }

    /**
     * Starts MeeGone, once per process; later calls do nothing. {@code savedView} is the view
     * from the saved state, or -1. Returns whether this call started it.
     */
    private native boolean nativeStart(
            Bridge bridge, String filesDir, int savedView, int savedAppsScrollPx);

    /**
     * MeeGone came to the foreground: the default home app or the day may have changed. {@code
     * returning} says an app or a system screen had covered the home, and {@code byHome} that
     * the system Home action brought it back.
     */
    private native void nativeResumed(boolean returning, boolean byHome);

    /** The system Home action while the home is on screen. */
    private native void nativeHome();

    /** The system Back action. */
    private native void nativeBack();

    /** The system's settings entry for MeeGone opened it: Settings shows, at its top (SET-01). */
    private native void nativeOpenSettings();

    /** Fills {@code saved} with the current view and how far Applications is scrolled. */
    private native void nativeSave(int[] saved);

    /** An app or a profile changed; the launcher reloads the app list. */
    private static native void nativeAppsChanged();

    /** The date, the clock, the time zone or the next alarm changed (ADR 0019). */
    private static native void nativeClockChanged();

    /** A notification came or went, or notification access changed (ADR 0020). */
    private static native void nativeNotificationsChanged();

    /** Usage access was granted or revoked (ADR 0023). */
    private static native void nativeUsageAccessChanged();

    /** MeeGone's accessibility service went on or off (ADR 0052); nothing before it starts. */
    private static native void nativeLockAccessChanged();

    /** The daily image's check reached the feed (ADR 0029); nothing before MeeGone starts. */
    private static native void nativeImageChecked();

    /** The device's dark theme turned on or off (THEME-02, ADR 0033). */
    private static native void nativeSystemThemeChanged();

    /** The system animation speed changed (ANIM-05, ADR 0034); nothing before MeeGone starts. */
    private static native void nativeAnimationScaleChanged();
}

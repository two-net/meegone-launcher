package io.github.twonet.meegone;

import android.accessibilityservice.AccessibilityService;
import android.content.Intent;
import android.view.accessibility.AccessibilityEvent;

/**
 * MeeGone's accessibility service, for Double-tap to lock and nothing else (HOME-15, SEC-03,
 * ADR 0052). The system binds it while the user has it on in its accessibility settings, and
 * unbinds it when they turn it off, or when Settings → Home → Double-tap to lock is switched off
 * and it turns itself off.
 *
 * <p>It reads nothing. Its configuration, {@code res/xml/screen_lock.xml}, asks for no
 * accessibility events, no window content, no key events and no gestures, and {@code
 * tools/arch-check} holds it to that. It does one thing: when {@link Bridge} asks, it locks the
 * screen as the power button does, so the lock screen asks for what it always asks, fingerprint
 * and face included (SEC-05).
 *
 * <p>The system calls it on the main thread, which is the only thread that reads {@link
 * #connected}.
 */
public final class ScreenLock extends AccessibilityService {
    /** The service while the system has it connected, or null. Cleared as it goes. */
    private static ScreenLock connected;

    /** The connected service, or null while the user has it off. Main thread only. */
    static ScreenLock connected() {
        return connected;
    }

    @Override
    protected void onServiceConnected() {
        connected = this;
        // The user just turned it on, or the system bound it again after a restart.
        Bridge.lockAccessChanged();
    }

    @Override
    public boolean onUnbind(Intent intent) {
        disconnect();
        return super.onUnbind(intent);
    }

    @Override
    public void onDestroy() {
        disconnect();
        super.onDestroy();
    }

    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {
        // It asks for none, so the system sends none.
    }

    @Override
    public void onInterrupt() {
        // It gives no feedback, so there is none to stop.
    }

    /** Locks the screen as the power button does. Returns whether the system did. */
    boolean lock() {
        return performGlobalAction(GLOBAL_ACTION_LOCK_SCREEN);
    }

    /**
     * Has the system turn the service off, as if the user had in its settings. It counts as off
     * at once, so Settings shows it off without waiting for the system to unbind it.
     */
    void turnOff() {
        disableSelf();
        disconnect();
    }

    /** The user turned it off, or the system unbound it (REL-01). */
    private void disconnect() {
        if (connected == this) {
            connected = null;
            Bridge.lockAccessChanged();
        }
    }
}

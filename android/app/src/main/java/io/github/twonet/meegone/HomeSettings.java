package io.github.twonet.meegone;

import android.content.Context;
import android.widget.LinearLayout;
import android.widget.Switch;
import android.widget.TextView;

/**
 * Settings → Home (SET-02, ADR 0035): "Home button opens", the last view or always Applications
 * (HOME-06), Wrap-around, which joins Recent and Events in the carousel (HOME-04), and Double-tap
 * to lock (HOME-15, ADR 0052). A change takes effect at once (SET-03).
 *
 * <p>Double-tap to lock is on while MeeGone's accessibility service is, which only the user can
 * turn on, in the system's settings: switching it on asks first, and it shows on once they come
 * back with the service on. Where those settings can't open, the written instructions the Rust
 * app gives show below it instead (SRS 8.1).
 */
final class HomeSettings extends LinearLayout {
    /** What the user did here. */
    interface Listener {
        /** "Home button opens" was set to {@code target}, as the Rust app numbers it. */
        void homeTarget(int target);

        /** Wrap-around was switched. */
        void wrapAround(boolean on);

        /** Double-tap to lock was switched. */
        void doubleTapToLock(boolean on);
    }

    /** "Home button opens": the last view, or always Applications, as the Rust app numbers them. */
    private static final int[] TARGETS = {0, 1};
    private static final int[] TARGET_LABELS = {
        R.string.home_target_last_view, R.string.home_target_applications,
    };

    private final TextView group;
    private final ChoiceSettings homeTarget;
    private final Switch wrapAround;
    private final Switch doubleTapToLock;
    private final TextView lockInstructions;
    private Palette palette;

    HomeSettings(Context context, Listener listener) {
        super(context);
        SettingsRows.startGroup(this);
        group = SettingsRows.heading(this, R.string.settings_group_home);
        homeTarget = new ChoiceSettings(context, 0, R.string.home_target, TARGETS, TARGET_LABELS,
                listener::homeTarget);
        addView(homeTarget, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
        // A click, unlike a change of state, comes only from the user.
        wrapAround = SettingsRows.switchRow(this, R.string.wrap_around,
                R.string.wrap_around_summary);
        wrapAround.setOnClickListener(view -> listener.wrapAround(wrapAround.isChecked()));
        doubleTapToLock = SettingsRows.switchRow(this, R.string.double_tap_to_lock,
                R.string.double_tap_to_lock_summary);
        doubleTapToLock.setOnClickListener(
                view -> listener.doubleTapToLock(doubleTapToLock.isChecked()));
        lockInstructions = SettingsRows.note(this);
    }

    /**
     * Shows the choices the Rust app says, and {@code instructions}, or none with null, below
     * Double-tap to lock. A tap changes a switch at once, so this also puts it back when the
     * change couldn't be saved, or, for Double-tap to lock, until its service is on.
     */
    void show(int target, boolean wrapAroundOn, boolean lockOn, String instructions) {
        homeTarget.show(target);
        if (wrapAround.isChecked() != wrapAroundOn) {
            wrapAround.setChecked(wrapAroundOn);
        }
        if (doubleTapToLock.isChecked() != lockOn) {
            doubleTapToLock.setChecked(lockOn);
        }
        boolean instructed = instructions != null;
        if (instructed && !instructions.contentEquals(lockInstructions.getText())) {
            lockInstructions.setText(instructions);
        }
        lockInstructions.setVisibility(instructed ? VISIBLE : GONE);
    }

    /** The theme's colours (THEME-03). */
    void colour(Palette palette) {
        homeTarget.colour(palette);
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        group.setTextColor(palette.dim);
        SettingsRows.colourSwitch(wrapAround, palette);
        SettingsRows.colourSwitch(doubleTapToLock, palette);
        lockInstructions.setTextColor(palette.foreground);
    }
}

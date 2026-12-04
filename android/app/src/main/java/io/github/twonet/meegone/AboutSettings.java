package io.github.twonet.meegone;

import android.content.Context;
import android.content.pm.PackageManager;
import android.util.Log;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * Settings → About (SET-05, ADR 0035): the version, the privacy notice (PRIV-04), the statement
 * that MeeGone is independent of Nokia and Microsoft (LEGAL-05), and "Open-source licences",
 * which lists the third-party code MeeGone includes with their licences (LEGAL-06). Last come
 * two text buttons side by side, or one above the other where they don't fit: "Reset launcher",
 * which asks first (SET-06), offered while the Rust app says it can reset everything, and "Run
 * setup again" (ADR 0047), offered while Settings works.
 *
 * <p>All of it is the host's own text: the version is the installed package's, and the rest is in
 * the app's resources, so it is translated with them (L10N-01).
 */
final class AboutSettings extends LinearLayout {
    /** What the user did here. */
    interface Listener {
        /** "Open-source licences" was tapped. */
        void licences();

        /** "Reset launcher" was tapped, before it is confirmed. */
        void resetLauncher();

        /** "Run setup again" was tapped (ADR 0047). */
        void runSetupAgain();
    }

    private static final String TAG = "MeeGone";

    private final TextView group;
    private final TextView versionTitle;
    private final TextView version;
    private final TextView privacyTitle;
    private final TextView privacy;
    private final TextView independent;
    private final TextView licences;
    private final TextView reset;
    private final TextView setupAgain;
    private Palette palette;

    AboutSettings(Context context, Listener listener) {
        super(context);
        SettingsRows.startGroup(this);
        group = SettingsRows.heading(this, R.string.settings_group_about);
        versionTitle = new TextView(context);
        version = new TextView(context);
        SettingsRows.titled(this, versionTitle, version, R.string.about_version, null);
        version.setText(versionName(context));
        privacyTitle = new TextView(context);
        privacy = new TextView(context);
        SettingsRows.titled(this, privacyTitle, privacy, R.string.about_privacy, null);
        privacy.setText(R.string.about_privacy_notice);
        independent = SettingsRows.paragraph(this, R.string.about_independent);
        licences = SettingsRows.action(this, R.string.about_licences);
        licences.setVisibility(VISIBLE);
        licences.setOnClickListener(view -> listener.licences());
        PillFlow buttons = new PillFlow(context);
        reset = new TextView(context);
        SettingsRows.button(reset, R.string.reset_launcher);
        reset.setOnClickListener(view -> listener.resetLauncher());
        // Its text lines up with the rest; its target still reaches 48 dp (A11Y-02).
        reset.setPaddingRelative(0, 0, reset.getPaddingEnd(), 0);
        buttons.addView(reset);
        setupAgain = new TextView(context);
        SettingsRows.button(setupAgain, R.string.run_setup_again);
        setupAgain.setOnClickListener(view -> listener.runSetupAgain());
        buttons.addView(setupAgain);
        addView(buttons, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
    }

    /** The installed package's version, such as "0.1.0", or an empty line if it can't be read. */
    private static String versionName(Context context) {
        try {
            String name = context.getPackageManager()
                    .getPackageInfo(context.getPackageName(), 0)
                    .versionName;
            return name != null ? name : "";
        } catch (PackageManager.NameNotFoundException | RuntimeException e) {
            Log.w(TAG, "Couldn't read MeeGone's version: " + e.getClass().getSimpleName());
            return "";
        }
    }

    /**
     * Offers Reset launcher while the Rust app can reset everything (SET-06, ARCH-09), and Run
     * setup again while Settings works (ADR 0047).
     */
    void show(boolean resetOffered, boolean setupAgainOffered) {
        reset.setVisibility(resetOffered ? VISIBLE : GONE);
        setupAgain.setVisibility(setupAgainOffered ? VISIBLE : GONE);
        // The first button shown lines up with the text above it.
        int gap = setupAgain.getPaddingEnd();
        setupAgain.setPaddingRelative(resetOffered ? gap : 0, 0, gap, 0);
    }

    /** The theme's colours (THEME-03). */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        int foreground = palette.foreground;
        int dim = palette.dim;
        group.setTextColor(dim);
        versionTitle.setTextColor(foreground);
        version.setTextColor(dim);
        privacyTitle.setTextColor(foreground);
        privacy.setTextColor(dim);
        independent.setTextColor(dim);
        SettingsRows.colourButton(licences, palette);
        SettingsRows.colourButton(reset, palette);
        SettingsRows.colourButton(setupAgain, palette);
    }
}

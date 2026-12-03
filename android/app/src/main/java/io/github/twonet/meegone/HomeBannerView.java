package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.drawable.GradientDrawable;
import android.util.TypedValue;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The banner that offers to make MeeGone the default home app while it isn't, at most once a
 * day (ONB-04, ADR 0005, ADR 0036): a card in the surface colour with 16 dp corners and the
 * theme's shadow at the bottom of the home views, with Dismiss and Make default (ADR 0045). The
 * Rust app decides when it shows: never over setup, Settings, a menu, an open folder, search,
 * edit mode or close mode. It rises in and sinks away as the frame says (ANIM-30).
 */
final class HomeBannerView extends LinearLayout {
    /** What the user did here. */
    interface Listener {
        void makeDefault();

        void dismiss();
    }

    private final GradientDrawable card = new GradientDrawable();
    private final TextView text;
    private final TextView dismiss;
    private final TextView makeDefault;
    private Palette palette;

    HomeBannerView(Context context, Listener listener) {
        super(context);
        float density = getResources().getDisplayMetrics().density;
        int gap = Math.round(SettingsRows.GAP_DP * density);
        setOrientation(VERTICAL);
        // The buttons' row ends half a gap from the edge, on the right or, right to left, on
        // the left (L10N-02).
        setPaddingRelative(gap, gap, gap / 2, 0);
        card.setCornerRadius(16 * density);
        setBackground(card);
        // Touches on the card stay there: none reaches the views behind it.
        setClickable(true);
        A11y.notAButton(this);
        text = new TextView(context);
        text.setText(R.string.home_banner_text);
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, SettingsRows.TEXT_SP);
        addView(text, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
        // Side by side at the end, or one above the other at a large font size (A11Y-04).
        ButtonRow buttons = new ButtonRow(context);
        dismiss = new TextView(context);
        SettingsRows.button(dismiss, R.string.home_banner_dismiss);
        dismiss.setOnClickListener(view -> listener.dismiss());
        makeDefault = new TextView(context);
        SettingsRows.button(makeDefault, R.string.access_make_default);
        makeDefault.setOnClickListener(view -> listener.makeDefault());
        buttons.addView(dismiss);
        buttons.addView(makeDefault);
        addView(buttons, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
    }

    /** The theme's colours (THEME-03). */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        card.setColor(palette.surface);
        palette.lift(this, 6f);
        text.setTextColor(palette.foreground);
        SettingsRows.colourButton(dismiss, palette.foreground, palette.dim, palette.accent);
        SettingsRows.colourButton(makeDefault, palette.foreground, palette.dim, palette.accent);
    }
}
